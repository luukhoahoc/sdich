"""An OpenAI-compatible provider for the end-to-end tests.

The delay in seconds is read from the file given as the second argument before each answer.
"""

import http.server
import json
import pathlib
import sys
import time

port, delay_file = int(sys.argv[1]), pathlib.Path(sys.argv[2])


class Handler(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["content-length"])))
        source = request["messages"][-1]["content"]
        time.sleep(float(delay_file.read_text()))
        self.answer({"choices": [{"message": {"content": f"[dịch] {source}"}}]})

    def do_GET(self):
        self.answer({"data": [{"id": "mock"}]})

    def answer(self, value):
        body = json.dumps(value).encode()
        self.send_response(200)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
