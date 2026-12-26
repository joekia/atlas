"""Library Doctor: a small web dashboard that finds and fixes problems in a beets library.

Runs with the Python that ships with beets (no extra packages). Every delete goes
through beets so the database stays in sync, and files are moved to a trash folder
inside the library (hidden from Navidrome) instead of being erased.

Env vars:
  BEETSDIR        beets config folder (default /config/beets)
  DOCTOR_PORT     web port (default 8020)
  DOCTOR_DATA     where ignore list + fonts live (default $BEETSDIR/library-doctor)
  DOCTOR_TRASH    trash folder (default <library dir>/.doctor-trash)
  DOCTOR_BASE     URL path it lives under behind a proxy, e.g. /doctor (default: none)
  DOCTOR_CHECK_AT time of the nightly check, container local time (default 04:30)
"""
import calendar
import html
import json
import os
import re
import secrets
import shutil
import subprocess
import tempfile
import hashlib
import threading
import urllib.error
import urllib.request
import time
import traceback
import unicodedata
from collections import defaultdict
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, quote, unquote, urlencode, urlparse

os.environ.setdefault("BEETSDIR", "/config/beets")

from beets import config  # noqa: E402
from beets.library import Album, Library  # noqa: E402
import doctor_intake as intake  # noqa: E402
import doctor_inbox as inbox  # noqa: E402
import doctor_lyrics as live  # noqa: E402
import doctor_playlists as ndlists  # noqa: E402
import doctor_plays as ndplays  # noqa: E402
import doctor_repair as repair  # noqa: E402

AUDIO = {".flac", ".mp3", ".m4a", ".aac", ".ogg", ".opus", ".wav", ".aif", ".aiff",
         ".alac", ".wv", ".ape", ".dsf", ".dff", ".wma"}
LOSSLESS = {"FLAC", "ALAC", "WAV", "AIFF", "WAVPACK", "APE", "DSF", "DFF"}
COVER_NAMES = ("cover", "folder", "front", "album")

PORT = int(os.environ.get("DOCTOR_PORT", "8020"))
DATA_DIR = os.environ.get("DOCTOR_DATA", os.path.join(os.environ["BEETSDIR"], "library-doctor"))
FONT_DIRS = [os.path.join(DATA_DIR, "fonts"), os.path.join(os.environ["BEETSDIR"], "atlas", "fonts")]
IGNORE_FILE = os.path.join(DATA_DIR, "ignore.json")
TOKEN = secrets.token_urlsafe(24)
BASE = "/" + os.environ.get("DOCTOR_BASE", "").strip("/") if os.environ.get("DOCTOR_BASE", "").strip("/") else ""

LIB = Library(config["library"].as_filename(), config["directory"].as_filename())
try:
    from beets import context as _beets_context  # beets 2.14+: the music folder lives in a per-thread context
except ImportError:
    _beets_context = None


def bind_beets():
    """Every thread that reads or writes beets paths must call this first, or paths come back relative."""
    if _beets_context is not None:
        _beets_context.set_music_dir(LIB.directory)
LIB_DIR = os.path.realpath(os.fsdecode(LIB.directory))
TRASH = os.path.realpath(os.environ.get("DOCTOR_TRASH", os.path.join(LIB_DIR, ".doctor-trash")))


# ---------------------------------------------------------------- helpers

def p(path):
    return os.fsdecode(path) if path else ""


def fsize(path):
    try:
        return os.path.getsize(path)
    except OSError:
        return -1


def human(n):
    n = float(max(n, 0))
    for unit in ("B", "KB", "MB", "GB", "TB"):
        if n < 1024 or unit == "TB":
            return f"{n:.0f} {unit}" if unit in ("B", "KB") else f"{n:.1f} {unit}"
        n /= 1024


def esc(s):
    return html.escape(str(s if s is not None else ""))


def rel(path):
    try:
        return os.path.relpath(path, LIB_DIR)
    except ValueError:
        return path


def inside_library(path):
    real = os.path.realpath(path)
    return real != LIB_DIR and real.startswith(LIB_DIR + os.sep) and not real.startswith(TRASH)


def norm(s):
    s = unicodedata.normalize("NFKC", s or "").casefold()
    s = re.sub(r"[\(\[\{][^\)\]\}]*[\)\]\}]", " ", s)
    s = re.sub(r"\b(deluxe|remaster(ed)?|expanded|edition|anniversary|bonus|version)\b", " ", s)
    s = re.sub(r"[^\w]+", " ", s)
    return " ".join(s.split())


def has_suffix(folder):
    return bool(re.search(r"[\[\(][^\]\)]*[\]\)]\s*$", re.sub(r"^\(\d{4}\)\s*", "", folder)))


def load_ignore():
    try:
        with open(IGNORE_FILE) as f:
            return set(json.load(f))
    except (OSError, ValueError):
        return set()


def save_ignore(keys):
    os.makedirs(DATA_DIR, exist_ok=True)
    with open(IGNORE_FILE, "w") as f:
        json.dump(sorted(keys), f, indent=1)


# ---------------------------------------------------------------- scanning

_cache = {"t": 0, "r": None}
_scan_lock = threading.Lock()
_action_lock = threading.Lock()


def report(force=False):
    if not force and _cache["r"] and time.time() - _cache["t"] < 30:
        return _cache["r"]
    with _scan_lock:
        if not force and _cache["r"] and time.time() - _cache["t"] < 30:
            return _cache["r"]
        r = scan()
        _cache.update(t=time.time(), r=r)
    mb_prefetch([a["mb_albumid"] for a in r["incomplete"] if a["mb_albumid"]])
    return r


def invalidate():
    _cache["r"] = None


def duplicate_groups(asum, by_album):
    """The albums that may be copies of one album: [([album ids, in order], [why])], for groups of two or more.
    A release group or a folder in common always joins two albums. The same artist and title joins them only when
    neither is clearly another album of that name (inbox.other_album, the Inbox's rule: Weezer, 1994 and 2001), and
    never when that would put two such albums in one group through a third. So the pairs with the most songs in common
    go first: a copy nobody dated goes with the album whose songs it has."""
    parent = {aid: aid for aid in asum}
    members = {aid: [aid] for aid in asum}

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    def join(a, b):
        a, b = find(a), find(b)
        if a != b:
            parent[b] = a
            members[a] += members.pop(b)

    by_name = "Same artist + title"
    keys = defaultdict(list)
    for aid, s in asum.items():
        if s["rg"]:
            keys[("Same release group", s["rg"])].append(aid)
        name = norm(s["album"])
        if name:
            keys[(by_name, norm(s["albumartist"]) + "|" + name)].append(aid)
        for d in s["dirs"]:
            keys[("Same folder", d)].append(aid)
    pairs, facts, songs = [], {}, {}
    for (why, _), ids in keys.items():
        if why != by_name:
            for other in ids[1:]:
                join(ids[0], other)
        elif len(ids) > 1:
            for aid in ids:
                s, titles = asum[aid], [i["title"] for i in by_album.get(aid, [])]
                facts[aid] = {"id": s["mb_albumid"], "rg": s["rg"], "year": s["original_year"] or s["year"], "titles": titles}
                songs[aid] = {norm(t) for t in titles} - {""}
            for n, a in enumerate(sorted(ids)):
                for b in sorted(ids)[n + 1:]:
                    common = len(songs[a] & songs[b]) / (min(len(songs[a]), len(songs[b])) or 1)
                    pairs.append((-common, facts[a]["year"] != facts[b]["year"], a, b))
    for _, _, a, b in sorted(pairs):
        x, y = find(a), find(b)
        if x != y and not any(i in facts and j in facts and inbox.other_album(facts[i], facts[j])
                              for i in members[x] for j in members[y]):
            join(x, y)
    reasons = defaultdict(set)
    for (why, _), ids in keys.items():
        roots = [find(aid) for aid in ids]
        for root in set(roots):
            if roots.count(root) > 1:
                reasons[root].add(why)
    return [(sorted(ids), sorted(reasons[root])) for root, ids in members.items() if len(ids) > 1]


def scan():
    t0 = time.time()
    ignore = load_ignore()
    items = list(LIB.items())
    albums = {a.id: a for a in LIB.albums()}
    by_album = defaultdict(list)
    path_count = defaultdict(int)
    info = {}
    for it in items:
        path = p(it.path)
        size = fsize(path)
        info[it.id] = {"id": it.id, "path": path, "size": size, "exists": size >= 0,
                       "title": it.title, "artist": it.artist, "album": it.album,
                       "album_id": it.album_id, "track": it.track or 0,
                       "tracktotal": it.tracktotal or 0, "disc": it.disc or 1,
                       "disctotal": it.disctotal or 0, "format": (it.format or "").upper(),
                       "bitdepth": it.bitdepth or 0, "samplerate": it.samplerate or 0,
                       "length": it.length or 0, "mb_trackid": it.mb_trackid or "",
                       "mb_releasetrackid": it.get("mb_releasetrackid") or ""}
        path_count[path] += 1
        if it.album_id:
            by_album[it.album_id].append(info[it.id])

    # ---- album summaries
    asum = {}
    for aid, a in albums.items():
        its = by_album.get(aid, [])
        dirs = sorted({os.path.dirname(i["path"]) for i in its})
        missing_tracks, missing_discs, expected = completeness(its)
        fmts = sorted({i["format"] for i in its if i["format"]})
        asum[aid] = {
            "id": aid, "albumartist": a.albumartist, "album": a.album, "year": a.year,
            "original_year": a.original_year, "label": a.label, "catalognum": a.catalognum, "country": a.country,
            "albumtype": a.albumtype, "mb_albumid": a.mb_albumid,
            "rg": a.mb_releasegroupid, "added": a.added, "dirs": dirs,
            "folder": os.path.basename(dirs[0]) if dirs else "",
            "tracks": len(its), "expected": expected, "missing_tracks": missing_tracks,
            "missing_discs": missing_discs,
            "size": sum(max(i["size"], 0) for i in its),
            "formats": fmts, "lossless": bool(fmts) and all(f in LOSSLESS for f in fmts),
            "bitdepth": max((i["bitdepth"] for i in its), default=0),
            "samplerate": max((i["samplerate"] for i in its), default=0),
            "length": sum(i["length"] for i in its),
            "absent": sum(1 for i in its if not i["exists"]),
            "art": p(a.artpath) if a.artpath and os.path.isfile(p(a.artpath)) else "",
        }

    # ---- duplicate albums
    dupes = []
    for ids, why in duplicate_groups(asum, by_album):
        key = "album:" + "-".join(map(str, ids))
        if key in ignore:
            continue
        members = [asum[i] for i in ids]
        dupes.append(dict(group_choice(members, by_album), key=key, albums=members, why=why))
    dupes.sort(key=lambda g: (g["albums"][0]["albumartist"] or "").casefold())
    dup_album_ids = {a["id"] for g in dupes for a in g["albums"]}

    # ---- duplicate tracks (same MusicBrainz recording in different albums, or same file twice)
    tgroups = defaultdict(list)
    for i in info.values():
        if i["mb_trackid"]:
            tgroups["mb:" + i["mb_trackid"]].append(i)
    for path, n in path_count.items():
        if n > 1:
            tgroups["path:" + path] = [i for i in info.values() if i["path"] == path]
    track_dupes = []
    seen = set()
    for k, its in tgroups.items():
        ids = tuple(sorted(i["id"] for i in its))
        if len(ids) < 2 or ids in seen:
            continue
        seen.add(ids)
        if {i["album_id"] for i in its} <= dup_album_ids:
            continue  # already covered by an album group
        key = "track:" + "-".join(map(str, ids))
        if key in ignore:
            continue
        same_file = k.startswith("path:")
        track_dupes.append({"key": key, "items": sorted(its, key=lambda i: -i["size"]),
                            "same_file": same_file})

    incomplete = [s for s in asum.values()
                  if (s["missing_tracks"] or s["missing_discs"]) and "inc:%d" % s["id"] not in ignore]
    incomplete.sort(key=lambda s: (s["albumartist"] or "").casefold())
    missing = [i for i in info.values() if not i["exists"]]
    broken = [i for i in info.values() if 0 <= i["size"] < 1024]

    orphans, stray, leftovers = scan_disk({i["path"] for i in info.values()}, ignore)

    total_size = sum(max(i["size"], 0) for i in info.values())
    quality = {"Hi-res lossless": 0, "CD lossless": 0, "Lossy": 0}
    for i in info.values():
        if i["format"] in LOSSLESS:
            hi = i["bitdepth"] > 16 or i["samplerate"] > 48000
            quality["Hi-res lossless" if hi else "CD lossless"] += 1
        else:
            quality["Lossy"] += 1
    return {
        "albums": asum, "items": info, "dupes": dupes, "track_dupes": track_dupes,
        "incomplete": incomplete, "missing": missing, "broken": broken,
        "orphans": orphans, "stray": stray, "leftovers": leftovers,
        "stats": {"albums": len(asum), "tracks": len(info), "size": total_size,
                  "hours": sum(i["length"] for i in info.values()) / 3600,
                  "artists": len({s["albumartist"] for s in asum.values()}),
                  "quality": quality, "trash": dir_size(TRASH)},
        "took": time.time() - t0, "when": time.strftime("%H:%M:%S"),
    }


def fill_ins(keep, others, by_album):
    """Tracks in other copies that fill gaps in the kept copy (same release layout only)."""
    have_pos = {(i["disc"], i["track"]) for i in by_album.get(keep["id"], [])}
    have_rt = {i["mb_releasetrackid"] for i in by_album.get(keep["id"], []) if i["mb_releasetrackid"]}
    fill = {}
    for o in others:
        same_release = keep["mb_albumid"] and o["mb_albumid"] == keep["mb_albumid"]
        same_layout = keep["expected"] and o["expected"] == keep["expected"]
        if not (same_release or same_layout):
            continue
        for i in by_album.get(o["id"], []):
            pos = (i["disc"], i["track"])
            if (not i["track"] or pos in have_pos or pos in fill or not i["exists"]
                    or (i["mb_releasetrackid"] and i["mb_releasetrackid"] in have_rt)):
                continue
            fill[pos] = i["id"]
    return [fill[k] for k in sorted(fill)]


def completeness(its):
    """Return (missing track numbers, missing disc count, expected total)."""
    if not its:
        return [], 0, 0
    discs = defaultdict(list)
    for i in its:
        discs[i["disc"]].append(i)
    numbers = [(i["disc"], i["track"]) for i in its if i["track"]]
    per_disc = len(discs) > 1 and len({t for _, t in numbers}) < len(numbers)
    missing = []
    expected = 0
    if per_disc:
        for d, dits in sorted(discs.items()):
            total = max(i["tracktotal"] for i in dits)
            expected += total
            have = {i["track"] for i in dits}
            missing += [f"{d}-{n}" for n in range(1, total + 1) if n not in have]
    else:
        expected = max(i["tracktotal"] for i in its)
        have = {i["track"] for i in its}
        missing = [str(n) for n in range(1, expected + 1) if n not in have]
    disctotal = max(i["disctotal"] for i in its)
    missing_discs = max(0, disctotal - len(discs)) if disctotal else 0
    return missing, missing_discs, expected


def keep_score(s):
    complete = not s["missing_tracks"] and not s["missing_discs"] and not s["absent"]
    return (complete, s["tracks"] - s["absent"], s["lossless"], s["bitdepth"],
            s["samplerate"], not has_suffix(s["folder"]), s["size"], -s["id"])


def edition_score(s):
    """For copies that each have songs the other lacks: most songs, then quality. "Complete" says nothing here: a
    complete 6-song edition isn't better than 12 songs of a longer one."""
    return (s["tracks"] - s["absent"], s["lossless"], s["bitdepth"], s["samplerate"],
            not has_suffix(s["folder"]), s["size"], -s["id"])


def title_scripts(s):
    """The writing systems a title's letters are in: {"LATIN"}, {"CYRILLIC"}, {"CJK", "HIRAGANA"}."""
    return {unicodedata.name(c, "?").split()[0] for c in s or "" if c.isalpha()}


def song_keys(its):
    """The songs one copy has: MusicBrainz recording ids, titles (all, and those without a recording id), and the
    song at each disc and track number."""
    here = [i for i in its if i["exists"]]
    return ({i["mb_trackid"] for i in here if i["mb_trackid"]},
            {norm(i["title"]) for i in here if norm(i["title"])},
            {norm(i["title"]) for i in here if not i["mb_trackid"] and norm(i["title"])},
            {(i["disc"], i["track"]): i for i in here if i["track"]})


def has_song(keys, i):
    """Whether a copy (song_keys) has song i. Recording ids decide when both sides have one; titles only when one
    side doesn't, since two editions can share a title with different recordings. Titles in two alphabets can't be
    compared at all (Звезды / Zvezdy), and MusicBrainz sometimes gives such a release's track a recording id of its
    own; there, the same track number with the same length (within a second) is the same song."""
    ids, titles, bare, at = keys
    t = norm(i["title"])
    if (i["mb_trackid"] in ids or bool(t and t in bare)) if i["mb_trackid"] else bool(t and t in titles):
        return True
    o = at.get((i["disc"], i["track"]))
    if not o or not o["length"] or abs(o["length"] - i["length"]) > 1:
        return False
    a, b = title_scripts(i["title"]), title_scripts(o["title"])
    return bool(a and b and not a & b)


def songs_lacking(m, members, by_album):
    """Songs in the other copies of a group that copy m doesn't have, in album order (no repeats)."""
    keys = song_keys(by_album.get(m["id"], []))
    out, seen = [], set()
    for o in members:
        if o["id"] == m["id"]:
            continue
        for i in sorted(by_album.get(o["id"], []), key=lambda i: (i["disc"], i["track"])):
            k = i["mb_trackid"] or norm(i["title"])
            if i["exists"] and k not in seen and not has_song(keys, i):
                seen.add(k)
                out.append(i)
    return out


def pick_keep(members, by_album):
    """The copy to keep: the one that has the most of the other copies' songs whole; then, if one copy has them all,
    the usual order (complete, most tracks, quality); if none does, these are different editions: most songs, then
    quality."""
    keys = {m["id"]: song_keys(by_album.get(m["id"], [])) for m in members}

    def covers(m):
        return sum(1 for o in members if o["id"] != m["id"]
                   and all(has_song(keys[m["id"]], i) for i in by_album.get(o["id"], []) if i["exists"]))
    best = max(covers(m) for m in members)
    if best:
        return max((m for m in members if covers(m) == best), key=keep_score)
    return max(members, key=edition_score)


def group_choice(members, by_album):
    """Doctor's pick for one duplicate group: keep (album id), fill (item ids to merge in), lack (per copy, the titles
    of songs the other copies have that it doesn't) and lost (titles that would go to the trash even after merging
    into the pick; when there are any, Apply all leaves the group alone)."""
    keep = pick_keep(members, by_album)
    fill = fill_ins(keep, [m for m in members if m["id"] != keep["id"]], by_album)
    pool = {i["id"]: i for m in members for i in by_album.get(m["id"], [])}
    song = lambda i: i["mb_trackid"] or norm(i["title"])
    filled = {song(pool[x]) for x in fill if x in pool}
    lack = {m["id"]: songs_lacking(m, members, by_album) for m in members}
    lost = [i["title"] for i in lack[keep["id"]] if song(i) not in filled]
    return {"keep": keep["id"], "fill": fill, "lack": {aid: [i["title"] for i in its] for aid, its in lack.items()},
            "lost": lost}


def scan_disk(db_paths, ignore):
    orphans, stray, leftovers = [], [], []
    for root, dirs, files in os.walk(LIB_DIR):
        dirs[:] = [d for d in dirs if not d.startswith(".")
                   and os.path.realpath(os.path.join(root, d)) != TRASH]
        if os.path.realpath(root) == LIB_DIR:
            continue
        audio = [f for f in files if os.path.splitext(f)[1].lower() in AUDIO]
        if audio:
            untracked = [f for f in audio if os.path.join(root, f) not in db_paths]
            if len(untracked) == len(audio):
                if "dir:" + root not in ignore:
                    orphans.append({"path": root, "files": len(audio),
                                    "size": sum(max(fsize(os.path.join(root, f)), 0) for f in files)})
            else:
                for f in untracked:
                    fp = os.path.join(root, f)
                    if "file:" + fp not in ignore:
                        stray.append({"path": fp, "size": fsize(fp)})
        elif not dirs:
            if "dir:" + root not in ignore:
                leftovers.append({"path": root, "files": sorted(files)})
    return orphans, stray, leftovers


def dir_size(path):
    total = 0
    for root, _, files in os.walk(path):
        for f in files:
            total += max(fsize(os.path.join(root, f)), 0)
    return total



# ---------------------------------------------------------------- MusicBrainz tracklists (cached)

MB_CACHE = os.path.join(DATA_DIR, "mb-cache.json")
DOCTOR_VERSION = "2.25.0"
MB_UA = f"LibraryDoctor/{DOCTOR_VERSION} (self-hosted beets helper)"
_ua = {"t": 0.0, "v": MB_UA}


def mb_ua():
    """MusicBrainz asks every client to say who to contact. The address is Atlas's "contact" setting."""
    now = time.time()
    if now - _ua["t"] > 60:
        _ua["t"] = now
        try:
            with open(os.path.join(os.environ["BEETSDIR"], "atlas", "settings.json"), encoding="utf-8") as fh:
                c = str(json.load(fh).get("contact") or "").strip()
        except (OSError, ValueError, AttributeError):
            c = ""
        ok = re.match(r"^[^@\s()<>]{1,64}@[^@\s()<>]{1,190}\.[A-Za-z]{2,}$", c)
        _ua["v"] = f"LibraryDoctor/{DOCTOR_VERSION} ( {c} )" if ok else MB_UA
    return _ua["v"]
MB_WS = os.environ.get("DOCTOR_MB_URL", "https://musicbrainz.org/ws/2").rstrip("/")
_mb_lock = threading.Lock()
_mb = {"cache": None, "queue": [], "busy": False, "last": 0.0, "errors": {}}


def mb_cache():
    if _mb["cache"] is None:
        try:
            with open(MB_CACHE) as f:
                _mb["cache"] = json.load(f)
        except (OSError, ValueError):
            _mb["cache"] = {}
    return _mb["cache"]


def mb_save():
    os.makedirs(DATA_DIR, exist_ok=True)
    tmp = MB_CACHE + ".tmp"
    with open(tmp, "w") as f:
        json.dump(mb_cache(), f)
    os.replace(tmp, MB_CACHE)


def credit(ac):
    return "".join(c.get("name", "") + c.get("joinphrase", "") for c in ac or [])


def mb_fetch(mbid):
    """Download one release's tracklist from MusicBrainz (max 1 request/second)."""
    wait = 1.1 - (time.time() - _mb["last"])
    if wait > 0:
        time.sleep(wait)
    _mb["last"] = time.time()
    url = f"{MB_WS}/release/{quote(mbid)}?inc=recordings+artist-credits&fmt=json"
    req = urllib.request.Request(url, headers={"User-Agent": mb_ua(), "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=20) as resp:
        data = json.load(resp)
    return {
        "title": data.get("title"), "date": data.get("date"), "country": data.get("country"),
        "artist": credit(data.get("artist-credit")), "fetched": time.strftime("%Y-%m-%d"),
        "media": [{"position": m.get("position") or n + 1, "format": m.get("format"), "title": m.get("title"),
                   "tracks": [{"id": t.get("id"), "pos": t.get("position"), "number": t.get("number"),
                               "title": t.get("title"), "length": t.get("length"),
                               "artist": credit(t.get("artist-credit"))} for t in m.get("tracks") or []]}
                  for n, m in enumerate(data.get("media") or [])],
    }


def mb_release(mbid, fetch=True):
    with _mb_lock:
        hit = mb_cache().get(mbid)
    if hit or not fetch or not mbid:
        return hit
    try:
        rel_ = mb_fetch(mbid)
    except Exception as e:
        _mb["errors"][mbid] = str(e)
        return None
    with _mb_lock:
        mb_cache()[mbid] = rel_
        _mb["errors"].pop(mbid, None)
        mb_save()
    return rel_


def mb_prefetch(mbids):
    """Look up any uncached releases in the background so pages never wait on the network."""
    with _mb_lock:
        cache = mb_cache()
        todo = [m for m in dict.fromkeys(mbids) if m not in cache and m not in _mb["errors"]]
        _mb["queue"] = todo
        if not todo or _mb["busy"]:
            return
        _mb["busy"] = True

    def run():
        try:
            while True:
                with _mb_lock:
                    if not _mb["queue"]:
                        break
                    mbid = _mb["queue"].pop(0)
                mb_release(mbid)
        finally:
            _mb["busy"] = False
    threading.Thread(target=run, daemon=True).start()


def tracklist(album_items, release):
    """Line up MusicBrainz's tracklist with the files you have. Returns (rows, extras)."""
    by_rtid = {i["mb_releasetrackid"]: i for i in album_items if i["mb_releasetrackid"]}
    by_pos = {(i["disc"], i["track"]): i for i in album_items}
    used, rows, offset = set(), [], 0
    for m in release["media"]:
        for t in m["tracks"]:
            it = by_rtid.get(t["id"])
            if not it:
                for key in ((m["position"], t["pos"]), (m["position"], offset + t["pos"])):
                    cand = by_pos.get(key)
                    if cand and cand["id"] not in used and not (cand["mb_releasetrackid"] and cand["mb_releasetrackid"] != t["id"]):
                        it = cand
                        break
            if it:
                used.add(it["id"])
            rows.append({"disc": m["position"], "pos": t["pos"], "number": t["number"], "title": t["title"],
                         "artist": t["artist"], "length": t["length"], "item": it,
                         "multi": len(release["media"]) > 1, "abs": offset + (t["pos"] or 0)})
        offset += len(m["tracks"])
    extras = [i for i in album_items if i["id"] not in used]
    return rows, extras



# ---------------------------------------------------------------- Navidrome sync (clears greyed-out "missing" entries)

ND_URL = os.environ.get("ND_URL", "http://127.0.0.1:4533").rstrip("/")
ND_USER = os.environ.get("ND_USER", "")
ND_PASS = os.environ.get("ND_PASS", "")
ND_PENDING = os.path.join(DATA_DIR, "nd-pending.json")
# Playlists Atlas asks Doctor to keep in Navidrome (spotplay1): Atlas writes this file, doctor_playlists.py reads it.
ND_PLAYLISTS_WANT = os.environ.get("DOCTOR_ND_PLAYLISTS") or os.path.join(os.environ["BEETSDIR"], "atlas", "nd-playlists.json")
# Old plays Atlas hands over for Navidrome (ndhistory1): Atlas writes this file, doctor_plays.py sends what is in it.
ND_PLAYS_WANT = os.environ.get("DOCTOR_ND_PLAYS") or os.path.join(os.environ["BEETSDIR"], "atlas", "nd-plays", "now.json")
_nd = {"lock": threading.Lock(), "token": None, "missing": None, "status": "Not checked yet", "last": None,
       "kick": threading.Event(), "busy": False}


def nd_on():
    return bool(ND_USER and ND_PASS)


def nd_pending():
    try:
        with open(ND_PENDING) as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def nd_save_pending(d):
    os.makedirs(DATA_DIR, exist_ok=True)
    with open(ND_PENDING, "w") as f:
        json.dump(d, f)


def nd_mark(path):
    """Remember a file Library Doctor removed, so its Navidrome entry gets cleaned up."""
    paths = []
    if os.path.isdir(path):
        for root, _, files in os.walk(path):
            paths += [os.path.join(root, f) for f in files if os.path.splitext(f)[1].lower() in AUDIO]
    elif os.path.splitext(path)[1].lower() in AUDIO:
        paths = [path]
    if not paths:
        return
    with _nd["lock"]:
        d = nd_pending()
        for pth in paths:
            d[rel(pth)] = time.time()
        nd_save_pending(d)


def nd_mark_gone(path):
    """Same as nd_mark, for a file that's already gone from disk."""
    with _nd["lock"]:
        d = nd_pending()
        d[rel(path)] = time.time()
        nd_save_pending(d)


def nd_token():
    if not _nd["token"]:
        body = json.dumps({"username": ND_USER, "password": ND_PASS}).encode()
        req = urllib.request.Request(ND_URL + "/auth/login", data=body, method="POST",
                                     headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=20) as resp:
            _nd["token"] = json.load(resp)["token"]
    return _nd["token"]


def nd_api(method, path, retry=True, body=None, kind="application/json"):
    """Navidrome's own API. body goes as JSON, or as it is when it's bytes (kind says what they are)."""
    data = body if body is None or isinstance(body, bytes) else json.dumps(body).encode()
    req = urllib.request.Request(ND_URL + path, method=method, data=data,
                                 headers={"X-ND-Authorization": "Bearer " + nd_token(), "Accept": "application/json",
                                          "Content-Type": kind})
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            fresh = resp.headers.get("X-ND-Authorization")
            if fresh:
                _nd["token"] = fresh.replace("Bearer ", "")
            raw = resp.read()
    except urllib.error.HTTPError as e:
        if e.code == 401 and retry:
            _nd["token"] = None
            return nd_api(method, path, False, body, kind)
        raise
    return json.loads(raw) if raw.strip() else None


def nd_tracks(pid):
    """A playlist as Navidrome keeps it: [(place, song id), ...], places from 1."""
    return [(int(r["id"]), str(r["mediaFileId"])) for r in nd_api("GET", "/api/playlist/%s/tracks" % quote(pid, safe="")) or []]


def nd_move(pid, place, before):
    """The song at a place in a playlist goes in front of the one at another."""
    nd_api("PUT", "/api/playlist/%s/tracks/%d" % (quote(pid, safe=""), place), body={"insert_before": str(before)})


def nd_pictured(pid):
    """Whether a playlist has a picture of its own in Navidrome (a KeyError when Navidrome doesn't say)."""
    return bool(nd_api("GET", "/api/playlist/" + quote(pid, safe=""))["uploadedImage"])


def nd_picture(pid, jpeg):
    """Give a playlist this picture. Only its picture and its "changed" time change."""
    edge = "doctor" + secrets.token_hex(12)
    form = (b'--%s\r\nContent-Disposition: form-data; name="image"; filename="cover.jpg"\r\nContent-Type: image/jpeg\r\n\r\n'
            % edge.encode()) + jpeg + b"\r\n--%s--\r\n" % edge.encode()
    nd_api("POST", "/api/playlist/%s/image" % quote(pid, safe=""), body=form, kind="multipart/form-data; boundary=" + edge)


def subsonic(method, **params):
    salt = secrets.token_hex(6)
    q = urlencode(dict(u=ND_USER, t=hashlib.md5((ND_PASS + salt).encode()).hexdigest(), s=salt,
                       v="1.16.1", c="library-doctor", f="json", **params))
    with urllib.request.urlopen(f"{ND_URL}/rest/{method}?{q}", timeout=30) as resp:
        out = json.load(resp)["subsonic-response"]
    if out.get("status") != "ok":
        raise RuntimeError(out.get("error", {}).get("message", "Subsonic error"))
    return out


def subsonic_form(method, params):
    """A Subsonic call sent as a form (a list of song ids can be long), with Navidrome's answer as it is: it may say
    "failed", with Navidrome's error code. For doctor_playlists.py."""
    salt = secrets.token_hex(6)
    body = urlencode(dict(u=ND_USER, t=hashlib.md5((ND_PASS + salt).encode()).hexdigest(), s=salt,
                          v="1.16.1", c="library-doctor", f="json", **params), doseq=True).encode()
    req = urllib.request.Request(f"{ND_URL}/rest/{method}", data=body, method="POST",
                                 headers={"Content-Type": "application/x-www-form-urlencoded"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.load(resp)["subsonic-response"]


# ---------------------------------------------------------------- live lyrics (2.19): doctor_lyrics.py
_playing = {"lock": threading.Lock(), "seen": {}}


def api_playing():
    """What Navidrome says is playing, for Atlas's Lyrics page (asked every second or two while it is open)."""
    if not nd_on():
        return {"ok": False, "off": True, "msg": "Doctor has no Navidrome login (ND_USER, ND_PASS), so it can't see what is playing."}
    try:
        entries = subsonic("getNowPlaying").get("nowPlaying", {}).get("entry") or []
    except Exception as e:
        return {"ok": False, "msg": "Navidrome didn't answer: %s" % e}
    with _playing["lock"]:
        return {"ok": True, "players": live.players(entries, time.time(), _playing["seen"])}


def api_song_lyrics(song_id):
    """One song's lyrics, as doctor_lyrics.lyrics() shapes them. Navidrome picks the source (ND_LYRICSPRIORITY)."""
    if not nd_on():
        return {"ok": False, "off": True, "msg": "Doctor has no Navidrome login (ND_USER, ND_PASS)."}
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", song_id or ""):
        return {"ok": False, "msg": "That isn't a song id."}
    try:
        got = subsonic("getLyricsBySongId", id=song_id, enhanced="true").get("lyricsList", {}).get("structuredLyrics") or []
    except Exception as e:
        return {"ok": False, "msg": "Navidrome didn't answer: %s" % e}
    return dict(live.lyrics(got), ok=True, id=song_id)


def nd_scan():
    """Quick scan so Navidrome notices removed files, then wait for it to finish."""
    if not subsonic("getScanStatus").get("scanStatus", {}).get("scanning"):
        subsonic("startScan")
    time.sleep(3)
    end = time.time() + 900
    while time.time() < end:
        if not subsonic("getScanStatus").get("scanStatus", {}).get("scanning"):
            return
        time.sleep(3)


def nd_missing():
    return nd_api("GET", "/api/missing?_start=0&_end=100000&_sort=title&_order=ASC") or []


def nd_delete(ids):
    for n in range(0, len(ids), 50):
        nd_api("DELETE", "/api/missing?" + urlencode([("id", i) for i in ids[n:n + 50]]))


def nd_matches(nd_path, rels):
    pth = (nd_path or "").replace("\\", "/").lstrip("/")
    return any(pth == r_ or pth.endswith("/" + r_) for r_ in rels)


def nd_sync():
    if not nd_on():
        _nd["status"] = "Add ND_USER and ND_PASS to the doctor service to turn this on."
        return
    pending = nd_pending()
    if pending:
        _nd["status"] = "Scanning Navidrome…"
        nd_scan()
    miss = nd_missing()
    ids = [m["id"] for m in miss if nd_matches(m.get("path"), pending)]
    if ids:
        nd_delete(ids)
    with _nd["lock"]:
        left = nd_pending()
        for r_ in list(left):
            if r_ in pending and (any(nd_matches(m.get("path"), [r_]) for m in miss) or time.time() - left[r_] > 3 * 86400):
                left.pop(r_)
        nd_save_pending(left)
    _nd["missing"] = [m for m in miss if m["id"] not in ids]
    _nd["last"] = time.strftime("%H:%M")
    _nd["status"] = (f"Cleared {len(ids)} entries Library Doctor removed." if ids else "In sync.")


def nd_worker():
    bind_beets()
    while True:
        _nd["kick"].wait(600)
        _nd["kick"].clear()
        _nd["busy"] = True
        try:
            nd_sync()
        except Exception as e:
            _nd["status"] = f"Couldn't talk to Navidrome: {e}"
            _nd["token"] = None
        finally:
            _nd["busy"] = False


# ---------------------------------------------------------------- nightly health check

FFMPEG = shutil.which("ffmpeg") or ""
BEET = os.environ.get("DOCTOR_BEET") or shutil.which("beet") or "/venv/bin/beet"
CHECK_AT = os.environ.get("DOCTOR_CHECK_AT", "04:30")
HEALTH_FILE = os.path.join(DATA_DIR, "health.json")
RECHECK_DAYS = 30
HEALTH_V = 2  # bump when the play-through test changes, so every file is checked again
IMAGE_EXT = (".jpg", ".jpeg", ".png", ".webp", ".gif")
_health = {"lock": threading.Lock(), "data": None, "running": False, "progress": "", "kick": threading.Event()}

HEALTH_KINDS = {
    "decode": "Skips or cuts out", "short": "Shorter than tagged", "cover": "No cover art",
    "order": "Track numbers clash", "split": "Split in Navidrome", "ndorder": "Navidrome order differs",
    "ndmissing": "Not in Navidrome",
}


def health():
    with _health["lock"]:
        if _health["data"] is None:
            try:
                with open(HEALTH_FILE) as f:
                    _health["data"] = json.load(f)
            except (OSError, ValueError):
                _health["data"] = {}
            for k in ("files", "albums", "run"):
                _health["data"].setdefault(k, {})
        return _health["data"]


def health_save():
    data = health()
    with _health["lock"]:
        text = json.dumps(data)
    os.makedirs(DATA_DIR, exist_ok=True)
    tmp = HEALTH_FILE + ".tmp"
    with open(tmp, "w") as f:
        f.write(text)
    os.replace(tmp, HEALTH_FILE)


def clock(sec):
    sec = int(round(sec or 0))
    return f"{sec // 60}:{sec % 60:02d}"


def _lower_priority():
    try:
        os.nice(15)
    except OSError:
        pass


NOT_AUDIO_ERR = re.compile(r"^\[(mjpeg|png|bmp|gif|webp|tiff|image2|null|framecrc)\b|non monotonically increasing dts|"
                           r"No JPEG data found|unable to decode APP fields", re.I)
LOSSY = {"MP3", "AAC", "M4A", "OGG", "VORBIS", "OPUS", "WMA", "MUSEPACK"}


def decode_check(path, expect, lossy=False):
    """Decode a file to the end and look for missing audio.

    Every decoded frame is listed with its timestamp (ffmpeg framecrc), so a dropped or damaged frame shows up as a
    gap at a known time, even when ffmpeg prints no error. Returns (status, detail, seconds decoded):
    ok, bad (audio missing mid-song or cut off) or short (ends early, no errors)."""
    cmd = [FFMPEG, "-nostdin", "-hide_banner", "-v", "error", "-i", path, "-map", "0:a:0", "-f", "framecrc", "-"]
    with tempfile.TemporaryFile(mode="w+") as errf:
        try:
            proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=errf, text=True, preexec_fn=_lower_priority)
        except OSError as e:
            return "skip", str(e), 0.0
        timer = threading.Timer(900, proc.kill)
        timer.start()
        tb, nxt, gaps, frames = None, None, [], 0
        try:
            for ln in proc.stdout:
                if ln.startswith("#tb 0:"):
                    try:
                        a, b = ln.split(":", 1)[1].strip().split("/")
                        tb = int(a) / int(b)
                    except ValueError:
                        tb = None
                    continue
                if ln[:1] in ("#", "\n") or not ln.startswith("0,"):
                    continue
                parts = ln.split(",")
                try:
                    pts, dur = int(parts[2]), int(parts[3])
                except (IndexError, ValueError):
                    continue
                frames += 1
                if nxt is not None and tb and pts > nxt + 1:
                    gaps.append((nxt * tb, (pts - nxt) * tb))
                nxt = pts + dur
            proc.wait()
        finally:
            timed_out = not timer.is_alive() and proc.returncode not in (0, None) and proc.returncode < 0
            timer.cancel()
        errf.seek(0)
        errs = [ln.strip() for ln in errf.read().splitlines() if ln.strip() and not NOT_AUDIO_ERR.search(ln.strip())]
    if timed_out:
        return "bad", "Took over 15 minutes to read", 0.0
    end = (nxt or 0) * (tb or 0)
    first = re.sub(r"^\[[^\]]*\]\s*", "", errs[0])[:100] if errs else ""
    why = f" ({first})" if first else ""
    if not frames:
        return "bad", "No audio could be decoded" + why, 0.0
    tail = 1.5
    mid = [(at, size) for at, size in gaps if size > 0.02 and not (expect and at >= expect - tail)]
    if mid:
        total = sum(size for _, size in mid)
        more = f" and {len(mid) - 1} more spot{'s' if len(mid) > 2 else ''}" if len(mid) > 1 else ""
        return "bad", f"Skips {total:.1f} s of audio at {clock(mid[0][0])}{more}{why}", end
    lost = (expect - end) if expect else 0.0
    if expect and lost > max(3.0, expect * 0.03):
        if errs:
            return "bad", f"Cut off at {clock(end)} of {clock(expect)}{why}", end
        return "short", f"Plays {clock(end)} of {clock(expect)}", end
    if errs and lost > (1.0 if lossy else 0.25):
        return "bad", f"Cuts out {lost:.1f} s before the end{why}", end
    note = "Tiny glitch in the last second; nothing audible" if (errs or gaps) else ""
    return "ok", note, end


def fine_key(path, st):
    return f"playok:{rel(path)}:{st[0]}:{st[1]}"


def file_finding(kind, ids):
    n = len(ids)
    if kind == "decode":
        return ["decode", f"{n} file{'s' if n > 1 else ''} skip{'' if n > 1 else 's'} or cut{'' if n > 1 else 's'} out", ids]
    return ["short", f"{n} file{'s' if n > 1 else ''} {'are' if n > 1 else 'is'} shorter than tagged", ids]


def mb_length(r, item):
    """MusicBrainz's length for this track in seconds, if the album's release is known."""
    a = r["albums"].get(item["album_id"])
    if not a or not a["mb_albumid"]:
        return None
    release = mb_release(a["mb_albumid"])
    if not release:
        return None
    its = [i for i in r["items"].values() if i["album_id"] == a["id"]]
    rows, _ = tracklist(its, release)
    row = next((t for t in rows if t["item"] and t["item"]["id"] == item["id"]), None)
    return row["length"] / 1000 if row and row.get("length") else None


def cover_files(d):
    try:
        names = sorted(os.listdir(d))
    except OSError:
        return []
    out = []
    for n in names:
        stem, ext = os.path.splitext(n.lower())
        if stem in COVER_NAMES and ext in IMAGE_EXT:
            out.append(os.path.join(d, n))
    return out


def embedded_art(path):
    try:
        import mutagen
        f = mutagen.File(path)
    except Exception:
        return False
    if f is None:
        return False
    if getattr(f, "pictures", None):
        return True
    tags = getattr(f, "tags", None)
    if not tags:
        return False
    try:
        if hasattr(tags, "getall") and tags.getall("APIC"):
            return True
    except Exception:
        pass
    try:
        return "covr" in tags or "metadata_block_picture" in tags or "METADATA_BLOCK_PICTURE" in tags
    except Exception:
        return False


def embedded_image(path):
    """The first picture inside an audio file, as (bytes, content type)."""
    try:
        import mutagen
        f = mutagen.File(path)
    except Exception:
        return None, ""
    if f is None:
        return None, ""
    pics = getattr(f, "pictures", None)
    if pics:
        return pics[0].data, pics[0].mime or "image/jpeg"
    tags = getattr(f, "tags", None)
    try:
        if tags is not None and hasattr(tags, "getall"):
            apic = tags.getall("APIC")
            if apic:
                return apic[0].data, apic[0].mime or "image/jpeg"
        if tags is not None and "covr" in tags and tags["covr"]:
            c = tags["covr"][0]
            return bytes(c), "image/png" if getattr(c, "imageformat", 13) == 14 else "image/jpeg"
    except Exception:
        pass
    return None, ""


def has_cover(a, its):
    if a.get("art"):
        return True
    if any(cover_files(d) for d in a["dirs"]):
        return True
    first = next((i for i in its if i["exists"]), None)
    return bool(first and embedded_art(first["path"]))


def nd_songs():
    return [s for s in (nd_api("GET", "/api/song?missing=false&_start=0&_end=100000") or []) if not s.get("missing")]


def nfc(s):
    return unicodedata.normalize("NFC", s or "")


def album_findings(r, files, songs):
    """What's wrong with each album, from the file checks, the folder and Navidrome."""
    ignore = load_ignore()
    by_album = defaultdict(list)
    for i in r["items"].values():
        if i["album_id"]:
            by_album[i["album_id"]].append(i)
    idx = None
    if songs is not None:
        idx = {}
        for s in songs:
            parts = nfc(s.get("path")).replace("\\", "/").strip("/").split("/")
            for k in range(len(parts)):
                idx.setdefault("/".join(parts[k:]), s)
    out = {}
    for aid, a in r["albums"].items():
        its = sorted(by_album.get(aid, []), key=lambda i: (i["disc"], i["track"]))
        if not its:
            continue
        found = []
        state = {}
        for i in its:
            st = files.get(rel(i["path"])) or [0, 0, 0, "", ""]
            state[i["id"]] = "" if fine_key(i["path"], st) in ignore else st[3]
        bad = [i["id"] for i in its if state[i["id"]] == "bad"]
        short = [i["id"] for i in its if state[i["id"]] == "short"]
        if bad:
            found.append(file_finding("decode", bad))
        if short:
            found.append(file_finding("short", short))
        if not has_cover(a, its):
            found.append(["cover", "No cover art in the folder or the files", []])
        pos = defaultdict(list)
        for i in its:
            if i["track"]:
                pos[(i["disc"], i["track"])].append(i["id"])
        clash = [(k, v) for k, v in sorted(pos.items()) if len(v) > 1]
        nonum = [i["id"] for i in its if not i["track"]]
        if clash:
            multi = len({i["disc"] for i in its}) > 1
            nums = ", ".join(f"{d}-{t}" if multi else str(t) for (d, t), _ in clash[:6])
            found.append(["order", f"Two or more tracks share number {nums}", [x for _, v in clash for x in v]])
        if nonum:
            found.append(["order", f"{len(nonum)} track{'s have' if len(nonum) > 1 else ' has'} no track number", nonum])
        if idx is not None:
            nd_albums, gone, moved = set(), [], []
            for i in its:
                if not i["exists"]:
                    continue
                s = idx.get(nfc(rel(i["path"])))
                if not s:
                    gone.append(i["id"])
                    continue
                nd_albums.add(s.get("albumId"))
                if ((s.get("discNumber") or 1), (s.get("trackNumber") or 0)) != ((i["disc"] or 1), i["track"]):
                    moved.append(i["id"])
            if len(nd_albums) > 1:
                found.append(["split", f"Shows as {len(nd_albums)} separate albums in Navidrome", []])
            if gone:
                found.append(["ndmissing", f"{len(gone)} file{'s' if len(gone) > 1 else ''} not in Navidrome yet", gone])
            if moved:
                found.append(["ndorder", f"Navidrome has {len(moved)} track{'s' if len(moved) > 1 else ''} in a different position", moved])
        if found:
            out[str(aid)] = found
    return out


def run_health():
    with _health["lock"]:
        if _health["running"]:
            return
        _health["running"] = True
    t0 = time.time()
    try:
        _health["progress"] = "Reading the library"
        r = scan()
        data = health()
        files = data["files"]
        now = time.time()
        live, todo = set(), []
        for i in r["items"].values():
            if not i["exists"] or i["size"] < 1024:
                continue
            key = rel(i["path"])
            live.add(key)
            try:
                mt = int(os.path.getmtime(i["path"]))
            except OSError:
                continue
            prev = files.get(key)
            fresh = data.get("v") == HEALTH_V
            if (prev and fresh and prev[0] == i["size"] and prev[1] == mt and now - prev[2] < RECHECK_DAYS * 86400
                    and prev[3] != "skip"):
                continue
            todo.append((key, i, mt))
        todo.sort(key=lambda t: (0 if (files.get(t[0]) or [0, 0, 0, ""])[3] in ("bad", "short") else 1))
        checked = 0
        if FFMPEG:
            for n, (key, i, mt) in enumerate(todo):
                _health["progress"] = f"Playing through file {n + 1:,} of {len(todo):,}"
                status, detail, got = decode_check(i["path"], i["length"], i["format"] in LOSSY)
                if status == "short":
                    want = None
                    try:
                        want = mb_length(r, i)
                    except Exception:
                        want = None
                    if want and abs(want - got) <= 3:
                        status, detail = "ok", f"Tags say {clock(i['length'])}, but the audio matches MusicBrainz ({clock(want)})"
                with _health["lock"]:
                    files[key] = [i["size"], mt, int(time.time()), status, detail, round(got, 2)]
                checked += 1
                if checked % 50 == 0:
                    health_save()
        with _health["lock"]:
            for key in [k for k in files if k not in live]:
                files.pop(key, None)
        songs, nd_note = None, "not connected"
        if nd_on():
            _health["progress"] = "Comparing with Navidrome"
            try:
                songs = nd_songs()
                nd_note = ""
            except Exception as e:
                nd_note = f"couldn't read Navidrome: {e}"
        _health["progress"] = "Checking covers and track numbers"
        found = album_findings(r, files, songs)
        with _health["lock"]:
            data["albums"] = found
            data["v"] = HEALTH_V
            data["run"] = {"finished": int(time.time()), "took": int(time.time() - t0), "checked": checked,
                           "files": len(live), "nd": nd_note, "ffmpeg": bool(FFMPEG), "error": ""}
        health_save()
        print(time.strftime("%F %T"), f"health check: {checked} files played through, {len(found)} albums with problems,"
              f" took {int(time.time() - t0)}s", flush=True)
    except Exception as e:
        traceback.print_exc()
        with _health["lock"]:
            data = _health["data"] or {}
            run = data.setdefault("run", {})
            run["error"] = str(e)
            run["finished"] = int(time.time())
        try:
            health_save()
        except Exception:
            pass
    finally:
        _health["running"] = False
        _health["progress"] = ""
        invalidate()


def seconds_until(hhmm):
    try:
        h, m = (int(x) for x in hhmm.split(":"))
    except ValueError:
        h, m = 4, 30
    now = time.localtime()
    target = time.mktime((now.tm_year, now.tm_mon, now.tm_mday, h, m, 0, 0, 0, -1))
    if target <= time.time():
        target += 86400
    return target - time.time()


def health_worker():
    bind_beets()
    if not health()["run"].get("finished") or health().get("v") != HEALTH_V:
        _health["kick"].wait(90)
        _health["kick"].clear()
        run_health()
    if not english_data()["run"]:               # never looked, or not the way this Doctor looks
        run_english()
    while True:
        _health["kick"].wait(seconds_until(CHECK_AT))
        _health["kick"].clear()
        run_health()
        run_english()


def clear_finding(aid, kind):
    with _health["lock"]:
        albums = (_health["data"] or {}).get("albums") or {}
        left = [f for f in albums.get(str(aid), []) if f[0] != kind]
        if left:
            albums[str(aid)] = left
        else:
            albums.pop(str(aid), None)
    health_save()


def mark_files_fine(ids, r):
    """'It's fine' for files the play-through check flagged. A file that changes later is checked again."""
    keys = load_ignore()
    data = health()
    done = set()
    for iid in ids:
        i = r["items"].get(int(iid))
        st = data["files"].get(rel(i["path"])) if i else None
        if st:
            keys.add(fine_key(i["path"], st))
            done.add(i["id"])
    save_ignore(keys)
    with _health["lock"]:
        for aid in list(data["albums"]):
            out = []
            for f in data["albums"][aid]:
                if f[0] in ("decode", "short"):
                    left = [x for x in f[2] if x not in done]
                    if left:
                        out.append(file_finding(f[0], left))
                else:
                    out.append(f)
            if out:
                data["albums"][aid] = out
            else:
                data["albums"].pop(aid)
    health_save()
    n = len(done)
    return f"Marked {n} file{'s' if n != 1 else ''} as fine. If {'they change' if n != 1 else 'it changes'}, the check looks again."


def findings_for(aid, ignore=None):
    ignore = load_ignore() if ignore is None else ignore
    h = health()
    fs = [f for f in h["albums"].get(str(aid), []) if f"health:{aid}:{f[0]}" not in ignore]
    if any(f[0] in ("decode", "short") for f in fs):
        r, files = report(), h.get("files") or {}
        fs = [x for x in (api_fine_filter(r, f, files, ignore) for f in fs) if x]
    return fs


def file_state(path):
    return health()["files"].get(rel(path))


# ---------------------------------------------------------------- backlog (albums you report)

BACKLOG_FILE = os.path.join(DATA_DIR, "backlog.json")
REPORT_KINDS = [("decode", "Skips or cuts out"), ("short", "Shorter than tagged"), ("missing", "Missing tracks"),
                ("cover", "No cover art"), ("badcover", "Wrong cover"), ("order", "Wrong track numbers or order"),
                ("titles", "Wrong titles or album info"), ("split", "Split or messy in Navidrome"),
                ("other", "Something else")]
KIND_LABEL = dict(REPORT_KINDS)
FINDING_TO_KIND = {"decode": "decode", "short": "short", "cover": "cover", "order": "order",
                   "split": "split", "ndorder": "split", "ndmissing": "split"}
_bl_lock = threading.Lock()


def backlog():
    try:
        with open(BACKLOG_FILE) as f:
            d = json.load(f)
    except (OSError, ValueError):
        d = {}
    d.setdefault("items", [])
    d.setdefault("next", 1)
    return d


def backlog_save(d):
    os.makedirs(DATA_DIR, exist_ok=True)
    tmp = BACKLOG_FILE + ".tmp"
    with open(tmp, "w") as f:
        json.dump(d, f, indent=1)
    os.replace(tmp, BACKLOG_FILE)


def backlog_entry(aid):
    return next((e for e in backlog()["items"] if e["aid"] == aid and e["status"] == "open"), None)


def backlog_lists(r):
    d = backlog()
    ignore = load_ignore()
    open_ = sorted((e for e in d["items"] if e["status"] == "open"), key=lambda e: -e["created"])
    fixed = sorted((e for e in d["items"] if e["status"] == "fixed"), key=lambda e: -(e.get("fixed") or 0))[:20]
    reported = {e["aid"] for e in open_}
    flagged = []
    for aid_s in list(health()["albums"]):
        aid = int(aid_s)
        if aid in reported or aid not in r["albums"]:
            continue
        fs = findings_for(aid, ignore)
        if fs:
            flagged.append((aid, fs))
    flagged.sort(key=lambda x: (r["albums"][x[0]]["albumartist"] or "").casefold())
    return open_, flagged, fixed


def backlog_count(r):
    open_, flagged, _ = backlog_lists(r)
    return len(open_) + len(flagged)


def report_save(f):
    aid = int(f.get("aid") or 0)
    multi = f.get("_multi") or {}
    kinds = [k for k in multi.get("kind", []) if k in KIND_LABEL]
    note = (f.get("note") or "").strip()[:2000]
    a = LIB.get_album(aid)
    if not a:
        return "That album isn't in beets any more.", "/backlog"
    if not kinds and not note:
        return "Tick at least one problem, or write a note.", f"/report?album={aid}"
    with _bl_lock:
        d = backlog()
        e = next((x for x in d["items"] if x["aid"] == aid and x["status"] == "open"), None)
        if e:
            e.update(kinds=kinds, note=note, updated=int(time.time()), album=a.album, artist=a.albumartist)
            msg = "Report updated."
        else:
            d["items"].append({"id": d["next"], "aid": aid, "album": a.album, "artist": a.albumartist,
                               "kinds": kinds, "note": note, "created": int(time.time()),
                               "from": "atlas" if f.get("from") == "atlas" else "doctor", "status": "open"})
            d["next"] += 1
            msg = "Added to your backlog."
        backlog_save(d)
    return msg, f"/album/{aid}"


def report_set(entry_id, status):
    with _bl_lock:
        d = backlog()
        e = next((x for x in d["items"] if x["id"] == int(entry_id)), None)
        if not e:
            return "That report is gone."
        if status == "delete":
            d["items"].remove(e)
            msg = "Report removed."
        else:
            e["status"] = "fixed" if status == "fine" else status
            e["fixed"] = int(time.time()) if e["status"] == "fixed" else None
            e["fine"] = status == "fine"
            msg = {"fixed": "Marked fixed.", "fine": "Marked as fine."}.get(status, "Back on your backlog.")
        fixed = sorted((x for x in d["items"] if x["status"] == "fixed"), key=lambda x: -(x.get("fixed") or 0))
        for old in fixed[50:]:
            d["items"].remove(old)
        backlog_save(d)
    return msg


# ---------------------------------------------------------------- fixes: cover art, beets, Navidrome

CAA = os.environ.get("DOCTOR_CAA_URL", "https://coverartarchive.org").rstrip("/")
_caa_mem = {}
_previews = {}


def caa_fetch(mbid, rg, size):
    urls = []
    if mbid:
        urls.append(f"{CAA}/release/{quote(mbid)}/front-{size}")
    if rg:
        urls.append(f"{CAA}/release-group/{quote(rg)}/front-{size}")
    for u in urls:
        try:
            req = urllib.request.Request(u, headers={"User-Agent": MB_UA})   # no contact: that is MusicBrainz's
            with urllib.request.urlopen(req, timeout=15) as resp:
                data = resp.read()
                ctype = resp.headers.get("Content-Type") or "image/jpeg"
            if data:
                return data, ctype
        except urllib.error.HTTPError as e:
            if e.code in (400, 404):
                continue
            raise
    return None, ""


def caa_preview(aid):
    hit = _caa_mem.get(aid)
    if hit and time.time() - hit[0] < (86400 if hit[1] else 3600):
        return hit[1], hit[2]
    a = LIB.get_album(aid)
    data, ctype = (None, "")
    if a and (a.mb_albumid or a.mb_releasegroupid):
        try:
            data, ctype = caa_fetch(a.mb_albumid, a.mb_releasegroupid, 250)
        except Exception:
            data, ctype = None, ""
    _caa_mem[aid] = (time.time(), data, ctype)
    return data, ctype


def nd_rescan_async():
    if not nd_on():
        return

    def go():
        try:
            if not subsonic("getScanStatus").get("scanStatus", {}).get("scanning"):
                subsonic("startScan")
        except Exception as e:
            print("navidrome rescan failed:", e, flush=True)
    threading.Thread(target=go, daemon=True).start()


def album_dir(a):
    its = list(a.items())
    dirs = sorted({os.path.dirname(p(i.path)) for i in its})
    return dirs[0] if len(dirs) == 1 else ""


def cover_add(aid, replace=False):
    a = LIB.get_album(int(aid))
    if not a:
        return "Album already gone."
    d = album_dir(a)
    if not d or not inside_library(d):
        return "This album's files aren't in one folder, so I can't place a cover safely."
    covers = cover_files(d)
    still = [c for c in covers if os.path.splitext(c)[1].lower() in (".jpg", ".jpeg", ".png")]
    moving = [c for c in covers if c not in still]
    if moving and not still:
        return "This album uses an animated cover, so I left it alone. Change it with your animated cover script."
    if still and not replace:
        return "This album already has a cover. Use Replace if it's the wrong one."
    try:
        data, ctype = caa_fetch(a.mb_albumid, a.mb_releasegroupid, 1200)
    except Exception as e:
        return f"Couldn't reach Cover Art Archive: {e}"
    if not data:
        return "Cover Art Archive has no front cover for this release."
    ext = ".png" if "png" in ctype else ".jpg"
    tmp = os.path.join(d, ".doctor-cover.tmp")
    with open(tmp, "wb") as fh:
        fh.write(data)
    if still:
        batch = new_batch(f"cover {a.albumartist} - {a.album}")
        for c in still:
            to_trash(c, batch)
    dest = os.path.join(d, "cover" + ext)
    os.replace(tmp, dest)
    a.artpath = os.fsencode(dest)
    a.store()
    clear_finding(a.id, "cover")
    nd_rescan_async()
    return "Replaced the cover; the old one is in trash." if still else "Added the cover from Cover Art Archive."


def beets_query(cmd, a):
    if cmd == "mbsync":
        return [f"id:{a.id}", f"mb_albumid:{a.mb_albumid}"]
    return [f"album_id:{a.id}"]


def run_beet(args):
    env = dict(os.environ)
    try:
        r = subprocess.run([BEET] + args, capture_output=True, text=True, timeout=600,
                           stdin=subprocess.DEVNULL, env=env)
    except FileNotFoundError:
        return 127, f"beets isn't at {BEET}."
    except subprocess.TimeoutExpired:
        return 124, "beets took over 10 minutes and was stopped."
    out = re.sub(r"\x1b\[[0-9;]*m", "", "\n".join(x for x in (r.stdout.strip(), r.stderr.strip()) if x))
    if r.returncode and "mbsync" in args and re.search(r"unknown command|no such command", out, re.I):
        out += "\n\nThe mbsync plugin is off. Add mbsync to the plugins line in beets' config.yaml, then try again."
    return r.returncode, out[-8000:]


def beets_run(aid, cmd, apply=False):
    a = LIB.get_album(int(aid))
    if not a:
        return "Album already gone."
    if cmd not in ("mbsync", "write"):
        return "Unknown beets command."
    if cmd == "mbsync" and not a.mb_albumid:
        return "This album has no MusicBrainz ID, so beets can't sync it."
    key = (a.id, cmd)
    if apply and not (_previews.get(key) and _previews[key]["rc"] == 0):
        return "Run the preview first."
    args = ([cmd] + (["-M"] if cmd == "mbsync" else []) + ([] if apply else ["-p"]) + beets_query(cmd, a))
    rc, out = run_beet(args)
    _previews[key] = {"when": time.strftime("%H:%M"), "out": out or ("Done." if apply else "No changes."),
                      "rc": rc, "applied": apply, "changes": "->" in out}
    if apply:
        invalidate()
        nd_rescan_async()
        return "beets finished. Navidrome is rescanning." if rc == 0 else "beets reported a problem; see below."
    if rc:
        return "beets reported a problem; see below."
    if "->" in out:
        return "Preview ready below."
    return "beets found nothing to change." + (" Its note is below." if out.strip() else "")


def album_rename(aid, title=None, disambig=None):
    """Atlas's Rename (2.13): a new title and/or disambiguation for one album. The beets helper does it with the same
    beets, config and plugins as an import, so the tags in the files and the album folder follow. Then Navidrome
    rescans and Atlas rebuilds. Returns (message, {"title", "disambig"} as beets now has them, or None)."""
    if not LIB.get_album(aid):
        return "That album isn't in beets any more.", None
    if title is not None and not title.strip():
        return "Couldn't rename: the album needs a title.", None
    args = ["rename", str(aid)] + ([f"--album={title}"] if title is not None else []) + \
           ([f"--disambig={disambig}"] if disambig is not None else [])
    out = inbox.helper(args, 300)
    if not out.get("ok"):
        err = str(out.get("error") or "beets stopped without an answer.")
        return (err if err.startswith("That album isn't") else f"Couldn't rename: {err}"), None
    after = {"title": out["after"]["album"], "disambig": out["after"]["albumdisambig"]}
    if not out.get("changed"):
        return "Nothing to change.", after
    nd_rescan_async()
    atlas_rebuild()
    msg = "Renamed." + (" beets moved the folder to match." if out.get("moved") else "")
    if out.get("unwritten"):
        n = len(out["unwritten"])
        msg += f" beets couldn't write the new name into {n} file{'s' if n != 1 else ''}, so other apps still show the old one there."
    if out.get("left"):
        msg += " Some files stayed in the old folder: " + ", ".join(out["left"][:3]) + ("…" if len(out["left"]) > 3 else "") + "."
    return msg, after


def api_tracks(v):
    """The songs' English names as Atlas sends them in the JSON body ({item id: name}), which the API's flattening of
    fields to text would otherwise drop (2.16.1). None when there are none; a bad entry stays in, so album_english
    refuses it by name."""
    if not isinstance(v, dict) or not v:
        return None
    return {str(k)[:20]: (x if isinstance(x, str) else "" if x is None else str(x)) for k, x in list(v.items())[:500]}


def album_english(aid, english=None, tracks=None):
    """Atlas's English names (2.16): the album's (albumversion) and its songs' (subtitle), which Navidrome shows in
    brackets after the title, "ラブソング (Love Song)". The beets helper writes just those tags; the title and the folder
    stay. tracks: {beets item id: name}; an empty name takes it off. Returns (message, {"english", "tracks":
    {"t<item id>": name}} as beets now has them, or None)."""
    if not LIB.get_album(aid):
        return "That album isn't in beets any more.", None
    args = ["english", str(aid)] + ([f"--english={english}"] if english is not None else [])
    for k, v in sorted((tracks or {}).items(), key=lambda kv: str(kv[0])):
        iid = str(k).lstrip("t")
        if not iid.isdigit():
            return "Couldn't save the English names: Atlas sent a song beets doesn't know.", None
        args.append(f"--track={iid}={v if v is not None else ''}")
    out = inbox.helper(args, 300)
    if not out.get("ok"):
        err = str(out.get("error") or "beets stopped without an answer.")
        return (err if err.startswith("That album isn't") else f"Couldn't save the English names: {err}"), None
    after = {"english": out["after"]["english"], "tracks": {"t" + k: v for k, v in out["after"]["tracks"].items()}}
    if not out.get("changed"):
        return "Nothing to change.", after
    nd_rescan_async()
    atlas_rebuild()
    msg = "English names saved. Narjo and Feishin show them after Navidrome's rescan."
    if out.get("unwritten"):
        n = len(out["unwritten"])
        msg += f" beets couldn't write them into {n} file{'s' if n != 1 else ''}, so other apps won't show them there."
    return msg, after


# ---------------------------------------------------------------- English names found for you (2.18)
# After the nightly check Doctor asks the beets helper which albums still lack an English name (their own or a
# song's) and has plugins/engtitles.py look: MusicBrainz's English edition and alternate names, Apple's US catalogue,
# then, for Cyrillic, Greek and Korean, a reading in Latin letters. What it finds waits in english.json; Atlas shows
# it as suggestions, and nothing is written until one is accepted there (album_english). Skipping an album in Atlas
# is the ignore key english:<id>. An album is asked about again after 30 days, or the next night when a source
# didn't answer.

ENGLISH_FILE = os.path.join(DATA_DIR, "english.json")
ENGLISH_AGAIN = 30 * 86400
ENGLISH_V = 3           # bump when the way names are found changes, so every album is looked up again (3: 2.18.2)
_english = {"lock": threading.Lock(), "running": False}


def english_data():
    """What the last look found. Anything found the way an older Doctor looked counts as nothing."""
    d = inbox.read_json(ENGLISH_FILE, None)
    if isinstance(d, dict) and isinstance(d.get("albums"), dict) and d.get("v") == ENGLISH_V:
        return d
    return {"albums": {}, "run": 0, "v": ENGLISH_V}


def run_english(force=False):
    """Look for English names. force: also for the albums asked about in the last 30 days."""
    with _english["lock"]:
        if _english["running"]:
            return
        _english["running"] = True
    try:
        out = inbox.helper(["english-find"], 300)
        if not out.get("ok"):
            print(time.strftime("%F %T"), "english names:", out.get("error"), flush=True)
            return
        need, ignore, now = out.get("need") or {}, load_ignore(), time.time()
        d = english_data()
        d["albums"] = {aid: e for aid, e in d["albums"].items() if aid in need}      # named or gone since: done with
        todo = [aid for aid in need if f"english:{aid}" not in ignore
                and (force or aid not in d["albums"] or d["albums"][aid].get("failed")
                     or now - (d["albums"][aid].get("at") or 0) > ENGLISH_AGAIN)]
        named = 0
        for n in range(0, len(todo), 4):
            res = inbox.helper(["english-find"] + todo[n:n + 4], 900)
            if not res.get("ok"):
                print(time.strftime("%F %T"), "english names:", res.get("error"), flush=True)
                break
            for aid, x in (res.get("found") or {}).items():
                d["albums"][aid] = {"at": int(time.time()), "album": x.get("album"), "tracks": x.get("tracks") or {},
                                    "failed": x.get("failed") or []}
                named += bool(x.get("album")) + len(x.get("tracks") or {})
            d["run"] = int(time.time())
            inbox.write_json(ENGLISH_FILE, d)
        d["run"] = int(time.time())
        inbox.write_json(ENGLISH_FILE, d)
        print(time.strftime("%F %T"), f"english names: {len(need)} albums lack one, looked up {len(todo)},"
              f" {named} names to suggest", flush=True)
    except Exception:
        traceback.print_exc()
    finally:
        _english["running"] = False


def api_english(r, album):
    """The suggestions Atlas shows: per album, [name, source] for the album and for each song (t<item id>)."""
    d, ignore, rows = english_data(), load_ignore(), []
    for aid, e in d["albums"].items():
        if not aid.isdigit() or int(aid) not in r["albums"] or f"english:{aid}" in ignore:
            continue
        if e.get("album") or e.get("tracks"):
            rows.append({"album": album(int(aid)), "name": e.get("album"),
                         "tracks": {"t" + k: v for k, v in (e.get("tracks") or {}).items()}})
    return {"running": _english["running"], "run": d.get("run") or 0, "albums": rows}


def artist_english(name, mbid=None, english=None):
    """Atlas's English name for an artist (2.17): their sort name, which beets writes on every album and song that
    credits them and which Navidrome searches, so Narjo and Feishin find the artist by it. The artist's name, the
    folders and the plays stay as they are. mbid: Atlas's id for an artist that has a MusicBrainz id. Returns
    (message, {"name", "english"} or None)."""
    name = re.sub(r"\s+", " ", str(name or "")).strip()
    if not name:
        return "Couldn't save the English name: Atlas didn't say which artist.", None
    if english is None:                 # never read a missing field as "take it off"
        return "Couldn't save the English name: Atlas didn't send one.", None
    mbid = str(mbid or "").strip().lower()
    if mbid and not re.fullmatch(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", mbid):
        mbid = ""                       # Atlas's own id for an artist without one
    args = ["artist", f"--english={english}"] + ([f"--mbid={mbid}"] if mbid else []) + ["--", name]
    out = inbox.helper(args, 600)
    if not out.get("ok"):
        return f"Couldn't save the English name: {out.get('error') or 'beets stopped without an answer.'}", None
    after = {"name": name, "english": out.get("after") or "", "before": out.get("before") or ""}
    if not out.get("changed"):
        return "Nothing to change.", after
    nd_rescan_async()
    atlas_rebuild()
    msg = ("English name saved. Narjo and Feishin find the artist by it after Navidrome's rescan." if after["english"]
           else "English name taken off.")
    n = int(out.get("n_unwritten") or 0)
    if n:
        msg += f" beets couldn't write it into {n} file{'s' if n != 1 else ''}, so other apps won't find it there."
    return msg, after


def atlas_rebuild():
    """Ask Atlas to rebuild now rather than when it next notices beets changed. Best effort, in the background."""
    def go():
        try:
            req = urllib.request.Request(ATLAS_URL + "/api/rebuild", data=b"{}", method="POST",
                                         headers={"Content-Type": "application/json"})
            _direct.open(req, timeout=5).close()
        except Exception:
            pass            # 409 while a build runs, or Atlas is down: its own watcher catches up
    threading.Thread(target=go, daemon=True).start()


# ---------------------------------------------------------------- actions (all moves go to trash)

def new_batch(label):
    os.makedirs(TRASH, exist_ok=True)
    marker = os.path.join(TRASH, ".ndignore")
    if not os.path.exists(marker):
        open(marker, "w").close()
    safe = re.sub(r"[^\w\- ]+", "_", label)[:60].strip() or "batch"
    batch = os.path.join(TRASH, time.strftime("%Y-%m-%d_%H%M%S") + " " + safe)
    n = 1
    while os.path.exists(batch + ("" if n == 1 else f" ({n})")):
        n += 1
    batch = batch + ("" if n == 1 else f" ({n})")
    inbox.stamp(batch, label, "library")   # 2.8: when it went in, so the 14-day trash knows when it goes
    return batch


def to_trash(path, batch):
    nd_mark(path)
    dest = os.path.join(batch, rel(path))
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    shutil.move(path, dest)


def tidy_dir(d, batch):
    """If a folder has no audio left, move its leftovers to trash and remove empty parents."""
    if not os.path.isdir(d) or not inside_library(d):
        return
    entries = os.listdir(d)
    if any(os.path.isdir(os.path.join(d, e)) for e in entries):
        return
    if any(os.path.splitext(e)[1].lower() in AUDIO for e in entries):
        return
    for e in entries:
        to_trash(os.path.join(d, e), batch)
    prune(d)


def prune(d):
    while inside_library(d) and os.path.isdir(d) and not os.listdir(d):
        os.rmdir(d)
        d = os.path.dirname(d)


def shared_paths(exclude_ids):
    shared = set()
    for it in LIB.items():
        if it.id not in exclude_ids:
            shared.add(p(it.path))
    return shared


def trash_album(aid, batch=None):
    a = LIB.get_album(int(aid))
    if not a:
        return "Album already gone."
    its = list(a.items())
    batch = batch or new_batch(f"{a.albumartist} - {a.album}")
    keep_paths = shared_paths({i.id for i in its})
    dirs, moved = set(), 0
    for it in its:
        path = p(it.path)
        dirs.add(os.path.dirname(path))
        if path not in keep_paths and os.path.exists(path) and inside_library(path):
            to_trash(path, batch)
            moved += 1
    a.remove(delete=False, with_items=True)
    for d in dirs:
        tidy_dir(d, batch)
    return f"Moved {a.albumartist} – {a.album} to trash ({moved} files)."


def forget_album(aid):
    a = LIB.get_album(int(aid))
    if not a:
        return "Album already gone."
    for it in a.items():
        if not os.path.exists(p(it.path)):
            nd_mark_gone(p(it.path))
    a.remove(delete=False, with_items=True)
    return f"Removed {a.albumartist} – {a.album} from beets (files untouched)."


def trash_item(iid, batch=None):
    it = LIB.get_item(int(iid))
    if not it:
        return "Track already gone."
    path = p(it.path)
    batch = batch or new_batch(f"{it.artist} - {it.title}")
    if path not in shared_paths({it.id}) and os.path.exists(path) and inside_library(path):
        to_trash(path, batch)
    it.remove(delete=False, with_album=True)
    tidy_dir(os.path.dirname(path), batch)
    return f"Moved {it.artist} – {it.title} to trash."


def forget_item(iid):
    it = LIB.get_item(int(iid))
    if not it:
        return "Track already gone."
    if not os.path.exists(p(it.path)):
        nd_mark_gone(p(it.path))
    it.remove(delete=False, with_album=True)
    return f"Removed {it.artist} – {it.title} from beets."


def trash_path(path):
    path = os.path.realpath(path if os.path.isabs(path) else os.path.join(LIB_DIR, path))
    if not inside_library(path) or not os.path.exists(path):
        return "That path isn't inside the library."
    prefix = path + os.sep
    if any(p(i.path) == path or p(i.path).startswith(prefix) for i in LIB.items()):
        return "Refused: beets still tracks files in there."
    batch = new_batch(os.path.basename(path))
    to_trash(path, batch)
    prune(os.path.dirname(path))
    return f"Moved {rel(path)} to trash."


def merge_into(keep_id, item_ids, batch):
    """Move tracks into the kept album: retag them with its album info and put the files in its folder."""
    k = LIB.get_album(int(keep_id))
    kits = list(k.items()) if k else []
    if not kits:
        return 0, []
    kdir = os.path.dirname(p(kits[0].path))
    fields = [f for f in Album.item_keys if f != "added"]
    moved, problems, src_dirs, src_albums = 0, [], set(), set()
    for iid in item_ids:
        it = LIB.get_item(int(iid))
        if not it:
            continue
        old = p(it.path)
        if not os.path.exists(old):
            continue
        stem, ext = os.path.splitext(os.path.basename(old))
        dest, n = os.path.join(kdir, stem + ext), 2
        while os.path.exists(dest):
            dest, n = os.path.join(kdir, f"{stem} ({n}){ext}"), n + 1
        shutil.move(old, dest)
        src_dirs.add(os.path.dirname(old))
        if it.album_id:
            src_albums.add(it.album_id)
        for f in fields:
            if f in k:
                it[f] = k[f]
        it.album_id = k.id
        it.path = os.fsencode(dest)
        it.store()
        try:
            it.write()
        except Exception as e:
            problems.append(f"{it.title}: tags not written ({e})")
        nd_mark_gone(old)
        moved += 1
    for aid in src_albums:
        a = LIB.get_album(aid)
        if a and not list(a.items()):
            a.remove(delete=False, with_items=False)
    for d in src_dirs:
        tidy_dir(d, batch)
    return moved, problems


def apply_group(key, r):
    g = next((g for g in r["dupes"] if g["key"] == key), None)
    if not g:
        return "Group already resolved."
    keep = r["albums"][g["keep"]]
    batch = new_batch(f"dupes {keep['albumartist']} - {keep['album']}")
    moved, problems = merge_into(g["keep"], g.get("fill", []), batch) if g.get("fill") else (0, [])
    trashed = 0
    for a in g["albums"]:
        if a["id"] != g["keep"] and LIB.get_album(a["id"]):
            trash_album(a["id"], batch)
            trashed += 1
    msg = f"Kept {keep['folder']}"
    if moved:
        msg += f", merged in {moved} missing track{'s' if moved > 1 else ''}"
    msg += f", trashed {trashed} extra cop{'y' if trashed == 1 else 'ies'}." if trashed else "."
    if problems:
        msg += " " + "; ".join(problems)
    return msg


def empty_trash():
    if not os.path.isdir(TRASH):
        return "Trash is already empty."
    for e in os.listdir(TRASH):
        if e == ".ndignore":
            continue
        full = os.path.join(TRASH, e)
        shutil.rmtree(full) if os.path.isdir(full) else os.remove(full)
    return "Trash emptied."


# ---------------------------------------------------------------- AudioMuse mood playlists (2.14)
# AudioMuse's clustering makes playlists in Navidrome called like "Electronic_Pop_Indie_Medium_Relaxed_Danceable_automatic".
# Each run first deletes every playlist whose name ends in "_automatic", then makes the new set. Doctor gives each new
# one a readable name ("Relaxed & Danceable · Electronic, Pop") and remembers its AudioMuse name in moodlists.json.
# While AudioMuse is clustering (2.15: Atlas reads that from AudioMuse's task_status, GET /api/audiomuse/clustering),
# Doctor gives them their AudioMuse names back, so AudioMuse's own cleanup deletes them before it makes the new set;
# when the run ends, the new set gets readable names (and a run that failed gives the old set its readable names
# back). If Atlas can't tell, or the run was missed, Doctor deletes the old set itself when it sees AudioMuse's fresh
# "_automatic" set. A playlist you rename yourself is yours: Doctor stops managing it and never deletes it.

MOOD_FILE = os.path.join(DATA_DIR, "moodlists.json")
MOOD_ON = os.environ.get("DOCTOR_MOOD_NAMES", "1") != "0"
MOOD_EVERY = max(5, int(os.environ.get("DOCTOR_MOOD_EVERY", "10") or 10))
MOOD_AUTO = re.compile(r"_automatic(?: \((\d+)\))?$")
MOOD_TEMPO = ("Slow", "Medium", "Fast")
MOOD_FEEL = ("Danceable", "Aggressive", "Happy", "Party", "Relaxed", "Sad")
MOOD_NOTE = "AudioMuse mood mix. A fresh one replaces it each time AudioMuse re-clusters."
_mood = {"error": None, "last": 0.0, "audiomuse": None}


def mood_friendly(name):
    """The readable name for an AudioMuse playlist name, or None when it isn't one. AudioMuse (clustering_helper
    _name_cluster) writes up to three genre tags, the tempo (Slow/Medium/Fast), up to two feelings, sometimes _N to tell
    two apart, then "_automatic", and " (N)" when it split a big cluster. With an AI naming model set up in AudioMuse,
    the part before "_automatic" is already a title, and stays as it is."""
    m = MOOD_AUTO.search(name or "")
    if not m:
        return None
    stem = re.sub(r" \(\d+\)$", "", name[:m.start()]).strip()
    parts = [x for x in stem.split("_") if x]
    at = next((i for i, x in enumerate(parts) if x in MOOD_TEMPO), None)
    if at is None:
        out = " ".join(parts)
    else:
        genres = [re.sub(r"^(\d0)S$", r"\1s", g) for g in parts[:at] if g != "Mixed"][:2]
        words = ([parts[at]] if parts[at] != "Medium" else []) + [x for x in parts[at + 1:] if x in MOOD_FEEL]
        feel = words[0] if len(words) == 1 else (", ".join(words[:-1]) + " & " + words[-1]) if words else ""
        kind = ", ".join(genres) or "Mixed"
        out = f"{feel} · {kind}" if feel else kind
    if out and m.group(1):
        out += f" ({m.group(1)})"
    return out or None


def mood_when(created):
    """Navidrome's "created" (2026-12-07T12:52:50.515517Z) as epoch seconds, 0 when missing."""
    m = re.match(r"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)", created or "")
    return calendar.timegm(time.strptime(m.group(1), "%Y-%m-%dT%H:%M:%S")) if m else 0


def mood_plan(pls, managed, running=False):
    """What to do with the playlists now. pls: [{"id", "name", "created"}] from Navidrome; managed: {id: {"original",
    "friendly", "named"[, "old"][, "restored"]}} from moodlists.json; running: AudioMuse is clustering (True), isn't
    (False), or Atlas can't tell (None). Returns (renames [(id, name)], deletes [id], managed, notes).
    While it runs, the current set gets its AudioMuse names back (AudioMuse's cleanup deletes them) and nothing else
    happens; new playlists wait for the run to end.
    A fresh AudioMuse set (unmanaged "_automatic" playlists, made within ten minutes of each other, at least as many
    as min(3, the current set)) turns the current set "old": those are deleted, the new ones renamed. Fewer, or
    spread out, and they're only renamed: something other than a clustering run made them."""
    managed = {k: dict(v) for k, v in (managed or {}).items()}
    here = {p["id"]: p for p in pls}
    notes = []
    for pid, m in list(managed.items()):
        p = here.get(pid)
        if not p:
            del managed[pid]
        elif not m.get("old") and p["name"] not in (m["friendly"], m["original"], m.get("named")):
            del managed[pid]
            notes.append(f"'{p['name']}' was renamed by hand, so it's yours now; Doctor leaves it alone")
    if running:
        renames = []
        for pid, m in managed.items():
            if not m.get("old") and not m.get("restored"):
                m.update(restored=True, named=m["original"])
                if here[pid]["name"] != m["original"]:
                    renames.append((pid, m["original"]))
        if renames:
            notes.append(f"AudioMuse is clustering: {len(renames)} mixes have their AudioMuse names back, so its cleanup replaces them")
        return renames, [], managed, notes
    new = sorted((p for p in pls if p["id"] not in managed and mood_friendly(p["name"])),
                 key=lambda p: (mood_when(p.get("created")), p["name"]))
    live = [pid for pid, m in managed.items() if not m.get("old")]
    if new and live:
        when = [mood_when(p.get("created")) for p in new]
        if len(new) >= min(3, len(live)) and max(when) - min(when) <= 600:
            for pid in live:
                managed[pid]["old"] = True
            notes.append(f"AudioMuse made a fresh set of {len(new)}: replacing the {len(live)} from before")
    for p in new:
        managed[p["id"]] = {"original": p["name"], "friendly": mood_friendly(p["name"])}
    deletes = [pid for pid, m in managed.items() if m.get("old")]
    todo = [pid for pid, m in managed.items() if not m.get("old") and (m.get("restored") or here[pid]["name"] != m.get("named"))]
    taken = {p["name"] for p in pls if p["id"] not in deletes and p["id"] not in todo}
    renames = []
    for pid in todo:
        m, p = managed[pid], here[pid]
        name, n = m["friendly"], 2
        while name in taken:
            name, n = f"{m['friendly']} {n}", n + 1
        taken.add(name)
        if p["name"] != name:
            renames.append((pid, name))
        m["named"] = name
        m.pop("restored", None)
    return renames, deletes, managed, notes


def mood_tick():
    """One look at Navidrome's playlists, and the renames and deletes mood_plan asks for."""
    try:
        with open(MOOD_FILE) as fh:
            st = json.load(fh)
    except (OSError, ValueError):
        st = {}
    got = subsonic("getPlaylists").get("playlists", {}).get("playlist", []) or []
    pls = [{"id": str(p["id"]), "name": p.get("name") or "", "created": p.get("created") or ""} for p in got
           if not p.get("owner") or p.get("owner") == ND_USER]
    running = mood_running()
    _mood["audiomuse"] = running
    renames, deletes, managed, notes = mood_plan(pls, st.get("managed"), running)
    names = {p["id"]: p["name"] for p in pls}
    for n in notes:
        print(time.strftime("%F %T"), "moods:", n, flush=True)
    for pid in deletes:
        try:
            subsonic("deletePlaylist", id=pid)
            print(time.strftime("%F %T"), f"moods: deleted the old '{names.get(pid)}'", flush=True)
        except Exception as e:
            print(time.strftime("%F %T"), f"moods: couldn't delete '{names.get(pid)}' ({e}); trying again next time", flush=True)
    for pid, name in renames:
        try:
            subsonic("updatePlaylist", playlistId=pid, name=name, comment=MOOD_NOTE)
            print(time.strftime("%F %T"), f"moods: '{names.get(pid)}' is now '{name}'", flush=True)
        except Exception as e:
            managed[pid].pop("named", None)
            print(time.strftime("%F %T"), f"moods: couldn't rename '{names.get(pid)}' ({e}); trying again next time", flush=True)
    if managed != st.get("managed") or renames or deletes:
        st.update(managed=managed, changed=int(time.time()))
        tmp = MOOD_FILE + ".tmp"
        with open(tmp, "w") as fh:
            json.dump(st, fh, ensure_ascii=False, indent=1)
        os.replace(tmp, MOOD_FILE)


def mood_running():
    """Atlas's word on whether AudioMuse is clustering: True, False, or None when it can't tell."""
    try:
        with _direct.open(ATLAS_URL + "/api/audiomuse/clustering", timeout=3) as resp:
            v = json.loads(resp.read()).get("running")
        return v if isinstance(v, bool) else None
    except Exception:
        return None


def mood_status():
    try:
        with open(MOOD_FILE) as fh:
            managed = json.load(fh).get("managed") or {}
    except (OSError, ValueError):
        managed = {}
    return {"on": MOOD_ON and nd_on(), "playlists": sorted(m.get("named") or m["friendly"] for m in managed.values() if not m.get("old")),
            "audiomuse": {True: "clustering", False: "idle", None: "unknown"}[_mood["audiomuse"]],
            "error": _mood["error"], "checked": int(_mood["last"])}


def mood_worker():
    if not MOOD_ON or not nd_on():
        return
    time.sleep(20)
    while True:
        try:
            mood_tick()
            _mood.update(error=None, last=time.time())
        except Exception as e:
            if str(e) != _mood["error"]:
                print(time.strftime("%F %T"), "moods: couldn't read Navidrome's playlists:", e, flush=True)
            _mood["error"] = str(e)
        time.sleep(MOOD_EVERY)


# ---------------------------------------------------------------- Atlas wishlist (2.3)

ATLAS_URL = os.environ.get("DOCTOR_ATLAS_URL", "http://127.0.0.1:8030").rstrip("/")
ATLAS_LINK = os.environ.get("DOCTOR_ATLAS_LINK", "/atlas/")
_wants = {"t": 0.0, "keys": None}
_direct = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def wfold(name):
    """The same folding Atlas uses for wishlist keys."""
    s = unicodedata.normalize("NFKD", str(name or ""))
    s = "".join(c for c in s if not unicodedata.combining(c)).lower().replace("&", "and")
    s = re.sub(r"[\W_]+", "", s)
    return s or str(name or "").strip().lower()


def atlas_wants(fresh=False):
    """Keys and album refs on Atlas's wishlist, or None when Atlas can't be reached. Cached for 20 seconds."""
    if not fresh and time.time() - _wants["t"] < 20:
        return _wants["keys"]
    try:
        with _direct.open(ATLAS_URL + "/api/wants", timeout=1.5) as resp:
            items = json.loads(resp.read()).get("items") or []
        keys = {w.get("key") for w in items if not w.get("have")} | {w.get("ref") for w in items if w.get("ref") and not w.get("have")}
    except Exception:
        keys = None
    _wants.update(t=time.time(), keys=keys)
    return keys


def on_wishlist(artist="", album="", aid=None):
    keys = atlas_wants() or set()
    return (aid is not None and "a%d" % aid in keys) or ("album|%s|%s" % (wfold(artist), wfold(album)) in keys if album else False)


def atlas_want(payload):
    """Add one album to Atlas's wishlist. Returns the message for the page."""
    req = urllib.request.Request(ATLAS_URL + "/api/wants", data=json.dumps(dict(payload, action="add")).encode(),
                                 headers={"Content-Type": "application/json"}, method="POST")
    try:
        with _direct.open(req, timeout=6) as resp:
            d = json.loads(resp.read())
    except urllib.error.HTTPError as e:
        try:
            why = json.loads(e.read()).get("error")
        except Exception:
            why = None
        return f"Atlas didn't take it: {why or e.code}. Nothing was added."
    except Exception:
        return "Couldn't reach Atlas, so nothing was added. Check that the Atlas app is running."
    _wants["t"] = 0
    return "Already on your Atlas wishlist." if d.get("already") else "Added to your wishlist in Atlas."


def want_clean(aid, r):
    """Ask for a clean copy of an album you already own but that has problems."""
    a = LIB.get_album(aid)
    if not a:
        return "That album isn't in beets any more."
    bits = []
    e = backlog_entry(aid)
    if e:
        bits += [KIND_LABEL.get(k, k) for k in e["kinds"]]
        if e.get("note"):
            bits.append(e["note"])
    found = findings_for(aid, load_ignore())
    bits += [HEALTH_KINDS.get(x[0], x[0]) for x in found]
    bits = list(dict.fromkeys(b for b in bits if b))
    year = str(a.year) if a.year else ""
    return atlas_want({"kind": "album", "artist": a.albumartist, "title": a.album, "year": year,
                       "mbid": a.get("mb_releasegroupid") or "", "why": "replace", "ref": "a%d" % aid, "source": "doctor",
                       "note": ("Clean copy: " + "; ".join(bits))[:500] if bits else "Clean copy"})


def atlas_unwant(aid):
    """Take album aid's clean copy off Atlas's wishlist; Atlas then tells deepcrate to drop it and stop any download
    still working on it. True if there was one, False if not, None if Atlas didn't answer."""
    req = urllib.request.Request(ATLAS_URL + "/api/wants", data=json.dumps({"action": "remove", "ref": "a%d" % aid}).encode(),
                                 headers={"Content-Type": "application/json"}, method="POST")
    try:
        with _direct.open(req, timeout=6) as resp:
            removed = json.loads(resp.read()).get("removed") or 0
    except Exception:
        return None
    _wants["t"] = 0
    return removed > 0


def want_held(hid):
    x = intake.data()["held"].get(hid or "")
    if not x:
        return "That download isn't held any more."
    artist, album = x.get("artist") or "", x.get("album") or ""
    if not artist or not album:
        return "Doctor couldn't read an artist and album from this download's tags, so add it in Atlas by hand."
    return atlas_want({"kind": "album", "artist": artist, "title": album, "source": "intake",
                       "note": f"Held download: {x['bad']} of {x['total']} files damaged"})


def want_btn(label, on, **fields):
    """The wishlist button, or a link to the wishlist once it's on there."""
    if on:
        return f'<a class="btnlink wished" href="{esc(ATLAS_LINK)}#/wishlist">✓ On your wishlist</a>'
    op = "want_clean" if "aid" in fields else "want_held"
    return btn(op, label, "", **fields)


def album_fine(aid, r):
    """'It's fine' for everything Doctor flags on one album: damaged or short files (until they change), the other
    checks, missing tracks, duplicate groups and your open report. A clean copy you asked for comes off the wishlist,
    so deepcrate stops looking. Returns the message and the keys for Undo (unignore): ignore keys, plus report:<id>
    and want:<aid>."""
    ignore = load_ignore()
    found, _, files = api_health()
    new = []
    for f in found.get(str(aid), []):
        if f[0] in ("decode", "short"):
            for x in f[2]:
                i = r["items"].get(int(x))
                st = files.get(rel(i["path"])) if i else None
                if st:
                    new.append(fine_key(i["path"], st))
        else:
            new.append(f"health:{aid}:{f[0]}")
    if any(x["id"] == aid for x in r["incomplete"]):
        new.append("inc:%d" % aid)
    for g in r["dupes"]:
        if any(m["id"] == aid for m in g["albums"]):
            new.append(g["key"])
    new = [k for k in dict.fromkeys(new) if k not in ignore]
    if new:
        save_ignore(ignore | set(new))
    rep = backlog_entry(aid)
    if rep:
        report_set(rep["id"], "fine")
        new.append("report:%d" % rep["id"])
    unwanted = atlas_unwant(aid)
    if unwanted:
        new.append("want:%d" % aid)
    if not new:
        return "Nothing left to mark on this album.", []
    msg = "Marked as fine. If a file changes, Doctor checks it again."
    if unwanted:
        msg += " The clean copy is off the wishlist, so deepcrate stops looking."
    elif unwanted is None:
        msg += " Atlas didn't answer, so if a clean copy is on the wishlist, remove it there."
    return msg, new


def unignore(keys):
    """Undo for album_fine: ignore keys come out of the ignore list, report:<id> reopens the report and want:<aid>
    asks for the clean copy again."""
    ignore = load_ignore()
    gone = [k for k in keys if k in ignore]
    if gone:
        save_ignore(ignore - set(gone))
    n = len(gone)
    for k in keys:
        if k.startswith("report:") and k[7:].isdigit() and report_set(k[7:], "open") != "That report is gone.":
            n += 1
    for k in keys:
        if k.startswith("want:") and k[5:].isdigit():
            want_clean(int(k[5:]), None)
            n += 1
    return f"Put back {n} thing{'s' if n != 1 else ''} to fix." if n else "Nothing to put back."


def items_by_album(r):
    out = defaultdict(list)
    for i in r["items"].values():
        if i["album_id"]:
            out[i["album_id"]].append(i)
    return out


def keep_album(key, aid, r, merge=False):
    """Keep one copy of a duplicate group (any copy) and trash the others. With merge, the songs only the other
    copies have move into the kept copy first."""
    g = next((g for g in r["dupes"] if g["key"] == key), None)
    if not g:
        return "Group already resolved."
    chosen = next((a for a in g["albums"] if a["id"] == aid), None)
    if not chosen:
        return "That album isn't in this group."
    if aid == g["keep"] and (merge or not g.get("fill")):
        return apply_group(key, r)
    keep = r["albums"][aid]
    batch = new_batch(f"dupes {keep['albumartist']} - {keep['album']}")
    moved, problems = 0, []
    if merge:
        fill = fill_ins(chosen, [a for a in g["albums"] if a["id"] != aid], items_by_album(r))
        if fill:
            moved, problems = merge_into(aid, fill, batch)
    n = 0
    for a in g["albums"]:
        if a["id"] != aid and LIB.get_album(a["id"]):
            trash_album(a["id"], batch)
            n += 1
    msg = f"Kept {keep['folder']}"
    if moved:
        msg += f", merged in {moved} song{'s' if moved > 1 else ''}"
    msg += f", trashed {n} other cop{'y' if n == 1 else 'ies'}."
    if problems:
        msg += " " + "; ".join(problems)
    return msg


API_REFUSED = ("Error", "Unknown action", "Refused", "That path isn't", "That album isn't", "That download isn't",
               "That's not", "Navidrome login isn't", "Couldn't", "Can't find", "MusicBrainz lookup failed",
               "This album has no MusicBrainz ID", "Tick at least one problem", "A check is already running",
               "That folder isn't", "That trash batch isn't", "That import isn't", "Nothing to trash",
               "Nothing was ready", "That doesn't look", "That folder is already", "That file isn't",
               "That song isn't", "Nothing to undo", "The old file isn't")


def same_site(headers):
    """True for a request from a page on this same site (or from no browser at all)."""
    sfs = headers.get("Sec-Fetch-Site")
    if sfs:
        return sfs in ("same-origin", "none")
    origin = headers.get("Origin")
    return not origin or urlparse(origin).netloc in (headers.get("Host", ""), headers.get("X-Forwarded-Host", ""))


def do_action(f):
    op = f.get("op", "")
    r = report()
    if op == "trash_album":
        return trash_album(f["id"])
    if op == "forget_album":
        return forget_album(f["id"])
    if op == "trash_item":
        return trash_item(f["id"])
    if op == "forget_item":
        return forget_item(f["id"])
    if op == "forget_missing":
        n = 0
        for i in r["missing"]:
            it = LIB.get_item(i["id"])
            if it and not os.path.exists(p(it.path)):
                nd_mark_gone(p(it.path))
                it.remove(delete=False, with_album=True)
                n += 1
        return f"Removed {n} missing tracks from beets."
    if op == "trash_path":
        return trash_path(f["path"])
    if op == "apply_group":
        return apply_group(f["key"], r)
    if op == "keep_album":
        return keep_album(f["key"], int(f["id"]), r, merge=f.get("merge") in ("1", "true", "yes"))
    if op == "album_fine":
        return album_fine(int(f["aid"]), r)[0]
    if op == "unignore":
        return unignore([k for k in (f.get("_multi") or {}).get("keys", []) if k])
    if op == "apply_all":
        n = skipped = 0
        for g in list(r["dupes"]):
            if g.get("lost"):
                skipped += 1
                continue
            apply_group(g["key"], r)
            n += 1
        msg = f"Applied suggestions to {n} duplicate group{'s' if n != 1 else ''}."
        if skipped:
            msg += (f" Left {skipped} alone where the other copy has songs Doctor's pick doesn't;"
                    " choose those yourself.")
        return msg
    if op == "trash_leftovers":
        n = sum(1 for l in r["leftovers"] if trash_path(l["path"]).startswith("Moved"))
        return f"Moved {n} leftover folders to trash."
    if op == "ignore":
        keys = load_ignore()
        keys.add(f["key"])
        save_ignore(keys)
        return "Marked as fine — it won't be flagged again."
    if op == "unignore_all":
        save_ignore(set())
        return "Cleared all 'keep' decisions."
    if op == "mb_refresh":
        a = r["albums"].get(int(f["id"]))
        if a and a["mb_albumid"]:
            with _mb_lock:
                mb_cache().pop(a["mb_albumid"], None)
                _mb["errors"].pop(a["mb_albumid"], None)
            return "Refreshed from MusicBrainz." if mb_release(a["mb_albumid"]) else "MusicBrainz lookup failed."
        return "This album has no MusicBrainz ID."
    if op == "nd_sync":
        _nd["kick"].set()
        return "Checking Navidrome in the background — refresh in a moment."
    if op in ("nd_remove", "nd_remove_all"):
        if not nd_on():
            return "Navidrome login isn't set up."
        ids = [f["id"]] if op == "nd_remove" else [m["id"] for m in nd_missing()]
        nd_delete(ids)
        _nd["missing"] = nd_missing()
        return f"Removed {len(ids)} missing entr{'y' if len(ids) == 1 else 'ies'} from Navidrome."
    if op == "empty_trash":
        return empty_trash()
    if op == "report_save":
        return report_save(f)
    if op == "want_clean":
        return want_clean(int(f.get("aid") or 0), r)
    if op == "want_held":
        return want_held(f.get("id"))
    if op in ("report_fixed", "report_reopen", "report_delete"):
        return report_set(f["id"], {"report_fixed": "fixed", "report_reopen": "open", "report_delete": "delete"}[op])
    if op == "health_run":
        if _health["running"]:
            return "A check is already running."
        _health["kick"].set()
        return "Check started. It runs in the background; refresh to see progress."
    if op == "english_find":
        if _english["running"]:
            return "Doctor is already looking for English names."
        threading.Thread(target=run_english, args=(True,), daemon=True).start()
        return "Looking for English names. It takes a few minutes; the suggestions show up here as they come in."
    if op == "file_ok":
        ids = [x for x in (f.get("ids") or "").split(",") if x.strip().isdigit()]
        return mark_files_fine(ids, r) if ids else "Nothing to mark."
    if op in ("cover_add", "cover_replace"):
        return cover_add(f["aid"], replace=op == "cover_replace")
    if op in ("beets_preview", "beets_apply"):
        return beets_run(f["aid"], f.get("cmd", ""), apply=op == "beets_apply")
    if op == "album_rename":
        return album_rename(int(f.get("aid") or 0), f.get("title"), f.get("disambig"))[0]
    if op == "album_english":
        return album_english(int(f.get("aid") or 0), f.get("english"), f.get("tracks"))[0]
    if op == "artist_english":
        return artist_english(f.get("name"), f.get("mbid"), f.get("english"))[0]
    if op == "nd_rescan":
        if not nd_on():
            return "Navidrome login isn't set up."
        nd_rescan_async()
        return "Navidrome is rescanning."
    if op.startswith("intake_"):
        return intake.action(f)
    if op.startswith(("inbox_", "bin_")):
        return inbox.action(f)
    return "Unknown action."


# ---------------------------------------------------------------- rendering

CSS = """
@font-face{font-family:'AgencyLocal';src:url(/fonts/AgencyFB-Bold.ttf);font-weight:700}
@font-face{font-family:'PlexLocal';src:url(/fonts/IBMPlexSans-Regular.woff2) format('woff2'),url(/fonts/IBMPlexSans-Regular.ttf);font-weight:400}
@font-face{font-family:'PlexLocal';src:url(/fonts/IBMPlexSans-SemiBold.woff2) format('woff2'),url(/fonts/IBMPlexSans-SemiBold.ttf);font-weight:600}
:root{--bg:#0d1014;--panel:#151a21;--panel2:#1c232c;--line:#2a333f;--text:#e6ebf1;--dim:#8b97a6;
--accent:#5aa9ff;--good:#3ecf8e;--warn:#f5b84b;--bad:#ff6b6b;--violet:#a98bff;
--head:'AgencyLocal','Agency FB','Oswald','Arial Narrow',sans-serif;
--body:'PlexLocal','IBM Plex Sans',-apple-system,'Segoe UI',Roboto,sans-serif}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:15px/1.45 var(--body)}
a{color:var(--accent);text-decoration:none}
header{display:flex;align-items:center;gap:18px;flex-wrap:wrap;padding:14px 22px;border-bottom:1px solid var(--line);
background:var(--panel);position:sticky;top:0;z-index:5}
header h1{font:700 26px var(--head);letter-spacing:.04em;margin:0;text-transform:uppercase}
nav{display:flex;gap:4px;flex-wrap:wrap}nav a{font:700 15px var(--head);letter-spacing:.06em;text-transform:uppercase;
color:var(--dim);padding:6px 10px;border-radius:6px}nav a.on,nav a:hover{color:var(--text);background:var(--panel2)}
nav .n{display:inline-block;min-width:18px;padding:0 5px;margin-left:4px;border-radius:9px;background:var(--bad);color:#fff;
font:600 11px/18px var(--body);text-align:center}
main{padding:22px;max-width:1300px;margin:0 auto}
h2{font:700 24px var(--head);letter-spacing:.05em;text-transform:uppercase;margin:26px 0 10px}
.sub{color:var(--dim);margin:-4px 0 14px}
.tiles{display:grid;grid-template-columns:repeat(auto-fill,minmax(170px,1fr));gap:12px}
.tile{background:var(--panel);border:1px solid var(--line);border-radius:12px;padding:14px 16px;display:block;color:var(--text)}
a.tile:hover{border-color:var(--accent)}
.tile .lbl{font:700 13px var(--head);letter-spacing:.08em;text-transform:uppercase;color:var(--dim)}
.tile .big{font:700 40px/1.1 var(--head);margin-top:4px}.tile .hint{color:var(--dim);font-size:12px}
.tile.bad .big{color:var(--bad)}.tile.warn .big{color:var(--warn)}.tile.ok .big{color:var(--good)}
.grid2{display:grid;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));gap:12px}
.panel{background:var(--panel);border:1px solid var(--line);border-radius:12px;padding:16px}
.group{background:var(--panel);border:1px solid var(--line);border-radius:12px;padding:14px;margin-bottom:14px}
.ghead{display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap;margin-bottom:10px}
.ghead .t{font:700 20px var(--head);letter-spacing:.04em}
.why{color:var(--dim);font-size:12px}
.cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:10px}
.card{background:var(--panel2);border:1px solid var(--line);border-radius:10px;padding:10px;display:flex;flex-direction:column;gap:6px}
.card.keep{border-color:var(--good)}
.card img{width:84px;height:84px;flex:none;object-fit:cover;border-radius:6px;background:#0a0c10}.ctop{display:flex;gap:10px;align-items:flex-start}
.badge{display:inline-block;font:700 12px var(--head);letter-spacing:.08em;text-transform:uppercase;padding:2px 7px;border-radius:5px}
.b-keep{background:rgba(62,207,142,.15);color:var(--good)}.b-bad{background:rgba(255,107,107,.15);color:var(--bad)}
.b-warn{background:rgba(245,184,75,.15);color:var(--warn)}
.kv{display:grid;grid-template-columns:auto 1fr;gap:2px 10px;font-size:13px}.kv span:nth-child(odd){color:var(--dim)}
.folder{font-size:13px;word-break:break-all}
table{width:100%;border-collapse:collapse;font-size:14px}th{font:700 13px var(--head);letter-spacing:.08em;text-transform:uppercase;
color:var(--dim);text-align:left;padding:8px;border-bottom:1px solid var(--line)}td{padding:8px;border-bottom:1px solid var(--line);vertical-align:top}
td.path{word-break:break-all;color:var(--dim);font-size:12px}
form{display:inline}button{font:600 13px var(--body);border:1px solid var(--line);background:var(--panel2);color:var(--text);
padding:6px 11px;border-radius:7px;cursor:pointer}button:hover{border-color:var(--accent)}
button.danger{border-color:rgba(255,107,107,.5);color:var(--bad)}button.go{border-color:rgba(62,207,142,.5);color:var(--good)}
.row{display:flex;gap:6px;flex-wrap:wrap;align-items:center}
.msg{background:rgba(90,169,255,.12);border:1px solid rgba(90,169,255,.4);padding:10px 14px;border-radius:10px;margin-bottom:14px}
.empty{color:var(--dim);padding:30px;text-align:center;background:var(--panel);border-radius:12px;border:1px dashed var(--line)}
.bar{display:grid;grid-template-columns:150px 1fr 70px;align-items:center;gap:10px;margin:7px 0;font-size:13px}
.bar .track{height:14px;background:var(--panel2);border-radius:7px;overflow:hidden}.bar .fill{height:100%;border-radius:7px}
.bar .v{text-align:right;font:700 16px var(--head)}
footer{color:var(--dim);font-size:12px;text-align:center;padding:24px}
form.panel{display:block}.panel{overflow-x:auto}.cnt{color:var(--dim);font-size:18px;margin-left:6px}
.lbl{font:700 13px var(--head);letter-spacing:.08em;text-transform:uppercase;color:var(--dim)}
.hl{display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap;font-size:14px}
a.btnlink.wished{border-color:rgba(62,207,142,.5);color:var(--good)}
a.btnlink{display:inline-block;font:600 13px var(--body);border:1px solid var(--line);background:var(--panel2);color:var(--text);
padding:6px 11px;border-radius:7px}a.btnlink:hover{border-color:var(--accent)}
button:focus-visible,a:focus-visible,input:focus-visible,textarea:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
.ics{display:grid;grid-template-columns:repeat(auto-fill,minmax(360px,1fr));gap:12px}
.ic{display:flex;gap:12px;background:var(--panel);border:1px solid var(--line);border-radius:12px;padding:12px}
.ic img{width:72px;height:72px;flex:none;border-radius:6px;object-fit:cover;background:#0a0c10}.ic-b{min-width:0;flex:1}
.ic-t{font-weight:600;color:var(--text);display:block}.ic-a{color:var(--dim);font-size:13px}
.note{background:var(--panel2);border-left:3px solid var(--warn);padding:6px 10px;border-radius:4px;font-size:13px;margin:6px 0;white-space:pre-wrap}
ul.found{margin:6px 0;padding-left:18px;font-size:13px;color:var(--text)}ul.found li{margin:2px 0}
.badge{margin:0 4px 4px 0}
.search{display:flex;gap:8px;margin-bottom:6px}.search input,textarea{flex:1;font:15px var(--body);color:var(--text);background:var(--panel2);
border:1px solid #4a5666;border-radius:8px;padding:9px 12px}textarea{width:100%;margin-top:12px;resize:vertical}
.picks{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:8px}
a.pick{display:flex;gap:10px;align-items:center;background:var(--panel);border:1px solid var(--line);border-radius:10px;padding:8px;color:var(--text)}
a.pick:hover{border-color:var(--accent)}a.pick img{width:52px;height:52px;border-radius:5px;object-fit:cover;background:#0a0c10;flex:none}
.rep{display:flex;gap:16px;align-items:flex-start;flex-wrap:wrap}.rep-c{width:150px;height:150px;border-radius:10px;object-fit:cover;background:#0a0c10}
.rep-b{flex:1;min-width:240px}.rep-caa,.covers figure{margin:0;text-align:center}.rep-caa img,.covers img{width:110px;height:110px;border-radius:8px;object-fit:cover;background:#0a0c10;display:block}
figcaption{color:var(--dim);font-size:12px;margin-top:4px}.kv .path{word-break:break-all}
.kinds{display:flex;flex-wrap:wrap;gap:8px;margin-top:8px}label.kind{cursor:pointer}label.kind input{position:absolute;opacity:0}
label.kind span{display:inline-block;padding:7px 12px;border-radius:999px;border:1px solid #4a5666;background:var(--panel2);font-size:14px}
label.kind input:checked+span{border-color:var(--warn);background:rgba(245,184,75,.15);color:var(--warn)}
label.kind input:focus-visible+span{outline:2px solid var(--accent);outline-offset:2px}
.fixes{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:12px}.fix.hot{border-color:var(--warn)}
.covers{display:flex;gap:12px;margin:10px 0}
pre{background:#0a0c10;border:1px solid var(--line);border-radius:8px;padding:10px;font-size:12px;white-space:pre-wrap;max-height:320px;overflow:auto}
.strip{display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap;align-items:center;margin-top:14px}
@media (max-width:640px){main{padding:14px}header{padding:10px 14px;gap:10px}.ics{grid-template-columns:1fr}.rep-c{width:96px;height:96px}
header h1{font-size:22px}nav a{font-size:14px;padding:5px 7px}table.items .path{display:none}}
"""

JS = """
document.addEventListener('submit',e=>{const m=e.target.dataset.confirm;if(m&&!confirm(m))e.preventDefault();});
"""

SECTIONS = [("/", "Overview", None), ("/intake", "Intake", None), ("/backlog", "Backlog", None), ("/dupes", "Duplicates", "dupes"), ("/tracks", "Dup tracks", "track_dupes"),
            ("/incomplete", "Incomplete", "incomplete"), ("/missing", "Missing files", "missing"),
            ("/broken", "Broken files", "broken"), ("/orphans", "Not in beets", None), ("/navidrome", "Navidrome", None), ("/trash", "Trash", None)]


def orphan_count(r):
    return len(r["orphans"]) + len(r["stray"]) + len(r["leftovers"])


def page(r, path, title, body, msg="", here=None):
    links = []
    for href, label, key in SECTIONS:
        n = len(r[key]) if key else (orphan_count(r) if href == "/orphans" else
                                     len(_nd["missing"] or []) if href == "/navidrome" else
                                     backlog_count(r) if href == "/backlog" else
                                     intake.held_count() if href == "/intake" else 0)
        if href == "/broken":
            n += len(bad_files(r))
        badge = f'<span class="n">{n}</span>' if n else ""
        links.append(f'<a href="{BASE}{href}" class="{"on" if href == path else ""}">{label}{badge}</a>')
    note = f'<div class="msg">{esc(msg)}</div>' if msg else ""
    return f"""<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{esc(title)} · Library Doctor</title><style>{CSS.replace("url(/fonts/", "url(" + BASE + "/fonts/")}</style></head><body>
<header><h1>Library Doctor</h1><nav>{''.join(links)}</nav></header>
<main>{note}{body}</main>
<footer>Scanned {r['stats']['tracks']} tracks in {r['took']:.1f}s at {r['when']} · <a href="{BASE}{here or path}{'&' if '?' in (here or path) else '?'}rescan=1">Rescan now</a> ·
Deletes go to <code>{esc(rel(TRASH))}</code> inside the library and stay {inbox.TRASH_DAYS:g} days (restore them from Atlas → Inbox → Trash).</footer>
<script>{JS}</script></body></html>"""


def btn(op, label, cls="", confirm="", **fields):
    hidden = "".join(f'<input type="hidden" name="{k}" value="{esc(v)}">' for k, v in fields.items())
    c = f' data-confirm="{esc(confirm)}"' if confirm else ""
    return (f'<form method="post" action="{BASE}/action"{c}><input type="hidden" name="token" value="{TOKEN}">'
            f'<input type="hidden" name="op" value="{op}">{hidden}<button class="{cls}">{esc(label)}</button></form>')


def bars(rows, colors):
    top = max([v for _, v in rows] + [1])
    out = []
    for (label, v), color in zip(rows, colors):
        out.append(f'<div class="bar"><span>{esc(label)}</span><div class="track"><div class="fill" '
                   f'style="width:{100 * v / top:.1f}%;background:{color}"></div></div><span class="v">{v}</span></div>')
    return "".join(out)


def album_card(a, keep=False, shared_dir=False, gives=0):
    q = []
    if a["formats"]:
        q.append("/".join(a["formats"]))
    if a["bitdepth"]:
        q.append(f"{a['bitdepth']}-bit")
    if a["samplerate"]:
        q.append(f"{a['samplerate'] / 1000:g} kHz")
    status = ('<span class="badge b-keep">Suggested keep</span>' if keep else "")
    if a["missing_tracks"] or a["missing_discs"]:
        n = len(a["missing_tracks"])
        status += f' <span class="badge b-warn">{n} track{"s" if n != 1 else ""} missing</span>'
    if gives:
        status += f' <span class="badge b-keep">Has {gives} track{"s" if gives > 1 else ""} green is missing</span>'
    if a["absent"]:
        status += f' <span class="badge b-bad">{a["absent"]} files gone</span>'
    tracks = f"{a['tracks']}" + (f" of {a['expected']}" if a["expected"] else "")
    if shared_dir:
        action = btn("forget_album", "Remove beets entry only", "danger",
                     "This copy shares a folder with the one you're keeping. Remove only its beets entry?", id=a["id"])
    else:
        action = btn("trash_album", "Trash this copy", "danger",
                     f"Move '{a['folder']}' to trash and remove it from beets?", id=a["id"])
    added = time.strftime("%Y-%m-%d", time.localtime(a["added"])) if a["added"] else "?"
    return f"""<div class="card{' keep' if keep else ''}"><div class="ctop"><img loading="lazy" src="{BASE}/cover/{a['id']}" alt="">
<div><div>{status}</div><div class="folder"><a href="{BASE}/album/{a['id']}" style="color:var(--text)"><b>{esc(a['folder'])}</b></a></div></div></div>
<div class="kv"><span>Tracks</span><span>{tracks}</span><span>Quality</span><span>{esc(' · '.join(q) or '?')}</span>
<span>Size</span><span>{human(a['size'])}</span><span>Release</span><span>{esc(' · '.join(str(x) for x in (a['year'], a['country'], a['label'], a['catalognum']) if x) or '?')}</span>
<span>Added</span><span>{added}</span><span>beets ID</span><span>{a['id']}</span></div>
<div class="row">{action if not keep else ''}</div></div>"""


def view_overview(r):
    s = r["stats"]
    tiles = [
        ("/dupes", "Duplicate albums", len(r["dupes"]), "bad", "groups to review"),
        ("/incomplete", "Incomplete", len(r["incomplete"]), "warn", "albums missing tracks"),
        ("/missing", "Missing files", len(r["missing"]), "bad", "beets entries with no file"),
        ("/broken", "Broken files", len(r["broken"]), "bad", "empty or tiny audio files"),
        ("/tracks", "Dup tracks", len(r["track_dupes"]), "warn", "same recording twice"),
        ("/orphans", "Not in beets", orphan_count(r), "warn", "untracked or leftover folders"),
        ("/navidrome", "Navidrome ghosts", len(_nd["missing"] or []), "warn", "greyed-out missing entries"),
        ("/backlog", "Backlog", backlog_count(r), "warn", "albums to fix"),
        ("/broken", "Damaged audio", len(bad_files(r)), "bad", "skips or cut-offs to check"),
    ]
    tile_html = "".join(
        f'<a class="tile {cls if n else "ok"}" href="{BASE}{href}"><div class="lbl">{lbl}</div>'
        f'<div class="big">{n}</div><div class="hint">{hint}</div></a>' for href, lbl, n, cls, hint in tiles)
    lib_tiles = "".join(
        f'<div class="tile"><div class="lbl">{lbl}</div><div class="big">{val}</div></div>' for lbl, val in [
            ("Albums", s["albums"]), ("Tracks", s["tracks"]), ("Album artists", s["artists"]),
            ("Library size", human(s["size"])), ("Hours", f"{s['hours']:.0f}"), ("In trash", human(s["trash"]))])
    issues = bars([(lbl, n) for _, lbl, n, _, _ in tiles],
                  ["#ff6b6b", "#f5b84b", "#ff6b6b", "#ff6b6b", "#f5b84b", "#a98bff", "#5aa9ff", "#f5b84b", "#ff6b6b"])
    qual = bars(list(s["quality"].items()), ["#a98bff", "#3ecf8e", "#f5b84b"])
    return f"""<h2>Health</h2><p class="sub">Tap any tile to fix what it found.</p>{health_line()}<div class="tiles" style="margin-top:12px">{tile_html}</div>
<div class="grid2" style="margin-top:12px"><div class="panel"><h2 style="margin-top:0">Issues by type</h2>{issues}</div>
<div class="panel"><h2 style="margin-top:0">Track quality</h2>{qual}</div></div>
<h2>Library</h2><div class="tiles">{lib_tiles}</div>"""


def merge_btn(g):
    n = len(g.get("fill") or [])
    if n:
        return btn("apply_group", f"Merge {n} missing track{'s' if n > 1 else ''} into green, trash the rest", "go",
                   f"Move {n} track{'s' if n > 1 else ''} the green copy is missing into it, then trash what's left of the other copies?",
                   key=g["key"])
    return btn("apply_group", "Keep suggested, trash others", "go", "Trash every copy except the green one?", key=g["key"])


def view_dupes(r):
    if not r["dupes"]:
        return '<h2>Duplicate albums</h2><div class="empty">No duplicate albums. 🎉</div>'
    safe = sum(1 for g in r["dupes"] if not g.get("lost"))
    out = [f"""<h2>Duplicate albums</h2><p class="sub">Green = the copy I'd keep (has the other copy's songs → complete →
most tracks → best quality → no bracket suffix in the folder name → biggest; for different editions, most songs, then
quality). Trashing removes it from beets and moves the files to trash.</p>
<div class="row" style="margin-bottom:14px">{btn('apply_all', f"Apply all {safe} safe suggestions", 'go',
        f"Keep the suggested copy in {safe} groups and trash the rest? Groups where the other copy has songs the green one doesn't are left for you.")
        if safe else ''}</div>"""]
    for g in r["dupes"]:
        keep = r["albums"][g["keep"]]
        if g.get("lost"):
            names = ", ".join(g["lost"][:6]) + (f" and {len(g['lost']) - 6} more" if len(g["lost"]) > 6 else "")
            out.append(f"""<div class="msg" style="margin-top:14px">{esc(keep['albumartist'])} — {esc(keep['album'])}:
the other copy has {len(g['lost'])} song{'s' if len(g['lost']) != 1 else ''} the green one doesn't ({esc(names)}). These are
probably different editions; keeping all is usually right.</div>""")
        fill = set(g.get("fill") or [])
        gives = defaultdict(int)
        for iid in fill:
            gives[r["items"][iid]["album_id"]] += 1
        cards = "".join(album_card(a, a["id"] == g["keep"], bool(set(a["dirs"]) & set(keep["dirs"])), gives.get(a["id"], 0))
                        for a in g["albums"])
        out.append(f"""<div class="group"><div class="ghead"><div><div class="t">{esc(keep['albumartist'])} — {esc(keep['album'])}</div>
<div class="why">{esc(' · '.join(g['why']))}</div></div><div class="row">
{merge_btn(g)}
{btn('ignore', 'They’re different — keep all', '', key=g['key'])}</div></div><div class="cards">{cards}</div></div>""")
    return "".join(out)


def view_tracks(r):
    if not r["track_dupes"]:
        return '<h2>Duplicate tracks</h2><div class="empty">No duplicate tracks.</div>'
    out = ['<h2>Duplicate tracks</h2><p class="sub">The same MusicBrainz recording in more than one album '
           '(often a single plus its album), or two beets entries pointing at one file.</p>']
    for g in r["track_dupes"]:
        rows = []
        for n, i in enumerate(g["items"]):
            a = r["albums"].get(i["album_id"])
            if g["same_file"]:
                act = btn("forget_item", "Remove extra entry", "danger", "Remove this duplicate beets entry? The file stays.",
                          id=i["id"]) if n else '<span class="badge b-keep">Keep</span>'
            else:
                act = btn("trash_item", "Trash", "danger", "Trash this track?", id=i["id"])
            rows.append(f"<tr><td>{esc(i['title'])}</td><td>{esc(a['album'] if a else '(single)')}</td>"
                        f"<td>{human(i['size'])}</td><td class='path'>{esc(rel(i['path']))}</td><td>{act}</td></tr>")
        label = "Same file, two beets entries" if g["same_file"] else esc(g["items"][0]["artist"])
        out.append(f"""<div class="group"><div class="ghead"><div class="t">{label} — {esc(g['items'][0]['title'])}</div>
{btn('ignore', 'Keep all', '', key=g['key'])}</div><table><tr><th>Title</th><th>Album</th><th>Size</th><th>Path</th><th></th></tr>
{''.join(rows)}</table></div>""")
    return "".join(out)


def view_incomplete(r):
    if not r["incomplete"]:
        return '<h2>Incomplete albums</h2><div class="empty">Every album has all its tracks.</div>'
    rows = []
    by_album = defaultdict(list)
    for i in r["items"].values():
        by_album[i["album_id"]].append(i)
    pending = 0
    for a in r["incomplete"]:
        release = mb_release(a["mb_albumid"], fetch=False) if a["mb_albumid"] else None
        if release:
            tl, _ = tracklist(by_album[a["id"]], release)
            gone = [t for t in tl if not t["item"]]
            miss = "<br>".join(f"<span style='color:var(--warn)'>{esc(trackno(t))}</span> {esc(t['title'])}" for t in gone[:8])
            if len(gone) > 8:
                miss += f"<br><span style='color:var(--dim)'>+{len(gone) - 8} more</span>"
            have = f"{len(tl) - len(gone)} of {len(tl)}"
        else:
            if a["mb_albumid"] and a["mb_albumid"] not in _mb["errors"]:
                pending += 1
                note = "<br><span style='color:var(--dim)'>looking up names…</span>"
            elif a["mb_albumid"]:
                note = "<br><span style='color:var(--dim)'>lookup failed — open the album to retry</span>"
            else:
                note = "<br><span style='color:var(--dim)'>no MusicBrainz ID, numbers only</span>"
            miss = "#" + esc(", ".join(a["missing_tracks"][:20])) + ("…" if len(a["missing_tracks"]) > 20 else "")
            if a["missing_discs"]:
                miss += f" (+{a['missing_discs']} whole disc{'s' if a['missing_discs'] > 1 else ''})"
            miss += note
            have = f"{a['tracks']} of {a['expected']}"
        rows.append(f"""<tr><td><a href="{BASE}/album/{a['id']}"><img src="{BASE}/cover/{a['id']}" loading="lazy" style="width:44px;height:44px;border-radius:5px;object-fit:cover"></a></td>
<td><a href="{BASE}/album/{a['id']}" style="color:var(--text)"><b>{esc(a['albumartist'])}</b><br>{esc(a['album'])}</a></td><td>{have}</td><td>{miss}</td>
<td class="path">{esc(rel(a['dirs'][0]) if a['dirs'] else '')}</td><td><div class="row">
{btn('trash_album', 'Trash album', 'danger', 'Trash this incomplete album so you can re-download it?', id=a['id'])}
{btn('ignore', 'It’s fine', '', key='inc:%d' % a['id'])}</div></td></tr>""")
    waiting = (f'<div class="msg">Looking up {pending} tracklist{"s" if pending > 1 else ""} on MusicBrainz '
               f'(about 1 per second) — <a href="{BASE}/incomplete">refresh</a> in a moment.</div>') if pending else ""
    return f"""<h2>Incomplete albums</h2><p class="sub">Missing track names come from the album's MusicBrainz release
(looked up once, then saved). Tap an album for the full tracklist, what you have, and search text for slskd.</p>{waiting}
<div class="panel"><table><tr><th></th><th>Album</th><th>Have</th><th>Missing</th><th>Folder</th><th></th></tr>{''.join(rows)}</table></div>"""


def trackno(t):
    return f"{t['disc']}-{t['number'] or t['pos']}" if t["multi"] else str(t["number"] or t["pos"])


def mmss(ms):
    return f"{int(ms // 60000)}:{int(ms / 1000 % 60):02d}" if ms else ""


def view_album(r, aid):
    a = r["albums"].get(aid)
    if not a:
        return '<h2>Album</h2><div class="empty">That album is no longer in beets.</div>'
    its = [i for i in r["items"].values() if i["album_id"] == aid]
    found = findings_for(aid)
    release = mb_release(a["mb_albumid"]) if a["mb_albumid"] else None
    q = " · ".join(x for x in ("/".join(a["formats"]), f"{a['bitdepth']}-bit" if a["bitdepth"] else "",
                                f"{a['samplerate'] / 1000:g} kHz" if a["samplerate"] else "") if x)
    meta = " · ".join(str(x) for x in (a["year"], a["country"], a["label"], a["catalognum"]) if x)
    if release:
        rows_, extras = tracklist(its, release)
        missing = [t for t in rows_ if not t["item"]]
        trs = []
        for t in rows_:
            it = t["item"]
            if it:
                status = '<span class="badge b-keep">Have</span>'
                detail = f"<td class='path'>{esc(os.path.basename(it['path']))} · {human(max(it['size'], 0))}</td>"
            else:
                search = f"{t['artist'] or a['albumartist']} {t['title']}"
                status = '<span class="badge b-bad">Missing</span>'
                detail = (f"<td><div class='row'><code style='font-size:12px'>{esc(search)}</code>"
                          f"<button type='button' onclick=\"navigator.clipboard.writeText(this.dataset.q);this.textContent='Copied'\" "
                          f"data-q='{esc(search)}'>Copy for slskd</button></div></td>")
            artist = f"<br><span style='color:var(--dim);font-size:12px'>{esc(t['artist'])}</span>" if t["artist"] and t["artist"] != release["artist"] else ""
            if it and norm(it["title"]) != norm(t["title"]):
                artist += f"<br><span style='color:var(--warn);font-size:12px'>Your tag: {esc(it['title'])}</span>"
            if it and (it["track"] not in (t["pos"], t["abs"]) or (t["multi"] and it["disc"] != t["disc"])):
                mine = f"{it['disc']}-{it['track']}" if t["multi"] else str(it["track"])
                artist += f"<br><span style='color:var(--warn);font-size:12px'>Your number: {esc(mine)}</span>"
            st = file_state(it["path"]) if it else None
            sick = bool(st and st[3] in ("bad", "short") and fine_key(it["path"], st) not in load_ignore())
            if sick:
                status = ('<span class="badge b-bad">Skips</span>' if st[3] == "bad" else '<span class="badge b-warn">Short</span>')
            trs.append(f"<tr{' style=opacity:.55' if it and not sick else ''}><td>{esc(trackno(t))}</td><td>{esc(t['title'])}{artist}</td>"
                       f"<td>{mmss(t['length'])}</td><td>{status}</td>{detail}</tr>")
        extra_html = ""
        if extras:
            extra_html = ("<h2>Files not on this release</h2><p class='sub'>You have these, but they don't match a track on the "
                          "MusicBrainz release beets matched — often a bonus track from a different edition.</p><div class='panel'><table>"
                          + "".join(f"<tr><td>{esc(i['track'])}</td><td>{esc(i['title'])}</td><td class='path'>{esc(os.path.basename(i['path']))}</td></tr>" for i in extras)
                          + "</table></div>")
        whole = f"{a['albumartist']} {a['album']}"
        table = f"""<div class="row" style="margin:6px 0 12px"><code style="font-size:12px">{esc(whole)}</code>
<button type="button" onclick="navigator.clipboard.writeText(this.dataset.q);this.textContent='Copied'" data-q="{esc(whole)}">Copy album search</button>
{btn('mb_refresh', 'Refresh from MusicBrainz', '', id=aid)}</div>
<div class="panel"><table><tr><th>#</th><th>Title</th><th>Length</th><th>Status</th><th></th></tr>{''.join(trs)}</table></div>{extra_html}
<p class="sub" style="margin-top:10px">Tracklist: MusicBrainz release “{esc(release['title'])}” ({esc(' · '.join(x for x in (release.get('date'), release.get('country')) if x))}), saved {esc(release['fetched'])}.</p>"""
        tiles = [("Have", len(rows_) - len(missing), "ok"), ("Missing", len(missing), "bad" if missing else "ok"),
                 ("On release", len(rows_), ""), ("Size", human(a["size"]), "")]
    else:
        why = ("This album has no MusicBrainz ID, so only track numbers are known." if not a["mb_albumid"]
               else f"Couldn't reach MusicBrainz: {esc(_mb['errors'].get(a['mb_albumid'], 'unknown error'))}")
        nums = ", ".join(a["missing_tracks"]) or "none"
        table = f"""<div class="msg">{why}</div><div class="panel"><div class="kv"><span>Missing track numbers</span><span>{esc(nums)}</span>
<span>Missing discs</span><span>{a['missing_discs']}</span></div></div>
<div class="row" style="margin-top:10px">{btn('mb_refresh', 'Try MusicBrainz again', '', id=aid) if a['mb_albumid'] else ''}</div>"""
        tiles = [("Have", a["tracks"], ""), ("Expected", a["expected"] or "?", ""),
                 ("Missing", len(a["missing_tracks"]), "bad" if a["missing_tracks"] else "ok"), ("Size", human(a["size"]), "")]
    tile_html = "".join(f'<div class="tile {c}"><div class="lbl">{l}</div><div class="big">{v}</div></div>' for l, v, c in tiles)
    return f"""<div class="ctop" style="margin-top:20px;gap:18px"><img src="{BASE}/cover/{aid}" style="width:150px;height:150px;border-radius:10px;object-fit:cover;background:#0a0c10">
<div><h2 style="margin:0">{esc(a['album'])}</h2><div style="font-size:18px">{esc(a['albumartist'])}</div>
<div class="sub" style="margin:6px 0">{esc(meta)}{' · ' if meta and q else ''}{esc(q)}</div>
<div class="path" style="color:var(--dim);font-size:12px">{esc(rel(a['dirs'][0]) if a['dirs'] else '')} · beets ID {aid}</div>
<div class="row" style="margin-top:10px">{btn('trash_album', 'Trash album', 'danger', 'Move this album to trash and remove it from beets?', id=aid)}
{btn('ignore', 'Mark complete enough', '', key='inc:%d' % aid) if a['missing_tracks'] or a['missing_discs'] else ''}</div></div></div>
{report_strip(a, found)}<div class="tiles" style="margin-top:16px">{tile_html}</div>{problem_files(r, a)}{fix_panels(r, a, found)}
<h2>Tracklist</h2>{table}"""


def item_table(items, r, action):
    rows = []
    for i in items:
        a = r["albums"].get(i["album_id"])
        rows.append(f"<tr><td><b>{esc(i['artist'])}</b><br>{esc(i['title'])}</td><td>{esc(a['album'] if a else '')}</td>"
                    f"<td>{human(max(i['size'], 0)) if i['exists'] else '—'}</td><td class='path'>{esc(rel(i['path']))}</td>"
                    f"<td>{action(i)}</td></tr>")
    return f"<div class='panel'><table class='items'><tr><th>Track</th><th>Album</th><th>Size</th><th class='path'>Path</th><th></th></tr>{''.join(rows)}</table></div>"


def view_missing(r):
    if not r["missing"]:
        return '<h2>Missing files</h2><div class="empty">Every beets entry has its file.</div>'
    return (f"""<h2>Missing files</h2><p class="sub">beets thinks these exist, but the file is gone (deleted or moved outside beets).
Removing the entry only touches the beets database.</p><div class="row" style="margin-bottom:12px">
{btn('forget_missing', f"Remove all {len(r['missing'])} dead entries", 'go', 'Remove every beets entry whose file is gone?')}</div>"""
            + item_table(r["missing"], r, lambda i: btn("forget_item", "Remove entry", "danger", "", id=i["id"])))


def bad_files(r):
    files = health()["files"]
    ignore = load_ignore()
    out = []
    for i in r["items"].values():
        st = files.get(rel(i["path"])) if i["exists"] else None
        if st and st[3] in ("bad", "short") and fine_key(i["path"], st) not in ignore:
            out.append(dict(i, problem=st[3], detail=st[4]))
    return sorted(out, key=lambda i: ((i["artist"] or "").casefold(), i["album_id"] or 0, i["disc"], i["track"]))


def problem_group(i):
    """A short name for the kind of problem, so files with the same one can be cleared together."""
    if i["problem"] == "short":
        return "Shorter than their tags say"
    d = i["detail"]
    kind = d.split(" ", 1)[0] if d else "Damaged"
    kind = {"Skips": "Skips mid-song", "Cut": "Cut off early", "Cuts": "Cuts out at the end", "No": "No audio",
            "Took": "Takes too long to read"}.get(kind, "Damaged")
    m = re.search(r"\(([^)]*)\)\s*$", d or "")
    err = re.sub(r"[\d:]+", "", m.group(1)).split(",")[0].strip() if m else ""
    return f"{kind} ({err})" if err else kind


def view_broken(r):
    out = []
    bad = bad_files(r)
    out.append('<h2>Damaged audio</h2><p class="sub">The nightly check decodes every file and lists any audio that\'s missing: '
               'a skip mid-song, a file cut off early, or one shorter than its tags say. Listen first. If it sounds fine, '
               'mark it fine; if not, re-download it and trash the bad copy.</p>' + health_line(compact=True))
    if bad:
        groups = defaultdict(list)
        for i in bad:
            groups[problem_group(i)].append(i)
        for name, items in sorted(groups.items(), key=lambda g: -len(g[1])):
            def act(i):
                search = f"{i['artist']} {i['title']}"
                return (f"<div class='why'>{esc(i['detail'])}</div><div class='row' style='margin-top:4px'>"
                        + btn("file_ok", "It's fine", "go", ids=i["id"])
                        + f"<button type='button' onclick=\"navigator.clipboard.writeText(this.dataset.q);this.textContent='Copied'\" data-q='{esc(search)}'>Copy for slskd</button>"
                        f"<a class='btnlink' href='{BASE}/album/{i['album_id']}'>Album</a>"
                        + btn("trash_item", "Trash", "danger", "Trash this file?", id=i["id"]) + "</div>")
            all_ok = (btn("file_ok", f"All {len(items)} are fine", "", f"Mark all {len(items)} files in this group as fine?",
                          ids=",".join(str(i["id"]) for i in items)) if len(items) > 1 else "")
            out.append(f"<div class='group'><div class='ghead'><div class='t'>{esc(name)} <span class='cnt'>{len(items)}</span></div>"
                       f"{all_ok}</div>{item_table(items, r, act)}</div>")
    else:
        out.append('<div class="empty" style="margin-top:10px">No damaged audio in the files checked so far.</div>')
    out.append('<h2>Empty files</h2>')
    if not r["broken"]:
        out.append('<div class="empty">No empty or truncated audio files.</div>')
    else:
        out.append('<p class="sub">Audio files under 1 KB — failed downloads or copies.</p>'
                   + item_table(r["broken"], r, lambda i: btn("trash_item", "Trash", "danger", "Trash this broken file?", id=i["id"])))
    return "".join(out)


def view_orphans(r):
    out = ['<h2>Not in beets</h2><p class="sub">Things on disk inside the library that beets doesn\'t know about. '
           'To keep an album, move it to your beets inbox and import it; otherwise trash it.</p>']
    sections = [
        ("Untracked album folders", r["orphans"], lambda o: f"{o['files']} audio files · {human(o['size'])}"),
        ("Stray audio files in tracked folders", r["stray"], lambda o: human(o["size"])),
        ("Leftover folders (no audio)", r["leftovers"], lambda o: esc(", ".join(o["files"][:6]) or "empty")),
    ]
    for title, rows, desc in sections:
        if not rows:
            continue
        extra = ""
        if rows is r["leftovers"]:
            extra = btn("trash_leftovers", f"Trash all {len(rows)} leftover folders", "go",
                        "Move every leftover folder to trash?")
        trs = "".join(
            f"<tr><td class='path' style='color:var(--text)'>{esc(rel(o['path']))}</td><td>{desc(o)}</td><td><div class='row'>"
            f"{btn('trash_path', 'Trash', 'danger', 'Move this to trash?', path=o['path'])}"
            f"{btn('ignore', 'Leave it', '', key=('file:' if rows is r['stray'] else 'dir:') + o['path'])}</div></td></tr>"
            for o in rows)
        out.append(f"<div class='group'><div class='ghead'><div class='t'>{title}</div>{extra}</div>"
                   f"<table><tr><th>Path</th><th>Contents</th><th></th></tr>{trs}</table></div>")
    if len(out) == 1:
        out.append('<div class="empty">Everything on disk is tracked by beets.</div>')
    return "".join(out)


def view_trash(r):
    batches = []
    if os.path.isdir(TRASH):
        for e in sorted(os.listdir(TRASH), reverse=True):
            full = os.path.join(TRASH, e)
            if os.path.isdir(full):
                batches.append((e, dir_size(full)))
    rows = "".join(f"<tr><td>{esc(n)}</td><td>{human(s)}</td></tr>" for n, s in batches)
    body = (f"<div class='panel'><table><tr><th>Batch</th><th>Size</th></tr>{rows}</table></div>"
            if batches else '<div class="empty">Trash is empty.</div>')
    return f"""<h2>Trash</h2><p class="sub">Everything Library Doctor removed, kept at <code>{esc(TRASH)}</code>
(hidden from Navidrome). To restore an album, move its folder into your beets inbox and import it again.</p>
<div class="row" style="margin-bottom:12px">{btn('empty_trash', 'Empty trash permanently', 'danger',
        'Permanently delete everything in the trash? This cannot be undone (except from a ZFS snapshot).') if batches else ''}
{btn('unignore_all', 'Reset all “keep” decisions', '', 'Show everything you marked as fine again?')}</div>{body}"""


def view_navidrome(r):
    pending = nd_pending()
    head = f"""<h2>Navidrome</h2><p class="sub">When files disappear, Navidrome keeps them as greyed-out “missing” albums and tracks
(so play counts survive if they come back). Library Doctor clears the ones it removed automatically: it runs a quick
Navidrome scan after each cleanup, then deletes just those entries. Everything else missing is listed here for you to decide.</p>
<div class="tiles"><div class="tile"><div class="lbl">Status</div><div class="hint" style="font-size:14px;color:var(--text);margin-top:6px">
{esc(_nd['status'])}{' (working…)' if _nd['busy'] else ''}</div><div class="hint">Last check: {esc(_nd['last'] or 'never')}</div></div>
<div class="tile {'warn' if _nd['missing'] else 'ok'}"><div class="lbl">Missing in Navidrome</div><div class="big">{len(_nd['missing'] or [])}</div></div>
<div class="tile"><div class="lbl">Waiting to clear</div><div class="big">{len(pending)}</div><div class="hint">files Doctor removed</div></div></div>
<div class="row" style="margin:12px 0">{btn('nd_sync', 'Check Navidrome now', 'go')}"""
    miss = _nd["missing"] or []
    if not nd_on():
        return head + "</div>" + """<div class="msg">Not connected yet. Add your Navidrome admin login to the doctor service as
<code>ND_USER</code> and <code>ND_PASS</code>, then restart it.</div>"""
    if miss:
        head += btn("nd_remove_all", f"Remove all {len(miss)} from Navidrome", "danger",
                    "Remove every missing entry from Navidrome? Their play counts and ratings go with them.")
    head += "</div>"
    if not miss:
        return head + '<div class="empty">No missing entries in Navidrome.</div>'
    rows = "".join(
        f"<tr><td><b>{esc(m.get('artist') or m.get('albumArtist'))}</b><br>{esc(m.get('title'))}</td><td>{esc(m.get('album'))}</td>"
        f"<td class='path'>{esc(m.get('path'))}</td><td>{esc((m.get('updatedAt') or '')[:10])}</td>"
        f"<td>{btn('nd_remove', 'Remove', 'danger', 'Remove this missing entry from Navidrome?', id=m['id'])}</td></tr>"
        for m in miss)
    return head + (f"<div class='panel'><table><tr><th>Track</th><th>Album</th><th>Path</th><th>Missing since</th><th></th></tr>"
                   f"{rows}</table></div>")


# ---------------------------------------------------------------- backlog, report and fix pages

def when(ts):
    if not ts:
        return "never"
    t = time.localtime(ts)
    today = time.localtime()
    if t.tm_yday == today.tm_yday and t.tm_year == today.tm_year:
        return "today " + time.strftime("%H:%M", t)
    return time.strftime("%b %d, %H:%M", t)


def health_line(compact=False):
    run = health()["run"]
    if _health["running"]:
        status = f"<b>Checking now:</b> {esc(_health['progress'] or 'starting')}…"
        button = ""
    else:
        if run.get("finished"):
            bits = [f"Last check {esc(when(run['finished']))}"]
            if run.get("files"):
                bits.append(f"{run['files']:,} files")
            if run.get("checked"):
                bits.append(f"{run['checked']:,} played through")
            if run.get("took"):
                bits.append(f"took {clock(run['took'])}")
            status = " · ".join(bits)
        else:
            status = "The first check hasn't run yet. It plays every file through once, then only new or changed files."
        status += f" · next at {esc(CHECK_AT)} {esc(time.strftime('%Z'))}"
        button = btn("health_run", "Run check now", "go")
    notes = []
    if not FFMPEG:
        notes.append("ffmpeg isn't installed here, so files can't be played through.")
    if run.get("nd"):
        notes.append(f"Navidrome: {esc(run['nd'])}.")
    if run.get("error"):
        notes.append(f"Last check stopped: {esc(run['error'])}")
    extra = "".join(f"<div class='why'>{n}</div>" for n in notes)
    if compact:
        return f"<div class='hl'><div>{status}{extra}</div>{button}</div>"
    return f"<div class='panel hl'><div><div class='lbl'>Nightly check</div>{status}{extra}</div>{button}</div>"


def chips(labels, cls="b-warn"):
    return "".join(f'<span class="badge {cls}">{esc(x)}</span>' for x in dict.fromkeys(labels))


def issue_card(r, aid, reported=None, found=(), actions=""):
    a = r["albums"].get(aid)
    title = a["album"] if a else (reported or {}).get("album", "Album")
    artist = a["albumartist"] if a else (reported or {}).get("artist", "")
    labels = [KIND_LABEL.get(k, k) for k in (reported or {}).get("kinds", [])]
    note = (reported or {}).get("note") or ""
    lines = "".join(f"<li>{esc(f[1])}</li>" for f in found)
    meta = []
    if reported:
        meta.append(f"Reported {esc(when(reported['created']))}" + (" from Atlas" if reported.get("from") == "atlas" else ""))
    if not a:
        meta.append("no longer in beets")
    link = f'{BASE}/album/{aid}' if a else ""
    head = (f'<a href="{link}" class="ic-t">{esc(title)}</a>' if link else f'<span class="ic-t">{esc(title)}</span>')
    img = (f'<a href="{link}"><img loading="lazy" src="{BASE}/cover/{aid}" alt=""></a>' if a else '<img alt="">')
    return f"""<div class="ic">{img}<div class="ic-b">{head}<div class="ic-a">{esc(artist)}</div>
<div class="row" style="margin:6px 0">{chips(labels)}{chips([HEALTH_KINDS.get(f[0], f[0]) for f in found], 'b-bad')}</div>
{f'<div class="note">{esc(note)}</div>' if note else ''}{f'<ul class="found">{lines}</ul>' if lines else ''}
<div class="why">{' · '.join(meta)}</div><div class="row" style="margin-top:8px">{actions}</div></div></div>"""


def view_backlog(r):
    open_, flagged, fixed = backlog_lists(r)
    ignore = load_ignore()
    out = [f"""<h2>Backlog</h2><p class="sub">Albums you've reported, plus anything the nightly check found.
Open one to see what's wrong and fix it.</p>{health_line()}
<div class="row" style="margin:14px 0"><a class="btnlink" href="{BASE}/report">Report an album</a></div>"""]
    out.append(f"<h2>You reported <span class='cnt'>{len(open_)}</span></h2>")
    if open_:
        cards = []
        for e in open_:
            acts = (f'<a class="btnlink" href="{BASE}/album/{e["aid"]}">Fix it</a>' if e["aid"] in r["albums"] else "")
            acts += btn("report_fixed", "Mark fixed", "go", id=e["id"])
            if e["aid"] in r["albums"]:
                acts += want_btn("Get a clean copy", on_wishlist(aid=e["aid"]), aid=e["aid"])
            acts += btn("report_delete", "Remove", "", "Remove this report? It won't go to your fixed list.", id=e["id"])
            cards.append(issue_card(r, e["aid"], e, findings_for(e["aid"], ignore), acts))
        out.append(f"<div class='ics'>{''.join(cards)}</div>")
    else:
        out.append('<div class="empty">Nothing reported. Use “Report a problem” on an album in Atlas, or Report an album above.</div>')
    out.append(f"<h2>Found by the nightly check <span class='cnt'>{len(flagged)}</span></h2>")
    if flagged:
        cards = []
        for aid, fs in flagged:
            acts = f'<a class="btnlink" href="{BASE}/album/{aid}">Fix it</a>'
            acts += f'<a class="btnlink" href="{BASE}/report?album={aid}">Add to backlog</a>'
            acts += want_btn("Get a clean copy", on_wishlist(aid=aid), aid=aid)
            acts += btn("album_fine", "It's fine", "", "Stop flagging this album? A clean copy on the wishlist comes off it too.",
                        aid=aid)
            cards.append(issue_card(r, aid, None, fs, acts))
        out.append(f"<div class='ics'>{''.join(cards)}</div>")
    elif health()["run"].get("finished"):
        out.append('<div class="empty">The last check found nothing wrong.</div>')
    else:
        out.append('<div class="empty">Waiting for the first check.</div>')
    if fixed:
        rows = "".join(f"<tr><td><b>{esc(e['artist'])}</b><br>{esc(e['album'])}</td>"
                       f"<td>{esc(', '.join(KIND_LABEL.get(k, k) for k in e['kinds']))}</td>"
                       f"<td>{esc(when(e.get('fixed')))}{' (marked fine)' if e.get('fine') else ''}</td>"
                       f"<td>{btn('report_reopen', 'Reopen', '', id=e['id'])}</td></tr>" for e in fixed)
        out.append(f"<h2>Fixed</h2><div class='panel'><table><tr><th>Album</th><th>Problem</th><th>Fixed</th><th></th></tr>{rows}</table></div>")
    return "".join(out)


def album_facts(a):
    q = " · ".join(x for x in ("/".join(a["formats"]), f"{a['bitdepth']}-bit" if a["bitdepth"] else "",
                                f"{a['samplerate'] / 1000:g} kHz" if a["samplerate"] else "") if x)
    meta = " · ".join(str(x) for x in (a["year"], a["country"], a["label"], a["catalognum"]) if x)
    return meta, q


def view_report(r, q):
    aid = int((q.get("album") or ["0"])[0] or 0) if (q.get("album") or [""])[0].isdigit() else 0
    if aid:
        return view_report_album(r, aid, (q.get("from") or [""])[0])
    term = (q.get("q") or [""])[0].strip()
    albums = list(r["albums"].values())
    if term:
        words = norm(term).split()
        hits = [a for a in albums if all(w in norm(f"{a['albumartist']} {a['album']} {a['year'] or ''}") for w in words)]
        hits.sort(key=lambda a: ((a["albumartist"] or "").casefold(), a["year"] or 0))
        title = f"{len(hits)} match{'es' if len(hits) != 1 else ''}"
    else:
        hits = sorted(albums, key=lambda a: -(a["added"] or 0))[:24]
        title = "Recently added"
    rows = "".join(f"""<a class="pick" href="{BASE}/report?album={a['id']}"><img loading="lazy" src="{BASE}/cover/{a['id']}" alt="">
<span><b>{esc(a['album'])}</b><br><span class="why">{esc(a['albumartist'])}{' · ' + str(a['year']) if a['year'] else ''}</span></span></a>"""
                   for a in hits[:60])
    return f"""<h2>Report an album</h2><p class="sub">Find the album that's giving you trouble.</p>
<form method="get" action="{BASE}/report" class="search"><input name="q" value="{esc(term)}" placeholder="Artist or album" autofocus>
<button>Search</button></form><h2 style="font-size:18px">{title}</h2><div class="picks">{rows or '<div class="empty">No albums match.</div>'}</div>"""


def view_report_album(r, aid, source=""):
    a = r["albums"].get(aid)
    if not a:
        return '<h2>Report a problem</h2><div class="empty">That album isn\'t in beets.</div>'
    release = mb_release(a["mb_albumid"]) if a["mb_albumid"] else None
    meta, qual = album_facts(a)
    e = backlog_entry(aid)
    found = findings_for(aid)
    checked = set(e["kinds"]) if e else {FINDING_TO_KIND[f[0]] for f in found if f[0] in FINDING_TO_KIND}
    if not e and (a["missing_tracks"] or a["missing_discs"]):
        checked.add("missing")
    have = f"{a['tracks']}" + (f" of {a['expected']}" if a["expected"] else "")
    rel_line = ""
    if release:
        n = sum(len(m["tracks"]) for m in release["media"])
        rel_line = (f"<span>MusicBrainz</span><span>{esc(release['title'])} · "
                    f"{esc(' · '.join(x for x in (release.get('date'), release.get('country')) if x))} · {n} tracks</span>")
    elif a["mb_albumid"]:
        rel_line = "<span>MusicBrainz</span><span>couldn't reach MusicBrainz just now</span>"
    else:
        rel_line = "<span>MusicBrainz</span><span>not matched</span>"
    boxes = "".join(f"""<label class="kind"><input type="checkbox" name="kind" value="{k}"{' checked' if k in checked else ''}>
<span>{esc(lbl)}</span></label>""" for k, lbl in REPORT_KINDS)
    found_html = ("<ul class='found'>" + "".join(f"<li>{esc(f[1])}</li>" for f in found) + "</ul>") if found else ""
    pre = ("Ticked boxes come from the nightly check" + (" and the missing tracks" if "missing" in checked else "") + "."
           ) if checked and not e else ""
    return f"""<h2>Report a problem</h2>
<div class="rep panel"><img src="{BASE}/cover/{aid}" alt="" class="rep-c">
<div class="rep-b"><div class="ic-t" style="font-size:22px">{esc(a['album'])}</div><div class="ic-a" style="font-size:16px">{esc(a['albumartist'])}</div>
<div class="kv" style="margin-top:10px"><span>Release</span><span>{esc(meta or '?')}</span><span>Quality</span><span>{esc(qual or '?')}</span>
<span>Tracks</span><span>{have}</span>{rel_line}<span>Folder</span><span class="path">{esc(rel(a['dirs'][0]) if a['dirs'] else '')}</span>
<span>beets ID</span><span>{aid}</span></div>{found_html}</div>
<figure class="rep-caa"><img src="{BASE}/caa/{aid}" alt=""><figcaption>Cover Art Archive</figcaption></figure></div>
<form method="post" action="{BASE}/action" class="panel" style="margin-top:12px">
<input type="hidden" name="token" value="{TOKEN}"><input type="hidden" name="op" value="report_save">
<input type="hidden" name="aid" value="{aid}"><input type="hidden" name="from" value="{esc(source)}">
<div class="lbl">What's wrong?</div><div class="kinds">{boxes}</div>{f'<div class="why">{pre}</div>' if pre else ''}
<textarea name="note" rows="3" placeholder="Anything else, e.g. track 4 skips at 2:10">{esc(e['note'] if e else '')}</textarea>
<div class="row" style="margin-top:10px"><button class="go">{'Update report' if e else 'Add to backlog'}</button>
<a class="btnlink" href="{BASE}/album/{aid}">Open fix page</a></div></form>"""


def preview_box(aid, cmd):
    pv = _previews.get((aid, cmd))
    if not pv:
        return ""
    label = "Result" if pv["applied"] else "Preview"
    apply = ""
    if not pv["applied"] and pv["rc"] == 0 and pv["changes"]:
        apply = btn("beets_apply", "Apply these changes", "go", "Let beets change these tags and write them to the files?",
                    aid=aid, cmd=cmd)
    return (f"<div class='why' style='margin-top:8px'>{label} from {esc(pv['when'])}</div><pre>{esc(pv['out'])}</pre>"
            f"<div class='row'>{apply}</div>")


def fix_panels(r, a, found):
    aid = a["id"]
    kinds = {f[0] for f in found}
    e = backlog_entry(aid)
    want = set(e["kinds"]) if e else set()
    has = has_cover(a, [i for i in r["items"].values() if i["album_id"] == aid])
    can_caa = bool(a["mb_albumid"] or a["rg"])
    folder_covers = [c for d in a["dirs"] for c in cover_files(d)]
    animated = bool(folder_covers) and all(os.path.splitext(c)[1].lower() in (".webp", ".gif") for c in folder_covers)
    if animated:
        cover_btn = ""
        can_caa = True
    elif has:
        cover_btn = (btn("cover_replace", "Use this cover instead", "", "Replace your cover with Cover Art Archive's? "
                         "The old one goes to trash; an animated cover isn't touched.", aid=aid) if can_caa else "")
    else:
        cover_btn = btn("cover_add", "Add this cover", "go", aid=aid) if can_caa else ""
    cover_note = ("<div class='why'>This album uses your animated cover, so it's left alone here.</div>" if animated else
                  "" if can_caa else "<div class='why'>No MusicBrainz match, so there's no cover to pull.</div>")
    hot = lambda *ks: " hot" if (kinds | want) & set(ks) else ""
    return f"""<h2>Fix it</h2><div class="fixes">
<div class="panel fix{hot('cover', 'badcover')}"><div class="lbl">Cover</div>
<div class="covers"><figure><img src="{BASE}/cover/{aid}" alt=""><figcaption>{'Yours' if has else 'None'}</figcaption></figure>
<figure><img src="{BASE}/caa/{aid}" alt=""><figcaption>Cover Art Archive</figcaption></figure></div>
<div class="row">{cover_btn}</div>{cover_note}</div>
<div class="panel fix{hot('titles', 'order', 'missing')}"><div class="lbl">Tags from MusicBrainz</div>
<p class="why">beets re-reads this release from MusicBrainz and fixes titles, numbers and album info. Files stay where they are.
Preview first; nothing changes until you apply.</p>
<div class="row">{btn('beets_preview', 'Preview retag', '', aid=aid, cmd='mbsync') if a['mb_albumid'] else '<span class="why">No MusicBrainz match.</span>'}</div>
{preview_box(aid, 'mbsync')}</div>
<div class="panel fix{hot('split', 'ndorder', 'ndmissing')}"><div class="lbl">Rewrite tags from beets</div>
<p class="why">Writes beets' clean album info back into every file. This usually fixes albums Navidrome splits in two.</p>
<div class="row">{btn('beets_preview', 'Preview rewrite', '', aid=aid, cmd='write')}</div>{preview_box(aid, 'write')}</div>
<div class="panel fix"><div class="lbl">Navidrome</div><p class="why">Ask Navidrome to pick up changes now instead of waiting for its next scan.</p>
<div class="row">{btn('nd_rescan', 'Rescan Navidrome', '') if nd_on() else '<span class="why">Navidrome login isn\'t set up.</span>'}</div></div>
</div>"""


def problem_files(r, a):
    ignore = load_ignore()
    rows = []
    for i in sorted((i for i in r["items"].values() if i["album_id"] == a["id"]), key=lambda i: (i["disc"], i["track"])):
        st = file_state(i["path"])
        if not st or st[3] not in ("bad", "short") or fine_key(i["path"], st) in ignore:
            continue
        search = f"{i['artist'] or a['albumartist']} {i['title']}"
        badge = '<span class="badge b-bad">Skips or cuts out</span>' if st[3] == "bad" else '<span class="badge b-warn">Shorter than tagged</span>'
        rows.append(f"""<tr><td>{i['track'] or ''}</td><td>{esc(i['title'])}<div class="why">{esc(st[4])}</div></td><td>{badge}</td>
<td><div class="row"><button type="button" onclick="navigator.clipboard.writeText(this.dataset.q);this.textContent='Copied'" data-q="{esc(search)}">Copy for slskd</button>
{btn('file_ok', "It's fine", 'go', ids=i['id'])}{btn('trash_item', 'Trash file', 'danger', 'Move this file to trash so you can replace it?', id=i['id'])}</div></td></tr>""")
    if not rows:
        return ""
    return (f"<h2>Problem files</h2><p class='sub'>Found when the nightly check decoded each file. Listen first: mark it fine if "
            f"it sounds right, otherwise re-download it and trash the bad copy.</p><div class='panel'><table><tr><th>#</th><th>Title</th><th>Problem</th><th></th></tr>"
            f"{''.join(rows)}</table></div>")


def report_strip(a, found):
    aid = a["id"]
    e = backlog_entry(aid)
    if e:
        labels = [KIND_LABEL.get(k, k) for k in e["kinds"]]
        return f"""<div class="panel strip"><div><div class="lbl">On your backlog</div><div class="row" style="margin:6px 0">{chips(labels)}
{chips([HEALTH_KINDS.get(f[0], f[0]) for f in found], 'b-bad')}</div>{f'<div class="note">{esc(e["note"])}</div>' if e['note'] else ''}</div>
<div class="row">{btn('report_fixed', 'Mark fixed', 'go', id=e['id'])}<a class="btnlink" href="{BASE}/report?album={aid}">Edit report</a>
{want_btn('Get a clean copy', on_wishlist(aid=aid), aid=aid)}</div></div>"""
    if found:
        lines = "".join(f"<li>{esc(f[1])}</li>" for f in found)
        return f"""<div class="panel strip"><div><div class="lbl">Nightly check found</div><ul class="found">{lines}</ul></div>
<div class="row"><a class="btnlink" href="{BASE}/report?album={aid}">Add to backlog</a>
{want_btn('Get a clean copy', on_wishlist(aid=aid), aid=aid)}
{btn('album_fine', "It's fine", '', 'Stop flagging this album? A clean copy on the wishlist comes off it too.', aid=aid)}</div></div>"""
    return f"""<div class="row" style="margin-top:10px"><a class="btnlink" href="{BASE}/report?album={aid}">Report a problem</a></div>"""


VIEWS = {"/": ("Overview", view_overview), "/backlog": ("Backlog", view_backlog), "/dupes": ("Duplicates", view_dupes), "/tracks": ("Dup tracks", view_tracks),
         "/incomplete": ("Incomplete", view_incomplete), "/missing": ("Missing", view_missing),
         "/broken": ("Broken", view_broken), "/orphans": ("Not in beets", view_orphans), "/navidrome": ("Navidrome", view_navidrome),
         "/trash": ("Trash", view_trash), "/intake": ("Intake", lambda r: intake.view(r))}



# ---------------------------------------------------------------- JSON API for Atlas (2.4, read-only)

def api_album(r, aid):
    a = r["albums"].get(aid)
    if not a:
        return None
    return {"id": aid, "artist": a["albumartist"], "title": a["album"], "year": a["year"], "type": a["albumtype"],
            "mbid": a["mb_albumid"], "rg": a["rg"], "tracks": a["tracks"], "expected": a["expected"],
            "formats": a["formats"], "lossless": a["lossless"], "bitdepth": a["bitdepth"],
            "samplerate": a["samplerate"], "size": a["size"], "length": round(a["length"]),
            "folder": rel(a["dirs"][0]) if a["dirs"] else "", "folders": len(a["dirs"]),
            "added": int(a["added"] or 0), "absent": a["absent"], "art": bool(a["art"])}


def api_item(r, iid, files=None):
    i = r["items"].get(int(iid))
    if not i:
        return {"id": int(iid)}
    out = {"id": i["id"], "album": i["album_id"], "disc": i["disc"], "track": i["track"], "title": i["title"],
           "artist": i["artist"], "format": i["format"], "size": i["size"], "length": round(i["length"], 1),
           "exists": i["exists"], "path": rel(i["path"])}
    if files is not None:
        st = files.get(rel(i["path"]))
        if st:
            out["check"], out["detail"] = st[3], st[4]
            if st[3] == "short":
                repair.tell(out, st, round(i["length"], 1))
    return out


def api_health():
    """A copy of the nightly check's results, taken under its lock."""
    h = health()
    with _health["lock"]:
        found = {k: list(v) for k, v in (h.get("albums") or {}).items()}
        run = dict(h.get("run") or {})
        files = dict(h.get("files") or {})
    return found, run, files


def api_fine_filter(r, f, files, ignore):
    """Drop damaged or short files marked fine since the last check (they come back if the file changes)."""
    if f[0] not in ("decode", "short"):
        return f
    left = []
    for x in f[2]:
        i = r["items"].get(int(x))
        st = files.get(rel(i["path"])) if i else None
        if not (i and st and fine_key(i["path"], st) in ignore):
            left.append(x)
    return file_finding(f[0], left) if left else None


def api_missing_titles(release, its):
    try:
        rows, _ = tracklist(its, release)
    except Exception:
        return None, None
    return [x["title"] for x in rows if not x["item"]], len(rows)


def api_state():
    r = report()
    ignore = load_ignore()
    found, run, files = api_health()
    by_album = defaultdict(list)
    for i in r["items"].values():
        if i["album_id"]:
            by_album[i["album_id"]].append(i)
    used = set()

    def A(aid):
        if aid in r["albums"]:
            used.add(aid)
        return aid

    findings = []
    for aid_s, fs in found.items():
        aid = int(aid_s)
        if aid not in r["albums"]:
            continue
        fs = [api_fine_filter(r, f, files, ignore) for f in fs if f"health:{aid}:{f[0]}" not in ignore]
        fs = [f for f in fs if f]
        if fs:
            findings.append({"album": A(aid), "found": [{"kind": f[0], "label": f[1],
                                                         "items": [api_item(r, x, files) for x in f[2]]} for f in fs]})
    dupes = [{"key": g["key"], "why": g["why"], "keep": g["keep"], "albums": [A(a["id"]) for a in g["albums"]],
              "fill": len(g["fill"]),
              "fills": {str(m["id"]): len(fill_ins(m, [o for o in g["albums"] if o["id"] != m["id"]], by_album))
                        for m in g["albums"]},
              "lack": {str(aid): titles for aid, titles in (g.get("lack") or {}).items()},
              "lost": g.get("lost") or []} for g in r["dupes"]]
    track_dupes = [{"key": g["key"], "sameFile": g["same_file"], "items": [api_item(r, i["id"]) for i in g["items"]]}
                   for g in r["track_dupes"]]
    incomplete = []
    for a in r["incomplete"]:
        row = {"album": A(a["id"]), "missing": a["missing_tracks"], "missingDiscs": a["missing_discs"],
               "have": a["tracks"], "of": a["expected"], "titles": None}
        release = mb_release(a["mb_albumid"], fetch=False) if a["mb_albumid"] else None
        if release:
            row["titles"], of = api_missing_titles(release, sorted(by_album[a["id"]], key=lambda i: (i["disc"], i["track"])))
            row["of"] = of or row["of"]
        incomplete.append(row)
    batches = []
    if os.path.isdir(TRASH):
        for e in sorted(os.listdir(TRASH), reverse=True):
            full = os.path.join(TRASH, e)
            if os.path.isdir(full):
                batches.append({"name": e, "size": dir_size(full)})
    bl = backlog()
    reports = []
    for e in bl["items"]:
        reports.append({"id": e["id"], "album": A(e["aid"]), "artist": e.get("artist", ""), "title": e.get("album", ""),
                        "kinds": e.get("kinds", []), "note": e.get("note", ""), "created": e.get("created"),
                        "updated": e.get("updated"), "from": e.get("from", "doctor"), "status": e.get("status"),
                        "fixed": e.get("fixed"), "fine": bool(e.get("fine"))})
    miss = _nd["missing"]
    navidrome = {"on": nd_on(), "status": _nd["status"], "last": _nd["last"], "busy": _nd["busy"],
                 "pending": len(nd_pending()), "missingCount": None if miss is None else len(miss),
                 "missing": None if miss is None else [{"id": m.get("id"), "title": m.get("title"),
                                                        "artist": m.get("artist") or m.get("albumArtist"),
                                                        "album": m.get("album"), "path": m.get("path"),
                                                        "updated": (m.get("updatedAt") or "")[:10]} for m in miss[:500]]}
    d = intake.data()
    with intake._st["lock"]:
        held = sorted((dict(x) for x in d["held"].values()), key=lambda x: -x["when"])
        passed = [dict(x) for x in d["passed"][:30]]
        checked = d.get("files", 0)
    waiting = [e for e in (os.listdir(intake.INTAKE) if os.path.isdir(intake.INTAKE) else []) if not e.startswith(".")]
    keys = atlas_wants()
    english = api_english(r, A)
    albums = {}
    for aid in sorted(used):
        x = api_album(r, aid)
        x["wanted"] = None if keys is None else ("a%d" % aid in keys)
        albums[str(aid)] = x
    return {
        "version": DOCTOR_VERSION, "generated": int(time.time()), "token": TOKEN,
        "scan": {"when": r["when"], "took": round(r["took"], 1)}, "stats": r["stats"],
        "run": {"finished": run.get("finished"), "took": run.get("took"), "checked": run.get("checked"),
                "files": run.get("files"), "nd": run.get("nd"), "error": run.get("error"),
                "running": _health["running"], "progress": _health["progress"], "next": CHECK_AT, "ffmpeg": bool(FFMPEG)},
        "albums": albums, "findings": findings, "dupes": dupes, "trackDupes": track_dupes, "incomplete": incomplete,
        "missing": [api_item(r, i["id"]) for i in r["missing"]],
        "broken": [api_item(r, i["id"]) for i in r["broken"]],
        "orphans": [{"path": rel(o["path"]), "files": o["files"], "size": o["size"]} for o in r["orphans"]],
        "stray": [{"path": rel(o["path"]), "size": o["size"]} for o in r["stray"]],
        "leftovers": [{"path": rel(o["path"]), "files": o["files"][:12]} for o in r["leftovers"]],
        "navidrome": navidrome, "trash": {"size": r["stats"]["trash"], "batches": batches}, "reports": reports,
        "intake": {"version": intake.INTAKE_VERSION, "busy": intake._st["busy"], "waiting": len(waiting),
                   "settle": intake.SETTLE, "checked": checked,
                   "held": [{"id": x["id"], "name": x["name"], "from": x["from"], "when": x["when"], "total": x["total"],
                             "bad": x["bad"], "artist": x.get("artist", ""), "album": x.get("album", ""),
                             "files": [[f[0], f[2]] for f in x["files"] if f[1] == "bad"][:40]} for x in held],
                   "passed": [{"name": x["name"], "total": x["total"], "to": x.get("to", ""), "when": x["when"]} for x in passed],
                   "stuck": intake.stuck()},
        "atlasReachable": keys is not None,
        "inbox": inbox.summary(),
        "moods": mood_status(),
        "english": english,
    }


def api_album_detail(aid):
    r = report()
    a = r["albums"].get(aid)
    if not a:
        return None
    found, _, files = api_health()
    ignore = load_ignore()
    its = sorted((i for i in r["items"].values() if i["album_id"] == aid), key=lambda i: (i["disc"], i["track"]))
    keys = atlas_wants()
    album = api_album(r, aid)
    album["wanted"] = None if keys is None else ("a%d" % aid in keys)
    groups = []
    for g in r["dupes"]:
        if any(m["id"] == aid for m in g["albums"]):
            groups.append({"key": g["key"], "why": g["why"], "keep": g["keep"], "fill": len(g["fill"]),
                           "albums": [api_album(r, m["id"]) for m in g["albums"]]})
    inc = next((x for x in r["incomplete"] if x["id"] == aid), None)
    incomplete = None
    if inc:
        incomplete = {"missing": inc["missing_tracks"], "missingDiscs": inc["missing_discs"], "have": inc["tracks"],
                      "of": inc["expected"], "titles": None}
        release = mb_release(inc["mb_albumid"], fetch=False) if inc["mb_albumid"] else None
        if release:
            incomplete["titles"], of = api_missing_titles(release, its)
            incomplete["of"] = of or incomplete["of"]
    rep = backlog_entry(aid)
    try:
        cover = has_cover(a, its)
    except Exception:
        cover = None
    return {"version": DOCTOR_VERSION, "album": album, "files": [api_item(r, i["id"], files) for i in its],
            "findings": [{"kind": f[0], "label": f[1], "items": f[2]}
                         for f in (api_fine_filter(r, f, files, ignore) for f in found.get(str(aid), [])
                                   if f"health:{aid}:{f[0]}" not in ignore) if f],
            "dupes": groups, "incomplete": incomplete, "cover": cover,
            "report": None if not rep else {"id": rep["id"], "kinds": rep.get("kinds", []), "note": rep.get("note", ""),
                                            "created": rep.get("created"), "from": rep.get("from", "doctor")}}


# ---------------------------------------------------------------- HTTP

class Handler(BaseHTTPRequestHandler):
    def handle(self):
        bind_beets()
        super().handle()

    def send(self, code, body, ctype="text/html; charset=utf-8", headers=None):
        data = body if isinstance(body, bytes) else body.encode()
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        for k, v in (headers or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(data)

    def send_json(self, obj, code=200):
        self.send(code, json.dumps(obj, default=str), "application/json",
                  {"Cache-Control": "no-store", "X-Content-Type-Options": "nosniff"})

    def route(self, path):
        if BASE and (path == BASE or path.startswith(BASE + "/")):
            path = path[len(BASE):]
        return path or "/"

    def do_GET(self):
        url = urlparse(self.path)
        url = url._replace(path=self.route(url.path))
        if BASE and urlparse(self.path).path == BASE:
            return self.send(301, "", headers={"Location": BASE + "/"})
        q = parse_qs(url.query)
        try:
            if url.path.startswith("/album/") and url.path.split("/")[2].isdigit():
                r = report("rescan" in q)
                aid = int(url.path.split("/")[2])
                a = r["albums"].get(aid)
                return self.send(200, page(r, "/backlog", a["album"] if a else "Album", view_album(r, aid),
                                           q.get("msg", [""])[0], here=url.path))
            if url.path == "/report":
                r = report("rescan" in q)
                here = "/report" + ("?" + urlencode({k: v[0] for k, v in q.items() if k in ("album", "q", "from")}) if q else "")
                return self.send(200, page(r, "/backlog", "Report a problem", view_report(r, q), q.get("msg", [""])[0], here=here))
            if url.path.startswith("/caa/") and url.path.split("/")[2].isdigit():
                data, ctype = caa_preview(int(url.path.split("/")[2]))
                if not data:
                    return self.send(200, ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#1c232c"/>'
                                           '<text x="5" y="5.6" font-size="1.3" text-anchor="middle" fill="#8b97a6" font-family="sans-serif">no cover</text></svg>'),
                                     "image/svg+xml", {"Cache-Control": "max-age=600"})
                return self.send(200, data, ctype, {"Cache-Control": "max-age=86400"})
            if url.path.startswith("/cover/"):
                return self.cover(url.path.split("/")[2])
            if url.path.startswith("/fonts/"):
                return self.font(os.path.basename(unquote(url.path)))
            if url.path == "/api/report":
                r = report("rescan" in q)
                slim = {k: r[k] for k in ("dupes", "track_dupes", "incomplete", "missing", "broken",
                                          "orphans", "stray", "leftovers", "stats")}
                return self.send(200, json.dumps(slim, default=str), "application/json")
            if url.path == "/api/state":
                return self.send_json(api_state())
            if url.path == "/api/playing":
                return self.send_json(api_playing())
            if url.path == "/api/lyrics":
                return self.send_json(api_song_lyrics(q.get("id", [""])[0]))
            if url.path == "/api/inbox":
                return self.send_json(inbox.api_inbox())
            if url.path.startswith("/api/inbox/item/"):
                d = inbox.api_item(url.path.rsplit("/", 1)[1])
                return self.send_json(d) if d else self.send_json({"error": "That folder isn't in the Inbox any more."}, 404)
            if url.path == "/api/inbox/history":
                return self.send_json(inbox.api_history())
            if url.path == "/api/bin":
                return self.send_json(inbox.api_bin())
            if url.path.startswith("/api/album/"):
                part = url.path.split("/")[3] if len(url.path.split("/")) > 3 else ""
                d = api_album_detail(int(part)) if part.isdigit() else None
                return self.send_json(d) if d else self.send_json({"error": "No album with that id"}, 404)
            if url.path not in VIEWS:
                return self.send(404, "Not found", "text/plain")
            r = report("rescan" in q)
            title, view = VIEWS[url.path]
            self.send(200, page(r, url.path, title, view(r), q.get("msg", [""])[0]))
        except Exception:
            traceback.print_exc()
            self.send(500, "<pre>" + esc(traceback.format_exc()) + "</pre>")

    def api_post(self):
        if not same_site(self.headers):
            return self.send_json({"ok": False, "msg": "Doctor only takes actions from its own site."}, 403)
        if not (self.headers.get("Content-Type") or "").startswith("application/json"):
            return self.send_json({"ok": False, "msg": "Send the action as JSON."}, 415)
        try:
            n = min(int(self.headers.get("Content-Length") or 0), 65536)
            body = json.loads(self.rfile.read(n) or b"{}")
            if not isinstance(body, dict):
                raise ValueError
        except (ValueError, OSError):
            return self.send_json({"ok": False, "msg": "That request didn't make sense."}, 400)
        if body.get("token") != TOKEN:
            return self.send_json({"ok": False, "stale": True,
                                   "msg": "Doctor restarted since this page loaded. Reload and try again."}, 409)
        f, multi = {}, {}
        for k, v in body.items():
            if k == "token":
                continue
            if isinstance(v, list):
                vals = [str(x) for x in v if isinstance(x, (str, int))][:500]
                multi[k], f[k] = vals, ",".join(vals)
            elif isinstance(v, bool):
                f[k] = "1" if v else ""
            elif isinstance(v, (str, int, float)):
                f[k] = str(v)
                multi[k] = [str(v)]
        f["_multi"] = multi
        op, undo, extra = f.get("op", ""), None, {}
        try:
            with _action_lock:
                if op == "album_fine":
                    msg, keys = album_fine(int(f.get("aid") or 0), report())
                    undo = {"op": "unignore", "keys": keys} if keys else None
                elif op == "album_rename":
                    msg, after = album_rename(int(f.get("aid") or 0), f.get("title"), f.get("disambig"))
                    extra = {"album": after} if after else {}
                elif op == "album_english":
                    msg, after = album_english(int(f.get("aid") or 0), f.get("english"), api_tracks(body.get("tracks")))
                    extra = {"album": after} if after else {}
                elif op == "artist_english":
                    msg, after = artist_english(f.get("name"), f.get("mbid"), f.get("english"))
                    extra = {"artist": after} if after else {}
                elif op == "repair_put":           # the new file of one song in place of the old one (doctor_repair.py)
                    msg, undo = repair.put(int(f.get("song") or 0))
                elif op == "repair_undo":
                    msg = repair.undo(int(f.get("song") or 0))
                elif op == "repair_away":
                    msg = repair.away(int(f.get("song") or 0))
                elif op == "inbox_trash_file":     # one file out of an Inbox folder; Undo restores its trash batch
                    msg, bid = inbox.trash_file_action(f)
                    undo = {"op": "bin_restore", "id": bid} if bid else None
                else:
                    msg = do_action(f)
            if isinstance(msg, tuple):
                msg = msg[0]
            if op.startswith(("trash", "forget", "apply", "keep_album")):
                _nd["kick"].set()
            ok = not str(msg).startswith(API_REFUSED)
            print(time.strftime("%F %T"), "api", op, "→", msg, flush=True)
        except Exception as e:
            traceback.print_exc()
            msg, ok = f"Error: {e}", False
        invalidate()
        return self.send_json(dict({"ok": ok, "msg": msg, "undo": undo}, **extra), 200 if ok else 400)

    def do_POST(self):
        if self.route(urlparse(self.path).path) == "/api/action":
            return self.api_post()
        length = int(self.headers.get("Content-Length", 0))
        raw = parse_qs(self.rfile.read(length).decode(), keep_blank_values=True)
        f = {k: v[0] for k, v in raw.items()}
        f["_multi"] = raw
        back = self.route(urlparse(self.headers.get("Referer", "/")).path)
        is_album = bool(re.fullmatch(r"/album/\d+", back))
        if is_album and f.get("op") == "trash_album":
            back = "/incomplete"
        elif back not in VIEWS and not is_album:
            back = "/"
        if f.get("token") != TOKEN:
            msg = "Page was stale — refreshed it, try again."
        else:
            try:
                with _action_lock:
                    msg = do_action(f)
                if isinstance(msg, tuple):
                    msg, back = msg
                if f.get("op", "").startswith(("trash", "forget", "apply")):
                    _nd["kick"].set()
                print(time.strftime("%F %T"), f.get("op"), "→", msg, flush=True)
            except Exception as e:
                traceback.print_exc()
                msg = f"Error: {e}"
            invalidate()
        self.send(303, "", headers={"Location": BASE + back + ("&" if "?" in back else "?") + "msg=" + quote(msg)})

    def cover(self, aid):
        a = LIB.get_album(int(aid)) if aid.isdigit() else None
        path = p(a.artpath) if a and a.artpath else ""
        if a and not (path and os.path.isfile(path)):
            path = ""
            its = list(a.items())
            if its:
                d = os.path.dirname(p(its[0].path))
                try:
                    files = sorted(os.listdir(d))
                except OSError:
                    files = []
                for f in files:
                    stem, ext = os.path.splitext(f.lower())
                    if stem in COVER_NAMES and ext in (".jpg", ".jpeg", ".png", ".webp"):
                        path = os.path.join(d, f)
                        break
        if not path and a:
            first = next((p(i.path) for i in a.items() if os.path.exists(p(i.path))), "")
            data, ctype = embedded_image(first) if first else (None, "")
            if data:
                return self.send(200, data, ctype, {"Cache-Control": "max-age=3600"})
        if not path:
            svg = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#1c232c"/>'
                   '<circle cx="5" cy="5" r="3" fill="none" stroke="#2a333f" stroke-width=".6"/></svg>')
            return self.send(200, svg, "image/svg+xml")
        ext = os.path.splitext(path)[1].lower()
        ctype = {".png": "image/png", ".webp": "image/webp"}.get(ext, "image/jpeg")
        with open(path, "rb") as fh:
            self.send(200, fh.read(), ctype, {"Cache-Control": "max-age=3600"})

    def font(self, name):
        path = next((os.path.join(d, name) for d in FONT_DIRS if os.path.isfile(os.path.join(d, name))), "")
        if not path:
            return self.send(404, "", "text/plain")
        ctype = {".woff2": "font/woff2", ".woff": "font/woff", ".otf": "font/otf"}.get(os.path.splitext(name)[1].lower(), "font/ttf")
        with open(path, "rb") as fh:
            self.send(200, fh.read(), ctype, {"Cache-Control": "max-age=86400"})

    def log_message(self, fmt, *args):
        pass


if __name__ == "__main__":
    print(f"Library Doctor {DOCTOR_VERSION} on :{PORT} · library {LIB_DIR} · trash {TRASH} · Navidrome {ND_URL if nd_on() else 'not configured'}", flush=True)
    print(f"Nightly check at {CHECK_AT} {time.strftime('%Z')} · ffmpeg {'found' if FFMPEG else 'missing'} · beets command {BEET}", flush=True)
    threading.Thread(target=nd_worker, daemon=True).start()
    threading.Thread(target=mood_worker, daemon=True).start()
    threading.Thread(target=health_worker, daemon=True).start()
    intake.start()
    inbox.start()
    repair.start()
    ndlists.start(subsonic_form, nd_on, ND_PLAYLISTS_WANT, os.path.join(DATA_DIR, "nd-playlists.json"), nd_tracks, nd_move,
                  nd_pictured, nd_picture)
    ndplays.start(ND_URL, ND_USER, ND_PASS, nd_on, ND_PLAYS_WANT, os.path.join(DATA_DIR, "nd-plays.json"))
    _nd["kick"].set()
    server = ThreadingHTTPServer(("0.0.0.0", PORT), Handler)
    server.daemon_threads = True
    server.serve_forever()
