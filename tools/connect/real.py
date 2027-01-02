"""Atlas's own server/atlas_connect.py, alone behind a small server: for tools/nas-try-connect.sh. With atlas_mix.py
beside it, it keeps the Daily mix too, and for it the day is always Dec 16, 2026.

/test/again starts it anew, as when Atlas is started again. /test/down?for=3 has it answer 502 for so many seconds, as Tailscale does while Atlas is away.
"""
import datetime
import importlib.util
import json
import os
import sys
import tempfile
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

spec = importlib.util.spec_from_file_location("atlas_connect", "/atlas/atlas_connect.py")
atlas_connect = importlib.util.module_from_spec(spec)
spec.loader.exec_module(atlas_connect)
state = {"connect": atlas_connect.Connect(), "down": 0.0}
mixes = None
if os.path.exists("/atlas/atlas_mix.py"):
    sys.path.insert(0, "/atlas")
    import atlas_mix
    NOON = datetime.datetime(2026, 12, 16, 12, tzinfo=datetime.timezone.utc).timestamp()
    mixes = atlas_mix.Mixes(tempfile.mkdtemp(), lambda mark: state["connect"].mix_is(mark), print, lambda: NOON)


def again():
    """Another one from now on. The questions that were open at the old one are cut off, as they are when a program ends."""
    old, state["connect"] = state["connect"], atlas_connect.Connect()
    with old.changed:
        old.news()


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *what):
        pass

    def says(self, code, what):
        body = json.dumps(what).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        at, q = urlsplit(self.path), {}
        q = {k: v[0] for k, v in parse_qs(at.query).items()}
        if at.path == "/test/again":
            again()
            return self.says(200, {})
        if at.path == "/test/down":
            state["down"] = time.monotonic() + float(q["for"])
            again()
            return self.says(200, {})
        if time.monotonic() < state["down"]:
            return self.says(502, {})
        if at.path == "/api/daily-mix":
            return self.says(*(mixes.view(q.get("day", "")) if mixes else (404, {"error": "not found"})))
        if at.path == "/api/connect/queue":
            return self.says(*state["connect"].queue(q.get("device", "")))
        whole = lambda k, other: int(q[k]) if q.get(k, "").isdigit() else other
        connect = state["connect"]
        told = connect.listen(q.get("device", ""), q.get("boot", ""), whole("since", 0), whole("after", 0), whole("wait", 25))
        self.says(*told if connect is state["connect"] else (502, {}))

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        if time.monotonic() < state["down"]:
            return self.says(502, {})
        if self.path == "/api/daily-mix":
            return self.says(*(mixes.post(json.loads(body)) if mixes else (404, {"error": "not found"})))
        code, told = state["connect"].post(self.path.rsplit("/", 1)[1], json.loads(body))
        if code != 200:
            print(self.path, code, told, flush=True)
        self.says(code, told)


server = ThreadingHTTPServer(("0.0.0.0", int(sys.argv[1])), Handler)
server.daemon_threads = True
server.serve_forever()
