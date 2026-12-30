"""Finding a song by a line of its words, for the players (lyricfind1): GET api/lyrics/search?q=...&by=nd.

Joey, Dec 25, 2026: "When is the lyric search going to happen?" Atlas's own page searches beets' lyrics and answers with
beets' ids (api_lyrics_search in atlas.py; that stays as it is). A player knows Navidrome's ids, and wants the moment in
the song too. Navidrome keeps the words that are in the files with their times, so this reads those.

  words   What is sung, as it is written. Capitals, accents, apostrophes and punctuation don't count. In Japanese, Chinese
          and Korean spaces don't count either, and neither does hiragana or katakana.
  english What it says in English, once that is made (atlas_english). Only with &english=1, and in a list of its own
          (englist1): "love" is sung in 1,100 songs, so among those, 40 at most, nobody would ever see one.
  sound   How it sounds in our letters (atlas_readings): "machibouke" finds 待ちぼうけ. Spaces and long vowels don't
          count, so toukyou, tokyo and tōkyō are one. A find starts where a word starts, or every song would have "tan".

The order: the phrase as whole words, the phrase as somebody is still typing it, the phrase within a word, the phrase by
its sound, and then songs that have all the words near each other but not in a row. Within each, songs whose words have
times come first: a file can have a page of a novel for its lyrics.
With &english=1 a song is still in one list only: the phrase as it is sung, the phrase in its English (as whole words or as
somebody is still typing it), its sound, the words near each other as sung, and last the words near each other in its
English, for a translation rarely has somebody's exact words in a row.

Everything is worked out ahead. The index is made when Atlas starts and looked over again when somebody searches and it is
over a minute old: then only songs that Navidrome changed are read again, beside the search and not before it. The
readings take a tenth of a second a song, so they are kept in lyric-sounds.json, by what was read and by which dictionary.

Answer: {"q", "total", "results": [{"id": Navidrome's, "title", "artist", "album", "line", "prev", "next", "at": seconds
or null, "how": "words" | "sound", "sound": the line in our letters or null}]}, 40 at most.
With &english=1 also "english": {"total", "results"}, 40 at most, each the same with "how": "english" and "english": the line
in English. It is there and empty when nothing was found, and for a search in Japanese, Chinese or Korean signs.

Tests: tests/test_words.py.
"""
import hashlib
import json
import os
import re
import threading
import time
import unicodedata

import atlas_memory
import atlas_readings

MOST, OLD, LONG, NEAR = 40, 60, 200, 90


# ---------------------------------------------------------------- the same letters for the same words

class Letters(dict):
    """What each letter counts as, worked out the first time it comes by."""

    def __missing__(self, code):
        c = chr(code)
        if c == "\n":
            told = c
        elif c in "‘’ʼ`'":            # don't = dont
            told = ""
        elif "ァ" <= c <= "ヶ":              # katakana = hiragana; ga stays another sound than ka
            told = chr(code - 0x60)
        elif atlas_readings.is_kana(c):
            told = c
        else:                                         # Hangul comes apart, so that half a syllable finds the whole
            bare = "".join(p for p in unicodedata.normalize("NFKD", c) if unicodedata.category(p)[0] != "M")
            told = bare if bare.isalnum() else "" if not bare else " "
        self[code] = told
        return told


LETTERS = Letters()


def same(text):
    """The text as it is compared: one space between the words, none around them."""
    return " ".join(unicodedata.normalize("NFKC", text).casefold().translate(LETTERS).split())


def is_sign(c):
    return atlas_readings.is_kana(c) or atlas_readings.is_han(c) or atlas_readings.is_hangul(c)


# People write a sound in more than one way. What counts as the same, for each language.
LONG_ONES = ((re.compile("o[ou]+"), "o"), (re.compile("e[ei]+"), "e"), (re.compile("a+"), "a"), (re.compile("i+"), "i"), (re.compile("u+"), "u"))
SAME_SOUND = {
    "ja": ((re.compile("wo"), "o"), (re.compile("cch"), "tch"), (re.compile("m(?=[bp])"), "n")) + LONG_ONES,
    "zh": ((re.compile("v"), "u"),),
    "ko": (),
    "el": (),
    "ru": ((re.compile("shch"), "sch"), (re.compile("kh"), "h"), (re.compile("j"), "y"), (re.compile("y(?=[eo])"), ""), (re.compile("[iy]+"), "i")),
}
for one in ("uk", "be", "bg", "sr", "mk"):
    SAME_SOUND[one] = SAME_SOUND["ru"]


def heard(text, of):
    """How a reading is compared: without spaces, and long or short alike."""
    text = same(text).replace(" ", "").replace("\n", "")
    for pattern, to in SAME_SOUND.get(of, ()):
        text = pattern.sub(to, text)
    return text


# ---------------------------------------------------------------- one song

class Song:
    __slots__ = ("id", "seen", "title", "artist", "album", "lines", "at", "norm", "starts", "tight", "tight_starts",
                 "plain", "of", "sounds", "heard", "heard_lines", "heard_words", "english", "english_norm", "english_starts")

    def __init__(self, id_, seen, title, artist, album, lines, at):
        self.id, self.seen, self.title, self.artist, self.album, self.lines, self.at = id_, seen, title, artist, album, lines, at
        self.plain = not any(t is not None for t in at)
        norm = [same(atlas_readings.latin(line)) for line in lines]
        self.starts, self.norm = placed(norm, " ")
        self.tight = self.tight_starts = None
        if any(is_sign(c) for line in lines for c in line):
            self.tight_starts, self.tight = placed([line.replace(" ", "") for line in norm], "")
        self.of, self.sounds, self.heard, self.heard_lines, self.heard_words = "", None, None, None, None
        self.english = self.english_norm = self.english_starts = None

    def in_english(self, lines):
        """What the lines are in English (atlas_english), None for one that is in English already."""
        self.english_starts, norm = placed([same(line or "") for line in lines], " ")
        self.english, self.english_norm = lines, norm

    def reads(self, of, sounds):
        """Its lines in our letters: [[the sound of each word] or None]."""
        self.of, self.sounds = of, sounds
        text, lines, words = "", [], set()
        for line in sounds:
            lines.append(len(text))
            so_far, here = "", ""
            for word in line or ():
                before, so_far = len(here), so_far + word
                here = heard(so_far, of)
                words.add(len(text) + before)
                if before and len(here) < before + len(heard(word, of)):      # no + omoi is nomoi: its o is the one before
                    words.add(len(text) + before - 1)
            text += here
        self.heard_lines, self.heard_words = lines, words
        self.heard = text                             # last: a search looks at this one first, and may be under way


def placed(lines, between):
    """(where each line starts, the lines as one text)."""
    starts, at = [], 0
    for line in lines:
        starts.append(at)
        at += len(line) + len(between)
    return starts, between.join(lines)


def which(starts, at, lines):
    """The line that place is in. Empty lines start where the next one does."""
    low = 0
    for nth, start in enumerate(starts):
        if start > at:
            break
        if lines[nth]:
            low = nth
    return low


def lines_of(kept):
    """What Navidrome keeps ([{"synced", "offset", "line": [{"start": ms, "value"}]}]) as (lines, seconds). A song can have
    its words twice, with times and without: the ones with times."""
    sets = [one for one in json.loads(kept) if isinstance(one, dict) and any((row.get("value") or "").strip() for row in one.get("line") or ())]
    if not sets:
        return [], []
    best = max(sets, key=lambda one: bool(one.get("synced")))
    shift, lines, at = best.get("offset") or 0, [], []
    for row in best["line"]:
        for part in (row.get("value") or "").splitlines() or [""]:
            start = row.get("start")
            lines.append(part.strip())
            at.append(max(0, start - shift) / 1000 if best.get("synced") and start is not None else None)
    return lines, at


# ---------------------------------------------------------------- all of them

class Words:
    def __init__(self, db, home, readings, log=print):
        self.db, self.file, self.readings, self.log = db, os.path.join(home, "lyric-sounds.json"), readings, log
        self.songs, self.looked, self.busy = None, 0.0, threading.Lock()
        self.made = ""

    # -------- the index

    def look(self):
        """Read what Navidrome changed since the last look. One at a time."""
        if not self.busy.acquire(blocking=False):
            return
        try:
            self.looked = time.time()
            songs, old = {}, self.songs or {}
            with atlas_memory.reading(self.db) as con:
                rows = con.execute("select id, updated_at, title, artist, album from media_file where not missing order by id").fetchall()
                if not rows:
                    raise atlas_memory.Unsure("Navidrome shows no songs at all, so the last index stays.")
                for id_, changed, title, artist, album in rows:
                    seen = (changed, title, artist, album)
                    if id_ in old and old[id_].seen == seen:
                        songs[id_] = old[id_]
                        continue
                    kept = con.execute("select lyrics from media_file where id = ?", (id_,)).fetchone()
                    try:
                        lines, at = lines_of(kept[0] or "[]")
                    except (ValueError, TypeError, AttributeError, KeyError):
                        lines, at = [], []
                    songs[id_] = Song(id_, seen, title or "", artist or "", album or "", lines, at)
            if self.songs is None:                    # the words can be searched while the first readings are made
                self.songs = songs
            self.read_out([s for s in songs.values() if s is not old.get(s.id)], songs)
            if songs != old:                          # (the same one says that nothing is new: atlas_english goes by it)
                self.songs = songs
        except atlas_memory.Unsure as e:
            self.log("lyric search: %s" % e)
        finally:
            self.busy.release()

    def mark(self):
        """Which readings those are: another dictionary or another way to use it makes others."""
        if not self.made:
            sha = hashlib.sha256()
            for path in (atlas_readings.__file__, self.readings.path):
                with open(path, "rb") as f:
                    sha.update(f.read())
            self.made = sha.hexdigest()[:16]
        return self.made

    def read_out(self, new, songs):
        """How the new songs sound: from the file, or worked out and kept there."""
        foreign = {s.id: hashlib.sha1("\n".join(s.lines).encode("utf-8")).hexdigest()[:20] for s in new
                   if any(sum(atlas_readings.count(atlas_readings.latin(line)).values()) for line in s.lines)}
        if not foreign:
            return
        try:
            with open(self.file, encoding="utf-8") as f:
                kept = json.load(f)
            kept = kept["songs"] if kept["by"] == self.mark() else {}
        except (OSError, ValueError, KeyError, TypeError):
            kept = {}
        asked = 0
        for id_, key in foreign.items():
            if key not in kept:
                lines = [line[:atlas_readings.LONGEST] for line in songs[id_].lines]
                try:
                    told = self.readings.song(lines)
                except Exception as e:                 # one odd song must not keep the others from being found
                    self.log("lyric search: no reading for", id_, e)
                    continue
                kept[key] = [told["of"], [line and [word[2] for word in line] for line in told["lines"]]]
                asked += 1
                time.sleep(0.05)                       # a player may be asking for something at the same time
            songs[id_].reads(*kept[key])
        if asked:
            # What no song has any more goes, but only what the whole library is known not to have.
            have = {hashlib.sha1("\n".join(s.lines).encode("utf-8")).hexdigest()[:20] for s in songs.values() if s.lines}
            kept = {key: one for key, one in kept.items() if key in have}
            with open(self.file + ".tmp", "w", encoding="utf-8") as f:
                json.dump({"v": 1, "by": self.mark(), "songs": kept}, f, ensure_ascii=False, separators=(",", ":"))
            os.replace(self.file + ".tmp", self.file)
            self.log("lyric search: worked out how %d songs sound" % asked)

    def start(self):
        try:
            self.look()
        except Exception as e:
            self.log("lyric search: the index couldn't be made", repr(e))

    # -------- a search

    def search(self, asked, english=False):
        """(status, body)."""
        asked = asked.strip()[:LONG]
        want = same(asked)
        signs = sum(is_sign(c) for c in unicodedata.normalize("NFC", asked))
        if len(want.replace(" ", "")) < 3 and signs < 2:
            return 400, {"error": "Type at least three letters."}
        if time.time() - self.looked > OLD:
            threading.Thread(target=self.start, daemon=True).start()
        if self.songs is None:
            return 503, {"error": "Atlas is still reading the lyrics. Try again in a moment."}
        hits, theirs = [], []                          # theirs: found in the English that was made for a song
        if signs:
            want = want.replace(" ", "")
            kana = heard(atlas_readings.romaji(atlas_readings.katakana(want)), "ja") if all(map(atlas_readings.is_kana, want)) else ""
            for s in self.songs.values():
                at = s.tight.find(want) if s.tight else -1
                while at >= 0 and signs < 4 and which(s.tight_starts, at, s.lines) != which(s.tight_starts, at + len(want) - 1, s.lines):
                    at = s.tight.find(want, at + 1)   # so few signs, half on one line and half on the next, are not a phrase
                if at >= 0:
                    hits.append((0, -s.tight.count(want), s, "words", at))
                elif kana and s.of == "ja":           # まち finds 待ち
                    at = sounding(s, kana)
                    if at >= 0:
                        hits.append((3, -s.heard.count(kana), s, "sound", at))
        else:
            words, by_sound = want.split(), {}
            for s in self.songs.values():
                at = s.norm.find(want)
                if at >= 0:
                    tier, at = whole(s.norm, want, at)
                    hits.append((tier, -s.norm.count(want), s, "words", at))
                    continue
                if english and s.english_norm:
                    at = s.english_norm.find(want)
                    if at >= 0:
                        tier, at = whole(s.english_norm, want, at)
                        if tier < 2:
                            theirs.append((tier, -s.english_norm.count(want), s, "english", at))
                            continue
                if s.heard:
                    if s.of not in by_sound:
                        by_sound[s.of] = heard(asked, s.of)
                    sound = by_sound[s.of]
                    at = sounding(s, sound)
                    if at >= 0:
                        hits.append((3, -s.heard.count(sound), s, "sound", at))
                        continue
                if len(words) > 1:
                    at = near(s.norm, words)
                    if at >= 0:
                        hits.append((4, 0, s, "words", at))
                        continue
                    at = near(s.english_norm, words) if english and s.english_norm else -1
                    if at >= 0:
                        theirs.append((4, 0, s, "english", at))
        found = best(hits, signs)
        return 200, dict({"q": asked}, **found, english=best(theirs, signs)) if english else dict({"q": asked}, **found)


def best(hits, signs):
    """What a player gets of the finds: how many, and the first ones."""
    hits.sort(key=lambda h: (h[0], h[2].plain, max(h[1], -5), h[2].artist.casefold(), h[2].title.casefold(), h[2].id))
    return {"total": len(hits), "results": [told(s, how, at, signs) for _, _, s, how, at in hits[:MOST]]}


def sounding(s, sound):
    """Where a word starts that sounds like it, -1 when none does. Two letters are in every song."""
    at = s.heard.find(sound) if s.heard and len(sound) > 2 else -1
    while at >= 0 and at not in s.heard_words:
        at = s.heard.find(sound, at + 1)
    return at


def near(text, words):
    """Where all the words are close together, in any order: the place of the longest one. -1 when they are nowhere. The
    last one may still be on its way."""
    text, last = " %s " % text, words[-1]
    all_ = {" %s " % w for w in words[:-1]} | {" " + last}
    if not all(w in text for w in all_):
        return -1
    longest = max(all_, key=len)
    at = text.find(longest)
    while at >= 0:
        part = text[max(0, at - NEAR):at + len(longest) + NEAR]
        if all(w in part for w in all_):
            return at
        at = text.find(longest, at + 1)
    return -1


def whole(text, want, at):
    """(0 when the phrase is there as whole words, 1 when a word starts with it, 2 within a word; where)."""
    best = (2, at)
    while at >= 0:
        if not at or text[at - 1] == " ":
            if text[at + len(want):at + len(want) + 1] in ("", " "):
                return 0, at
            if best[0] == 2:
                best = (1, at)
        at = text.find(want, at + 1)
    return best


def told(s, how, at, signs):
    if how == "sound":
        nth = which(s.heard_lines, at, s.sounds)
    elif how == "english":
        nth = which(s.english_starts, at, s.english)
    elif signs:
        nth = which(s.tight_starts, at, s.lines)
    else:
        nth = which(s.starts, at, s.lines)
    before = next((line for line in reversed(s.lines[:nth]) if line), "")
    after = next((line for line in s.lines[nth + 1:] if line), "")
    sound = s.sounds[nth] if s.sounds and s.sounds[nth] else None
    out = {"id": s.id, "title": s.title, "artist": s.artist, "album": s.album, "line": s.lines[nth], "prev": before, "next": after,
           "at": s.at[nth], "how": how, "sound": " ".join(sound) if sound else None}
    return dict(out, english=s.english[nth]) if how == "english" else out
