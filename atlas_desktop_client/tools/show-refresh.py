#!/usr/bin/env python3
"""ATLAS's pages in an ordinary browser, with made-up music, to draw the design refresh in (docs/REFRESH.md).

    python3 tools/show-refresh.py            then open http://localhost:4173/
    python3 tools/show-refresh.py 5000       on another port

The new look is on. http://localhost:4173/?old shows today's look beside it, and /mini.html the mini player. A change to a
stylesheet shows when the page is loaded again. It needs nothing but Python and reaches nothing but this computer: the music,
the covers and every answer come from tools/pages/fake.js and from here.
"""
import colorsys, http.server, mimetypes, os, sys, urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
UI = os.path.realpath(os.path.join(HERE, "..", "app", "ui"))
# Before every script of the page: which look, and then the pretend other half of ATLAS.
FIRST = """localStorage.setItem("design-refresh", location.search === "?old" ? "off" : "on");
localStorage.setItem("news-seen", "999");
sessionStorage.setItem("fake-update", JSON.stringify({ state: "current", canary: true, running: 14 }));
"""


def cover(words):
    """One flat colour and a square, made from the id."""
    turn = sum(ord(letter) * (at + 7) * 31 for at, letter in enumerate(words)) % 360 / 360
    paint = lambda turn, light, strong: "#" + "".join("%02x" % round(part * 255) for part in colorsys.hls_to_rgb(turn % 1, light, strong))
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="800" height="800"><rect width="800" height="800" fill="{paint(turn, .3, .35)}"/><rect x="180" y="180" width="440" height="440" fill="{paint(turn + .11, .55, .45)}"/></svg>'


class Pages(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        path = urllib.parse.unquote(urllib.parse.urlparse(self.path).path)
        name = "index.html" if path == "/" else path.lstrip("/")
        file = os.path.realpath(os.path.join(UI, name))
        if path == "/fake-first.js":
            with open(os.path.join(HERE, "pages", "fake.js"), encoding="utf-8") as held:
                return self.give("text/javascript", FIRST + held.read())
        if file.startswith(UI + os.sep) and os.path.isfile(file):
            with open(file, "rb") as held:
                body = held.read()
            if name.endswith(".html"):
                body = body.replace(b"<head>", b'<head>\n  <script src="/fake-first.js"></script>', 1)
            if name == "app.js":
                body = body.replace(b'"media://localhost"', b"location.origin")
            return self.give(mimetypes.guess_type(name)[0] or "application/octet-stream", body)
        if path.split("/")[1] in ("cover", "sleeve", "face", "pick") or path.endswith(".jpg"):
            return self.give("image/svg+xml", cover(path.split("/", 2)[-1]))
        self.send_error(404)

    def give(self, kind, body):
        body = body.encode() if isinstance(body, str) else body
        self.send_response(200)
        self.send_header("Content-Type", kind + ("; charset=utf-8" if kind.startswith("text/") else ""))
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 4173
    print(f"http://localhost:{port}/  is the new look, http://localhost:{port}/?old  today's. Ctrl+C ends it.", flush=True)
    http.server.ThreadingHTTPServer(("127.0.0.1", port), Pages).serve_forever()
