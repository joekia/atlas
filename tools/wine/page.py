"""Drives the page of a running ATLAS for Windows through the port of its browser, which tools/nas-try-windows.sh builds in.
Plain Python, because the image it runs in has nothing else: a small web socket, and the few calls that are needed."""
import base64
import json
import os
import socket
import struct
import time
import urllib.request

PORT = 9222


class Page:
    """The large window's page, or with "mini" the mini player's."""

    def __init__(self, which="main"):
        for _ in range(60):
            try:
                there = json.load(urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json", timeout=5))
            except OSError:
                there = []
            found = [one for one in there if one["type"] == "page" and "tauri.localhost" in one["url"] and ("mini.html" in one["url"]) == (which == "mini")]
            if found:
                break
            time.sleep(1)
        else:
            raise SystemExit(f"there is no page to drive: {which}")
        path = "/" + found[0]["webSocketDebuggerUrl"].split("/", 3)[3]
        self.line = socket.create_connection(("127.0.0.1", PORT), timeout=60)
        self.asked = 0
        key = base64.b64encode(os.urandom(16)).decode()
        self.line.sendall(f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n".encode())
        self.left = b""
        while b"\r\n\r\n" not in self.left:
            self.left += self.line.recv(4096)
        self.left = self.left.split(b"\r\n\r\n", 1)[1]

    def take(self, count):
        while len(self.left) < count:
            got = self.line.recv(1 << 16)
            if not got:
                raise EOFError("the page is gone")
            self.left += got
        out, self.left = self.left[:count], self.left[count:]
        return out

    def hear(self):
        whole = b""
        while True:
            first, size = self.take(2)
            size &= 127
            if size == 126:
                size = struct.unpack(">H", self.take(2))[0]
            elif size == 127:
                size = struct.unpack(">Q", self.take(8))[0]
            whole += self.take(size)
            if first & 128:
                return json.loads(whole)

    def ask(self, method, **given):
        self.asked += 1
        data = json.dumps({"id": self.asked, "method": method, "params": given}).encode()
        mask = os.urandom(4)
        if len(data) < 126:
            head = bytes([129, 128 | len(data)])
        elif len(data) < 65536:
            head = bytes([129, 254]) + struct.pack(">H", len(data))
        else:
            head = bytes([129, 255]) + struct.pack(">Q", len(data))
        self.line.sendall(head + mask + bytes(one ^ mask[at & 3] for at, one in enumerate(data)))
        while True:
            told = self.hear()
            if told.get("id") == self.asked:
                if "error" in told:
                    raise RuntimeError(told["error"])
                return told["result"]

    def js(self, code):
        got = self.ask("Runtime.evaluate", expression=code, awaitPromise=True, returnByValue=True)
        if "exceptionDetails" in got:
            raise RuntimeError(got["exceptionDetails"].get("exception", {}).get("description") or got["exceptionDetails"])
        return got["result"].get("value")

    def wait(self, code, seconds=20):
        """Until the code gives something. A page that is not loaded yet has none of the names in it."""
        until = time.time() + seconds
        while time.time() < until:
            try:
                if self.js(f"Boolean({code})"):
                    return True
            except RuntimeError:
                pass
            time.sleep(0.2)
        return False

    def shot(self, path):
        with open(path, "wb") as picture:
            picture.write(base64.b64decode(self.ask("Page.captureScreenshot", format="png")["data"]))

    def click(self, css):
        x, y = self.js(f"(() => {{ const at = document.querySelector({json.dumps(css)}).getBoundingClientRect(); return [at.x + at.width / 2, at.y + at.height / 2]; }})()")
        for kind in ("mousePressed", "mouseReleased"):
            self.ask("Input.dispatchMouseEvent", type=kind, x=x, y=y, button="left", clickCount=1)

    def write(self, css, words):
        self.click(css)
        self.js(f"document.querySelector({json.dumps(css)}).select()")
        self.ask("Input.insertText", text=words)
