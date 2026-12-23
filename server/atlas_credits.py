"""atlas_credits.py: who made the songs MusicBrainz names nobody for, as Apple Music lists them.

Joey, Dec 22, 2026: "Do both", asked whether to fill the missing credits: 1,728 of his 4,731 songs named nobody. A
build writes down the songs MusicBrainz says nothing about (credits-gaps.json). After it, in the background, refresh()
finds those albums among the albums of the Apple artist atlas_looks found, and keeps what Apple says of each song in
apple-credits.json. The next build puts those people under the songs, never over anything MusicBrainz knows.

Apple is asked with its own numbers for the artist and the album: nothing of Joey's goes out. A song is taken for
Apple's only on an album of the same name, with the same title and length, or the same place and length when the title
is written in another script. Nothing here opens the music library. Tests: tests/test_credits.py.
"""
import hashlib
import json
import os
import re
import threading
import time

import atlas_looks
from atlas_looks import Gone, alike, fetch, plain
from atlas_stories import marks, tongue

CREDITS_V = 1                     # raise it when ROLES or the matching changes: every album is then asked about again
AGAIN = 180 * 86400               # an album Apple named everybody for is asked about again after this long
LATER = 30 * 86400                # one with songs still missing
SOON = 86400                      # and one that could not be read
LISTED = 400                      # of an artist's albums, at most this many are looked through
TRIED = 5                         # and this many of the same name read, for one album

VOICES = {"vocals": "vocals", "choir": "choir vocals", "chorus": "choir vocals", "rap": "rap", "rapper": "rap",
          "spoken word": "spoken vocals", "speaker": "spoken vocals", "narrator": "spoken vocals", "vocalist": "vocals",
          "singer": "vocals"}
CONDUCTS = {"conductor", "horn conductor", "choir conductor", "orchestra leader"}
WRITES = {"songwriter": "Writer", "writer": "Writer", "composer": "Composer", "lyrics": "Lyricist", "lyricist": "Lyricist"}
ARRANGES = {"": "", "string": "strings", "vocal": "vocals"}
DESKS = {"engineer": "Engineer", "recording engineer": "Recording", "mixing engineer": "Mixer", "mastering engineer": "Mastering",
         "remixer": "Remixer"}


# ---------------------------------------------------------------- what Apple calls it

def role_of(kind, said):
    """Apple's name for what somebody did, as Atlas's (role, detail), or None when it is nothing Atlas lists."""
    said = " ".join((said or "").lower().split())
    if said.endswith("arranger"):
        what = said[:-8].strip()
        return "Arranger", ARRANGES.get(what, what)
    if said == "orchestrator":
        return "Arranger", ""
    if said in WRITES:
        return WRITES[said], ""
    if kind == "performer":
        if said in CONDUCTS:
            return "Conductor", ""
        if said in VOICES:
            return "Vocals", VOICES[said]
        if said.endswith(" vocals"):
            return "Vocals", said
        if said.endswith("programming"):
            what = said[:-11].strip()
            return "Programming", "drums" if what == "drum" else what
        if said == "sampled artist":
            return "Performer", "sampled"
        # An instrument, by its name. Names in another script are Apple's shop not speaking English.
        return ("Performer", "" if said in ("performer", "musician", "artist") else said) if said and said.isascii() else None
    if said in ("co-producer", "executive producer"):
        return said.capitalize(), ""
    helps = "assistant" if said.startswith("assistant ") else "associate" if said.startswith("associate ") else ""
    said = re.sub(r"^(assistant|associate|additional) ", "", said)
    if said.endswith("producer"):
        return "Producer", helps or said[:-8].strip()
    if said in DESKS:
        return DESKS[said], helps
    for desk in ("mixing engineer", "mastering engineer", "recording engineer", "engineer"):      # "immersive mixing engineer"
        if said.endswith(" " + desk):
            return DESKS[desk], helps or said[:-len(desk)].strip()
    return None


def people_of(credits):
    """Apple's credits of a song as [[name, role, detail]], each thing once."""
    out = []
    for part in credits or []:
        kind = (part.get("attributes") or {}).get("kind")
        for who in ((part.get("relationships") or {}).get("credit-artists") or {}).get("data") or []:
            at = who.get("attributes") or {}
            name = " ".join((at.get("name") or "").split())
            for said in at.get("roleNames") or []:
                role = role_of(kind, said)
                if name and role and [name, *role] not in out:
                    out.append([name, *role])
    return out


# ---------------------------------------------------------------- which of Apple's songs it is

def flat(s):
    return re.sub(r"[\W_]+", "", (s or "").lower())


def same_album(mine, theirs):
    """How much two album names are one album's: 0 when they are not. "Beat Tape 40" and "Beat Tape 41" are not.
    Editions are."""
    if re.findall(r"\d+", plain(mine)) != re.findall(r"\d+", plain(theirs)):
        return 0
    like = alike(mine, theirs)
    return like if like > 0.9 else 0.95 if flat(mine) and flat(mine) == flat(theirs) else 0


def takes(song, album):
    """What kind of recording it is, by the names of the song and its album: {"live"}, {"demo"}, or nothing said."""
    said = marks(song) | marks("(%s)" % album)
    return said - {"unplugged"} | {"live"} if "unplugged" in said else said


def pick(song, album, theirs, name_of_theirs):
    """The one of an album's songs that this is: [key, title, disc, place, seconds] beside Apple's rows. The title and
    the length say so, the length to the second and a half when one of the two is called live or a demo and the other
    is not. When the titles are in two scripts, the place and the length do."""
    _, title, disc, place, long = song
    best, kind = None, takes(title, album)
    for one in theirs:
        at = one.get("attributes") or {}
        name, off = at.get("name") or "", abs((at.get("durationInMillis") or 0) / 1000 - (long or 0))
        like, here = alike(title, name), (at.get("discNumber"), at.get("trackNumber")) == (disc or 1, place)
        if like > 0.85 and off <= (5 if takes(name, name_of_theirs) == kind else 1.5):
            rank = (2, title.lower() == name.lower(), like, -off)
        elif here and off <= 1.5 and long and not (title.isascii() and name.isascii()):
            rank = (1, False, 0, -off)
        else:
            continue
        if best is None or rank > best[0]:
            best = (rank, one)
    return best and best[1]


# ---------------------------------------------------------------- asking

def their_albums(apple, front, aid):
    """What Apple lists as an artist's albums: [(id, name, how many songs)]."""
    out = []
    for offset in range(0, LISTED, 100):
        got = apple.ask("/v1/catalog/%s/artists/%s/albums" % (front, aid), limit=100, offset=offset) or {}
        for one in got.get("data") or []:
            at = one.get("attributes") or {}
            out.append((one["id"], at.get("name") or "", at.get("trackCount") or 0))
        if not got.get("next"):
            break
    return out


def their_songs(apple, front, album):
    """An album's songs with who made each of them. Apple gives the first 300, which is every album there is."""
    got = apple.ask("/v1/catalog/%s/albums/%s" % (front, album), **{"include[songs]": "credits"}, **tongue(front))
    rows = (got or {}).get("data") or []
    return (((rows[0].get("relationships") or {}).get("tracks") or {}).get("data") or []) if rows else []


def read_album(apple, album, listed):
    """{song: {"t": its title, "c": [[name, role, detail]]}} for the songs of one album that Apple names people for.
    The edition with as many songs as Joey's is read first, the others for what is still missing."""
    found, left = {}, list(album["songs"])
    near = [(same_album(album["title"], name), one, count, name) for one, name, count in listed]
    near = sorted((row for row in near if row[0]), key=lambda row: (row[0] < 0.999, abs(row[2] - album["count"])))
    for _, one, _, name in near[:TRIED]:
        if not left:
            break
        theirs = their_songs(apple, album["front"], one)
        for song in left:
            it = pick(song, album["title"], theirs, name)
            who = people_of((((it or {}).get("relationships") or {}).get("credits") or {}).get("data"))
            if who:
                found[song[0]] = {"t": song[1], "c": who}
        left = [song for song in left if song[0] not in found]
    return found


# ---------------------------------------------------------------- what is kept

def load(home):
    try:
        with open(os.path.join(home, "apple-credits.json"), encoding="utf-8") as f:
            got = json.load(f)["albums"]
        return got if isinstance(got, dict) else {}
    except (OSError, ValueError, KeyError, TypeError):
        return {}


def named(home):
    """What a build uses: {song: (the title it was found by, [[name, role, detail]])}. beets gives a removed song's
    number to the next one, so the title has to agree."""
    return {key: (one["t"], one["c"]) for album in load(home).values() for key, one in (album.get("songs") or {}).items()}


def print_of(album):
    """Which songs were asked about: another one missing, or another album under the same number, is asked about anew."""
    return hashlib.sha1(json.dumps([album["title"], sorted(album["songs"])], ensure_ascii=False).encode()).hexdigest()[:16]


_busy = {"lock": threading.Lock(), "again": False}


def refresh(home, library, log=print, get=fetch, pause=0.25, now=time.time):
    """Asks about the albums with songs nobody is named for that were not asked about yet, or long ago. `library` gives
    them when asked: [{"id", "title", "front", "apple", "count", "songs": [[key, title, disc, place, seconds]]}].
    Saved after each album. Returns for how many songs something is new, which is when a build is worth it."""
    _busy["again"], fresh = True, 0
    if not _busy["lock"].acquire(blocking=False):
        return 0
    try:
        while _busy["again"]:
            _busy["again"] = False
            kept, rows = load(home), library()

            def save():
                atlas_looks.write(os.path.join(home, "apple-credits.json"),
                                  json.dumps({"albums": kept}, ensure_ascii=False, separators=(",", ":")).encode())

            def due(row):
                was = kept.get(row["id"]) or {}
                return was.get("v") != CREDITS_V or was.get("of") != print_of(row) or now() >= was.get("next", 0)
            ask, apple, lists, sad = [row for row in rows if due(row)], atlas_looks.Apple(get, pause), {}, []
            for row in ask:
                was = kept.get(row["id"]) or {}
                old = {k: v for k, v in (was.get("songs") or {}).items() if any(k == s[0] and v.get("t") == s[1] for s in row["songs"])}
                try:
                    if row["apple"] not in lists:
                        try:
                            lists[row["apple"]] = their_albums(apple, row["front"], row["apple"])
                        except (Gone, AttributeError, KeyError, TypeError, ValueError) as e:
                            lists[row["apple"]] = e
                    if isinstance(lists[row["apple"]], Exception):
                        raise lists[row["apple"]]
                    songs, wait = read_album(apple, row, lists[row["apple"]]), None
                except (Gone, AttributeError, KeyError, TypeError, ValueError) as e:
                    sad.append(str(e))
                    songs, wait = {}, SOON
                songs = {**old, **songs}
                fresh += sum(old.get(k) != v for k, v in songs.items())
                wait = wait or (AGAIN if len(songs) == len(row["songs"]) else LATER)
                kept[row["id"]] = {"v": CREDITS_V, "of": print_of(row), "next": int(now() + wait), "songs": songs}
                save()
            ids = {row["id"] for row in rows}
            if ids and set(kept) - ids:
                kept = {k: v for k, v in kept.items() if k in ids}
                save()
            for one in sorted(set(sad)):
                log("credits: %s (%d times)" % (one, sad.count(one)))
            if ask:
                log("credits: asked Apple Music about %d albums, %d to try again tomorrow; it names people for %d of the %d songs MusicBrainz doesn't" % (
                    len(ask), len(sad), sum(len(v["songs"]) for v in kept.values()), sum(len(row["songs"]) for row in rows)))
    finally:
        _busy["lock"].release()
    return fresh
