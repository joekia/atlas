"""Library Doctor 2.8: Atlas's Inbox and the 14-day trash.

The Inbox is the beets Review inbox, handled from Atlas instead of beets-flask. Every folder in it is looked up with
beets in the background (atlas_beets.py, one process per lookup, same beets, config, plugins and library as beets-flask),
and Atlas can import it with any candidate, a MusicBrainz or Spotify link or as it is, choose what happens when you already have
the album, set a few album fields, trash it, trash single files out of it (a second copy, a stray track), or undo an
import.

Songs of one album that were downloaded one by one, each into a folder of its own, become one folder before they're
looked up, so the album is one import (2.15, "songs of one album" below). It can be taken apart again.

The trash keeps everything for DOCTOR_TRASH_DAYS (14) days, then a sweep deletes it:
  - folders trashed from the Inbox, single files taken out of a folder, and the leftovers of an import, go to
    <music>/.inbox-trash
  - files Doctor takes out of the library (including the old copy when an import replaces it) go to
    <library>/.doctor-trash as before
Every batch carries a .batch.json (when, what, from where) and can be restored until it expires. Batches from before
2.8 get a fresh 14 days from the first time 2.8 sees them, so nothing old disappears the moment this is installed.

Loaded by library_doctor.py (as __main__); Doctor's helpers are reached through D() at call time.

Env vars:
  DOCTOR_REVIEW         the beets Review inbox (default /music/review, shared with the intake gate)
  DOCTOR_INBOX_TRASH    where trashed Inbox folders go (default: .inbox-trash next to the Review inbox)
  DOCTOR_TRASH_DAYS     days a trashed batch is kept (default 14)
  DOCTOR_ATLAS_BEETS    the beets helper (default: atlas_beets.py next to this file)
  DOCTOR_PY             the Python that runs it (default: the one running Doctor)
  DOCTOR_BUNDLE         0 leaves songs of one album in the folders they came in
"""
import hashlib
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import threading
import time
import traceback
import unicodedata

from doctor_intake import BY_LOOK, spelled      # beside this file

INBOX_VERSION = "2.20.0"
REVIEW = os.environ.get("DOCTOR_REVIEW", "/music/review")
INBOX_TRASH = os.environ.get("DOCTOR_INBOX_TRASH", os.path.join(os.path.dirname(REVIEW.rstrip("/")) or "/", ".inbox-trash"))
TRASH_DAYS = float(os.environ.get("DOCTOR_TRASH_DAYS", "14"))
HELPER = os.environ.get("DOCTOR_ATLAS_BEETS", os.path.join(os.path.dirname(os.path.abspath(__file__)), "atlas_beets.py"))
PY = os.environ.get("DOCTOR_PY", sys.executable or "/venv/bin/python")
SETTLE = int(os.environ.get("DOCTOR_INBOX_SETTLE", "45"))   # seconds a Review folder must sit still before it's looked up
LOOKUP_GAP = float(os.environ.get("DOCTOR_INBOX_GAP", "3"))  # seconds between lookups, to stay polite to MusicBrainz
LOOKUP_TIMEOUT = 600
IMPORT_TIMEOUT = 1800
META = ".batch.json"
READY_PCT = 90
BUNDLE = os.environ.get("DOCTOR_BUNDLE", "1") != "0"

_st = {"lock": threading.Lock(), "kick": threading.Event(), "jkick": threading.Event(), "jobs": [], "done": [], "running": None,
       "lookup": None, "prio": [], "search": {}, "fails": {}, "list": (0, None), "tags": {},
       "songs": (0, None), "ran": 0, "wished": (0, None), "ask": {},
       "parts": {}, "work": threading.Lock()}     # work: held while a job runs or a bundle is made, never both at once


def D():
    import __main__
    return __main__


def data_dir():
    d = os.path.join(D().DATA_DIR, "inbox")
    os.makedirs(os.path.join(d, "lookups"), exist_ok=True)
    return d


def now():
    return time.time()


def key_of(name):
    return hashlib.sha1(name.encode("utf-8", "surrogateescape")).hexdigest()[:12]


def read_json(path, default):
    try:
        with open(path) as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def write_json(path, obj):
    """All of it or nothing. Letters outside ASCII are written as escapes: a folder's name need not be proper UTF-8."""
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(obj, f, default=str)
    os.replace(tmp, path)


# ---------------------------------------------------------------- the Inbox (/music/review)

def is_audio(name):
    return os.path.splitext(name)[1].lower() in D().AUDIO


def folder_sig(path):
    """(audio files, total bytes, newest change) for a folder, or a file on its own."""
    n = size = 0
    newest = 0.0
    try:
        if os.path.isfile(path):
            st = os.stat(path)
            return (1 if is_audio(path) else 0, st.st_size, st.st_mtime)
        newest = os.stat(path).st_mtime
        for root, dirs, files in os.walk(path):
            dirs[:] = [d for d in dirs if not d.startswith(".")]
            for f in files:
                try:
                    st = os.stat(os.path.join(root, f))
                except OSError:
                    continue
                size += st.st_size
                newest = max(newest, st.st_mtime)
                if is_audio(f):
                    n += 1
    except OSError:
        pass
    return (n, size, newest)


def entries():
    """Everything in the Inbox (/music/review), cached for a few seconds."""
    at, cached = _st["list"]
    if cached is not None and now() - at < 4:
        return cached
    out = []
    try:
        names = sorted(os.listdir(REVIEW), key=str.casefold)
    except OSError:
        names = []
    for name in names:
        if name.startswith("."):
            continue
        path = os.path.join(REVIEW, name)
        n, size, newest = folder_sig(path)
        out.append({"key": key_of(name), "name": name, "path": path, "files": n, "size": size, "changed": newest,
                    "sig": [n, size, round(newest, 3)]})
    _st["list"] = (now(), out)
    return out


def entry(key):
    return next((e for e in entries() if e["key"] == key), None)


def lookup_file(key):
    return os.path.join(data_dir(), "lookups", key + ".json")


def other_album(a, b):
    """Two albums by one artist under one name (Weezer, 1994 and 2001): are they clearly different albums, not two
    copies or editions of one? MusicBrainz says so when it knows both: another release group. Without that it takes
    another original year and other songs (less than half of the shorter one's titles on both): a reissue has another
    year but keeps the songs. Anything less sure counts as a copy, and Joey is asked. a, b: {id, rg, year, titles}."""
    if a.get("id") and a["id"] == b.get("id"):
        return False
    if a.get("rg") and b.get("rg"):
        return a["rg"].lower() != b["rg"].lower()
    if not a.get("year") or not b.get("year") or int(a["year"]) == int(b["year"]):
        return False
    x, y = ({t for t in map(_tnorm, d.get("titles") or []) if t} for d in (a, b))
    return bool(x and y) and 2 * len(x & y) < min(len(x), len(y))


def match_facts(c):
    """What other_album goes by, for a candidate of a lookup."""
    i = c["info"]
    return {"id": i.get("id"), "rg": i.get("releasegroup_id"), "year": i.get("original_year") or i.get("year"),
            "titles": [(r.get("track") or {}).get("title") for r in c.get("rows") or []],
            "artist": i.get("artist"), "album": i.get("album")}


def asis_facts(a, sig):
    """The same for an album's files as they are. The year and the release group come from the files' own tags, and
    only when every file says the same. A lookup doesn't keep those, so they're read here, once per state of the
    folder (sig), and only when it matters: an album of this name is in the library, or an import is starting."""
    files = [f for f in a.get("files") or [] if f.get("path")]
    key = files[0]["path"] if files else None
    kept = _st["tags"].get(key)
    if not kept or kept[0] != sig:
        from mediafile import MediaFile
        seen = {"id": set(), "rg": set(), "year": set()}
        for f in files:
            try:
                m = MediaFile(f["path"])
            except Exception:       # gone, or not readable: it has no say
                continue
            seen["id"].add(m.mb_albumid or None)
            seen["rg"].add(m.mb_releasegroupid or None)
            seen["year"].add(m.original_year or m.year or None)
        kept = (sig, {k: v.pop() if len(v) == 1 else None for k, v in seen.items()})
        _st["tags"][key] = kept
    t = a.get("tags") or {}
    return dict(kept[1], titles=[file_title(f) for f in a.get("files") or []], artist=t.get("artist"), album=t.get("album"))


def have_already(artist, album, mbid=None, facts=None):
    """The copies of this album already in the library: the same release, or the same album artist and album name (beets'
    duplicate keys) unless it's clearly another album of that name (other_album; Dec 22, 2026: replacing one song of
    Weezer's 2001 album took the whole 1994 one to the trash). facts: a function that says what is known of the album
    asked about, called only when something of that name is there."""
    from beets.dbcore import query as Q
    qs = [Q.MatchQuery("mb_albumid", mbid)] if mbid else []
    if artist and album:
        qs.append(Q.AndQuery([Q.MatchQuery("albumartist", artist), Q.MatchQuery("album", album)]))
    out, this = {}, None
    for q in qs:
        for a in D().LIB.albums(q):
            its = list(a.items()) if a.id not in out else []
            if its:
                if facts and not (mbid and a.mb_albumid == mbid):
                    this = this or facts()
                    if other_album(this, {"id": a.mb_albumid, "rg": a.mb_releasegroupid, "year": a.original_year or a.year,
                                          "titles": [i.title for i in its]}):
                        continue
                f = its[0]
                out[a.id] = {"id": a.id, "albumartist": a.albumartist, "album": a.album, "year": a.year,
                             "mbid": a.mb_albumid, "tracks": len(its), "path": os.path.dirname(D().p(f.path)),
                             "format": f.get("format"), "bitdepth": f.get("bitdepth"),
                             "samplerate": f.get("samplerate"), "added": a.get("added")}
    return list(out.values())


def lookup_of(e):
    rec = read_json(lookup_file(e["key"]), None)
    if not rec:
        return None
    rec["stale"] = rec.get("sig") != e["sig"]
    # The copies you already have are asked for now, not when the folder was looked up: the album may have come in
    # since, and then the page never offered replace, keep both or merge and beets skipped the import.
    for a in (rec.get("result") or {}).get("albums") or []:
        t = a.get("tags") or {}
        a["asisDups"] = have_already(t.get("artist"), t.get("album"), facts=lambda: asis_facts(a, e["sig"]))
        for c in a.get("candidates") or []:
            c["dups"] = have_already(c["info"].get("artist"), c["info"].get("album"), c["info"].get("id"), lambda: match_facts(c))
    return rec


def picked(e, rec, choices):
    """What an import's choices ("0=release", "0=asis") come down to, by album number in the folder: the copies of the
    chosen match you already have, and what is known of it (match_facts). A choice the lookup doesn't have isn't in
    either."""
    had, facts = {}, {}
    for n, _, v in (c.partition("=") for c in choices):
        for a in ((rec or {}).get("result") or {}).get("albums") or []:
            if str(a["n"]) != n:
                continue
            if v == "asis":
                had[n], facts[n] = a.get("asisDups") or [], asis_facts(a, e.get("sig"))
            for c in a.get("candidates") or []:
                if (c["info"].get("id") or "").lower() == v.lower():
                    had[n], facts[n] = c.get("dups") or [], match_facts(c)
    return had, facts


def unasked(had, agreed):
    """Why a Replace may not go ahead, or None. More than one album goes to the trash only when Joey was shown each of
    them and said yes: agreed holds the ids he was shown (None from a page that doesn't send them)."""
    old = {d["id"]: d for ds in had.values() for d in ds}
    if set(map(str, old)) <= set(agreed or []) or len(old) < 2 and agreed is None:
        return None
    names = [f"{d['albumartist']} – {d['album']} ({d['year'] or 'no year'}, {d['tracks']} song{'s' if d['tracks'] != 1 else ''})"
             for _, d in sorted(old.items())]
    return f"Error: nothing was replaced. This would put {'these ' + str(len(names)) + ' albums' if len(names) > 1 else 'this album'} " \
        f"in the trash: {'; '.join(names)}. Reload the page and press Import again to go ahead."


def best_of(rec):
    """The candidate beets ranks first for each album in a lookup, summarised."""
    res = (rec or {}).get("result") or {}
    out = []
    for a in res.get("albums") or []:
        c = (a.get("candidates") or [None])[0]
        if not c:
            out.append({"n": a["n"], "none": True, "tags": a.get("tags"), "asisDups": len(a.get("asisDups") or [])})
            continue
        i = c["info"]
        out.append({"n": a["n"], "pct": c["pct"], "id": i.get("id"), "album": i.get("album"), "artist": i.get("artist"),
                    "year": i.get("year"), "tracks": i.get("tracks"), "files": i.get("files"), "missing": c.get("missing", 0),
                    "extra": len(c.get("extra") or []), "rg": i.get("releasegroup_id"), "dups": len(c.get("dups") or []),
                    "rec": a.get("rec"), "penalties": c.get("penalties") or [], "media": i.get("media"),
                    "label": i.get("label"), "country": i.get("country"), "alts": len(a.get("candidates") or []) - 1,
                    "source": i.get("source"), "misplaced": misplaced(c)})
    return out


def _tnorm(s):
    """A title the way atlas_beets.same_title compares two: case, punctuation and a bracketed note (Remastered) aside."""
    return re.sub(r"[\W_]+", "", re.sub(r"[\(\[][^\)\]]*[\)\]]", "", unicodedata.normalize("NFKC", s or "").casefold()))


def file_title(f):
    """The song a file says it is: its title tag, or its name without the number in front ("01 - Song.mp3")."""
    if f.get("title"):
        return f["title"]
    return re.sub(r"^\s*(\d+[\s._-]+)+", "", os.path.splitext(f.get("file") or "")[0])


def misplaced(c):
    """Files beets put on a track that isn't theirs: the file's title is another track's on the release, not the one it
    sits on (Dec 18: a second copy of track 1, in MP3, put on the missing track 8, so the album looked complete and the
    folder read as ready). Each such row gets "looksLike", the track the file names, with "copy" when that track has a
    file of its own. Returns how many, also kept as c["misplaced"]. Titles that don't name any track are left alone:
    a file tagged in another language or with no title is beets' call, as before."""
    rows = c.get("rows") or []
    names = [_tnorm((r.get("track") or {}).get("title")) for r in rows]
    n = 0
    for i, r in enumerate(rows):
        r.pop("looksLike", None)
        f = r.get("file")
        if not f or f.get("gone"):
            continue
        ft = _tnorm(file_title(f))
        if not ft or ft == names[i]:
            continue
        j = next((j for j, x in enumerate(names) if j != i and x == ft), None)
        if j is None:
            continue
        t, other = rows[j].get("track") or {}, rows[j].get("file")
        r["looksLike"] = {"title": t.get("title"), "index": t.get("index"), "medium": t.get("medium"),
                          "medium_index": t.get("medium_index"), "copy": bool(other and not other.get("gone"))}
        n += 1
    c["misplaced"] = n
    return n


def quality_of(rec):
    res = (rec or {}).get("result") or {}
    for a in res.get("albums") or []:
        for f in a.get("files") or []:
            if f.get("format"):
                return {"format": f.get("format"), "bitdepth": f.get("bitdepth"), "samplerate": f.get("samplerate"),
                        "bitrate": f.get("bitrate")}
    return None


def state_of(e, rec, best):
    if not e["files"]:
        return "empty"
    if not rec or rec.get("stale"):
        return "waiting"
    if rec.get("error"):
        return "error"
    if not best or any(b.get("none") for b in best):
        return "nomatch"
    if any(b.get("dups") for b in best):
        return "dupe"
    if all(b["pct"] >= READY_PCT and not b["missing"] and not b.get("misplaced") for b in best):
        return "ready"
    return "look"


# ---- A song that was asked for with others (getall1). "Get all" of a playlist brings its songs one by one, and one press takes in
# all that need no look (Joey, Dec 29: "bundle them all under one import button"). `state_of` can't say which those are: to
# beets a perfect song alone is a match of 75% off an album of four and 32% off one of twenty. So what counts here is the song: the
# file, the track beets puts it on and the wish have to name the same one, in the same take, by the same artist. Anything
# less sure is left for him to look at.

ALIKE = 10      # seconds a file may be longer or shorter than its track
# Another take of a song, or what makes a release one that is not the studio's.
KINDS = re.compile(r"\b(live|concert|unplugged|remix(?:e[sd])?|mix(?:e[sd])?|instrumentals?|acoustic|demos?|karaoke|sessions?|rehearsals?|bootlegs?|dub|covers?|"
                   r"tribute|nightcore|sped|slowed|re-?record\w*|alternate|alternative|outtakes?|edit|extended|a ?cappella|orchestral|interviews?)\b")
# A note after a title that says nothing about the song: "2011 Remaster", "Stereo", "Bonus Track", "Album Version". Any other counts.
SAME_SONG = {"remaster", "remastered", "remastering", "mono", "stereo", "explicit", "bonus", "deluxe", "album", "expanded", "reissue", "anniversary"}
BESIDE_IT = SAME_SONG | {"digital", "digitally", "version", "original", "track", "edition", "the"}
WITH_MORE = {"orchestra", "philharmonic", "symphony", "strings", "choir", "quartet", "piano", "band", "intro", "outro", "commentary"}
WITH = re.compile(r"(?<!\d)\s+(?:feat|ft|featuring)\b\.?\s+.*?(?=\s+[-\u2013\u2014]\s|\s*[\(\[]|$)")
NUMBER = {w: str(n) for n, both in enumerate("i one,ii two,iii three,iv four,v five,vi six,vii seven,viii eight,ix nine,x ten,xi eleven,xii twelve".split(","), 1)
          for w in both.split()}
A_NUMBER = r"(?:\d+|(?:[ivx]+|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b)"
PART = re.compile(r"\b(?:parts?|pts?)\b\.?\s*(%s(?:\s*(?:[-\u2013\u2014&,/+]|\bto\b|\band\b)+\s*%s)*)" % (A_NUMBER, A_NUMBER))
CREDIT = re.compile(r"\s*(?:[,;/&+]|\b(?:feat|ft)\b\.?|\b(?:featuring|with|and|x)\b)\s*", re.I)
NOT_THEM = re.compile(r"\b(karaoke|tribute|made famous|originally performed|in the style of|cover(s|ed)?)\b", re.I)


def kinds(*said):
    """What takes are named in it: {"live"}, {"remix"}."""
    s = unicodedata.normalize("NFKC", " ".join(x if isinstance(x, str) else " ".join(x) for x in said if x)).casefold()
    return {re.sub(r"(?<=mix)(es|ed)$|s$", "", m[1]) for m in KINDS.finditer(re.sub(r"\b(original|album|mono|stereo) mix\b", " ", s))}


def beside(note):
    """Does a note after a title say nothing about which song it is?"""
    ws = re.findall(r"[^\W_]+", note)
    if not ws or note.strip() == "original mix":
        return True
    if ws[0] in ("feat", "ft", "featuring"):
        return not kinds(note)
    if ws[0] == "with":
        return not kinds(note) and not WITH_MORE & set(ws)
    if ws[0] == "from":
        return not kinds(note) and bool(re.search(r"[\"\u201c\u201d]|\bmotion picture\b|\b(film|movie|series|soundtrack|musical)\b", note))
    return bool(SAME_SONG & set(ws)) and all(w in BESIDE_IT or re.fullmatch(r"(19|20)\d\d|\d+(st|nd|rd|th)", w) for w in ws)


def song_name(title):
    """A title for telling whether two name the same song. What says nothing about the song goes; everything else stays, so
    "Atomic (Tall Paul Mix)" is not "Atomic", and "Shine On (Pts. 1-5)" is "Shine On, Parts I-V" and not "Parts VI-IX"."""
    s = unicodedata.normalize("NFKC", title or "").casefold().strip()

    def kept(note):
        return "" if beside(note) else " ".join(p for p in re.split(r"\s*[/;,]\s*", note) if not beside(p))
    s = WITH.sub("", s)
    for _ in range(2):      # a note in a note
        s = re.sub(r"\s*[\(\[]([^\(\)\[\]]*)[\)\]]", lambda m: " " + kept(m[1]) + " ", s)
    first, *notes = re.split(r"\s+[-\u2013\u2014]\s+", s)
    s = " ".join([first] + [kept(n) for n in notes])
    s = PART.sub(lambda m: " part" + "to".join(NUMBER.get(n, n) for n in re.findall(A_NUMBER, m[1])) + " ", s).replace("&", " and ")
    s = "".join(c for c in unicodedata.normalize("NFKD", s) if not unicodedata.combining(c) or c in "\u3099\u309a")
    return re.sub(r"[\W_]+", "", unicodedata.normalize("NFC", s)) or s.strip()


def a_song(title, artist, length=None):
    """What says which song it is: its name, its artists, and for a title written in signs how that reads (spelled), with the
    length that has to agree then."""
    credit = unicodedata.normalize("NFKC", artist or "")
    return {"name": song_name(title), "look": song_name(spelled(title)), "length": length or 0, "artists": set() if NOT_THEM.search(credit) else {n for n in map(artist_name, [credit] + CREDIT.split(credit)) if n}}


def same_song(a, b):
    by_look = a["look"] == b["look"] and a["length"] and b["length"] and abs(a["length"] - b["length"]) <= BY_LOOK
    return bool(a["name"] and (a["name"] == b["name"] or by_look) and a["artists"] & b["artists"])


def library_songs():
    """{a song's name, and how it reads: the songs in the library by it}, read again after half a minute and after each job."""
    at, kept = _st["songs"]
    if kept is None or now() - at > 30:
        jobs = _st["ran"]
        kept = {}
        with D().LIB.transaction() as tx:
            rows = tx.query("SELECT title, artist, albumartist, album, original_year, year, mb_releasegroupid, length, album_id, disc, track FROM items")
        for title, artist, albumartist, album, first, year, rg, length, aid, disc, track in rows:
            s = dict(a_song(title, artist, length), on={"album": album, "artist": albumartist or artist, "year": first or year, "rg": rg},
                     aid=aid, at={"title": title, "disc": disc, "track": track, "length": round(length or 0, 1)})
            s["artists"] |= a_song("", albumartist)["artists"]
            for by in {s["name"], s["look"]}:
                kept.setdefault(by, []).append(s)
        if jobs == _st["ran"]:      # one that ended meanwhile may have brought a song that isn't in it
            _st["songs"] = (now(), kept)
    return kept


def in_library(song):
    """The songs in the library that are this one, on whatever album."""
    all_ = library_songs()
    return [x for by in dict.fromkeys((song["name"], song["look"])) for x in all_.get(by, ()) if same_song(song, x)]


def there(a, copy):
    """Which files of an album in a lookup the copy in the library has already: [{rel, title, disc, track, length}], with the copy's
    own song. A page offers to add what is missing only when something is, so two songs of one name and another length ("Interlude")
    are two."""
    out = []
    for f in a.get("files") or []:
        song = file_song(a, f)
        apart = lambda x: abs(x["length"] - song["length"]) if x["length"] and song["length"] else 0
        x = min((x for x in ([] if f.get("gone") else in_library(song)) if x["aid"] == copy["id"] and apart(x) <= ALIKE), key=apart, default=None)
        if x:
            out.append(dict(x["at"], rel=f.get("rel")))
    return out


def by_itself(album):
    """An album's name without the note that it is a single."""
    return re.sub(r"\s+-\s+(single|ep)\s*$", "", album or "", flags=re.I)


def wished_songs():
    """The songs on Atlas's wishlist, read again when it changes."""
    path = os.environ.get("DOCTOR_WANTS") or os.path.join(os.environ.get("BEETSDIR", "/config/beets"), "atlas", "wants.json")
    try:
        at = os.path.getmtime(path)
    except OSError:
        return []
    if _st["wished"][0] != at:
        _st["wished"] = (at, [dict(a_song(w.get("title"), w.get("artist")), album=by_itself(w.get("album")), kinds=kinds(w.get("title"), w.get("album")))
                              for w in read_json(path, {}).get("items") or [] if w.get("kind") == "song"])
    return _st["wished"][1]


def song_in(rec):
    """The song's name, when a folder is one song by itself: that is what somebody asked for, not its album."""
    files = [f for a in ((rec or {}).get("result") or {}).get("albums") or [] for f in a.get("files") or []]
    return (files[0].get("title") or None) if len(files) == 1 else None


def is_full(aid):
    """Has a copy every song of its release? Then a song it lacks isn't on that release."""
    its = [{k: i.get(k) or 0 for k in ("disc", "track", "tracktotal", "disctotal")} for i in D().LIB.get_album(aid).items()]
    missing, discs, expected = D().completeness(its)
    return bool(expected) and not missing and not discs


def file_song(a, f):
    """A file of an album in a lookup, as a song. With no title in it, the last part of its name is one."""
    return a_song(f.get("title") or re.sub(r"^.*\s-\s", "", file_title(f)), f.get("artist") or (a.get("tags") or {}).get("artist"), f.get("length"))


def single_of(e, rec):
    """How the songs of a folder stand by themselves, and the import that brings them in without a look:
    "ready" (it goes in as it is), "merge" (the album is here and lacks it), "here" (in the library already, on whatever
    album), "look" (not sure enough), or None (not looked up yet)."""
    if not rec or rec.get("stale"):
        return None, None
    albums = (rec.get("result") or {}).get("albums") or []
    if rec.get("error") or len(albums) != 1:
        return "look", None
    a = albums[0]
    songs = [file_song(a, f) for f in a.get("files") or []]
    here = [bool(in_library(s)) for s in songs]
    if songs and all(here):
        return "here", None
    asked = [next((w for w in wished_songs() if same_song(s, w)), None) for s in songs]
    if not songs or not all(asked):     # a song nobody asked for, or another take of it
        return "look", None
    tagged = by_itself((a.get("tags") or {}).get("album"))
    own = album_name(tagged)
    if own in NO_ALBUM or len(songs) == 1 and song_name(tagged) == songs[0]["name"]:
        own = ""            # it says nothing of an album, or is a single

    def right(c):
        """Has beets put each song on the track it is, on a release that has it in the take that was asked for?"""
        i, on = c["info"], [r for r in c.get("rows") or [] if r.get("file")]
        if c.get("fit") is None or c.get("extra") or len(on) != len(songs) or misplaced(c):
            return False
        # (of a note on the release, "alternate cover" is about its sleeve)
        whole = kinds(i.get("album"), i.get("albumtype"), i.get("albumtypes")) | kinds(i.get("albumdisambig")) - {"cover", "alternate", "alternative", "extended", "edit"}
        for r in on:
            t, f = r["track"], file_song(a, r["file"])
            w = next((w for w in asked if same_song(f, w)), None)
            if not w or not same_song(f, a_song(t.get("title"), t.get("artist") or i.get("artist"), t.get("length"))):
                return False
            if not t.get("length") or abs(r.get("lengthDiff") or 0) > ALIKE:
                return False
            if (whole | kinds(t.get("disambig"), tagged)) - w["kinds"]:      # another take than the wish says
                return False
        return True

    fits, best = [c for c in a.get("candidates") or [] if right(c)], None
    wanted, called = {album_name(w["album"]) for w in asked if w["album"]}, {album_name(c["info"].get("album")) for c in fits}
    for c in fits:
        i, copies = c["info"], c.get("dups") or []
        name = album_name(i.get("album"))
        # Sure where it is from: the file says that album, or says none and it is the one asked for, or beets is sure of it. A file
        # that says another album than the one asked for may be another take: only when that album has the song like this too.
        if c["fit"] < READY_PCT and not (name == own or name in wanted and (not own or own in called)):
            continue
        if name not in wanted and i.get("va"):
            continue
        # One MusicBrainz gives no kind is mostly a sampler with the album's name on it.
        rank = (name in wanted, bool(copies), bool(i.get("albumtype")), c["fit"])
        if not best or rank > best[0]:
            best = (rank, i.get("id"), copies)
    if not best or len(best[2]) > 1 or not CHOICE.match(f"{a['n']}={best[1]}"):
        return "look", None
    _, mbid, copies = best
    if not copies:
        return ("look", None) if any(here) else ("ready", {"choices": [f"{a['n']}={mbid}"], "dup": "skip"})
    # It goes in as the release the copy is (run_import), so the song has to be right on that one, and missing there.
    mine = copies[0]["mbid"]
    if not CHOICE.match(f"{a['n']}={mine}") or not any(c["info"].get("id") == mine for c in fits) or is_full(copies[0]["id"]):
        return "look", None
    return "merge", {"choices": [f"{a['n']}={mbid}"], "dup": "merge"}


def goes_into(rec, single, how):
    """The album the songs of a folder go into with that import, both from single_of: {album, artist, year, rg}. The card of a
    playlist's "Get all" shows it at each song (Joey, Dec 30, 2026: "Yes, show it"), and beets' first match can be another one. Of a
    song that is in the library already, the album it is on. None: nothing is settled, a look decides it."""
    if single not in ("ready", "merge", "here"):
        return None
    a = rec["result"]["albums"][0]
    if single == "here":
        return next((x["on"] for x in in_library(file_song(a, a["files"][0])) if x["on"]["album"]), None)
    c = next(c for c in a["candidates"] if how["choices"] == [f"{a['n']}={c['info'].get('id')}"])
    i = c["info"]
    to = {"album": i.get("album"), "artist": i.get("artist"), "year": i.get("original_year") or i.get("year"), "rg": i.get("releasegroup_id")}
    if single == "merge":       # by the name the copy he has goes by
        to.update(album=c["dups"][0]["album"], artist=c["dups"][0]["albumartist"], year=c["dups"][0].get("year") or to["year"])
    return to


def import_bundle(keys):
    """Import on a playlist's bundle: every folder of it that needs no look goes in, each an import of its own. Comes back with the
    words for it, the keys of those, and why the others stay: here, look, waits (not looked up, or being worked on) or gone."""
    started, left = [], []
    for k in dict.fromkeys(keys):
        e = entry(k)
        single = single_of(e, lookup_of(e))[0] if e else "gone"
        if single in ("ready", "merge") and queue({"op": "import", "key": k, "name": e["name"], "single": True}):
            started.append(k)
        else:
            left.append({"key": k, "why": single if single in ("here", "look", "gone") else "waits"})
    return (f"Importing {len(started)}…" if started else "Nothing in it can go in without a look."), started, left


def job_for(key):
    with _st["lock"]:
        if _st["running"] and _st["running"].get("key") == key:
            return dict(_st["running"], state="running")
        for j in _st["jobs"]:
            if j.get("key") == key:
                return dict(j, state="queued")
        for j in reversed(_st["done"]):
            if (j.get("key") == key or key in j.get("back", ())) and now() - j.get("ended", 0) < 120:
                return j
    return None


def api_inbox():
    book = book_load()
    items, counts = [], {"all": 0, "ready": 0, "dupe": 0, "look": 0, "nomatch": 0, "waiting": 0, "error": 0, "empty": 0}
    for e in entries():
        rec = lookup_of(e)
        best = best_of(rec) if rec and not rec.get("error") else None
        st, job = state_of(e, rec, best), job_for(e["key"])
        busy = _st["lookup"] == e["key"] or (job or {}).get("state") in ("queued", "running")
        single, how = single_of(e, rec)
        counts["all"] += 1
        counts[st] = counts.get(st, 0) + 1
        items.append({"key": e["key"], "name": e["name"], "files": e["files"], "size": e["size"], "changed": e["changed"],
                      "state": st, "best": best, "quality": quality_of(rec), "albums": len(best or []) or None,
                      "lookedUp": (rec or {}).get("at"), "error": (rec or {}).get("error"),
                      "bundle": bundle_said(e["name"], book), "searched": (rec or {}).get("searched"), "job": job,
                      "single": None if busy else single, "into": goes_into(rec, single, how),
                      "song": song_in(rec),
                      "looking": _st["lookup"] == e["key"]})
    with _st["lock"]:
        running = dict(_st["running"]) if _st["running"] else None
        queued = [dict(j) for j in _st["jobs"]]
        recent = [j for j in _st["done"] if now() - j.get("ended", 0) < 600][-12:]
    plug = _st.get("plugins")   # only the current answer; an old one from a cached lookup could be out of date
    return {"version": INBOX_VERSION, "review": REVIEW, "trashDays": TRASH_DAYS, "readyPct": READY_PCT, "counts": counts,
            "plugins": plug, "backfill": backfill_status(),
            "items": items, "coming": D().intake.coming(), "running": running, "queued": queued, "recent": recent, "looking": _st["lookup"],
            "helper": os.path.exists(HELPER)}


def bundle_said(name, book):
    """For the pages: how many downloads a folder was put together from, and how many songs they are. None for others."""
    r = bundle_of(name, book)
    n, songs = pieces_here(r) if r else (0, 0)
    return {"downloads": n, "songs": songs, "from": [p["name"] for p in r["pieces"]]} if n else None


def api_item(key):
    book = book_load()
    e = entry(key)
    if not e:       # its songs were put together with others while its page was open: answer with that folder, under its own key
        r = next((r for r in reversed(book["bundles"]) if any(key_of(p["name"]) == key for p in r["pieces"])), None)
        e = entry(key_of(r["name"])) if r and bundle_of(r["name"], book) is r else None
        key = e["key"] if e else key
    if not e:
        return None
    rec = lookup_of(e) or {}
    files = []
    try:
        for root, dirs, fs in os.walk(e["path"]):
            dirs[:] = sorted(d for d in dirs if not d.startswith("."))
            for f in sorted(fs):
                full = os.path.join(root, f)
                files.append({"rel": os.path.relpath(full, e["path"]), "size": D().fsize(full), "audio": is_audio(f)})
    except OSError:
        pass
    mark_files(rec.get("result"), e["path"])
    for a in (rec.get("result") or {}).get("albums") or []:
        for c in a.get("candidates") or []:
            misplaced(c)
        for d in (a.get("asisDups") or []) + [d for c in a.get("candidates") or [] for d in c.get("dups") or []]:
            d["there"] = there(a, d)
    return {"key": key, "name": e["name"], "path": e["path"], "files": e["files"], "size": e["size"], "changed": e["changed"],
            "lookup": rec.get("result"), "error": rec.get("error"), "lookedUp": rec.get("at"), "stale": rec.get("stale"),
            "searched": rec.get("searched"), "job": job_for(key), "looking": _st["lookup"] == key, "all": files,
            "bundle": bundle_said(e["name"], book), "ask": asked_of(e),
            "readyPct": READY_PCT}


def asked_of(e):
    """What the last try to add this folder's songs to an album has to ask: files that are as long as the track they would go on,
    under another name. [{id, rel, title, length, is: the track, here: the album has that one}], and [] once the folder changed."""
    kept = _st["ask"].get(e["key"]) or {}
    return kept["ask"] if kept.get("sig") == e["sig"] else []


def mark_files(result, root):
    """Each file in a lookup gets its place in the folder ("rel", what the page sends back to trash it) and "gone" once
    it isn't there any more: trashed a moment ago, before beets has looked the folder up again."""
    def one(f):
        if isinstance(f, dict) and f.get("path"):
            f["rel"] = os.path.relpath(f["path"], root)
            f["gone"] = not os.path.exists(f["path"])
    for a in (result or {}).get("albums") or []:
        for f in a.get("files") or []:
            one(f)
        for c in a.get("candidates") or []:
            for r in c.get("rows") or []:
                one(r.get("file"))
            for f in c.get("extra") or []:
                one(f)


def summary():
    try:
        return {"version": INBOX_VERSION, "count": len(entries())}
    except Exception:
        return {"version": INBOX_VERSION, "count": 0}


# ---------------------------------------------------------------- running the helper

def helper(args, timeout):
    env = dict(os.environ)
    # beets' hook plugin runs commands like "python3 animated_cover.py ..." during an import. Doctor's container has
    # /venv/bin off its PATH, so a bare python3 was the system one, without requests, and the animated cover never
    # came. Put the helper's own Python first.
    env["PATH"] = os.path.dirname(PY) + os.pathsep + env.get("PATH", "")
    try:
        r = subprocess.run([PY, HELPER] + args, capture_output=True, text=True, timeout=timeout, env=env,
                           stdin=subprocess.DEVNULL)
    except FileNotFoundError:
        return {"ok": False, "error": f"Can't run the beets helper ({HELPER})."}
    except subprocess.TimeoutExpired:
        return {"ok": False, "error": f"beets took longer than {timeout // 60} minutes and was stopped."}
    lines = [l for l in (r.stdout or "").strip().splitlines() if l.strip()]
    try:
        out = json.loads(lines[-1]) if lines else {}
    except ValueError:
        out = {}
    if not out:
        tail = (r.stderr or "").strip().splitlines()[-3:]
        out = {"ok": False, "error": "beets stopped without an answer" + (": " + " / ".join(tail) if tail else ".")}
    if isinstance(out.get("plugins"), dict):
        _st["plugins"] = out["plugins"]          # the newest word on which plugins load (the banner in Atlas)
    if not out.get("ok"):
        print(time.strftime("%F %T"), "inbox helper", args[0], "→", out.get("error"), flush=True)
        if r.stderr:
            print((r.stderr or "")[-1500:], flush=True)
    return out


def do_lookup(e, search=None):
    args = ["lookup", e["path"]]
    s = search or {}
    if s.get("id"):
        args += ["--id", s["id"]]
    if s.get("artist"):
        args += ["--artist", s["artist"]]
    if s.get("album"):
        args += ["--album", s["album"]]
    _st["lookup"] = e["key"]
    try:
        out = helper(args, LOOKUP_TIMEOUT)
    finally:
        _st["lookup"] = None
    e2 = entry(e["key"]) or e
    rec = {"key": e["key"], "name": e["name"], "sig": e2["sig"], "at": now(), "searched": s or None}
    if out.get("ok"):
        rec["result"] = out
    else:
        rec["error"] = out.get("error") or "beets couldn't look this up."
    write_json(lookup_file(e["key"]), rec)
    _st["list"] = (0, None)
    return rec


def forget_lookup(key):
    try:
        os.remove(lookup_file(key))
    except OSError:
        pass


def lookup_worker():
    while True:
        try:
            todo = None
            bundle_pass()
            with _st["lock"]:
                while _st["prio"] and not todo:
                    k = _st["prio"].pop(0)
                    todo = entry(k)
            if not todo:
                for e in entries():
                    if not e["files"] or now() - e["changed"] < SETTLE:
                        continue
                    rec = lookup_of(e)
                    if rec and not rec.get("stale"):
                        continue
                    if _st["fails"].get(e["key"]) == e["sig"]:
                        continue
                    todo = e
                    break
            if todo:
                rec = do_lookup(todo, _st["search"].pop(todo["key"], None))
                if rec.get("error"):
                    _st["fails"][todo["key"]] = todo["sig"]
                time.sleep(LOOKUP_GAP)
                continue
        except Exception:
            traceback.print_exc()
            if todo:            # not again and again, with the folders after it never looked up
                _st["fails"][todo["key"]] = todo["sig"]
        _st["kick"].wait(soon(entries(), now()))
        _st["kick"].clear()


def soon(items, at):
    """Seconds until there is something to look up: when the next folder has sat still long enough, or the usual look."""
    left = [e["changed"] + SETTLE - at for e in items if e["files"]]
    return min([30] + [max(1, s + 0.2) for s in left if s > 0])


# ---------------------------------------------------------------- songs of one album, downloaded one by one (2.15)
#
# deepcrate and the Soulseek page can get a song at a time, each from whoever has it, so ten songs off one album came in
# as ten folders with ten names, to be looked up and imported one after the other (Joey, Dec 24, 2026: "can we bundle
# multiple song downloads that are under the same album as one album import after some parsing?"). Before the lookups,
# folders that hold a few songs of the same album, going by the tags, are put together in one folder named "Artist -
# Album". Only what is surely part of one album is touched: a folder with a whole album in it, with songs of several
# albums, or with a song the others already have is left as it came. inbox/bundles.json says which file came from
# where, so "Take apart" puts every song back (and leaves those folders alone from then on), and Atlas's wishlist can
# follow each song through the folder it ended up in (dc_follow in server/atlas.py reads it).

FEW = 6         # songs a folder may hold and still count as a part of an album when its tags don't say how many there are
NO_ALBUM = {"", "unknown", "unknownalbum", "single", "singles", "misc", "music", "songs", "playlist", "downloads", "various", "none"}
EDITION = re.compile(r"\b(deluxe|expanded|special|limited|anniversary|remaster(ed)?|reissue|edition|bonus|explicit|clean|(cd|dis[ck])[\s_.-]*\d+)\b"
                     r"|^\s*(19|20)\d\d\s*$", re.I)
OTHER_TAKE = re.compile(r"\b(live|remix(es|ed)?|instrumentals?|acoustic|demos?|karaoke|sessions?|soundtrack|score)\b", re.I)
JUNK = {".ds_store", "thumbs.db", "desktop.ini"}


def album_name(s):
    """An album's name for telling whether two folders mean the same one: a note on the edition or the disc is dropped
    ("Drukqs (Disc 3)", "Blurryface [Deluxe]"), a note that says it's something else stays ("(Live)", "(Instrumental)")."""
    s = unicodedata.normalize("NFKC", s or "").casefold()
    s = re.sub(r"[\(\[]([^\)\]]*)[\)\]]", lambda m: " " if EDITION.search(m[1]) and not OTHER_TAKE.search(m[1]) else m[0], s)
    s = re.sub(r"[\s,:_-]+(cd|dis[ck])[\s_.-]*\d+\s*$", "", s)
    return re.sub(r"[\W_]+", "", s)


def artist_name(s):
    s = re.split(r"\s+[\(\[]?(?:feat\.?|ft\.?|featuring)\s", unicodedata.normalize("NFKC", s or "").casefold())[0]
    return re.sub(r"[\W_]+", "", re.sub(r"^\s*the\s+", "", s))


def song_tags(path):
    """What a file says it is. Empty where it says nothing or can't be read."""
    tags = D().intake.easy_tags(path)

    def g(*names):
        for k in names:
            try:
                v = tags.get(k) if tags is not None else None
                v = str(v[0]).strip() if v else ""
            except Exception:
                v = ""
            if v:
                return v
        return ""
    total = [g("tracktotal"), g("totaltracks"), g("tracknumber").partition("/")[2]]
    return {"artist": g("albumartist", "album artist") or ("Various Artists" if g("compilation") == "1" else g("artist")),
            "album": g("album"), "title": g("title"), "total": max([int(t) for t in total if t.strip().isdigit()] or [0]),
            "years": re.findall(r"(?:19|20)\d\d", " ".join([g("originaldate"), g("originalyear"), g("date"), g("year")])),
            "rg": g("musicbrainz_releasegroupid").lower()}


def songs_in(e):
    """Every file of an Inbox folder, as paths inside it: (songs, the rest). None when there's a link in it."""
    if os.path.isfile(e["path"]):
        return ([""], []) if is_audio(e["path"]) else ([], [""])
    songs, rest = [], []
    for root, dirs, files in os.walk(e["path"]):
        if any(os.path.islink(os.path.join(root, x)) for x in dirs + files):
            return None
        for f in sorted(files):
            if f.lower() not in JUNK and not f.startswith("._"):
                (songs if is_audio(f) else rest).append(os.path.relpath(os.path.join(root, f), e["path"]))
    return sorted(songs), sorted(rest)


def part_of(songs, whole=False):
    """What a folder holds, from its songs' tags [(path, tags)], when it is a few songs of one album; else None. whole:
    count it in however many songs it has (a folder that was put together before)."""
    keys = {(artist_name(t["artist"]), album_name(t["album"])) for _, t in songs}
    if len(keys) != 1:
        return None
    artist, album = keys.pop()
    total = max(t["total"] for _, t in songs)
    if not artist or artist in ("unknown", "unknownartist") or album in NO_ALBUM:
        return None
    if not whole and (len(songs) >= total if total else len(songs) > FEW):
        return None
    titles = {_tnorm(n) or n.casefold() for n in (file_title({"title": t["title"], "file": os.path.basename(p)}) for p, t in songs)}
    return {"key": (artist, album), "n": len(songs), "titles": titles, "dirs": len({os.path.dirname(p) for p, _ in songs}),
            "years": {y for _, t in songs for y in t["years"]}, "rg": {t["rg"] for _, t in songs if t["rg"]},
            "names": [(t["artist"], t["album"]) for _, t in songs]}


def same_album(a, b):
    """Two parts of one album, with no song in both. An album called like its artist needs more than the name: Weezer
    made six of them, so the year or MusicBrainz's number has to agree too."""
    if a["key"] != b["key"] or a["titles"] & b["titles"]:
        return False
    if a["rg"] and b["rg"]:
        return bool(a["rg"] & b["rg"])
    return a["key"][0] != a["key"][1] or bool(a["years"] & b["years"])


def bundle_plan(parts):
    """Which folders to put together: [(name, part, was it put together before)] -> lists of names, the one the others
    go into first. A folder on its own is in a list too when its songs lie in more than one folder inside it ("Disc 3"
    and "Disc 3 (2)"), which beets would take for that many albums."""
    groups = []
    for name, p, old in sorted(parts, key=lambda x: (not x[2], -x[1]["n"], x[0])):
        g = next((g for g in groups if not (old and g[0][2]) and all(same_album(q, p) for _, q, _ in g)), None)
        if g is not None:
            g.append((name, p, old))
        else:
            groups.append([(name, p, old)])
    return [[n for n, _, _ in g] for g in groups if len(g) > 1 or (g[0][1]["dirs"] > 1 and not g[0][2])]


def book_file():
    return os.path.join(data_dir(), "bundles.json")


def book_load():
    """{"bundles": [{"name", "artist", "album", "at", "gone", "pieces": [{"name", "at", "songs", "files": {there: here}}]}],
    "apart": {folder: when it was taken apart}}. gone: when the folder left the Inbox (imported, trashed)."""
    b = read_json(book_file(), None)
    b = b if isinstance(b, dict) else {}
    return {"v": 1, "bundles": [r for r in b.get("bundles") or [] if isinstance(r, dict) and r.get("name")],
            "apart": b.get("apart") if isinstance(b.get("apart"), dict) else {}}


def book_save(book):
    book["bundles"] = [r for r in book["bundles"] if not r.get("gone") or now() - r["gone"] < 60 * 86400][-200:]
    write_json(book_file(), book)


def bundle_of(name, book=None):
    """What bundles.json says of a folder that is in the Inbox now, or None. The newest record of that name counts: an
    earlier one was imported or trashed."""
    r = next((r for r in reversed((book or book_load())["bundles"]) if r["name"] == name), None)
    return r if r and os.path.isdir(os.path.join(REVIEW, name)) else None


def pieces_here(r):
    """The downloads a bundle still has files of, and how many songs they are."""
    home = os.path.join(REVIEW, r["name"])
    here = [sum(1 for f in p["files"].values() if is_audio(f) and os.path.isfile(os.path.join(home, f))) for p in r["pieces"]]
    return sum(1 for n in here if n), sum(here)


def most(words):
    """The spelling most of them use ("Drukqs", not "drukqs"); the first of those that are used as often."""
    return max(words, key=words.count) if words else ""


def fresh_name(name, taken):
    """A file's name in the folder everything goes into: "07 - Song.flac", or "07 - Song (2).flac" if that's taken."""
    stem, ext = os.path.splitext(name)
    n, out = 2, name
    while out.casefold() in taken:
        out, n = f"{stem} ({n}){ext}", n + 1
    taken.add(out.casefold())
    return out


def bundle_pass():
    """Look over the Inbox for songs of one album in several folders, and put them together. Folders that are still
    changing, or that a job is waiting to work on, are left for the next look."""
    if not BUNDLE or not _st["work"].acquire(blocking=False):
        return 0
    try:
        es, book = entries(), book_load()
        with _st["lock"]:
            busy = {j.get("key") for j in _st["jobs"] + ([_st["running"]] if _st["running"] else [])}
        here, dirty = {e["name"] for e in es}, False
        newest = {}
        for r in book["bundles"]:
            newest[r["name"]] = r
        for r in book["bundles"]:       # what left the Inbox, and what an Undo or a Restore brought back
            there = newest[r["name"]] is r and r["name"] in here
            if bool(r.get("gone")) == there:
                r["gone"], dirty = None if there else now(), True
        for name in [n for n in book["apart"] if n not in here]:
            book["apart"].pop(name)
            dirty = True
        parts, by, wait = [], {}, set()
        for e in es:
            old = e["name"] in newest and not newest[e["name"]].get("gone")
            if not e["files"] or e["key"] in busy or now() - e["changed"] < SETTLE or e["name"] in book["apart"]:
                if old:         # more songs of that album wait for it, or they would start a second folder
                    wait.add((artist_name(newest[e["name"]].get("artist")), album_name(newest[e["name"]].get("album"))))
                continue
            kept = _st["parts"].get(e["key"])
            if not kept or kept[0] != (e["sig"], old):
                found = songs_in(e) if old or e["files"] <= 60 else None      # more songs than that is no part of an album
                part = part_of([(p or e["name"], song_tags(os.path.join(e["path"], p) if p else e["path"])) for p in found[0]], old) \
                    if found and found[0] else None
                kept = _st["parts"][e["key"]] = ((e["sig"], old), part)
            if kept[1]:
                parts.append((e["name"], kept[1], old))
                by[e["name"]] = (e, kept[1])
        made = 0
        for names in bundle_plan([p for p in parts if p[1]["key"] not in wait]):
            made += put_together([by[n] for n in names], book)
        if dirty and not made:
            book_save(book)
        return made
    finally:
        _st["work"].release()


def put_together(group, book):
    """Move the songs of these folders [(entry, part)] into one. The first is where they go when it was put together
    before; otherwise a new folder is made. What goes where is written down before a file moves."""
    first, part = group[0]
    rec = bundle_of(first["name"], book)
    if rec:
        group = group[1:]
    else:
        said = [n for _, p in group for n in p["names"]]
        artist, album = most([a for a, _ in said]), most([b for _, b in said])
        name = D().intake.safe_name(f"{artist} - {album}") or first["name"]
        if os.path.exists(os.path.join(REVIEW, name)):
            name = os.path.basename(D().intake.unique(os.path.join(REVIEW, name + " (songs)")))
        rec = {"name": name, "artist": artist, "album": album, "at": now(), "gone": None, "pieces": []}
        book["bundles"].append(rec)
    home = os.path.join(REVIEW, rec["name"])
    os.makedirs(home, exist_ok=True)
    taken = {f.casefold() for f in os.listdir(home)}
    for e, _ in group:
        songs, rest = songs_in(e) or ([], [])
        files = {p: fresh_name(os.path.basename(p) or e["name"], taken) for p in songs + rest}
        rec["pieces"].append({"name": e["name"], "at": now(), "songs": len(songs), "files": files})
        book_save(book)
        with D().intake._st["move"]:            # the download check moves folders in here too
            for p, new in files.items():
                src = os.path.join(e["path"], p) if p else e["path"]
                if os.path.isfile(src):
                    D().intake.move_any(src, os.path.join(home, new))
            sweep(e["path"])
        old = read_json(lookup_file(e["key"]), None) or {}
        with _st["lock"]:                       # a release Joey had already pasted for one of them holds for them all
            if (old.get("searched") or {}).get("id") and key_of(rec["name"]) not in _st["search"]:
                _st["search"][key_of(rec["name"])] = old["searched"]
        forget_lookup(e["key"])
    _st["list"] = (0, None)
    n, songs = pieces_here(rec)
    print(time.strftime("%F %T"), f"inbox: {songs} songs from {n} downloads are one folder now: {rec['name']}", flush=True)
    return 1


def sweep(path):
    """Take away a folder its files have left. One that still has something in it stays."""
    if not os.path.isdir(path):
        return
    for root, _, files in os.walk(path, topdown=False):
        for f in files:
            if f.lower() in JUNK or f.startswith("._"):
                try:
                    os.remove(os.path.join(root, f))
                except OSError:
                    pass
        try:
            os.rmdir(root)
        except OSError:
            pass


def run_split(job):
    """Take apart: every song goes back into the folder it came in, and those folders are left alone from then on."""
    book = book_load()
    rec = bundle_of(job["name"], book)
    if not rec:
        return "That folder wasn't put together here."
    home, back, songs = os.path.join(REVIEW, rec["name"]), {}, 0
    with D().intake._st["move"]:
        for p in rec["pieces"]:
            loose = "" in p["files"]
            for there, here in p["files"].items():
                src = os.path.join(home, here)
                if not os.path.isfile(src):
                    continue
                if p["name"] not in back:
                    back[p["name"]] = D().intake.unique(os.path.join(REVIEW, p["name"]))
                dest = back[p["name"]] if loose else D().intake.unique(os.path.join(back[p["name"]], there))
                os.makedirs(os.path.dirname(dest), exist_ok=True)
                D().intake.move_any(src, dest)
                songs += is_audio(here)
        sweep(home)
    if not back:
        return "Nothing to take apart: the songs that came in one by one aren't in that folder any more."
    names = [os.path.basename(b) for b in back.values()]
    book["apart"].update({n: now() for n in names})
    rec["gone"] = None if os.path.isdir(home) else now()
    book_save(book)
    if not os.path.isdir(home):
        forget_lookup(job["key"])
    _st.setdefault("back", []).extend(names)
    _st["list"] = (0, None)
    return f"Taken apart: {songs} song{'s' if songs != 1 else ''} back in {len(names)} folder{'s' if len(names) != 1 else ''}. Doctor leaves them as they are now."


# ---------------------------------------------------------------- the trash: batches with a 14-day clock

def stamp(batch, label, origin, **extra):
    meta = {"label": label, "origin": origin, "created": now(), "v": 1}
    meta.update(extra)
    os.makedirs(batch, exist_ok=True)
    write_json(os.path.join(batch, META), meta)
    return meta


def meta_of(batch):
    m = read_json(os.path.join(batch, META), None)
    if m:
        return m
    # A batch from before 2.8: give it a fresh clock from now, so installing this deletes nothing old.
    name = os.path.basename(batch)
    origin = "inbox" if os.path.realpath(os.path.dirname(batch)) == os.path.realpath(INBOX_TRASH) else "library"
    label = re.sub(r"^\d{4}-\d\d-\d\d_\d{6} ", "", name)
    try:
        return stamp(batch, label, origin, legacy=True)
    except OSError:
        return {"label": label, "origin": origin, "created": now(), "legacy": True}


def roots():
    return [(INBOX_TRASH, "inbox"), (D().TRASH, "library")]


def batches():
    out = []
    for root, kind in roots():
        try:
            names = os.listdir(root)
        except OSError:
            continue
        for n in names:
            full = os.path.join(root, n)
            if n.startswith(".") or not os.path.isdir(full):
                continue
            out.append((full, kind))
    return out


def batch_id(path):
    root = "i" if os.path.realpath(os.path.dirname(path)) == os.path.realpath(INBOX_TRASH) else "l"
    return root + ":" + os.path.basename(path)


def batch_path(bid):
    kind, _, name = (bid or "").partition(":")
    if not name or "/" in name or name.startswith("."):
        return None
    root = INBOX_TRASH if kind == "i" else D().TRASH if kind == "l" else None
    path = os.path.join(root, name) if root else None
    return path if path and os.path.isdir(path) else None


def batch_files(path):
    out = []
    for root, dirs, files in os.walk(path):
        for f in files:
            if f == META and root == path:
                continue
            out.append(os.path.join(root, f))
    return out


def api_bin():
    out = []
    for path, kind in batches():
        m = meta_of(path)
        files = batch_files(path)
        audio = [f for f in files if is_audio(f)]
        expires = m["created"] + TRASH_DAYS * 86400
        out.append({"id": batch_id(path), "label": m.get("label"), "origin": m.get("origin", kind), "where": kind,
                    "created": m["created"], "expires": expires, "daysLeft": max(0, round((expires - now()) / 86400, 1)),
                    "files": len(files), "audio": len(audio), "size": sum(D().fsize(f) for f in files if D().fsize(f) > 0),
                    "from": m.get("from"), "album": m.get("album"), "importId": m.get("importId"), "legacy": bool(m.get("legacy")),
                    "sample": [os.path.relpath(f, path) for f in audio[:6]]})
    out.sort(key=lambda b: -b["created"])
    return {"days": TRASH_DAYS, "batches": out, "size": sum(b["size"] for b in out)}


def purge():
    gone = 0
    for path, kind in batches():
        m = meta_of(path)
        if now() - m["created"] > TRASH_DAYS * 86400:
            shutil.rmtree(path, ignore_errors=True)
            gone += 1
            print(time.strftime("%F %T"), "trash: deleted", os.path.basename(path), "after", TRASH_DAYS, "days", flush=True)
    return gone


BACKFILL_AT = os.environ.get("DOCTOR_BACKFILL_AT", "05:15")
BACKFILL_FIRST = float(os.environ.get("DOCTOR_BACKFILL_FIRST", "180"))


def backfill_status():
    st = read_json(os.path.join(D().DATA_DIR, "backfill.json"), None) or {}
    p = _st.get("backfill")
    st["running"] = bool(p and p.poll() is None)
    st["at"] = BACKFILL_AT
    return st


def carried_fine(lines, ignore):
    """The "It's fine" marks to add after the fill-in wrote keys into song files (2.11.0, songkey1). A mark on a file
    that plays short or wrong is tied to the file's size and time (fine_key), so that a changed file is looked at
    again. A key written into its tags changes the time and nothing you can hear, so the mark goes with the file.
    lines: the helper's list, one JSON object per file it wrote ({"path", "old": [size, time], "new": [size, time]}).
    Returns the new marks, without those already there."""
    new = set()
    for line in lines:
        try:
            e = json.loads(line)
            old, to = "playok:%s:%d:%d" % (e["path"], e["old"][0], e["old"][1]), "playok:%s:%d:%d" % (e["path"], e["new"][0], e["new"][1])
        except (ValueError, KeyError, TypeError, IndexError):
            continue
        if old in ignore or old in new:          # "or in new": a file written twice (a key taken out and put back)
            new.add(to)
    return new - set(ignore)


def after_backfill():
    """What Doctor does once the fill-in's process has ended: carry "It's fine" marks over to files that got a key,
    and have Navidrome read the library, because its own watching can miss files in a run of thousands."""
    try:
        with open(os.path.join(D().DATA_DIR, "backfill-keys.jsonl"), encoding="utf-8") as fh:
            lines = fh.readlines()
    except OSError:
        lines = []
    if lines:
        with D()._action_lock:
            ignore = D().load_ignore()
            new = carried_fine(lines, ignore)
            if new:
                D().save_ignore(ignore | new)
                print(f"inbox: {len(new)} \"It's fine\" mark(s) carried over to files that got a key", flush=True)
    st = read_json(os.path.join(D().DATA_DIR, "backfill.json"), None) or {}
    if ((st.get("key") or {}).get("written") or 0) > 0:
        D().nd_rescan_async()


def run_backfill(why):
    """The key, BPM and lyrics for tracks that don't have them (the helper's backfill). Runs as its own process;
    output in backfill.log next to backfill.json."""
    p = _st.get("backfill")
    if p and p.poll() is None:
        return
    path = os.path.join(D().DATA_DIR, "backfill.log")
    try:
        if os.path.getsize(path) > 5_000_000:
            os.replace(path, path + ".1")
    except OSError:
        pass
    try:
        log = open(path, "a", encoding="utf-8")
        log.write(f"\n==== {time.strftime('%F %T')} backfill ({why})\n")
        log.flush()
        with _st["work"]:                              # never while a job writes into an album's files (doctor_album.alone)
            p = subprocess.Popen([PY, HELPER, "backfill"], stdout=log, stderr=log, stdin=subprocess.DEVNULL, env=dict(os.environ))
            _st["backfill"] = p
    except OSError as e:
        print("inbox: backfill didn't start:", e, flush=True)
        return
    p.wait()
    log.close()
    try:
        after_backfill()
    except Exception:
        traceback.print_exc()


def backfill_worker():
    time.sleep(BACKFILL_FIRST)
    if not (read_json(os.path.join(D().DATA_DIR, "backfill.json"), None) or {}).get("finished"):
        run_backfill("first run")
    while True:
        time.sleep(D().seconds_until(BACKFILL_AT))
        try:
            run_backfill("nightly")
        except Exception:
            traceback.print_exc()
        time.sleep(60)


def plugins_worker():
    """Ask beets once at start which plugins load, so the Inbox never shows an old answer from a cached lookup."""
    time.sleep(5)
    try:
        helper(["check"], 180)
    except Exception:
        traceback.print_exc()


def purge_worker():
    while True:
        try:
            purge()
        except Exception:
            traceback.print_exc()
        time.sleep(3600)


def trash_folder(e, label=None, origin="inbox", **extra):
    """Move one Review folder (or file) into its own Inbox trash batch."""
    os.makedirs(INBOX_TRASH, exist_ok=True)
    safe = re.sub(r"[^\w\- ]+", "_", label or e["name"])[:60].strip() or "folder"
    batch = D().intake.unique(os.path.join(INBOX_TRASH, time.strftime("%Y-%m-%d_%H%M%S") + " " + safe))
    stamp(batch, label or e["name"], origin, **{"from": e["path"], **extra})
    D().intake.move_any(e["path"], os.path.join(batch, os.path.basename(e["path"])))
    _st["list"] = (0, None)
    return batch


def file_in(e, rel):
    """The file `rel` names inside an Inbox folder, or None. Only a plain file under the folder: no way out of it, no
    folder, no link, nothing hidden that the page doesn't list."""
    parts = (rel or "").split("/")
    if not rel or len(rel) > 1000 or "\0" in rel or any(p in ("", ".", "..") for p in parts) \
            or any(p.startswith(".") for p in parts[:-1]):
        return None
    root = e["path"]
    if not os.path.isdir(root):
        return None
    full = os.path.join(root, *parts)
    if os.path.islink(full) or not os.path.isfile(full):
        return None
    real = os.path.realpath(root)
    if os.path.commonpath([os.path.realpath(full), real]) != real:
        return None
    return full


def trash_file(e, rel):
    """Move one file out of an Inbox folder into a trash batch of its own (Joey, Dec 18: "an option to delete a specific
    file from the import", a second copy of a song in another format). The batch keeps it under the folder's name and
    its place in it, so Restore puts it back where it was. Then beets looks the folder up again, with the same search
    if one was typed. Returns the batch, or None if there's no such file."""
    full = file_in(e, rel)
    if not full:
        return None
    rel = os.path.relpath(full, e["path"])
    os.makedirs(INBOX_TRASH, exist_ok=True)
    name = os.path.basename(full)
    safe = re.sub(r"[^\w\- ]+", "_", name)[:60].strip() or "file"
    batch = D().intake.unique(os.path.join(INBOX_TRASH, time.strftime("%Y-%m-%d_%H%M%S") + " " + safe))
    stamp(batch, name, "file", **{"from": full, "folder": e["name"], "rel": rel})
    dest = os.path.join(batch, e["name"], rel)
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    try:
        D().intake.move_any(full, dest)
    except BaseException:
        shutil.rmtree(batch, ignore_errors=True)
        raise
    rec = read_json(lookup_file(e["key"]), None) or {}
    with _st["lock"]:
        if rec.get("searched") and e["key"] not in _st["search"]:
            _st["search"][e["key"]] = rec["searched"]
        _st["fails"].pop(e["key"], None)
        if e["key"] not in _st["prio"]:
            _st["prio"].append(e["key"])
    _st["list"] = (0, None)
    _st["kick"].set()
    return batch


def trash_file_action(f):
    """(message, trash batch id or None) for POST inbox_trash_file {key, rel}."""
    e = entry(f.get("key", ""))
    if not e:
        return "That folder isn't in the Inbox any more.", None
    j = job_for(e["key"])
    if j and j.get("state") in ("queued", "running"):
        return "That folder is already being worked on. Try again when it's done.", None
    batch = trash_file(e, f.get("rel", ""))
    if not batch:
        return "That file isn't in this folder any more.", None
    print(time.strftime("%F %T"), "inbox: trashed", os.path.join(e["name"], f.get("rel", "")), flush=True)
    return f"Moved {os.path.basename(f.get('rel', ''))} to the trash (kept {TRASH_DAYS:g} days). beets looks the folder up again.", \
        batch_id(batch)


def restore_file_batch(path, m):
    """A file taken out of an Inbox folder goes back to its place in that folder. If the folder has gone (imported or
    trashed since), it comes back as a folder of its own with the old name; a name that's taken gets a number."""
    moved = []
    for f in batch_files(path):
        rel = os.path.relpath(f, path)
        dest = os.path.join(REVIEW, rel)
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        dest = D().intake.unique(dest)       # a new copy may have come in since
        D().intake.move_any(f, dest)
        moved.append(os.path.relpath(dest, REVIEW))
    shutil.rmtree(path, ignore_errors=True)
    _st["list"] = (0, None)
    folder = m.get("folder") or ""
    e = next((x for x in entries() if x["name"] == folder), None) if folder else None
    if e:
        with _st["lock"]:
            rec = read_json(lookup_file(e["key"]), None) or {}
            if rec.get("searched") and e["key"] not in _st["search"]:
                _st["search"][e["key"]] = rec["searched"]
            if e["key"] not in _st["prio"]:
                _st["prio"].append(e["key"])
        _st.setdefault("back", []).append(folder)
    _st["kick"].set()
    return "Back in the Inbox: " + ", ".join(moved) if moved else "That batch was empty."


def restore_inbox_batch(path, m):
    if m.get("origin") == "file":
        return restore_file_batch(path, m)
    moved = []
    for child in sorted(os.listdir(path)):
        if child == META:
            continue
        src = os.path.join(path, child)
        dest = D().intake.unique(os.path.join(REVIEW, child))
        D().intake.move_any(src, dest)
        moved.append(os.path.basename(dest))
    _st.setdefault("back", []).extend(moved)
    shutil.rmtree(path, ignore_errors=True)
    _st["list"] = (0, None)
    _st["kick"].set()
    return "Back in the Inbox: " + ", ".join(moved) if moved else "That batch was empty."


def restore_library_batch(path, m):
    """Put library files back where they were and add them to beets again from their tags. Anything whose old place
    is taken goes to the Inbox instead."""
    lib_dir = D().LIB_DIR
    files = batch_files(path)
    back, clash = [], []
    for f in files:
        rel = os.path.relpath(f, path)
        dest = os.path.join(lib_dir, rel)
        if os.path.exists(dest):
            clash.append(f)
            continue
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        D().intake.move_any(f, dest)
        back.append(dest)
    msgs = []
    by_dir = {}
    for f in back:
        if is_audio(f):
            by_dir.setdefault(os.path.dirname(f), []).append(f)
    for d, fs in sorted(by_dir.items()):
        out = helper(["readd"] + sorted(fs), LOOKUP_TIMEOUT)
        if out.get("ok"):
            msgs.append(f"{out.get('albumartist')} – {out.get('album')} is back in the library ({out.get('tracks')} tracks)")
        else:
            msgs.append(f"{os.path.relpath(d, lib_dir)}: files are back but beets didn't take them ({out.get('error')}); "
                        "import that folder from the Inbox")
    if clash:
        dest = D().intake.unique(os.path.join(REVIEW, (m.get("label") or os.path.basename(path))[:80].replace("/", "_")))
        os.makedirs(dest, exist_ok=True)
        for f in clash:
            D().intake.move_any(f, D().intake.unique(os.path.join(dest, os.path.basename(f))))
        msgs.append(f"{len(clash)} file(s) whose old place is taken went to the Inbox ({os.path.basename(dest)})")
        _st.setdefault("back", []).append(os.path.basename(dest))
    shutil.rmtree(path, ignore_errors=True)
    D().invalidate()
    D().nd_rescan_async()
    _st["list"] = (0, None)
    return ". ".join(msgs) + "." if msgs else "Restored."


def restore_batch(bid):
    path = batch_path(bid)
    if not path:
        return "That trash batch isn't there any more."
    m = meta_of(path)
    if batch_id(path).startswith("i:"):
        return restore_inbox_batch(path, m)
    if m.get("origin") == "repair":           # the file that a repair took out: the same as its Undo
        msg = D().repair.restore(path)
        if msg:
            return msg
    if m.get("origin") == "cover":            # the covers that an album's new one took the place of: the same
        msg = D().albumset.restore(path)
        if msg:
            return msg
    return restore_library_batch(path, m)


# ---------------------------------------------------------------- import history

def history_file():
    return os.path.join(data_dir(), "history.json")


def history():
    return read_json(history_file(), [])


def history_save(h):
    write_json(history_file(), h[-300:])


def api_history():
    h = history()
    out = []
    for r in reversed(h):
        r = dict(r)
        r["undoable"] = not r.get("undone") and not r.get("merged") and now() - r.get("at", 0) < TRASH_DAYS * 86400
        out.append(r)
    return {"days": TRASH_DAYS, "imports": out[:100]}


# ---------------------------------------------------------------- jobs (one at a time, in order)

def queue(job):
    job = dict(job, id=secrets.token_hex(4), queued=now())
    with _st["lock"]:
        if job.get("key") and any(j.get("key") == job["key"] for j in _st["jobs"] + ([_st["running"]] if _st["running"] else [])):
            return None
        _st["jobs"].append(job)
    _st["jkick"].set()
    return job


def job_worker():
    while True:
        job = None
        with _st["lock"]:
            if _st["jobs"]:
                job = _st["jobs"].pop(0)
                _st["running"] = dict(job, started=now())
                _st["back"] = []
        if not job:
            _st["jkick"].wait(30)
            _st["jkick"].clear()
            continue
        try:
            D().bind_beets()
            with _st["work"]:
                msg = RUN[job["op"]](job)
            ok = not str(msg).startswith(("Error", "Couldn't", "Nothing", "That "))
        except Exception as ex:
            traceback.print_exc()
            msg, ok = f"Error: {ex}", False
        print(time.strftime("%F %T"), "inbox job", job["op"], job.get("name") or job.get("bid") or "", "→", msg, flush=True)
        with _st["lock"]:
            _st["running"] = None
            _st["done"].append(dict(job, state="done" if ok else "failed", msg=msg, ended=now(),
                                    back=[key_of(n) for n in _st.get("back") or []]))
            _st["done"] = _st["done"][-60:]
        _st["ran"] += 1
        _st["list"], _st["songs"] = (0, None), (0, None)
        try:
            D().invalidate()
        except Exception:
            pass
        _st["kick"].set()


def run_trash(job):
    e = entry(job["key"])
    if not e:
        return "That folder isn't in the Inbox any more."
    trash_folder(e)
    forget_lookup(e["key"])
    return f"Moved {e['name']} to the trash (kept {TRASH_DAYS:g} days)."


HAVE_IT = "you already have this album, so it was skipped"      # the helper's words for it (atlas_beets.cmd_import)


def run_import(job):
    e = entry(job["key"])
    if not e:
        return "That folder isn't in the Inbox any more."
    rec = lookup_of(e) or {}
    if job.get("single"):       # one of a bundle. Asked again now: the one before it may have brought its album, or the song
        single, how = single_of(e, rec)
        if not how:
            why = {"here": "the song is in your library already", "look": "it needs a look"}.get(single, "it changed since, and is looked up again")
            return f"Couldn't import {e['name']}: {why}."
        job = dict(job, **how)
    choices = list(job.get("choices") or [])
    dup = job.get("dup") or "skip"
    replaced = None
    had, facts = picked(e, rec, choices)     # the copies you already have of each album in the folder, for its match
    old = {d["id"] for ds in had.values() for d in ds}
    # "Replace the copy you have": the old album goes to the trash first (restorable), then the new one comes in.
    if dup == "replace":
        no = unasked(had, job.get("replace"))
        if no:
            return no
        if old:
            D_ = D()
            first = D_.LIB.get_album(sorted(old)[0])
            label = f"replaced {first.albumartist} - {first.album}" if first else "replaced album"
            batch = D_.new_batch(label)
            with D_._action_lock:
                for aid in sorted(old):
                    D_.trash_album(aid, batch)
            stamp(batch, label, "replace", importFolder=e["name"], albums=sorted(old))
            replaced = batch_id(batch)
            D_._nd["kick"].set()
        dup = "keep"
    # "Merge": the folder comes in as that album's own release, so the track numbers line up, and then the songs the
    # album is missing move into it (merge_songs). beets' own merge re-tags both copies as whatever was picked for
    # the folder, which for two songs is rarely the edition you have.
    into = {}
    if dup == "merge":
        if any(len(ds) > 1 for ds in had.values()):
            return "You have more than one copy of this album already. Settle those under Doctor’s Duplicates first, then merge."
        into = {n: ds[0] for n, ds in had.items() if ds}
        choices = [f"{n}={into[n]['mbid']}" if n in into and CHOICE.match(f"{n}={into[n]['mbid']}") else f"{n}={v}"
                   for n, _, v in (c.partition("=") for c in choices)]
        dup = "keep" if into else "skip"
    # "Skip": which albums are copies is said here too, not by beets, which goes by the name alone and would skip the
    # 2001 "Weezer" because the 1994 one is there. A second copy inside the folder itself counts as well. beets still
    # decides when the lookup is out of date or doesn't have the chosen match.
    mine = []
    if dup == "skip" and choices and not rec.get("stale") \
            and all(c.partition("=")[2] == "skip" or c.partition("=")[0] in had for c in choices):
        coming = []
        for i, (n, _, v) in enumerate(c.partition("=") for c in list(choices)):
            if v == "skip":
                continue
            f = facts[n]
            if had[n] or any((f["artist"], f["album"]) == (x["artist"], x["album"]) and not other_album(f, x) for x in coming):
                choices[i] = f"{n}=skip"
                mine.append(n)
            else:
                coming.append(f)
        if mine and not coming:
            return f"Couldn't import {e['name']}: Nothing was imported: {HAVE_IT}"
        dup = "keep"
    args = ["import", e["path"], "--dup", dup]
    for c in choices:
        args += ["--choice", c]
    for s in job.get("set") or []:
        args += ["--set", s]
    if into:
        args += ["--same-titles"]
        for s in job.get("same") or []:
            args += ["--same", s]
    _st["ask"].pop(e["key"], None)
    out = helper(args, IMPORT_TIMEOUT)
    if not out.get("ok"):
        asks = [q for p in out.get("skipped") or [] for q in p.get("ask") or []]
        if asks:
            has = {i.mb_trackid for d in into.values() for i in D().LIB.get_album(d["id"]).items()}
            for q in asks:
                q["here"] = q["id"] in has
            _st["ask"][e["key"]] = {"sig": e["sig"], "ask": asks}
        if replaced:
            restore_batch(replaced)
        return "Couldn't import " + e["name"] + ": " + (out.get("error") or "beets said no") + \
            (" The copy you had is back where it was." if replaced else "")
    imp = out.get("imported") or []
    for p in out.get("skipped") or []:
        if str(p.get("n")) in mine:
            p["why"] = HAVE_IT
    rec_id = secrets.token_hex(5)
    leftovers = None
    _st["list"] = (0, None)
    e2 = entry(e["key"])
    if e2 and not e2["files"]:
        # beets moved the music; what's left (cover scans, logs, cue sheets) goes to the trash with the import, so an
        # undo can put it back. An empty folder just goes.
        if os.path.isdir(e2["path"]) and not any(os.scandir(e2["path"])):
            os.rmdir(e2["path"])
        else:
            b = trash_folder(e2, label=f"leftovers of {e['name']}", origin="leftovers", importId=rec_id)
            leftovers = batch_id(b)
        _st["list"] = (0, None)
    h = history()
    h.append({"id": rec_id, "at": now(), "name": e["name"], "albums": [
        {k: a.get(k) for k in ("albumId", "albumartist", "album", "year", "mbid", "dir", "art")} | {"tracks": len(a.get("paths") or [])}
        for a in imp], "replaced": replaced, "leftovers": leftovers, "dup": job.get("dup") or "skip",
        "skipped": out.get("skipped") or [], "set": job.get("set") or []})
    history_save(h)
    forget_lookup(e["key"])
    carried = carry_covers(replaced, imp) if replaced else 0
    if into:
        h[-1]["merged"], msg = merge_songs(imp, into)
        odd = h[-1]["stayed"] = [t for a in imp for t in a.get("odd") or []]    # songs the release you have doesn't know stay in the Inbox
        for m in h[-1]["merged"]:            # the history names the album the songs went into, not one that's gone
            for a in h[-1]["albums"]:
                if a.get("albumId") == m["from"] and not m["kept"]:
                    a["albumId"] = m["into"]
        history_save(h)
        D().nd_rescan_async()
        if odd:
            msg += f" {len(odd)} stayed in the Inbox, because {'they aren’t' if len(odd) > 1 else 'it isn’t'} on the release you have: " + \
                ", ".join(f"“{t}”" for t in odd[:4]) + (f" and {len(odd) - 4} more." if len(odd) > 4 else ".")
        return msg
    D().nd_rescan_async()
    names = ", ".join(f"{a.get('albumartist')} – {a.get('album')}" for a in imp)
    extra = f" ({len(out.get('skipped'))} album(s) in the folder skipped)" if out.get("skipped") else ""
    return f"Imported {names}{extra}." + (" The copy you had is in the trash." if replaced else "") + \
        (" Kept the animated cover from the copy you had." if carried else "")


ANIMATED = "cover.webp"


def merge_songs(imported, into):
    """The second half of a merge. Each album that just came in (imported, from the helper) next to the copy you had
    (into: album number in the folder -> that copy): the songs the copy lacks move into it, as on Doctor's Duplicates
    page, and what is left of the new one goes to the trash. If a song the copy lacks can't be placed (the two don't
    share a track layout), nothing is trashed and both stay. Returns (what happened, for the history; the message)."""
    D_ = D()
    did, said = [], []
    with D_._action_lock:
        D_.invalidate()
        r = D_.report()
        by = D_.items_by_album(r)
        for a in imported:
            t = into.get(str(a.get("n")))
            old, new = r["albums"].get(t["id"]) if t else None, r["albums"].get(a.get("albumId"))
            if not old or not new or old["id"] == new["id"]:
                continue
            name = f"{old['albumartist']} – {old['album']}"
            fill = D_.fill_ins(old, [new], by)
            left = [i for i in D_.songs_lacking(old, [old, new], by) if i["id"] not in fill]
            batch = D_.new_batch(f"merged into {old['albumartist']} - {old['album']}")
            moved, problems = D_.merge_into(old["id"], fill, batch) if fill else (0, [])
            extra = 0
            if not left and D_.LIB.get_album(new["id"]):
                extra = new["tracks"] - moved
                D_.trash_album(new["id"], batch)
            if os.listdir(batch) == [META]:
                shutil.rmtree(batch, ignore_errors=True)
            did.append({"from": new["id"], "into": old["id"], "items": fill, "moved": moved, "trashed": extra,
                        "kept": len(left)})
            now_has = f"it now has {old['tracks'] + moved}" + (f" of {old['expected']}" if old["expected"] else "") + " songs"
            if left:
                msg = (f"Added {moved} to {name}, but " if moved else f"Nothing could be added to {name}: ") + \
                    f"{len(left)} song{'s' if len(left) != 1 else ''} in the folder {'don’t' if len(left) != 1 else 'doesn’t'} " \
                    "line up with its tracks. The rest came in as a second copy; Doctor’s Duplicates shows both."
            elif moved:
                msg = f"Added {moved} song{'s' if moved != 1 else ''} to {name}: {now_has}."
            else:
                msg = f"{name} already has every song in this folder, so nothing was added."
            if extra:
                msg += f" The {extra} it already had went to the trash, kept {TRASH_DAYS:g} days." if extra > 1 else \
                    f" The one it already had went to the trash, kept {TRASH_DAYS:g} days."
            said.append(msg + (" " + "; ".join(problems) if problems else ""))
        D_.invalidate()
    return did, " ".join(said) or "Imported. Nothing in it matched an album you have, so there was nothing to merge."


def carry_covers(bid, imported):
    """After an import that replaced a copy: an album that came in without an animated cover (Apple has none for it
    any more, or the hook failed) gets the one the replaced copy had, from the trash batch. It's copied, so the batch
    still holds everything for a restore. The cover from the same folder wins; otherwise, with one album imported and
    one cover in the batch, that one. Returns how many albums got a cover."""
    path = batch_path(bid)
    if not path:
        return 0
    old = [os.path.join(r, f) for r, _, fs in os.walk(path) for f in fs if f == ANIMATED]
    n = 0
    for a in imported:
        d = a.get("dir")
        if not old or not d or not os.path.isdir(d) or os.path.exists(os.path.join(d, ANIMATED)):
            continue
        rel = os.path.relpath(d, D().LIB_DIR)
        src = next((o for o in old if os.path.relpath(os.path.dirname(o), path) == rel), None)
        if not src and len(old) == 1 and len(imported) == 1:
            src = old[0]
        if not src:
            continue
        try:
            tmp = os.path.join(d, ".cover.carry")
            shutil.copyfile(src, tmp)
            os.replace(tmp, os.path.join(d, ANIMATED))
            n += 1
        except OSError as e:
            print(time.strftime("%F %T"), "inbox: couldn't carry the animated cover into", d, e, flush=True)
    return n


def run_undo(job):
    h = history()
    r = next((x for x in h if x["id"] == job["hid"]), None)
    if not r:
        return "That import isn't in the history."
    if r.get("undone"):
        return "That import was already undone."
    back, lost = [], []
    for i, a in enumerate(r.get("albums") or []):
        if a.get("back"):                       # an earlier Undo got this far
            back.append(a["back"])
            continue
        base = r["name"] if i == 0 else f"{r['name']} ({i + 1})"
        dest = D().intake.unique(os.path.join(REVIEW, base))
        out = helper(["unimport", str(a["albumId"]), dest], LOOKUP_TIMEOUT)
        if not out.get("ok"):
            lost.append(f"Couldn't undo {a.get('album')}: {out.get('error')}")
            if D().LIB.get_album(int(a["albumId"])) is None:
                continue                        # it was trashed since: the others go back all the same
            return lost[-1]
        a["back"] = os.path.basename(dest)
        history_save(h)
        back.append(a["back"])
    if not back:
        return lost[0] if lost else "There was no album in that import."
    _st.setdefault("back", []).extend(back)
    msg = " ".join(["Back in the Inbox: " + ", ".join(back) + "."] + lost)
    lp, dest = batch_path(r.get("leftovers") or ""), os.path.join(REVIEW, back[0])
    if lp and os.path.isdir(dest):      # else that folder left the Inbox since, and what is left of it stays in the trash
        for path in batch_files(lp):
            D().intake.move_any(path, D().intake.unique(os.path.join(dest, os.path.basename(path))))
        shutil.rmtree(lp, ignore_errors=True)
    if r.get("replaced") and batch_path(r["replaced"]):
        msg += " " + restore_batch(r["replaced"])
    r["undone"] = now()
    history_save(h)
    D().invalidate()
    D().nd_rescan_async()
    _st["list"] = (0, None)
    _st["kick"].set()
    return msg


def run_restore(job):
    return restore_batch(job["bid"])


def run_delete(job):
    path = batch_path(job["bid"])
    if not path:
        return "That trash batch isn't there any more."
    shutil.rmtree(path, ignore_errors=True)
    return "Deleted for good."


RUN = {"trash": run_trash, "import": run_import, "undo": run_undo, "restore": run_restore, "delete": run_delete, "split": run_split}


def start():
    for d in (REVIEW, INBOX_TRASH):
        try:
            os.makedirs(d, exist_ok=True)
        except OSError as e:
            print(f"inbox: can't create {d}: {e}", flush=True)
    nd = os.path.join(INBOX_TRASH, ".ndignore")  # keeps the trash out of Navidrome if it scans the whole Music folder
    if os.path.isdir(INBOX_TRASH) and not os.path.exists(nd):
        try:
            open(nd, "w").close()
        except OSError:
            pass
    for fn in (lookup_worker, job_worker, purge_worker, backfill_worker, plugins_worker):
        threading.Thread(target=fn, daemon=True).start()
    print(f"Inbox {INBOX_VERSION}: {REVIEW} · trash {INBOX_TRASH} + library trash · kept {TRASH_DAYS:g} days · "
          f"helper {'found' if os.path.exists(HELPER) else 'MISSING'} ({HELPER}) · key, BPM and lyrics fill-in nightly at {BACKFILL_AT}", flush=True)


# ---------------------------------------------------------------- actions (POST /api/action)

DUPS = {"keep", "replace", "merge", "skip"}
# A match is a MusicBrainz release (36 characters) or a Spotify album (22 letters and digits, case-sensitive).
CHOICE = re.compile(r"^\d{1,3}=(asis|skip|[0-9a-fA-F-]{36}|[0-9A-Za-z]{22})$")
MBID_IN = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", re.I)
# Same pattern as atlas_beets.SPOTIFY: a bare ID, an open.spotify.com/album/ link, or a spotify:album: URI.
SPOTIFY_ALBUM = re.compile(r"(?:^|open\.spotify\.com/(?:intl-[A-Za-z-]+/)?album/|spotify:album:)([0-9A-Za-z]{22})(?![0-9A-Za-z])")
SET_OK = re.compile(r"^(album|albumartist|artist|year|original_year|genre|label|catalognum|comments|albumtype|albumdisambig|country|media|composer|grouping)=.{0,300}$")


def action(f):
    op = f.get("op", "")
    multi = f.get("_multi") or {}
    if op == "inbox_lookup":
        e = entry(f.get("key", ""))
        if not e:
            return "That folder isn't in the Inbox any more."
        s = {k: f.get(k, "").strip()[:300] for k in ("id", "artist", "album") if f.get(k, "").strip()}
        if s.get("id") and not (MBID_IN.search(s["id"]) or SPOTIFY_ALBUM.search(s["id"])):
            if re.search(r"spotify\.(com|link)/|^spotify:", s["id"], re.I):
                return "That Spotify link isn't to an album. Paste the album's own link (open.spotify.com/album/…)."
            return "That doesn't look like a MusicBrainz release link or a Spotify album link."
        with _st["lock"]:
            _st["search"][e["key"]] = s
            _st["fails"].pop(e["key"], None)
            if e["key"] not in _st["prio"]:
                _st["prio"].insert(0, e["key"])
        _st["kick"].set()
        return "Looking it up " + ("with that release" if s.get("id") else "with that search" if s else "again") + "…"
    if op == "inbox_import":
        e = entry(f.get("key", ""))
        if not e:
            return "That folder isn't in the Inbox any more."
        choices = [c for c in multi.get("choice", []) if c]
        if not choices or not all(CHOICE.match(c) for c in choices):
            return "Error: pick a match (or as-is) for every album first."
        dup = f.get("dup") or "skip"
        if dup not in DUPS:
            return "Error: unknown choice for duplicates."
        sets = [s for s in multi.get("set", []) if s]
        if not all(SET_OK.match(s) for s in sets):
            return "Error: one of the tag edits isn't allowed."
        job = {"op": "import", "key": e["key"], "name": e["name"], "choices": choices, "dup": dup, "set": sets}
        if multi.get("same"):       # his yes to what asked_of asks: only what was asked
            job["same"] = [f"{q['id']}={q['rel']}" for q in asked_of(e) if q["rel"] in multi["same"]]
        if dup == "replace":
            job["replace"] = multi.get("replace")
            no = unasked(picked(e, lookup_of(e), choices)[0], job["replace"])
            if no:
                return no
        j = queue(job)
        return f"Importing {e['name']}…" if j else "That folder is already being worked on."
    if op == "inbox_import_best":
        keys = [k for k in multi.get("keys", []) if k] or [f.get("key", "")]
        started, skipped = [], []
        for k in keys:
            e = entry(k)
            rec = lookup_of(e) if e else None
            best = best_of(rec) if rec and not rec.get("error") and not rec.get("stale") else None
            if not e or state_of(e, rec, best) != "ready":
                skipped.append(e["name"] if e else k)
                continue
            choices = [f"{b['n']}={b['id']}" for b in best]
            if queue({"op": "import", "key": k, "name": e["name"], "choices": choices, "dup": "skip"}):
                started.append(e["name"])
        if not started:
            return "Nothing was ready to import on its own (it needs a 90%+ match, no missing tracks, no file on another song’s track and no copy already in the library)."
        return f"Importing {len(started)}…" + (f" Left {len(skipped)} for you to look at." if skipped else "")
    if op == "inbox_trash":
        keys = [k for k in multi.get("keys", []) if k] or [f.get("key", "")]
        n = 0
        for k in keys:
            e = entry(k)
            if e and queue({"op": "trash", "key": k, "name": e["name"]}):
                n += 1
        if not n:
            return "Nothing to trash."
        return f"Moving {n} to the trash…"
    if op == "inbox_split":
        e = entry(f.get("key", ""))
        if not e or not bundle_of(e["name"]):
            return "That folder wasn't put together here."
        j = queue({"op": "split", "key": e["key"], "name": e["name"]})
        return f"Taking {e['name']} apart…" if j else "That folder is already being worked on."
    if op == "inbox_undo":
        if not any(x["id"] == f.get("id") for x in history()):
            return "That import isn't in the history."
        queue({"op": "undo", "hid": f.get("id"), "name": f.get("id")})
        return "Undoing that import…"
    if op in ("bin_restore", "bin_delete"):
        if not batch_path(f.get("id", "")):
            return "That trash batch isn't there any more."
        queue({"op": "restore" if op == "bin_restore" else "delete", "bid": f["id"], "name": f["id"]})
        return "Restoring…" if op == "bin_restore" else "Deleting…"
    return "Unknown action."
