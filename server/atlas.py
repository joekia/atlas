#!/usr/bin/env python3
"""Atlas, the music companion for the NAS.

    python atlas.py serve    web app on 127.0.0.1:8030, plus a nightly build and one after each library change
    python atlas.py build    run one build now and exit

Atlas only reads beets, Navidrome, AudioMuse and the wishlist. It writes
plain files into its own folder (/config/beets/atlas) and nothing else.
"""
import base64
import calendar
import csv
import difflib
import gzip
import hashlib
import json
import os
import re
import shutil
import socket
import sqlite3
import struct
import subprocess
import sys
import threading
import time
import traceback
import unicodedata
import uuid
import urllib.error
import urllib.parse
import urllib.request
import zlib
from collections import Counter, defaultdict
from datetime import datetime, timezone
from html import unescape as html_unescape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

# numpy starts a thread for every core, and when the NAS is busy they wait for each other: one phrase of Talk a vibe took
# 2 to 3 s instead of 0.05 (vibe2). It reads this once, when it is first imported, which is later than here.
os.environ.setdefault("OPENBLAS_NUM_THREADS", "2")

if os.path.dirname(os.path.abspath(__file__)) not in sys.path:
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import atlas_looks  # noqa: E402  (beside this file: what artists' pages are dressed in, looks1)
import atlas_stories  # noqa: E402  (beside this file: what there is to read about albums and artists, stories1)
import atlas_credits  # noqa: E402  (beside this file: who made the songs MusicBrainz names nobody for, credits2)
import atlas_plays  # noqa: E402  (beside this file: old listens into Navidrome, ndhistory1)
import atlas_memory  # noqa: E402  (beside this file: earlier versions of Navidrome's playlists, plmemory1)
import atlas_moments  # noqa: E402  (beside this file: the seconds in songs that got Joey, moments1)
import atlas_videos  # noqa: E402  (beside this file: which song has a music video, musicvid1)
import atlas_vibe  # noqa: E402  (beside this file: a playlist out of a few words, vibe1)
import atlas_way  # noqa: E402  (beside this file: the way from one song to another, way1)
import atlas_readings  # noqa: E402  (beside this file: how lyrics in another script sound, readings1)
import atlas_english  # noqa: E402  (beside this file: English under foreign lyrics, english1)
import atlas_repair  # noqa: E402  (beside this file: one song from Soulseek in place of a broken one, repair1)
import atlas_words  # noqa: E402  (beside this file: finding a song by its words, lyricfind1)
import atlas_connect  # noqa: E402  (beside this file: which device plays what, and commands between them, connect1)
import atlas_backup  # noqa: E402  (beside this file: what the desktop app keeps a safety copy of, backup1)
import atlas_copies  # noqa: E402  (beside this file: every song ready made as Opus, for an iPhone that takes them all, copies1)
import atlas_mix  # noqa: E402  (beside this file: the one Daily mix of all devices, onemix1)

VERSION = "0.6.87"
HOME = os.environ.get("ATLAS_HOME", "/config/beets/atlas")
BEETS_DB = os.environ.get("ATLAS_BEETS_DB", "/config/beets/library.db")
ND_DB = os.environ.get("ATLAS_ND_DB", "/navidrome/navidrome.db")
WISHLIST = os.environ.get("ATLAS_WISHLIST", "/config/beets/wishlist/top-songs.json")
MUSIC_ROOT = os.environ.get("ATLAS_MUSIC_ROOT", "/music/library").rstrip("/")
VIDEO_DIR = os.environ.get("ATLAS_VIDEO_DIR", os.path.join(os.path.dirname(MUSIC_ROOT), "videos"))   # music videos, only read
PG_HOST = os.environ.get("ATLAS_PG_HOST", "audiomuse-postgres")
PG_DB = os.environ.get("ATLAS_PG_DB", "audiomusedb")
PG_USER = os.environ.get("ATLAS_PG_USER", "atlas_ro")
PORT = int(os.environ.get("ATLAS_PORT", "8030"))
BUILD_AT_UTC = os.environ.get("ATLAS_BUILD_UTC", "10:10")
# Between nightly builds, build again once beets' library changed (an Inbox import, undoing one, a Doctor fix) and has
# been quiet this many seconds, so a burst of imports makes one build. At most one such build every REBUILD_GAP seconds.
REBUILD_QUIET = int(os.environ.get("ATLAS_REBUILD_QUIET", "120"))
REBUILD_GAP = int(os.environ.get("ATLAS_REBUILD_GAP", "600"))
MB_BUDGET = int(os.environ.get("ATLAS_MB_BUDGET", "2000"))
TMP = os.environ.get("ATLAS_TMP", "/tmp/atlas")

APP6_DIR = os.path.join(HOME, "app6")
LIB_FILE = os.path.join(HOME, "lib.json")     # the last build, as the rows GET /api/lib sends (lib_rows), and "prints":
                                              # the fingerprint (its crc32) each song on the sound map was placed by
COVER_DIR = os.path.join(HOME, "covers")
LIVE_FILE = os.path.join(HOME, "live.json")   # {album key: its animated cover's path}
LIVE_DIR = os.path.join(HOME, "live")         # a small copy of each animated cover (0.6.22; live_small_path) and a sharp
                                              # video of it for the player app (0.6.43; live_video_path), and that
                                              # video small (0.6.53; live_clip_path)
# The standalone one fixanimcover uses. This container has none of its own; without it there are no videos.
FFMPEG = os.environ.get("ATLAS_FFMPEG", "/config/beets/bin/ffmpeg")
MB_DIR = os.path.join(HOME, "mb")
MBS_DIR = os.path.join(HOME, "mbsearch")
CAA_DIR = os.path.join(HOME, "caa")
MB_WS = os.environ.get("ATLAS_MB_URL", "https://musicbrainz.org/ws/2").rstrip("/")
CAA_URL = os.environ.get("ATLAS_CAA_URL", "https://coverartarchive.org").rstrip("/")
CACHE_FILE = os.path.join(HOME, "cache.json")
PHOTO_FILE = os.path.join(HOME, "photos.json")
SETTINGS_FILE = os.path.join(HOME, "settings.json")
LISTENS_FILE = os.path.join(HOME, "listens.json")
MATCH_FILE = os.path.join(HOME, "match.json")
SONGKEYS_FILE = os.path.join(HOME, "songkeys.json")   # each song's musical key (0.6.29; songkeys_merge). "key" here
                                                      # is the key a song is in, never an API key
CREDITS_FILE = os.path.join(HOME, "credits.json")     # who made each song (0.6.47; credits_rows)
GAPS_FILE = os.path.join(HOME, "credits-gaps.json")     # the songs MusicBrainz names nobody for (credits2)
WANTS_FILE = os.path.join(HOME, "wants.json")
PLFOLDERS_FILE = os.path.join(HOME, "playlist-folders.json")   # the folders of Joey's playlists (0.6.30; folders_save)
LB_API = "https://api.listenbrainz.org/1/"
LB_TOKEN_FILE = os.path.join(HOME, "listenbrainz-token.txt")      # put there by scripts/lb_token.py (topsongs1)
STATUS_FILE = os.path.join(HOME, "status.json")
PG_PASS_FILE = os.path.join(HOME, "pg.txt")
FONT_DIRS = [os.path.join(HOME, "fonts"), "/config/beets/library-doctor/fonts"]

UA_BASE = "AtlasMusicCompanion/%s" % VERSION
PLAIN_UA = UA_BASE + " (self-hosted, personal library)"      # no contact address in it
UA = PLAIN_UA
CONTACT_RE = re.compile(r"^[^@\s()<>]{1,64}@[^@\s()<>]{1,190}\.[A-Za-z]{2,}$")


def refresh_ua():
    """MusicBrainz asks every client to say who to contact: "Application/version ( email )"."""
    global UA
    c = str(load_json(SETTINGS_FILE, {}).get("contact") or "").strip()
    UA = "%s ( %s )" % (UA_BASE, c) if CONTACT_RE.match(c) else PLAIN_UA
    return UA


def ua_for(url):
    """The contact address is MusicBrainz's alone (Joey, Dec 22: "Take it out"): everyone else gets the plain name."""
    return UA if url.startswith((MB_WS + "/", "https://musicbrainz.org/ws/2/")) else PLAIN_UA


VA_MBID = "89ad4ac3-39f7-470e-963a-56509c546377"
SKIP_ARTISTS = {"various artists", "various", "va", "[unknown]", "unknown artist", "unknown", ""}
UUID = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")

FAMILIES = [
    ("Hip-Hop & Rap", "#9B6CF0", ["hip hop", "hip-hop", "hiphop", "rap", "trap", "grime", "drill", "boom bap", "phonk", "jazz rap"]),
    ("R&B & Soul", "#D58BB0", ["r&b", "rnb", "rhythm and blues", "soul", "funk", "disco", "gospel", "motown", "new jack swing"]),
    ("Jazz & Blues", "#7FE3C9", ["jazz", "blues", "bossa", "bebop", "swing"]),
    ("Classical & Score", "#D5DAE0", ["classical", "soundtrack", "score", "orchestral", "opera", "baroque", "chamber", "video game", "ost", "musical", "minimalism"]),
    ("Folk & Country", "#C8B68A", ["folk", "country", "americana", "bluegrass", "singer-songwriter", "singer/songwriter", "acoustic"]),
    ("Electronic", "#4C9BE0", ["electronic", "electro", "house", "techno", "idm", "ambient", "synth", "edm", "dubstep", "drum and bass",
                               "dnb", "jungle", "trance", "garage", "breakbeat", "downtempo", "trip hop", "trip-hop", "chillwave",
                               "vaporwave", "vaportrap", "future funk", "mallsoft", "lo-fi", "lofi", "glitch", "footwork", "dance",
                               "hyperpop", "plunderphonics", "chillout", "witch house", "eurobeat", "big beat"]),
    ("Rock & Alt", "#2BC4A5", ["rock", "punk", "metal", "grunge", "shoegaze", "emo", "hardcore", "indie", "alternative", "noise",
                               "psychedelic", "new wave", "post-punk", "dream pop", "slowcore", "britpop", "screamo", "grindcore"]),
    ("Pop", "#9CCBF2", ["pop", "k-pop", "j-pop", "c-pop", "city pop", "schlager", "mandopop", "cantopop", "europop"]),
    ("Other", "#6B737D", []),
]
OTHER = len(FAMILIES) - 1

ROLE_FAMILY = {
    "Producer": "production", "Executive producer": "production", "Co-producer": "production", "Remixer": "production",
    "Programming": "production", "Arranger": "production", "Conductor": "production",
    "Engineer": "engineering", "Mixer": "engineering", "Mastering": "engineering", "Recording": "engineering",
    "Composer": "writing", "Lyricist": "writing", "Writer": "writing",
    "Performer": "performance", "Vocals": "performance",
}
REL_ROLES = {
    "producer": "Producer", "remixer": "Remixer", "programming": "Programming",
    "arranger": "Arranger", "instrument arranger": "Arranger", "orchestrator": "Arranger", "vocal arranger": "Arranger",
    "conductor": "Conductor", "chorus master": "Conductor",
    "engineer": "Engineer", "audio": "Engineer", "sound": "Engineer", "balance": "Engineer", "editor": "Engineer",
    "recording": "Recording", "mix": "Mixer", "mastering": "Mastering",
    "instrument": "Performer", "vocal": "Vocals", "performer": "Performer", "performing orchestra": "Performer",
    "composer": "Composer", "writer": "Writer", "lyricist": "Lyricist", "librettist": "Lyricist",
}

STATUS = {"state": "idle", "step": "", "started": None, "finished": None, "error": None, "version": VERSION}
BUILD_LOCK = threading.Lock()
LISTENS_LOCK = threading.Lock()
STALE = set()   # image files replaced during a build, removed once the new library is written


# ---------------------------------------------------------------- helpers

def log(*a):
    line = time.strftime("%Y-%m-%d %H:%M:%S ") + " ".join(str(x) for x in a)
    print(line, flush=True)


def set_status(**kw):
    STATUS.update(kw)
    try:
        os.makedirs(HOME, exist_ok=True)
        with open(STATUS_FILE + ".tmp", "w") as f:
            json.dump(STATUS, f)
        os.replace(STATUS_FILE + ".tmp", STATUS_FILE)
    except OSError:
        pass


def text(v):
    if v is None:
        return ""
    if isinstance(v, bytes):
        return v.decode("utf-8", "replace")
    return str(v)


def nfc(s):
    return unicodedata.normalize("NFC", s)


def multi(v, split_more=False):
    s = text(v).strip()
    if not s:
        return []
    parts = re.split(r"\\?\u2400", s)
    if split_more:
        parts = [p for q in parts for p in re.split(r"\s*[;,]\s*", q)]
    out, seen = [], set()
    for p in parts:
        p = p.strip().strip("\\").strip()
        if p and p.lower() not in seen:
            seen.add(p.lower())
            out.append(p)
    return out


def fold(name):
    s = unicodedata.normalize("NFKD", text(name))
    s = "".join(c for c in s if not unicodedata.combining(c)).lower().replace("&", "and")
    s = re.sub(r"[\W_]+", "", s)
    return s or text(name).strip().lower()


def hid(prefix, s):
    return prefix + hashlib.sha1(s.encode("utf-8")).hexdigest()[:16]


def multi_raw(v):
    """A beets multi-value field as its list, keeping empty entries so a sort-name list lines up with its names."""
    s = text(v)
    if not s.strip():
        return []
    return [p.strip().strip("\\").strip() for p in re.split(r"\\?\u2400", s)]


def foreign(s):
    """A letter that isn't Latin: 草東沒有派對, Молчат Дома. Symbols and digits don't count."""
    return any(ch.isalpha() and not unicodedata.name(ch, "").startswith("LATIN") for ch in text(s))


def english_name(name, sort):
    """An artist's English name (0.6.16): their sort name, when the name isn't in Latin letters and the sort name is.
    MusicBrainz writes people's as "Kitadani, Mitsuhiro"; that reads as "Mitsuhiro Kitadani"."""
    sort = text(sort).strip()
    if not sort or not foreign(name) or foreign(sort) or fold(sort) == fold(name):
        return ""
    parts = sort.split(", ")
    if len(parts) == 2 and parts[0].strip() and parts[1].strip() and "," not in parts[1]:
        sort = parts[1].strip() + " " + parts[0].strip()
    return sort


SORT_LEVELS = (("artist", "artist_sort", "mb_artistid", "artists", "artists_sort", "mb_artistids"),
               ("albumartist", "albumartist_sort", "mb_albumartistid", "albumartists", "albumartists_sort",
                "mb_albumartistids"))


def artist_english_names(rows, artists, name_mbid):
    """{artist id: English name} from beets rows (items and albums): each artist's most used sort name, which
    MusicBrainz fills and Atlas's English-name field sets, counted per artist the way _build groups the credits."""
    seen = defaultdict(Counter)
    for row in rows:
        for f_one, f_sort, f_id, f_names, f_sorts, f_ids in SORT_LEVELS:
            names, sorts, ids = multi_raw(row.get(f_names)), multi_raw(row.get(f_sorts)), multi_raw(row.get(f_ids))
            pairs = []
            if names and len(sorts) == len(names):
                pairs += [(n, sorts[k], ids[k] if len(ids) == len(names) else "", False) for k, n in enumerate(names)]
            if text(row.get(f_one)).strip():
                pairs.append((text(row.get(f_one)).strip(), text(row.get(f_sort)), text(row.get(f_id)), True))
            for n, srt, i, single in pairs:
                if not srt.strip() or not n:
                    continue
                mbid = i.lower() if is_uuid(i) and i.lower() != VA_MBID else name_mbid.get(fold(n))
                aid = mbid or hid("x", fold(n))
                # a single field like "A feat. B" carries A's id: only a credit with the artist's own name counts
                if aid in artists and (not single or fold(n) == fold(artists[aid]["name"])):
                    seen[aid][srt.strip()] += 1
    out = {}
    for aid, ar in artists.items():
        top = seen[aid].most_common(1)
        out[aid] = english_name(ar["name"], top[0][0]) if top else ""
    return out


def is_uuid(s):
    return bool(s) and bool(UUID.match(text(s).strip().lower()))


def album_id(s):
    """beets' mb_albumid as the app gets it: a MusicBrainz ID in small letters, anything else (a Spotify album's
    22-letter ID, from beets' Spotify plugin) exactly as it is, since Spotify's IDs are case-sensitive (mbidlink1)."""
    s = text(s).strip()
    return s.lower() if is_uuid(s) else s


def num(v, cast=float, default=0):
    try:
        if v is None or v == "":
            return default
        return cast(v)
    except (TypeError, ValueError):
        return default


def epoch_day(v):
    t = num(v)
    if not t:
        return ""
    return datetime.fromtimestamp(t, timezone.utc).strftime("%Y-%m-%d")


_FAM_RES = [[(len(k), re.compile(r"(?<![a-z])" + re.escape(k))) for k in keys] for _, _, keys in FAMILIES[:-1]]


def family_of(labels):
    """Genre family for the first label that matches. The longest keyword wins, so
    'future funk' is Electronic, 'dream pop' is Rock & Alt and 'post-rock' isn't 'ost'."""
    for label in labels:
        g = text(label).lower().replace("_", " ")
        best, best_len = None, 0
        for i, pats in enumerate(_FAM_RES):
            for n, pat in pats:
                if n > best_len and pat.search(g):
                    best, best_len = i, n
        if best is not None:
            return best
    return OTHER


def load_json(path, default):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def top_family(fams):
    """The family most of an artist's songs are in, from a Counter of them. A tie goes to the lower family: the songs
    are a set, so "whichever came first" changed an artist's colour from one build to the next."""
    return min(fams, key=lambda f: (-fams[f], f)) if fams else OTHER


def packed(name, raw, gz, accept_gzip, inm):
    """An answer that is kept in both sizes, with its tag: nothing (304) when the asker has it already (If-None-Match)."""
    etag = '"%s%s"' % (name, "-gz" if accept_gzip else "")
    extra = {"ETag": etag, "Vary": "Accept-Encoding"}
    if inm and etag in [t.strip() for t in inm.split(",")]:
        return 304, b"", extra
    return (200, gz, {**extra, "Content-Encoding": "gzip"}) if accept_gzip else (200, raw, extra)


def write_json_atomic(base, rel, obj):
    """All of it or nothing. rel is a name in the folder base, or a whole path."""
    path = os.path.join(base, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(obj, f, ensure_ascii=False, separators=(",", ":"))
    os.replace(path + ".tmp", path)


def snapshot_db(src, name):
    """Copy a SQLite database (and its WAL) so reading never locks the live one."""
    d = os.path.join(TMP, name)
    os.makedirs(d, exist_ok=True)
    dst = os.path.join(d, "db.sqlite")
    for suf in ("", "-wal", "-shm"):
        if os.path.exists(dst + suf):
            os.remove(dst + suf)
    shutil.copyfile(src, dst)
    if os.path.exists(src + "-wal"):
        shutil.copyfile(src + "-wal", dst + "-wal")
    return dst


def http_get(url, timeout=30, token=None):
    req = urllib.request.Request(url, headers={"User-Agent": ua_for(url), "Accept": "application/json"})
    if token:                                   # not handed on when the answer sends us to another address
        req.add_unredirected_header("Authorization", "Token " + token)
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read()


# ---------------------------------------------------------------- sources

def read_beets():
    path = snapshot_db(BEETS_DB, "beets")
    con = sqlite3.connect(path)
    con.row_factory = sqlite3.Row

    def load(table, attrs):
        rows = {r["id"]: dict(r) for r in con.execute("select * from %s" % table)}
        try:
            for eid, k, v in con.execute("select entity_id, key, value from %s" % attrs):
                if eid in rows and k not in rows[eid]:
                    rows[eid][k] = v
        except sqlite3.Error:
            pass
        return rows

    albums = load("albums", "album_attributes")
    items = load("items", "item_attributes")
    con.close()
    return albums, items


def rel_path(p):
    p = nfc(text(p))
    if p.startswith(MUSIC_ROOT + "/"):
        return p[len(MUSIC_ROOT) + 1:]
    if p.startswith("/"):
        i = p.find("/library/")
        return p[i + 9:] if i >= 0 else p.lstrip("/")
    return p


def abs_path(p):
    p = text(p)
    if not p:
        return ""
    return p if p.startswith("/") else os.path.join(MUSIC_ROOT, p)


def read_navidrome():
    out = {"media": {}, "plays": {}, "keys": {}, "ok": False}
    if not os.path.exists(ND_DB):
        log("navidrome db not found at", ND_DB)
        return out
    for attempt in range(3):
        try:
            con = sqlite3.connect(snapshot_db(ND_DB, "navidrome"))
            cols = {r[1] for r in con.execute("pragma table_info(media_file)")}
            where = " where missing = 0" if "missing" in cols else ""
            for r in con.execute("select id, path, album_id, mbz_recording_id from media_file" + where):
                out["media"][r[0]] = (nfc(text(r[1])), r[2], text(r[3]).lower())
            try:
                for r in con.execute("select item_id, sum(play_count) from annotation where item_type = 'media_file' group by item_id"):
                    out["plays"][r[0]] = num(r[1], int)
            except sqlite3.Error as e:
                log("navidrome plays not read:", e)
            try:        # the key tag as Navidrome read it: it knows KEY as well as INITIALKEY, beets only the second
                if "tags" in cols:
                    for r in con.execute("select id, tags from media_file where tags like '%\"key\"%'" + where.replace(" where", " and")):
                        k = nd_tag_value(r[1], "key")
                        if k:
                            out["keys"][r[0]] = k
            except sqlite3.Error as e:
                log("navidrome key tags not read:", e)
            con.close()
            out["ok"] = True
            return out
        except sqlite3.Error as e:
            log("navidrome read failed, retrying:", e)
            time.sleep(3)
    return out


def nd_tag_value(tags, name):
    """The first value of one tag in Navidrome's media_file.tags ({"key": [{"id": ..., "value": "Em"}]}), or ""."""
    try:
        v = json.loads(text(tags)).get(name)
        v = v[0] if isinstance(v, list) and v else None
        return text(v.get("value") if isinstance(v, dict) else v).strip()[:16]
    except (ValueError, AttributeError, TypeError):
        return ""


def parse_pairs(s):
    out = []
    for part in text(s).split(","):
        if ":" in part:
            k, v = part.rsplit(":", 1)
            try:
                out.append((k.strip(), float(v)))
            except ValueError:
                pass
    return out


def read_audiomuse():
    """Returns {navidrome_track_id: {...}} or {} when AudioMuse can't be reached."""
    try:
        import psycopg
        import numpy as np
    except ImportError as e:
        log("audiomuse skipped, missing package:", e)
        return {}
    try:
        pw = open(PG_PASS_FILE).read().strip()
    except OSError:
        log("audiomuse skipped, no password file at", PG_PASS_FILE)
        return {}
    out = {}
    try:
        with psycopg.connect(host=PG_HOST, dbname=PG_DB, user=PG_USER, password=pw, connect_timeout=10) as con:
            rows = con.execute(
                "select m.provider_track_id, s.mood_vector, e.embedding "
                "from track_server_map m join score s on s.item_id = m.item_id "
                "left join embedding e on e.item_id = m.item_id").fetchall()
    except Exception as e:
        log("audiomuse not reachable:", e)
        return {}
    for pid, moods, emb in rows:
        vec = None
        if emb:
            vec = np.frombuffer(bytes(emb), dtype="<f4")
            if not np.all(np.isfinite(vec)) or float(np.abs(vec).max()) > 1e6:
                vec = np.frombuffer(bytes(emb), dtype=">f4")
        out[pid] = {"moods": [k for k, _ in sorted(parse_pairs(moods), key=lambda x: -x[1])[:5]], "vec": vec}
    log("audiomuse rows:", len(out))
    return out


AM_STALE = 3 * 3600      # a "running" clustering task older than this is one AudioMuse lost track of
_amc = {"t": 0.0, "v": None}


def audiomuse_clustering():
    """Is AudioMuse clustering right now? From its task_status table (atlas_ro reads it since the amtasks1 package).
    {"running": true/false, "since": when this run started, "finished": when the last one ended}, or
    {"running": null, "why": ...} when Atlas can't tell. Doctor asks every few seconds (its AudioMuse mood playlists);
    cached for 5."""
    if _amc["v"] is not None and time.time() - _amc["t"] < 5:
        return _amc["v"]
    try:
        import psycopg
        pw = open(PG_PASS_FILE).read().strip()
        with psycopg.connect(host=PG_HOST, dbname=PG_DB, user=PG_USER, password=pw, connect_timeout=5) as con:
            run = con.execute("select min(start_time) from task_status where parent_task_id is null and task_type like %s "
                              "and status in ('RUNNING', 'STARTED', 'PROGRESS') and start_time > extract(epoch from now()) - %s",
                              ("%clustering%", AM_STALE)).fetchone()[0]
            end = con.execute("select max(end_time) from task_status where parent_task_id is null and task_type like %s "
                              "and status in ('SUCCESS', 'FAIL', 'FAILURE', 'REVOKED')", ("%clustering%",)).fetchone()[0]
        v = {"running": run is not None, "since": int(run or 0), "finished": int(end or 0)}
    except Exception as e:
        v = {"running": None, "why": "%s: %s" % (type(e).__name__, (str(e).strip().splitlines() or [""])[0][:200])}
    _amc.update(t=time.time(), v=v)
    return v


# ---------------------------------------------------------------- song keys
#
# The key each song is in (0.6.29, songkey1; Joey, Dec 16: "What would be best for longevity and redundancy, do").
# AudioMuse works one out for every song it analyses. Atlas keeps its own copy in songkeys.json, so the keys outlive
# AudioMuse, and serves it (GET api/songkeys). Doctor's nightly fill-in reads that file and writes the key into each
# song file's own key tag where there is none (doctor/atlas_beets.py, fill_keys), so they outlive Atlas too.
# A worked-out key is a guess: on this library it was the tagged key for about half of the songs that had one.
# That is why a row says where its key came from, and why a song's own tag is never written over.

SONGKEY_ROOTS = ("C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B")
SONGKEY_FLATS = {"Db": "C#", "Eb": "D#", "Gb": "F#", "Ab": "G#", "Bb": "A#"}


def songkey_tag(key, scale):
    """A key and a scale as AudioMuse names them ("F#", "minor") in the short form key tags carry: "F#m". Sharps
    only, "m" for minor, nothing for major: one of 24 names, or None. The short form is made here because beets
    reads a long name wrongly ("A# minor" is stored as "Am"), and it is the form the library's own key tags have."""
    k, s = text(key).strip(), text(scale).strip().lower()
    k = k[:1].upper() + k[1:].lower()
    k = SONGKEY_FLATS.get(k, k)
    if k not in SONGKEY_ROOTS or s not in ("major", "minor"):
        return None
    return k + ("m" if s == "minor" else "")


def read_audiomuse_songkeys():
    """{Navidrome song id: (key, scale)} from AudioMuse's score table, or None when AudioMuse couldn't be asked
    (which is not the same as its having nothing). A query of its own, apart from read_audiomuse: a change to these
    columns in a later AudioMuse must not take the moods and the sound map with it, and this needs no numpy."""
    try:
        import psycopg
    except ImportError as e:
        log("song keys: AudioMuse skipped, missing package:", e)
        return None
    try:
        pw = open(PG_PASS_FILE).read().strip()
    except OSError:
        log("song keys: AudioMuse skipped, no password file at", PG_PASS_FILE)
        return None
    try:
        with psycopg.connect(host=PG_HOST, dbname=PG_DB, user=PG_USER, password=pw, connect_timeout=10) as con:
            rows = con.execute('select m.provider_track_id, s."key", s.scale '
                               "from track_server_map m join score s on s.item_id = m.item_id").fetchall()
    except Exception as e:
        log("song keys: AudioMuse not reachable:", (str(e).strip().splitlines() or [type(e).__name__])[0][:200])
        return None
    return {text(pid): (text(k), text(sc)) for pid, k, sc in rows if pid}


def own_key_source(item):
    """"audiomuse" when the key in a song's own tag is the one Doctor's fill-in wrote there, "" otherwise. beets keeps
    the mark when the key is corrected by hand, so the mark alone doesn't say it: the key must still be that one."""
    wrote = text(item.get("atlas_key_written"))
    return "audiomuse" if text(item.get("atlas_key_source")) == "audiomuse" and wrote and wrote == text(item.get("initial_key")) else ""


def load_songkeys():
    """The rows of songkeys.json, {} when there is no file yet. Raises OSError when the file is there and can't be
    read: the caller must then leave it alone, never start again from nothing."""
    try:
        with open(SONGKEYS_FILE, encoding="utf-8") as f:
            d = json.load(f)
        songs = d.get("songs")
        if not isinstance(songs, dict) or any(not isinstance(r, dict) for r in songs.values()):
            raise ValueError("no songs")
        return songs
    except FileNotFoundError:
        return {}
    except (OSError, ValueError, AttributeError) as e:
        raise OSError("songkeys.json is unreadable (%s); leaving it alone" % e)


def songkeys_merge(last, am, tracks, now):
    """The rows of songkeys.json after this build: {song: row}, for every song that has a key from anywhere.

    last: the rows kept so far. am: what AudioMuse says now, {Navidrome id: (key, scale)}, or None when it couldn't be
    asked. tracks: the build's songs, each with "path", "nd", "mbtrk", and "own"/"own_src" (the key its own tag has,
    and "audiomuse" when Doctor wrote that tag from here).

    A row: path (under the music folder), nd (Navidrome's id), mbt (MusicBrainz's id of the track on its release);
    key, scale, tag, src, at: the worked-out key as AudioMuse gave it, its short form, where from ("audiomuse") and
    when Atlas first took this value; own, own_src: what the song's own tag says and who wrote it ("audiomuse" or
    "file").

    What AudioMuse says now goes first. A song it says nothing of keeps the key it had: AudioMuse being down, a
    table it rebuilt, or a song it lost track of must never take a key away. A kept key belongs to a file, not to a
    song number: beets hands a removed song's number to the next one imported, so a kept row is found again by its
    path, or by its release track id when the file was moved. Songs that left the library drop out."""
    by_path, by_mbt, seen = {}, {}, Counter(text(r.get("mbt")) for r in last.values())
    for r in last.values():
        if text(r.get("tag")):
            by_path[text(r.get("path"))] = r
            if text(r.get("mbt")) and seen[text(r.get("mbt"))] == 1:
                by_mbt[text(r.get("mbt"))] = r
    now_mbt = Counter(t.get("mbtrk") or "" for t in tracks.values())
    out = {}
    for key in sorted(tracks, key=lambda k: (len(k), k)):
        t = tracks[key]
        path, nd, mbt = rel_path(t.get("path")), text(t.get("nd")), text(t.get("mbtrk"))
        old = by_path.get(path) or (by_mbt.get(mbt) if mbt and now_mbt[mbt] == 1 else None)
        said = (am or {}).get(nd) if nd else None
        tag = songkey_tag(*said) if said else None
        row = {"path": path, "nd": nd, "mbt": mbt, "key": "", "scale": "", "tag": "", "src": "", "at": 0}
        if tag:
            same = old and text(old.get("tag")) == tag and text(old.get("src")) == "audiomuse"
            row.update(key=tag.rstrip("m"), scale="minor" if tag.endswith("m") else "major", tag=tag, src="audiomuse",
                       at=num(old.get("at"), int) if same and num(old.get("at"), int) else int(now))
        elif old:
            row.update(key=text(old.get("key")), scale=text(old.get("scale")), tag=text(old.get("tag")),
                       src=text(old.get("src")), at=num(old.get("at"), int))
        own = text(t.get("own")).strip()[:16]
        row["own"] = own
        row["own_src"] = ("audiomuse" if text(t.get("own_src")) == "audiomuse" else "file") if own else ""
        if row["tag"] or own:
            out[key] = row
    return out


def songkeys_build(tracks, now=None):
    """A build's part for the song keys: the kept rows, what AudioMuse says now, the new rows written when they
    differ. Never empties the file by accident: an unreadable file is left alone, and so is everything when the build
    has no songs at all. Returns the rows, or None when nothing could be done."""
    now = now or time.time()
    if not tracks:
        log("song keys: no songs in this build, leaving songkeys.json alone")
        return None
    try:
        last = load_songkeys()
    except OSError as e:
        log("song keys:", e)
        return None
    am = read_audiomuse_songkeys()
    songs = songkeys_merge(last, am, tracks, now)
    n = sum(1 for r in songs.values() if r["tag"])
    log("song keys:", n, "worked out,", sum(1 for r in songs.values() if r["own"]), "in the songs' own tags,",
        "AudioMuse answered" if am is not None else "AudioMuse did not answer")
    if songs != last or not os.path.exists(SONGKEYS_FILE):      # the file's date says when a key last changed
        write_json_atomic(HOME, os.path.basename(SONGKEYS_FILE), {"v": 1, "at": int(now), "songs": songs})
    return songs


_songkeys = {"mt": None, "out": {}}


# ---- who made each song (0.6.47, credits1; Joey, Dec 22: "Who made this song", on the desktop app's Roadmap)
#
# A build reads the credits of every song from its release's MusicBrainz page, and from the song's own tags where that
# page names nobody. Atlas's own pages only need them added up, per album and per person (lib_rows). The desktop app
# shows them for the song that plays, so they are kept song by song, under Navidrome's ids:
#   people   [[id, name, photo in covers/ or ""]]      an artist of the library has the same id under "artists"
#   what     [[role, detail]]                          ["Performer", "bass guitar"], ["Writer", ""], ["Guest", ""]
#   albums   [[Navidrome's id, [ids of its artists]]]
#   artists  [{"id", "name", "albums": [Navidrome's ids]}]     the ones with albums of their own
#   songs    {Navidrome's id: [place in albums, [[place in people, place in what]]]}      only songs with a credit

def credits_rows(albums, tracks, artists, people):
    """The rows of credits.json from a build's own tables."""
    out = {"people": [], "what": [], "albums": [], "artists": [], "songs": {}}
    who, what, where = {}, {}, {}

    def place(seen, rows, key, row):
        if key not in seen:
            seen[key] = len(rows)
            rows.append(row)
        return seen[key]

    for t in tracks.values():
        a = albums.get(t["album"])
        if not t.get("nd") or not a or not a["nd"]:
            continue
        own = [i for i, _ in a["artists"]]
        rows = [(pid, name, role, detail) for pid, name, role, detail in t["credits"]]
        named = {r[0] for r in rows}
        # Someone the song names as an artist beside the album's own, and nothing says what they did on it.
        rows += [(i, name, "Guest", "") for i, name in t["artists"] if own and i not in own and i not in named]
        mine = []
        for pid, name, role, detail in rows:
            photo = (people.get(pid) or {}).get("photo") or (artists.get(pid) or {}).get("photo") or ""
            pair = [place(who, out["people"], pid, [pid, (artists.get(pid) or {}).get("name") or name, photo]),
                    place(what, out["what"], (role, detail), [role, detail])]
            if pair not in mine:
                mine.append(pair)
        if mine:
            out["songs"][t["nd"]] = [place(where, out["albums"], a["key"], [a["nd"], own]), mine]
    for ar in artists.values():
        mine = [albums[k]["nd"] for k in ar["albums"] if albums[k]["nd"]]
        if mine:
            out["artists"].append({"id": ar["id"], "name": ar["name"], "albums": mine})
    return out


WRITING = {"Writer", "Composer", "Lyricist"}


def credits_gaps(albums, tracks):
    """The songs MusicBrainz names nobody for, per album: {album: [[song, title, disc, place, seconds]]}."""
    out = {}
    for a in albums.values():
        rows = [[k, t["title"], t["disc"] or 1, t["no"] or 0, round(t["len"] or 0, 1)] for k, t in ((k, tracks[k]) for k in a["tracks"]) if not t["credits"]]
        if rows:
            out[a["key"]] = rows
    return out


def credits_apple(gaps, tracks, albums, named, name_pid):
    """Puts the people Apple Music names (atlas_credits.named) under the songs MusicBrainz names nobody for. Apple says
    who by name only: the album's and the song's own artists are known by it, then anyone MusicBrainz credits in this
    library, and anyone else gets an ID made of the name, like a name in a tag."""
    done = 0
    for key, rows in gaps.items():
        own = {fold(name): i for i, name in albums[key]["artists"]}
        for k, title, *_ in rows:
            was, t = named.get(k), tracks[k]
            if not was or was[0] != title:
                continue
            mine = {**{fold(name): i for i, name in t["artists"]}, **own}
            for name, role, detail in was[1]:
                pid = mine.get(fold(name)) or name_pid.get(fold(name)) or hid("x", fold(name))
                if [pid, role, detail] not in [[c[0], c[2], c[3]] for c in t["credits"]]:
                    t["credits"].append([pid, name, role, detail])
            done += 1
    return done


def credits_build(albums, tracks, artists, people, now=None):
    """A build's part for the credits. Without Navidrome's ids there is nobody to tell, and the kept ones stay."""
    rows = credits_rows(albums, tracks, artists, people)
    if not rows["songs"]:
        log("credits: no song with Navidrome's id has any, leaving credits.json alone")
        return None
    log("credits:", len(rows["people"]), "people on", len(rows["songs"]), "of", len(tracks), "songs")
    last = load_json(CREDITS_FILE, None)
    if not isinstance(last, dict) or {k: last.get(k) for k in rows} != rows:     # the file's date says when they last changed
        write_json_atomic(HOME, os.path.basename(CREDITS_FILE), {"v": 1, "at": int(now or time.time()), **rows})
    return rows


_credits = {"mt": None, "out": None}


def api_credits(accept_gzip=False, inm=None):
    """GET /api/credits: credits.json as it is. Before the first build: the same with nothing in it, and "none".
    Returns (code, body, headers)."""
    try:
        mt = os.path.getmtime(CREDITS_FILE)
    except OSError:
        mt = 0
    if _credits["mt"] != mt or not _credits["out"]:
        d = load_json(CREDITS_FILE, None) if mt else None
        if not isinstance(d, dict) or not isinstance(d.get("songs"), dict):
            d = {"v": 1, "at": 0, "none": True, "people": [], "what": [], "albums": [], "artists": [], "songs": {}}
        raw = json.dumps(d, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        _credits.update(mt=mt, out=(raw, gzip.compress(raw, 6)))
    return packed("credits-%d" % int(mt * 1000), *_credits["out"], accept_gzip, inm)


# ---- folders of playlists (0.6.30, folders1; Joey, Dec 16: "I want to be able to actually create folders with a UI")
#
# Navidrome has no folders. The desktop app makes them, and Atlas keeps them, so every device can have the same ones:
# {"v": 3, "folders": [{"id", "name", "parent"}], "in": {Navidrome playlist id: folder id}}. "parent" is a folder's id
# or null at the top. A playlist that is not under "in" stands at the top. Folders are in the order they are shown in.
# A save sends the whole of it with the "v" it started from; when that is no longer the one kept here, nothing is
# saved and the sender gets the newer one (409). The one before the last save stays beside it, as *.prev.json.

PLFOLDERS_MOST, PLFOLDERS_DEEP, PLFOLDERS_LISTS = 500, 8, 10000
_plf_lock = threading.Lock()


def folders_load():
    """The folders as they are kept. Raises ValueError when the file is there but can't be read: that must never look
    like "no folders yet", or the next save would write over them."""
    try:
        with open(PLFOLDERS_FILE, encoding="utf-8") as f:
            d = json.load(f)
    except FileNotFoundError:
        return {"v": 0, "folders": [], "in": {}}
    except (OSError, ValueError):
        raise ValueError("unreadable")
    if not isinstance(d, dict) or not isinstance(d.get("v"), int) or not isinstance(d.get("folders"), list) or not isinstance(d.get("in"), dict):
        raise ValueError("unreadable")
    return d


def folders_clean(body):
    """What was sent, with only what belongs in it, or ValueError with what is wrong with it."""
    rows, lists = body.get("folders"), body.get("in")
    if not isinstance(rows, list) or not isinstance(lists, dict):
        raise ValueError("That is not a set of folders.")
    if len(rows) > PLFOLDERS_MOST or len(lists) > PLFOLDERS_LISTS:
        raise ValueError("Those are too many.")
    folders, parent = [], {}
    for r in rows:
        fid, name = (r.get("id"), r.get("name")) if isinstance(r, dict) else (None, None)
        if not isinstance(fid, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,40}", fid) or fid in parent:
            raise ValueError("A folder has no id of its own.")
        name = " ".join(name.split()) if isinstance(name, str) else ""
        if not 1 <= len(name) <= 200:
            raise ValueError("A folder needs a name of 1 to 200 letters.")
        parent[fid] = r.get("parent")
        folders.append({"id": fid, "name": name, "parent": parent[fid]})
    for fid in parent:
        at, deep = fid, 0
        while at is not None:
            if not isinstance(at, str) or at not in parent:
                raise ValueError("A folder is in one that isn't there.")
            at, deep = parent[at], deep + 1
            if deep > PLFOLDERS_DEEP:
                raise ValueError("Folders can't be inside themselves, or more than %d deep." % PLFOLDERS_DEEP)
    for pid, fid in lists.items():
        if not 1 <= len(pid) <= 64 or not isinstance(fid, str) or fid not in parent:
            raise ValueError("A playlist is in a folder that isn't there.")
    return folders, dict(lists)


def folders_save(body):
    """POST /api/playlist-folders. Returns (code, answer)."""
    with _plf_lock:
        try:
            kept = folders_load()
        except ValueError:
            return 500, {"error": "Atlas can't read the folders it keeps. Nothing was changed."}
        try:
            folders, lists = folders_clean(body)
        except ValueError as e:
            return 400, {"error": str(e)}
        if type(body.get("v")) is not int or body["v"] != kept["v"]:
            return 409, kept
        new = {"v": kept["v"] + 1, "folders": folders, "in": lists}
        if kept["v"]:
            write_json_atomic(HOME, os.path.basename(PLFOLDERS_FILE)[:-5] + ".prev.json", kept)
        write_json_atomic(HOME, os.path.basename(PLFOLDERS_FILE), new)
        return 200, new


def api_songkeys(by_nd=False, accept_gzip=False, inm=None):
    """GET /api/songkeys: songkeys.json as it is, each row with "use" added (the key to go by: the song's own tag
    when it has one, else the worked-out one). ?by=nd gives the rows under Navidrome's song ids, for players that
    know a song by that (the desktop app); each row then says its song as "t". Before the first build:
    {"songs": {}, "none": true}. Returns (code, body, headers)."""
    try:
        mt = os.path.getmtime(SONGKEYS_FILE)
    except OSError:
        mt = 0
    if _songkeys["mt"] != mt:
        d = load_json(SONGKEYS_FILE, None) if mt else None
        ok = isinstance(d, dict) and isinstance(d.get("songs"), dict)
        songs = {k: dict(r, use=text(r.get("own")) or text(r.get("tag")))
                 for k, r in (d["songs"] if ok else {}).items() if isinstance(r, dict)}
        head = {"v": 1, "at": num(d.get("at"), int) if ok else 0}
        if not ok:
            head["none"] = True
        out = {}
        for name, rows in (("t", songs), ("nd", {r["nd"]: dict(r, t=k) for k, r in songs.items() if r.get("nd")})):
            raw = json.dumps(dict(head, by=name, songs=rows), ensure_ascii=False, separators=(",", ":")).encode("utf-8")
            out[name] = (raw, gzip.compress(raw, 6))
        _songkeys.update(mt=mt, out=out)
    name = "nd" if by_nd else "t"
    return packed("songkeys-%s-%d" % (name, int(mt * 1000)), *_songkeys["out"][name], accept_gzip, inm)


MB_URL = ("https://musicbrainz.org/ws/2/release/%s?inc=recordings+artist-rels+work-rels+"
          "recording-level-rels+work-level-rels&fmt=json")
_mb_last = [0.0]
_mb_gate_lock = threading.Lock()


def mb_gate():
    """MusicBrainz asks for at most one request a second; the nightly build and quick-add searches share this gap."""
    with _mb_gate_lock:
        wait = 1.1 - (time.time() - _mb_last[0])
        if wait > 0:
            time.sleep(wait)
        _mb_last[0] = time.time()


def mb_cached(url, path, budget):
    """One MusicBrainz lookup, cached on disk for 120 days, at most one request every 1.1 s."""
    os.makedirs(MB_DIR, exist_ok=True)
    fresh = os.path.exists(path) and time.time() - os.path.getmtime(path) < 120 * 86400
    if os.path.exists(path) and (fresh or budget[0] <= 0):
        return load_json(path, None)
    if budget[0] <= 0:
        return None
    budget[0] -= 1
    for attempt in range(4):
        mb_gate()
        try:
            data = json.loads(http_get(url))
            write_json_atomic(MB_DIR, path, data)
            return data
        except urllib.error.HTTPError as e:
            if e.code == 404:
                write_json_atomic(MB_DIR, path, {"error": 404})
                return None
            time.sleep(3 + attempt * 3)
        except (urllib.error.URLError, OSError, ValueError) as e:
            log("musicbrainz error", url.split("?")[0][-48:], e)
            time.sleep(3 + attempt * 3)
    return load_json(path, None)


def mb_release(mbid, budget):
    return mb_cached(MB_URL % mbid, os.path.join(MB_DIR, mbid + ".json"), budget)


# ---------------------------------------------------------------- quick add: MusicBrainz search and covers (0.5.3)

_mbs_mem = {}
_mbs_slots = threading.BoundedSemaphore(3)
_caa_slots = threading.BoundedSemaphore(4)


def lucene(words):
    """Plain words, safe inside a MusicBrainz (Lucene) query."""
    return re.sub(r'([+\-&|!(){}\[\]^"~*?:\\/])', r"\\\1", " ".join(words.lower().split()))


def mb_fetch(url):
    """One MusicBrainz request through the shared gap, with one retry when it says it's busy."""
    if not _mbs_slots.acquire(blocking=False):
        raise BlockingIOError("busy")
    try:
        for attempt in (0, 1):
            mb_gate()
            try:
                return json.loads(http_get(url, timeout=12))
            except urllib.error.HTTPError as e:
                if e.code != 503 or attempt:
                    raise
                time.sleep(2)
    finally:
        _mbs_slots.release()


def mb_kept(key, fetch):
    """fetch()'s answer, kept 7 days in memory and on disk under key."""
    hit = _mbs_mem.get(key)
    if hit and time.time() - hit[0] < 7 * 86400:
        return hit[1]
    path = os.path.join(MBS_DIR, key + ".json")
    if os.path.exists(path) and time.time() - os.path.getmtime(path) < 7 * 86400:
        res = load_json(path, None)
        if isinstance(res, (list, dict)):
            _mbs_mem[key] = (os.path.getmtime(path), res)
            return res
    res = fetch()
    write_json_atomic(MBS_DIR, path, res)
    if len(_mbs_mem) > 500:
        _mbs_mem.clear()
    _mbs_mem[key] = (time.time(), res)
    return res


def credit_name(credits):
    return "".join(text(c.get("name") or (c.get("artist") or {}).get("name")) + text(c.get("joinphrase"))
                   for c in credits or [] if isinstance(c, dict)).strip()


def rg_row(g):
    year = text(g.get("first-release-date"))[:4]
    return {"mbid": g["id"], "title": text(g.get("title")), "artist": credit_name(g.get("artist-credit")),
            "year": year if year.isdigit() else "", "type": text(g.get("primary-type")).lower(),
            "secondary": [text(x).lower() for x in g.get("secondary-types") or []], "score": int(g.get("score") or 0)}


def mb_two_fields(q, field):
    """"Artist - Title" searches both fields, either way round (quickadd1: TikTok writes "Song - Artist", and the quick
    add page is where those get typed); anything else searches either."""
    parts = re.split(r"\s+[-–—]\s+", q, maxsplit=1)
    if len(parts) == 2 and parts[0].strip() and parts[1].strip():
        a, b = lucene(parts[0]), lucene(parts[1])
        return "(%s:(%s) AND artist:(%s)) OR (%s:(%s) AND artist:(%s))" % (field, b, a, field, a, b)
    w = lucene(q)
    return "%s:(%s) OR artist:(%s)" % (field, w, w)


def pick_release(rels):
    """The release a song is best known from: an official album first, then EP or single, then a compilation or
    anything else; oldest first. A date with only the year counts as that year's end (quickadd1: "Bravo: The Hits
    2024", dated 2024, came before Chappell Roan's single of 2024-06-28)."""
    def rank(r):
        g = r.get("release-group") or {}
        t = text(g.get("primary-type")).lower()
        sec = g.get("secondary-types") or []
        d = text(r.get("date")) or "9999"
        return (0 if r.get("status") == "Official" else 1, {"album": 0, "ep": 1, "single": 2}.get(t, 3) + (3 if sec else 0),
                d + "-99" * max(0, (10 - len(d)) // 3))
    rels = [r for r in rels or [] if isinstance(r, dict)]
    return min(rels, key=rank) if rels else None


def rec_row(r):
    rel = pick_release(r.get("releases"))
    g = (rel or {}).get("release-group") or {}
    year = (text(r.get("first-release-date")) or text((rel or {}).get("date")))[:4]
    return {"mbid": r["id"], "title": text(r.get("title")), "artist": credit_name(r.get("artist-credit")),
            "album": text((rel or {}).get("title")), "rg": text(g.get("id")) if is_uuid(text(g.get("id"))) else "",
            "year": year if year.isdigit() else "", "length": round((r.get("length") or 0) / 1000), "score": int(r.get("score") or 0)}


def artist_row(a):
    begin = text((a.get("life-span") or {}).get("begin"))[:4]
    return {"mbid": a["id"], "name": text(a.get("name")), "type": text(a.get("type")), "country": text(a.get("country")),
            "about": text(a.get("disambiguation")), "begin": begin if begin.isdigit() else "", "score": int(a.get("score") or 0)}


# A MusicBrainz ID, or a musicbrainz.org link to one, typed into the quick add (Joey, Dec 8: "use the ID to search
# musicbrainz and populate the data"). Looked up as what the tab asks for; a release's ID gives its album.
MB_LINK = re.compile(r"musicbrainz\.org/(release-group|release|recording|artist)/([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})", re.I)
MB_IDS = {"album": ("release-group", "release"), "song": ("recording",), "artist": ("artist",)}
MB_INC = {"release-group": "artist-credits", "release": "release-groups+artist-credits",
          "recording": "artist-credits+releases+release-groups", "artist": ""}


def mb_id_in(q):
    """(what a link says it is, or None for a bare ID; the ID), or None when q is neither."""
    m = MB_LINK.search(q)
    if m:
        return m.group(1).lower(), m.group(2).lower()
    return (None, q.strip().lower()) if is_uuid(q) else None


def mb_by_id(entity, mbid):
    """That one thing as a search row, or None when MusicBrainz has no such album, song or artist."""
    try:
        d = mb_fetch("%s/%s/%s?%sfmt=json" % (MB_WS, entity, mbid, "inc=%s&" % MB_INC[entity] if MB_INC[entity] else ""))
    except urllib.error.HTTPError as e:
        if e.code in (400, 404):
            return None
        raise
    if entity == "release":                     # the album this release is one pressing of
        d = dict(d.get("release-group") or {}, **{"artist-credit": (d.get("release-group") or {}).get("artist-credit") or d.get("artist-credit")})
    if not is_uuid(text(d.get("id"))):
        return None
    return dict({"release-group": rg_row, "release": rg_row, "recording": rec_row, "artist": artist_row}[entity](d), score=100)


def mb_id_rows(ident, kind):
    """The row for a typed ID. When it is another kind of thing than the tab asks for, {"is": that kind}, so the
    page can show it under the right tab."""
    entity, mbid = ident
    mine = MB_IDS[kind]
    for e in ([entity] if entity else mine + tuple(e for k in MB_IDS if k != kind for e in MB_IDS[k])):
        row = mb_by_id(e, mbid)
        if row:
            return [row] if e in mine else {"is": next(k for k in MB_IDS if e in MB_IDS[k])}
    return []


def mb_search_raw(q, kind="album"):
    """Search results, kept 7 days in memory and on disk. Raises on a failed lookup."""
    norm = " ".join(q.lower().split())
    ident = mb_id_in(q)
    if ident:                                   # its own key: a name search for the same text may be kept as "nothing"
        norm = "id|%s|%s|%s" % (kind, ident[0] or "", ident[1])
    # "2|": searches since quickadd1 look both ways round; one kept from before may be "nothing" for "Song - Artist"
    key = hashlib.sha1(("2|" + (norm if kind == "album" and not ident else kind + "|" + norm)).encode("utf-8")).hexdigest()

    def fetch():
        if ident:
            return mb_id_rows(ident, kind)
        if kind == "song":
            url = MB_WS + "/recording?" + urllib.parse.urlencode({"query": mb_two_fields(q, "recording"), "limit": 25, "fmt": "json"})
            data, res, seen = mb_fetch(url), [], set()
            for r in data.get("recordings") or []:
                if not is_uuid(text(r.get("id"))) or r.get("video"):
                    continue
                row = rec_row(r)
                k = fold(row["artist"]) + "|" + norm_title(row["title"])
                if k in seen:
                    continue
                seen.add(k)
                res.append(row)
                if len(res) == 8:
                    break
            return res
        if kind == "artist":
            w = lucene(q)
            url = MB_WS + "/artist?" + urllib.parse.urlencode({"query": "artist:(%s) OR alias:(%s)" % (w, w), "limit": 8, "fmt": "json"})
            return [artist_row(a) for a in mb_fetch(url).get("artists") or [] if is_uuid(text(a.get("id")))]
        url = MB_WS + "/release-group?" + urllib.parse.urlencode({"query": mb_two_fields(q, "releasegroup"), "limit": 8, "fmt": "json"})
        return [rg_row(g) for g in mb_fetch(url).get("release-groups") or [] if is_uuid(text(g.get("id")))]

    return mb_kept(key, fetch)


def mb_discography_raw(mbid):
    def fetch():
        groups, name, off = [], "", 0
        while off < 300:
            url = MB_WS + "/release-group?" + urllib.parse.urlencode({"artist": mbid, "type": "album|ep|single", "inc": "artist-credits",
                                                                      "limit": 100, "offset": off, "fmt": "json"})
            data = mb_fetch(url)
            page = data.get("release-groups") or []
            for g in page:
                if is_uuid(text(g.get("id"))):
                    row = rg_row(g)
                    groups.append(row)
                    for c in g.get("artist-credit") or []:
                        if isinstance(c, dict) and (c.get("artist") or {}).get("id") == mbid:
                            name = name or text(c["artist"].get("name"))
            off += len(page)
            if not page or off >= int(data.get("release-group-count") or 0):
                break
        groups.sort(key=lambda g: (g["year"] or "9999", g["title"].lower()))
        return {"mbid": mbid, "name": name, "groups": groups}
    return mb_kept(hashlib.sha1(("disc|" + mbid).encode()).hexdigest(), fetch)


_match = {"mt": None, "m": None}
_lib_artists = {"mt": None, "n": {}}


def match_now():
    """match.json (library songs by recording and by artist|title), read again only when it changes."""
    try:
        mt = os.path.getmtime(MATCH_FILE)
    except OSError:
        return {}
    if _match["mt"] != mt:
        _match.update(mt=mt, m=load_json(MATCH_FILE, {}))
    return _match["m"] or {}


def library_artists():
    """Albums per artist id in the library, from the last build."""
    try:
        mt = os.path.getmtime(LIB_FILE)
    except OSError:
        return {}
    if _lib_artists["mt"] != mt:
        n = Counter(r[3] for r in load_json(LIB_FILE, {}).get("albums", []) if r[3])
        _lib_artists.update(mt=mt, n=dict(n))
    return _lib_artists["n"]


_lib_albums = {"mt": None, "a": {}}


def library_albums():
    """{album key: (Navidrome's id, when beets took it in)} from the last build. The desktop app opens an album by
    Navidrome's id, and says when something you wanted came in (wishapp1)."""
    try:
        mt = os.path.getmtime(LIB_FILE)
    except OSError:
        return {}
    if _lib_albums["mt"] != mt:
        came = {k: int(v[4] or 0) for k, v in (match_now().get("albums") or {}).items() if len(v) > 4}
        rows = load_json(LIB_FILE, {}).get("albums") or []
        _lib_albums.update(mt=mt, a={r[0]: (r[13], came.get(r[0], 0)) for r in rows if len(r) > 13 and r[13]})
    return _lib_albums["a"]


def at_navidrome(key):
    """What says where a library album is for a player: {"nd": its id, "came": when it came in}, or nothing."""
    nd, came = library_albums().get(key) or ("", 0)
    return {"nd": nd, "came": came} if nd else {}


def mark_albums(rows):
    idx = have_index()
    wants = load_wants()
    by_mbid = {w.get("mbid"): w for w in wants if w.get("mbid")}
    by_key = {want_key(w["kind"], w["artist"], w["title"]): w for w in wants}
    out = []
    for r in rows:
        r = dict(r)
        r["owned"] = ((idx["rg"].get(r["mbid"]) or idx["alb"].get(fold(r["artist"]) + "|" + norm_title(r["title"]))) if idx else None)
        w = by_mbid.get(r["mbid"]) or by_key.get(want_key("album", r["artist"], r["title"]))
        r["wanted"] = w.get("id") if w else None
        r.update(at_navidrome(r["owned"]))
        if idx and r.get("type") == "single" and not r["owned"] and not r.get("secondary") and fold(r["artist"]) + "|" + norm_title(r["title"]) in idx["at"]:
            r["song"] = True          # its song is here, on an album or by itself (wishapp2)
        out.append(r)
    return out


def mb_error(e):
    if isinstance(e, BlockingIOError):
        return 429, {"error": "Still looking up your last search. Try again in a second."}
    log("musicbrainz lookup failed", e)
    if isinstance(e, urllib.error.HTTPError) and e.code == 503:
        return 503, {"error": "MusicBrainz is busy right now. Try again in a minute."}
    return 502, {"error": "MusicBrainz didn't answer. Try again in a minute."}


# ---------------------------------------------------------------- an artist's best known songs (topsongs1, server 0.6.75)
# For the artist page of the iPhone and iPad app (Joey, Dec 27: "Yes, build it"). ListenBrainz counts what everybody there
# plays. It tells that only to somebody with a token, so Joey's own is asked for once, by scripts/lb_token.py in the NAS's
# terminal. It goes to ListenBrainz and nowhere else: never to a page, never into the log.

TOP_KEEPS, TOP_SONGS = 7 * 86400, 40
TOP_LIVE = re.compile(r"\s*[\(\[][^\)\]]*\blive\b[^\)\]]*[\)\]]", re.I)
_top_lock = threading.Lock()


def lb_token():
    try:
        with open(LB_TOKEN_FILE, encoding="utf-8") as f:
            return f.read().strip() or None
    except (OSError, ValueError):
        return None


def top_songs_rows(found):
    """ListenBrainz's list, most played first, as Atlas keeps it. It has a song once for every recording of it (live, a
    remaster, another edition): the one played most stands for all."""
    rows, seen = [], set()
    for f in sorted((f for f in found if isinstance(f, dict)), key=lambda f: -num(f.get("total_listen_count"), int)):
        title, mbid, key = text(f.get("recording_name")).strip(), text(f.get("recording_mbid")).lower(), norm_title(TOP_LIVE.sub("", text(f.get("recording_name"))))
        if not title or not is_uuid(mbid) or key in seen:
            continue
        seen.add(key)
        rows.append({"mbid": mbid, "title": title, "artist": text(f.get("artist_name")), "album": text(f.get("release_name")),
                     "ms": int(num(f.get("length"), int)), "plays": int(num(f.get("total_listen_count"), int)),
                     "names": [n for n in (text(a.get("artist_credit_name")) for a in f.get("artists") or [] if isinstance(a, dict)) if n]})
        if len(rows) == TOP_SONGS:
            break
    return rows


def top_songs_asked(mbid):
    """(ListenBrainz's list for this artist, None), or (None, what to say instead)."""
    token = lb_token()
    if not token:
        return None, (409, {"error": "Atlas has no ListenBrainz token yet, so it can't ask for the best known songs.", "why": "token"})
    try:
        found = json.loads(http_get(LB_API + "popularity/top-recordings-for-artist/" + mbid, timeout=12, token=token))
        return (found if isinstance(found, list) else []), None
    except urllib.error.HTTPError as e:
        log("best known songs: ListenBrainz answered %d" % e.code)
        if e.code in (401, 403):
            return None, (502, {"error": "ListenBrainz refused Atlas's token. Put in a new one.", "why": "token"})
        return None, (503, {"error": "ListenBrainz is busy right now. Try again in a minute.", "why": "later"})
    except (OSError, ValueError) as e:
        log("best known songs: ListenBrainz didn't answer,", type(e).__name__)
        return None, (502, {"error": "ListenBrainz didn't answer. Try again in a minute.", "why": "later"})


def api_top_songs(mbid):
    """GET /api/topsongs/<the artist's MusicBrainz id>: {"artist", "at", "songs": [{mbid, title, artist, album, ms, plays,
    owned, ownedAlbum, wanted, nd}]}, best known first. nd is the song in Navidrome, or None when it isn't in the library.
    Asked of ListenBrainz once a week for an artist somebody looks at. When it can't say, what it said before stays."""
    if not is_uuid(mbid):
        return 404, {"error": "not found"}
    path, wrong = os.path.join(MBS_DIR, "top-%s.json" % mbid), None

    def had():
        d = load_json(path, None)
        return d if isinstance(d, dict) and isinstance(d.get("songs"), list) else None

    def fresh(d):
        return d and time.time() - num(d.get("at"), int) < TOP_KEEPS

    kept = had()
    if not fresh(kept):
        with _top_lock:                         # one question at a time; the one before may have been about the same artist
            kept = had()
            if not fresh(kept):
                found, wrong = top_songs_asked(mbid)
                if not wrong:
                    kept = {"at": int(time.time()), "songs": top_songs_rows(found)}
                    write_json_atomic(MBS_DIR, path, kept)
    if not kept:
        return wrong
    nd = match_now().get("nd") or {}
    return 200, {"artist": mbid, "at": kept["at"], "songs": [dict(r, nd=nd.get(r["owned"])) for r in mark_songs(kept["songs"])]}


# ---------------------------------------------------------------- new releases (releases1, server 0.6.28)
# Joey, Dec 15: "Any artist I currently have in my library, pull recent releases and store it on the front page,
# below wishlist above fixes." Once a day Atlas asks MusicBrainz, where beets gets its tags, what the library's
# artists put out from REL_BACK days ago up to two years ahead (an announced album has its date already). One search
# covers REL_BATCH artists by their MusicBrainz IDs (arid), so a pass is a dozen or so requests through mb_gate.
# Nothing but those IDs goes out. An artist without a MusicBrainz ID can't be asked about and is listed instead.
REL_FILE = os.path.join(HOME, "releases.json")
REL_EVERY = int(os.environ.get("ATLAS_RELEASES_EVERY", "86400"))
REL_WAIT = int(os.environ.get("ATLAS_RELEASES_WAIT", "120"))     # after Atlas starts, before the first look
REL_BACK, REL_AHEAD, REL_BATCH, REL_PAGES = 180, 730, 25, 5
REL_TYPES = ("album", "ep", "single")
REL_SKIP = {"compilation", "dj-mix", "interview", "audiobook", "audio drama", "spokenword", "field recording"}
_rel = {"running": False, "error": "", "failed": 0, "done": 0, "of": 0}
_rel_lock = threading.Lock()


def rel_artists():
    """({MusicBrainz ID: name} of the library's artists, [names of the ones without an ID]) from the last build."""
    ids, noid = {}, []
    for r in (load_json(LIB_FILE, {}) or {}).get("artists") or []:
        i = text(r[0]).lower()
        if i == VA_MBID:
            continue
        if is_uuid(i):
            ids[i] = text(r[1])
        elif text(r[1]).strip():
            noid.append(text(r[1]))
    return ids, sorted(noid, key=str.lower)


def rel_fetch(q, off):
    """One page of a release-group search, through the shared one-a-second gap; a busy MusicBrainz is asked again."""
    url = MB_WS + "/release-group?" + urllib.parse.urlencode({"query": q, "limit": 100, "offset": off, "fmt": "json"})
    for attempt in range(4):
        mb_gate()
        try:
            return json.loads(http_get(url, timeout=20))
        except urllib.error.HTTPError as e:
            if e.code not in (429, 500, 502, 503, 504) or attempt == 3:
                raise
        except (urllib.error.URLError, OSError, ValueError):
            if attempt == 3:
                raise
        time.sleep(3 + attempt * 4)


def rel_group(g, ids):
    """A release group from the search as a row ({mbid, title, artist, date, type, secondary, arids: the library
    artists credited}), or None: no date, not an album, EP or single, or a compilation and the like."""
    gid, date = text(g.get("id")).lower(), text(g.get("first-release-date"))[:10]
    kind = text(g.get("primary-type")).lower()
    sec = [text(x).lower() for x in g.get("secondary-types") or []]
    if not is_uuid(gid) or not date[:4].isdigit() or kind not in REL_TYPES or REL_SKIP.intersection(sec):
        return None
    arids = []
    for c in g.get("artist-credit") or []:
        i = text(((c.get("artist") or {}) if isinstance(c, dict) else {}).get("id")).lower()
        if i in ids and i not in arids:
            arids.append(i)
    if not arids:
        return None
    return {"mbid": gid, "title": text(g.get("title")), "artist": credit_name(g.get("artist-credit")), "date": date,
            "type": kind, "secondary": sec, "arids": arids}


def releases_pass(now=None):
    """Ask MusicBrainz about every library artist and write releases.json; returns what it wrote. Raises when a
    search fails for good, and then the last releases.json stays as it was."""
    now = now or time.time()
    ids, noid = rel_artists()
    day = lambda t: datetime.fromtimestamp(t, timezone.utc).strftime("%Y-%m-%d")
    frm, to = day(now - REL_BACK * 86400), day(now + REL_AHEAD * 86400)
    keys = sorted(ids)
    batches = [keys[i:i + REL_BATCH] for i in range(0, len(keys), REL_BATCH)]
    _rel.update(done=0, of=len(batches))
    groups, cut = {}, False
    for b in batches:
        q, off = "arid:(%s) AND firstreleasedate:[%s TO %s]" % (" OR ".join(b), frm, to), 0
        for page_no in range(REL_PAGES):
            data = rel_fetch(q, off)
            page = data.get("release-groups") or []
            for g in page:
                row = rel_group(g, ids)
                if not row:
                    continue
                old = groups.get(row["mbid"])
                if old:     # two library artists on one release, asked about in different searches
                    old["arids"] += [i for i in row["arids"] if i not in old["arids"]]
                else:
                    groups[row["mbid"]] = row
            off += len(page)
            if not page or off >= int(data.get("count") or 0):
                break
            cut = cut or page_no == REL_PAGES - 1
        _rel["done"] += 1
    rows = sorted(groups.values(), key=lambda r: r["title"].lower())
    rows.sort(key=lambda r: r["date"], reverse=True)
    rec = {"v": 1, "at": datetime.fromtimestamp(now, timezone.utc).isoformat(timespec="seconds"), "ts": int(now),
           "from": frm, "to": to, "checked": len(ids), "noid": noid, "cut": cut, "groups": rows}
    write_json_atomic(HOME, "releases.json", rec)
    return rec


def releases_run(why):
    """One pass, unless one is running already (then False)."""
    with _rel_lock:
        if _rel["running"]:
            return False
        _rel.update(running=True, error="")
    try:
        rec = releases_pass()
        _rel["failed"] = 0
        log("new releases (%s): %d artists checked, %d release groups" % (why, rec["checked"], len(rec["groups"])))
    except Exception as e:
        _rel.update(failed=time.time(), error="MusicBrainz is busy" if isinstance(e, urllib.error.HTTPError) and e.code in (429, 503)
                    else "MusicBrainz didn't answer")
        log("new releases failed:", type(e).__name__, str(e)[:200])
    finally:
        _rel["running"] = False
    return True


def releases_due(now, last, failed, building):
    """A pass is due a day after the last one, an hour after a failed one, never during a build."""
    return not building and now - last >= REL_EVERY and now - failed >= 3600


def releases_loop():
    time.sleep(REL_WAIT)
    while True:
        try:
            if not _rel["running"] and releases_due(time.time(), int((load_json(REL_FILE, {}) or {}).get("ts") or 0),
                                                    _rel["failed"], STATUS.get("state") == "building"):
                releases_run("daily")
        except Exception as e:
            log("new releases check failed:", e)
        time.sleep(600)


REL_IGNORE = "releases-ignored.json"


def rel_ignore_key(g):
    return text(g.get("mbid")).lower() if is_uuid(g.get("mbid")) else fold(text(g.get("artist"))) + "|" + norm_title(text(g.get("title")))


def releases_ignored():
    d = load_json(os.path.join(HOME, REL_IGNORE), {}) or {}
    return [x for x in d.get("ignored") or [] if isinstance(x, dict) and x.get("key")]


_rel_ign = threading.Lock()


def releases_ignore(body):
    """POST /api/releases {"action": "ignore"|"unignore", "mbid", "artist", "title"}: keep a new release off the home
    page, or bring it back (Joey, Dec 19: "add a click to say 'Ignore', which removes the ignored EPs from the
    homepage", slskmerge1). Kept in atlas/releases-ignored.json; the daily pass doesn't touch it."""
    g = {"mbid": text(body.get("mbid"))[:40], "artist": text(body.get("artist"))[:300], "title": text(body.get("title"))[:300]}
    if not is_uuid(g["mbid"]) and not (g["artist"].strip() and g["title"].strip()):
        return 400, {"error": "Say which release."}
    key = rel_ignore_key(g)
    with _rel_ign:
        rows = [x for x in releases_ignored() if x["key"] != key]
        if body.get("action") == "ignore":
            rows.append(dict(g, key=key, at=int(time.time())))
        write_json_atomic(HOME, REL_IGNORE, {"ignored": rows[-2000:]})
    return 200, {"ok": True, "ignored": len(rows)}


def releases_view():
    """GET /api/releases: the last pass, each release group marked owned (its album key), wanted (the want's id) and
    ignored (Ignore on the home page)."""
    rec = load_json(REL_FILE, {}) or {}
    ign = {x["key"] for x in releases_ignored()}
    return {"at": rec.get("at") or "", "ts": rec.get("ts") or 0, "from": rec.get("from") or "", "checked": rec.get("checked") or 0,
            "noid": rec.get("noid") or [], "cut": bool(rec.get("cut")), "every": REL_EVERY, "running": _rel["running"],
            "progress": [_rel["done"], _rel["of"]] if _rel["running"] else None, "error": _rel["error"],
            "groups": [dict(g, ignored=rel_ignore_key(g) in ign) for g in mark_albums(rec.get("groups") or [])]}


def api_mb_search(q):
    kind = text((q.get("kind") or ["album"])[0])
    kind = kind if kind in ("album", "song", "artist") else "album"
    q = re.sub(r"[\x00-\x1f]+", " ", text((q.get("q") or [""])[0])).strip()[:200]
    if len(q) < 2:
        return 400, {"error": "Type at least two letters."}
    try:
        res = mb_search_raw(q, kind)
    except (BlockingIOError, urllib.error.URLError, OSError, ValueError) as e:
        return mb_error(e)
    if isinstance(res, dict):                   # a typed ID that is another kind of thing: the page switches tabs
        return 200, {"q": q, "kind": kind, "results": [], "is": res.get("is")}
    if kind == "album":
        return 200, {"q": q, "kind": kind, "results": mark_albums(res)}
    if kind == "artist":
        have = library_artists()
        return 200, {"q": q, "kind": kind, "results": [dict(r, albums=have.get(r["mbid"], 0)) for r in res]}
    return 200, {"q": q, "kind": kind, "results": mark_songs(res)}


def mark_songs(rows):
    """Songs from outside, each with "owned" (the song in the library, or None), "ownedAlbum", and "wanted" (its item on
    the wishlist, or None). A row can bring "names", everyone it is by, when "artist" is all of them in one."""
    m, wants, out = match_now(), load_wants(), []
    by_mbid = {w.get("mbid"): w for w in wants if w.get("mbid")}
    by_key = {want_key(w["kind"], w["artist"], w["title"]): w for w in wants}
    for r in rows:
        r = dict(r)
        names = [r["artist"]] + (r.pop("names", None) or [])
        k = (m.get("rec") or {}).get(r["mbid"]) or next(filter(None, ((m.get("at") or {}).get(fold(n) + "|" + norm_title(r["title"])) for n in names)), None)
        t = (m.get("t") or {}).get(k) if k else None
        r["owned"] = k if t else None
        r["ownedAlbum"] = t[4] if t else None
        w = by_mbid.get(r["mbid"]) or next(filter(None, (by_key.get(want_key("song", n, r["title"])) for n in names)), None)
        r["wanted"] = w.get("id") if w else None
        out.append(r)
    return out


def api_mb_discography(mbid):
    if not is_uuid(mbid):
        return 404, {"error": "not found"}
    try:
        d = mb_discography_raw(mbid)
    except (BlockingIOError, urllib.error.URLError, OSError, ValueError) as e:
        return mb_error(e)
    return 200, {"mbid": d["mbid"], "name": d["name"], "albums": library_artists().get(mbid, 0), "groups": mark_albums(d["groups"])}


_lib = {"key": None, "raw": None, "gz": None, "lraw": None, "lgz": None, "tag": ""}
LIB_V = 2   # 2 (0.6.12): the listens moved out to GET /api/listens, timestamps as gaps; albums got a last-played column
_lib_lock = threading.Lock()


def lib_key():
    out = []
    for f in (LIB_FILE, LISTENS_FILE, MATCH_FILE):
        try:
            out.append(os.path.getmtime(f))
        except OSError:
            out.append(0)
    return tuple(out)


def day_ts(d):
    try:
        return calendar.timegm(time.strptime(d[:10], "%Y-%m-%d"))
    except (TypeError, ValueError):
        return 0


def lib_rows(albums, tracks, artists, people, wish, points, analyzed=0):
    """What a build knows, as the rows GET /api/lib sends (their columns are documented in the app's real.js): the
    albums newest first, each album's songs in order, the artists and the people by how many songs they have. It is
    written to lib.json, and build_lib adds what changes between builds. The arguments are _build's own tables."""
    arows, more, trows, pacc, own = [], [], [], {}, defaultdict(list)
    for a in sorted(albums.values(), key=lambda a: -a["addedTs"]):
        key, aid = a["key"], a["artists"][0][0] if a["artists"] else None
        ts = sorted((tracks[k] for k in a["tracks"]), key=lambda t: (t["disc"], t["no"], t["title"]))
        crowd = defaultdict(lambda: {"roles": Counter(), "tracks": set()})
        for t in ts:
            for pid, name, role, _ in t["credits"]:
                crowd[pid]["name"] = name
                crowd[pid]["roles"][role] += 1
                crowd[pid]["tracks"].add(t["key"])
            tar = t["artists"][0][0] if t["artists"] else aid
            trows.append([t["key"], t["title"] or "", key, None if tar == aid else tar,
                          None if (t["artist"] or a["artist"]) == a["artist"] else t["artist"],
                          t["no"] or 0, round(t["len"] or 0), t["plays"] or 0, t["bpm"] or 0, t["disc"] or 1,
                          points.get(t["key"]), t["en"] or ""])
        credits = []
        for pid, v in sorted(crowd.items(), key=lambda kv: (-len(kv[1]["tracks"]), kv[1]["name"])):
            roles, n = [r for r, _ in v["roles"].most_common()], len(v["tracks"])
            if len(credits) < 12:
                credits.append([v["name"], roles[0], pid])
            x = pacc.setdefault(pid, {"roles": Counter(), "albums": [], "tracks": 0, "artists": Counter()})
            for r in roles:
                x["roles"][r] += n
            x["albums"].append(key)
            x["tracks"] += n
            if aid:
                x["artists"][aid] += n
        own[aid].append(key)
        fmts = Counter(t["fmt"] for t in ts if t["fmt"])
        arows.append([key, a["title"], a["artist"], aid, a["year"] or 0, a["fam"], day_ts(a["added"]),
                      fmts.most_common(1)[0][0] if fmts else "", a["cover"], a["mb"] or "", credits, a["accent"] or "",
                      a["type"] or "", a["nd"] or ""])
        more.append([a["dis"] or "", a["en"] or "", 1 if a["live"] else 0])
    alist = []
    for ar in artists.values():
        if ar["tracks"] or ar["albums"]:
            mine = sorted(ar["albums"], key=lambda k: (albums[k]["year"] or 9999, albums[k]["title"]))
            alist.append([ar["id"], ar["name"], ar["fam"], len(ar["tracks"]), ar["plays"],
                          ar.get("photo") or next((albums[k]["cover"] for k in mine if albums[k]["cover"]), None),
                          own.get(ar["id"], []), ar.get("en") or ""])
    alist.sort(key=lambda r: (-r[3], r[1].lower()))
    artist_ids = {r[0] for r in alist}
    plist = []
    for p in sorted(people.values(), key=lambda p: (-len(p["tracks"]), p["name"].lower())):
        x = pacc.get(p["id"])
        if x:
            top = p["roles"].most_common(1)[0][0]
            plist.append([p["id"], p["name"], dict(x["roles"]), x["albums"], x["tracks"], dict(x["artists"]),
                          p["id"] if p["id"] in artist_ids else None, top, ROLE_FAMILY.get(top, "production"),
                          p.get("photo")])
    missing = [[s["rank"], w["name"], s["title"], s["album"] or "", w.get("artistId")]
               for w in sorted(wish, key=lambda w: (-sum(1 for s in w["songs"] if not s["owned"]), w["name"].lower()))
               for s in w["songs"] if not s["owned"]]
    missing.sort(key=lambda x: (x[0], x[1].lower()))
    return {"generated": datetime.now(timezone.utc).isoformat(timespec="seconds"),
            "counts": {"albums": len(albums), "tracks": len(tracks),
                       "hours": round(sum(t["len"] for t in tracks.values()) / 3600, 1), "artists": len(alist),
                       "people": len(people), "missing": len(missing), "analyzed": analyzed,
                       "plays": sum(t["plays"] for t in tracks.values())},
            "map": bool(points), "families": [[n, col] for n, col, _ in FAMILIES],
            "albums": arows, "more": more, "tracks": trows, "artists": alist, "people": plist,
            "topMissing": missing[:400]}


def build_lib():
    """The app's library (GET /api/lib): the last build's rows (lib.json) and what changes between builds, which is
    the listens and, from them, each album's last play."""
    snap = load_json(LIB_FILE, None)
    if not snap:
        return None
    albums, tracks = snap["albums"], snap["tracks"]
    tix = {t[0]: i for i, t in enumerate(tracks)}
    lis = {"ts": [], "ti": [], "to": [], "outside": []}
    user = settings().get("listenbrainz") or ""
    st = load_json(LISTENS_FILE, {}) if user else {}
    m = load_json(MATCH_FILE, {}) if st.get("user") == user and user else {}
    if m:
        oix = {}
        for ts, artist, title, release, rec in sorted(st.get("rows", []), key=lambda r: r[0]):
            k = (m["rec"].get(rec) if rec else None) or m["at"].get(fold(artist) + "|" + norm_title(title))
            lis["ts"].append(ts)
            if k in tix:
                lis["ti"].append(tix[k])
                lis["to"].append(-1)
            else:
                ok = fold(artist) + "|" + norm_title(title)
                if ok not in oix:
                    oix[ok] = len(lis["outside"])
                    lis["outside"].append([title, artist, release if release and release != "x" else ""])
                lis["ti"].append(-1)
                lis["to"].append(oix[ok])
    last_played(albums, tracks, lis)
    for row, m in zip(albums, snap["more"]):    # after last played: the disambiguation (0.6.13), the English name
        row.extend(m)                           # (0.6.15), and 1 when the album has an animated cover (0.6.21)
    return {"v": LIB_V, "now": int(time.time()), "user": user, "generated": snap["generated"], "counts": snap["counts"],
            "map": snap["map"], "families": snap["families"], "albums": albums, "tracks": tracks,
            "artists": snap["artists"], "people": snap["people"], "listens": lis, "topMissing": snap["topMissing"]}


def last_played(albums, tracks, lis):
    """Give each album row (GET /api/lib) a last column: when you last played a song from it (0: never), so the album
    page doesn't need the whole listening history to say so."""
    last = {}
    for ts, ti in zip(lis["ts"], lis["ti"]):
        if ti >= 0:
            last[tracks[ti][2]] = ts
    for row in albums:
        row.append(last.get(row[0], 0))


def listens_packed(lis):
    """The listens for GET /api/listens: each timestamp as the gap since the one before (they are sorted), which
    halves what the timestamps cost once gzipped. The app adds them back up."""
    ts = lis["ts"]
    dt = [ts[0]] + [ts[i] - ts[i - 1] for i in range(1, len(ts))] if ts else []
    return {"dt": dt, "ti": lis["ti"], "to": lis["to"], "outside": lis["outside"]}


def api_lib(accept_gzip, part="lib", inm=None):
    """(status, body bytes, extra headers) for GET /api/lib (the library, without the listens) or, with part="listens",
    GET /api/listens. Both carry an ETag, so a browser that has them asks again with If-None-Match and gets a 304."""
    key = lib_key()
    with _lib_lock:
        if _lib["key"] != key or _lib["raw"] is None:
            try:
                lib = build_lib()
            except Exception:
                log("library for the new app failed\n" + traceback.format_exc())
                lib = None
            if lib is None:
                return 503, b'{"error":"Atlas has no library yet. It appears after the first build."}', {}
            lis = lib.pop("listens")
            lib["listensN"] = len(lis["ts"])
            raw = json.dumps(lib, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
            lraw = json.dumps(listens_packed(lis), ensure_ascii=False, separators=(",", ":")).encode("utf-8")
            _lib.update(key=key, raw=raw, gz=gzip.compress(raw, 6), lraw=lraw, lgz=gzip.compress(lraw, 6),
                        tag=hashlib.sha1(repr((LIB_V, key)).encode()).hexdigest()[:16])
        raw, gz = (_lib["lraw"], _lib["lgz"]) if part == "listens" else (_lib["raw"], _lib["gz"])
        name = "%s-%s" % (part, _lib["tag"])
    return packed(name, raw, gz, accept_gzip, inm)


_past = {"key": None, "raw": None, "gz": None, "tag": ""}
_past_lock = threading.Lock()


def listens_by_nd(lib, nd):
    """The listens for the desktop app (GET /api/listens?by=nd): all it needs in one answer, with Navidrome's ids, so a
    song or an evening can be played again (listens1). dt: the gaps between the listens, as in listens_packed. s: for each
    listen the row of `songs`, or -1 - the row of `outside` for a song that isn't in the library. Only songs, albums and
    artists that were listened to are in it.
      songs    [Navidrome's id, title, credit ("" when it is the album's artist), album row, artist row or -1, seconds, English title]
      albums   [Navidrome's id, title, artist, year, genre family, English title]
      artists  [MusicBrainz's id, name, English name]
      outside  [title, artist, album]
      own      how many of the library's songs are in each of the families"""
    lis, tracks, by_key = lib["listens"], lib["tracks"], {a[0]: a for a in lib["albums"]}
    names, own = {r[0]: r for r in lib["artists"]}, [0] * len(lib["families"])
    for t in tracks:
        if t[2] in by_key:
            own[by_key[t[2]][5]] += 1
    songs, albums, artists, s_at, al_at, ar_at, s = [], [], [], {}, {}, {}, []
    for ti, to in zip(lis["ti"], lis["to"]):
        if ti < 0:
            s.append(-1 - to)
            continue
        if ti not in s_at:
            t = tracks[ti]
            a = by_key[t[2]]
            if a[0] not in al_at:
                al_at[a[0]] = len(albums)
                albums.append([a[13] or "", a[1], a[2], a[4], a[5], a[16] or ""])
            who = names.get(t[3] or a[3])
            if who and who[0] not in ar_at:
                ar_at[who[0]] = len(artists)
                artists.append([who[0], who[1], who[7] or ""])
            s_at[ti] = len(songs)
            songs.append([nd.get(t[0]) or "", t[1], t[4] or "", al_at[a[0]], ar_at[who[0]] if who else -1, t[6], t[11] or ""])
        s.append(s_at[ti])
    return {"v": 1, "dt": listens_packed(lis)["dt"], "s": s, "songs": songs, "albums": albums, "artists": artists,
            "outside": lis["outside"], "families": lib["families"], "own": own}


def api_past(accept_gzip, inm=None):
    """(status, body bytes, extra headers) for GET /api/listens?by=nd. The ETag is of what is in it, so a look at
    ListenBrainz that found nothing new changes nothing. Put together only when it is asked for."""
    key = lib_key()
    with _past_lock:
        if _past["key"] != key or _past["raw"] is None:
            try:
                lib = build_lib()
                raw = json.dumps(listens_by_nd(lib, match_now().get("nd") or {}), ensure_ascii=False, separators=(",", ":")).encode("utf-8") if lib else None
            except Exception:
                log("the listens for the desktop app failed\n" + traceback.format_exc())
                raw = None
            if raw is None:
                return 503, b'{"error":"Atlas has no library yet. It appears after the first build."}', {}
            _past.update(key=key, raw=raw, gz=gzip.compress(raw, 6), tag=hashlib.sha1(raw).hexdigest()[:16])
        raw, gz, name = _past["raw"], _past["gz"], "past-" + _past["tag"]
    return packed(name, raw, gz, accept_gzip, inm)


def lib_warmer():
    """Every minute: if the build files or the listens changed, put the new app's library together before anyone asks."""
    while True:
        try:
            if STATUS.get("state") != "building" and _lib["key"] != lib_key():
                api_lib(False)
        except Exception as e:
            log("library warm-up failed:", e)
        time.sleep(60)


CAA_SIZES = (250, 500, 1200)      # what the Cover Art Archive makes; Atlas's own pages use the first, the desktop app the others


def caa_front(mbid, size=250):
    """(bytes, type) of a release group's front cover at one of CAA_SIZES, None when it has none. Raises on a failed
    lookup."""
    name = mbid if size == 250 else "%s-%d" % (mbid, size)
    jpg, png, none = (os.path.join(CAA_DIR, x) for x in (name + ".jpg", name + ".png", mbid + ".none"))
    for path, ctype in ((jpg, "image/jpeg"), (png, "image/png")):
        if os.path.exists(path) and time.time() - os.path.getmtime(path) < 180 * 86400:
            with open(path, "rb") as f:
                return f.read(), ctype
    if os.path.exists(none) and time.time() - os.path.getmtime(none) < 14 * 86400:
        return None
    os.makedirs(CAA_DIR, exist_ok=True)
    with _caa_slots:
        req = urllib.request.Request(CAA_URL + "/release-group/%s/front-%d" % (mbid, size),
                                     headers={"User-Agent": PLAIN_UA, "Accept": "image/jpeg, image/png"})
        try:
            with urllib.request.urlopen(req, timeout=15) as r:
                body = r.read(3 * 1024 * 1024 + 1)
        except urllib.error.HTTPError as e:
            if e.code == 404:
                open(none, "w").close()
                return None
            raise
    if len(body) > 3 * 1024 * 1024:
        raise ValueError("cover too large")
    if body[:3] == b"\xff\xd8\xff":
        path, ctype = jpg, "image/jpeg"
    elif body[:8] == b"\x89PNG\r\n\x1a\n":
        path, ctype = png, "image/png"
    else:
        raise ValueError("not a JPEG or PNG")
    with open(path + ".tmp", "wb") as f:
        f.write(body)
    os.replace(path + ".tmp", path)
    if os.path.exists(none):
        os.remove(none)
    return body, ctype


# ---------------------------------------------------------------- photos

MB_ARTIST_URL = "https://musicbrainz.org/ws/2/artist/%s?inc=url-rels&fmt=json"
COMMONS_FILE = "https://commons.wikimedia.org/wiki/File:"


def mb_artist(mbid, budget):
    return mb_cached(MB_ARTIST_URL % mbid, os.path.join(MB_DIR, "artist-%s.json" % mbid), budget)


def photo_refs(data):
    """The Commons file and the Wikidata item an artist's MusicBrainz page links to."""
    commons, qid = None, None
    for rel in (data or {}).get("relations") or []:
        url = text((rel.get("url") or {}).get("resource"))
        if rel.get("type") == "image" and "commons.wikimedia.org/wiki/File:" in url and not commons:
            commons = urllib.parse.unquote(url.split("/wiki/File:", 1)[1]).replace("_", " ")
        elif rel.get("type") == "wikidata" and not qid:
            m = re.search(r"/(Q\d+)$", url)
            qid = m.group(1) if m else None
    return commons, qid


def wikidata_images(qids, prop="P18"):
    """Wikidata item -> its main image (property P18), or its logo (P154), 50 items per request."""
    out = {}
    qids = sorted(set(qids))
    for i in range(0, len(qids), 50):
        url = ("https://www.wikidata.org/w/api.php?action=wbgetentities&props=claims&format=json&ids="
               + urllib.parse.quote("|".join(qids[i:i + 50])))
        try:
            data = json.loads(http_get(url, timeout=30))
        except Exception as e:
            log("wikidata error", e)
            continue
        for q, ent in (data.get("entities") or {}).items():
            for c in (ent.get("claims") or {}).get(prop) or []:
                v = ((c.get("mainsnak") or {}).get("datavalue") or {}).get("value")
                if isinstance(v, str) and v:
                    out[q] = v
                    break
        time.sleep(0.5)
    return out


def photo_thumb(url, cache, size=600):
    """Download a photo and keep a square WebP, cropped a little above centre where faces usually are."""
    key = hid("ph", url + "#%d" % size)
    name = key + ".webp"
    dst = os.path.join(COVER_DIR, name)
    if os.path.exists(dst):
        return name
    if cache.get("fail:" + key, 0) > time.time() - 7 * 86400:
        return None
    try:
        from PIL import Image
        import io
        req = urllib.request.Request(url, headers={"User-Agent": PLAIN_UA, "Accept": "image/*"})
        with urllib.request.urlopen(req, timeout=20) as r:
            data = r.read()
        os.makedirs(COVER_DIR, exist_ok=True)
        with Image.open(io.BytesIO(data)) as im:
            im = im.convert("RGB")
            w, h = im.size
            side = min(w, h)
            left = (w - side) // 2
            top = int((h - side) * 0.2)
            im = im.crop((left, top, left + side, top + side))
            im.thumbnail((size, size), Image.LANCZOS)
            im.save(dst + ".tmp", "WEBP", quality=86)
        os.replace(dst + ".tmp", dst)
        return name
    except Exception as e:
        log("photo download failed", url[:90], e)
        cache["fail:" + key] = time.time()
        return None


def deezer_artist_picture(name, song):
    """An artist's Deezer picture, found through one of their songs so a shared name can't pick the wrong act."""
    q = 'artist:"%s" track:"%s"' % (name.replace('"', ""), song.replace('"', ""))
    try:
        data = json.loads(http_get("https://api.deezer.com/search?limit=10&q=" + urllib.parse.quote(q), timeout=15))
    except Exception as e:
        log("deezer search failed", name, e)
        return None, False
    for r in data.get("data") or []:
        a = r.get("artist") or {}
        if fold(a.get("name")) == fold(name):
            pic = a.get("picture_xl") or a.get("picture_big") or ""
            if pic.startswith("https://") and "/artist//" not in pic:
                return pic, True
    return None, True


def fetch_photos(people, artists, tracks, cache, budget):
    """Photos for the people and artists in the library.

    Matched by MusicBrainz id: MusicBrainz -> Wikidata -> Wikimedia Commons (freely licensed photos).
    Artists with no photo there also try Deezer, through one of their songs. People without a match keep
    their initials rather than risk someone else's face. Hits are kept 180 days, misses retried after 30."""
    store = load_json(PHOTO_FILE, {})
    if store.get("_v") != 2:
        STALE.update(e["f"] for e in store.values() if isinstance(e, dict) and e.get("f"))
        store = {"_v": 2}
    now = time.time()

    def fresh(e):
        return e and now - e.get("t", 0) < (180 if e.get("f") else 30) * 86400

    weight = {}
    for p in people.values():
        if is_uuid(p["mb"]):
            weight[p["mb"]] = max(weight.get(p["mb"], 0), len(p["tracks"]))
    for ar in artists.values():
        if is_uuid(ar.get("mb")) and ar["tracks"]:
            weight[ar["mb"]] = max(weight.get(ar["mb"], 0), len(ar["tracks"]))
    todo = sorted((m for m in weight if not fresh(store.get(m))), key=lambda m: -weight[m])
    refs = {}
    for n, m in enumerate(todo):
        if n % 10 == 0:
            set_status(step="Photos: MusicBrainz %d/%d" % (n, len(todo)))
        data = mb_artist(m, budget)
        if data is None and budget[0] <= 0 and not os.path.exists(os.path.join(MB_DIR, "artist-%s.json" % m)):
            continue
        refs[m] = photo_refs(data)
    set_status(step="Photos: Wikidata")
    wd = wikidata_images([q for c, q in refs.values() if q and not c])
    got = 0
    for n, (m, (commons, qid)) in enumerate(refs.items()):
        if n % 10 == 0:
            set_status(step="Photos: downloading %d/%d" % (n, len(refs)))
        fname = commons or wd.get(qid)
        if not fname:
            store[m] = {"f": "", "t": now}
            continue
        url = "https://commons.wikimedia.org/wiki/Special:FilePath/%s?width=960" % urllib.parse.quote(fname.replace(" ", "_"))
        f = photo_thumb(url, cache)
        time.sleep(0.15)
        if f:
            got += 1
            store[m] = {"f": f, "t": now, "src": "Wikimedia Commons", "url": COMMONS_FILE + urllib.parse.quote(fname.replace(" ", "_"))}

    def hit(key):
        e = store.get(key)
        return e if e and e.get("f") and os.path.exists(os.path.join(COVER_DIR, e["f"])) else None

    set_status(step="Photos: Deezer")
    for ar in artists.values():
        if not ar["tracks"] or (ar.get("wish") or {}).get("picture") or hit(ar.get("mb") or ""):
            continue
        key = "dz:" + ar["id"]
        if fresh(store.get(key)):
            continue
        song = next((tracks[k]["title"] for k in sorted(ar["tracks"]) if tracks[k]["title"]), "")
        if not song:
            continue
        pic, answered = deezer_artist_picture(ar["name"], song)
        time.sleep(0.25)
        f = photo_thumb(pic, cache) if pic else None
        if f:
            got += 1
            store[key] = {"f": f, "t": now, "src": "Deezer"}
        elif answered and not pic:
            store[key] = {"f": "", "t": now}

    for ar in artists.values():
        wp = (ar.get("wish") or {}).get("picture")
        e = hit(ar.get("mb") or "") or hit("dz:" + ar["id"])
        ar["photo"] = wp or (e and e["f"]) or None
    for p in people.values():
        ar = artists.get(p["id"])
        e = hit(p["mb"]) if p["mb"] else None
        p["photo"] = ar["photo"] if ar and ar.get("photo") else (e["f"] if e else None)
    try:
        with open(PHOTO_FILE + ".tmp", "w", encoding="utf-8") as f:
            json.dump(store, f)
        os.replace(PHOTO_FILE + ".tmp", PHOTO_FILE)
    except OSError as e:
        log("could not save photos.json", e)
    log("photos: %d new, %d people and %d artists pictured" % (
        got, sum(1 for p in people.values() if p["photo"]), sum(1 for a in artists.values() if a["photo"])))


def looks_artists():
    """The artists with albums of their own, the ones with the most songs first, as atlas_looks.refresh wants them:
    what the last build and MusicBrainz's kept answers say, with nothing asked of anyone."""
    lib, photos = load_json(LIB_FILE, {}), load_json(PHOTO_FILE, {})
    titles = defaultdict(list)
    for row in lib.get("albums") or []:
        titles[row[3]].append(row[1])
    out = []
    for row in lib.get("artists") or []:
        aid, name = row[0], row[1]
        if not titles.get(aid) or fold(name) in {fold(x) for x in SKIP_ARTISTS} or aid == VA_MBID:
            continue
        mb = load_json(os.path.join(MB_DIR, "artist-%s.json" % aid), {}) if is_uuid(aid) else {}
        seen = photos.get(aid) or {}
        page = text(seen.get("url"))
        out.append({"id": aid, "name": name, "albums": titles[aid], "links": atlas_looks.apple_ids(mb), "item": photo_refs(mb)[1],
                    "photo": urllib.parse.unquote(page[len(COMMONS_FILE):]).replace("_", " ") if page.startswith(COMMONS_FILE) else ""})
    return out


def looks_run():
    """Brings the artists' videos, wide photos and logos up to date, and then what there is to read about them and their
    albums, in the background: when Atlas starts and after each build (looks1, stories1). An artist's look is asked for
    every two weeks and a story every two months, so most runs do nothing. Wikipedia and Wikimedia get the plain
    User-Agent: the contact address is MusicBrainz's."""
    try:
        atlas_looks.refresh(HOME, looks_artists, lambda items: wikidata_images(items, "P154"), log=log,
                            ua=PLAIN_UA)
    except Exception:
        log("looks stopped\n" + traceback.format_exc())
    try:                                # after the looks: they know which Apple artist is whose
        atlas_stories.refresh(HOME, stories_library, log=log, ua=PLAIN_UA)
    except Exception:
        log("stories stopped\n" + traceback.format_exc())
    try:                                # the people it found are put under their songs by a build, so one follows
        if atlas_credits.refresh(HOME, credits_library, log=log):
            while BUILD_LOCK.locked():
                time.sleep(5)
            build()
    except Exception:
        log("credits stopped\n" + traceback.format_exc())


def credits_library():
    """The albums with songs MusicBrainz names nobody for (credits_gaps, from the last build) whose artist's page at
    Apple the looks found, as atlas_credits.refresh wants them. Nothing is asked of anyone."""
    lib, looks, gaps = load_json(LIB_FILE, {}), atlas_looks.load(HOME), load_json(GAPS_FILE, {})
    count, out = Counter(t[2] for t in lib.get("tracks") or []), []
    for row in lib.get("albums") or []:
        look = looks.get(row[3]) or {}
        if gaps.get(row[0]) and look.get("apple"):
            out.append({"id": row[0], "title": row[1], "front": look["front"], "apple": look["apple"], "count": count[row[0]], "songs": gaps[row[0]]})
    return out


def stories_library():
    """The albums with MusicBrainz's release groups, and the artists with albums of their own with the Apple artist the
    looks found, as atlas_stories.refresh wants them. Nothing is asked of anyone."""
    lib, looks = load_json(LIB_FILE, {}), atlas_looks.load(HOME)
    groups = {key: rg for rg, key in (load_json(MATCH_FILE, {}).get("rg") or {}).items()}
    rows = lib.get("albums") or []
    core = lambda r: (r[3], fold(title_core(r[1])))        # two editions of an album: match.json names only one of them
    same = {core(r): groups[r[0]] for r in rows if groups.get(r[0])}
    albums = [{"id": r[0], "title": r[1], "artist": r[3], "group": groups.get(r[0]) or same.get(core(r)) or ""} for r in rows]
    artists = [{"id": a["id"], "name": a["name"], "mb": a["id"], "apple": (looks.get(a["id"]) or {}).get("apple"),
                "front": (looks.get(a["id"]) or {}).get("front")} for a in looks_artists()]
    return albums, artists


# ---------------------------------------------------------------- discographies

def title_core(s):
    """A title without the remaster / deluxe / feat. dressing, as written."""
    s = re.sub(r"\s*[\(\[][^\)\]]*\b(remaster(ed)?|feat\.?|ft\.?|featuring|version|mono|stereo|bonus|deluxe|edition|"
               r"expanded|anniversary|edit)\b[^\)\]]*[\)\]]", "", text(s), flags=re.I)
    return re.sub(r"\s+-\s+[^-]*\b(remaster(ed)?|version|mono|stereo|edit|live)\b.*$", "", s, flags=re.I)


def norm_title(s):
    """A title without the remaster / deluxe / feat. dressing, for matching."""
    return fold(title_core(s))


# ---------------------------------------------------------------- listening history (ListenBrainz)

# settings.json holds the ListenBrainz username, the contact for the User-Agent and the off switches (deepcrate, old plays, Opus copies).
# settings1 (Dec 20): one save wrote {"deepcrate_off": true} over the whole file, and History and Stats went to 0.
# A read that fails used to load as {}, and the next save wrote that back. Now: a file that is there but can't be
# read is never saved over (the save refuses and says so), every save keeps the one before as settings.prev.json,
# and saves take a lock, so two at once can't drop each other's change.
_settings_lock = threading.RLock()
SETTINGS_PREV = os.path.join(HOME, "settings.prev.json")


class SettingsUnreadable(Exception):
    pass


def settings_read():
    """(the file's settings, ok). A missing file is fine ({}); one Atlas can't read or parse is not."""
    try:
        with open(SETTINGS_FILE, encoding="utf-8") as f:
            s = json.load(f)
    except FileNotFoundError:
        return {}, True
    except (OSError, ValueError):
        return {}, False
    return (s, True) if isinstance(s, dict) else ({}, False)


def settings():
    s, _ = settings_read()
    env = os.environ.get("ATLAS_LB_USER", "").strip()
    if env and "listenbrainz" not in s:
        s["listenbrainz"] = env
    return s


def change_settings(fn):
    """Read, change and save the settings under the lock: fn(s) changes s in place."""
    with _settings_lock:
        s, ok = settings_read()
        if not ok:
            log("settings: settings.json is there but can't be read; not saving over it")
            raise SettingsUnreadable("Atlas couldn't read its settings file, so it changed nothing. Nothing was lost.")
        env = os.environ.get("ATLAS_LB_USER", "").strip()
        if env and "listenbrainz" not in s:
            s["listenbrainz"] = env
        fn(s)
        os.makedirs(HOME, exist_ok=True)
        if os.path.exists(SETTINGS_FILE):
            shutil.copyfile(SETTINGS_FILE, SETTINGS_PREV)
        write_json_atomic(HOME, SETTINGS_FILE, s)
        refresh_ua()
        return s


def settings_heal():
    """At start: a settings file that has lost the ListenBrainz username (no key at all, which Atlas never writes:
    clearing it saves "") takes it back from listens.json, which records whose listens it holds."""
    s, ok = settings_read()
    if not ok or "listenbrainz" in s or os.environ.get("ATLAS_LB_USER", "").strip():
        return False
    user = text(load_json(LISTENS_FILE, {}).get("user")).strip()
    if not user:
        return False
    try:
        change_settings(lambda x: x.setdefault("listenbrainz", user))
    except (SettingsUnreadable, OSError) as e:
        log("settings: couldn't put the ListenBrainz username back:", e)
        return False
    log("settings: the ListenBrainz username was missing; put back from listens.json")
    return True



# ---------------------------------------------------------------- your own wishlist (wants.json)

WANTS_LOCK = threading.Lock()
WANT_KINDS = ("album", "song")
WANT_SOURCES = {"discography", "top-songs", "stats", "wishlist", "doctor", "intake", "manual", "musicbrainz", "playlists",
                "releases", "quickadd", "list"}
# link: where Joey heard it (the TikTok video he shared to the quick add page, quickadd1). Kept, never fetched.
WANT_FIELDS = {"artist": 200, "title": 300, "album": 300, "type": 12, "why": 12, "year": 4, "mbid": 36, "note": 500, "ref": 120,
               "link": 300}
_have_cache = {"mtime": None, "idx": None}


def want_key(kind, artist, title):
    return "%s|%s|%s" % (kind, fold(artist), fold(title))


def load_wants(strict=False):
    """The saved list. strict: refuse to carry on (rather than start empty) if the file is there but unreadable."""
    try:
        with open(WANTS_FILE, encoding="utf-8") as f:
            d = json.load(f)
        items = d.get("items")
        if not isinstance(items, list):
            raise ValueError("no items list")
        return [w for w in items if isinstance(w, dict) and w.get("kind") in WANT_KINDS and w.get("artist") and w.get("title")]
    except FileNotFoundError:
        return []
    except (OSError, ValueError, AttributeError) as e:
        if strict:
            raise OSError("wants.json is unreadable (%s); leaving it alone" % e)
        return []


def save_wants(items):
    os.makedirs(HOME, exist_ok=True)
    with open(WANTS_FILE + ".tmp", "w", encoding="utf-8") as f:
        json.dump({"v": 1, "items": items}, f, ensure_ascii=False, indent=1)
    os.replace(WANTS_FILE + ".tmp", WANTS_FILE)


def have_index():
    """What the last build saw in the library, to tell when a wanted album or song has arrived."""
    try:
        mt = os.path.getmtime(MATCH_FILE)
    except OSError:
        return None
    if _have_cache["mtime"] != mt:
        m, alb = match_now(), {}
        for k, v in (m.get("albums") or {}).items():
            alb.setdefault(fold(v[1]) + "|" + norm_title(v[0]), k)
        _have_cache.update(mtime=mt, idx={"at": m.get("at") or {}, "rec": m.get("rec") or {}, "t": m.get("t") or {},
                                          "rg": m.get("rg") or {}, "alb": alb, "nd": m.get("nd") or {}})
    return _have_cache["idx"]


def want_have(w, idx):
    """The album key (a123) where this want now lives in the library, or None.
    A clean copy of something you already own (why=replace) can't be told apart from the broken one by name, so it
    counts as got once the Inbox has imported the download deepcrate made for it (dc_sync sets w["got"])."""
    if w.get("why") == "replace":
        return (w.get("got") or {}).get("album")
    if not idx:
        return None
    if w["kind"] == "album":
        return idx["rg"].get(w.get("mbid") or "") or idx["alb"].get(fold(w["artist"]) + "|" + norm_title(w["title"]))
    k = idx["rec"].get(w.get("mbid") or "") or idx["at"].get(fold(w["artist"]) + "|" + norm_title(w["title"]))
    if not k:
        return None
    t = idx["t"].get(k)
    return (t[4] if t and t[4] else None) or "song"


def clean_copy_at(w):
    """at_navidrome for a clean copy that came in. beets gives a removed album's number out again (the clean copy of Let It
    Bleed was merged into the album it was wanted of, and its number went to Hail to the Thief), so a number counts only
    while it has the wanted title: the copy's own first, then the album it was wanted of (wishapp4)."""
    titles = match_now().get("albums") or {}
    for key in (w["have"], w.get("ref")):
        at = at_navidrome(key) if norm_title((titles.get(key) or [""])[0]) == norm_title(w["title"]) else {}
        if at:
            return dict(at, came=int((w.get("got") or {}).get("at") or at["came"]))
    return {}


def wants_bundles(rows):
    """What "Get all" of a playlist asked for, each as one thing to import (getall1; Joey, Dec 29: "the songs/searches will hold
    a trigger that will bundle them all under one import button"): [{id, name, nd, of, came, coming, failed, keys}].
    `of` are its songs, without those that are his to find by now; `keys` are Doctor's for its folders that wait in the Inbox. The rest of `of`,
    neither coming nor failed nor in the library, is in those folders. One with no folder and nothing on its way isn't told.
    None: not known yet, Atlas has only just started and asked deepcrate nothing."""
    if not any(w.get("batch") for w, _ in rows):
        return []
    if not DC["states"] and not DC["ok"] and dc_conf():
        return None
    lists, on, done, out = {p["id"]: p for p in playlists_load()}, ndpl_on(), ndpl_done(), {}
    for w, row in rows:
        dl = (DC["states"].get(w["id"]) if row["have"] else row.get("dl")) or {}
        state = "imported" if row["have"] else dl.get("state")
        if state in (None, "dropped"):
            continue
        for pid, b in (w.get("batch") or {}).items():
            if pid not in out:
                nd = ndpl_view(pid, on, done)
                out[pid] = {"id": "pl-" + pid, "name": text((lists.get(pid) or b).get("name")), "nd": None if nd.get("gone") else nd.get("id"),
                            "of": 0, "came": 0, "coming": 0, "failed": 0, "keys": []}
            to = out[pid]
            to["of"] += 1
            to["keys"] += [k for k in (inbox_key(n) for n in dl.get("folders") or []) if k not in to["keys"]]
            if state != "inbox":
                to["came" if state == "imported" else "coming" if state in DC_BUSY else "failed"] += 1
    if DC["checked"] and any(mtime(p) > DC["checked"] for p in doctor_says() + [INBOX_TRASH_DIR]):
        DC_KICK.set()       # Doctor did something since: which folder is whose is a look behind
    return [b for b in out.values() if b["keys"] or b["coming"]]


def wants_view():
    idx = have_index()
    paused = dc_paused()
    rows = []
    for raw in load_wants():
        w = dict(raw)
        w["key"] = want_key(w["kind"], w["artist"], w["title"])
        w["have"] = want_have(w, idx)
        w.update(clean_copy_at(w) if w["have"] and w.get("why") == "replace" else at_navidrome(w["have"]))
        old = (match_now().get("albums") or {}).get(w.get("ref") or "")
        if old and not w["have"] and norm_title(old[0]) == norm_title(w["title"]):   # beets gives a removed album's number out again
            w["was"] = (library_albums().get(w["ref"]) or ("", 0))[0]                # the copy a clean one is wanted of (wishapp3)
        if DC["on"] and not w["have"]:
            s = DC["states"].get(w["id"])
            if kept_back(w, paused):
                s = s if s and s.get("finished") else None   # only a download that already came in is still followed
            if w.get("dropped") and w.get("hold") and not (s and s["state"] in ("inbox", "imported")):
                s = {"state": "dropped", "finished": True, "label": DROPPED, "at": w["dropped"].get("at")}
            if s or not kept_back(w, paused):
                w["dl"] = s or {"state": "sending", "label": "Waiting to go to deepcrate"}
        rows.append((raw, want_told(w)))
    bundles, out = wants_bundles(rows), [w for _, w in rows]
    for w in out:
        if w.get("dl"):
            w["dl"] = {k: v for k, v in w["dl"].items() if k != "folders"}
    dc = {"on": DC["on"], "ok": DC["ok"], "error": DC["error"], "checked": DC["checked"], "link": DC["link"],
          "paused": paused}
    return {"items": out, "count": sum(1 for w in out if not w["have"]), "deepcrate": dc, "bundles": bundles}


def want_item(body):
    """A wishlist item from a request body, checked and trimmed. Raises ValueError."""
    kind = text(body.get("kind")).strip().lower()
    if kind not in WANT_KINDS:
        raise ValueError("kind must be album or song")
    w = {"kind": kind}
    for f, n in WANT_FIELDS.items():
        v = re.sub(r"[\x00-\x1f]+", " ", text(body.get(f))).strip()[:n]
        if v:
            w[f] = v
    if not w.get("artist") or not w.get("title"):
        raise ValueError("artist and title are needed")
    if w.get("mbid") and not is_uuid(w["mbid"].lower()):
        w.pop("mbid")
    elif w.get("mbid"):
        w["mbid"] = w["mbid"].lower()
    if w.get("year") and not w["year"].isdigit():
        w.pop("year")
    if w.get("type") and w["type"].lower() not in ("album", "ep", "single"):
        w.pop("type")
    elif w.get("type"):
        w["type"] = w["type"].lower()
    if w.get("why") and w["why"] != "replace":
        w.pop("why")
    if w.get("ref") and not re.match(r"^a\d+$", w["ref"]):
        w.pop("ref")
    if w.get("link") and not re.match(r"^https?://[^\s<>\"]+$", w["link"]):
        w.pop("link")
    if body.get("typed") in (True, "true") and not w.get("mbid"):
        w["typed"] = True       # added as typed: Atlas looks for a match on MusicBrainz (typed_loop)
    src = text(body.get("source")).strip().lower()
    w["source"] = src if src in WANT_SOURCES else "manual"
    if body.get("hold") in (True, "true"):
        w["hold"] = True
    return w


def new_want(w, key):
    w["id"] = hashlib.sha1(("%s|%s" % (key, time.time())).encode("utf-8")).hexdigest()[:12]
    w["added"] = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    w["status"] = "wanted"
    return w


def want_told(w):
    """A wish without what is only Atlas's: its place at deepcrate, the download he deleted, and the marks of "Get all"."""
    return {k: v for k, v in w.items() if k not in ("dc", "dropped", "batch")}


def wants_add_many(bodies, batch=None, others=()):
    """Add many songs or albums in one go (a playlist's missing songs). Anything already on the list is left as it
    is. Returns (the new items, how many were there already, how many didn't fit under the 5,000 cap).
    batch, (playlist's id, its name): "Get all" of a playlist (getall1). Its songs are marked as asked for together, the ones that
    were on the list before (`others`, their keys) as well. "own" are those the press itself put there: Undo takes them back."""
    with WANTS_LOCK:
        items = load_wants(strict=True)
        have = {want_key(w["kind"], w["artist"], w["title"]) for w in items}
        new, already, full, marked = [], 0, 0, False
        for w in items if batch else ():
            if w["kind"] == "song" and batch[0] not in (w.get("batch") or {}) and want_key("song", w["artist"], w["title"]) in others:
                w["batch"], marked = dict(w.get("batch") or {}, **{batch[0]: {"name": batch[1]}}), True
        for body in bodies:
            try:
                w = want_item(body)
            except ValueError:
                continue
            key = want_key(w["kind"], w["artist"], w["title"])
            if key in have:
                already += 1
                continue
            if len(items) + len(new) >= 5000:
                full += 1
                continue
            have.add(key)
            if batch:
                w["batch"] = {batch[0]: {"name": batch[1], "own": True}}
            new.append(new_want(w, key))
        if new or marked:
            save_wants(items + new)
    return new, already, full


# ---- A list of albums, pasted or from a file (listin1, server 0.6.78): "Artist - Album", one to a line, as somebody writes it
# down in a record shop. It is read, looked up in the library and on the wishlist, and shown. Nothing is kept or sent anywhere
# before Joey has looked through it and pressed Add.

LIST_MOST = 500
LIST_BULLET = re.compile(r"^\s*(?:(?:[-*\u2022\u00b7\u2013\u2014>]|\[[ xX]?\]|\d{1,3}[.)])\s+)+")
LIST_SPLIT = re.compile(r"\t+|\s+[-\u2013\u2014]\s+|\s*[\u2013\u2014]\s*")
LIST_PRICE = re.compile(r"[\s,;]+(?:[$\u20ac\u00a3]\s?\d+(?:[.,]\d\d)?|\d+[.,]\d\d\s?[$\u20ac\u00a3])\s*$")
LIST_FORM = re.compile(r"\s*(?:[(\[]\s*)(?:\d\s?x?\s?)?(?:lp|cd|vinyl|cassette|tape|12\"|7\"|10\"|used|new|sealed)s?\s*[)\]]\s*$", re.I)
LIST_YEAR = re.compile(r"\s*[(\[]\s*((?:19|20)\d\d)\s*[)\]]\s*$")


def list_row(artist, title, year=""):
    """One album of a list, without the price, the year and what it is pressed on. None when a half is missing."""
    title, year = text(title).strip(), text(year).strip()[:4]
    while True:
        m = LIST_YEAR.search(title)
        year = m.group(1) if m else year
        less = LIST_FORM.sub("", LIST_PRICE.sub("", title[:m.start()] if m else title)).strip()
        if less == title:
            break
        title = less
    artist = re.sub(r"^(.+), the$", r"The \1", text(artist).strip(), flags=re.I)
    artist, title = artist.strip(" \"\u201c\u201d"), title.strip(" \"\u201c\u201d")
    if not artist or not title:
        return None
    return {"artist": artist[:200], "title": title[:300], "year": year if re.match(r"^(19|20)\d\d$", year) else "", "mbid": ""}


def list_table(lines):
    """The rows of a table with a line of names on top (a Discogs export, a spreadsheet), or None when it isn't one."""
    first = next((x for x in lines if x.strip()), "")
    for by in (",", ";", "\t"):
        names = [x.strip().lower() for x in next(csv.reader([first], delimiter=by), [])]
        at = {f: next((names.index(n) for n in want if n in names), None)
              for f, want in (("artist", ("artist", "artists", "album artist")), ("title", ("album", "title", "album title", "release")),
                              ("year", ("year", "released", "release year")))}
        if at["artist"] is None or at["title"] is None:
            continue
        rows, start = [], lines.index(first) + 1
        for cells in csv.reader(lines[start:], delimiter=by):
            cell = lambda f: cells[at[f]] if at[f] is not None and at[f] < len(cells) else ""
            if any(x.strip() for x in cells):       # Discogs writes "Nirvana (2)" for the second one of a name
                rows.append((by.join(cells), list_row(re.sub(r"\s+\(\d+\)$", "", cell("artist").strip()), cell("title"), cell("year"))))
        return rows
    return None


def list_read(words):
    """What a list says: {"rows": [{artist, title, year, owned, wanted}], "unclear": [the lines without an artist and an album],
    "twice": how many were there more than once, "over": how many came after the first 500}."""
    lines = text(words).replace("\ufeff", "").replace("\x00", "").splitlines()
    found = list_table(lines)
    if found is None:
        found = []
        for line in lines:
            if line.strip():
                halves = LIST_SPLIT.split(LIST_BULLET.sub("", line).strip(), maxsplit=1)
                found.append((line, list_row(*halves) if len(halves) == 2 else None))
    rows, unclear, seen, twice = [], [], set(), 0
    for line, row in found:
        if not row:
            unclear.append(line.strip()[:200])
            continue
        key = want_key("album", row["artist"], row["title"])
        twice += key in seen
        if key not in seen:
            seen.add(key)
            rows.append(row)
    keep = ("artist", "title", "year", "owned", "wanted")
    return {"rows": [{f: r.get(f) for f in keep} for r in mark_albums(rows[:LIST_MOST])], "unclear": unclear[:LIST_MOST],
            "twice": twice, "over": max(0, len(rows) - LIST_MOST)}


def list_add(body):
    """Puts the albums Joey left in a list on the wishlist. With hold they are his to find, and deepcrate gets none of them."""
    rows = body.get("items")
    if not isinstance(rows, list) or not rows:
        raise ValueError("there is nothing in that list")
    new, already, full = wants_add_many([{"kind": "album", "artist": r.get("artist"), "title": r.get("title"), "year": r.get("year"), "source": "list",
                                          "typed": True, "note": "Added as typed", "hold": body.get("hold") is True} for r in rows[:LIST_MOST] if isinstance(r, dict)])
    if new:
        TYPED_KICK.set()
        DC_KICK.set()
    return {"added": [w["id"] for w in new], "already": already, "full": full}


def wants_add(body):
    """Add one album or song. Returns (item, already_there)."""
    w = want_item(body)
    kind = w["kind"]
    key = want_key(kind, w["artist"], w["title"])
    with WANTS_LOCK:
        items = load_wants(strict=True)
        for old in items:
            if want_key(old["kind"], old["artist"], old["title"]) == key or (w.get("mbid") and old.get("mbid") == w["mbid"]):
                changed = False
                if w.get("note") and w["note"] not in text(old.get("note")):
                    old["note"] = (text(old.get("note")) + " · " + w["note"]).strip(" ·")[:1000]
                    changed = True
                for f in ("why", "ref", "mbid"):
                    if w.get(f) and not old.get(f):
                        old[f] = w[f]
                        changed = True
                if old.get("got") and w.get("why") == "replace":
                    # "Still need it" on a clean copy that came in: look for another one.
                    if (old.get("dc") or {}).get("id"):
                        DC_DELETE.add(old["dc"]["id"])
                    old.pop("got")
                    old.pop("dc", None)
                    DC_KICK.set()
                    changed = True
                if changed:
                    save_wants(items)
                return old, True
        if len(items) >= 5000:
            raise ValueError("the wishlist is full (5,000 items)")
        items.append(new_want(w, key))
        save_wants(items)
    if want_typed(w):
        TYPED_KICK.set()
    return w, False


def wants_remove(body, undo=False):
    """Take items off the wishlist: by id, by kind + artist + title, or by ref (a123) for the clean copy of an album
    (Doctor's "It's fine"). deepcrate hears about it on the next pass: its entry goes, and a download still working on
    the item stops. undo: they were a playlist's "Get all". With the last song it put there, its marks go from the others too."""
    wid, key, ref = text(body.get("id")).strip(), None, text(body.get("ref")).strip()
    ids = {text(x) for x in (body.get("ids") or []) if x} if isinstance(body.get("ids"), list) else set()
    if not wid and body.get("kind"):
        key = want_key(text(body.get("kind")).lower(), body.get("artist"), body.get("title"))

    def hit(w):
        return bool((wid and w.get("id") == wid) or w.get("id") in ids or (key and want_key(w["kind"], w["artist"], w["title"]) == key)
                    or (ref and w.get("why") == "replace" and w.get("ref") == ref))

    with WANTS_LOCK:
        items = load_wants(strict=True)
        gone, left = [w for w in items if hit(w)], [w for w in items if not hit(w)]
        if undo:
            # A song another playlist asked for as well stays, for that one.
            its = {pid for w in gone for pid, b in (w.get("batch") or {}).items() if b.get("own")}
            for w in gone:
                w["batch"] = {pid: b for pid, b in (w.get("batch") or {}).items() if pid not in its}
            gone, left = [w for w in gone if not w["batch"]], [w for w in items if not hit(w) or w["batch"]]
            for pid in its - {pid for w in left for pid, b in (w.get("batch") or {}).items() if b.get("own")}:
                for w in left:
                    if (w.get("batch") or {}).pop(pid, None) and not w["batch"]:
                        del w["batch"]
        if gone or undo:
            save_wants(left)
    for w in gone:
        want_dc_reset(w)
    if gone:
        DC_KICK.set()
    return len(gone)


# ---------------------------------------------------------------- a match for what was added as typed (quickadd1)
# Joey, Dec 18: an "Add as is" item has no MusicBrainz ID, so Atlas should "check for the most likely matches, and if it
# matches, suggest it under the wishlist ... so one click will auto assign it to the proper musicbrainz metadata."
# typed_loop asks MusicBrainz (one search per item, through mb_gate) and keeps up to three options on the item:
# w["match"] = {"at", "options": [{mbid, title, artist, album, rg, year, score}]}; {"at", "none": true} when nothing
# fits (asked again a week later), {"at", "error": true} when MusicBrainz didn't answer (ten minutes later), and
# {"no": true} once Joey says it's none of them. Nothing about the item changes until he picks one ("match").
# TikTok writes a sound as "Song - Artist", the quick add's own hint as "Artist - Song": both ways round are tried.
TYPED_KICK = threading.Event()
TYPED_RETRY = 7 * 86400     # nothing fitted: ask again a week later
TYPED_AGAIN = 600           # MusicBrainz didn't answer (its search is often busy): ten minutes later
TYPED_WAIT = int(os.environ.get("ATLAS_TYPED_WAIT", "60"))
UNKNOWN_ARTIST = "Unknown artist"
# a different recording of the song, unless the typed text asks for it
TYPED_OTHER = re.compile(r"\b(live|remix|mix|instrumental|acoustic|karaoke|sped|slowed|reverb|cover|demo|nightcore|8d)\b", re.I)


def want_typed(w):
    """Added as typed, with no MusicBrainz ID: typed: true, or the note the quick add wrote before quickadd1."""
    return (not w.get("mbid") and w.get("kind") in WANT_KINDS and w.get("why") != "replace"
            and bool(w.get("typed") or w.get("note") == "Added as typed"))


def words(s):
    """A name as its words, lower case, without accents: "Beyoncé & Jay-Z" -> ["beyonce", "and", "jay", "z"]."""
    s = unicodedata.normalize("NFKD", text(s))
    s = "".join(c for c in s if not unicodedata.combining(c)).lower().replace("&", " and ")
    return re.findall(r"[^\W_]+", s)


def has_run(big, small):
    """small's words appear together, in order, in big's."""
    n = len(small)
    return bool(n) and any(big[i:i + n] == small for i in range(len(big) - n + 1))


def typed_parts(w):
    """What was typed, as ([words of each side of " - "], all its words)."""
    raw = text(w.get("title")) if text(w.get("artist")) == UNKNOWN_ARTIST else "%s - %s" % (w.get("artist"), w.get("title"))
    sides = [p for p in re.split(r"\s+[-–—]\s+|\s+by\s+", raw, maxsplit=1, flags=re.I) if p.strip()]
    return [words(p) for p in sides], words(raw)


def typed_score(c, sides, every):
    """How well one MusicBrainz result fits what was typed: 3 its title is one side and its artist the other, 2 its
    title and artist are both in the text, 1 its title is all of the text (no artist typed), 0 it doesn't fit."""
    t = words(title_core(c["title"]))
    names = [words(n) for n in re.split(r"\s*(?:,|&|\band\b|\bfeat\.?|\bft\.?|\bwith\b|\bx\b)\s*", c["artist"], flags=re.I) if n.strip()]
    lead = names[0] if names else words(c["artist"])
    if not t or not has_run(every, t):
        return 0
    if TYPED_OTHER.search(c["title"]) and not TYPED_OTHER.search(" ".join(every)):
        return 0
    if len(sides) == 2:
        for a, b in (sides, sides[::-1]):
            if b == t and (has_run(a, lead) or has_run(a, words(c["artist"]))):
                return 3
    if has_run(every, lead):
        return 2
    return 1 if len(sides) == 1 and t == every else 0


def mb_lookup(entity, query, limit=25):
    """One MusicBrainz search for the background jobs, through the shared one-a-second gap; busy is asked again."""
    url = MB_WS + "/%s?" % entity + urllib.parse.urlencode({"query": query, "limit": limit, "fmt": "json"})
    for attempt in range(3):
        mb_gate()
        try:
            return json.loads(http_get(url, timeout=20))
        except urllib.error.HTTPError as e:
            if e.code not in (429, 500, 502, 503, 504) or attempt == 2:
                raise
        time.sleep(3 + attempt * 4)


def typed_options(w):
    """Up to three MusicBrainz matches for an item added as typed, best first."""
    sides, every = typed_parts(w)
    if not every:
        return []
    song = w["kind"] == "song"
    field = "recording" if song else "releasegroup"
    if len(sides) == 2:
        a, b = (lucene(" ".join(x)) for x in sides)
        q = "(%s:(%s) AND artist:(%s)) OR (%s:(%s) AND artist:(%s))" % (field, b, a, field, a, b)
    else:       # one part: the song's name ("Espresso" alone would bring back every artist called Espresso)
        q = "%s:(%s)" % (field, lucene(" ".join(every)))
    data = mb_lookup("recording" if song else "release-group", q, 50 if len(sides) == 2 else 100)
    lib = library_artists()
    found = []
    for r in data.get("recordings" if song else "release-groups") or []:
        if not is_uuid(text(r.get("id"))) or r.get("video"):
            continue
        row = rec_row(r) if song else rg_row(r)
        sc = typed_score(row, sides, every)
        if not sc or (TYPED_OTHER.search(text(r.get("disambiguation"))) and not TYPED_OTHER.search(" ".join(every))):
            continue        # MusicBrainz's own note says live, a mix, a remix ("live, 2024-04-12", "Dolby Atmos mix")
        # Then: the title as it is before one with a version in it ("Espresso (espressooooo version)"), someone already
        # in the library, the recording on the most releases (Dec 18 on musicbrainz.org: Sabrina Carpenter's Espresso
        # is on 73 and Chappell Roan's Good Luck, Babe! on 34, each cover of it on one to three; MusicBrainz's own
        # score is the same for all of them), then the earliest.
        row["known"] = any(((c.get("artist") or {}).get("id") in lib) for c in r.get("artist-credit") or [] if isinstance(c, dict))
        dressed = fold(row["title"]) != fold(title_core(row["title"]))
        on = len(r.get("releases") or []) if song else (1 if row.get("type") in ("album", "ep", "single") else 0)
        rank = (-sc, dressed, not row["known"], -on, row.get("year") or "9999", -int(r.get("score") or 0))
        found.append((rank, row))
    found.sort(key=lambda x: x[0])
    out, seen = [], set()
    for rank, row in found:
        k = fold(row["artist"]) + "|" + norm_title(row["title"])
        if k in seen:
            continue
        seen.add(k)
        out.append({"mbid": row["mbid"], "title": row["title"], "artist": row["artist"], "album": row.get("album") or "",
                    "rg": row.get("rg") or (row["mbid"] if not song else ""), "year": row.get("year") or "",
                    "type": row.get("type") or "", "score": -rank[0], "known": row["known"]})
        if len(out) == 3:
            break
    return out


def typed_due(w, now):
    m = w.get("match")
    if not want_typed(w):
        return False
    if not m:
        return True
    if m.get("no") or m.get("options"):
        return False
    return now - (m.get("at") or 0) >= (TYPED_AGAIN if m.get("error") else TYPED_RETRY)


def typed_pass(now=None):
    """Look for a match for each item added as typed that is due. Returns how many were looked up."""
    now = now or time.time()
    todo = [w for w in load_wants() if typed_due(w, now)][:20]
    for w in todo:
        try:
            opts = typed_options(w)
            m = {"at": int(now), "options": opts} if opts else {"at": int(now), "none": True}
        except Exception as e:
            log("typed item: MusicBrainz lookup failed for", w.get("id"), type(e).__name__)
            m = {"at": int(now), "error": True}
        with WANTS_LOCK:
            items = load_wants(strict=True)
            for x in items:     # still there, still as typed and still the same words
                if x.get("id") == w["id"] and want_typed(x) and (x["artist"], x["title"]) == (w["artist"], w["title"]):
                    x["match"] = m
                    save_wants(items)
                    break
    return len(todo)


def typed_loop():
    """A minute after a start, then whenever something is added as typed, and every ten minutes for what's due again."""
    TYPED_KICK.wait(TYPED_WAIT)
    while True:
        TYPED_KICK.clear()
        try:
            n = typed_pass()
            while n:                    # a list brings more than one pass takes (listin1)
                log("typed items: looked for a MusicBrainz match for %d" % n)
                n = typed_pass()
        except Exception as e:
            log("typed items: pass failed:", e)
        TYPED_KICK.wait(TYPED_AGAIN)


def want_dc_reset(w):
    """An item's name changed: deepcrate's entry under the old name goes (with a download still working on it), and
    the item is sent again under the new one on the next pass."""
    d = w.pop("dc", None) or {}
    if d.get("id"):
        DC_DELETE.add(d["id"])
    st = DC["states"].pop(w.get("id"), None) or {}
    if st.get("task") and not st.get("finished"):
        DC_STOP.add(st["task"])


def wants_match(body, action):
    """match {id, mbid}: the item takes that suggestion's MusicBrainz ID, title, artist, album and year (an item with
    the same song already on the list takes its place instead); unmatch {id}: back to how it was typed (Undo);
    nomatch {id}: none of them, stop suggesting. Returns {"item"} or {"merged": the other item's id}."""
    wid = text(body.get("id")).strip()
    with WANTS_LOCK:
        items = load_wants(strict=True)
        w = next((x for x in items if x.get("id") == wid), None)
        if not w:
            raise ValueError("that item isn't on the wishlist")
        if action == "nomatch":
            if not want_typed(w):
                raise ValueError("that item already has its MusicBrainz match")
            w["match"] = {"at": int(time.time()), "no": True}
            save_wants(items)
            return {"item": w}
        if action == "unmatch":
            was = w.get("was")
            if not was:
                raise ValueError("there's nothing to undo on that item")
            for f in ("mbid", "album", "year", "type"):
                w.pop(f, None)
            w.update(artist=was["artist"], title=was["title"], typed=True, note=was.get("note") or "Added as typed")
            for f in ("album", "year", "type"):
                if was.get(f):
                    w[f] = was[f]
            w.pop("was", None)
            (w.get("match") or {}).pop("chosen", None)
            want_dc_reset(w)
            save_wants(items)
            DC_KICK.set()
            return {"item": w}
        mbid = text(body.get("mbid")).strip().lower()
        opt = next((o for o in (w.get("match") or {}).get("options") or [] if o.get("mbid") == mbid), None)
        if not want_typed(w) or not opt:
            raise ValueError("that isn't one of the matches Atlas suggested for it")
        key = want_key(w["kind"], opt["artist"], opt["title"])
        other = next((x for x in items if x is not w and (x.get("mbid") == mbid or want_key(x["kind"], x["artist"], x["title"]) == key)), None)
        if other:
            items.remove(w)
            want_dc_reset(w)
            save_wants(items)
            DC_KICK.set()
            return {"merged": other["id"]}
        w["was"] = {f: w[f] for f in ("artist", "title", "note", "album", "year", "type") if w.get(f)}
        w.update(artist=opt["artist"][:200], title=opt["title"][:300], mbid=mbid, note="Matched on MusicBrainz")
        for f in ("album", "year", "type"):
            w.pop(f, None)
        if w["kind"] == "song" and opt.get("album"):
            w["album"] = opt["album"][:300]
        if text(opt.get("year")).isdigit():
            w["year"] = text(opt["year"])[:4]
        if w["kind"] == "album" and opt.get("type") in ("album", "ep", "single"):
            w["type"] = opt["type"]
        w.pop("typed", None)
        w["match"]["chosen"] = mbid
        want_dc_reset(w)
        save_wants(items)
    DC_KICK.set()
    return {"item": w}


# deepcrate's off switch (server 0.6.17). Two ways to keep the wishlist from deepcrate, both on the Wishlist page:
# the switch at the top (settings.json "deepcrate_off": nothing goes while it is off) and one item's hold (wants.json
# "hold": that item is Joey's to find himself). Either way dc_sync takes back what deepcrate hasn't finished.
# An item goes to his list by itself when he deletes its download in the Inbox instead of importing it (0.6.65; Joey,
# Dec 24: "it moves it to "Do it myself" instead of having deepcrate re-search"): dc_sync sets hold and "dropped"
# {task, at, mine: it was his already}. Restoring the download from the trash gives it back; "Send to deepcrate" has
# deepcrate look for another copy.

DROPPED = "Downloaded, then deleted from the Inbox instead of imported. deepcrate won’t look for it again"


def dc_paused():
    return bool(settings().get("deepcrate_off"))


def kept_back(w, paused):
    return bool(paused or w.get("hold"))


def wants_hold(body):
    """{id, on}: keep one item from deepcrate (on) or let it go there again (off). Returns the item."""
    wid, on = text(body.get("id")).strip(), bool(body.get("on"))
    with WANTS_LOCK:
        items = load_wants(strict=True)
        w = next((x for x in items if x.get("id") == wid), None)
        if not w:
            raise ValueError("that item isn't on the wishlist")
        if on:
            w["hold"] = True
        else:
            w.pop("hold", None)
            if w.pop("dropped", None):      # he deleted what came: forget that download, so another copy is looked for
                w.pop("dc", None)
        save_wants(items)
    DC_KICK.set()
    return w


def wants_deepcrate(body):
    """{on}: the switch at the top of the Wishlist page."""
    on = bool(body.get("on"))
    def flip(s):
        if on:
            s.pop("deepcrate_off", None)
        else:
            s["deepcrate_off"] = True
    change_settings(flip)
    log("deepcrate: switched %s on the Wishlist page" % ("on" if on else "off"))
    DC_KICK.set()


# ---------------------------------------------------------------- imported playlists (0.6.11)
# tools/apple_import.py (and the like) writes atlas/playlists/<source>.json: {"source", "playlists": [{"id", "name",
# "kind", "added", "modified", "items": [{"artist", "title", "album", "year", "length"}]}]}. Each song's state is
# worked out on every look, so a playlist fills in as its songs arrive: in the library, on the wishlist, or missing.

PLAYLISTS_DIR = os.path.join(HOME, "playlists")
# A playlist's own cover (plcovers1): atlas/playlists/covers/<id>.jpg, made by tools/apple_covers.py from the cover
# Apple Music shows for it. A playlist without one keeps the grid of its albums' covers.
PL_COVER_DIR = os.path.join(PLAYLISTS_DIR, "covers")
PL_COVER_NAME = re.compile(r"[A-Za-z0-9_-]{1,64}\.jpg")
_pl_cache = {"sig": None, "lists": []}
_pl_loose = {"mtime": None, "idx": {}}
_pl_near = {"sig": None, "by": {}}


def loose_title(s):
    """A title without anything in brackets or after " - ", "+" as "and" (as tools/spotify_import.py matches)."""
    s = re.sub(r"\s*[\(\[][^\)\]]*[\)\]]", "", text(s)).replace("+", " and ")
    return fold(re.sub(r"\s+-\s+.*$", "", s))


def no_the(f):
    return f[3:] if f.startswith("the") and len(f) > 6 else f


def spelled(title):
    """(a title's words, the numbers in it, what kind of take it says it is), to tell two spellings of one title."""
    s = "".join(c for c in unicodedata.normalize("NFKD", title.lower()) if not unicodedata.combining(c))
    s = re.sub(r"(?<=[a-z])0|0(?=[a-z])", "o", re.sub(r"['’‘`]", "", s))        # W0RLD VISI0N
    return re.findall(r"[^\W_]+", s), sorted(re.findall(r"\d+", s)), {n for n, words in atlas_videos.MARKS if words.search(title)}


def near_title(a, b):
    """How alike two titles of one artist are, 0 when they may be two songs: "Jynweythek" and "Jynweythek Ylow" are one,
    "Recorder 21" and "Recorder 22" are not, nor is a live take its studio one. It counts only with the length."""
    (_, n1, m1), (_, n2, m2) = spelled(a), spelled(b)
    if n1 != n2 or m1 != m2:
        return 0
    best = 0
    for x in {a, re.sub(r"\s*[\(\[][^\)\]]*[\)\]]", "", a)}:
        for y in {b, re.sub(r"\s*[\(\[][^\)\]]*[\)\]]", "", b)}:
            short, long = sorted((spelled(x)[0], spelled(y)[0]), key=len)
            s, l = "".join(short), "".join(long)
            if len(s) >= 4:
                best = max(best, 0.9 if long[:len(short)] == short else 0, difflib.SequenceMatcher(None, s, l, False).ratio())
    return best if best >= 0.8 else 0


def song_spelled_otherwise(artist, title, length, idx):
    """The track key of a library song by this artist, as long as this one to two seconds, under a title written a little
    differently (plgap1). Spotify's and Apple's titles aren't always the ones beets has."""
    try:
        sig = (_have_cache["mtime"], os.path.getmtime(LIB_FILE))
    except OSError:
        return None
    if _pl_near["sig"] != sig:
        long, by = {r[0]: r[6] for r in load_json(LIB_FILE, {}).get("tracks") or [] if len(r) > 6 and r[6]}, defaultdict(list)
        for k, t in (idx.get("t") or {}).items():
            if k in long:
                by[no_the(fold(t[1]))].append((long[k], k, t[0]))
        _pl_near.update(sig=sig, by=dict(by))
    near = [(near_title(title, t), -abs(s - length), k) for s, k, t in _pl_near["by"].get(no_the(fold(artist))) or [] if abs(s - length) <= 2]
    best = max(near, default=(0, 0, None))
    return best[2] if best[0] else None


def song_in_library(artist, title, idx, length=0):
    """The track key of a library song with this artist and title: the wishlist's match, then a looser one, then, when
    its length is known, one that is as long and spelled nearly the same."""
    if not idx:
        return None
    k = idx["at"].get(fold(artist) + "|" + norm_title(title))
    if k:
        return k
    if _pl_loose["mtime"] != _have_cache["mtime"]:
        lo = {}
        for tk, t in (idx.get("t") or {}).items():
            lo.setdefault(no_the(fold(t[1])) + "|" + loose_title(t[0]), tk)
        _pl_loose.update(mtime=_have_cache["mtime"], idx=lo)
    k = _pl_loose["idx"].get(no_the(fold(artist)) + "|" + loose_title(title))
    return k or (song_spelled_otherwise(artist, title, length, idx) if length and artist and title else None)


def playlists_load():
    try:
        names = sorted(n for n in os.listdir(PLAYLISTS_DIR) if n.endswith(".json"))
        sig = tuple((n, os.path.getmtime(os.path.join(PLAYLISTS_DIR, n))) for n in names)
    except OSError:
        return []
    if _pl_cache["sig"] != sig:
        out = []
        for n in names:
            d = load_json(os.path.join(PLAYLISTS_DIR, n), {}) or {}
            for p in (d.get("playlists") if isinstance(d, dict) else None) or []:
                if isinstance(p, dict) and p.get("id") and isinstance(p.get("items"), list):
                    out.append(dict(p, id=text(p["id"]), source=text(p.get("source") or d.get("source"))))
        _pl_cache.update(sig=sig, lists=out)
    return _pl_cache["lists"]


# Playlists Joey deleted from the page before importing them (plhold1): {"v": 1, "removed": {id: when}}. The playlist
# stays in its source's file, so a new run of tools/apple_import.py doesn't bring it back and "Put back" can.
PL_REMOVED_FILE = os.path.join(HOME, "playlists-removed.json")
_pl_removed_lock = threading.Lock()


def playlists_removed():
    d = load_json(PL_REMOVED_FILE, {})
    r = d.get("removed") if isinstance(d, dict) else None
    return r if isinstance(r, dict) else {}


def playlist_remove(pid):
    """Take a playlist that isn't imported off the page. Nothing else is touched: not Navidrome, not the wishlist."""
    if not any(p["id"] == pid for p in playlists_load()):
        raise ValueError("That playlist isn't there any more.")
    if not playlists_remove([pid]) and pid in ndpl_on():
        raise ValueError("That playlist is imported into Navidrome, so it can't be deleted here.")


def playlists_remove(ids):
    """The same for several at once (amtab1). One that is imported, already deleted or not there is passed over. Returns
    the ones that went, for Undo."""
    there = {p["id"] for p in playlists_load()}
    with _pl_removed_lock:
        gone, on = playlists_removed(), ndpl_on()
        went = [i for i in dict.fromkeys(ids) if i in there and i not in on and i not in gone]
        if went:
            write_json_atomic(HOME, os.path.basename(PL_REMOVED_FILE), {"v": 1, "removed": dict(gone, **{i: iso_now() for i in went})})
    return went


def playlist_restore(*ids):
    """Put deleted playlists back on the page. No fuss if one is already there."""
    with _pl_removed_lock:
        gone = playlists_removed()
        left = {i: at for i, at in gone.items() if i not in ids}
        if left != gone:
            write_json_atomic(HOME, os.path.basename(PL_REMOVED_FILE), {"v": 1, "removed": left})


_pl_songs = {"sig": None, "by": {}}


def playlists_within(lists, on):
    """{id: the id of the playlist by the same name that has all its songs}, for the ones there is such a one for (amtab1:
    Joey's Apple Music has "twenty øne piløts" eleven times, each older one inside the newest). Of two with the same songs,
    the imported one stands, else the one that was changed last. The playlist named is never one that is inside another."""
    if _pl_songs["sig"] != _pl_cache["sig"]:
        by = {p["id"]: frozenset((text(it.get("artist")).lower(), text(it.get("title")).lower()) for it in p["items"] if isinstance(it, dict))
              for p in playlists_load()}
        _pl_songs.update(sig=_pl_cache["sig"], by=by)
    songs, named = _pl_songs["by"], defaultdict(list)
    for p in lists:
        if songs.get(p["id"]):
            named[(p.get("source"), text(p.get("name")).strip().lower())].append(p)
    out = {}
    for same in named.values():
        # The one with the most songs first, so that whatever holds a playlist comes before it.
        same.sort(key=lambda p: (len(songs[p["id"]]), p["id"] in on, text(p.get("modified")), p["id"]), reverse=True)
        stand = []
        for p in same:
            holder = next((s for s in stand if songs[p["id"]] <= songs[s["id"]]), None)
            if holder:
                out[p["id"]] = holder["id"]
            else:
                stand.append(p)
    return out


def playlist_art(pid):
    """The address of a playlist's own cover, changed whenever the file is, or None when it has none."""
    name = text(pid) + ".jpg"
    if not PL_COVER_NAME.fullmatch(name):
        return None
    try:
        st = os.stat(os.path.join(PL_COVER_DIR, name))
    except OSError:
        return None
    return "plcovers/%s?v=%x" % (name, int(st.st_mtime)) if st.st_size else None


def playlist_rows(p, idx, wanted):
    rows = []
    for it in p["items"]:
        if not isinstance(it, dict):
            continue
        artist, title, album = text(it.get("artist")), text(it.get("title")), text(it.get("album"))
        k = song_in_library(artist, title, idx, num(it.get("length"), int))
        t = (idx or {}).get("t", {}).get(k) if k else None
        if k:
            state = "have"
        elif want_key("song", artist, title) in wanted or (album and want_key("album", artist, album) in wanted):
            state = "wanted"
        else:
            state = "missing"
        rows.append({"artist": artist, "title": title, "album": album, "year": text(it.get("year")),
                     "length": it.get("length") or 0, "state": state, "track": k, "albumKey": t[4] if t else None})
    return rows


def playlists_view(pid=None):
    """All playlists with counts, or one (pid) with its songs. None if pid isn't there. The ones he deleted (plhold1)
    are under "removed", apart from the rest, and can't be opened."""
    idx = have_index()
    # An album that came without the song brings it no more.
    wanted = {want_key(w["kind"], w["artist"], w["title"]) for w in load_wants() if not want_have(w, idx)}
    on, done, removed = ndpl_on(), ndpl_done(), playlists_removed()
    out, gone, nd = [], [], (idx or {}).get("nd") or {}
    within = {} if pid else playlists_within([p for p in playlists_load() if p["id"] not in removed], on)
    for p in playlists_load():
        if pid and (p["id"] != pid or pid in removed):
            continue
        rows = playlist_rows(p, idx, wanted)
        faces = {r["albumKey"]: nd[r["track"]] for r in reversed(rows) if r["albumKey"] and nd.get(r["track"])}
        v = {k: p.get(k) for k in ("id", "name", "source", "kind", "added", "modified")}
        v.update(n=len(rows), have=sum(1 for r in rows if r["state"] == "have"),
                 wanted=sum(1 for r in rows if r["state"] == "wanted"), missing=sum(1 for r in rows if r["state"] == "missing"),
                 covers=list(dict.fromkeys(r["albumKey"] for r in rows if r["albumKey"]))[:4],
                 nd=ndpl_view(p["id"], on, done), art=playlist_art(p["id"]), within=within.get(p["id"]))
        # For the desktop app, whose covers are Navidrome's: a song of each of the four albums.
        v["faces"] = [faces[k] for k in v["covers"] if k in faces]
        if p.get("spotify"):
            v.update({k: p.get(k) for k in ("spotify", "url", "owner", "description", "total", "unread", "maybeMore")})
            v["skipped"] = (p.get("skipped") or []) if pid else len(p.get("skipped") or [])
        if pid:
            v["items"] = rows
            return v
        (gone if p["id"] in removed else out).append(v)
    return None if pid else {"playlists": out, "removed": gone, "built": bool(idx)}


def playlist_behind(nid):
    """The imported playlist that Doctor keeps in Navidrome under this id, for the desktop app, which shows the songs that
    are not here yet where they belong (plgap1): {"playlist": None}, or {"playlist": {"id", "name", "source", "hunting",
    "songs": [...]}}. "songs" is all of it in order: a song in the library is Navidrome's id for it, and one that isn't is
    {"artist", "title", "album", "year", "length", "want"}, with "want" what is on the wishlist for it (the song, or its
    album), as in wants_view, or None. "hunting" is whether deepcrate looks for what is on the wishlist."""
    done = ndpl_done().get("playlists")
    kept = {k for k, st in (done if isinstance(done, dict) else {}).items() if isinstance(st, dict) and st.get("id") == nid and not st.get("gone")}
    kept &= set(ndpl_on())
    p = next((p for p in playlists_load() if p["id"] in kept), None)
    if not p or not nid:
        return {"playlist": None}
    idx, wants = have_index(), wants_view()
    wanted = {w["key"]: w for w in reversed(wants["items"]) if not w["have"]}
    nd, songs = (idx or {}).get("nd") or {}, []
    for r in playlist_rows(p, idx, wanted):
        if r["state"] == "have":
            songs += [nd[r["track"]]] if nd.get(r["track"]) else []
        elif r["title"]:
            w = wanted.get(want_key("song", r["artist"], r["title"])) or (r["album"] and wanted.get(want_key("album", r["artist"], r["album"]))) or None
            songs.append(dict({f: r[f] for f in ("artist", "title", "album", "year", "length")},
                              want=w and {f: w.get(f) for f in ("id", "kind", "title", "hold", "dl")}))
    return {"playlist": {"id": p["id"], "name": p.get("name"), "source": p.get("source"), "songs": songs,
                         "hunting": bool(wants["deepcrate"]["on"] and not wants["deepcrate"]["paused"])}}


# ---------------------------------------------------------------- the whole album (wholealbum1)
# The album's page in the apps shows the songs of its release that aren't in the library too, each with a bookmark (Joey, Jan 2, 2027).
# Doctor says which songs those are (doctor_album.whole): it has the releases and the files. Atlas adds the wishlist, and what to send
# to it. The form is hub/BUILD-JAN-2.md, part 6.

DOCTOR_URL = os.environ.get("ATLAS_DOCTOR_URL", "http://127.0.0.1:8020/doctor").rstrip("/")


def album_at_doctor(nd):
    """(status, answer) of Doctor for an album by Navidrome's number."""
    try:
        with urllib.request.urlopen("%s/api/album/%s/songs" % (DOCTOR_URL, nd), timeout=20) as r:
            return 200, json.loads(r.read())
    except urllib.error.HTTPError as e:
        try:
            d = json.loads(e.read())
            return e.code, {"error": text(d["msg"]), "why": text(d.get("why"))}
        except (ValueError, KeyError, TypeError):
            return 503, {"error": "Doctor couldn't tell.", "why": "doctor"}
    except (OSError, ValueError):
        return 503, {"error": "Doctor doesn't answer right now.", "why": "doctor"}


def album_behind(nd):
    """(status, answer): every song of the release of an album, by Navidrome's number, with what is on the wishlist for it and for the
    album, and what the wishlist takes to put it there ("wish")."""
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", nd):
        return 404, {"error": "That isn't an album's number.", "why": "gone"}
    code, d = album_at_doctor(nd)
    if code != 200:
        return code, d
    idx, wants = have_index() or {}, wants_view()
    waits = [w for w in wants["items"] if not w["have"]]
    songs = {k: w for w in reversed(waits) if w["kind"] == "song" for k in (w["key"], w.get("mbid")) if k}
    told = lambda w: w and {f: w.get(f) for f in ("id", "kind", "title", "hold", "dl")}
    ref, group = "a%d" % d["aid"], (d["release"] or {}).get("group")
    its = next((w for w in waits if w["kind"] == "album" and (w["key"] == want_key("album", d["artist"], d["title"]) or (group and w.get("mbid") == group)
                or (w.get("ref") == ref and norm_title(w["title"]) == norm_title(d["title"])))), None)
    rows, year = [], str(d["year"] or "")
    for r in d["rows"]:
        row = {"disc": r["disc"], "no": r["no"], "title": r["title"], "artist": r["artist"] or d["artist"], "length": (r["ms"] or 0) / 1000,
               "song": r["song"], "here": r["here"], "apart": r["apart"], "want": None, "wish": None, "elsewhere": None}
        if not r["here"]:
            keys = [want_key("song", row["artist"], row["title"]), want_key("song", d["artist"], row["title"]), r["recording"]]
            row["want"] = told(next((songs[k] for k in keys if k in songs), None) or its)
            wish = {"kind": "song", "title": row["title"], "artist": row["artist"], "album": d["title"], "year": year, "mbid": r["recording"] or "", "source": "musicbrainz"}
            # A song of that name is in the library, on another album or as another take: a plain wish would count as arrived at once.
            row["wish"] = dict(wish, **({"why": "replace", "note": "Clean copy: For the album \u201c%s\u201d" % d["title"]} if want_have(wish, idx)
                                        else {"note": "From the album \u201c%s\u201d" % d["title"]}))
            row["elsewhere"] = song_elsewhere(r["recording"], ref, idx)
        rows.append(row)
    gone = sum(not r["here"] for r in rows)
    wish = {"kind": "album", "title": d["title"], "artist": d["artist"], "year": year, "mbid": group or "", "why": "replace", "ref": ref, "source": "doctor",
            "note": "Clean copy: Missing %d of %d songs" % (gone, len(rows))} if gone else None
    return 200, {"album": {"id": nd, "title": d["title"], "artist": d["artist"], "state": d["state"], "why": d["why"], "rows": rows, "others": d["others"],
                           "want": told(its), "wish": wish, "hunting": bool(wants["deepcrate"]["on"] and not wants["deepcrate"]["paused"])}}


def song_elsewhere(recording, ref, idx):
    """{"song", "album", "album_id"} when the very same recording is in the library on another album than ref ("a548")."""
    k = (idx.get("rec") or {}).get(recording or "")
    t = (idx.get("t") or {}).get(k) or []
    album, song = t[4] if len(t) > 4 else None, (idx.get("nd") or {}).get(k)
    at = at_navidrome(album) if album and album != ref else {}
    name = ((match_now().get("albums") or {}).get(album) or [""])[0]
    return {"song": song, "album": name, "album_id": at["nd"]} if at and song and name else None


def playlist_wish(pid):
    """Put every missing song of a playlist on the wishlist. Returns what was added, for the toast and its Undo."""
    p = playlists_view(pid)
    if not p:
        raise ValueError("That playlist isn't there any more.")
    note = "From your %s playlist “%s”" % (p["source"] or "imported", p["name"])
    todo = [{"kind": "song", "artist": r["artist"], "title": r["title"], "album": r["album"], "year": r["year"],
             "source": "playlists", "note": note} for r in p["items"] if r["state"] == "missing" and r["artist"] and r["title"]]
    wished = {want_key("song", r["artist"], r["title"]) for r in p["items"] if r["state"] == "wanted"}
    new, already, full = wants_add_many(todo, (pid, p["name"]), wished)
    if new:
        DC_KICK.set()
    return {"ok": True, "added": len(new), "ids": [w["id"] for w in new], "already": already, "full": full}


# ---------------------------------------------------------------- Spotify playlists (spotplay1, server 0.6.27)
# Joey pastes a public Spotify playlist's link. Atlas reads Spotify's two public pages for it, with no account and no
# key:
# - the embed player (open.spotify.com/embed/playlist/ID): the first 100 songs, with title, artists and length;
# - the playlist's own page (open.spotify.com/playlist/ID, as Spotify serves it to a program, not a browser): the
#   name, the owner, how many songs the playlist really has, and the album of the first 30.
# Songs after the 100th can't be read that way, and Atlas says how many there are. The playlist is kept in
# atlas/playlists/spotify.json, so the Playlists page shows it like the Apple ones. Only the playlist's ID goes to
# Spotify, with a plain User-Agent (never the contact address MusicBrainz gets).
# Import puts the missing songs on the wishlist (deepcrate) and asks Doctor, which has the Navidrome login, to keep a
# Navidrome playlist of the songs that are in the library: atlas/nd-playlists.json (below) is the hand-over.

SPOTIFY_WEB = os.environ.get("ATLAS_SPOTIFY_URL", "https://open.spotify.com").rstrip("/")
SP_UA = PLAIN_UA
SP_FILE = os.path.join(PLAYLISTS_DIR, "spotify.json")
SP_ID = re.compile(r"^[A-Za-z0-9]{22}$")
SP_MAX = 100                      # the most songs Spotify's embed page lists
SP_BYTES = 8 << 20
SP_HOSTS = {"open.spotify.com", "play.spotify.com"}
SP_SHORT = {"spotify.link", "spotify.app.link"}
SP_KINDS = {"album": "an album", "track": "a song", "artist": "an artist", "episode": "a podcast episode",
            "show": "a podcast", "user": "a profile"}
_sp_lock = threading.Lock()
_sp_save = threading.Lock()


class SpotifyError(Exception):
    def __init__(self, msg, code=400):
        super().__init__(msg)
        self.code = code


class _SpRedirect(urllib.request.HTTPRedirectHandler):
    """Follow a redirect only to Spotify's own hosts."""
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if (urllib.parse.urlsplit(newurl).hostname or "").lower() not in SP_HOSTS | SP_SHORT:
            return None
        return super().redirect_request(req, fp, code, msg, headers, newurl)


SP_OPEN = urllib.request.build_opener(_SpRedirect)


def sp_not_playlist(kind):
    msg = "That Spotify link is to %s, not a playlist." % SP_KINDS.get(kind, "something else")
    if kind == "album":
        msg += " To bring in an album, paste its link in the Inbox's search."
    return msg


def spotify_unshort(url):
    """Where a spotify.link short link leads (it's only ever followed to Spotify's own hosts)."""
    req = urllib.request.Request(url, headers={"User-Agent": SP_UA, "Accept": "text/html"})
    try:
        with SP_OPEN.open(req, timeout=15) as r:
            final, body = r.geturl(), r.read(1 << 20).decode("utf-8", "replace")
    except (urllib.error.URLError, OSError, ValueError):
        raise SpotifyError("Couldn't open that short link. Paste the open.spotify.com link instead "
                           "(in Spotify: Share → Copy link to playlist).", 502)
    if (urllib.parse.urlsplit(final).hostname or "").lower() in SP_HOSTS:
        return final
    m = re.search(r"https://open\.spotify\.com/(?:intl-[A-Za-z-]+/)?[a-z]+/[A-Za-z0-9]{22}", body)
    if m:
        return m.group(0)
    raise SpotifyError("That short link doesn't lead to a Spotify playlist. Paste the open.spotify.com link instead.")


def spotify_playlist_id(s, resolve=True):
    """The 22-letter ID in a pasted Spotify playlist link, URI or bare ID. It's kept exactly as it is, because
    Spotify's IDs are case-sensitive. Raises SpotifyError with something to tell Joey."""
    s = text(s).strip()
    if SP_ID.match(s):
        return s
    m = re.search(r"\bspotify:(?:user:[^:\s]+:)?([a-z]+):([A-Za-z0-9]{22})\b", s)
    if m and "://" not in s:
        if m.group(1) == "playlist":
            return m.group(2)
        raise SpotifyError(sp_not_playlist(m.group(1)))
    m = re.search(r"https?://[^\s<>\"']+", s)
    url = m.group(0) if m else ("https://" + s if re.match(r"^(open\.spotify\.com|spotify\.link)/", s) else "")
    host = (urllib.parse.urlsplit(url).hostname or "").lower() if url else ""
    if host in SP_SHORT and resolve:
        return spotify_playlist_id(spotify_unshort(url), resolve=False)
    if host not in SP_HOSTS:
        raise SpotifyError("That isn't a Spotify playlist link. In Spotify, open the playlist, then Share → Copy link "
                           "to playlist, and paste that.")
    parts = [p for p in urllib.parse.urlsplit(url).path.split("/") if p]
    if parts and parts[0].startswith("intl-"):
        parts = parts[1:]
    if parts and parts[0] == "embed":
        parts = parts[1:]
    if len(parts) >= 4 and parts[0] == "user" and parts[2] == "playlist":
        parts = parts[2:]
    if len(parts) >= 2 and SP_ID.match(parts[1]):
        if parts[0] == "playlist":
            return parts[1]
        raise SpotifyError(sp_not_playlist(parts[0]))
    raise SpotifyError("That Spotify link isn't to a playlist. Open the playlist in Spotify, then Share → Copy link "
                       "to playlist.")


def spotify_get(path):
    """A public Spotify page as text, or None when Spotify says there's no such page."""
    req = urllib.request.Request(SPOTIFY_WEB + path, headers={"User-Agent": SP_UA, "Accept": "text/html",
                                                               "Accept-Language": "en"})
    try:
        with SP_OPEN.open(req, timeout=20) as r:
            return r.read(SP_BYTES).decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        if e.code in (400, 404, 410):
            return None
        raise SpotifyError("Spotify answered %d. Try again in a minute." % e.code, 502)
    except (urllib.error.URLError, OSError, ValueError):
        raise SpotifyError("Couldn't reach Spotify. Try again in a minute.", 502)


def sp_script(page, sid):
    m = re.search(r'<script[^>]*\bid="%s"[^>]*>(.*?)</script>' % re.escape(sid), page, re.S)
    return m.group(1).strip() if m else ""


def sp_artists(s):
    """The embed page joins a song's artists with a comma and a no-break space ("Tyler, The Creator" has a plain one)."""
    return [a.strip() for a in text(s).split(", ") if a.strip()]


def sp_song(title, artists, album, secs, uri):
    return {"artist": artists[0], "artists": artists[:8], "title": title, "album": album, "year": "",
            "length": max(0, int(secs or 0)), "spotify": uri.rsplit(":", 1)[1] if uri.startswith("spotify:track:") else ""}


def sp_item(title, artists, album, secs, uri, kind):
    """("song", row), or ("skip", {title, why}) for what can't be looked for: a podcast episode, or no artist."""
    title = re.sub(r"\s+", " ", text(title)).strip()
    if kind == "episode" or uri.startswith("spotify:episode:"):
        return "skip", {"title": title or "Untitled", "why": "a podcast episode"}
    if not (uri.startswith("spotify:track:") or uri.startswith("spotify:local:")):
        return "skip", {"title": title or "Untitled", "why": "not a song"}
    if not title or not artists:
        return "skip", {"title": title or "Untitled", "why": "Spotify gives no artist" if title else "Spotify gives no title"}
    return "song", sp_song(title, artists, album, secs, uri)


def spotify_embed(pid):
    """The embed player's list: {name, owner, songs, skipped}, the first SP_MAX entries. None if there's no page or
    it can't be read."""
    page = spotify_get("/embed/playlist/" + pid)
    if page is None:
        return None
    try:
        ent = json.loads(sp_script(page, "__NEXT_DATA__"))["props"]["pageProps"]["state"]["data"]["entity"]
    except (ValueError, KeyError, TypeError):
        log("spotify: the embed page for", pid, "has no list Atlas can read")
        return None
    if not isinstance(ent, dict) or not isinstance(ent.get("trackList"), list):
        return None
    out = {"name": text(ent.get("name") or ent.get("title")).strip(), "owner": text(ent.get("subtitle")).strip(),
           "songs": [], "skipped": [], "listed": 0}
    for t in ent["trackList"]:
        if not isinstance(t, dict):
            continue
        out["listed"] += 1
        try:
            secs = round(float(t.get("duration") or 0) / 1000)
        except (TypeError, ValueError):
            secs = 0
        what, row = sp_item(t.get("title"), sp_artists(t.get("subtitle")), "", secs, text(t.get("uri")),
                            text(t.get("entityType")).lower())
        out["songs" if what == "song" else "skipped"].append(row)
    return out


def sp_dig(d, *keys):
    for k in keys:
        d = d.get(k) if isinstance(d, dict) else None
    return d


def spotify_page(pid):
    """The playlist's own page: {name, owner, description, total, songs (the first 30, with albums), skipped}. None
    if there's no such public playlist; what can't be read is left empty."""
    page = spotify_get("/playlist/" + pid)
    if page is None:
        return None
    out = {"name": "", "owner": "", "description": "", "total": None, "songs": [], "skipped": [], "listed": 0}
    m = re.search(r'<meta name="music:song_count" content="(\d+)"', page)
    if m:
        out["total"] = int(m.group(1))
    m = re.search(r'<meta property="og:title" content="([^"]*)"', page)
    if m:
        out["name"] = html_unescape(m.group(1)).strip()
    try:
        st = json.loads(base64.b64decode(sp_script(page, "initialState") or "e30="))
    except (ValueError, TypeError):
        st = {}
    ent = sp_dig(st, "entities", "items", "spotify:playlist:" + pid)
    if not isinstance(ent, dict):
        return out
    out["name"] = text(ent.get("name")).strip() or out["name"]
    out["owner"] = text(sp_dig(ent, "ownerV2", "data", "name")).strip()
    out["description"] = html_unescape(re.sub(r"<[^>]+>", "", text(ent.get("description")))).strip()[:500]
    total = sp_dig(ent, "content", "totalCount")
    if isinstance(total, int):
        out["total"] = total
    for it in sp_dig(ent, "content", "items") or []:
        d = sp_dig(it, "itemV3", "data") if isinstance(it, dict) else None
        if not isinstance(d, dict):
            continue
        out["listed"] += 1
        idt = d.get("identityTrait") or {}
        kind = text(sp_dig(d, "entityTypeTrait", "type")).lower().replace("entity_type_", "")
        artists = [text(c.get("name")).strip() for c in sp_dig(idt, "contributors", "items") or []
                   if isinstance(c, dict) and text(c.get("name")).strip()]
        album = text(sp_dig(idt, "contentHierarchyParent", "identityTrait", "name")).strip()
        secs = sp_dig(d, "consumptionExperienceTrait", "duration", "seconds") or 0
        what, row = sp_item(idt.get("name"), artists, album, secs if isinstance(secs, (int, float)) else 0,
                            text(d.get("uri")), kind)
        out["songs" if what == "song" else "skipped"].append(row)
    return out


def spotify_read(pid):
    """Everything Spotify's public pages give for one playlist, and how much of it they couldn't."""
    embed = spotify_embed(pid)
    page = spotify_page(pid)
    if not embed and not (page and (page["songs"] or page["name"])):
        raise SpotifyError("Spotify doesn't show that playlist publicly, so Atlas can't read it. If it's yours, make it "
                           "public in Spotify (the playlist's ⋯ menu → Make public), then try again.", 404)
    base = embed if embed and embed["listed"] >= (page or {}).get("listed", 0) else page
    songs, skipped = list(base["songs"]), list(base["skipped"])
    albums = {s["spotify"]: s["album"] for s in (page or {}).get("songs") or [] if s["spotify"] and s["album"]}
    for s in songs:
        s["album"] = s["album"] or albums.get(s["spotify"], "")
    listed = base["listed"]
    total = (page or {}).get("total")
    known = isinstance(total, int) and total >= listed
    return {"spotify": pid, "name": (page or {}).get("name") or (embed or {}).get("name") or "Spotify playlist",
            "owner": (page or {}).get("owner") or (embed or {}).get("owner") or "",
            "description": (page or {}).get("description") or "",
            "items": songs, "skipped": skipped, "total": total if known else listed,
            "unread": total - listed if known else 0,
            "maybeMore": not known and listed >= SP_MAX}


def iso_now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def spotify_save(r):
    """Keep (or refresh) one read playlist in atlas/playlists/spotify.json. Returns its id there."""
    with _sp_save:
        d = load_json(SP_FILE, {}) or {}
        lists = [p for p in (d.get("playlists") if isinstance(d, dict) else None) or [] if isinstance(p, dict)]
        pid = "spotify-" + r["spotify"]
        old = next((p for p in lists if p.get("id") == pid), {})
        now = iso_now()
        entry = {"id": pid, "spotify": r["spotify"], "name": r["name"], "kind": "Spotify playlist", "owner": r["owner"],
                 "description": r["description"], "url": "https://open.spotify.com/playlist/" + r["spotify"],
                 "added": old.get("added") or now, "modified": now, "total": r["total"], "unread": r["unread"],
                 "maybeMore": r["maybeMore"], "skipped": r["skipped"][:200], "items": r["items"]}
        if old:
            lists = [entry if p.get("id") == pid else p for p in lists]
        else:
            lists.append(entry)
        os.makedirs(PLAYLISTS_DIR, exist_ok=True)
        write_json_atomic(PLAYLISTS_DIR, "spotify.json", {"source": "Spotify", "playlists": lists})
    log("spotify: read playlist %s: %d songs of %d, %d skipped" % (r["spotify"], len(r["items"]), r["total"],
                                                                   len(r["skipped"])))
    return pid


def spotify_forget(pid):
    """Take a read Spotify playlist off the Playlists page. Navidrome and the wishlist keep what they have."""
    with _sp_save:
        d = load_json(SP_FILE, {}) or {}
        lists = [p for p in (d.get("playlists") if isinstance(d, dict) else None) or [] if isinstance(p, dict)]
        left = [p for p in lists if p.get("id") != pid]
        if len(left) == len(lists):
            raise ValueError("That playlist isn't there any more.")
        write_json_atomic(PLAYLISTS_DIR, "spotify.json", {"source": "Spotify", "playlists": left})
    ndpl_write(off=pid)


# ---- the hand-over to Doctor: atlas/nd-playlists.json lists each playlist Joey imported into Navidrome, with the
# Navidrome ids of its songs that are in the library, in the playlist's order. Atlas writes it on Import and after
# every build (new songs have Navidrome ids by then); Doctor makes and fills the playlists (doctor_playlists.py) and
# says what it did in library-doctor/nd-playlists.json.

ND_PL_FILE = os.path.join(HOME, "nd-playlists.json")
_ndpl_lock = threading.Lock()


def ndpl_on():
    d = load_json(ND_PL_FILE, {}) or {}
    return {p["key"]: p for p in (d.get("playlists") if isinstance(d, dict) else None) or []
            if isinstance(p, dict) and p.get("key")}


def ndpl_done():
    d = load_json(os.path.join(DOCTOR_DIR, "nd-playlists.json"), {})
    return d if isinstance(d, dict) else {}


def ndpl_songs(p, idx):
    """The Navidrome ids of a playlist's songs that are in the library, in the playlist's order."""
    nd = (idx or {}).get("nd") or {}
    out = []
    for it in p.get("items") or []:
        if not isinstance(it, dict):
            continue
        k = song_in_library(text(it.get("artist")), text(it.get("title")), idx, num(it.get("length"), int))
        n = nd.get(k) if k else None
        if n and n not in out:
            out.append(n)
    return out


def ndpl_comment(p):
    src = text(p.get("source")) or "imported"
    where = (" (" + p["url"].replace("https://", "") + ")") if text(p.get("url")).startswith("https://") else ""
    return "From the %s playlist%s. Atlas adds each song once it's in the library." % (src, where)


def ndpl_write(on=None, off=None):
    """Rewrite the hand-over with every imported playlist's songs as they are now (turning one on or off first).
    Only writes when something changed, so Doctor isn't stirred for nothing."""
    with _ndpl_lock:
        cur = ndpl_on()
        if off:
            cur.pop(off, None)
        lists = {p["id"]: p for p in playlists_load()}
        for key in [on] if isinstance(on, str) else on or []:
            if key in lists and key not in cur:
                cur[key] = {"key": key, "since": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")}
        idx = have_index()
        out = [{"key": k, "name": text(lists[k].get("name")).strip()[:200] or "Playlist", "source": text(lists[k].get("source")),
                "since": e.get("since"), "comment": ndpl_comment(lists[k]), "songs": ndpl_songs(lists[k], idx)}
               for k, e in cur.items() if k in lists]
        old = load_json(ND_PL_FILE, {}) or {}
        if isinstance(old, dict) and old.get("playlists") == out and os.path.exists(ND_PL_FILE):
            return out
        write_json_atomic(HOME, os.path.basename(ND_PL_FILE), {"v": 1, "at": iso_now(), "playlists": out})
        return out


def ndpl_view(key, on, done):
    """What the page shows about a playlist's Navidrome copy."""
    e = on.get(key)
    if not e:
        return {"on": False}
    st = ((done.get("playlists") or {}) if isinstance(done.get("playlists"), dict) else {}).get(key) or {}
    v = {"on": True, "since": e.get("since"), "songs": len(e.get("songs") or [])}
    if done.get("off"):
        v["off"] = True
    elif st.get("since") != e.get("since") or not (st.get("id") or st.get("gone") or st.get("error")):
        v["waiting"] = True
    else:
        v.update({k: st.get(k) for k in ("id", "name", "count", "at", "gone", "edited", "error") if st.get(k)})
    return v

# ---------------------------------------------------------------- lineage for the Connections tree (0.6.5)

LINEAGE_DIR = os.path.join(HOME, "lineage")
WD_API = os.environ.get("ATLAS_WD_URL", "https://www.wikidata.org/w/api.php")
LIN_DAYS = 30
_lin_jobs = {}
_lin_lock = threading.Lock()
_lin_slots = threading.BoundedSemaphore(2)


def lin_path(name):
    return os.path.join(LINEAGE_DIR, name + ".json")


def lin_fresh(path, days):
    return os.path.exists(path) and time.time() - os.path.getmtime(path) < days * 86400


def lin_mb(mbid):
    """One MusicBrainz artist with its artist and URL relationships, kept 30 days."""
    path = lin_path("mb-" + mbid)
    if lin_fresh(path, LIN_DAYS):
        d = load_json(path, None)
        return None if not isinstance(d, dict) or d.get("error") else d
    url = MB_WS + "/artist/" + mbid + "?" + urllib.parse.urlencode({"inc": "artist-rels+url-rels", "fmt": "json"})
    for attempt in range(3):
        mb_gate()
        try:
            data = json.loads(http_get(url, timeout=15))
            write_json_atomic(LINEAGE_DIR, path, data)
            return data
        except urllib.error.HTTPError as e:
            if e.code == 404:
                write_json_atomic(LINEAGE_DIR, path, {"error": 404})
                return None
            time.sleep(2 + 2 * attempt)
        except (urllib.error.URLError, OSError, ValueError) as e:
            log("lineage: musicbrainz", mbid, e)
            time.sleep(2 + 2 * attempt)
    d = load_json(path, None)
    return None if not isinstance(d, dict) or d.get("error") else d


def yrs(rel):
    b, e = text(rel.get("begin"))[:4], text(rel.get("end"))[:4]
    return (b + "–" + e) if b and e and b != e else (b + "–" if b and not e and not rel.get("ended") else b or e)


def wd_get(params):
    url = WD_API + "?" + urllib.parse.urlencode(dict(params, format="json"))
    return json.loads(http_get(url, timeout=20))


def wd_entities(qids, props):
    out = {}
    qids = [q for q in dict.fromkeys(qids) if re.match(r"^Q\d+$", q)]
    for i in range(0, len(qids), 50):
        out.update(wd_get({"action": "wbgetentities", "props": props, "languages": "en", "ids": "|".join(qids[i:i + 50])}).get("entities") or {})
    return out


def wd_ids(ent, prop):
    out = []
    for c in ((ent or {}).get("claims") or {}).get(prop) or []:
        v = ((c.get("mainsnak") or {}).get("datavalue") or {}).get("value")
        if isinstance(v, dict) and v.get("id"):
            out.append(v["id"])
        elif isinstance(v, str):
            out.append(v)
    return out


def wd_people(qids, info):
    rows = []
    for q in qids:
        ent = info.get(q) or {}
        name = text(((ent.get("labels") or {}).get("en") or {}).get("value")) or text(next(iter((ent.get("labels") or {}).values()), {}).get("value"))
        if not name:
            continue
        mb = next((m.lower() for m in wd_ids(ent, "P434") if is_uuid(m)), None)
        rows.append({"name": name, "qid": q, "id": mb})
    return rows


def lineage_build(mbid):
    root = lin_mb(mbid)
    if not root:
        return {"v": 1, "mbid": mbid, "error": "MusicBrainz doesn't know this artist", "fetched": int(time.time())}
    members, bands, qid = [], [], None
    for rel in root.get("relations") or []:
        if rel.get("type") == "member of band" and isinstance(rel.get("artist"), dict):
            a = rel["artist"]
            row = {"id": text(a.get("id")).lower(), "name": text(a.get("name")), "years": yrs(rel),
                   "roles": [x for x in rel.get("attributes") or [] if x not in ("original",)][:4]}
            (members if rel.get("direction") == "backward" else bands).append(row)
        elif rel.get("type") == "wikidata" and not qid:
            m = re.search(r"/(Q\d+)$", text((rel.get("url") or {}).get("resource")))
            qid = m.group(1) if m else None
    seen = {}
    for m in members:
        seen.setdefault(m["id"], m)
    members = list(seen.values())
    off = {}
    for m in members[:10]:
        d = lin_mb(m["id"])
        for rel in (d or {}).get("relations") or []:
            a = rel.get("artist") or {}
            aid = text(a.get("id")).lower()
            if rel.get("type") != "member of band" or rel.get("direction") == "backward" or not aid or aid == mbid:
                continue
            o = off.setdefault(aid, {"id": aid, "name": text(a.get("name")), "via": [], "years": yrs(rel)})
            if m["name"] not in o["via"]:
                o["via"].append(m["name"])
    offshoots = sorted(off.values(), key=lambda o: (-len(o["via"]), o["name"].lower()))[:30]
    infl_by, infl, wd_error = [], [], None
    if qid:
        try:
            ent = wd_entities([qid], "claims").get(qid) or {}
            by_q = wd_ids(ent, "P737")[:40]
            hits = wd_get({"action": "query", "list": "search", "srsearch": "haswbstatement:P737=" + qid, "srlimit": 40, "srnamespace": 0})
            rev = [h.get("title") for h in ((hits.get("query") or {}).get("search") or []) if re.match(r"^Q\d+$", text(h.get("title")))]
            info = wd_entities(by_q + rev, "labels|claims")
            infl_by, infl = wd_people(by_q, info), wd_people(rev, info)
        except Exception as e:
            log("lineage: wikidata", qid, e)
            wd_error = "Wikidata didn't answer"
    return {"v": 1, "mbid": mbid, "name": text(root.get("name")), "kind": text(root.get("type")), "qid": qid,
            "members": members, "bands": bands, "offshoots": offshoots, "influencedBy": infl_by, "influenced": infl,
            "wdError": wd_error, "fetched": int(time.time())}


def lineage_job(mbid):
    try:
        with _lin_slots:
            res = lineage_build(mbid)
        write_json_atomic(LINEAGE_DIR, lin_path(mbid), res)
    except Exception as e:
        log("lineage failed", mbid, e)
        write_json_atomic(LINEAGE_DIR, lin_path(mbid), {"v": 1, "mbid": mbid, "error": "Couldn't look this up right now", "fetched": int(time.time()), "retry": True})
    finally:
        with _lin_lock:
            _lin_jobs.pop(mbid, None)


# ---------------------------------------------------------------- lyrics (0.6.6)

_lyr = {"sig": None, "checked": 0.0, "rows": {}, "lock": threading.Lock()}
LRC_TIME = re.compile(r"^\[(\d{1,3}):(\d{2})(?:[.:](\d{1,3}))?\]\s?")
LRC_TAG = re.compile(r"^\[[a-z]{2,8}:[^\]]*\]$", re.I)


def lyr_norm(s):
    s = unicodedata.normalize("NFKD", s.casefold())
    s = "".join(c for c in s if not unicodedata.combining(c))
    s = re.sub(r"[\u2018\u2019\u02bc`']", "", s)          # don't = dont
    return re.sub(r"\s+", " ", re.sub(r"[^\w ]+", " ", s)).strip()


def lyr_lines(text_):
    """Lyrics text -> [(seconds or None, line)], LRC timestamps and [ar:...] tags taken off."""
    out = []
    for raw in (text_ or "").replace("\r", "").split("\n"):
        line = raw.strip()
        if LRC_TAG.match(line):
            continue
        t = None
        m = LRC_TIME.match(line)
        while m:
            if t is None:
                t = int(m.group(1)) * 60 + int(m.group(2)) + (int((m.group(3) or "0").ljust(3, "0")[:3]) / 1000.0)
            line = line[m.end():]
            m = LRC_TIME.match(line)
        out.append((t, line.strip()))
    while out and not out[0][1]:
        out.pop(0)
    while out and not out[-1][1]:
        out.pop()
    return out


def lyr_rows():
    """{item id: row} for every track with lyrics. Re-read when beets' library changed, at most once a minute."""
    with _lyr["lock"]:
        now = time.time()
        if now - _lyr["checked"] < 60 and _lyr["sig"] is not None:
            return _lyr["rows"]
        _lyr["checked"] = now
        try:
            sig = tuple(os.path.getmtime(BEETS_DB + suf) if os.path.exists(BEETS_DB + suf) else 0 for suf in ("", "-wal"))
        except OSError:
            return _lyr["rows"]
        if sig == _lyr["sig"]:
            return _lyr["rows"]
        rows = {}
        try:
            con = sqlite3.connect(snapshot_db(BEETS_DB, "beets-lyrics"))
            try:
                attrs = {}
                try:
                    for eid, k, v in con.execute("select entity_id, key, value from item_attributes where key in ('lyrics_backend', 'lyrics_url')"):
                        attrs.setdefault(eid, {})[k] = v
                except sqlite3.Error:
                    pass
                for iid, title, artist, album, aid, lyr in con.execute(
                        "select id, title, artist, album, album_id, lyrics from items where lyrics is not null and lyrics != ''"):
                    lines = lyr_lines(text(lyr))
                    if not any(l for _, l in lines):
                        continue
                    norm = [lyr_norm(l) for _, l in lines]
                    joined, starts, pos = [], [], 0
                    for n in norm:
                        starts.append(pos)
                        joined.append(n)
                        pos += len(n) + 1
                    rows[iid] = {"k": "t%d" % iid, "title": text(title) or "", "artist": text(artist) or "", "albumTitle": text(album) or "",
                                 "album": "a%d" % aid if aid else None, "lines": lines, "norm": " ".join(joined), "starts": starts,
                                 "synced": any(t is not None for t, _ in lines), "source": attrs.get(iid, {}).get("lyrics_backend"),
                                 "url": attrs.get(iid, {}).get("lyrics_url")}
            finally:
                con.close()
        except (OSError, sqlite3.Error) as e:
            log("lyrics: couldn't read beets' library", e)
            return _lyr["rows"]
        _lyr["sig"], _lyr["rows"] = sig, rows
        return rows


def api_lyrics_have():
    return 200, {"have": sorted((r["k"] for r in lyr_rows().values()), key=lambda k: int(k[1:]))}


def api_lyrics_search(q):
    raw = (q.get("q") or [""])[0][:200]
    nq = lyr_norm(raw)
    if len(nq) < 3:
        return 400, {"error": "Type at least three letters."}
    words = nq.split()
    hits = []
    for r in lyr_rows().values():
        i = r["norm"].find(nq)
        exact = i >= 0
        if not exact:
            # every word somewhere in the song, nearest together
            if not all(w in r["norm"] for w in words):
                continue
            i = r["norm"].find(words[0])
        n = max(0, sum(1 for s in r["starts"] if s <= i) - 1)
        hits.append((0 if exact else 1, -r["norm"].count(nq) if exact else 0, r["artist"].casefold(), r, n))
    hits.sort(key=lambda h: h[:3])
    out = []
    for _, _, _, r, n in hits[:40]:
        line = r["lines"][n][1] if n < len(r["lines"]) else ""
        out.append({"k": r["k"], "title": r["title"], "artist": r["artist"], "album": r["album"], "albumTitle": r["albumTitle"],
                    "line": line, "prev": r["lines"][n - 1][1] if n > 0 else "", "next": r["lines"][n + 1][1] if n + 1 < len(r["lines"]) else "",
                    "synced": r["synced"]})
    return 200, {"q": raw, "results": out, "total": len(hits)}


def api_lyrics_one(key):
    m = re.match(r"^t(\d+)$", key or "")
    r = lyr_rows().get(int(m.group(1))) if m else None
    if not r:
        return 404, {"error": "No lyrics for that song yet."}
    return 200, {"k": r["k"], "title": r["title"], "artist": r["artist"], "album": r["album"], "albumTitle": r["albumTitle"], "synced": r["synced"],
                 "lines": [{"t": t, "text": l} for t, l in r["lines"]], "source": r["source"], "url": r["url"]}


def api_lineage(mbid):
    """(status, body) for GET /api/lineage/<mbid>."""
    if not is_uuid(mbid):
        return 400, {"error": "not a MusicBrainz id"}
    path = lin_path(mbid)
    d = load_json(path, None) if os.path.exists(path) else None
    days = 1 if isinstance(d, dict) and (d.get("retry") or d.get("wdError")) else LIN_DAYS
    if isinstance(d, dict) and lin_fresh(path, days):
        return 200, d
    with _lin_lock:
        if mbid not in _lin_jobs:
            if len(_lin_jobs) >= 6:
                return 429, {"error": "Busy looking up other artists; try again in a moment"}
            _lin_jobs[mbid] = time.time()
            threading.Thread(target=lineage_job, args=(mbid,), daemon=True).start()
    if isinstance(d, dict):
        return 200, dict(d, refreshing=True)
    return 202, {"pending": True}


# ---------------------------------------------------------------- deepcrate hand-off (server 0.6.4; follows downloads since 0.6.8)
#
# Atlas sends each wishlist item to deepcrate, deepcrate searches Soulseek and slskd downloads it. Then the files go
# through Doctor's check (intake) into the Inbox, and Joey imports them. dc_sync() runs every few minutes, asks
# deepcrate how each item is doing and, once deepcrate is done, follows the download through Doctor's own files.

DC_FILE = os.path.join(HOME, "deepcrate.json")
DC = {"on": False, "ok": None, "error": None, "checked": None, "link": "", "states": {}}
DC_KICK = threading.Event()
DC_DELETE = set()   # deepcrate wishlist entries to delete: the item came off Atlas's wishlist
DC_STOP = set()     # deepcrate download tasks to delete: still working on something that came off the wishlist
DC_OPEN = urllib.request.build_opener(urllib.request.ProxyHandler({}))
DC_BUSY = ("sending", "waiting", "searching", "queued", "downloading", "checking")
DC_POLL = int(os.environ.get("ATLAS_DC_POLL", "120"))
# Doctor's files that say what happened to a download after deepcrate (read-only from here).
DOCTOR_DIR = os.environ.get("ATLAS_DOCTOR_DIR", "/config/beets/library-doctor")
REVIEW_DIR = os.environ.get("ATLAS_REVIEW_DIR", "/music/review")
INBOX_TRASH_DIR = os.environ.get("ATLAS_INBOX_TRASH", os.path.join(os.path.dirname(REVIEW_DIR.rstrip("/")) or "/", ".inbox-trash"))
# slskd hands a folder to Doctor (to-beets.sh moves it into intake) only once every file in it downloaded. Anything
# refused or failed leaves the folder in slskd's complete folder, and deepcrate still calls the download completed.
SLSKD_DONE = os.environ.get("ATLAS_SLSKD_DONE", "/music/slskd/complete")
INTAKE_DIR = os.environ.get("ATLAS_INTAKE_DIR", "/music/intake")
DL_AUDIO = (".flac", ".mp3", ".m4a", ".aac", ".ogg", ".opus", ".wav", ".aif", ".aiff", ".alac", ".ape", ".wv", ".dsf")
STUCK_GRACE = 5 * 60    # after deepcrate finishes, how long slskd gets to hand a folder on before it counts as stuck
CHECK_GRACE = 30 * 60   # a finished download that Doctor hasn't checked after this long counts as lost


def dc_conf():
    d = load_json(DC_FILE, {})
    if isinstance(d, dict) and d.get("url") and d.get("user") and d.get("password"):
        return d
    return None


def dc_call(conf, method, path, body=None, timeout=20):
    import base64
    data = json.dumps(body).encode("utf-8") if body is not None else None
    auth = base64.b64encode(("%s:%s" % (conf["user"], conf["password"])).encode("utf-8")).decode()
    headers = {"Authorization": "Basic " + auth, "Accept": "application/json", "User-Agent": PLAIN_UA}
    if data is not None:
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(conf["url"].rstrip("/") + path, data=data, method=method, headers=headers)
    with DC_OPEN.open(req, timeout=timeout) as r:
        raw = r.read()
    return json.loads(raw) if raw else {}


def dc_payload(w):
    """deepcrate wants artist + title + type (album or track); an album's MusicBrainz id is a release group."""
    p = {"artist": w["artist"], "title": w["title"], "type": "album" if w["kind"] == "album" else "track"}
    if w["kind"] == "album" and is_uuid(text(w.get("mbid"))):
        p["mbid"] = w["mbid"]
    y = text(w.get("year"))
    if y.isdigit() and 0 < int(y) < 3000:
        p["year"] = int(y)
    return p


def iso_time(s):
    """An ISO time from deepcrate or wants.json ("2026-12-03T07:04:25.513Z") in Unix seconds; 0 if there isn't one."""
    s = text(s).strip()
    try:
        return calendar.timegm(time.strptime(s[:19], "%Y-%m-%dT%H:%M:%S")) if s else 0
    except ValueError:
        return 0


def dc_key(w):
    """deepcrate keeps one download task per "Artist - Title" and reuses it for any later request with that name."""
    return "%s - %s" % (w["artist"], w["title"])


def task_is_old(task, w):
    """A finished task from before this item was (last) sent to deepcrate belongs to an earlier download of the same
    name. deepcrate would tie the new request to it and never search, and the wishlist would show the old download.
    That's what a clean copy of an album deepcrate already fetched once runs into."""
    if task.get("status") not in ("completed", "failed"):
        return False
    sent = iso_time((w.get("dc") or {}).get("sent")) or iso_time(w.get("added"))
    last = max(iso_time(task.get(k)) for k in ("completedAt", "startedAt", "queuedAt"))
    return not w.get("dc") or last < sent - 60


def dc_state(entry, task):
    """Where one item stands in deepcrate, in words for the Wishlist page. A finished download goes to dc_follow()."""
    if not task:
        if entry.get("processedAt"):
            return {"state": "waiting", "label": "deepcrate is getting to it"}
        return {"state": "waiting", "label": "Waiting for deepcrate's next run (hourly)"}
    st, s = task.get("status"), {"task": task.get("id")}
    if st in ("pending", "searching"):
        return dict(s, state="searching", label="Searching Soulseek")
    if st == "deferred":
        return dict(s, state="searching", label="Nothing good found yet; deepcrate tries again later")
    if st == "pending_selection":
        return dict(s, state="choose", label="Pick a source in deepcrate")
    if st == "queued":
        return dict(s, state="queued", label="Queued in slskd")
    if st == "downloading":
        p = task.get("progress") or {}
        tot = num(p.get("bytesTotal"), float)
        pct = int(min(99, max(0, 100 * num(p.get("bytesTransferred"), float) / tot))) if tot else 0
        return dict(s, state="downloading", label="Downloading %d%%" % pct, pct=pct)
    if st == "failed":
        msg = re.sub(r"\s+", " ", text(task.get("errorMessage"))).strip()[:140]
        return dict(s, state="failed", label="Didn't download" + (": " + msg if msg else ""), retry="Try again")
    return dict(s, state="waiting", label="With deepcrate")


_trail = {"key": None, "data": None}


def inbox_trash():
    """What Joey deleted in the Inbox: whole folders, and single files out of one (Doctor's .batch.json in each batch)."""
    out = []
    try:
        names = os.listdir(INBOX_TRASH_DIR)
    except OSError:
        return out
    for n in names:
        m = load_json(os.path.join(INBOX_TRASH_DIR, n, ".batch.json"), None)
        if isinstance(m, dict) and m.get("origin") in ("inbox", "file"):
            whole = m["origin"] == "inbox"
            out.append({"at": num(m.get("created")), "folder": os.path.basename(text(m.get("from")).rstrip("/")) if whole else text(m.get("folder")),
                        "file": "" if whole else os.path.basename(text(m.get("rel")))})
    return out


def mtime(path):
    try:
        return os.path.getmtime(path)
    except OSError:
        return 0


def doctor_says():
    return [os.path.join(DOCTOR_DIR, "intake.json"), os.path.join(DOCTOR_DIR, "inbox", "history.json"),
            os.path.join(DOCTOR_DIR, "inbox", "bundles.json")]


def inbox_key(name):
    """What Doctor calls an Inbox folder (key_of in doctor/doctor_inbox.py)."""
    return hashlib.sha1(name.encode("utf-8", "surrogateescape")).hexdigest()[:12]


def doctor_trail():
    """What Doctor did with recent downloads: the folders its check passed or held (intake.json), the Inbox's
    imports (inbox/history.json) and the folders it put together from songs of one album (inbox/bundles.json). Read
    from Doctor's own files, cached until one of them changes. What was deleted in the Inbox is looked up every time."""
    paths = doctor_says()
    key = tuple(mtime(p) for p in paths)
    if _trail["key"] != key:
        intake, hist = load_json(paths[0], {}), load_json(paths[1], [])
        intake = intake if isinstance(intake, dict) else {}
        checked = [(r, True) for r in (intake.get("held") or {}).values()] + [(r, False) for r in intake.get("passed") or []]
        recs = [{"name": text(r["name"]), "artist": text(r.get("artist")), "album": text(r.get("album")),
                 "when": num(r.get("when")), "held": held, "bad": int(num(r.get("bad"), int)),
                 "total": int(num(r.get("total"), int))} for r, held in checked if isinstance(r, dict) and r.get("name")]
        imports = [{"name": text(h.get("name")), "at": num(h.get("at")), "stayed": {norm_title(t) for t in h.get("stayed") or []},
                    "albums": [(text(a.get("albumartist")), text(a.get("album")), int(num(a.get("albumId"), int)))
                               for a in h.get("albums") or [] if isinstance(a, dict)]}
                   for h in (hist if isinstance(hist, list) else []) if isinstance(h, dict) and not h.get("undone")]
        book = load_json(paths[2], {})
        bundles = [{"name": text(b["name"]), "gone": bool(b.get("gone")), "from": [(text(p.get("name")), num(p.get("at"))) for p in b.get("pieces") or [] if isinstance(p, dict)]}
                   for b in (book.get("bundles") if isinstance(book, dict) else None) or [] if isinstance(b, dict) and b.get("name")]
        _trail.update(key=key, data={"intake": recs, "imports": imports, "bundles": bundles})
    return dict(_trail["data"], trash=inbox_trash())


def audio_count(path):
    """How many audio files are in a download folder; None if there's no such folder."""
    if not os.path.isdir(path):
        return None
    return sum(1 for _, _, files in os.walk(path) for f in files
               if f.lower().endswith(DL_AUDIO) and not f.startswith("."))


DISC_DIR = re.compile(r"(cd|disc|disk)[\s_.-]*\d*", re.I)      # "CD1", "Disc 2": to-beets.sh and Doctor put such a folder under its album's


def came_as(path):
    """The names Doctor may have a download under, from the folder it had at the other end."""
    parts = [p for p in re.split(r"[\\/]", text(path)) if p]
    return {parts[-1], parts[-2]} if len(parts) > 1 and DISC_DIR.fullmatch(parts[-1].strip()) else set(parts[-1:])


def in_intake(folder):
    """Is a download folder waiting for Doctor's check? A "Disc 1" folder sits one level down, under its album."""
    if not folder or not os.path.isdir(INTAKE_DIR):
        return False
    return os.path.isdir(os.path.join(INTAKE_DIR, folder)) or any(
        os.path.isdir(os.path.join(INTAKE_DIR, d, folder)) for d in os.listdir(INTAKE_DIR) if not d.startswith("."))


def dc_follow(w, task, trail, now=None):
    """Where a download went after deepcrate finished it: Doctor's check, then the Inbox, then the library.
    Doctor's records carry the folder name and the tags' artist and album, so either can match."""
    now = now or time.time()
    since = (iso_time(task.get("startedAt")) or iso_time(task.get("queuedAt")) or iso_time(task.get("completedAt"))) - 120
    want = (fold(w["artist"]), norm_title(w["title"]))
    folder, called = re.split(r"[\\/]", text(task.get("slskdDirectory")).rstrip("\\/"))[-1], came_as(task.get("slskdDirectory"))

    def same(artist, album, name=""):
        return (fold(artist), norm_title(album)) == want or name in called

    s = {"task": task.get("id"), "finished": True, "retry": "Get another copy"}
    recs = [r for r in trail["intake"] if r["when"] >= since and same(r["artist"], r["album"], r["name"])]
    if not recs:
        waited = now - (iso_time(task.get("completedAt")) or now)
        got = audio_count(os.path.join(SLSKD_DONE, folder)) if folder else None
        if got is not None and waited > STUCK_GRACE:
            total = int(num(task.get("fileCount"), int))
            if got < total:
                return dict(s, state="partial", label="Only %d of %d files came through. slskd keeps a part-album "
                            "instead of passing it on" % (got, total), got=got, total=total)
            return dict(s, state="stuck", label="Downloaded, but slskd didn't pass it on to Doctor")
        if waited > CHECK_GRACE and not in_intake(folder):
            return dict(s, state="lost", label="No files came through. The other user most likely refused them")
        return dict(s, state="checking", label="Downloaded. Doctor is checking the files")
    passed = [r for r in recs if not r["held"]]
    if not passed:
        r = recs[0]
        return dict(s, state="held", label="Downloaded, but %d of %d files are damaged, so Doctor is holding it"
                    % (r["bad"], r["total"]))
    first, names = min(r["when"] for r in passed), {r["name"] for r in passed}
    # Songs of one album that came one by one are in one folder now. A later folder of the same name isn't this one.
    into = [b for b in trail.get("bundles") or [] if any(n in names and at >= first for n, at in b["from"])]
    here = {b["name"] for b in into if not b["gone"]} or names - {b["name"] for b in into}
    names = names | {b["name"] for b in into}
    gone = [b for b in trail.get("trash") or [] if b["at"] >= first and b["folder"] in names]
    if w["kind"] == "song" and any(b["file"] and song_file(b["file"], w["title"]) for b in gone) \
            and not any(song_file(f, w["title"]) for f in inbox_files(here)):
        return dict(s, state="dropped", sure=True, label=DROPPED)      # only this song went, out of a folder with others
    for h in trail["imports"]:
        if w["kind"] == "song" and want[1] in h["stayed"]:      # a merge left this song behind: it isn't on the release he has
            continue
        if h["at"] >= first - 60 and (h["name"] in names or any(same(a, b) for a, b, _ in h["albums"])):
            aid = next((i for a, b, i in h["albums"] if same(a, b)), None) or (h["albums"][0][2] if h["albums"] else 0)
            label = "Clean copy imported {when}" if w.get("why") == "replace" else \
                "Imported {when}. The Library lists it a few minutes later"
            return {"task": task.get("id"), "finished": True, "state": "imported", "label": label, "at": h["at"],
                    "album": "a%d" % aid if aid else None}
    here = sorted(n for n in here if os.path.isdir(os.path.join(REVIEW_DIR, n)))
    if here:
        return {"task": task.get("id"), "finished": True, "state": "inbox", "label": "In your Inbox. Import it there", "folders": here}
    return dict(s, state="dropped", sure=any(not b["file"] for b in gone), label="Downloaded, then taken out of the Inbox without importing")


def song_file(name, title):
    """Is a file this song, going by its name? "Aphex Twin - Drukqs - 15 - Kesson Dalek.flac"; not "19 - Other.flac" for "#19"."""
    name, title = norm_title(os.path.splitext(name)[0]), norm_title(title)
    return bool(title) and name.endswith(title)


def inbox_files(names):
    """The songs in these Inbox folders, by file name."""
    return [f for n in names for _, _, files in os.walk(os.path.join(REVIEW_DIR, n)) for f in files if f.lower().endswith(DL_AUDIO)]


def dc_tasks(conf):
    """deepcrate's download tasks by "Artist - Title": finished, failed and running."""
    tasks = {}
    for kind in ("completed", "failed", "active"):
        for page in range(40):      # deepcrate tells the newest first, and at most 500 at once
            items = dc_call(conf, "GET", "/api/v1/downloads/%s?limit=500&offset=%d" % (kind, page * 500)).get("items") or []
            for t in items:
                if t.get("wishlistKey") and t.get("id"):
                    tasks[t["wishlistKey"]] = t
            if len(items) < 500:
                break
    return tasks


def dc_resend(ids):
    """Forget that these items were sent, so the next pass sends them to deepcrate again."""
    with WANTS_LOCK:
        items = load_wants(strict=True)
        for w in items:
            if w.get("id") in ids:
                w.pop("dc", None)
        save_wants(items)


def dc_forget_old(conf, tasks, wants):
    """Delete the old tasks task_is_old() finds, so deepcrate searches again. deepcrate drops its wishlist entry along
    with a task, so those items are sent again. Returns the ids of the items that will be."""
    old = {w["id"]: tasks[dc_key(w)] for w in wants if dc_key(w) in tasks and task_is_old(tasks[dc_key(w)], w)}
    if not old:
        return set()
    res = dc_call(conf, "DELETE", "/api/v1/downloads", {"ids": sorted({t["id"] for t in old.values()})}) or {}
    failed = {f.get("id") for f in res.get("failures") or [] if isinstance(f, dict)}
    again = {wid for wid, t in old.items() if t["id"] not in failed}
    for wid in again:
        tasks.pop(old[wid]["wishlistKey"], None)
    if again:
        dc_resend(again)
        log("deepcrate: cleared %d old download%s of the same name so deepcrate searches again"
            % (len(again), "" if len(again) == 1 else "s"))
    return again


def dc_take_back(conf, tasks, paused):
    """Items kept from deepcrate (the switch is off, or the item is held) that it still has: stop a download still
    working on one, drop its wishlist entry, and forget it was sent, so it goes again once it is let through. A
    download that finished is left alone: it is still followed into the Inbox. Returns how many came back."""
    back, stop = {}, []
    for w in load_wants():
        d = w.get("dc") or {}
        if not d.get("id") or not kept_back(w, paused):
            continue
        t = tasks.get(dc_key(w))
        if t and task_is_old(t, w):
            t = None
        if t and t.get("status") == "completed":
            continue
        if t and t.get("status") != "failed":
            stop.append(t["id"])
            tasks.pop(dc_key(w), None)
        back[w["id"]] = d["id"]
    if stop:
        dc_call(conf, "DELETE", "/api/v1/downloads", {"ids": sorted(stop)})
    for did in back.values():
        try:
            dc_call(conf, "DELETE", "/api/v1/wishlist/" + urllib.parse.quote(did, safe=""))
        except urllib.error.HTTPError as e:
            if e.code != 404:
                raise
    if back:
        dc_resend(set(back))
        log("deepcrate: took back %d item%s it hadn't finished" % (len(back), "" if len(back) == 1 else "s"))
    return len(back)


def dc_sync():
    conf = dc_conf()
    if not conf:
        DC.update(on=False, ok=None, error=None, states={}, link="")
        return
    DC.update(on=True, link=text(conf.get("link") or conf["url"]))
    # 1. Items that came off the wishlist: stop downloads still working on them, then drop deepcrate's entries.
    if DC_STOP:
        stop = sorted(DC_STOP)
        dc_call(conf, "DELETE", "/api/v1/downloads", {"ids": stop})
        DC_STOP.difference_update(stop)
        log("deepcrate: stopped %d download%s that came off the wishlist" % (len(stop), "" if len(stop) == 1 else "s"))
    for did in list(DC_DELETE):
        try:
            dc_call(conf, "DELETE", "/api/v1/wishlist/" + urllib.parse.quote(did, safe=""))
        except urllib.error.HTTPError as e:
            if e.code != 404:
                continue
        DC_DELETE.discard(did)
    # 2. Old downloads of the same name would make deepcrate skip a new request.
    idx = have_index()
    paused = dc_paused()
    tasks = dc_tasks(conf)
    dc_take_back(conf, tasks, paused)
    dc_forget_old(conf, tasks, [w for w in load_wants() if not want_have(w, idx) and not kept_back(w, paused)])
    # 3. Send what deepcrate doesn't have yet. Nothing goes while the switch is off, and a held item never does.
    sent = {}
    for w in load_wants():
        if w.get("dc") or want_have(w, idx) or kept_back(w, paused):
            continue
        entry = (dc_call(conf, "POST", "/api/v1/wishlist", dc_payload(w)) or {}).get("entry") or {}
        if entry.get("id"):
            sent[w["id"]] = {"id": entry["id"], "sent": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}
        if len(sent) >= 25:
            break
    if sent:
        with WANTS_LOCK:
            items = load_wants(strict=True)
            for w in items:
                if w.get("id") in sent and not w.get("dc"):
                    w["dc"] = sent[w["id"]]
            save_wants(items)
        log("deepcrate: sent %d wishlist item%s" % (len(sent), "" if len(sent) == 1 else "s"))
    # 4. Where each item stands. A clean copy (why=replace) counts as got once the Inbox has imported it.
    entries = {e.get("id"): e for e in (dc_call(conf, "GET", "/api/v1/wishlist").get("entries") or [])}
    trail = doctor_trail()
    states, got, drop, back = {}, {}, {}, set()
    for w in load_wants():
        if want_have(w, idx):
            t = tasks.get(dc_key(w)) if w.get("batch") else None
            s = dc_follow(w, t, trail) if t and t.get("status") == "completed" and not task_is_old(t, w) else {}
            if s.get("state") == "inbox":       # it came another way meanwhile, and the folder of "Get all" still waits
                states[w["id"]] = s
            continue
        d = w.get("dc") or {}
        if not d.get("id"):
            if not kept_back(w, paused):
                states[w["id"]] = {"state": "sending", "label": "Waiting to go to deepcrate"}
            continue
        e, t = entries.get(d["id"]), tasks.get(dc_key(w))
        if t and task_is_old(t, w):
            t = None
        if not e and not t:
            states[w["id"]] = {"state": "gone", "label": "Not in deepcrate any more", "retry": "Send again"}
            continue
        s = dc_follow(w, t, trail) if t and t.get("status") == "completed" else dc_state(e or {}, t)
        if s.get("album") and w.get("why") == "replace":
            got[w["id"]] = {"album": s["album"], "at": int(s["at"])}
        # Deleted in the Inbox instead of imported: his to find from now on. A folder that went without Doctor's trash
        # (moved by hand, or an import that is just being written down) has to be gone at two looks in a row.
        sure = s.pop("sure", False)
        if s["state"] == "dropped" and not w.get("dropped") and (sure or (DC["states"].get(w["id"]) or {}).get("state") == "dropped"):
            drop[w["id"]] = {"task": s.get("task"), "at": int(time.time()), "mine": bool(w.get("hold"))}
        elif w.get("dropped") and s["state"] == "inbox":
            back.add(w["id"])           # restored from the trash
        states[w["id"]] = s
    if drop or back:
        with WANTS_LOCK:
            items = load_wants(strict=True)
            for w in items:
                if w.get("id") in drop and not w.get("dropped"):
                    w["dropped"], w["hold"] = drop[w["id"]], True
                elif w.get("id") in back and w.get("dropped") and not w.pop("dropped").get("mine"):
                    w.pop("hold", None)
            save_wants(items)
        if drop:
            log("deepcrate: %d download%s deleted in the Inbox: yours to find now" % (len(drop), "" if len(drop) == 1 else "s"))
    if got:
        with WANTS_LOCK:
            items = load_wants(strict=True)
            for w in items:
                if w.get("id") in got and not w.get("got"):
                    w["got"] = got[w["id"]]
            save_wants(items)
        log("deepcrate: %d clean cop%s imported" % (len(got), "y" if len(got) == 1 else "ies"))
    DC.update(ok=True, error=None, checked=time.time(), states=states)


def dc_loop():
    time.sleep(min(15, DC_POLL))
    while True:
        try:
            dc_sync()
        except Exception as e:
            if isinstance(e, urllib.error.HTTPError):
                msg = "deepcrate refused Atlas's login" if e.code == 401 else "deepcrate answered %d" % e.code
            elif isinstance(e, (urllib.error.URLError, TimeoutError)):
                msg = "no answer from deepcrate"
            else:
                msg = str(e)[:160]
            if DC.get("ok") is not False:
                log("deepcrate sync failed:", msg)
            DC.update(ok=False, error=msg, checked=time.time())
        busy = any(s.get("state") in DC_BUSY + ("inbox",) for s in DC["states"].values())    # inbox: he may import or delete it any moment
        DC_KICK.wait(DC_POLL if busy else DC_POLL * 5)
        DC_KICK.clear()


def wants_retry(body):
    """Try again: failed -> deepcrate's own retry; downloaded -> forget that download and send the item again (deepcrate
    drops its wishlist entry with the task, so a requeue would find nothing); gone from deepcrate -> send it again;
    anything else -> ask deepcrate to look again."""
    conf = dc_conf()
    if not conf:
        raise ValueError("deepcrate isn't set up")
    if DC.get("ok") is False:
        raise ValueError("deepcrate isn't answering right now (%s)" % (DC.get("error") or "no answer"))
    wid = text(body.get("id")).strip()
    w = next((x for x in load_wants() if x.get("id") == wid), None)
    if not w:
        raise ValueError("that item isn't on the wishlist")
    if kept_back(w, dc_paused()):
        raise ValueError("deepcrate is switched off on the Wishlist page" if dc_paused() else "this one is yours to find: send it to deepcrate first")
    s = DC["states"].get(wid) or {}
    d = w.get("dc") or {}
    if s.get("state") == "failed" and s.get("task"):
        dc_call(conf, "POST", "/api/v1/downloads/retry", {"ids": [s["task"]]})
        msg = "deepcrate will try %s again on its next run." % w["title"]
    elif s.get("finished") and s.get("task"):
        dc_call(conf, "DELETE", "/api/v1/downloads", {"ids": [s["task"]]})
        dc_resend({wid})
        msg = "deepcrate will look for another copy of %s." % w["title"]
    elif d.get("id") and s.get("state") != "gone":
        dc_call(conf, "POST", "/api/v1/wishlist/requeue", {"ids": [d["id"]]})
        msg = "Asked deepcrate to look for %s again." % w["title"]
    else:
        dc_resend({wid})
        msg = "Sending %s to deepcrate again." % w["title"]
    DC["states"][wid] = {"state": "waiting", "label": "Waiting for deepcrate's next run (hourly)"}
    DC_KICK.set()
    return msg


def lb_get(path, params=None):
    url = LB_API + path + ("?" + urllib.parse.urlencode(params) if params else "")
    for attempt in range(5):
        try:
            return json.loads(http_get(url, timeout=30))
        except urllib.error.HTTPError as e:
            if e.code != 429:
                raise
            time.sleep(min(60, num(e.headers.get("X-RateLimit-Reset-In"), float, 10) + 1))
    raise IOError("ListenBrainz kept asking us to slow down")


def lb_row(l):
    m = l.get("track_metadata") or {}
    ai = m.get("additional_info") or {}
    mm = m.get("mbid_mapping") or {}
    rec = text(ai.get("recording_mbid") or mm.get("recording_mbid")).lower()
    return [int(num(l.get("listened_at"), int)), text(m.get("artist_name")), text(m.get("track_name")),
            text(m.get("release_name")), rec if is_uuid(rec) else ""]


LATE_PAGES = 5                # how many pages further back late listens are looked for


def lb_pages(user, here=(), total=0, back=0):
    """The listens that aren't `here` yet, newest first as `here` is, 1,000 per request. It reads to the newest one here
    and the rest of that page: a listen can arrive after a newer one (the phone had no connection, and the PC
    played on). While ListenBrainz has more of them (`total`) than that makes, it reads up to `back` pages further.
    Each page starts one second after the last page's oldest listen, so listens sharing that second aren't lost."""
    out, seen, max_ts, pause = [], set(), None, 0.3
    had = {tuple(r[:3]) for r in here}
    for _ in range(2000):
        params = {"count": 1000}
        if max_ts:
            params["max_ts"] = max_ts
        batch = ((lb_get("user/%s/listens" % urllib.parse.quote(user, safe=""), params) or {}).get("payload") or {}).get("listens") or []
        fresh = 0
        for l in batch:
            r = lb_row(l)
            key = (r[0], r[1], r[2])
            if key in seen:
                continue
            seen.add(key)
            fresh += 1
            if key not in had:
                out.append(r)
        if not batch or not fresh:
            break
        oldest = min(num(l.get("listened_at"), int) for l in batch)
        if here and oldest <= here[0][0]:
            if not back or len(here) + len(out) >= total:
                break
            back, pause = back - 1, 1
        max_ts = oldest + 1 if max_ts != oldest + 1 else oldest
        STATUS["listens"] = {"state": "syncing", "user": user, "read": len(out), "total": total}
        time.sleep(pause)
    return out


def lb_count(user):
    return int(num(((lb_get("user/%s/listen-count" % urllib.parse.quote(user, safe="")) or {}).get("payload") or {}).get("count"), int))


def sync_listens(user):
    """Bring listens.json up to date. Late ones that are further back than a page are looked for until they can't be
    found, and then again a day later. If ListenBrainz's total no longer matches ours (an imported history, deleted
    listens) the whole history is read again, at most once a day."""
    with LISTENS_LOCK:
        st = load_json(LISTENS_FILE, {})
        if st.get("user") != user:
            st = {"user": user, "rows": [], "full": 0, "count": 0}
        count = lb_count(user)
        STATUS["listens"] = {"state": "syncing", "user": user, "read": 0, "total": count}
        rows = st["rows"]
        first = not rows
        back = LATE_PAGES if time.time() - st.get("late", 0) > 86400 else 0
        fresh = lb_pages(user, rows, count, back)
        rows = sorted(fresh + rows, key=lambda r: -r[0]) if fresh else rows
        if back and count > len(rows):
            st["late"] = time.time()
        if first:
            st["full"] = time.time()
        if abs(count - len(rows)) > max(25, count // 500) and time.time() - st.get("full", 0) > 86400:
            log("listenbrainz: %d listens there, %d here, reading the whole history" % (count, len(rows)))
            rows = lb_pages(user, total=count)
            st["full"], fresh = time.time(), rows
        st.update(rows=rows, count=count, synced=time.time(), error=None)
        try:
            was = None if fresh else os.path.getmtime(LISTENS_FILE)
        except OSError:
            was = None
        with open(LISTENS_FILE + ".tmp", "w", encoding="utf-8") as f:
            json.dump(st, f, ensure_ascii=False, separators=(",", ":"))
        if was:                   # nothing new: it keeps its time, so nobody puts the library together again for it
            os.utime(LISTENS_FILE + ".tmp", (was, was))
        os.replace(LISTENS_FILE + ".tmp", LISTENS_FILE)
        STATUS["listens"] = {"state": "idle", "user": user, "count": len(rows), "synced": st["synced"]}
        return st


def library_match(tracks, albums, artists):
    """What the stats need to know about the library: how to recognise a listen as one of its songs."""
    m = {"rec": {}, "at": {}, "t": {}, "n": len(tracks), "played": [k for k, t in tracks.items() if t["plays"]],
         "albums": {}, "nd": {}}
    for k, t in tracks.items():
        if t.get("nd"):
            m["nd"][k] = t["nd"]
        a = albums.get(t["album"]) if t["album"] else None
        aid = next((x[0] for x in t["artists"] if x[0] in artists), None) or \
            (next((x[0] for x in a["artists"] if x[0] in artists), None) if a else None)
        m["t"][k] = [t["title"], t["artist"] or (a["artist"] if a else ""), aid, t["fam"], t["album"],
                     a["cover"] if a else None]
        if t["mbrec"]:
            m["rec"][t["mbrec"]] = k
        names = {t["artist"]} | {x[1] for x in t["artists"]} | ({a["artist"]} if a else set())
        for nm in names:
            if nm:
                m["at"][fold(nm) + "|" + norm_title(t["title"])] = k
    m["rg"] = {}
    for a in albums.values():
        if a["tracks"]:
            m["albums"][a["key"]] = [a["title"], a["artist"], a["cover"], len(a["tracks"]), a["addedTs"]]
            rg = text(a["_raw"].get("mb_releasegroupid")).lower()
            if rg:
                m["rg"][rg] = a["key"]
    return m


def refresh_listens():
    """Every 30 minutes, and right after the username is saved: new listens in."""
    user = settings().get("listenbrainz")
    if not user:
        return
    try:
        sync_listens(user)
    except Exception as e:
        log("listenbrainz sync failed:", e)
        STATUS["listens"] = {"state": "error", "user": user, "error": str(e)[:200]}
        st = load_json(LISTENS_FILE, {})
        if st.get("user") == user:
            st["error"] = str(e)[:200]
            write_json_atomic(HOME, LISTENS_FILE, st)


def listens_check():
    """POST /api/listens {"action": "check"}: look for new listens now, not at the next half hour (listens1; the desktop
    app does when its History opens). (status, answer). Asked again within a minute, it only says how things stand."""
    user = settings().get("listenbrainz")
    if not user:
        return 409, {"error": "Atlas has no ListenBrainz username, so it knows no listens."}
    now = STATUS.get("listens") or {}
    if LISTENS_LOCK.locked() or not os.path.exists(LISTENS_FILE):
        if not LISTENS_LOCK.locked():
            threading.Thread(target=refresh_listens, daemon=True).start()
        return 202, {"running": True, "synced": int(now.get("synced") or 0)}
    if now.get("state") != "idle" or time.time() - (now.get("synced") or 0) > 60:
        refresh_listens()
        now = STATUS.get("listens") or {}
    if now.get("state") == "error":
        return 502, {"error": "ListenBrainz didn't answer. Try again in a minute."}
    return 200, {"running": False, "synced": int(now.get("synced") or 0)}


def listens_loop():
    time.sleep(30)
    while True:
        refresh_listens()
        time.sleep(1800)


# ---- old listens into Navidrome (ndhistory1): atlas_plays.py plans and checks, Doctor sends (doctor_plays.py)

PLAYS_DIR = os.path.join(HOME, "nd-plays")
_plays_lock = threading.Lock()


def plays_on():
    return bool(settings().get("listenbrainz")) and not settings().get("plays_off")


def plays_listens():
    """The listens of songs in the library by Navidrome's ids, when the listens kept are Joey's and there is a match."""
    st, m = load_json(LISTENS_FILE, {}), load_json(MATCH_FILE, {})
    if not st.get("rows") or st.get("user") != settings().get("listenbrainz") or not m.get("nd"):
        return None
    return atlas_plays.listens_by_song(st["rows"], m, fold, norm_title)


def plays_step():
    if STATUS.get("state") == "building" or not os.path.exists(ND_DB):
        return
    with _plays_lock:
        atlas_plays.step(PLAYS_DIR, os.path.join(DOCTOR_DIR, "nd-plays.json"), ND_DB, plays_listens, plays_on(), STATUS.get("finished") or 0, log)


def plays_loop():
    """After each build the listens Navidrome is missing go to Doctor, and once they are in Atlas reads them back."""
    while True:
        time.sleep(30)
        try:
            plays_step()
        except Exception:
            log("old plays failed\n" + traceback.format_exc())
            time.sleep(600)


def plays_switch(body):
    """POST /api/plays {"on": bool}: the switch on the History page. (status, answer)."""
    if not isinstance(body, dict) or not isinstance(body.get("on"), bool):
        return 400, {"error": "bad request"}
    on = body["on"]
    try:
        change_settings(lambda s: s.pop("plays_off", None) if on else s.__setitem__("plays_off", True))
        with _plays_lock:
            atlas_plays.switched(PLAYS_DIR, on)
    except (SettingsUnreadable, OSError) as e:
        return 503, {"error": str(e)}
    log("old plays: switched %s on the History page" % ("on" if on else "off"))
    return 200, atlas_plays.view(PLAYS_DIR, plays_on())


def copies_switch(body):
    """POST /api/copies {"on": bool}: whether Opus copies are made (atlas_copies.py). (status, answer)."""
    if not isinstance(body, dict) or not isinstance(body.get("on"), bool):
        return 400, {"error": "bad request"}
    on = body["on"]
    try:
        change_settings(lambda s: s.pop("copies_off", None) if on else s.__setitem__("copies_off", True))
    except (SettingsUnreadable, OSError) as e:
        return 503, {"error": str(e)}
    log("copies: switched %s" % ("on" if on else "off"))
    COPIES.kick()
    return 200, {"on": on}


# ---- playlists with a memory (plmemory1): atlas_memory.py looks at Navidrome's playlists and keeps the ones that change

MEMORY = atlas_memory.Memory(os.path.join(HOME, "playlist-memory.db"), ND_DB, os.path.join(DOCTOR_DIR, "moodlists.json"), log,
                             folders=lambda: folders_load()["in"])
VIDEOS = atlas_videos.Videos(HOME, VIDEO_DIR, fold, log, FFMPEG, MUSIC_ROOT)       # music videos (musicvid1)

# ---- moments (moments1): atlas_moments.py keeps the seconds in songs that got Joey, for the desktop app

MOMENTS = atlas_moments.Moments(os.path.join(HOME, "moments.json"), ND_DB, log)


# ---- talk a vibe (vibe1): atlas_vibe.py makes a playlist out of a few words

VIBE = atlas_vibe.Vibe(HOME, ND_DB, log)
WAY = atlas_way.Way(VIBE, ND_DB, log)            # from here to there (way1): the way between two songs, for the desktop app
READINGS = atlas_readings.Readings(log=log)      # how lyrics in another script sound (readings1), for the desktop app
WORDS = atlas_words.Words(ND_DB, HOME, READINGS, log=log)    # finding a song by its words, with Navidrome's ids (lyricfind1)
ENGLISH = atlas_english.English(HOME, WORDS, log=log)        # English under foreign lyrics, for the desktop app (english1)


def vibe_build(tracks, albums, artists):
    """What a build knows of the songs, for atlas_vibe, with AudioMuse's fingerprints of them."""
    def connect():
        import psycopg
        with open(PG_PASS_FILE) as f:
            return psycopg.connect(host=PG_HOST, dbname=PG_DB, user=PG_USER, password=f.read().strip(), connect_timeout=10)
    pages = {}

    def about(aid):
        if aid not in pages:
            pages[aid] = load_json(os.path.join(MB_DIR, "artist-%s.json" % aid), {}) if is_uuid(aid) else {}
        return pages[aid]
    atlas_vibe.gather(HOME, tracks, albums, artists, about, lambda: atlas_vibe.fingerprints(connect), log)


def rel_credit(rel):
    """One MusicBrainz relation to (mbid, name, role, detail) or None."""
    if rel.get("target-type") != "artist" or not rel.get("artist"):
        return None
    role = REL_ROLES.get(rel.get("type", ""))
    if not role:
        return None
    attrs = [a for a in rel.get("attributes") or [] if a not in ("additional", "guest", "solo", "co")]
    detail = ", ".join(attrs[:3])
    if role == "Producer" and "executive" in attrs:
        role, detail = "Executive producer", ""
    elif role == "Producer" and "co" in (rel.get("attributes") or []):
        role = "Co-producer"
    if role == "Vocals" and not detail:
        detail = "vocals"
    a = rel["artist"]
    return (a.get("id", ""), a.get("name", ""), role, detail)


def release_credits(data):
    """Returns (credits for every track, {recording_id: credits})."""
    release_level, per_rec = [], {}
    if not data or "media" not in data:
        return release_level, per_rec
    for rel in data.get("relations") or []:
        c = rel_credit(rel)
        if c:
            release_level.append(c)
    for medium in data.get("media") or []:
        for track in medium.get("tracks") or []:
            rec = track.get("recording") or {}
            cs = []
            for rel in rec.get("relations") or []:
                c = rel_credit(rel)
                if c:
                    cs.append(c)
                if rel.get("target-type") == "work" and rel.get("work"):
                    for wrel in rel["work"].get("relations") or []:
                        c = rel_credit(wrel)
                        if c:
                            cs.append(c)
            per_rec[rec.get("id", "")] = cs
            if track.get("id"):
                per_rec[track["id"]] = cs
    return release_level, per_rec


def read_wishlist():
    """The wishlist file's artists: each one's name, picture and top songs (rank, title, album, owned or not)."""
    artists = (load_json(WISHLIST, None) or {}).get("artists") or []
    if isinstance(artists, dict):
        artists = [dict(v, name=v.get("name") or k) for k, v in artists.items()]
    out = []
    for a in artists:
        if not isinstance(a, dict):
            continue
        songs = a.get("songs") or a.get("top") or a.get("tracks") or next(
            (v for v in a.values() if isinstance(v, list) and v and isinstance(v[0], dict) and "title" in v[0]), [])
        out.append({"name": a.get("name") or a.get("artist") or "", "pictureUrl": text(a.get("picture")),
                    "songs": [{"rank": num(s.get("rank"), int), "title": text(s.get("title")),
                               "album": text(s.get("album")), "owned": bool(s.get("owned"))}
                              for s in songs if isinstance(s, dict)]})
    return out


# ---------------------------------------------------------------- slskd: the Soulseek page (soulseek1, server 0.6.26)
#
# Joey, Dec 14: "Can I put slskd into ATLAS?", then "1." (a page built in Atlas on slskd's own API, not slskd's screen).
# The page (app/js/soulseek.js) shows slskd's downloads, searches Soulseek and asks slskd for a whole folder. Downloads
# still land in slskd's complete folder, so Doctor's check and the Inbox work as before. Atlas has a key of its own (the
# one-off slskdkey1): atlas/slskd.json, {"key": ...} plus "url" if slskd ever moves. The key never leaves the NAS:
# the browser only talks to Atlas. Atlas isn't on slskd's Docker network, so it reaches slskd's published web port on
# the NAS through its own network's gateway. slskd 0.26 lets a readwrite key read /application, transfers and
# searches, search and queue downloads; /server needs an administrator key, so Atlas doesn't ask it.

SLSKD_FILE = os.path.join(HOME, "slskd.json")
SLSKD_OPEN = urllib.request.build_opener(urllib.request.ProxyHandler({}))
SLSKD_PORT = int(os.environ.get("ATLAS_SLSKD_PORT", "5030"))
SLSKD_WHY = {"Errored": "failed", "Rejected": "refused", "Cancelled": "cancelled", "TimedOut": "timed out",
             "Aborted": "stopped"}
SLSKD_FOLDERS = 120     # search results sent to the page, best first
SLSKD_LIST = 30         # searches in the page's list, newest first
# slskd's answer to a request that came while it was busy with another (Dec 18, searches1). It can come back even
# though the search started: nine "Tweaker Poem" searches ran while the page said "The search didn't go".
SLSKD_BUSY = re.compile(r"only one concurrent operation|wait until the previous request", re.I)
SLSKD_TRIES = 3
SLSKD_SONGS = 60        # songs listed per folder


class SlskdError(Exception):
    def __init__(self, msg, code=502, nokey=False):
        Exception.__init__(self, msg)
        self.code, self.nokey = code, nokey


def slskd_conf():
    d = load_json(SLSKD_FILE, {})
    return d if isinstance(d, dict) and text(d.get("key")).strip() else None


def default_gateway(route="/proc/net/route"):
    """The NAS itself, seen from Atlas's container: slskd publishes its web port there."""
    try:
        with open(route) as f:
            for line in f.read().splitlines()[1:]:
                p = line.split()
                if len(p) > 2 and p[1] == "00000000":
                    return socket.inet_ntoa(struct.pack("<L", int(p[2], 16)))
    except (OSError, ValueError):
        pass
    return None


def slskd_url(conf):
    url = text(conf.get("url") or os.environ.get("ATLAS_SLSKD_URL")).strip().rstrip("/")
    if url:
        return url
    gw = default_gateway()
    if not gw:
        raise SlskdError("Atlas can't find the NAS from its container, so it can't reach slskd.")
    return "http://%s:%d" % (gw, SLSKD_PORT)


def slskd_says(msg):
    """slskd's own words when it refuses something, shorter where Atlas knows the case."""
    msg = " ".join(text(msg).split())
    if re.search(r"must be connected and logged in", msg):
        return "slskd isn't signed in to Soulseek right now, so it can't do that. Try again in a minute."
    return msg[:200]


def slskd_call(method, path, body=None, timeout=20):
    conf = slskd_conf()
    if not conf:
        raise SlskdError("Atlas has no key for slskd yet.", 503, nokey=True)
    data = json.dumps(body).encode("utf-8") if body is not None else None
    headers = {"X-API-Key": text(conf["key"]).strip(), "Accept": "application/json", "User-Agent": PLAIN_UA}
    if data is not None:
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(slskd_url(conf) + "/api/v0" + path, data=data, method=method, headers=headers)
    try:
        with SLSKD_OPEN.open(req, timeout=timeout) as r:
            raw = r.read()
    except urllib.error.HTTPError as e:
        if e.code in (401, 403):
            raise SlskdError("slskd refused Atlas's key.", 502, nokey=True)
        try:
            said = json.loads(e.read() or b'""')
        except (ValueError, OSError):
            said = ""
        if isinstance(said, dict):                      # ASP.NET's problem details
            said = said.get("detail") or said.get("title") or ""
        raise SlskdError(slskd_says(said) or "slskd answered %d." % e.code, 404 if e.code == 404 else 502)
    except (urllib.error.URLError, OSError):
        raise SlskdError("slskd didn't answer.")
    try:
        return json.loads(raw) if raw else None
    except ValueError:
        raise SlskdError("slskd sent something Atlas can't read.")


def slsk_dir(path):
    """A Soulseek path's folder. Peers' paths use backslashes (@@share\\Music\\Artist\\Album\\01 Song.flac)."""
    parts = re.split(r"[\\/]", text(path))
    return text(path)[:-len(parts[-1]) - 1] if len(parts) > 1 else ""


def slsk_base(path):
    return re.split(r"[\\/]", text(path).rstrip("\\/"))[-1]


def slskd_time(s):
    """slskd's times are UTC, some written without the Z."""
    return iso_time(s)


def slskd_state(s):
    """One word for slskd's transfer state ("Completed, Succeeded", "Queued, Remotely", "InProgress", ...)."""
    s = text(s)
    if "Succeeded" in s:
        return "done"
    if s.startswith("Completed"):
        return "failed"
    if "InProgress" in s or "Initializing" in s:
        return "active"
    return "queued"


def slskd_downloads(raw):
    """slskd's downloads (by user, then folder) as one row per folder, the busy ones first, then the newest."""
    out = []
    for u in raw or []:
        user = text(u.get("username"))
        for d in u.get("directories") or []:
            files = []
            for f in d.get("files") or []:
                st = slskd_state(f.get("state"))
                files.append({"id": text(f.get("id")), "name": slsk_base(f.get("filename")),
                              "size": int(f.get("size") or 0), "got": int(f.get("bytesTransferred") or 0), "state": st,
                              "why": SLSKD_WHY.get(text(f.get("state")).split(", ")[-1], "failed") if st == "failed" else "",
                              "speed": int(f.get("averageSpeed") or 0) if st == "active" else 0,
                              "place": f.get("placeInQueue") if st == "queued" else None,
                              "at": max(slskd_time(f.get(k)) for k in ("requestedAt", "enqueuedAt", "startedAt", "endedAt"))})
            if not files:
                continue
            n = Counter(x["state"] for x in files)
            state = ("active" if n["active"] else "queued" if n["queued"] else "done" if n["done"] == len(files)
                     else "partial" if n["done"] else "failed")
            size = sum(x["size"] for x in files)
            got = sum(x["size"] if x["state"] == "done" else min(x["got"], x["size"]) for x in files)
            out.append({"user": user, "dir": text(d.get("directory")), "folder": slsk_base(d.get("directory")),
                        "state": state, "count": dict(n), "size": size, "got": got,
                        "pct": round(100.0 * got / size, 1) if size else 0, "speed": sum(x["speed"] for x in files),
                        "at": max(x["at"] for x in files), "files": sorted(files, key=lambda x: x["name"].lower())})
    order = {"active": 0, "queued": 1, "partial": 2, "failed": 2, "done": 3}
    out.sort(key=lambda g: (order[g["state"]], -g["at"]))
    return out


def slskd_state_now():
    """Whether slskd is signed in, what it shares, and what it uploads."""
    a = slskd_call("GET", "/application") or {}
    srv, sh = a.get("server") or {}, a.get("shares") or {}
    up = Counter(slskd_state(f.get("state")) for u in slskd_call("GET", "/transfers/uploads") or []
                 for d in u.get("directories") or [] for f in d.get("files") or [])
    return {"ok": True, "status": {"connected": bool(srv.get("isConnected")), "loggedIn": bool(srv.get("isLoggedIn")),
                                   "state": text(srv.get("state")), "version": text((a.get("version") or {}).get("current")),
                                   "files": int(sh.get("files") or 0), "folders": int(sh.get("directories") or 0),
                                   "scanning": bool(sh.get("scanning"))},
            "uploads": {"active": up["active"], "queued": up["queued"]}}


def slskd_view():
    """GET api/slskd: slskd's state and every download."""
    return dict(slskd_state_now(), downloads=slskd_downloads(slskd_call("GET", "/transfers/downloads")))


LOSSLESS = {"flac", "wav", "aif", "aiff", "alac", "ape", "wv", "dsf"}


def slsk_quality(songs):
    """What a folder's songs are, as a label ("FLAC 24/96", "MP3 320") and a rank for sorting (higher is better)."""
    exts = Counter(s["ext"] for s in songs)
    if not exts:
        return "", 0
    ext = exts.most_common(1)[0][0]
    if ext in LOSSLESS:
        depth = Counter(s["depth"] for s in songs if s["depth"]).most_common(1)
        rate = Counter(s["rate"] for s in songs if s["rate"]).most_common(1)
        d, r = (depth[0][0] if depth else 0), (rate[0][0] if rate else 0)
        label = ext.upper() + (" %d/%g" % (d, r / 1000.0) if d and r else "")
        return label, 5 if d > 16 or r > 48000 else 4
    rates = sorted(s["kbps"] for s in songs if s["kbps"])
    k = rates[len(rates) // 2] if rates else 0
    label = ext.upper() + (" %s%d" % ("~" if any(s["vbr"] for s in songs) else "", k) if k else "")
    return label, 3 if k >= 310 else 2.5 if k >= 240 else 2 if k >= 190 else 1


def slsk_numbers(songs):
    """A folder's numbers for sorting (Joey, Dec 19: "sort via bitrate/sample size", slskmerge1): the usual bit depth
    and sample rate, and the bitrate. A lossless file seldom says its bitrate, so that comes from its size and length."""
    common = lambda xs: Counter(x for x in xs if x).most_common(1)[0][0] if any(xs) else 0
    rates = sorted(s["kbps"] or (round(s["size"] * 8 / s["length"] / 1000) if s["length"] else 0) for s in songs)
    rates = [k for k in rates if k]
    return {"depth": common([s["depth"] for s in songs]), "rate": common([s["rate"] for s in songs]),
            "kbps": rates[len(rates) // 2] if rates else 0}


def slskd_folders(responses):
    """A search's answers as folders you can ask for: one per user and folder that holds songs, best first (a free
    upload slot, then the better format, then the shorter queue and the faster upload)."""
    out = []
    for r in responses or []:
        by_dir = defaultdict(list)
        for f in r.get("files") or []:
            by_dir[slsk_dir(f.get("filename"))].append(f)
        for dirname, files in by_dir.items():
            songs = []
            for f in files:
                name = slsk_base(f.get("filename"))
                ext = (text(f.get("extension")) or os.path.splitext(name)[1]).lower().lstrip(".")
                if "." + ext not in DL_AUDIO:
                    continue
                songs.append({"name": name, "size": int(f.get("size") or 0), "length": int(f.get("length") or 0),
                              "ext": ext, "depth": int(f.get("bitDepth") or 0), "rate": int(f.get("sampleRate") or 0),
                              "kbps": int(f.get("bitRate") or 0), "vbr": bool(f.get("isVariableBitRate"))})
            if not songs:
                continue
            label, rank = slsk_quality(songs)
            nums = slsk_numbers(songs)
            parts = [p for p in re.split(r"[\\/]", dirname) if p]
            out.append({"user": text(r.get("username")), "dir": dirname, "folder": parts[-1] if parts else dirname,
                        "parent": parts[-2] if len(parts) > 1 else "", "songs": len(songs), "files": len(files),
                        "size": sum(int(f.get("size") or 0) for f in files), "length": sum(s["length"] for s in songs),
                        "quality": label, "rank": rank, "free": bool(r.get("hasFreeUploadSlot")),
                        "queue": int(r.get("queueLength") or 0), "speed": int(r.get("uploadSpeed") or 0), **nums,
                        "list": [{"name": s["name"], "size": s["size"], "length": s["length"]}
                                 for s in sorted(songs, key=lambda s: s["name"].lower())[:SLSKD_SONGS]]})
    out.sort(key=lambda x: (not x["free"], -x["rank"], x["queue"], -x["speed"], -x["songs"]))
    return out[:SLSKD_FOLDERS]


def slskd_has_search(sid):
    try:
        return bool(slskd_call("GET", "/searches/" + sid))
    except SlskdError:
        return False


def slskd_search_start(q, wait=2.0):
    """Start a search with Atlas's own id. slskd can answer "only one concurrent operation" while it's busy with
    another request, and still have started the search: then the page follows it as if nothing went wrong. If it
    really didn't start, ask again a few times, a little later each time."""
    q = " ".join(text(q).split())[:200]
    if len(q.replace(" ", "")) < 3:
        raise SlskdError("Type at least three letters to search.", 400)
    with _slsk_start:
        same = slskd_running_like(q)
        if same:
            return {"ok": True, "id": same, "q": q, "again": True}
        return slskd_search_post(q, wait)


_slsk_start = threading.Lock()
SLSKD_SAME = 120        # seconds: the same words asked again while that search still runs follow it instead


def slskd_running_like(q):
    """The id of a search for the same words that slskd is still running and started in the last two minutes (Joey,
    Dec 19: "Searches keep duplicating when only pasted once"; dupsearch1). None if there's none or slskd won't say."""
    key, now = q.casefold(), time.time()
    try:
        for s in slskd_call("GET", "/searches") or []:
            if (isinstance(s, dict) and is_uuid(s.get("id")) and not s.get("isComplete")
                    and " ".join(text(s.get("searchText")).split()).casefold() == key
                    and now - slskd_time(s.get("startedAt")) < SLSKD_SAME):
                return text(s.get("id"))
    except SlskdError:
        pass
    return None


def slskd_search_post(q, wait):
    sid = str(uuid.uuid4())
    for n in range(SLSKD_TRIES):
        try:
            slskd_call("POST", "/searches", {"id": sid, "searchText": q})
            return {"ok": True, "id": sid, "q": q}
        except SlskdError as e:
            if n and slskd_has_search(sid):         # an earlier try got through after all
                return {"ok": True, "id": sid, "q": q}
            if not SLSKD_BUSY.search(str(e)):
                raise
        time.sleep(wait * 0.5)
        if slskd_has_search(sid):
            return {"ok": True, "id": sid, "q": q}
        if n < SLSKD_TRIES - 1:
            time.sleep(wait * (n + 1))
    raise SlskdError("slskd is busy with other searches and didn't take this one. Try again in a moment: "
                     "the searches it's running are listed below.", 503)


def slskd_searches():
    """GET api/slskd/searches: slskd's searches, newest first, the ones still running marked (Joey, Dec 18: "show
    current searches, not just the latest one pushed")."""
    rows = []
    for s in slskd_call("GET", "/searches") or []:
        if not isinstance(s, dict) or not is_uuid(s.get("id")):
            continue
        rows.append({"id": text(s.get("id")), "q": text(s.get("searchText")), "state": text(s.get("state")),
                     "done": bool(s.get("isComplete")), "people": int(s.get("responseCount") or 0),
                     "files": int(s.get("fileCount") or 0), "locked": int(s.get("lockedFileCount") or 0),
                     "started": slskd_time(s.get("startedAt")), "ended": slskd_time(s.get("endedAt"))})
    rows.sort(key=lambda r: (r["done"], -r["started"]))
    return {"ok": True, "running": sum(1 for r in rows if not r["done"]), "total": len(rows), "searches": rows[:SLSKD_LIST]}


def slskd_search(sid):
    """GET api/slskd/search/<id>: how a search is going and what it found so far, as folders."""
    if not is_uuid(sid):
        raise SlskdError("There's no search with that name.", 404)
    s = slskd_call("GET", "/searches/" + sid) or {}
    responses = slskd_call("GET", "/searches/%s/responses" % sid) or []
    return {"ok": True, "id": sid, "q": text(s.get("searchText")), "done": bool(s.get("isComplete")),
            "state": text(s.get("state")), "people": len(responses), "results": slskd_folders(responses)}


def slskd_folder_files(user, dirname):
    """slskd's own records of one download folder (full remote names, ids and states)."""
    for u in slskd_call("GET", "/transfers/downloads") or []:
        if text(u.get("username")) == user:
            for d in u.get("directories") or []:
                if text(d.get("directory")) == dirname:
                    return d.get("files") or []
    return []


def slskd_queue(user, files, sid=None):
    body = {"username": user, "files": [{"filename": text(f.get("filename")), "size": int(f.get("size") or 0)} for f in files]}
    if sid:
        body["searchId"] = sid
    res = slskd_call("POST", "/transfers/downloads/batches", body, timeout=60) or {}
    failed = [x for x in res.get("failures") or [] if isinstance(x, dict)]
    if len(failed) >= len(files):
        raise SlskdError(slskd_says(failed[0].get("message") if failed else "") or "slskd couldn't queue any of it.")
    return len(files) - len(failed)


def slskd_retry(method, path, body=None, tries=3):
    """One call that slskd may refuse as busy with another (SLSKD_BUSY): asked again a moment later."""
    for n in range(tries):
        try:
            return slskd_call(method, path, body)
        except SlskdError as e:
            if not SLSKD_BUSY.search(str(e)) or n == tries - 1:
                raise
            time.sleep(0.4 * (n + 1))


def slskd_clear_searches(only=None):
    """Stop and forget slskd's searches (Joey, Dec 19: "give an option to clear all searches", slskmerge1), or the
    one search `only`. A search is only slskd's record of who answered; no file is touched."""
    rows = [s for s in slskd_call("GET", "/searches") or [] if isinstance(s, dict) and is_uuid(s.get("id"))]
    if only:
        rows = [s for s in rows if s["id"] == only]
        if not rows:
            raise SlskdError("That search isn't there any more.", 404)
    gone = 0
    for s in rows:
        sid = urllib.parse.quote(text(s["id"]), safe="")
        try:
            if not s.get("isComplete"):
                slskd_retry("PUT", "/searches/" + sid)
            slskd_retry("DELETE", "/searches/" + sid)
            gone += 1
        except SlskdError as e:
            if e.code != 404:
                log("slskd: couldn't clear a search -", e)
    if only:
        return {"ok": True, "cleared": gone, "msg": "Cleared that search."}
    return {"ok": True, "cleared": gone, "msg": ("Cleared %d search%s." % (gone, "" if gone == 1 else "es")) if gone
            else "No searches to clear."}


def slskd_browse_files(user, dirname):
    """Everything in one folder of someone's share, asked from them now (slskd's "Search for Additional Files in This
    Directory"): a search only shows the files whose names matched, a folder holds the whole album."""
    res = slskd_call("POST", "/users/%s/directory" % urllib.parse.quote(user, safe=""), {"directory": dirname}, timeout=40)
    d = (res or [None])[0] if isinstance(res, list) else res
    if not isinstance(d, dict):
        raise SlskdError("%s didn't send the folder." % user, 404)
    out = []
    for f in d.get("files") or []:
        name = slsk_base(f.get("filename"))
        if name:
            out.append(dict(f, filename=dirname + "\\" + name))
    return out


def slskd_browse(user, dirname):
    """POST api/slskd {"action": "browse"}: the folder's files as the page lists them, songs first."""
    files = slskd_browse_files(user, dirname)
    songs, other = [], []
    for f in files:
        name = slsk_base(f.get("filename"))
        ext = (text(f.get("extension")) or os.path.splitext(name)[1]).lower().lstrip(".")
        row = {"name": name, "size": int(f.get("size") or 0), "length": int(f.get("length") or 0)}
        (songs if "." + ext in DL_AUDIO else other).append(row)
    songs.sort(key=lambda x: x["name"].lower())
    other.sort(key=lambda x: x["name"].lower())
    return {"ok": True, "user": user, "dir": dirname, "songs": len(songs), "files": len(files),
            "size": sum(x["size"] for x in songs + other), "list": songs[:200], "other": other[:60]}


SLSKD_RANGES = {"24h": (86400, 24), "7d": (7 * 86400, 28), "30d": (30 * 86400, 30), "90d": (90 * 86400, 45),
                "180d": (180 * 86400, 60), "1y": (365 * 86400, 52), "all": (None, 60)}


def slskd_iso(t):
    return time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime(t))


def slskd_stats(rng="30d", now=None):
    """GET api/slskd/stats?range=: slskd's own transfer history (its History page: what came down, what went up, the
    share ratio, how many people, and a chart), plus whether it's signed in and what it shares (slskmerge1)."""
    rng = rng if rng in SLSKD_RANGES else "30d"
    now = int(now or time.time())
    span, buckets = SLSKD_RANGES[rng]
    start = now - span if span else None
    if not span:            # all of it: from the first day slskd kept, found on a coarse pass
        rough = slskd_call("GET", "/telemetry/reports/transfers/histogram?start=%s&end=%s&buckets=120" % (
            slskd_iso(now - 10 * 365 * 86400), slskd_iso(now))) or {}
        used = [slskd_time(k) for k, v in rough.items() if v]
        start = min(used) if used else now - 30 * 86400
    q = "start=%s&end=%s" % (slskd_iso(start), slskd_iso(now))
    summ = slskd_call("GET", "/telemetry/reports/transfers/summary?" + q) or {}
    hist = slskd_call("GET", "/telemetry/reports/transfers/histogram?%s&buckets=%d" % (q, buckets)) or {}
    # slskd's History adds up every transfer, whatever became of it (finished, refused, cancelled, failed), and so
    # does Atlas, so the numbers match slskd's page; "ok" is the part that finished
    ok = lambda d, way: ((d or {}).get(way) or {}).get("Succeeded") or {}
    def every(d, way, k):
        return sum(int((x or {}).get(k) or 0) for x in (((d or {}).get(way) or {}).values()))
    down, up = ok(summ, "Download"), ok(summ, "Upload")
    rows = []
    for k in sorted(hist, key=slskd_time):
        h = hist[k]
        rows.append({"t": slskd_time(k), "down": every(h, "Download", "totalBytes"), "up": every(h, "Upload", "totalBytes"),
                     "downN": every(h, "Download", "count"), "upN": every(h, "Upload", "count")})
    db_, ub = every(summ, "Download", "totalBytes"), every(summ, "Upload", "totalBytes")
    side = lambda way, s: {"bytes": every(summ, way, "totalBytes"), "files": every(summ, way, "count"),
                           "okBytes": int(s.get("totalBytes") or 0), "okFiles": int(s.get("count") or 0)}
    return {**slskd_state_now(), "range": rng, "start": start, "end": now, "every": (now - start) // max(1, len(rows) or buckets),
            "down": side("Download", down), "up": side("Upload", up),
            "ratio": round(ub / db_, 2) if db_ else None,
            # slskd's own count: the people you uploaded to plus the people you downloaded from
            "peers": int(up.get("distinctUsers") or 0) + int(down.get("distinctUsers") or 0),
            "buckets": rows}


def slskd_action(body):
    """POST api/slskd: search, get (a whole folder from a search), cancel, retry, forget (one folder off the list)
    and clear (every finished download off the list). Nothing here deletes a file."""
    action = text(body.get("action")).strip().lower()
    user, dirname = text(body.get("user")), text(body.get("dir"))
    if action == "search":
        return slskd_search_start(body.get("q"))
    if action == "clear-searches":
        return slskd_clear_searches()
    if action == "forget-search":
        if not is_uuid(body.get("id")):
            raise SlskdError("There's no search with that name.", 404)
        return slskd_clear_searches(text(body.get("id")))
    if action == "clear":
        slskd_call("DELETE", "/transfers/downloads/all/completed")
        return {"ok": True, "msg": "Cleared the finished downloads from the list. Their files stay where they are."}
    if action not in ("get", "browse", "cancel", "retry", "forget"):
        raise SlskdError("action must be search, get, browse, cancel, retry, forget, clear, clear-searches or forget-search", 400)
    if not user or not dirname or len(user) > 200 or len(dirname) > 2000:
        raise SlskdError("Say whose folder.", 400)
    name = slsk_base(dirname)
    one = lambda f, remove: slskd_cancel(user, f, remove)
    if action == "browse":
        return slskd_browse(user, dirname)
    if action == "get":
        sid = text(body.get("search"))
        if not is_uuid(sid):
            raise SlskdError("That search isn't there any more. Search again.", 404)
        r = next((x for x in slskd_call("GET", "/searches/%s/responses" % sid) or [] if text(x.get("username")) == user), None)
        files = [f for f in (r or {}).get("files") or [] if slsk_dir(f.get("filename")) == dirname]
        note = ""
        if body.get("whole"):       # the rest of the album too: everything in the folder, asked from them now
            try:
                whole = slskd_browse_files(user, dirname)
                extra = len(whole) - len(files)
                if whole:
                    files = whole
                    note = " (%d more than the search showed)" % extra if extra > 0 else ""
            except SlskdError as e:
                if not files:
                    raise
                note = " (only what the search showed: %s)" % str(e).rstrip(".")
        if not files:
            raise SlskdError("That folder isn't in the search's results any more. Search again.", 404)
        n = slskd_queue(user, files, sid)
        return {"ok": True, "queued": n, "msg": "Asked for %s: %d file%s%s." % (name, n, "" if n == 1 else "s", note)}
    files = slskd_folder_files(user, dirname)
    if not files:
        raise SlskdError("That folder isn't in slskd's downloads any more.", 404)
    if action == "cancel":
        live = [f for f in files if slskd_state(f.get("state")) in ("active", "queued")]
        for f in live:
            one(f, False)
        return {"ok": True, "msg": ("Stopped %s." if live else "Nothing left to stop in %s.") % name}
    if action == "forget":
        for f in files:
            if text(f.get("state")).startswith("Completed"):
                one(f, True)
        return {"ok": True, "msg": "Took %s off the list. Its files stay where they are." % name}
    failed = [f for f in files if slskd_state(f.get("state")) == "failed"]
    if not failed:
        return {"ok": True, "msg": "Nothing in %s failed." % name}
    for f in failed:          # slskd keeps one record per file: the old one goes, then the file is asked for again
        one(f, True)
    n = slskd_queue(user, failed)
    return {"ok": True, "msg": "Asked again for %d file%s of %s." % (n, "" if n == 1 else "s", name)}


def slskd_cancel(user, f, remove=False):
    slskd_call("DELETE", "/transfers/downloads/%s/%s?remove=%s" % (urllib.parse.quote(user, safe=""), urllib.parse.quote(text(f.get("id")), safe=""),
                                                                 "true" if remove else "false"))


REPAIR_TYPES = {".flac": "audio/flac", ".mp3": "audio/mpeg", ".m4a": "audio/mp4", ".ogg": "audio/ogg", ".opus": "audio/ogg"}
CONNECT = atlas_connect.Connect()
MIX = atlas_mix.Mixes(HOME, CONNECT.mix_is, log)
BACKUP = atlas_backup.Backup(HOME, DOCTOR_DIR, BEETS_DB, ND_DB, MUSIC_ROOT, VIDEO_DIR, log)
COPIES = atlas_copies.Copies(HOME, ND_DB, MUSIC_ROOT, FFMPEG, lambda: not settings().get("copies_off"), log)
REPAIR = atlas_repair.Repair(HOME, DOCTOR_DIR, BEETS_DB, MUSIC_ROOT, {
    "call": slskd_call, "start": slskd_search_start, "queue": slskd_queue, "files": slskd_folder_files, "cancel": slskd_cancel, "state": slskd_state,
    "why": SLSKD_WHY, "base": slsk_base, "folder": slsk_dir, "quality": slsk_quality, "error": SlskdError}, log=log)


# ---------------------------------------------------------------- images

def thumb(src_path, key, cache, size=720):
    """Cached WebP thumbnail plus an accent colour. Returns (file name, accent) or (None, None)."""
    try:
        from PIL import Image
    except ImportError:
        return None, None
    if not src_path or not os.path.exists(src_path):
        return None, None
    os.makedirs(COVER_DIR, exist_ok=True)
    name = "%s-%d.webp" % (key, size)
    dst = os.path.join(COVER_DIR, name)
    mtime = int(os.path.getmtime(src_path))
    ck = "img:" + key
    if os.path.exists(dst) and cache.get(ck, {}).get("m") == mtime and cache[ck].get("n") == name:
        return name, cache[ck].get("a")
    try:
        with Image.open(src_path) as im:
            im = im.convert("RGB")
            im.thumbnail((size, size), Image.LANCZOS)
            im.save(dst, "WEBP", quality=88, method=5)
            accent = accent_of(im)
    except Exception as e:
        log("cover failed", src_path, e)
        return None, None
    old = cache.get(ck, {}).get("n") or key + ".webp"
    if old != name:
        STALE.add(old)
    cache[ck] = {"m": mtime, "a": accent, "n": name}
    return name, accent


def accent_of(im):
    import colorsys
    small = im.resize((48, 48))
    q = small.quantize(colors=8)
    pal = q.getpalette()
    best, best_score = None, -1
    total = 48 * 48
    for count, idx in q.getcolors():
        r, g, b = pal[idx * 3:idx * 3 + 3]
        h, l, s = colorsys.rgb_to_hls(r / 255, g / 255, b / 255)
        if l < 0.12 or l > 0.92:
            continue
        score = (count / total) ** 0.5 * (0.25 + s) * (1 - abs(l - 0.55))
        if score > best_score:
            best, best_score = (h, l, s), score
    if not best:
        return "#4C9BE0"
    h, l, s = best
    l = min(max(l, 0.58), 0.72)
    s = min(max(s, 0.35), 0.8)
    r, g, b = colorsys.hls_to_rgb(h, l, s)
    return "#%02X%02X%02X" % (int(r * 255), int(g * 255), int(b * 255))


def remote_thumb(url, cache, size=200):
    if not url or not url.startswith("https://"):
        return None
    key = hid("dz", url + "#%d" % size)
    name = key + ".webp"
    STALE.add(hid("dz", url) + ".webp")
    dst = os.path.join(COVER_DIR, name)
    if os.path.exists(dst):
        return name
    if cache.get("fail:" + key, 0) > time.time() - 7 * 86400:
        return None
    try:
        from PIL import Image
        import io
        data = http_get(url, timeout=15)
        os.makedirs(COVER_DIR, exist_ok=True)
        with Image.open(io.BytesIO(data)) as im:
            im = im.convert("RGB")
            im.thumbnail((size, size), Image.LANCZOS)
            im.save(dst + ".tmp", "WEBP", quality=86)       # half a picture would stay for good
        os.replace(dst + ".tmp", dst)
        return name
    except Exception as e:
        log("image download failed", url[:80], e)
        cache["fail:" + key] = time.time()
        return None


def find_cover(album, first_item_path):
    """The album's still cover. cover.webp is the animated Apple Music cover, whose first frame is soft,
    so it only counts when there's nothing else."""
    ap = abs_path(album.get("artpath"))
    if ap and os.path.exists(ap) and not ap.lower().endswith(".webp"):
        return ap
    if first_item_path:
        d = os.path.dirname(abs_path(first_item_path))
        for n in ("cover.jpg", "cover.jpeg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "front.png", "cover.webp"):
            p = os.path.join(d, n)
            if os.path.exists(p):
                return p
    return ap if ap and os.path.exists(ap) else ""


def live_cover(first_item_path):
    """The album folder's animated cover (cover.webp, made by scripts/animated_cover.py), or "" when it has none.
    A still cover.webp doesn't count: only a WebP whose header says it is animated."""
    if not first_item_path:
        return ""
    p = os.path.join(os.path.dirname(abs_path(first_item_path)), "cover.webp")
    try:
        with open(p, "rb") as f:
            head = f.read(21)
    except OSError:
        return ""
    return p if len(head) == 21 and head[:4] == b"RIFF" and head[8:16] == b"WEBPVP8X" and head[20] & 0x02 else ""


_live = {"at": None, "map": {}}


def live_covers():
    """{album key: path} from the last build, read again when the file changes."""
    try:
        at = os.path.getmtime(LIVE_FILE)
    except OSError:
        return {}
    if _live["at"] != at:
        got = load_json(LIVE_FILE, {})
        _live.update(at=at, map=got if isinstance(got, dict) else {})
    return _live["map"]


# A small copy is tried at each of these in turn until it fits in LIVE_SMALL_MAX: px, quality, keep every nth frame.
# Most covers fit at the first; grainy ones (40 KB a frame at 400 px) go down a few. The last is kept whatever its size.
LIVE_SMALL = [(400, 60, 1), (400, 45, 1), (320, 45, 1), (320, 40, 2), (256, 35, 2), (256, 30, 3)]
LIVE_SMALL_MAX = 2 * 1024 * 1024
LIVE_SMALL_V = 2      # in the file's name: raise it when the recipe changes, and the copies are made again


def live_small_path(key):
    return os.path.join(LIVE_DIR, "%s.v%d.webp" % (key, LIVE_SMALL_V))


def live_small(src, dst, ladder=LIVE_SMALL, most=LIVE_SMALL_MAX, fps=12.5, frames_most=300):
    """A small copy of an animated cover, for wherever a cover is drawn small: 400 px and at most 12 frames a second,
    1 to 2 MB where the cover itself is 15. It gets the cover's own mtime, which is how make_live_small knows it is
    current."""
    from PIL import Image
    with Image.open(src) as im:
        n = getattr(im, "n_frames", 1)
        im.seek(0)
        im.load()
        d0 = im.info.get("duration") or 42
        step = max(1, round(1000 / fps / d0), -(-n // frames_most))
        frames, durs, acc = [], [], 0
        for i in range(n):
            im.seek(i)
            im.load()
            acc += im.info.get("duration") or d0
            if i % step == step - 1 or i == n - 1:
                f = im.convert("RGB")
                f.thumbnail((ladder[0][0],) * 2, Image.BILINEAR, reducing_gap=2.0)
                frames.append(f)
                durs.append(acc)
                acc = 0
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    for size, quality, nth in ladder:
        fs = frames[::nth]
        if size < fs[0].width:
            fs = [f.resize((size, max(1, round(size * f.height / f.width))), Image.BILINEAR) for f in fs]
        fs[0].save(dst + ".tmp", "WEBP", save_all=True, append_images=fs[1:], loop=0, quality=quality, method=4,
                   duration=[sum(durs[i:i + nth]) for i in range(0, len(durs), nth)])
        if os.path.getsize(dst + ".tmp") <= most:
            break
    m = os.path.getmtime(src)
    os.utime(dst + ".tmp", (m, m))
    os.replace(dst + ".tmp", dst)


# A video made of a cover is tried at each of these in turn until it fits in LIVE_VIDEO_MAX: px, and x264's quality
# (lower is better). No cover is made larger than it is.
LIVE_VIDEO = [(1080, 18), (1080, 21), (1080, 24), (800, 24), (800, 28), (640, 30)]
LIVE_VIDEO_MAX = 24 * 1024 * 1024
LIVE_VIDEO_V = 1      # as LIVE_SMALL_V


def live_video_path(key):
    return os.path.join(LIVE_DIR, "%s.v%d.mp4" % (key, LIVE_VIDEO_V))


def live_video(src, dst, artist="", title=""):
    """The video of an album's animated cover, at the best quality there is (Joey, Dec 22, 2026: "I want highest quality
    album covers"). A WebP is decoded one picture at a time by the processor and can't be held still; a video plays on
    the graphics chip and stops where it is.

    Apple's own, up to 2160 px, when Apple has one with the same picture (75 of 78 did). Else one made of the cover here.
    It gets the cover's own mtime, as the small copy does."""
    from PIL import Image
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    with Image.open(src) as im:
        n, mine = getattr(im, "n_frames", 1), []
        for i in range(n):
            im.seek(i)
            if i % max(1, n // 8) == 0:
                mine.append(atlas_looks.tiny(im))
    held = atlas_looks.cover_video(_small["apple"], artist, title, mine) if artist and title else None
    if held:
        with open(dst + ".tmp", "wb") as f:
            f.write(held)
    else:
        video_of(src, dst + ".tmp")
    m = os.path.getmtime(src)
    os.utime(dst + ".tmp", (m, m))
    os.replace(dst + ".tmp", dst)


def video_of(src, to, ladder=LIVE_VIDEO, most=LIVE_VIDEO_MAX):
    """Makes a video of an animated cover, with all of its pictures and as sharp as it is. ffmpeg doesn't read animated
    WebPs, so Pillow hands it the pictures."""
    from PIL import Image
    with Image.open(src) as im:
        ms, n = 0, getattr(im, "n_frames", 1)
        for i in range(n):
            im.seek(i)
            im.load()
            ms += im.info.get("duration") or 42
        done = None
        for size, quality in ladder:
            if done == (min(size, im.width), quality):
                continue
            done = (min(size, im.width), quality)
            cmd = ["nice", "-n", "15", FFMPEG, "-nostdin", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24",
                   "-s", "%dx%d" % im.size, "-r", "%.5f" % (n * 1000 / ms), "-i", "-", "-an", "-vf",
                   "scale=%d:-2:flags=lanczos:out_color_matrix=bt709:out_range=tv,format=yuv420p" % (done[0] // 2 * 2),
                   "-c:v", "libx264", "-preset", "slow", "-crf", str(quality), "-threads", "4", "-colorspace", "bt709",
                   "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart", "-f", "mp4", to]
            run = subprocess.Popen(cmd, stdin=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                for i in range(n):
                    im.seek(i)
                    run.stdin.write(im.convert("RGB").tobytes())
            except BrokenPipeError:
                pass                       # ffmpeg stopped: it says why
            why = run.communicate()[1]
            if run.returncode:
                raise RuntimeError("ffmpeg: " + why.decode("utf-8", "replace").strip()[-200:])
            if os.path.getsize(to) <= most:
                break


# The same video small, tried at each of these until it fits in LIVE_CLIP_MAX: px, and x264's quality.
LIVE_CLIP = [(600, 21), (600, 25), (480, 27)]
LIVE_CLIP_MAX = 4 * 1024 * 1024
LIVE_CLIP_V = 1       # as LIVE_SMALL_V


def live_clip_path(key):
    return os.path.join(LIVE_DIR, "%s.s%d.mp4" % (key, LIVE_CLIP_V))


def live_clip(src, dst, ladder=LIVE_CLIP, most=LIVE_CLIP_MAX):
    """An album's video (live_video) small, for wherever the player app draws the cover small: 600 px, 1 to 3 MB where
    the video itself is 50 (listens1; Joey, Dec 23, 2026: "animated covers are not playing everywhere, which is the
    expectation"). With all of its pictures. `src` is the cover, for its time."""
    video = live_video_path(os.path.basename(dst).rsplit(".", 2)[0])
    for size, quality in ladder:
        run = subprocess.run(["nice", "-n", "15", FFMPEG, "-nostdin", "-y", "-loglevel", "error", "-i", video, "-an", "-vf",
                              "scale='min(%d,iw)':-2:flags=lanczos,format=yuv420p" % size, "-c:v", "libx264", "-preset", "slow", "-crf",
                              str(quality), "-threads", "4", "-movflags", "+faststart", "-f", "mp4", dst + ".tmp"], stderr=subprocess.PIPE)
        if run.returncode:
            raise RuntimeError("ffmpeg: " + run.stderr.decode("utf-8", "replace").strip()[-200:])
        if os.path.getsize(dst + ".tmp") <= most:
            break
    m = os.path.getmtime(src)
    os.utime(dst + ".tmp", (m, m))
    os.replace(dst + ".tmp", dst)


_small = {"lock": threading.Lock(), "again": False, "bad": {}, "apple": atlas_looks.Apple()}


def make_live_small():
    """Makes the small copies that are missing or older than their cover, one at a time, then the videos, then those
    small, and removes those whose album no longer has one. Runs in the background when Atlas starts and after each
    build (about 5 s an album for the copy, 15 s for the video and 5 s for that one small, once)."""
    _small["again"] = True
    if not _small["lock"].acquire(blocking=False):
        return
    try:
        while _small["again"]:
            _small["again"] = False
            covers = {k: p for k, p in live_covers().items() if re.fullmatch(r"[A-Za-z0-9_-]{1,64}", k)}
            videos = os.access(FFMPEG, os.X_OK)
            names = {r[0]: (r[2] or "", r[1] or "") for r in load_json(LIB_FILE, {}).get("albums") or []}
            steps = [("small copies", live_small_path, live_small)]
            if videos:
                steps += [("videos", live_video_path, live_video), ("small videos", live_clip_path, live_clip)]
            for what, path_of, make in steps:
                made, gone, t0 = 0, 0, time.time()
                for key, src in covers.items():
                    if what != "small copies" and _small["again"]:
                        break                   # a new album's small copy goes before the videos that are left
                    dst = path_of(key)
                    name = os.path.basename(dst)
                    try:
                        m = int(os.path.getmtime(src))
                        if _small["bad"].get(name) == m or (os.path.exists(dst) and int(os.path.getmtime(dst)) == m):
                            continue
                        if what == "small videos" and not (os.path.exists(live_video_path(key)) and int(os.path.getmtime(live_video_path(key))) == m):
                            continue                # its video isn't here yet, or is of the cover it had
                        _small["bad"][name] = m     # a cover that can't be read is tried once, not on every build
                        make(src, dst, *(names.get(key, ()) if what == "videos" else ()))
                        del _small["bad"][name]
                        made += 1
                    except ImportError:
                        return
                    except atlas_looks.Gone as e:
                        del _small["bad"][name]     # Apple can't be asked now: tried again after the next build
                        gone += 1
                        if gone == 3:
                            log("animated covers: the videos wait,", e)
                            break
                    except Exception as e:
                        log("animated cover: nothing for", name, type(e).__name__, e)
                if made:
                    log("animated covers: %d %s made in %.0fs" % (made, what, time.time() - t0))
            keep = {os.path.basename(p) for k in covers for p in (live_small_path(k), live_video_path(k), live_clip_path(k))}
            for f in os.listdir(LIVE_DIR) if os.path.isdir(LIVE_DIR) else []:
                if f not in keep:
                    os.remove(os.path.join(LIVE_DIR, f))
    except OSError as e:
        log("animated covers: small copies stopped,", e)
    finally:
        _small["lock"].release()


# ---------------------------------------------------------------- layout

def sound_layout(ids, vecs, placed):
    """Where each song sits on the sound map, as {song: [x, y, z]}: `placed` is where the songs sat after the last
    build, `ids` and `vecs` the songs AudioMuse has a fingerprint for now. A song with a place keeps it, and a new one
    goes among the five that sound most like it, so the map holds still from one build to the next. Only when the new
    songs outnumber the placed ones (a new library, AudioMuse's first runs through it) is the map laid out again."""
    new = [i for i, t in enumerate(ids) if t not in placed]
    if not new:
        return placed
    import numpy as np
    X = np.vstack(vecs).astype("float32")
    X = X / np.maximum(np.linalg.norm(X, axis=1, keepdims=True), 1e-9)
    if len(new) <= len(placed):
        known = [i for i, t in enumerate(ids) if t in placed]
        if len(known) < 5:
            return placed       # too few to compare with: the new songs wait for a later build
        near = np.argsort(-(X[new] @ X[known].T), axis=1)[:, :5]
        Y = np.array([placed[ids[i]] for i in known], dtype="float32")[near].mean(axis=1)
        Y = Y + np.random.default_rng(len(placed)).normal(0, 0.02, Y.shape)     # apart, when they share neighbours
    elif len(ids) < 10:
        return placed
    else:
        new = range(len(ids))
        try:
            import warnings
            warnings.filterwarnings("ignore", module="umap")
            warnings.filterwarnings("ignore", category=FutureWarning)
            import umap
            Y = umap.UMAP(n_components=3, n_neighbors=min(15, len(ids) - 1), min_dist=0.3, metric="cosine",
                          random_state=42).fit_transform(X)
        except Exception as e:
            log("umap unavailable, using PCA:", e)
            Xc = X - X.mean(axis=0)
            Y = Xc @ np.linalg.svd(Xc, full_matrices=False)[2][:3].T
        Y = Y - np.median(Y, axis=0)
        Y = np.clip(Y / (np.percentile(np.abs(Y), 98) or 1.0), -1.25, 1.25)     # a stray island is pulled in
        Y = Y - Y.mean(axis=0)
        Y = Y * 0.85 / (np.percentile(np.linalg.norm(Y, axis=1), 95) or 1.0)    # 95 in 100 within 0.85 of the middle
        placed = {}
    return {**placed, **{ids[i]: [round(float(a), 4) for a in y] for i, y in zip(new, Y)}}


def sound_map(last, tracks, ids, vecs):
    """The sound map after this build, from the last build (lib.json): ({song: [x, y, z]}, {song: fingerprint}). A
    song still in the library keeps its place while its fingerprint is the one it was placed by (beets hands a
    removed song's number to the next one imported, so the same key can be another song), also on a night AudioMuse
    can't be reached. The fingerprint is kept as its crc32."""
    prints, was = {k: zlib.crc32(v.tobytes()) for k, v in zip(ids, vecs)}, last.get("prints", {})
    points = {t[0]: t[10] for t in last.get("tracks", [])
              if t[10] and t[0] in tracks and was.get(t[0]) in (None, prints.get(t[0], was.get(t[0])))}
    try:
        points = sound_layout(ids, vecs, points)
    except Exception as e:
        log("sound map failed:", e)
        traceback.print_exc()
    return points, {k: prints[k] if k in prints else was[k] for k in points if k in prints or k in was}


# ---------------------------------------------------------------- build

def build():
    if not BUILD_LOCK.acquire(blocking=False):
        log("build already running")
        return False
    t0 = time.time()
    set_status(state="building", step="Reading beets", started=time.time(), error=None)
    try:
        _build()
        set_status(state="idle", step="", finished=time.time(), seconds=round(time.time() - t0, 1))
        log("build done in %.1fs" % (time.time() - t0))
        return True
    except Exception as e:
        log("build failed:", e)
        traceback.print_exc()
        set_status(state="error", step="", error="%s: %s" % (type(e).__name__, e), finished=time.time())
        return False
    finally:
        BUILD_LOCK.release()


def _build():
    cache = load_json(CACHE_FILE, {})
    albums_raw, items_raw = read_beets()
    log("beets:", len(albums_raw), "albums,", len(items_raw), "tracks")

    # ---- artist identities: one id per MusicBrainz artist, or per name when there is none
    name_mbid = {}
    for row in list(items_raw.values()) + list(albums_raw.values()):
        for names, ids in ((multi(row.get("artists")), multi(row.get("mb_artistids"))),
                           (multi(row.get("albumartists")), multi(row.get("mb_albumartistids")))):
            if len(names) == len(ids):
                for n, i in zip(names, ids):
                    if is_uuid(i) and i != VA_MBID:
                        name_mbid.setdefault(fold(n), i.lower())
        for n, i in ((row.get("artist"), row.get("mb_artistid")), (row.get("albumartist"), row.get("mb_albumartistid"))):
            if n and is_uuid(i) and i != VA_MBID:
                name_mbid.setdefault(fold(n), text(i).lower())

    artists = {}

    def artist_ref(name, mbid=None):
        name = text(name).strip()
        if name.lower() in SKIP_ARTISTS or text(mbid).lower() == VA_MBID:
            return None
        mbid = text(mbid).lower() if is_uuid(mbid) else name_mbid.get(fold(name))
        aid = mbid or hid("x", fold(name))
        if aid not in artists:
            artists[aid] = {"id": aid, "name": name, "mb": mbid or "", "albums": [], "tracks": set(), "plays": 0}
        return aid

    def refs(names, ids, name1, id1):
        names, ids = multi(names), multi(ids)
        if not names:
            names, ids = ([text(name1)] if text(name1).strip() else []), [text(id1)]
        if len(ids) != len(names):
            ids = [None] * len(names)
        out = []
        for n, i in zip(names, ids):
            a = artist_ref(n, i)
            if a and a not in [x[0] for x in out]:
                out.append((a, artists[a]["name"]))
        return out

    # ---- albums
    albums = {}
    for aid, a in albums_raw.items():
        key = "a%d" % aid
        aa = refs(a.get("albumartists"), a.get("mb_albumartistids"), a.get("albumartist"), a.get("mb_albumartistid"))
        comp = bool(num(a.get("comp"), int)) or text(a.get("mb_albumartistid")) == VA_MBID
        year = num(a.get("original_year"), int) or num(a.get("year"), int)
        genres = multi(a.get("genres"), True)
        albums[key] = {
            "key": key, "title": text(a.get("album")) or "Unknown album",
            "artist": text(a.get("albumartist")) or "Unknown artist", "artists": [] if comp else aa,
            "year": year, "added": epoch_day(a.get("added")), "addedTs": num(a.get("added")),
            "genres": genres, "mb": album_id(a.get("mb_albumid")),
            "type": text(a.get("albumtype")), "dis": text(a.get("albumdisambig")) or "", "tracks": [], "nd": "",
            "en": text(a.get("albumversion")) or "",       # 0.6.15: the English name (plugins/engtitles.py)
            "cover": None, "accent": None, "_raw": a,
        }

    # ---- tracks
    tracks, by_rel, by_rec = {}, {}, defaultdict(list)
    for iid, it in items_raw.items():
        key = "t%d" % iid
        alb = albums.get("a%d" % num(it.get("album_id"), int))
        ta = refs(it.get("artists"), it.get("mb_artistids"), it.get("artist"), it.get("mb_artistid"))
        genres = multi(it.get("genres"), True) or (alb["genres"] if alb else [])
        fmt = text(it.get("format"))
        bd, sr = num(it.get("bitdepth"), int), num(it.get("samplerate"), int)
        if fmt and bd and sr:
            fmt = "%s %d/%g" % (fmt, bd, sr / 1000)
        t = {
            "key": key, "title": text(it.get("title")) or "Untitled", "artist": text(it.get("artist")),
            "artists": ta, "album": alb["key"] if alb else None, "disc": num(it.get("disc"), int),
            "no": num(it.get("track"), int), "len": round(num(it.get("length")), 1), "bpm": num(it.get("bpm"), int),
            "genres": genres, "fmt": fmt, "mbrec": text(it.get("mb_trackid")).lower(),
            "mbtrk": text(it.get("mb_releasetrackid")).lower(), "path": text(it.get("path")),
            "credits": [], "plays": 0, "moods": [], "en": text(it.get("subtitle")) or "",
            "own": text(it.get("initial_key")), "own_src": own_key_source(it),   # songkeys_merge
            "names": {r: multi(it.get(f)) for r, f in (("Composer", "composers"), ("Lyricist", "lyricists"),
                                                         ("Arranger", "arrangers"), ("Remixer", "remixers"))},
        }
        tracks[key] = t
        by_rel[rel_path(t["path"])] = key
        if t["mbrec"]:
            by_rec[t["mbrec"]].append(key)
        if alb:
            alb["tracks"].append(key)

    # ---- navidrome: ids for links and play counts
    set_status(step="Reading Navidrome")
    nd = read_navidrome()
    nd_to_track = {}
    for ndid, (path, nd_album, mbrec) in nd["media"].items():
        key = by_rel.get(path)
        if not key and mbrec and len(by_rec.get(mbrec, [])) == 1:
            key = by_rec[mbrec][0]
        if not key:
            continue
        t = tracks[key]
        nd_to_track[ndid] = key
        t["nd"] = ndid
        t["plays"] = nd["plays"].get(ndid, 0)
        if not t["own"] and nd["keys"].get(ndid):       # a key tag only Navidrome reads (KEY)
            t["own"], t["own_src"] = nd["keys"][ndid], ""
        if t["album"] and nd_album and not albums[t["album"]]["nd"]:
            albums[t["album"]]["nd"] = nd_album
    log("navidrome matched", len(nd_to_track), "of", len(nd["media"]))

    # ---- AudioMuse: moods, tempo and the sound fingerprint
    set_status(step="Reading AudioMuse")
    am = read_audiomuse()
    vec_ids, vecs = [], []
    for ndid, info in am.items():
        key = nd_to_track.get(ndid)
        if not key:
            continue
        t = tracks[key]
        t["moods"] = info["moods"]
        if info["vec"] is not None and info["vec"].size:
            vec_ids.append(key)
            vecs.append(info["vec"])
    log("audiomuse matched", len(vec_ids))

    # ---- genre family per track and album
    for t in tracks.values():
        fam = family_of(t["genres"])
        if fam == OTHER and t["moods"]:
            fam = family_of(t["moods"][:2])
        t["fam"] = fam
    for a in albums.values():
        fams = Counter(tracks[k]["fam"] for k in a["tracks"])
        a["fam"] = family_of(a["genres"]) if a["genres"] else (fams.most_common(1)[0][0] if fams else OTHER)

    # ---- MusicBrainz credits
    people = {}
    name_pid = {}
    budget = [MB_BUDGET]
    with_mb = [a for a in albums.values() if is_uuid(a["mb"])]
    for n, a in enumerate(with_mb):
        if n % 10 == 0:
            set_status(step="Credits from MusicBrainz %d/%d" % (n, len(with_mb)))
        rl, per_rec = release_credits(mb_release(a["mb"], budget))
        for k in a["tracks"]:
            t = tracks[k]
            cs = list(rl) + per_rec.get(t["mbrec"], []) + (per_rec.get(t["mbtrk"], []) if t["mbtrk"] else [])
            seen = set()
            for c in cs:
                if not is_uuid(c[0]) or (c[0], c[2], c[3]) in seen:
                    continue
                seen.add((c[0], c[2], c[3]))
                t["credits"].append(list(c))
                name_pid.setdefault(fold(c[1]), c[0])
    log("musicbrainz lookups left in budget:", budget[0])

    # Apple Music's for the songs MusicBrainz names nobody for, and a list of those for the next look at Apple
    gaps = credits_gaps(albums, tracks)
    write_json_atomic(HOME, os.path.basename(GAPS_FILE), gaps)
    log("credits from Apple Music for", credits_apple(gaps, tracks, albums, atlas_credits.named(HOME), name_pid), "of the",
        sum(map(len, gaps.values())), "songs MusicBrainz names nobody for")

    # tag credits as a fallback for tracks MusicBrainz knows nothing about
    bare = {row[0] for rows in gaps.values() for row in rows}
    for k, t in tracks.items():
        have = {r for _, _, r, _ in t["credits"]}
        if k in bare and have & WRITING:        # Apple named who wrote it: the tag would only say the same people again
            have |= WRITING
        for role, names in t["names"].items():
            if role in have:
                continue
            for name in names:
                pid = name_pid.get(fold(name)) or hid("x", fold(name))
                t["credits"].append([pid, name, role, ""])

    # ---- people
    for t in tracks.values():
        for pid, name, role, _ in t["credits"]:
            p = people.get(pid)
            if not p:
                p = people[pid] = {"id": pid, "name": name, "mb": pid if is_uuid(pid) else "", "roles": Counter(),
                                   "tracks": set()}
            p["roles"][role] += 1
            p["tracks"].add(t["key"])

    # ---- artists: albums, songs, plays
    for a in albums.values():
        for aid, _ in a["artists"]:
            artists[aid]["albums"].append(a["key"])
    for t in tracks.values():
        for aid, _ in t["artists"]:
            ar = artists[aid]
            ar["tracks"].add(t["key"])
            ar["plays"] += t["plays"]
        if not t["artists"] and t["album"]:
            for aid, _ in albums[t["album"]]["artists"]:
                artists[aid]["tracks"].add(t["key"])
    for a in albums.values():
        for aid, _ in a["artists"]:
            for k in a["tracks"]:
                artists[aid]["tracks"].add(k)
    for ar in artists.values():
        ar["fam"] = top_family(Counter(tracks[k]["fam"] for k in ar["tracks"]))

    # ---- covers and accent colours
    set_status(step="Covers")
    live = {}
    for n, a in enumerate(albums.values()):
        first = tracks[a["tracks"][0]]["path"] if a["tracks"] else ""
        a["cover"], a["accent"] = thumb(find_cover(a["_raw"], first), a["key"], cache)
        a["live"] = live_cover(first)
        if a["live"]:
            live[a["key"]] = a["live"]

    # ---- artists' English names (0.6.16): their sort names (plugins/engtitles.py)
    for aid, en in artist_english_names(list(items_raw.values()) + list(albums_raw.values()), artists, name_mbid).items():
        artists[aid]["en"] = en

    # ---- wishlist
    set_status(step="Wishlist")
    wish = read_wishlist()
    by_fold = {fold(ar["name"]): ar["id"] for ar in artists.values()}
    for w in wish:
        w["artistId"] = by_fold.get(fold(w["name"]))
        w["picture"] = remote_thumb(w["pictureUrl"], cache, 600)
        if w["artistId"]:
            artists[w["artistId"]]["wish"] = w

    # ---- photos of the people behind the records
    try:
        fetch_photos(people, artists, tracks, cache, budget)
    except Exception:
        log("photos step failed\n" + traceback.format_exc())
        for x in list(people.values()) + list(artists.values()):
            x.setdefault("photo", None)

    set_status(step="Sound map")
    points, prints = sound_map(load_json(LIB_FILE, {}), tracks, vec_ids, vecs)

    # ---- listening history
    if settings().get("listenbrainz"):
        set_status(step="Listening history")
        try:
            sync_listens(settings()["listenbrainz"])
        except Exception as e:
            log("listenbrainz sync failed:", e)

    # ---- the library the app loads, and how to recognise a listen as one of its songs
    set_status(step="Writing the library")
    match = library_match(tracks, albums, artists)
    write_json_atomic(HOME, MATCH_FILE, match)
    try:
        ndpl_write()          # imported playlists: songs that arrived since go to Doctor for Navidrome
    except Exception as e:
        log("navidrome playlists: couldn't update the hand-over:", e)
    try:
        if nd["ok"] and nd_to_track:
            songkeys_build(tracks)      # each song's key, kept for good and handed to Doctor for the songs' own tags
        else:                           # without Navidrome's ids there is nothing to ask AudioMuse about
            log("song keys: Navidrome wasn't read, leaving songkeys.json alone")
    except Exception:
        log("song keys step failed\n" + traceback.format_exc())
    try:
        credits_build(albums, tracks, artists, people)         # who made each song, for the desktop app
    except Exception:
        log("credits step failed\n" + traceback.format_exc())
    try:
        if nd["ok"] and nd_to_track:
            vibe_build(tracks, albums, artists)                # what each song sounds like, for Talk a vibe
    except Exception:
        log("vibe step failed\n" + traceback.format_exc())
    rows = lib_rows(albums, tracks, artists, people, wish, points, len(vec_ids))
    rows["prints"] = prints
    write_json_atomic(HOME, os.path.basename(LIB_FILE), rows)
    write_json_atomic(HOME, os.path.basename(LIVE_FILE), live)
    threading.Thread(target=make_live_small, daemon=True).start()
    threading.Thread(target=looks_run, daemon=True).start()
    VIDEOS.kick()
    COPIES.kick()
    for f in list(STALE):
        if f.endswith(".webp") and "/" not in f:
            try:
                os.remove(os.path.join(COVER_DIR, f))
            except OSError:
                pass
    STALE.clear()
    with open(CACHE_FILE + ".tmp", "w") as f:
        json.dump(cache, f)
    os.replace(CACHE_FILE + ".tmp", CACHE_FILE)
    set_status(counts={k: rows["counts"][k] for k in ("albums", "tracks", "artists", "people", "analyzed")})


# ---------------------------------------------------------------- web

TYPES = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8",
         ".json": "application/json; charset=utf-8", ".webp": "image/webp", ".png": "image/png", ".jpg": "image/jpeg",
         ".svg": "image/svg+xml", ".ttf": "font/ttf", ".otf": "font/otf", ".woff": "font/woff", ".woff2": "font/woff2",
         ".ico": "image/x-icon"}
CSP = ("default-src 'self'; img-src 'self' data:; media-src 'self'; "
       "style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src 'self'; "
       "font-src 'self'; base-uri 'self'; frame-ancestors 'self'")
GZIP_TYPES = {".js", ".css", ".html", ".json", ".svg", ".txt"}
_gz_files = {}   # (path, mtime, size) -> gzipped bytes, for the app's text files


def safe_join(base, rel):
    rel = urllib.parse.unquote(rel).lstrip("/")
    path = os.path.realpath(os.path.join(base, rel))
    if path != os.path.realpath(base) and not path.startswith(os.path.realpath(base) + os.sep):
        return None
    return path


class Handler(BaseHTTPRequestHandler):
    server_version = "Atlas/" + VERSION

    def log_message(self, fmt, *args):
        pass

    def route(self):
        p = urllib.parse.urlsplit(self.path)
        path = p.path
        if path == "/atlas" or path.startswith("/atlas/"):
            path = path[6:] or "/"
        return path, urllib.parse.parse_qs(p.query)

    def send(self, code, body, ctype="application/json; charset=utf-8", cache="no-cache", extra=None):
        if isinstance(body, str):
            body = body.encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", cache)
        self.send_header("Content-Security-Policy", CSP)
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def tagged(self, code, body, extra):
        """Sends what packed() gave."""
        return self.not_modified(extra) if code == 304 else self.send(code, body, cache="no-cache", extra=extra)

    def not_modified(self, extra):
        self.send_response(304)
        for k, v in extra.items():
            if k != "Content-Encoding":
                self.send_header(k, v)
        self.end_headers()

    def missing(self, rel):
        """404. An address that looks like a page gets Atlas's own "nothing here" page; files and the API get JSON."""
        page = os.path.join(APP6_DIR, "404.html")
        rel = "/" + rel.lstrip("/")
        if os.path.splitext(rel)[1].lower() in ("", ".html") and not rel.startswith("/api/") and os.path.isfile(page):
            with open(page, "rb") as f:
                return self.send(404, f.read(), "text/html; charset=utf-8")
        return self.send(404, '{"error":"not found"}')

    def file(self, base, rel, cache):
        path = safe_join(base, rel)
        if not path or not os.path.isfile(path):
            return self.missing(rel)
        ext = os.path.splitext(path)[1].lower()
        mtime, size = int(os.path.getmtime(path)), os.path.getsize(path)
        gz = ext in GZIP_TYPES and size > 1024 and "gzip" in (self.headers.get("Accept-Encoding") or "")
        etag = '"%x-%x%s"' % (mtime, size, "-gz" if gz else "")
        extra = {"ETag": etag}
        if ext in GZIP_TYPES:
            extra["Vary"] = "Accept-Encoding"
        if self.headers.get("If-None-Match") == etag:
            return self.not_modified(extra)
        if gz:
            ck = (path, mtime, size)
            body = _gz_files.get(ck)
            if body is None:
                with open(path, "rb") as f:
                    body = gzip.compress(f.read(), 6)
                if len(_gz_files) > 200:
                    _gz_files.clear()
                _gz_files[ck] = body
            extra["Content-Encoding"] = "gzip"
        else:
            with open(path, "rb") as f:
                body = f.read()
        self.send(200, body, TYPES.get(ext, "application/octet-stream"), cache, extra)

    def live(self, name, small):
        """An album's animated cover, straight from its folder, or with ?s=1 the small copy Atlas made of it. As
        <album>.mp4: the video, or that one small. The covers run to tens of MB, so the file is passed on in pieces."""
        name = urllib.parse.unquote(name)
        video = name.endswith(".mp4")
        key = name[:-4] if video else name[:-5] if name.endswith(".webp") else ""
        path = live_covers().get(key)
        root = os.path.realpath(MUSIC_ROOT) + os.sep
        if not path or os.path.basename(path) != "cover.webp" or not os.path.realpath(path).startswith(root) or not os.path.isfile(path):
            return self.send(404, '{"error":"no animated cover"}')
        if small or video:
            path = (live_clip_path(key) if small else live_video_path(key)) if video else live_small_path(key)    # key is one of live.json's own keys here
            if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", key) or not os.path.isfile(path):
                return self.send(404, '{"error":"no small copy yet"}')
        etag = '"%x-%x"' % (int(os.path.getmtime(path)), os.path.getsize(path))
        if self.headers.get("If-None-Match") == etag:
            return self.not_modified({"ETag": etag})
        self.send_part(path, "video/mp4" if video else "image/webp", (("ETag", etag), ("Cache-Control", "no-cache")))

    def look(self, name):
        """A video, photo or logo of an artist (atlas/looks/), whole or the part a player asks for (Range). A file never
        changes under its name, so it may be kept for good."""
        path = os.path.join(HOME, "looks", name)
        if not atlas_looks.NAME.fullmatch(name) or not os.path.isfile(path):
            return self.send(404, '{"error":"not found"}')
        self.send_part(path, "video/mp4" if name.endswith(".mp4") else "image/webp", (("Cache-Control", "public, max-age=31536000, immutable"),))

    def backup(self, what, q):
        """A safety copy for the desktop app (atlas_backup.py)."""
        if not self.same_site():
            return self.send(403, '{"error":"that came from another site"}')
        if what == "":
            code, res = BACKUP.view()
            return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-store")
        if what == "/file":
            found = BACKUP.file((q.get("part") or [""])[0], (q.get("name") or [""])[0])
            if not found:
                return self.send(404, '{"error":"That file isn\'t there any more."}')
            return self.send_part(found[0], "application/octet-stream", (("Cache-Control", "no-store"), ("ETag", '"%d-%d"' % (found[1], os.path.getsize(found[0])))))
        if what == "/data":
            try:
                made = BACKUP.data()
            except (atlas_backup.Unsure, OSError, sqlite3.Error) as e:
                log("backup: the data could not be gathered: %s" % type(e).__name__)
                return self.send(503, json.dumps({"error": str(e) if isinstance(e, atlas_backup.Unsure) else "Atlas could not gather its data for the backup."}))
            try:
                return self.send_part(made, "application/zip", (("Cache-Control", "no-store"),))
            finally:
                os.unlink(made)
        return self.send(404, '{"error":"not found"}')

    def copies(self, what, q):
        """The library for a phone that takes all of it with it (atlas_copies.py): what there is, or one song of it."""
        if not self.same_site():
            return self.send(403, '{"error":"that came from another site"}')
        if what == "":
            code, res = COPIES.view((q.get("turn") or [""])[0], (q.get("list") or [""])[0] != "no")
            if isinstance(res, tuple):
                return self.tagged(*packed("copies-" + res[0], *res[1:], "gzip" in (self.headers.get("Accept-Encoding") or ""), self.headers.get("If-None-Match")))
        else:
            opus = what.endswith(".opus")
            code, res = COPIES.file(what[1:-5] if opus else what[1:], opus)
            if code == 200:
                kind = "audio/ogg" if opus else REPAIR_TYPES.get(os.path.splitext(res[0])[1].lower(), "application/octet-stream")
                return self.send_part(res[0], kind, (("Cache-Control", "no-cache"), ("ETag", '"%s"' % res[1])))
        return self.send(code, json.dumps(res, ensure_ascii=False))

    def send_part(self, path, kind, more):
        """A file, or the part of it that is asked for (Range), in pieces. All of it when the part was meant for another file than this
        one (If-Range)."""
        size = os.path.getsize(path)
        a, z, code = 0, size - 1, 200
        m = re.fullmatch(r"bytes=(\d*)-(\d*)", (self.headers.get("Range") or "").strip())
        if self.headers.get("If-Range") and self.headers["If-Range"] != dict(more).get("ETag"):
            m = None
        if m and (m.group(1) or m.group(2)):
            if m.group(1):
                a, z = int(m.group(1)), min(int(m.group(2)) if m.group(2) else size - 1, size - 1)
            else:
                a = max(0, size - int(m.group(2)))
            if a > z:
                return self.send(416, '{"error":"no such part"}', extra={"Content-Range": "bytes */%d" % size})
            code = 206
        self.send_response(code)
        for k, v in (("Content-Type", kind), ("Content-Length", str(z - a + 1)), ("Accept-Ranges", "bytes"), *more,
                     ("Content-Security-Policy", CSP), ("X-Content-Type-Options", "nosniff"), ("Referrer-Policy", "no-referrer")):
            self.send_header(k, v)
        if code == 206:
            self.send_header("Content-Range", "bytes %d-%d/%d" % (a, z, size))
        self.end_headers()
        if self.command == "HEAD":
            return
        try:
            with open(path, "rb") as f:
                f.seek(a)
                left = z - a + 1
                while left > 0:
                    part = f.read(min(left, 256 * 1024))
                    if not part:
                        break
                    self.wfile.write(part)
                    left -= len(part)
        except (BrokenPipeError, ConnectionResetError):
            pass                           # the page moved on before the file was all there

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        path, q = self.route()
        gz, inm = "gzip" in (self.headers.get("Accept-Encoding") or ""), self.headers.get("If-None-Match")
        try:
            if urllib.parse.urlsplit(self.path).path == "/atlas":
                self.send_response(301)
                self.send_header("Location", "/atlas/")
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            app = APP6_DIR
            if path in ("/", "/index.html"):
                return self.file(app, "index.html", "no-cache")
            if path == "/add":     # the quick add page (quickadd1): its own address, not in the menu
                return self.file(app, "add.html", "no-cache")
            if path == "/add/":    # its links are relative to /atlas/
                self.send_response(301)
                self.send_header("Location", "/atlas/add" + ("?" + urllib.parse.urlsplit(self.path).query if urllib.parse.urlsplit(self.path).query else ""))
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            if path in ("/api/lib", "/api/listens"):
                if path == "/api/listens" and (q.get("by") or [""])[0] == "nd":
                    return self.tagged(*api_past(gz, inm))
                return self.tagged(*api_lib(gz, "listens" if path == "/api/listens" else "lib", inm))
            if path.startswith("/covers/"):
                return self.file(COVER_DIR, path[8:], "public, max-age=604800")
            if path.startswith("/looks/"):
                return self.look(path[7:])
            if path.startswith("/plcovers/"):
                if not PL_COVER_NAME.fullmatch(path[10:]):
                    return self.send(404, '{"error":"not found"}')
                return self.file(PL_COVER_DIR, path[10:], "public, max-age=604800")
            if path == "/api/videos":              # which songs have a music video (atlas_videos.py)
                return self.send(200, json.dumps(VIDEOS.view((q.get("by") or ["nd"])[0] != "t"), ensure_ascii=False), cache="no-cache")
            if path == "/api/videos/progress":     # the Videos page
                body, more = json.dumps(VIDEOS.progress(), ensure_ascii=False).encode("utf-8"), {"Vary": "Accept-Encoding"}
                if gz:
                    body, more = gzip.compress(body, 5), {**more, "Content-Encoding": "gzip"}
                return self.send(200, body, cache="no-cache", extra=more)
            if path.startswith("/api/video/"):
                code, res = VIDEOS.one(urllib.parse.unquote(path[len("/api/video/"):]))
                return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-cache")
            if path.startswith("/videos/"):        # a video never changes under its name
                file, kind = (VIDEOS.still(path[8:]), "image/jpeg") if path.endswith(".jpg") else (VIDEOS.path(path[8:]), "video/mp4")
                if not file:
                    return self.send(404, '{"error":"not found"}')
                return self.send_part(file, kind, (("Cache-Control", "private, max-age=31536000, immutable"),))
            if path == "/api/looks":
                lib = load_json(LIB_FILE, {})
                seen = atlas_looks.view(HOME, lib.get("albums") or [], {r[0]: r[1] for r in lib.get("artists") or []})
                return self.send(200, json.dumps(seen, ensure_ascii=False), cache="no-cache")
            if path == "/api/stories":
                lib = load_json(LIB_FILE, {})
                seen = atlas_stories.view(HOME, lib.get("albums") or [], {r[0]: r[1] for r in lib.get("artists") or []})
                return self.send(200, json.dumps(seen, ensure_ascii=False), cache="no-cache")
            if path.startswith("/stories/"):       # a story never changes under its name
                if not atlas_stories.NAME.fullmatch(path[9:]):
                    return self.send(404, '{"error":"not found"}')
                return self.file(os.path.join(HOME, "stories"), path[9:], "public, max-age=31536000, immutable")
            if path.startswith("/live/"):
                return self.live(path[6:], bool(q.get("s")))
            if path.startswith("/fonts/"):
                for d in [os.path.join(APP6_DIR, "fonts")] + FONT_DIRS:
                    p = safe_join(d, path[7:])
                    if p and os.path.isfile(p):
                        return self.file(d, path[7:], "public, max-age=2592000")
                return self.send(404, '{"error":"no font"}')
            if path == "/api/status":
                return self.send(200, json.dumps(STATUS))
            if path == "/api/plays":
                return self.send(200, json.dumps(atlas_plays.view(PLAYS_DIR, plays_on())))
            if path == "/api/vibe":
                return self.send(200, json.dumps(VIBE.view()), cache="no-cache")
            if path == "/api/way":
                return self.send(200, json.dumps(WAY.view()), cache="no-cache")
            if path == "/api/readings":
                return self.send(200, json.dumps(READINGS.view()))
            if path == "/api/english":
                return self.send(200, json.dumps(ENGLISH.view()), cache="no-cache")
            if path == "/api/connect":             # stays open until there is something new (docs/connect.md)
                said = {k: (q.get(k) or [""])[0] for k in ("device", "boot", "since", "after", "wait")}
                count = lambda k, other: int(said[k]) if re.fullmatch(r"\d{1,15}", said[k]) else other
                code, res = CONNECT.listen(said["device"], said["boot"], count("since", 0), count("after", 0), count("wait", atlas_connect.WAIT))
                return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-store")
            if path == "/api/connect/queue":
                code, res = CONNECT.queue((q.get("device") or [""])[0])
                return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-store")
            if path == "/api/daily-mix":
                code, res = MIX.view((q.get("day") or [""])[0])
                return self.send(code, json.dumps(res), cache="no-store")
            if path == "/api/backup" or path.startswith("/api/backup/"):
                return self.backup(path[11:], q)
            if path == "/api/copies" or path.startswith("/api/copies/"):
                return self.copies(path[11:], q)
            if path == "/api/repair":
                only = (q.get("song") or [None])[0]
                code, res = REPAIR.view(only) if only is None or re.fullmatch(r"\d{1,12}", only) else (404, {"error": "That song isn't being repaired."})
                return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-cache")
            if re.fullmatch(r"/api/repair/\d{1,12}/new", path):
                new = REPAIR.new_file(path.split("/")[3])
                if not new:
                    return self.send(404, '{"error":"no new file waits for that song"}')
                return self.send_part(new, REPAIR_TYPES.get(os.path.splitext(new)[1].lower(), "application/octet-stream"), (("Cache-Control", "no-store"),))
            if path == "/api/wants":
                return self.send(200, json.dumps(wants_view(), ensure_ascii=False))
            if path.startswith("/api/album/") and path.endswith("/songs"):        # the whole album (wholealbum1)
                code, res = album_behind(path[len("/api/album/"):-len("/songs")])
                return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-cache")
            if path == "/api/playlists" and q.get("nd"):        # the one behind a playlist in Navidrome (plgap1)
                return self.send(200, json.dumps(playlist_behind(q["nd"][0]), ensure_ascii=False), cache="no-cache")
            if path == "/api/playlists":
                return self.send(200, json.dumps(playlists_view(), ensure_ascii=False))
            if path == "/api/releases":
                return self.send(200, json.dumps(releases_view(), ensure_ascii=False))
            if path.startswith("/api/playlists/"):
                one = playlists_view(urllib.parse.unquote(path[len("/api/playlists/"):]))
                return self.send(200 if one else 404, json.dumps(one or {"error": "That playlist isn't there."}, ensure_ascii=False))
            if path == "/api/playlist-folders":
                try:
                    return self.send(200, json.dumps(folders_load(), ensure_ascii=False), cache="no-cache")
                except ValueError:
                    return self.send(500, '{"error":"Atlas can\'t read the folders it keeps."}')
            if path == "/api/playlist-memory":
                code, res = MEMORY.get(q)
                return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-cache")
            if path == "/api/moments":
                code, res = MOMENTS.get((q.get("who") or [""])[0])
                return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-cache")
            if path == "/api/audiomuse/clustering":
                return self.send(200, json.dumps(audiomuse_clustering()))
            if path == "/api/songkeys":
                return self.tagged(*api_songkeys((q.get("by") or [""])[0] == "nd", gz, inm))
            if path == "/api/credits":
                return self.tagged(*api_credits(gz, inm))
            if path == "/api/lyrics/search" and (q.get("by") or [""])[0] == "nd":
                code, body = WORDS.search((q.get("q") or [""])[0], (q.get("english") or [""])[0] == "1")
                return self.send(code, json.dumps(body, ensure_ascii=False), cache="private, max-age=60" if code == 200 else "no-cache")
            if path == "/api/lyrics" or path.startswith("/api/lyrics/"):
                code, body = (api_lyrics_have() if path == "/api/lyrics" else api_lyrics_search(q) if path == "/api/lyrics/search"
                              else api_lyrics_one(path[len("/api/lyrics/"):]))
                return self.send(code, json.dumps(body, ensure_ascii=False), cache="private, max-age=60" if code == 200 else "no-cache")
            if path.startswith("/api/lineage/"):
                code, body = api_lineage(path[len("/api/lineage/"):].lower())
                return self.send(code, json.dumps(body, ensure_ascii=False), cache="private, max-age=600" if code == 200 and not body.get("refreshing") else "no-cache")
            if path.startswith("/api/mb/artist/") and path.endswith("/albums"):
                code, body = api_mb_discography(path[len("/api/mb/artist/"):-len("/albums")].lower())
                return self.send(code, json.dumps(body, ensure_ascii=False), cache="private, max-age=300" if code == 200 else "no-cache")
            if path.startswith("/api/topsongs/"):
                code, body = api_top_songs(path[len("/api/topsongs/"):].lower())
                return self.send(code, json.dumps(body, ensure_ascii=False), cache="private, max-age=60" if code == 200 else "no-cache")
            if path == "/api/mb/search":
                code, body = api_mb_search(q)
                return self.send(code, json.dumps(body, ensure_ascii=False), cache="private, max-age=300" if code == 200 else "no-cache")
            if path in ("/api/slskd", "/api/slskd/searches", "/api/slskd/stats") or path.startswith("/api/slskd/search/"):
                return self.slskd_get(path, q)
            if path.startswith("/api/caa/"):
                return self.caa(path[9:].lower(), (q.get("s") or [""])[0])
            return self.file(app, path, "no-cache")
        except (BrokenPipeError, ConnectionResetError):
            pass

    def slskd_get(self, path, q=None):
        """The Soulseek pages' reads: slskd's state and downloads, its searches, how one search is going, its stats."""
        try:
            body = slskd_view() if path == "/api/slskd" else slskd_searches() if path == "/api/slskd/searches" \
                else slskd_stats(text(((q or {}).get("range") or ["30d"])[0])) if path == "/api/slskd/stats" \
                else slskd_search(path[len("/api/slskd/search/"):])
            return self.send(200, json.dumps(body, ensure_ascii=False))
        except SlskdError as e:
            return self.send(e.code, json.dumps({"ok": False, "error": str(e), "nokey": e.nokey}, ensure_ascii=False))

    def slskd_post(self):
        """The Soulseek page's actions (slskd_action). Searching and asking for a folder are Joey's presses."""
        body = self.sent(16384)
        if not isinstance(body, dict):
            return self.send(400, '{"error":"bad request"}')
        try:
            return self.send(200, json.dumps(slskd_action(body), ensure_ascii=False))
        except SlskdError as e:
            if e.code >= 500:
                log("slskd:", text(body.get("action"))[:20], "-", e)
            return self.send(e.code, json.dumps({"ok": False, "error": str(e), "nokey": e.nokey}, ensure_ascii=False))

    def caa(self, mbid, size=""):
        size = num(size, int) or 250
        if not is_uuid(mbid) or size not in CAA_SIZES:
            return self.send(404, '{"error":"not found"}')
        try:
            got = caa_front(mbid, size)
        except (urllib.error.URLError, OSError, ValueError) as e:
            log("cover art archive failed", mbid, e)
            return self.send(502, '{"error":"Cover Art Archive didn\'t answer"}')
        if not got:
            return self.send(404, '{"error":"no cover"}', cache="public, max-age=86400")
        return self.send(200, got[0], got[1], "public, max-age=2592000")

    def same_site(self):
        """A request from an Atlas or Doctor page on this same site, or from no browser at all (Doctor's own calls)."""
        sfs = self.headers.get("Sec-Fetch-Site")
        if sfs:
            return sfs in ("same-origin", "none")
        origin = self.headers.get("Origin")
        return not origin or urllib.parse.urlsplit(origin).netloc in (self.headers.get("Host", ""),
                                                                      self.headers.get("X-Forwarded-Host", ""))

    def sent(self, most):
        """What a POST says, or None when it can't be read. What is longer than `most` bytes can't."""
        try:
            return json.loads(self.rfile.read(min(int(self.headers.get("Content-Length") or 0), most)) or b"{}")
        except (ValueError, OSError):
            return None

    def do_POST(self):
        path, _ = self.route()
        if not self.same_site():
            return self.send(403, '{"error":"wrong origin"}')
        if path == "/api/settings":
            return self.save_settings()
        if path == "/api/wants":
            return self.save_wants()
        if path == "/api/playlists":
            return self.playlist_action()
        if path == "/api/playlist-folders":
            return self.save_folders()
        if path == "/api/moments":
            return self.save_moments()
        if path == "/api/slskd":
            return self.slskd_post()
        if path in ("/api/connect/now", "/api/connect/do", "/api/connect/bye"):
            code, res = CONNECT.post(path.rsplit("/", 1)[1], self.sent(512 * 1024))      # the songs of a queue of 5,000 are about 200 KB
            return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-store")
        if path == "/api/daily-mix":
            code, res = MIX.post(self.sent(16 * 1024))      # a hundred ids are 7 KB at most
            return self.send(code, json.dumps(res), cache="no-store")
        if path == "/api/repair":            # search, get and stop are Joey's presses
            code, res = REPAIR.post(self.sent(4096))
            return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-cache")
        if path in ("/api/plays", "/api/playlist-memory", "/api/video", "/api/copies"):
            code, res = {"/api/plays": plays_switch, "/api/video": VIDEOS.post, "/api/playlist-memory": MEMORY.post, "/api/copies": copies_switch}[path](self.sent(1024))
            return self.send(code, json.dumps(res))
        if path in ("/api/vibe", "/api/way", "/api/readings", "/api/english"):
            code, res = {"/api/vibe": VIBE, "/api/way": WAY, "/api/readings": READINGS, "/api/english": ENGLISH}[path].post(self.sent(256 * 1024))
            return self.send(code, json.dumps(res, ensure_ascii=False), cache="no-cache")
        if path == "/api/listens":
            code, res = listens_check()
            return self.send(code, json.dumps(res))
        if path == "/api/releases":
            # {"action": "check"}: look again now (the Check now button); the daily pass does the same.
            # {"action": "ignore"|"unignore", ...}: Ignore on the home page (releases_ignore)
            body = self.sent(8192)
            if not isinstance(body, dict):
                return self.send(400, '{"error":"bad request"}')
            if text(body.get("action")) in ("ignore", "unignore"):
                code, res = releases_ignore(body)
                return self.send(code, json.dumps(res, ensure_ascii=False))
            if _rel["running"]:
                return self.send(409, '{"error":"Atlas is checking already."}')
            threading.Thread(target=releases_run, args=("asked",), daemon=True).start()
            return self.send(202, '{"ok":true}')
        if path == "/api/rebuild":
            if STATUS.get("state") == "building":
                return self.send(409, '{"ok":false,"reason":"already building"}')
            threading.Thread(target=build, daemon=True).start()
            return self.send(202, '{"ok":true}')
        self.send(404, '{"error":"not found"}')

    def save_folders(self):
        """The folders of playlists, whole (folders_save). The desktop app calls this."""
        try:
            n = int(self.headers.get("Content-Length") or 0)
            if not 0 < n <= 2 * 1024 * 1024:
                raise ValueError
            body = json.loads(self.rfile.read(n))
            if not isinstance(body, dict):
                raise ValueError
        except (ValueError, OSError):
            return self.send(400, '{"error":"bad request"}')
        code, out = folders_save(body)
        self.send(code, json.dumps(out, ensure_ascii=False), cache="no-cache")

    def save_moments(self):
        """Moments to keep or to take away (atlas_moments.py). The desktop app calls this."""
        most = atlas_moments.LONGEST
        try:
            n = int(self.headers.get("Content-Length") or 0)
            raw = self.rfile.read(max(0, min(n, 8 * most)))       # one that is too long is read too, or its sender never hears why
            if n > most:
                return self.send(413, '{"error":"That is too much at once."}')
            body = json.loads(raw)
        except (ValueError, OSError, RecursionError):
            return self.send(400, '{"error":"bad request"}')
        code, res = MOMENTS.post(body)
        self.send(code, json.dumps(res, ensure_ascii=False))

    def save_wants(self):
        """Add to or take from your own wishlist. Atlas pages and Library Doctor both call this."""
        body = self.sent(262144)
        if not isinstance(body, dict):
            return self.send(400, '{"error":"bad request"}')
        action = text(body.get("action")).strip().lower()
        try:
            if action == "add":
                item, already = wants_add(body)
                if not already:
                    DC_KICK.set()
                return self.send(200, json.dumps({"ok": True, "already": already, "item": want_told(item)}, ensure_ascii=False))
            if action == "read":
                return self.send(200, json.dumps(dict(list_read(body.get("text")), ok=True), ensure_ascii=False))
            if action == "list":
                return self.send(200, json.dumps(dict(list_add(body), ok=True)))
            if action == "remove":
                return self.send(200, json.dumps({"ok": True, "removed": wants_remove(body)}))
            if action == "retry":
                return self.send(200, json.dumps({"ok": True, "msg": wants_retry(body)}, ensure_ascii=False))
            if action == "hold":
                return self.send(200, json.dumps({"ok": True, "item": want_told(wants_hold(body))}, ensure_ascii=False))
            if action == "deepcrate":
                try:
                    wants_deepcrate(body)
                except SettingsUnreadable as e:
                    return self.send(503, json.dumps({"error": str(e)}))
                return self.send(200, json.dumps({"ok": True, "paused": dc_paused()}))
            if action in ("match", "unmatch", "nomatch"):
                res = wants_match(body, action)
                if res.get("item"):
                    res["item"] = want_told(res["item"])
                return self.send(200, json.dumps(dict(res, ok=True), ensure_ascii=False))
        except urllib.error.HTTPError as e:
            return self.send(502, json.dumps({"error": "deepcrate answered %d" % e.code}))
        except (urllib.error.URLError, TimeoutError):
            return self.send(502, json.dumps({"error": "deepcrate didn't answer"}))
        except ValueError as e:
            return self.send(400, json.dumps({"error": str(e)}))
        except OSError as e:
            log("wants: couldn't save", e)
            return self.send(500, json.dumps({"error": "Couldn't save the wishlist file."}))
        return self.send(400, '{"error":"action must be add, read, list, remove, retry, hold, deepcrate, match, unmatch or nomatch"}')

    def playlist_action(self):
        """wish: a playlist's missing songs onto the wishlist. unwish: take those back off (the toast's Undo).
        spotify: read a public Spotify playlist from its link (spotplay1). import: wish, and keep a Navidrome playlist
        of the songs in the library (through Doctor). ndoff: stop keeping it. forget: take a Spotify one off the page.
        remove: delete one that isn't imported from the page. restore: put it back (plhold1).
        import, remove and restore take several as "ids" too (amtab1, for the desktop app). Importing that way puts nothing on
        the wishlist: the app shows the missing songs in the playlist, each with a key that gets it."""
        body = self.sent(262144)
        if not isinstance(body, dict):
            return self.send(400, '{"error":"bad request"}')
        action = text(body.get("action")).strip().lower()
        pid = text(body.get("id"))
        several = [text(x) for x in body["ids"]][:5000] if isinstance(body.get("ids"), list) else None
        try:
            if several is not None and action == "import":
                away = playlists_removed()
                went = [p["id"] for p in playlists_load() if p["id"] in several and p["id"] not in away]
                if not went:
                    raise ValueError("That playlist isn't there any more." if len(several) == 1 else "Those playlists aren't there any more.")
                ndpl_write(on=went)
                return self.send(200, json.dumps({"ok": True, "ids": went}))
            if several is not None and action == "remove":
                return self.send(200, json.dumps({"ok": True, "ids": playlists_remove(several)}))
            if several is not None and action == "restore":
                playlist_restore(*several)
                return self.send(200, json.dumps({"ok": True}))
            if action == "wish":
                return self.send(200, json.dumps(playlist_wish(pid), ensure_ascii=False))
            if action == "unwish":
                ids = [text(x) for x in body.get("ids") or []][:5000] if isinstance(body.get("ids"), list) else []
                return self.send(200, json.dumps({"ok": True, "removed": wants_remove({"ids": ids}, undo=True) if ids else 0}))
            if action == "spotify":
                link = text(body.get("url")).strip()[:2000]
                if not link:
                    return self.send(400, json.dumps({"error": "Paste a Spotify playlist link first."}))
                sid = spotify_playlist_id(link)
                if not _sp_lock.acquire(blocking=False):
                    return self.send(409, json.dumps({"error": "Atlas is already reading a playlist. Try again in a moment."}))
                try:
                    key = spotify_save(spotify_read(sid))
                    playlist_restore(key)        # one he deleted and now asks for again is wanted again
                finally:
                    _sp_lock.release()
                if key in ndpl_on():
                    ndpl_write()
                return self.send(200, json.dumps({"ok": True, "id": key, "playlist": playlists_view(key)}, ensure_ascii=False))
            if action == "import":
                v = playlists_view(pid)
                if not v:
                    raise ValueError("That playlist isn't there any more.")
                res = playlist_wish(pid)
                if v["nd"].get("gone"):
                    ndpl_write(off=pid)          # deleted in Navidrome: a fresh start, so Doctor makes it again
                ndpl_write(on=pid)
                return self.send(200, json.dumps(dict(res, playlist=playlists_view(pid)), ensure_ascii=False))
            if action == "ndoff":
                ndpl_write(off=pid)
                return self.send(200, json.dumps({"ok": True, "playlist": playlists_view(pid)}, ensure_ascii=False))
            if action == "remove":
                playlist_remove(pid)
                return self.send(200, json.dumps({"ok": True}))
            if action == "restore":
                playlist_restore(pid)
                return self.send(200, json.dumps({"ok": True}))
            if action == "forget":
                if not pid.startswith("spotify-"):
                    raise ValueError("Only a playlist read from a Spotify link can be taken off here.")
                spotify_forget(pid)
                return self.send(200, json.dumps({"ok": True}))
        except SpotifyError as e:
            return self.send(e.code, json.dumps({"error": str(e)}, ensure_ascii=False))
        except ValueError as e:
            return self.send(400, json.dumps({"error": str(e)}, ensure_ascii=False))
        except OSError as e:
            log("playlists: couldn't save", e)
            return self.send(500, json.dumps({"error": "Couldn't save the playlist or wishlist file."}))
        return self.send(400, '{"error":"action must be wish, unwish, spotify, import, ndoff, forget, remove or restore"}')

    def save_settings(self):
        """Set (or clear) the ListenBrainz username the Stats page reads."""
        body = self.sent(4096)
        if not isinstance(body, dict):
            return self.send(400, '{"error":"bad request"}')
        user = text(body.get("listenbrainz")).strip()

        def keep():
            """Why it could not be written down, or nothing."""
            try:
                change_settings(lambda s: s.__setitem__("listenbrainz", user))
            except (SettingsUnreadable, OSError) as e:
                return self.send(503, json.dumps({"error": str(e)})) or True
        if not user:
            return keep() or self.send(200, '{"ok":true}')
        if len(user) > 64 or re.search(r"[/?#\\\x00-\x1f]", user):
            return self.send(400, json.dumps({"error": "That doesn't look like a ListenBrainz username."}))
        try:
            count = lb_count(user)
        except urllib.error.HTTPError as e:
            msg = "No ListenBrainz user by that name." if e.code == 404 else "ListenBrainz answered %d." % e.code
            return self.send(404 if e.code == 404 else 502, json.dumps({"error": msg}))
        except Exception:
            return self.send(502, json.dumps({"error": "Couldn't reach ListenBrainz. Try again in a minute."}))
        if keep():
            return
        STATUS["listens"] = {"state": "syncing", "user": user}
        threading.Thread(target=refresh_listens, daemon=True).start()
        return self.send(200, json.dumps({"ok": True, "count": count}))

def scheduler():
    if not os.path.exists(LIB_FILE):
        build()
    while True:
        hh, mm = (int(x) for x in BUILD_AT_UTC.split(":"))
        now = datetime.now(timezone.utc)
        nxt = now.replace(hour=hh, minute=mm, second=0, microsecond=0)
        if nxt <= now:
            nxt = nxt.fromtimestamp(nxt.timestamp() + 86400, timezone.utc)
        time.sleep(max(30, (nxt - now).total_seconds()))
        build()


def beets_changed():
    """When beets' library last changed, in Unix seconds (0 if Atlas can't see it)."""
    return max([os.path.getmtime(BEETS_DB + s) for s in ("", "-wal") if os.path.exists(BEETS_DB + s)] or [0])


def rebuild_due(changed, built, last_auto, now):
    """Build again when beets changed after the last build started, nothing has changed for REBUILD_QUIET seconds
    (the last import of a burst is done), and the last automatic build was REBUILD_GAP seconds ago. A failed build
    isn't retried until beets changes again."""
    return changed > built and now - changed >= REBUILD_QUIET and now - last_auto >= REBUILD_GAP


def rebuild_watcher():
    """Without this, albums imported from the Inbox only reach the Library at the nightly build."""
    last = 0.0
    while True:
        time.sleep(30)
        try:
            now = time.time()
            if STATUS.get("state") != "building" and rebuild_due(beets_changed(), STATUS.get("started") or 0, last, now):
                last = now
                log("beets' library changed, building again")
                build()
        except Exception as e:
            log("build after a library change failed:", e)


def serve():
    os.makedirs(HOME, exist_ok=True)
    settings_heal()
    refresh_ua()
    prev = load_json(STATUS_FILE, {})
    for k in ("started", "finished"):
        if prev.get(k):
            STATUS[k] = prev[k]
    STATUS["state"] = "idle"
    threading.Thread(target=scheduler, daemon=True).start()
    threading.Thread(target=rebuild_watcher, daemon=True).start()
    threading.Thread(target=listens_loop, daemon=True).start()
    threading.Thread(target=plays_loop, daemon=True).start()
    threading.Thread(target=MEMORY.loop, daemon=True).start()
    threading.Thread(target=MOMENTS.loop, daemon=True).start()
    threading.Thread(target=VIDEOS.loop, daemon=True).start()
    threading.Thread(target=COPIES.loop, daemon=True).start()
    threading.Thread(target=lib_warmer, daemon=True).start()
    threading.Thread(target=WORDS.start, daemon=True).start()
    threading.Thread(target=ENGLISH.loop, daemon=True).start()
    threading.Thread(target=dc_loop, daemon=True).start()
    threading.Thread(target=make_live_small, daemon=True).start()
    threading.Thread(target=looks_run, daemon=True).start()
    threading.Thread(target=releases_loop, daemon=True).start()
    threading.Thread(target=typed_loop, daemon=True).start()
    httpd = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    httpd.daemon_threads = True
    log("Atlas %s listening on 127.0.0.1:%d, nightly build at %s UTC · User-Agent %s" % (VERSION, PORT, BUILD_AT_UTC, UA))
    httpd.serve_forever()


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "serve"
    if cmd == "build":
        refresh_ua()
        sys.exit(0 if build() else 1)
    serve()
