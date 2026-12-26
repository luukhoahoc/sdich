#!/usr/bin/env python3
"""Hostile providers and keys, through the real command line. Opens no window.

Fake keys go through the real keyring and are deleted at the end.
"""

import http.server
import json
import os
import pathlib
import subprocess
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
BIN = pathlib.Path(os.environ.get("SDICH_BIN", ROOT / "target/release")) / "sdich"
KEYS = [f"sdich-fake-{name}-{os.getpid()}-{tail}" for name, tail in (("one", "AAAA"), ("two", "BBBB"))]
mode = "ok"
seen = []
models = []


class Provider(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["content-length"])))
        key = (self.headers["authorization"] or "").removeprefix("Bearer ")
        if mode == "router":
            models.append(request.get("model"))
            if not key.endswith("BBBB"):
                return self.answer(401, '{"error": "Invalid API key"}')
            if not request.get("model"):
                return self.answer(400, '{"error": "Missing model"}')
        source = request["messages"][-1]["content"]
        seen.append(key[-4:])
        good = json.dumps({"choices": [{"message": {"content": f"[dịch] {source}"}}]})
        first = key.endswith("AAAA")
        if mode == "html":
            self.answer(200, "<html>login</html>")
        elif mode == "empty":
            self.answer(200, '{"choices": []}')
        elif mode == "500":
            self.answer(500, "{}")
        elif mode == "hang":
            time.sleep(40)
        elif mode == "echo":
            self.answer(400, json.dumps({"error": f"bad header: {self.headers['authorization']}"}))
        elif mode == "429" and first:
            self.answer(429, "{}", {"retry-after": "2"})
        elif mode == "401" and first:
            self.answer(401, json.dumps({"error": f"wrong key {key}"}))
        else:
            self.answer(200, good)

    def do_GET(self):
        if mode == "router":
            return self.answer(200, json.dumps({"data": [{"id": "cx/paid"}, {"id": "oc/small-flash-free"}]}))
        self.answer(401 if mode == "401" and self.headers["authorization"].endswith("AAAA") else 200, '{"data": []}')

    def answer(self, status, body, headers=None):
        data = body.encode()
        self.send_response(status)
        for name, value in (headers or {}).items():
            self.send_header(name, value)
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *_):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider)
server.daemon_threads = True
threading.Thread(target=server.serve_forever, daemon=True).start()
work = pathlib.Path(tempfile.mkdtemp())
config = work / "config/config.toml"
config.parent.mkdir()
config.write_text(
    f'chain = ["custom"]\n[providers.custom]\nbase_url = "http://127.0.0.1:{server.server_port}"\nmodel = "mock"\n'
)
env = os.environ | {
    "SDICH_CONFIG_DIR": str(config.parent),
    "SDICH_STATE_DIR": str(work / "state"),
    "SDICH_SOCKET": str(work / "sdich.sock"),
    "SDICH_HYPR_DIR": str(work / "hypr"),
}
everything = ""


def sdich(*arguments, text=None):
    global everything
    run = subprocess.run([BIN, *arguments], input=text or "", capture_output=True, text=True, env=env, timeout=60)
    everything += run.stdout + run.stderr
    assert "panicked" not in run.stderr, run.stderr
    return run.returncode, (run.stdout + run.stderr).strip()


def expect(name, result, code, part):
    assert result[0] == code and part in result[1], f"{name}: {result}"
    print(f"ok: {name}: {result[1][:90]!r}")


try:
    for name, text in (("20000 characters", "word " * 4000), ("emoji and lines", "Hi 👋\n\nsecond line")):
        code, out = sdich("translate", text=text)
        assert (code, out) == (0, f"[dịch] {text.strip()}"), f"{name}: {code} {out[:200]}"
        print("ok:", name)
    for mode, part in (("html", "unexpected answer"), ("empty", "unexpected answer"), ("500", "server error")):
        expect(mode, sdich("translate", "Text one"), 1, part)
    mode, start = "hang", time.monotonic()
    expect("hang", sdich("translate", "Text one"), 1, "timeout")
    assert time.monotonic() - start < 32
    print(f"ok: gave up after {time.monotonic() - start:.0f} s")

    mode = "ok"
    expect("empty key", sdich("providers", "add", "custom", text="\n"), 1, "one word")
    expect("key with a space", sdich("providers", "add", "custom", text="a b"), 1, "one word")
    expect("unknown provider", sdich("providers", "add", "nobody", text="abcdefgh"), 1, "unknown provider")
    for key in KEYS:
        expect("add a key", sdich("providers", "add", "custom", text=key + "\n"), 0, key[-4:])
    expect("the same key again", sdich("providers", "add", "custom", text=KEYS[0]), 1, "already")
    for mode in ("429", "401"):
        seen.clear()
        code, out = sdich("translate", "--json", f"Text for {mode}")
        assert code == 0 and json.loads(out)["key"] == "BBBB" and seen == ["AAAA", "BBBB"], (out, seen)
        print(f"ok: {mode} on the first key, the second answered")
    expect("test shows the bad key", sdich("providers", "test", "custom"), 0, "invalid key (401)")
    mode = "echo"
    expect("a provider that echoes the key", sdich("translate", "Text three"), 1, "400")
    stored = "".join(path.read_text() for path in work.rglob("*") if path.is_file())
    assert not any(key in everything + stored for key in KEYS), "a key leaked"
    print("ok: no full key in output, config or log")
    assert (work / "state/sdich.log").stat().st_mode & 0o777 == 0o600

    mode = "router"
    url = f"http://127.0.0.1:{server.server_port}"
    config.write_text(
        config.read_text().replace('chain = ["custom"]', 'chain = ["9router", "omniroute"]')
        + f'\n[providers.9router]\nbase_url = "{url}"\n[providers.omniroute]\nbase_url = "{url}"\n'
    )
    expect("store a bad key for a router", sdich("providers", "add", "9router", text=KEYS[0]), 0, "AAAA")
    expect("its public model list does not hide that", sdich("providers", "test", "9router"), 0, "invalid key (401)")
    expect("add the good key", sdich("providers", "add", "9router", text=KEYS[1]), 0, "BBBB")
    expect("test the good key", sdich("providers", "test", "9router", "k2"), 0, "valid")
    models.clear()
    expect("9Router answers", sdich("translate", "Text four"), 0, "[dịch] Text four")
    assert models[-1] == "oc/small-flash-free", models
    sdich("providers", "add", "omniroute", text=KEYS[1])
    for id in ("k1", "k2"):
        sdich("providers", "remove", "9router", id)
    expect("the next router answers", sdich("translate", "Text five"), 0, "[dịch] Text five")
    assert models[-1] == "auto", models
    print("ok: a free model for 9Router, auto for OmniRoute")
finally:
    for provider, id in (("custom", "k1"), ("custom", "k2"), ("9router", "k1"), ("9router", "k2"), ("omniroute", "k1")):
        sdich("providers", "remove", provider, id)

config.write_text("chain = [")
expect("broken config", sdich("translate", "Text"), 1, "not valid")
assert config.read_text() == "chain = ["
print("ok: the broken config was not changed")
