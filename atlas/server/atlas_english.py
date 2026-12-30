"""English under foreign lyrics (english1): which songs need it, what is made already, and what to say to a player.

Joey, Dec 25, 2026: "can we bundle the Lyric search with adding english translation in the lyrics?", and on Dec 26 "Yes, install it"
about the translator. It is an app of its own on the NAS without a network, `atlas-english` (english/english.py): a small language
model that gets the whole song. Which one and how good it is, line by line: docs/english-lyrics-trial.md. Song files and their tags
are never touched.

GET api/english              {"made", "left", "state": "working" | "waiting" | "done" | "away", "languages": [...]}
POST api/english {"id": Navidrome's, "lines": [the song's lines]}: {"of", "state", "by", "lines"}
  "made"     "by" is the model, "lines" the English or null for each line that was sent: null for a line that is in English already
  "waiting"  it is made some time; the song goes first
  "none"     the song is in English, or in a language that wasn't good enough or wasn't tried
  Never slow: nothing is made while a player waits.

Only the languages that were tried and passed: LANGUAGES. Hindi and Arabic weren't tried, and Cantonese is not Mandarin.

It is made ahead for the lyrics that Navidrome keeps (atlas_words has them), one entry for each different text: the same song on two
albums is made once, and lyrics that somebody changed are made again. atlas/english/want.json says what is to be made,
atlas/english/made/ is what was. While nothing plays, atlas/english/go is touched twice a minute: the translator works only then.

Tests: tests/test_english_lyrics.py.
"""
import collections
import hashlib
import json
import os
import re
import threading
import time
import urllib.request

import atlas_readings

V = 1                       # raise it when another model or another way of asking makes better lines: all are made again
MOST_LINES, LONGEST = 2000, 500      # what may be sent, as for the readings
LINES, SIGNS = 130, 6000             # what the model can hold at once: different lines, and letters
ASKED = 50                           # songs somebody waits for that are kept in front
NAMES = {"ja": "Japanese", "zh": "Chinese", "ru": "Russian", "sv": "Swedish", "es": "Spanish", "fr": "French"}
LANGUAGES = tuple(NAMES)

# Little words that say which language it is. None of them is an English word, or a word of another language here that is told apart by it.
LITTLE = {
    "es": "que el los las una por para mi tu te lo pero como más es se yo mí tú él ella está estoy eres soy hay muy sin cuando porque todo todos nada quiero tengo tiene vamos esta este eso ese con del al ya le nos aquí allá sí qué dónde siempre nunca vida amor corazón",
    "fr": "je tu il elle nous vous ils elles le les des une et est pas que qui dans pour mon ma mes ton ta tes son sa ses sur avec ça c'est j'ai t'es suis sont mais où quand comme plus tout tous rien jamais toujours moi toi être avoir fait ne n'est qu'il au aux du",
    "sv": "jag och är det inte att som en på med mig dig för har vi den så ett av du han hon till kan ska vill var när där här om bara mitt min din ditt dina mina allt alla ingen inget nu från ut upp ner igen sig oss er vad vem",
    "pt": "não você eu uma com meu minha pra é são muito mais isso ela ele nós está estou tudo nada quando porque também já só aqui coração",
    "it": "che non di il gli una per mi ti sono con come ma io del della è perché più tutto niente anche questo quello sei siamo hai ho c'è nel",
    "de": "ich du und der die das nicht ist ein eine wir mit mir dich es auf zu den wie nur sie er mein dein kein auch wenn aber noch für von dem sind bin hast habe",
    "nl": "ik je het een en van niet dat is de wat maar zijn mijn jij wij voor naar ook nog geen",
    "en": "the you i to and my it in of that is your be we don't i'm you're it's what with this for are all but so not they when just like can no do was have if she he her his there from out up down get got know see never gonna wanna yeah oh baby one now go come will would could let's say said who how where why then than been",
}
LITTLE = {of: frozenset(words.split()) for of, words in LITTLE.items()}
WORD = re.compile(r"[^\W\d_]+(?:['’][^\W\d_]+)?")


def words_of(line):
    return [w.lower().replace("’", "'") for w in WORD.findall(line)]


def hits(line):
    """How many little words of each language a line has."""
    words = words_of(line)
    return {of: sum(w in little for w in words) for of, little in LITTLE.items()}


def sort_out(lines):
    """(the language of a song, whether each line is in it): "" when there is nothing to translate."""
    lines = [atlas_readings.plain(line) for line in lines]
    counts = [atlas_readings.count(line) for line in lines]
    all_ = collections.Counter()
    for one in counts:
        all_.update(one)
    foreign = sum(all_.values())
    if foreign:
        text = "\n".join(lines)
        signs = all_["kana"] + all_["han"]
        most = max(all_, key=all_.get)
        if most in ("kana", "han"):
            of = "ja" if all_["kana"] * 10 >= signs else "yue" if sum(c in atlas_readings.CANTONESE for c in text) * 50 > all_["han"] else "zh"
        elif most == "cyrillic":
            of = atlas_readings.cyrillic_of(text)
        else:
            of = {"hangul": "ko", "greek": "el"}[most]
        theirs = [bool(sum(one.values())) for one in counts]
        return (of, theirs) if sum(theirs) >= 2 else ("", [])
    told = [hits(line) for line in lines]
    others = [of for of in LITTLE if of != "en"]
    # A language is only there when lines are clearly in it: "no" and "me" are in every song.
    clear = {of: sum(h[of] >= 2 and h[of] > h["en"] and h[of] == max(h[o] for o in others) for h in told) for of in others}
    of = max(others, key=lambda o: (clear[o], sum(h[o] for h in told)))
    if clear[of] < 3:
        return "", []
    different = {w for line, h in zip(lines, told) if h[of] > h["en"] for w in words_of(line) if w in LITTLE[of]}
    if len(different) < 5:
        return "", []
    theirs = []
    mostly = clear[of] * 3 >= sum(bool(words_of(line)) for line in lines)
    for line, h in zip(lines, told):
        some = bool(words_of(line))
        theirs.append(some and (h[of] > h["en"] or h[of] == h["en"] and mostly))
    return of, theirs


def key_of(lines):
    return hashlib.sha256(("%d\n" % V + "\n".join(lines)).encode("utf-8")).hexdigest()[:24]


def asked_for(lines):
    """(the language, what is sent to the translator, its key), or None."""
    lines = [" ".join(line.split())[:LONGEST] for line in lines]
    of, theirs = sort_out(lines)
    each = list(dict.fromkeys(line for line in lines if line))
    if of not in LANGUAGES or len(each) > LINES or sum(map(len, each)) > SIGNS:
        return of, None, None
    return of, each, key_of(each)


class English:
    def __init__(self, home, words, playing=None, log=print):
        """words: atlas_words.Words. playing(): whether something plays now; raises OSError or ValueError when nobody can tell."""
        self.dir, self.words, self.playing, self.log = os.path.join(home, "english"), words, playing or self.at_doctor, log
        self.lock, self.asked, self.songs, self.keys, self.seen, self.kick = threading.Lock(), [], {}, {}, None, threading.Event()

    @staticmethod
    def at_doctor():
        with urllib.request.urlopen(os.environ.get("ATLAS_DOCTOR_URL", "http://127.0.0.1:8020/doctor") + "/api/playing", timeout=10) as r:
            told = json.loads(r.read())
        if not told.get("ok"):
            raise ValueError("Doctor can't see what plays")
        return any(p.get("state") == "playing" for p in told.get("players") or [])

    def path(self, *names):
        return os.path.join(self.dir, *names)

    def made(self, key):
        try:
            with open(self.path("made", key + ".json"), encoding="utf-8") as f:
                told = json.load(f)
            return told if isinstance(told.get("lines"), dict) else None
        except (OSError, ValueError, AttributeError):
            return None

    # -------- ahead

    def look(self):
        """Which of the library's songs need it. {key: (language, lines)}"""
        if time.time() - self.words.looked > 300:      # nobody else looks for new songs until somebody searches
            self.words.start()
        songs = self.words.songs
        if songs is None or songs is self.seen:
            return
        found, keys = {}, {}
        for s in list(songs.values()):
            if s.lines:
                of, each, key = asked_for(s.lines)
                if key:
                    found[key], keys[s.id] = (of, each), (of, each, key)
        self.songs, self.keys, self.seen = found, keys, songs

    def tell_the_search(self):
        """The search looks in the English too, once it is there."""
        for s in list((self.words.songs or {}).values()):
            if s.lines and s.english is None:
                _, _, key = self.keys.get(s.id) or (None, None, None)
                told = self.made(key) if key else None
                if told:
                    s.in_english(self.fit(told, s.lines))

    @staticmethod
    def fit(told, lines):
        """The English of each line, None for one that is in English already."""
        lines = [" ".join(line.split())[:LONGEST] for line in lines]
        _, theirs = sort_out(lines)
        out = []
        for line, foreign in zip(lines, theirs):
            english = told["lines"].get(line) if foreign else None
            out.append(english if isinstance(english, str) and english and english.casefold() != line.casefold() else None)
        return out

    def write(self):
        """want.json: what isn't made yet, the ones somebody waits for first."""
        with self.lock:
            asked = list(self.asked)
        rows, had = [], set()
        for key, of, each in asked + [(key, of, each) for key, (of, each) in self.songs.items()]:
            if key not in had and not os.path.exists(self.path("made", key + ".json")):
                had.add(key)
                rows.append({"key": key, "of": of, "lines": each})
        with self.lock:
            self.asked = [a for a in self.asked if a[0] in had]
        what = json.dumps({"v": V, "songs": rows}, ensure_ascii=False)
        os.makedirs(self.path("made"), exist_ok=True)
        try:
            with open(self.path("want.json"), encoding="utf-8") as f:
                if f.read() == what:
                    return
        except OSError:
            pass
        with open(self.path("want.json.tmp"), "w", encoding="utf-8") as f:
            f.write(what)
        os.replace(self.path("want.json.tmp"), self.path("want.json"))

    def beat(self):
        """Say that the translator may work, when nothing plays."""
        try:
            if self.playing():
                return False
        except (OSError, ValueError):
            return False
        os.makedirs(self.dir, exist_ok=True)
        with open(self.path("go"), "w") as f:
            f.write("%d" % time.time())
        return True

    def loop(self):
        looked = 0
        while True:
            try:
                if time.time() - looked > 300 or self.kick.is_set() or self.seen is not self.words.songs:
                    self.kick.clear()
                    looked = time.time()
                    self.look()
                    self.write()
                    self.tell_the_search()
                if self.left():
                    self.beat()
            except Exception as e:
                self.log("english lyrics:", repr(e))
            self.kick.wait(30)

    def left(self):
        try:
            with open(self.path("want.json"), encoding="utf-8") as f:
                rows = json.load(f)["songs"]
        except (OSError, ValueError, KeyError):
            return 0
        return sum(not os.path.exists(self.path("made", row["key"] + ".json")) for row in rows)

    # -------- a player

    def view(self):
        try:
            with open(self.path("progress.json"), encoding="utf-8") as f:
                p = json.load(f)
            state = p["state"] if time.time() - p["at"] < 1200 else "away"
        except (OSError, ValueError, KeyError, TypeError):
            state = "away"
        try:
            made = sum(name.endswith(".json") for name in os.listdir(self.path("made")))
        except OSError:
            made = 0
        return {"made": made, "left": self.left(), "state": state, "languages": list(LANGUAGES)}

    def post(self, body):
        """(status, body)."""
        lines = body.get("lines") if isinstance(body, dict) else None
        if not isinstance(lines, list) or len(lines) > MOST_LINES or not all(isinstance(line, str) and len(line) <= LONGEST for line in lines):
            return 400, {"error": "Send the lines of one song."}
        of, each, key = asked_for(lines)
        nothing = {"of": of or "en", "state": "none", "by": None, "lines": [None] * len(lines)}
        if not key:
            return 200, nothing
        told = self.made(key)
        if told is None:
            with self.lock:
                self.asked = ([(key, of, each)] + [a for a in self.asked if a[0] != key])[:ASKED]
            self.kick.set()
            return 200, dict(nothing, state="waiting")
        out = self.fit(told, lines)
        return 200, {"of": of, "state": "made", "by": told.get("by"), "lines": out}
