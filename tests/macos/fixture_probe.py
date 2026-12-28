#!/usr/bin/env python3
"""Probe actual local test servers without opening or controlling a window.

Run with: python3 tests/macos/fixture_probe.py [page|mock|both]
Only loopback sockets are used; output contains lookup function names and fixture results.
"""

import http.server
import json
import pathlib
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
MOCK = ROOT / "tests/e2e/mock.py"
PAGE = b"<!doctype html><title>sdich fixture probe</title><p>Sample page</p>"
REQUEST = b'{"model":"mock","messages":[{"content":"fixture"}]}'


class PageHandler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("content-length", str(len(PAGE)))
        self.end_headers()
        self.wfile.write(PAGE)

    def log_message(self, *_):
        pass


def loopback_open(url, data=None):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    return opener.open(url, data=data, timeout=3)


def observed_server(server_type, handler):
    lookups = []
    originals = {name: getattr(socket, name) for name in ("getfqdn", "gethostbyaddr")}

    def record(name):
        def lookup(*args, **kwargs):
            lookups.append(name)
            return originals[name](*args, **kwargs)
        return lookup

    for name in originals:
        setattr(socket, name, record(name))
    try:
        server = server_type(("127.0.0.1", 0), handler)
    finally:
        for name, original in originals.items():
            setattr(socket, name, original)
    return server, lookups


def page_server():
    server, lookups = observed_server(http.server.ThreadingHTTPServer, PageHandler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        with loopback_open(f"http://127.0.0.1:{server.server_port}/") as response:
            ok = response.status == 200 and b"Sample page" in response.read()
        return {"fixture": "page", "bind_lookups": lookups, "request_ok": ok}, server
    except BaseException:
        server.shutdown()
        server.server_close()
        thread.join(timeout=3)
        raise


def reserve_mock_port():
    reservation = socket.socket()
    reservation.bind(("127.0.0.1", 0))
    return reservation, reservation.getsockname()[1]


def mock_server():
    with tempfile.TemporaryDirectory() as work:
        reservation, port = reserve_mock_port()
        wrapper = """import runpy, socket, sys
for name in ("getfqdn", "gethostbyaddr"):
    original = getattr(socket, name)
    def record(*args, _name=name, _original=original, **kwargs):
        print("BIND_LOOKUP " + _name, flush=True)
        return _original(*args, **kwargs)
    setattr(socket, name, record)
script, port, work = sys.argv[1:]
sys.argv = [script, port, work]
runpy.run_path(script, run_name="__main__")
"""
        reservation.close()
        process = subprocess.Popen(
            [sys.executable, "-c", wrapper, str(MOCK), str(port), work],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        reservation.close()
        try:
            deadline = time.monotonic() + 3
            while True:
                request = urllib.request.Request(
                    f"http://127.0.0.1:{port}/v1/chat/completions",
                    data=REQUEST,
                    headers={"Content-Type": "application/json"},
                )
                try:
                    with loopback_open(request.full_url, data=request.data) as response:
                        result = json.load(response)
                    break
                except OSError:
                    if process.poll() is not None or time.monotonic() >= deadline:
                        _, stderr = process.communicate(timeout=3)
                        raise RuntimeError(f"translation mock exited before responding: {stderr}")
                    time.sleep(0.02)
            ok = result["choices"][0]["message"]["content"] == "[dịch] fixture"
            process.terminate()
            stdout, _ = process.communicate(timeout=3)
            lookups = [line.removeprefix("BIND_LOOKUP ") for line in stdout.splitlines() if line.startswith("BIND_LOOKUP ")]
            return {"fixture": "mock", "bind_lookups": lookups, "request_ok": ok}
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=3)
            if process.stdout:
                process.stdout.close()
            if process.stderr:
                process.stderr.close()


def main(selection):
    if selection not in {"page", "mock", "both"}:
        raise SystemExit("usage: fixture_probe.py [page|mock|both]")
    page = None
    server = None
    try:
        if selection in {"page", "both"}:
            page, server = page_server()
            print(json.dumps(page), flush=True)
        if selection in {"mock", "both"}:
            mock = mock_server()
            print(json.dumps(mock), flush=True)
        return all(result["request_ok"] for result in (page, mock if selection in {"mock", "both"} else None) if result is not None)
    finally:
        if server is not None:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    raise SystemExit(0 if main(sys.argv[1] if len(sys.argv) > 1 else "both") else 1)
