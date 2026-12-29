#!/usr/bin/env python3
"""Probe actual local test servers without opening or controlling a window.

Run with: python3 tests/macos/fixture_probe.py [page|mock|both]
Only loopback sockets are used; output contains lookup function names and fixture results.
"""

import http.server
import json
import os
import pathlib
import select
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


def mock_server():
    with tempfile.TemporaryDirectory() as work:
        wrapper = """import http.server, runpy, socket, sys
for name in ("getfqdn", "gethostbyaddr"):
    original = getattr(socket, name)
    def record(*args, _name=name, _original=original, **kwargs):
        print("BIND_LOOKUP " + _name, flush=True)
        return _original(*args, **kwargs)
    setattr(socket, name, record)
script, work = sys.argv[1:]
original = http.server.ThreadingHTTPServer
class ReadyServer(original):
    def __init__(self, address, handler):
        super().__init__((address[0], 0), handler)
        print("READY_PORT " + str(self.server_port), flush=True)
http.server.ThreadingHTTPServer = ReadyServer
sys.argv = [script, "0", work]
runpy.run_path(script, run_name="__main__")
"""
        process = subprocess.Popen(
            [sys.executable, "-c", wrapper, str(MOCK), work],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            bufsize=1,
        )
        lookups = []
        pending = bytearray()
        try:
            deadline = time.monotonic() + 3
            port = None
            fd = process.stdout.fileno()
            while time.monotonic() < deadline:
                ready, _, _ = select.select([fd], [], [], max(0, deadline - time.monotonic()))
                if not ready:
                    break
                chunk = os.read(fd, 4096)
                if not chunk:
                    break
                pending.extend(chunk)
                while b"\n" in pending:
                    raw_line, _, remainder = pending.partition(b"\n")
                    pending[:] = remainder
                    line = raw_line.decode("utf-8", errors="replace")
                    if line.startswith("BIND_LOOKUP "):
                        lookups.append(line.removeprefix("BIND_LOOKUP ").strip())
                    elif line.startswith("READY_PORT "):
                        port = int(line.removeprefix("READY_PORT "))
                        break
                if port is not None:
                    break
                if process.poll() is not None:
                    break
            if port is None:
                names = ", ".join(lookups) if lookups else "none"
                raise RuntimeError(f"translation mock did not report a bound port; bind lookups: {names}")
            request = urllib.request.Request(
                f"http://127.0.0.1:{port}/v1/chat/completions",
                data=REQUEST,
                headers={"Content-Type": "application/json"},
            )
            with loopback_open(request.full_url, data=request.data) as response:
                result = json.load(response)
            ok = result["choices"][0]["message"]["content"] == "[dịch] fixture"
            return {"fixture": "mock", "bind_lookups": lookups, "request_ok": ok}
        finally:
            if process.poll() is None:
                process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=3)
            if process.stdout:
                process.stdout.close()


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
