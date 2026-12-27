"""An OpenAI-compatible provider for the end-to-end tests.

The argument after the port is a directory. The server reads these files there before each answer:
`delay` (seconds), `status` (an HTTP status for translations), `models` (one name per line) and
`models-status` (an HTTP status for the list).
It adds the model, the instructions and the text of each translation to `requests`.
"""

import http.server
import json
import pathlib
import sys
import time

port, work = int(sys.argv[1]), pathlib.Path(sys.argv[2])


def read(name, default):
    file = work / name
    return file.read_text().strip() if file.exists() else default


class Handler(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["content-length"])))
        source = request["messages"][-1]["content"]
        with (work / "requests").open("a") as log:
            entry = {"model": request["model"], "prompt": request["messages"][0]["content"], "text": source}
            log.write(json.dumps(entry) + "\n")
        time.sleep(float(read("delay", "0")))
        self.answer({"choices": [{"message": {"content": f"[dịch] {source}"}}]}, int(read("status", "200")))

    def do_GET(self):
        names = read("models", "mock").split()
        self.answer({"data": [{"id": name} for name in names]}, int(read("models-status", "200")))

    def answer(self, value, status=200):
        body = json.dumps(value).encode()
        self.send_response(status)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
