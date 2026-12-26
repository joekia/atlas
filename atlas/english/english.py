"""English under foreign lyrics: the translator's own app beside Atlas (english1). It runs in the container `atlas-english`
(english/compose.yaml), which has no network at all.

Joey, Dec 26, 2026: "Yes, install it", asked about Gemma on the NAS as its own app. Which model and why: docs/english-lyrics-trial.md.

Atlas writes atlas/english/want.json: {"v", "songs": [{"key", "of", "lines": [each line once]}, ...]}, the ones somebody is
waiting for first (server/atlas_english.py). This takes them one after the other and leaves atlas/english/made/<key>.json:
{"v", "by", "of", "lines": {line: English}}. Nothing else is read or written. How it stands is in atlas/english/progress.json.

The model is only in memory while there is something to do: llama.cpp's server is started for it, and stopped two minutes later.
It works only while Atlas says so: atlas/english/go is touched twice a minute while nothing plays. When that stops, or a file
atlas/english/hold is younger than five minutes, a song that is under way is dropped and done again later.

What a song says never goes to the log. Standard library only. Tests: tests/test_english_lyrics.py.
"""
import json
import os
import signal
import subprocess
import time
import urllib.request

WORK = os.environ.get("ENGLISH_WORK", "/work")
MODEL = os.environ.get("ENGLISH_MODEL", "/model/gemma-4-E4B-it-Q4_0.gguf")
SERVER = os.environ.get("ENGLISH_SERVER", "/app/llama-server").split()
BY = "Gemma 4 E4B"
THREADS = os.environ.get("ENGLISH_THREADS", "6")
PORT = int(os.environ.get("ENGLISH_PORT", "8080"))
GO, HOLD, REST, TRIES = 90, 300, 120, 3
NAMES = {"ja": "Japanese", "zh": "Chinese", "ru": "Russian", "sv": "Swedish", "es": "Spanish", "fr": "French"}
PROMPT = ("These are all the lines of one song in %s, numbered. Translate each line into plain, natural English that says what the line says, "
          "with the rest of the song in mind: who is speaking, what a word refers to, idioms by their meaning. Do not add anything that is not there and do not make it rhyme. "
          "Keep one English line for each numbered line, never merge or move them. A line that is already in English stays as it is.\n\n%s")


def log(*a):
    print(time.strftime("%F %T"), *a, flush=True)


def read(name, default=None):
    try:
        with open(os.path.join(WORK, name), encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def write(name, what):
    path = os.path.join(WORK, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(what, f, ensure_ascii=False)
    os.replace(path + ".tmp", path)


def age(name):
    try:
        return time.time() - os.path.getmtime(os.path.join(WORK, name))
    except OSError:
        return float("inf")


def may():
    return age("go") < GO and age("hold") > HOLD


# ---------------------------------------------------------------- the model

class Dropped(Exception):
    pass


class Model:
    def __init__(self):
        self.p, self.used = None, 0.0

    def start(self):
        if self.p and self.p.poll() is None:
            return
        log("the model is loading")
        self.p = subprocess.Popen([*SERVER, "-m", MODEL, "-t", THREADS, "-c", "8192", "-np", "1", "--host", "127.0.0.1", "--port", str(PORT),
                                   "--jinja", "--no-ui", "--cache-ram", "0"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, preexec_fn=lambda: os.nice(19))
        end = time.time() + 300
        while time.time() < end:
            if self.p.poll() is not None:
                raise OSError("the model stopped while it was loading (%s)" % self.p.returncode)
            try:
                with urllib.request.urlopen("http://127.0.0.1:%d/health" % PORT, timeout=5) as r:
                    if r.status == 200:
                        self.used = time.time()
                        return
            except OSError:
                pass
            time.sleep(1)
        self.stop()
        raise OSError("the model didn't load")

    def stop(self):
        if self.p and self.p.poll() is None:
            self.p.terminate()
            try:
                self.p.wait(20)
            except subprocess.TimeoutExpired:
                self.p.kill()
                self.p.wait()
            log("the model is out of memory")
        self.p = None

    def ask(self, body, may_go_on):
        """The answer's text. It comes in pieces, so that it can be dropped: closing the line stops the model."""
        self.start()
        req = urllib.request.Request("http://127.0.0.1:%d/v1/chat/completions" % PORT, json.dumps(dict(body, stream=True)).encode(), {"Content-Type": "application/json"})
        out, looked, why = [], time.time(), None
        # Before the first piece the song is read, which takes a while.
        with urllib.request.urlopen(req, timeout=600) as r:
            for line in r:
                if time.time() - looked > 2:
                    looked = time.time()
                    if not may_go_on():
                        raise Dropped()
                if not line.startswith(b"data: ") or line.strip() == b"data: [DONE]":
                    continue
                for choice in json.loads(line[6:]).get("choices") or []:
                    out.append((choice.get("delta") or {}).get("content") or "")
                    why = choice.get("finish_reason") or why
        self.used = time.time()
        if why != "stop":
            raise ValueError("the answer has no end")
        return "".join(out)


# ---------------------------------------------------------------- one song

def grammar(count):
    """An answer has a field for every line, in order, and no room for anything else. Written as models write it, with a space
    after the colon: without one it began every line with a comma."""
    return ("root ::= \"{\" " + " \", \" ".join('"\\"%d\\": " text' % (n + 1) for n in range(count)) + " \"}\"\n"
            'text ::= "\\"" ([^"\\\\\\x00-\\x1F] | "\\\\" ["\\\\/bfnrt])* "\\""\n')


def translate(model, song, may_go_on=may):
    """{line: English} of a song."""
    lines = song["lines"]
    text = "\n".join("%d. %s" % (n + 1, line) for n, line in enumerate(lines))
    answer = model.ask({"messages": [{"role": "user", "content": PROMPT % (NAMES[song["of"]], text)}], "temperature": 0, "grammar": grammar(len(lines)),
                        "max_tokens": 200 + sum(20 + 2 * len(line) for line in lines), "chat_template_kwargs": {"enable_thinking": False}}, may_go_on)
    told = json.loads(answer)
    if sorted(told) != sorted(str(n + 1) for n in range(len(lines))):
        raise ValueError("the answer has other lines")
    if sum(told[n][:1] in ",:;" and not line.startswith(told[n][:1]) for n, line in ((str(n + 1), line) for n, line in enumerate(lines))) * 3 > len(lines):
        raise ValueError("the lines begin with what doesn't belong to them")
    return {line: " ".join(told[str(n + 1)].split()) for n, line in enumerate(lines)}


# ---------------------------------------------------------------- the work

def todo(failed):
    want = read("want.json") or {}
    out = []
    for song in want.get("songs") or []:
        key = song.get("key") or ""
        if key.isalnum() and song.get("of") in NAMES and song.get("lines") and failed.get(key, 0) < TRIES \
                and not os.path.exists(os.path.join(WORK, "made", key + ".json")):
            out.append((song, want.get("v")))
    return out


def step(model, failed):
    """One song. True when there may be more to do right away."""
    left = todo(failed)
    go = may()
    told = {"left": len(left), "state": "working" if left and go else "waiting" if left else "done", "failed": sum(n >= TRIES for n in failed.values())}
    before = read("progress.json") or {}
    if time.time() - before.get("at", 0) > 300 or told != {k: before.get(k) for k in told}:
        write("progress.json", dict(told, at=int(time.time())))
    if not left or not go:
        if time.time() - model.used > REST or not go:
            model.stop()
        return False
    song, v = left[0]
    began = time.time()
    try:
        model.start()
        lines = translate(model, song)
    except Dropped:
        log("something plays, so this waits")
        model.stop()
        return False
    except Exception as e:
        failed[song["key"]] = failed.get(song["key"], 0) + 1
        log("a song didn't work:", song["key"], type(e).__name__, e if isinstance(e, OSError) else "")
        model.stop()
        return True
    write("made/%s.json" % song["key"], {"v": v, "by": BY, "of": song["of"], "lines": lines})
    log("made %s: %s, %d lines in %d s, %d to go" % (song["key"], song["of"], len(lines), time.time() - began, len(left) - 1))
    return True


def main():
    model, failed = Model(), {}
    for one in (signal.SIGTERM, signal.SIGINT):
        signal.signal(one, lambda *a: (model.stop(), os._exit(0)))
    log("ready; by", BY)
    while True:
        try:
            more = step(model, failed)
        except Exception as e:
            log("couldn't go on:", type(e).__name__, e if isinstance(e, OSError) else "")
            more = False
        time.sleep(1 if more else 10)


if __name__ == "__main__":
    main()
