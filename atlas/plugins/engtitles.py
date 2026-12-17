"""
engtitles: English names next to foreign titles, the way Narjo and Feishin show them: "ラブソング (Love Song)".

The real title stays as it is. The English name goes in a tag of its own, which Navidrome adds to the title in
brackets (its Subsonic.AppendAlbumVersion and Subsonic.AppendSubtitle settings, both on by default):
  album -> albumversion: ALBUMVERSION (ID3 TXXX:ALBUMVERSION, MP4 ----:com.apple.iTunes:ALBUMVERSION). Navidrome
           reads it before the MusicBrainz album comment (beets' albumdisambig), so it shows instead of that.
  song  -> subtitle: beets' own field (ID3 TIT3, Vorbis SUBTITLE). This plugin adds the MP4 tag
           (----:com.apple.iTunes:SUBTITLE), which beets doesn't write on its own.
$album and $title never change, so beets never renames a folder for this and animated covers keep working.

Where the English names come from: a MusicBrainz pseudo-release, a translated tracklist that MusicBrainz links to the
album's release ("transl-tracklisting"). One in English, or in Latin letters with no language set, counts; a
transliteration into another language (romaji, say) doesn't. For albums without one, Atlas's Rename sheet has an
English name field per album and per song, which writes the same tags through beets, and Doctor looks further each
night (suggest, below): MusicBrainz's alternate names, Apple's catalogue, then, for Cyrillic, Greek and Korean, a
reading in Latin letters. Those are
only ever suggestions in Atlas; this plugin never writes them.

On import: an album whose title or song titles aren't in Latin letters gets its English names, when MusicBrainz has
them. A name already set is never replaced, and a MusicBrainz hiccup never stops an import.

Artists: their English name is their sort name (ARTISTSORT and friends), which MusicBrainz already gives most of them
and Navidrome searches; Atlas's English-name field on an artist's page sets it for the rest. On import, a new album by
an artist the library already has one for gets the same one where it has none (fill_artist_sorts).
By hand:
  beet engtitles -p QUERY   preview only
  beet engtitles QUERY      fill in what's missing and write the tags
  beet engtitles -f QUERY   also replace names that are already set

Config (config.yaml):
  pluginpath: /config/beets/plugins
  plugins: [..., engtitles]
  engtitles:
    auto: yes        # look them up on import
"""
import json
import os
import re
import time
import unicodedata
import urllib.error
import urllib.parse
import urllib.request

from beets import config as beets_config
from beets.plugins import BeetsPlugin
from beets.ui import Subcommand

UUID = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$", re.I)
UA = "beets-engtitles/1.0 ( https://beets.io )"
FIELDS = ("albumversion", "subtitle")
_last = [0.0]


def register_fields():
    """The albumversion tag, and the MP4 subtitle tag beets' subtitle field lacks. Safe to call more than once:
    atlas_beets.py calls it too, so Atlas can write English names whether or not the plugin is switched on."""
    import mediafile
    from beets import library
    if "albumversion" not in set(mediafile.MediaFile.fields()):
        mediafile.MediaFile.add_field("albumversion", mediafile.MediaField(
            mediafile.MP3DescStorageStyle("ALBUMVERSION"),
            mediafile.MP4StorageStyle("----:com.apple.iTunes:ALBUMVERSION"),
            mediafile.StorageStyle("ALBUMVERSION"),
            mediafile.ASFStorageStyle("WM/AlbumVersion"),
        ))
    library.Item._media_fields.add("albumversion")
    sub = mediafile.MediaFile.__dict__.get("subtitle")
    if sub is not None and not any(isinstance(s, mediafile.MP4StorageStyle) for s in sub._styles):
        sub._styles = tuple(sub._styles) + (mediafile.MP4StorageStyle("----:com.apple.iTunes:SUBTITLE"),)


def foreign(s):
    """True when s has a letter that isn't Latin: ラブソング, Монолит, 醜奴兒. Symbols and digits don't count."""
    for ch in s or "":
        if ch.isalpha() and not unicodedata.name(ch, "").startswith("LATIN"):
            return True
    return False


def same(a, b):
    return " ".join((a or "").casefold().split()) == " ".join((b or "").casefold().split())


def mb_base():
    """MusicBrainz as beets is set up to reach it (musicbrainz.host / https), or a stand-in for tests."""
    if os.environ.get("ENGTITLES_MB_URL"):
        return os.environ["ENGTITLES_MB_URL"].rstrip("/")
    host, https = "musicbrainz.org", True
    try:
        mb = beets_config["musicbrainz"]
        host = mb["host"].as_str() if mb["host"].exists() else host
        https = mb["https"].get(bool) if mb["https"].exists() else https
    except Exception:
        pass
    return "%s://%s/ws/2" % ("https" if https or host == "musicbrainz.org" else "http", host)


def mb_get(path, timeout=15):
    """One MusicBrainz request, at most one a second (MusicBrainz's limit), one retry on 503."""
    for attempt in (0, 1):
        wait = _last[0] + (1.1 if attempt == 0 else 3.0) - time.time()
        if wait > 0:
            time.sleep(wait)
        _last[0] = time.time()
        req = urllib.request.Request(mb_base() + path, headers={"User-Agent": UA, "Accept": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                return json.loads(r.read().decode("utf-8"))
        except urllib.error.HTTPError as e:
            if e.code != 503 or attempt:
                raise
    return None


def english_release(mbid, rel=None):
    """The English names MusicBrainz has for a release: {"id", "album", "rec": {recording id: title},
    "pos": {(disc, track): title}, "lang"}, or None when it has no English pseudo-release. rel: the release as
    MusicBrainz gave it with its relations, when the caller already has it."""
    rel = rel or mb_get("/release/%s?inc=release-rels&fmt=json" % mbid)
    cands = []
    for r in (rel or {}).get("relations") or []:
        if r.get("type") == "transl-tracklisting" and r.get("direction") == "forward" and (r.get("release") or {}).get("id"):
            p = r["release"]
            lang = (p.get("text-representation") or {}).get("language")
            if lang in (None, "", "eng"):
                cands.append((lang != "eng", p["id"]))     # English first, then ones with no language set
    for _, pid in sorted(cands):
        p = mb_get("/release/%s?inc=recordings&fmt=json" % pid)
        if not p:
            continue
        lang = (p.get("text-representation") or {}).get("language")
        rec, pos, titles = {}, {}, [p.get("title") or ""]
        for m in p.get("media") or []:
            for t in m.get("tracks") or []:
                title = t.get("title") or ""
                titles.append(title)
                if (t.get("recording") or {}).get("id"):
                    rec[t["recording"]["id"]] = title
                pos[(m.get("position") or 1, t.get("position") or 0)] = title
        if lang == "eng" or not any(foreign(x) for x in titles):
            return {"id": pid, "album": p.get("title") or "", "rec": rec, "pos": pos, "lang": lang or ""}
    return None


def plan(album, items, found, force=False):
    """What English names to set, from what MusicBrainz has: {"album": name or None, "items": [(item, name)]}.
    Only for foreign titles, only names that say something new, and only where none is set (unless force)."""
    out = {"album": None, "items": []}
    if not found:
        return out
    en = (found.get("album") or "").strip()
    if en and foreign(album.album) and not same(en, album.album) and not foreign(en) \
            and (force or not (album.get("albumversion") or "").strip()):
        if not same(en, album.get("albumversion") or ""):
            out["album"] = en
    per_disc = beets_config["per_disc_numbering"].get(bool)
    order = sorted(found["pos"])
    for n, item in enumerate(sorted(items, key=lambda i: (i.disc or 1, i.track or 0))):
        name = found["rec"].get(item.mb_trackid or "")      # pseudo-releases share the release's recordings
        if name is None:
            if len(order) == len(items):                         # otherwise the same place in the tracklist
                name = found["pos"][order[n]]
            elif per_disc:
                name = found["pos"].get((item.disc or 1, item.track or 0))
        name = (name or "").strip()
        if not name or not foreign(item.title) or same(name, item.title) or foreign(name):
            continue
        if (item.get("subtitle") or "").strip() and not force:
            continue
        if not same(name, item.get("subtitle") or ""):
            out["items"].append((item, name))
    return out


def apply(album, changes):
    """Store the names in the library (the album's on its tracks too). Returns the items whose tags need writing."""
    touched = {}
    if changes["album"]:
        album["albumversion"] = changes["album"]
        album.store(inherit=True)
        touched = {i.id: i for i in album.items()}
    for item, name in changes["items"]:
        item.load()
        item.subtitle = name
        item.store()
        touched[item.id] = item
    return list(touched.values())


# ---------------------------------------------------------------- names to suggest (Doctor 2.18)
# Most albums have no English edition on MusicBrainz. For those, Doctor looks further each night and Atlas shows what
# it found as suggestions: nothing is written until one is accepted there (Joey, Dec 8: fill them in without an
# agent; "Also ask Apple"). Per name, the first of these that has one:
#   1. MusicBrainz's English edition (what an import already uses)
#   2. MusicBrainz's alternate names (aliases) for the album and each recording
#   3. Apple's US catalogue, which keeps the album's own name and often translates the songs
#   4. a reading in Latin letters for Cyrillic, Greek and Korean, which is not a translation
# Apple is sent the artist and the album name, nothing else, from a browser-like User-Agent with no contact in it.

APPLE_UA = "Mozilla/5.0 (compatible; music-library-tool)"
APPLE_GAP = float(os.environ.get("ENGTITLES_APPLE_GAP", "3.1"))   # seconds between requests: Apple allows about 20 a minute
EDITION = re.compile(r"\s+-\s+(EP|Single)$", re.I)
_apple_last = [0.0]


def apple_base():
    """Apple's catalogue search, a stand-in for tests, or "off"."""
    return os.environ.get("ENGTITLES_APPLE_URL", "https://itunes.apple.com").rstrip("/")


def apple_get(path, params, timeout=15):
    wait = _apple_last[0] + APPLE_GAP - time.time()
    if wait > 0:
        time.sleep(wait)
    _apple_last[0] = time.time()
    req = urllib.request.Request("%s/%s?%s" % (apple_base(), path, urllib.parse.urlencode(params)),
                                 headers={"User-Agent": APPLE_UA, "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read().decode("utf-8"))


def album_key(s):
    """An album name as beets and Apple may each write it: without " - EP", case, spacing or punctuation."""
    s = EDITION.sub("", unicodedata.normalize("NFKC", s or "").strip())
    return "".join(ch for ch in s.casefold() if ch.isalnum())


def english_alias(aliases, original):
    """An alternate name MusicBrainz marks as English, else one in Latin letters with no language set; the shortest
    of those. Search hints (misspellings) don't count."""
    best = None
    for a in aliases or []:
        name, loc = (a.get("name") or "").strip(), a.get("locale") or ""
        if not name or foreign(name) or same(name, original) or a.get("type") == "Search hint":
            continue
        if loc and not loc.startswith("en"):
            continue
        rank = (0 if loc else 1, 0 if a.get("primary") else 1, len(name))
        if best is None or rank < best[0]:
            best = (rank, name)
    return best[1] if best else None


def line_up(mine, theirs, slack=3.0):
    """Which of my songs is which of theirs, going by length alone: the longest run of pairs, in order, that are
    within slack seconds of each other (as a diff lines up two texts). mine, theirs: lengths in seconds, 0 unknown."""
    n, m = len(mine), len(theirs)

    def alike(i, j):
        return bool(mine[i] and theirs[j]) and abs(mine[i] - theirs[j]) <= slack

    best = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n - 1, -1, -1):
        for j in range(m - 1, -1, -1):
            best[i][j] = max(best[i + 1][j], best[i][j + 1], best[i + 1][j + 1] + 1 if alike(i, j) else 0)
    pairs, i, j = [], 0, 0
    while i < n and j < m:
        if alike(i, j) and best[i][j] == best[i + 1][j + 1] + 1:
            pairs.append((i, j))
            i, j = i + 1, j + 1
        elif best[i + 1][j] >= best[i][j + 1]:
            i += 1
        else:
            j += 1
    return pairs


def apple_names(album, items):
    """What Apple's US catalogue calls this album and its songs: {"album": name or None, "tracks": {item id: name}}.
    The album is searched for by artist and name and must have the same name there. Its songs must then line up
    with the library's by length: four in five of the shorter tracklist, in order, each within 3 seconds. Another
    album of the same name, or an edition with another running order, gives nothing rather than the wrong names
    (Apple's Summer Paradise has no intro, so going by track number named every song after the next one)."""
    out = {"album": None, "tracks": {}}
    want = album_key(album.album)
    if not want:
        return out
    artist = "" if same(album.albumartist, "Various Artists") else (album.albumartist or "")
    res = apple_get("search", {"term": ("%s %s" % (artist, album.album)).strip(), "entity": "album", "country": "us",
                               "limit": 10}).get("results") or []
    res = [r for r in res if r.get("collectionId") and album_key(r.get("collectionName")) == want]
    res.sort(key=lambda r: abs((r.get("trackCount") or 0) - len(items)))
    mine = sorted(items, key=lambda i: (i.disc or 1, i.track or 0))
    for hit in res[:3]:
        rows = apple_get("lookup", {"id": hit["collectionId"], "entity": "song", "country": "us",
                                    "limit": 200}).get("results") or []
        songs = sorted((r for r in rows if r.get("wrapperType") == "track"),
                       key=lambda r: (r.get("discNumber") or 1, r.get("trackNumber") or 0))
        pairs = line_up([i.length or 0 for i in mine], [(r.get("trackTimeMillis") or 0) / 1000 for r in songs])
        if songs and len(pairs) * 5 >= min(len(mine), len(songs)) * 4:
            head = next((r for r in rows if r.get("wrapperType") == "collection"), {})
            out["album"] = EDITION.sub("", (head.get("collectionName") or "").strip()) or None
            out["tracks"] = {mine[i].id: (songs[j].get("trackName") or "").strip() for i, j in pairs}
            break
    return out


SPELLED = ("LATIN", "CYRILLIC", "GREEK", "HANGUL")


def reading(s):
    """How a name is read, in Latin letters, for the alphabets that spell a word out: Cyrillic, Greek and Korean.
    Not a translation. None for Chinese and Japanese, where a character has several readings and a table of first
    readings gets real titles wrong (万能 came out as "Mo Neng", a Japanese name in its Chinese reading). None too
    for a title that is mostly Latin with a letter borrowed for its looks ("D ☰ ☰ P $ P Λ C E")."""
    names = [unicodedata.name(ch, "") for ch in s or "" if ch.isalpha()]
    other = [n for n in names if not n.startswith("LATIN")]
    if not all(n.startswith(SPELLED) for n in names) or len(other) * 2 <= len(names):
        return None
    try:
        from unidecode import unidecode        # beets depends on it
    except ImportError:
        return None
    out = " ".join(unidecode(s).split())
    return out if any(ch.isalpha() for ch in out) else None


def suggest(album, items):
    """Names to offer where there is none yet: {"album": [name, source] or None, "tracks": {item id: [name, source]},
    "failed": [the sources that didn't answer]}. source: "musicbrainz", "apple" or "reading". Writes nothing."""
    out = {"album": None, "tracks": {}, "failed": []}
    need_album = foreign(album.album) and not (album.get("albumversion") or "").strip()
    need = [i for i in items if foreign(i.title) and not (i.get("subtitle") or "").strip()]

    def offer(item, name, source):             # item None: the album. The first source to name something keeps it
        name = " ".join((name or "").split())
        if not name or foreign(name):
            return
        if item is None:
            if need_album and out["album"] is None and not same(name, album.album):
                out["album"] = [name, source]
        elif str(item.id) not in out["tracks"] and not same(name, item.title):
            out["tracks"][str(item.id)] = [name, source]

    def missing():
        return (need_album and out["album"] is None) or any(str(i.id) not in out["tracks"] for i in need)

    if not missing():
        return out
    mbid = (album.mb_albumid or "").strip()
    if UUID.match(mbid):
        try:
            rel = mb_get("/release/%s?inc=release-rels+release-groups+recordings+aliases&fmt=json" % mbid) or {}
            changes = plan(album, items, english_release(mbid, rel))
            offer(None, changes["album"], "musicbrainz")
            for item, name in changes["items"]:
                offer(item, name, "musicbrainz")
            offer(None, english_alias((rel.get("release-group") or {}).get("aliases"), album.album), "musicbrainz")
            alias = {(t.get("recording") or {}).get("id"): (t.get("recording") or {}).get("aliases")
                     for m in rel.get("media") or [] for t in m.get("tracks") or []}
            for i in need:
                offer(i, english_alias(alias.get(i.mb_trackid), i.title), "musicbrainz")
        except Exception:
            out["failed"].append("musicbrainz")
    if missing() and apple_base() != "off":
        try:
            found = apple_names(album, items)
            offer(None, found["album"], "apple")
            for i in need:
                offer(i, found["tracks"].get(i.id), "apple")
        except Exception:
            out["failed"].append("apple")
    if need_album and out["album"] is None:
        offer(None, reading(album.album), "reading")
    for i in need:
        if str(i.id) not in out["tracks"]:
            offer(i, reading(i.title), "reading")
    return out


# ---------------------------------------------------------------- artists' English names
# An artist's English name lives in their sort name (ARTISTSORT / ALBUMARTISTSORT and the multi-value ARTISTS_SORT /
# ALBUMARTISTS_SORT), which beets fills from MusicBrainz: 草東沒有派對 -> "No Party For Cao Dong". Navidrome searches
# it, so Narjo and Feishin find the artist by it, and it isn't in beets' path format, so nothing moves. The name
# itself never changes. Atlas's English-name field on an artist's page sets it (atlas_beets.py artist), and a new
# album by an artist the library already has one for gets the same one (fill_artist_sorts, on import).

LEVELS = {False: ("artist", "artist_sort", "mb_artistid", "artists", "artists_sort", "mb_artistids"),
          True: ("albumartist", "albumartist_sort", "mb_albumartistid", "albumartists", "albumartists_sort",
                 "mb_albumartistids")}
SORT_FIELDS = ("artist_sort", "artists_sort", "albumartist_sort", "albumartists_sort")


def fold(s):
    """Atlas's fold: one artist whatever the case, accents or punctuation."""
    s0 = s or ""
    s = unicodedata.normalize("NFKD", s0)
    s = "".join(c for c in s if not unicodedata.combining(c)).lower().replace("&", "and")
    s = re.sub(r"[\W_]+", "", s)
    return s or s0.strip().lower()


def _uuid(v):
    v = (v or "").strip().lower() if isinstance(v, str) else ""
    return v if UUID.match(v) else ""


def _list(obj, key):
    v = obj.get(key)
    return [x or "" for x in v] if isinstance(v, (list, tuple)) else []


def credits(obj, album=False):
    """(name, sort name, id) for each artist an item (album=False: its track artists) or album credits, the
    multi-value list first, then the single field."""
    f_name, f_sort, f_id, f_names, f_sorts, f_ids = LEVELS[album]
    names, sorts, ids = _list(obj, f_names), _list(obj, f_sorts), _list(obj, f_ids)
    out = []
    if names:
        for k, n in enumerate(names):
            out.append((n, sorts[k] if len(sorts) == len(names) else "", ids[k] if len(ids) == len(names) else ""))
    if obj.get(f_name):
        out.append((obj.get(f_name) or "", obj.get(f_sort) or "", obj.get(f_id) or ""))
    return out


def _credit(n, i, name, mbid):
    """Is the credit (name n, id i) the artist `name`? A MusicBrainz id decides when the credit has one (an artist
    credited under another spelling is still them); otherwise the name does, as Atlas groups artists."""
    i = _uuid(i)
    if i:
        return bool(mbid) and i == mbid
    return fold(n) == fold(name)


def artist_matches(obj, name, mbid="", album=False):
    """Where obj credits the artist: (single field?, [indexes in the multi-value list])."""
    f_name, f_sort, f_id, f_names, f_sorts, f_ids = LEVELS[album]
    mbid = _uuid(mbid)
    names, ids = _list(obj, f_names), _list(obj, f_ids)
    if len(ids) != len(names):
        ids = [""] * len(names)
    idx = [k for k, (n, i) in enumerate(zip(names, ids)) if _credit(n, i, name, mbid)]
    one, sid = obj.get(f_name) or "", _uuid(obj.get(f_id))
    single = bool(one) and ((fold(one) == fold(name) and (sid == mbid if sid else True))
                            or any(fold(names[k]) == fold(one) for k in idx))
    return single, idx


def set_artist_sort(obj, name, english, mbid="", album=False, only_empty=False):
    """Make `english` the artist's sort name wherever obj (an item, or an album with album=True) credits them. Other
    artists' sort names stay. only_empty: leave sort names that are already there (import). True when obj changed;
    the caller stores it."""
    f_name, f_sort, f_id, f_names, f_sorts, f_ids = LEVELS[album]
    single, idx = artist_matches(obj, name, mbid, album)
    changed = False
    if single:
        cur = obj.get(f_sort) or ""
        if cur != english and not (only_empty and cur):
            obj[f_sort] = english
            changed = True
    if idx:
        names, old = _list(obj, f_names), _list(obj, f_sorts)
        sorts = list(old)
        if len(sorts) != len(names):
            if only_empty and sorts:
                return changed                       # a list that doesn't line up with the names: not on import
            one, one_sort = obj.get(f_name) or "", obj.get(f_sort) or ""
            sorts = [one_sort if fold(n) == fold(one) else "" for n in names]
        for k in idx:
            if sorts[k] != english and not (only_empty and sorts[k]):
                sorts[k] = english
        if not any(sorts):
            sorts = []
        if sorts != old:
            obj[f_sorts] = sorts
            changed = True
    return changed


def known_sorts(lib, names, skip_album=None):
    """The English sort names the library already has for these artists, per artist: {fold(name): {MusicBrainz id,
    or "" for credits without one: Counter of sort names}}. An id with no English name still shows up (an empty
    Counter), so two artists with the same name are told apart. Only English (Latin) sort names that differ from
    the name count."""
    from collections import Counter
    from beets.dbcore import query as Q
    out = {}
    for name in names:
        q = Q.OrQuery([Q.SubstringQuery("artist", name), Q.SubstringQuery("albumartist", name)])
        groups = {}
        for it in lib.items(q):
            if skip_album and it.album_id == skip_album:
                continue
            for lvl in (False, True):
                for n, s, i in credits(it, lvl):
                    if fold(n) != fold(name):
                        continue
                    c = groups.setdefault(_uuid(i), Counter())
                    if s and not same(s, n) and not foreign(s):
                        c[s] += 1
        if groups:
            out[fold(name)] = groups
    return out


def _carry(groups, ident):
    """The sort name to carry over to a new credit (MusicBrainz id ident, or ""), or None when it isn't clear."""
    if not groups:
        return None
    if ident:
        c = groups.get(ident)
    else:
        c = next(iter(groups.values())) if len(groups) == 1 else None   # two artists with this name: don't guess
    return c.most_common(1)[0][0] if c else None


def fill_artist_sorts(lib, album, items):
    """A new album by an artist the library already has an English (sort) name for, from MusicBrainz or typed in
    Atlas: the new files get the same one where they have none. Only names that aren't in Latin letters, and never
    when two different artists in the library share the name. Returns the items whose tags need writing."""
    todo = []
    for obj, lvl in [(album, True)] + [(it, False) for it in items]:
        for n, s, i in credits(obj, lvl):
            if n and not s and foreign(n):
                todo.append((obj, lvl, n, _uuid(i)))
    if not todo:
        return []
    known = known_sorts(lib, sorted({n for _, _, n, _ in todo}), skip_album=album.id)
    jobs = []
    for obj, lvl, n, ident in todo:
        srt = _carry(known.get(fold(n)), ident)
        if srt:
            jobs.append((obj, lvl, n, srt, ident))
    if not jobs:
        return []
    touched = {}
    if any([set_artist_sort(album, n, srt, ident, album=True, only_empty=True)
            for obj, lvl, n, srt, ident in jobs if obj is album]):
        album.store(inherit=True)
        touched = {i.id: i for i in album.items()}
    for it in items:
        mine = [(n, srt, ident) for obj, lvl, n, srt, ident in jobs if obj is it]
        if not mine:
            continue
        it.load()
        if any([set_artist_sort(it, n, srt, ident, album=False, only_empty=True) for n, srt, ident in mine]):
            it.store()
            touched[it.id] = it
    return list(touched.values())


class EngTitlesPlugin(BeetsPlugin):
    def __init__(self):
        super().__init__()
        self.config.add({"auto": True})
        register_fields()
        if self.config["auto"].get(bool):
            self.import_stages = [self.imported]
            self.register_listener("import_task_files", self.write_asis)

    def lookup(self, album, items, force=False):
        mbid = (album.mb_albumid or "").strip()
        if not UUID.match(mbid):
            return None, plan(album, items, None)
        if not (foreign(album.album) or any(foreign(i.title) for i in items)):
            return None, plan(album, items, None)
        found = english_release(mbid)
        return found, plan(album, items, found, force)

    def imported(self, session, task):
        """Import stage: after beets has added the album, before it writes the files, so the names land in the
        tags with everything else. Neither part can stop an import."""
        album = getattr(task, "album", None) if task.is_album else None
        if album is None:
            return
        fields = set()
        try:
            items = list(album.items())
            found, changes = self.lookup(album, items)
            if changes["album"] or changes["items"]:
                apply(album, changes)
                fields.update(FIELDS)
                self._log.info("English names from MusicBrainz for {}: {} album, {} song(s)",
                               album.album, 1 if changes["album"] else 0, len(changes["items"]))
        except Exception as e:
            self._log.info("couldn't ask MusicBrainz for English names: {}", e)
        try:
            filled = fill_artist_sorts(session.lib, album, list(album.items()))
            if filled:
                fields.update(SORT_FIELDS)
                self._log.info("artist's English name for {} from the library: {} song(s)", album.album, len(filled))
        except Exception as e:
            self._log.info("couldn't carry the artist's English name over: {}", e)
        if fields and not task.apply:
            task.engtitles_write = sorted(fields)

    def write_asis(self, session, task):
        """An as-is import (beets writes no tags then): write just the English-name tags (and artists' sort names)."""
        if not getattr(task, "engtitles_write", False) or not session.config["write"].get(bool):
            return
        from mediafile import MediaFile
        keys = task.engtitles_write if isinstance(task.engtitles_write, (list, tuple)) else FIELDS
        for item in task.imported_items():
            item.load()
            try:
                f = MediaFile(item.path)
                for k in keys:
                    v = item.get(k) or ""
                    if v:
                        setattr(f, k, v)
                f.save()
                item.mtime = item.current_mtime()
                item.store()
            except Exception as e:
                self._log.warning("couldn't write English names to {}: {}", item.path, e)

    def commands(self):
        cmd = Subcommand("engtitles", help="add English names from MusicBrainz pseudo-releases")
        cmd.parser.add_option("-p", "--pretend", action="store_true", help="show what would change, write nothing")
        cmd.parser.add_option("-f", "--force", action="store_true", help="replace English names already set")

        def run(lib, opts, args):
            albums = n_alb = n_trk = 0
            for album in lib.albums(args):
                items = list(album.items())
                try:
                    found, changes = self.lookup(album, items, opts.force)
                except Exception as e:
                    print("%s - %s: couldn't ask MusicBrainz (%s)" % (album.albumartist, album.album, e))
                    continue
                if not (changes["album"] or changes["items"]):
                    continue
                albums += 1
                print("%s - %s  [pseudo-release %s]" % (album.albumartist, album.album, found["id"]))
                if changes["album"]:
                    n_alb += 1
                    print("  album: %s (%s)" % (album.album, changes["album"]))
                for item, name in changes["items"]:
                    n_trk += 1
                    print("  %d-%02d  %s (%s)" % (item.disc or 1, item.track or 0, item.title, name))
                if not opts.pretend:
                    for item in apply(album, changes):
                        item.try_write()
            print("%d album(s), %d album name(s), %d song name(s) %s." % (
                albums, n_alb, n_trk, "would be set" if opts.pretend else "set"))

        cmd.func = run
        return [cmd]
