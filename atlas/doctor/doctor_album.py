"""An album's settings (albumset1): another cover, another title or disambiguation, and importing it again under another release.

Joey, Jan 1, 2027: pick the album's cover by eye, change what it is called, and import it again, from the apps, without leaving them.
The apps' engine asks the addresses below; what each answers is in hub/BUILD-JAN-1.md, part 4, "Doctor's side".

  GET  api/album/<Navidrome's id>                      what it is now
  GET  api/album/<id>/songs                            every song of its release, and which file is which (wholealbum1, below)
  GET  api/album/<id>/folder?title=&disambig=          what its folder would be called
  GET  api/album/<id>/covers, /releases                what the last look found
  GET  api/album/<id>/changes?key=                     what importing it as one of those would change
  GET  api/album/jobs, api/album/picture/<name>
  POST api/action  album_set_covers, album_set_releases      look (Apple Music, MusicBrainz)
                   album_set_cover, album_set_name, album_set_release, album_set_undo      a job

The safe order. Navidrome knows a song by its path or by its tags, and an album by its tags alone. Change both at once and a song
can lose its heart, plays, places in playlists and the date it was added. So: the tags first, in the file as it is; Navidrome reads
them (the song stays the song, the album gets another number); only then the folder moves, and Navidrome looks again. Between the two
Doctor asks Navidrome for each song and compares the time it read with the file's own (heard). When that can't be told, the folder stays
where it is, and the job says so. tests/navidrome/album.sh does all of it with a real Navidrome.

Jobs run one at a time, in line. Each writes down what it is about to do before it does it (album/jobs.json), and every step can
be done twice, so after a stop in the middle it goes on where it was. While one writes, the Inbox waits, and the other way round.

Undo, for 14 days: old covers wait in the library's trash, old tags in album/<job>/keep.json. Only what the job changed goes back,
so words or a key that came since stay.

The whole album (wholealbum1, Jan 2, 2027): the album's page in the apps shows the songs of the release that aren't in the library too.
Doctor lines them up (lined_up in library_doctor.py), Atlas adds the wishlist (album_behind). It answers from what is known; a release
nobody looked up yet is asked of MusicBrainz in the background, and not at all when the files' own numbers say that all are there.
hub/BUILD-JAN-2.md, part 6.

Loaded by library_doctor.py; its helpers are reached through D() at call time. Run by itself with "look" or "get" it asks Apple Music
and the Cover Art Archive, or fetches a cover and makes a moving one, in a process of its own, with the same code as the commands
fixcover and fixanimcover. The beets half is album_beets.py. Tests: tests/test_album.py, tests/beets/album.sh, tests/navidrome/album.sh.
"""
import calendar
import contextlib
import hashlib
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import unicodedata
from urllib.parse import parse_qs, quote, urlencode

HERE = os.path.dirname(os.path.abspath(__file__))
PY = os.environ.get("DOCTOR_PY", sys.executable or "/venv/bin/python")
BEETS = os.environ.get("DOCTOR_ALBUM_BEETS") or os.path.join(HERE, "album_beets.py")
SCRIPTS = os.environ.get("DOCTOR_COVER_SCRIPTS") or HERE     # fixcover.py and cover_upgrade.py: beside this file on the NAS
COVERS_KEPT = 30 * 86400
RELEASES_KEPT = 86400
NAVIDROME = int(os.environ.get("DOCTOR_ALBUM_WAIT", "240"))  # seconds to wait until Navidrome has read a change
SMALL = 600                                                  # px of a picture in a list
CARRIED = ("cover", "folder", "front")                       # what Navidrome takes for a cover, in this order (ND_COVERARTPRIORITY)
MBID = re.compile(r"[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$", re.I)
_st = {"lock": threading.RLock(), "jobs": None, "kick": threading.Event(), "worker": None, "looks": set(), "look": threading.Lock(),
       "copy": threading.Lock(), "lib": None, "sig": None, "film": {}, "picture": threading.Lock()}


def D():
    import __main__
    return __main__


class No(Exception):
    """Something can't be done or told: the reason in words for the person, and in one word for a program."""
    def __init__(self, msg, why=None, code=400):
        super().__init__(msg)
        self.why, self.code = why, code


def home(*parts):
    path = os.path.join(D().DATA_DIR, "album", *parts)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    return path


def room():
    """Where new covers wait, beside the library, so that putting one in is a rename. Navidrome and beets pass over it."""
    path = os.path.join(D().LIB_DIR, ".doctor-album")
    os.makedirs(path, exist_ok=True)
    marker = os.path.join(path, ".ndignore")
    if not os.path.exists(marker):
        open(marker, "w").close()
    return path


def nfc(s):
    return unicodedata.normalize("NFC", s or "")


def one_line(v):
    return re.sub(r"\s+", " ", re.sub(r"[\x00-\x1f\x7f]", " ", v or "")).strip()


def plural(n, what):
    return "%d %s%s" % (n, what, "" if n == 1 else "s")


# ---------------------------------------------------------------- which album it is

def beets_songs():
    """{path inside the library: (song, album)} of everything in beets."""
    lib, root = D().LIB, os.fsdecode(D().LIB.directory)
    with lib.transaction() as tx:
        rows = tx.query("SELECT id, album_id, path FROM items")
    out = {}
    for iid, aid, path in rows:
        path = os.fsdecode(path) if isinstance(path, (bytes, memoryview)) else path or ""
        out[nfc(os.path.relpath(path, root) if os.path.isabs(path) else path)] = (iid, aid)
    return out


def placed(path, known):
    """What beets has at a path of Navidrome's. Navidrome's folder can be one above beets'."""
    path = nfc((path or "").replace("\\", "/")).lstrip("/")
    while path:
        if path in known:
            return known[path]
        path = path.partition("/")[2]
    return None


def nd_songs(**which):
    return D().nd_api("GET", "/api/song?" + urlencode({**which, "_start": 0, "_end": 5000}, doseq=True)) or []


def find(nd):
    """(beets' album, {song in beets: its number in Navidrome}) of an album by Navidrome's number. By the files, never by name."""
    a, songs, rest = on_page(nd)
    return a, {**songs, **(in_navidrome(rest) if rest else {})}


def on_page(nd):
    """(beets' album, {song in beets: its number in Navidrome} of the songs Navidrome has on that album, the album's other songs in beets)."""
    d = D()
    if not d.nd_on():
        raise No("Doctor has no Navidrome login, so it can't tell which album this is.", "navidrome", 503)
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", nd or ""):
        raise No("That isn't an album's number.", "gone", 404)
    try:
        here = [s for s in nd_songs(album_id=nd) if not s.get("missing")]
    except Exception as e:
        print("album: Navidrome didn't answer:", e, flush=True)
        raise No("Navidrome doesn't answer right now.", "navidrome", 503)
    if not here:
        raise No("Navidrome doesn't have this album any more.", "gone", 404)
    known = beets_songs()
    found = [(placed(s.get("path"), known), s["id"]) for s in here]
    albums = {at[1] for at, _ in found if at}
    if len(albums) > 1:
        raise No("Navidrome shows %d of your albums as this one, so Doctor can't tell which is meant." % len(albums), "two", 404)
    a = d.LIB.get_album(albums.pop()) if albums and None not in albums else None
    if not a:
        raise No("This album isn't in beets, so Doctor can't change it. Import it in the Inbox first.", "unknown", 404)
    songs = {str(at[0]): sid for at, sid in found if at}
    return a, songs, [i for i in a.items() if str(i.id) not in songs]


def whole(nd):
    """Every song of the album's release in its order, and which of them is which file. MusicBrainz is asked in the background, never here."""
    a, songs, rest = on_page(nd)
    d, elsewhere = D(), in_navidrome(rest) if rest else {}
    its = sorted((i for i in map(d.song_facts, a.items()) if i["exists"]), key=lambda i: (i["disc"], i["track"]))
    mbid = a.mb_albumid if MBID.match(a.mb_albumid or "") else None
    out = {"ok": True, "id": nd, "aid": a.id, "title": a.album, "artist": a.albumartist, "year": a.year or None, "state": "none", "why": None,
           "release": {"id": mbid, "group": a.mb_releasegroupid or None} if mbid else None, "rows": [], "others": []}
    if not mbid:
        return out
    release = d.mb_release(mbid, fetch=False)
    if not release:
        gone, discs, expected = d.completeness(its)
        if expected and not gone and not discs and len(its) >= expected:
            return dict(out, state="whole")
    if not release or d.mb_old(release):
        d.mb_prefetch([mbid], first=True)
    if not release:
        why = d._mb["errors"].get(mbid)
        return dict(out, state="failed", why="MusicBrainz doesn't have this release any more." if "404" in why else "MusicBrainz doesn't answer right now.") if why \
            else dict(out, state="looking")
    rows, extras = d.lined_up(its, release)
    here = [r for r in rows if r["item"] and r["pos"] != r["abs"]]
    through = len([r for r in here if r["item"]["track"] == r["abs"]]) * 2 > len(here)          # the files are counted through all discs
    nid = lambda i: songs.get(str(i["id"])) or elsewhere.get(str(i["id"]))
    return dict(out, state="known", others=[nid(i) for i in extras if nid(i)], rows=[
        {"disc": r["disc"], "no": r["abs"] if through else r["pos"], "title": r["title"], "artist": r["artist"], "ms": r["length"], "recording": r["rec"],
         "here": bool(r["item"]), "song": nid(r["item"]) if r["item"] else None, "apart": bool(r["item"]) and str(r["item"]["id"]) in elsewhere} for r in rows])


def in_navidrome(items):
    """{song in beets: its number in Navidrome}, by the files."""
    d, out = D(), {}
    want = {nfc(d.rel(d.p(i.path))): str(i.id) for i in items}
    for folder in {os.path.dirname(d.rel(d.p(i.path))) for i in items}:
        for s in nd_songs(path=folder + "/"):
            at = placed(s.get("path"), want)
            if at and not s.get("missing"):
                out[at] = s["id"]
    if len(out) < len(want):                          # Navidrome's library starts somewhere else, or it writes the folder another way
        out.update({at: s["id"] for s in d.nd_songs() if (at := placed(s.get("path"), want))})
    return out


def tag_of(a):
    """One album for good: beets gives a removed album's number to the next one, but not the second it was added."""
    return "%d-%d" % (a.id, int(a.added or 0))


def by_tag(tag):
    a = D().LIB.get_album(int(tag.split("-")[0]))
    return a if a and tag_of(a) == tag else None


def called(a):
    return a.album + (" [%s]" % a.albumdisambig if a.albumdisambig else "")


def spotify(mbid):
    return len(mbid or "") == 22


# ---------------------------------------------------------------- what the folder would be called

def folder_of(aid, values):
    """beets' own answer, asked of a copy of its library that is thrown away: what stands in brackets depends on the other albums."""
    from beets.library import Library
    d = D()
    with _st["copy"]:
        path = os.fspath(d.LIB.path)
        sig = [(s.st_mtime_ns, s.st_size) for s in (os.stat(path + end) for end in ("", "-wal") if os.path.exists(path + end))]
        if sig != _st["sig"]:
            import sqlite3
            copy = os.path.join(tempfile.gettempdir(), "doctor-album-%d.db" % os.getpid())
            with contextlib.suppress(FileNotFoundError):
                os.remove(copy)
            with contextlib.closing(sqlite3.connect("file:%s?mode=ro" % quote(path), uri=True)) as a, contextlib.closing(sqlite3.connect(copy)) as b:
                a.backup(b)
            _st["lib"], _st["sig"] = Library(copy, os.fsdecode(d.LIB.directory), set_music_dir=False), sig
        lib = _st["lib"]
        try:
            with lib.transaction():
                a = lib.get_album(aid)
                a.update({k: v for k, v in values.items() if k in a._fields})
                a.store(inherit=True)
                lib._memotable = {}
                dirs = [os.path.dirname(os.fsdecode(i.destination(relative_to_libdir=True))) for i in a.items()]
                lib._connection().rollback()
        finally:
            lib._close()
    return max(set(dirs), key=dirs.count) if dirs else ""


def folders(a):
    return sorted({os.path.dirname(D().p(i.path)) for i in a.items()})


# ---------------------------------------------------------------- what it has now

def sniff(path):
    """{"side", "moves", "seconds"} of a picture, read from its header."""
    st = os.stat(path)
    key = (path, st.st_size, st.st_mtime_ns)
    if key not in _st["film"]:
        if len(_st["film"]) > 200:
            _st["film"].clear()
        _st["film"][key] = look_at(path)
    return _st["film"][key]


def look_at(path):
    from PIL import Image
    with open(path, "rb") as f:
        head = f.read(30)
        if head[:4] == b"RIFF" and head[8:16] == b"WEBPVP8X" and head[20] & 2:
            ms, at, end = 0, 12, os.path.getsize(path)
            while at + 8 <= end:                       # one ANMF a picture, each with how long it stands
                f.seek(at)
                h = f.read(24)
                if h[:4] == b"ANMF" and len(h) == 24:
                    ms += int.from_bytes(h[20:23], "little")
                at += 8 + (int.from_bytes(h[4:8], "little") + 1) // 2 * 2
            return {"side": 1 + int.from_bytes(head[24:27], "little"), "moves": True, "seconds": round(ms / 1000, 1)}
    with Image.open(path) as im:
        return {"side": max(im.size), "moves": False, "seconds": None}


def covers(folder):
    """The pictures Navidrome could take for the cover, its choice first: cover.webp, cover.jpg, any other cover, folder, front."""
    def turn(path):
        name = os.path.basename(path).lower()
        return (0 if name == "cover.webp" else 1 if name == "cover.jpg" else 2 + CARRIED.index(name.rsplit(".", 1)[0]), name)
    return sorted((c for c in D().cover_files(folder) if os.path.splitext(os.path.basename(c).lower())[0] in CARRIED), key=turn)


def picture(name, source):
    """The address of a small JPEG of a picture, made when it isn't there yet. source: a file, or the bytes of one."""
    path = home("pics", name)
    if not os.path.exists(path):
        import io
        from PIL import Image
        with _st["picture"], Image.open(io.BytesIO(source) if isinstance(source, bytes) else source) as im:
            im.draft("RGB", (SMALL, SMALL))
            im = im.convert("RGB")
            im.thumbnail((SMALL, SMALL))
            im.save(path + ".tmp", "JPEG", quality=88)
            os.replace(path + ".tmp", path)
    return "api/album/picture/" + name


def sized(path):
    return [os.path.getsize(path), os.stat(path).st_mtime_ns]


def cover_of(a, items):
    """What api/album says of the cover: what Navidrome shows, the moving one and the still one."""
    d, dirs = D(), folders(a)
    here = covers(dirs[0]) if len(dirs) == 1 else []
    out = {"shown": None, "moving": None, "still": None}
    for path in here:
        try:
            facts, mark = sniff(path), hashlib.sha1(repr((path, sized(path))).encode()).hexdigest()[:16]
            kind = "moving" if facts["moves"] else "still"
            if out[kind]:
                continue
            out[kind] = {"side": facts["side"], "bytes": os.path.getsize(path), "picture": picture("own-%s.jpg" % mark, path)}
            out[kind].update({"seconds": facts["seconds"]} if facts["moves"] else {"inside": False})
            out["shown"] = out["shown"] or kind
        except Exception as e:                         # a picture nobody can read; Navidrome goes on to the next one too
            print("album: can't read", path, e, flush=True)
    if not out["still"]:
        first = next((d.p(i.path) for i in items if os.path.isfile(d.p(i.path))), None)
        data = d.embedded_image(first)[0] if first else None
        if data:
            try:
                import io
                from PIL import Image
                with Image.open(io.BytesIO(data)) as im:
                    side = max(im.size)
                out["still"] = {"side": side, "bytes": len(data), "picture": picture("own-%s.jpg" % hashlib.sha1(data).hexdigest()[:16], data), "inside": True}
                out["shown"] = out["shown"] or "still"
            except Exception as e:
                print("album: can't read the picture in", first, e, flush=True)
    return out


def most(values):
    values = [v for v in values if v]
    return max(set(values), key=values.count) if values else None


def release_words(a, items, source=False):
    words = [a.year or None, a.label, a.country, a.get("media") or most(i.media for i in items)]
    return " · ".join(str(w) for w in ([a.get("data_source") or ("Spotify" if spotify(a.mb_albumid) else "MusicBrainz")] if source else []) + words if w)


def about(nd):
    a, _ = find(nd)
    d, items = D(), list(a.items())
    dirs = folders(a)
    source = a.get("data_source") or ("Spotify" if spotify(a.mb_albumid) else "MusicBrainz")
    with _st["lock"]:
        job = next((j for j in jobs() if j["album"] == tag_of(a) and j["state"] in ("waits", "works")), None)
        return {"ok": True, "id": nd, "aid": a.id, "title": a.album, "disambig": a.albumdisambig or "", "artist": a.albumartist, "year": a.year or None,
                "songs": len(items), "size": sum(max(d.fsize(d.p(i.path)), 0) for i in items), "format": most(i.format for i in items),
                "folder": d.rel(dirs[0]) if dirs else "", "cover": cover_of(a, items),
                "release": {"id": a.mb_albumid, "source": source, "words": release_words(a, items)} if a.mb_albumid else None,
                "imported": int(a.added or 0) or None, "how": "matched" if a.mb_albumid else "files", "job": told(job) if job else None}


def folder(nd, title, disambig):
    a, _ = find(nd)
    title, disambig = name_typed(a, title, disambig)
    now = D().rel(folders(a)[0])
    to = folder_of(a.id, {"album": title, "albumdisambig": disambig})
    return {"ok": True, "folder": to, "moves": to != now}


def name_typed(a, title, disambig):
    title = a.album if title is None else one_line(title)[:300]
    if not title:
        raise No("The album needs a title.")
    return title, (a.albumdisambig or "") if disambig is None else one_line(disambig)[:300]


# ---------------------------------------------------------------- what was found: covers

def record(kind, a, kept):
    """What the last look found for an album, or {} when it is too long ago."""
    rec = D().inbox.read_json(home(kind, tag_of(a) + ".json"), {})
    return rec if rec.get("used") or time.time() - (rec.get("looked") or 0) < kept or (kind, tag_of(a)) in _st["looks"] else {}


def save(kind, tag, rec):
    D().inbox.write_json(home(kind, tag + ".json"), rec)


def covers_found(nd):
    a, _ = find(nd)
    rec, tag = record("covers", a, COVERS_KEPT), tag_of(a)
    fresh = time.time() - (rec.get("looked") or 0) < COVERS_KEPT
    looking = ("covers", tag) in _st["looks"]
    dirs = folders(a)
    here = sorted(sized(c) for c in covers(dirs[0])) if len(dirs) == 1 else []
    used = rec.get("used") or {}
    finds = [{"key": f["key"], "name": f["name"], "source": f["source"], "artist": f["artist"], "year": f["year"], "songs": f["songs"], "moves": f["moves"],
              "side": f["side"], "still": f["still"] and "api/album/picture/" + f["still"], "film": f["film"] and "api/album/picture/" + f["film"],
              "now": bool(here) and sorted(used.get(f["key"]) or []) == here} for f in rec.get("finds") or []] if fresh or looking else []
    return {"ok": True, "looking": looking, "looked": rec.get("looked") if fresh else None, "until": int(rec["looked"] + COVERS_KEPT) if fresh else None,
            "why": rec.get("why"), "finds": finds}


def started(what, *args):
    threading.Thread(target=what, args=args, daemon=True).start()


def look(kind, a, fn, *more):
    """Has one look run in the background. They go one at a time: both ask outside."""
    key = (kind, tag_of(a))
    with _st["lock"]:
        if key in _st["looks"]:
            return
        _st["looks"].add(key)

    def go():
        D().bind_beets()
        try:
            with _st["look"]:
                fn(a.id, key[1], *more)
        except Exception as e:
            traceback.print_exc()
            rec = D().inbox.read_json(home(kind, key[1] + ".json"), {})
            save(kind, key[1], dict(rec, why="That look broke off: %s" % e))
        finally:
            _st["looks"].discard(key)
    started(go)


def script(what, q, each=None, timeout=3600):
    """Runs this file by itself, at the lowest priority. It writes JSON lines; `each` gets every one, and the last is the answer."""
    env = dict(os.environ, PATH=os.path.dirname(PY) + os.pathsep + os.environ.get("PATH", ""))
    p = subprocess.Popen([PY, os.path.abspath(__file__), what], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env=env,
                         preexec_fn=lowest)
    timer, last, rest = threading.Timer(timeout, p.kill), {}, []
    timer.start()
    try:
        p.stdin.write(json.dumps(dict(q, scripts=SCRIPTS)))
        p.stdin.close()
        for line in p.stdout:
            try:
                last = json.loads(line) if line.startswith("{") else None
            except ValueError:
                last = None
            if last is None:
                rest.append(line.rstrip())
            elif each:
                each(last)
        code = p.wait()
    finally:
        timer.cancel()
        p.stdout.close()
    if code:
        print(time.strftime("%F %T"), "album:", what, "ended with", code, "\n".join(rest[-12:]), flush=True)
        return {"ok": False, "why": "it took too long" if code == -9 else "it broke off"}
    return last or {"ok": False, "why": "it gave no answer"}


def lowest():
    os.nice(19)


def facts_of(a):
    """What fixcover wants to know of an album."""
    return {"id": str(a.id), "path": "", "albumartist": a.albumartist or "", "album": a.album or "", "year": str(a.year or ""), "albumdisambig": a.albumdisambig or "",
            "mb_albumid": a.mb_albumid or "", "mb_releasegroupid": a.mb_releasegroupid or "", "songs": len(a.items())}


def look_for_covers(aid, tag):
    path = home("covers", tag + ".json")
    a, old = by_tag(tag), D().inbox.read_json(path, {})
    if not a:
        return
    os.makedirs(home("pics", ""), exist_ok=True)
    rec = {"looked": None, "used": old.get("used") or {}, "finds": [], "why": None}

    def each(line):
        if line.get("find"):
            rec["finds"].append(line["find"])
            save("covers", tag, rec)
    save("covers", tag, rec)
    end = script("look", {"al": facts_of(a), "pics": home("pics", ""), "mark": tag + "-" + secrets.token_hex(3)}, each, 600)
    rec["why"] = end.get("why") or ("The look broke off." if not end.get("ok") else None)
    if not rec["finds"] and rec["why"] and old.get("finds"):           # nobody answered: what was found before is still true
        rec["finds"], rec["looked"] = old["finds"], old.get("looked")
    else:
        rec["looked"] = int(time.time())
        for f in old.get("finds") or []:
            for name in (f.get("still"), f.get("film")):
                if name:
                    with contextlib.suppress(OSError):
                        os.remove(home("pics", name))
    save("covers", tag, rec)


# ---------------------------------------------------------------- what was found: releases

def releases_found(nd):
    a, _ = find(nd)
    rec = record("releases", a, RELEASES_KEPT)
    keys = ("key", "percent", "artist", "title", "facts", "songs", "source", "more", "fewer", "no")
    return {"ok": True, "looking": ("releases", tag_of(a)) in _st["looks"], "looked": rec.get("looked"), "words": rec.get("words"), "why": rec.get("why"),
            "finds": [dict({k: f[k] for k in keys}, now=same_release(f["key"], a.mb_albumid)) for f in rec.get("finds") or []]}


def same_release(a, b):
    a, b = a or "", b or ""
    return a == b or bool(MBID.match(b)) and a.lower() == b.lower()


def look_for_releases(aid, tag, words):
    rec = {"looked": None, "words": words or None, "why": None, "finds": []}
    save("releases", tag, rec)
    got = helper("look", {"aid": aid, "words": words}, 600)
    if got.get("ok"):
        rec["finds"] = got["finds"]
        rec["why"] = None if any(not f["now"] for f in rec["finds"]) else "Nothing else found on MusicBrainz." if rec["finds"] else "Nothing found on MusicBrainz."
    else:
        rec["why"] = got.get("error") or "beets didn't answer."
    rec["looked"] = int(time.time())
    save("releases", tag, rec)


ROWS = (("Artist", "albumartist"), ("Title", "album"), ("Disambiguation", "albumdisambig"), ("Year", "year"), ("Label", "label"), ("Kind", "albumtype"))
UNSEEN = {"length", "data_source", "mb_albumid"}        # the release row says it, or nobody would miss it


def said(v):
    if isinstance(v, list):
        return "; ".join(str(x) for x in v) or None
    return str(v) if v not in (None, "", 0) else None


def differ(a, b):
    return bool(a or b) and said(a) != said(b)


def a_find(a, key):
    f = next((f for f in record("releases", a, RELEASES_KEPT).get("finds") or [] if f["key"] == key), None)
    if not f:
        raise No("That release isn't in the list any more. Look again.", code=404)
    if f["no"]:
        raise No("It can't be used. " + f["no"])
    return f


def changes(nd, key):
    """What would be written, as a person reads it: the album's rows, each song's title, and how many smaller things."""
    a, _ = find(nd)
    f = a_find(a, key)
    items = sorted(a.items(), key=lambda i: (i.disc or 0, i.track or 0, i.id))
    discs, rows, seen = len({i.disc for i in items}) > 1, [], set(UNSEEN)

    def row(what, old, new, song=None):
        rows.append({"what": what, "song": song, "old": said(old), "new": said(new)})
    if not same_release(f["key"], a.mb_albumid):
        row("Release", release_words(a, items, True) if a.mb_albumid else None, f["words"])
    for what, k in ROWS:
        seen.add(k)
        if k in f["album"] and differ(a.get(k), f["album"][k]):
            row(what, a.get(k), f["album"][k])
    more = {k for k, v in f["album"].items() if k not in seen and differ(a.get(k), v)}
    artists = {(said(i.artist), said(f["values"].get(str(i.id), {}).get("artist", i.artist))) for i in items}
    together = len(artists) == 1 and len(items) > 1
    for i in items:
        new = f["values"].get(str(i.id)) or {}
        name = ("Disc %d, song %d" % (i.disc, i.track) if discs else "Song %d" % i.track) if i.track else os.path.basename(D().p(i.path))
        place = lambda disc, track: "disc %s, %s" % (disc, track) if discs or (new.get("disctotal") or 1) > 1 else str(track)
        if differ(i.title, new.get("title", i.title)):
            row(name, i.title, new["title"], i.track)
        if differ(i.artist, new.get("artist", i.artist)) and not together:
            row(name + ", artist", i.artist, new["artist"], i.track)
        was, now = (i.disc or 1, i.track), (new.get("disc", i.disc) or 1, new.get("track", i.track))
        if was != now:
            row(name + ", place", place(*was), place(*now), i.track)
        more |= {k for k, v in new.items() if k not in seen | {"title", "artist", "disc", "track", "genres"} and k not in f["album"] and differ(i.get(k), v)}
    if together and differ(*artists.copy().pop()):
        row("Artist of the songs", *artists.pop())
    if "genres" in f["album"] and differ(a.get("genres"), f["album"]["genres"]):
        row("Genre", a.get("genres"), f["album"]["genres"])
    more.discard("genres")
    now = D().rel(folders(a)[0])
    stays = ["Hearts, ratings, plays, playlists, the date added"]
    if any(cover_of(a, items)[k] for k in ("moving", "still")):
        stays.append("Your cover")
    to = folder_of(a.id, f["album"])
    if f["typed"]:
        stays.append("Your disambiguation" + (", and so the folder" if to == now else ""))
    if any(i.get("lyrics") for i in items):
        stays.append("Lyrics")
    if any(i.get("bpm") or i.get("initial_key") for i in items):
        stays.append("Tempo and key")
    if a.get("albumversion") or any(i.get("subtitle") for i in items):
        stays.append("English names")
    return {"ok": True, "changes": rows, "more": len(more), "folder": {"old": now, "new": to}, "stays": stays + ["The sound: only names are written"]}


# ---------------------------------------------------------------- jobs, in line

def jobs():
    """Every job of the last 14 days, oldest first. Call it with the lock held when it is to be changed."""
    with _st["lock"]:
        if _st["jobs"] is None:
            path = home("jobs.json")
            try:
                with open(path, encoding="utf-8") as f:
                    _st["jobs"] = json.load(f)["jobs"]
            except FileNotFoundError:
                _st["jobs"] = []
        return _st["jobs"]


def note(job, **what):
    """Changes a job and writes it down, before anything is done that it speaks of."""
    with _st["lock"]:
        job.update(what)
        path = home("jobs.json")
        with open(path + ".tmp", "w", encoding="utf-8") as f:
            json.dump({"v": 1, "jobs": jobs()}, f, ensure_ascii=True, default=str)
            f.flush()
            os.fsync(f.fileno())
        os.replace(path + ".tmp", path)


def group(job):
    return "cover" if job["kind"] == "cover" else "tags"


def undoable(job):
    """Whether Undo works now: the last thing done to the album's cover, or to its names, and its old things are still there."""
    if job["state"] != "done" or job.get("undoes") or time.time() > job["until"] or not by_tag(job["album"]):
        return False
    with _st["lock"]:
        for j in jobs():
            if j is not job and j["album"] == job["album"] and group(j) == group(job):
                if j["state"] in ("waits", "works") or j["state"] == "done" and not j.get("undoes") and j["ended"] > job["ended"]:
                    return False
    if group(job) == "cover":
        return not job.get("batch") or os.path.isdir(job["batch"])
    return os.path.exists(home(job["job"], "keep.json"))


WHAT = {"cover": "the cover of %s", "name": "the new name of %s", "release": "the import of %s"}


def told(job, before=None):
    """A job as the apps get it. before: the one in front of it."""
    words = job["words"]
    if job["state"] == "waits":
        words = "Waits for " + WHAT[before["kind"]] % before["title"] if before else "Waits for the Inbox" if D().inbox._st["running"] else "Starts in a moment"
    return {"job": job["job"], "kind": job["kind"], "title": job["title"], "artist": job["artist"], "state": job["state"], "words": words,
            "album_id": job.get("album_id"), "before": job["before"], "when": int(job.get("ended") or job["when"]), "undo": undoable(job),
            "until": job.get("until") if job["state"] == "done" and not job.get("undoes") else None, "undoes": job.get("undoes"), "moving": bool(job.get("moving"))}


def all_jobs():
    with _st["lock"]:
        now = next((j for j in jobs() if j["state"] == "works"), None)
        line, before = [], now
        for j in jobs():
            if j["state"] == "waits":
                line.append(told(j, before))
                before = j
        done = sorted((j for j in jobs() if j.get("ended")), key=lambda j: -j["ended"])
        return {"ok": True, "now": told(now) if now else None, "next": line, "done": [told(j) for j in done]}


def queue(kind, a, songs, **more):
    """Puts a job in line. Two of a kind for one album at once would undo each other."""
    with _st["lock"]:
        tag = tag_of(a)
        for j in jobs():
            if j["album"] == tag and group(j) == ("cover" if kind == "cover" else "tags") and j["state"] in ("waits", "works"):
                raise No("%s already has a job in line. Wait until it is done." % a.album)
        job = {"job": secrets.token_hex(5), "kind": kind, "album": tag, "title": a.album, "artist": a.albumartist, "state": "waits", "words": "", "step": None,
               "songs": songs, "before": more.pop("before", None), "when": int(time.time()), **more}
        job["album_id"] = job["before"]
        jobs().append(job)
        note(job)
        if not (_st["worker"] and _st["worker"].is_alive()):
            _st["worker"] = threading.Thread(target=worker, daemon=True)
            _st["worker"].start()
    _st["kick"].set()
    return job


def worker():
    D().bind_beets()
    while True:
        with _st["lock"]:                              # one that was stopped in the middle first
            job = next((j for j in jobs() if j["state"] == "works"), None) or next((j for j in jobs() if j["state"] == "waits"), None)
            if job:
                _st["kick"].clear()
        if not job:
            _st["kick"].wait(600)
            _st["kick"].clear()
            continue
        run(job)
        try:
            tidy()
        except Exception:
            traceback.print_exc()


def run(job):
    try:
        if job["state"] == "waits":                    # the album may have got another number since the press
            job["before"] = job["album_id"] = album_number(shown(job)) or job["before"]
        note(job, state="works", words=job["words"] or "Starts")
        (run_cover if job["kind"] == "cover" else run_names)(job)
    except No as e:
        end(job, "failed", str(e))
    except Exception as e:
        traceback.print_exc()
        end(job, "failed", "It broke off: %s" % e)
    clear_room()
    print(time.strftime("%F %T"), "album job", job["kind"], job["title"], "→", job["state"], job["words"], flush=True)


def end(job, state, words, **more):
    now = time.time()
    if state == "done" and job.get("undoes"):
        first = next((j for j in jobs() if j["job"] == job["undoes"]), None)
        if first:
            note(first, state="undone", words="Taken back")
    note(job, state=state, words=words, ended=now, until=int(now + D().inbox.TRASH_DAYS * 86400), step=None, **more)
    D().invalidate()
    D().atlas_rebuild()


@contextlib.contextmanager
def alone(job):
    """While the library is written to: no Inbox job, and no nightly fill-in, which writes into song files too."""
    box, words = D().inbox, job["words"]
    while True:
        if not box._st["work"].acquire(timeout=0.5):
            note(job, words="Waits for the Inbox")
            box._st["work"].acquire()
        if not box.backfill_status()["running"]:
            break
        box._st["work"].release()
        note(job, words="Waits for the lyrics and tempo of new songs")
        time.sleep(5)
    try:
        note(job, words=words)
        yield
    finally:
        box._st["work"].release()


def the_album(job):
    a = by_tag(job["album"])
    if not a:
        raise No("%s isn't in the library any more as it was." % job["title"])
    return a


def helper(what, q, timeout=1800):
    """The beets half, in a process of its own."""
    env = dict(os.environ, PATH=os.path.dirname(PY) + os.pathsep + os.environ.get("PATH", ""))
    try:
        r = subprocess.run([PY, BEETS, what], input=json.dumps(q), capture_output=True, text=True, timeout=timeout, env=env)
    except (OSError, subprocess.TimeoutExpired) as e:
        return {"ok": False, "error": "beets took too long and was stopped." if isinstance(e, subprocess.TimeoutExpired) else str(e)}
    try:
        out = json.loads(r.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        out = {"ok": False, "error": "beets stopped without an answer."}
    if not out.get("ok"):
        print(time.strftime("%F %T"), "album:", what, "→", out.get("error"), (out.get("trace") or r.stderr or "")[-1500:], flush=True)
    return out


# ---------------------------------------------------------------- names and releases

def run_names(job):
    """A new name, another release, or either of them taken back: tags, Navidrome, folder, Navidrome."""
    d, back = D(), job.get("undoes")
    keep = home(back or job["job"], "keep.json")
    job["words"] = job["words"] if job["step"] else "Writing the old names back" if back else "Writing the new name" if job["kind"] == "name" else "Writing the new names"
    with alone(job):
        a = the_album(job)
        if job["step"] == "back":
            take_back(job, a, keep)
        if job["step"] in (None, "write"):
            note(job, step="write", was=called(a), dirs=job.get("dirs") or folders(a))
            if back:
                out = put_names_back(a, keep)
                if not out.get("ok"):
                    raise No("It stopped in the middle: %s Undo can be pressed again." % out.get("error"))
            else:
                with d._action_lock:
                    out = helper("write", {"aid": a.id, "keep": keep, "room": room(), "album": job["values"], "songs": job.get("each") or {}})
                if not out.get("ok"):
                    note(job, step="back", why=out.get("error"))
                    take_back(job, a, keep)
            a = the_album(job)
            note(job, step="read", files=out["songs"], unread=out.get("unread") or [], title=a.album, words="Navidrome reads the names")
            d.invalidate()
        if job["step"] == "read":
            if heard(job, a) is not None:
                note(job, step="move", words="Moving the folder")
            else:
                note(job, step="follow", stays="Navidrome didn't say in time that it has read the new names, so the folder keeps its old name.")
        if job["step"] == "move":
            paths = next((j.get("moved") for j in jobs() if j["job"] == back), None) if back else None
            with d._action_lock:
                a = the_album(job)
                out = helper("place", {"aid": a.id, "from": job["dirs"], "to": {k: v[0] for k, v in (paths or {}).items()} or None, "log": home(job["job"], "moved.jsonl")})
            if out.get("ok"):
                note(job, step="follow", moved=out["paths"], left=out["left"], folder=out["moved"], words="Navidrome looks where the folder is")
            else:
                note(job, step="follow", stays="Its folder couldn't be moved and keeps its old name: " + str(out.get("error")))
        a = the_album(job)
        got = heard(job, a) if job.get("moved") else shown(job)
        carry(job, a)
    words = {"name": "%s is now %s" % (job["was"], called(a)), "release": "%s is imported again" % a.album}[job["kind"]]
    if back:
        words = "%s is as it was before" % a.album if job["kind"] == "release" else "%s has its old name back" % called(a)
    extra = [job["stays"]] if job.get("stays") else []
    if job.get("unread"):
        extra.append("%s can't be read, so the old name is still in there." % plural(len(job["unread"]), "file"))
    if job.get("left"):
        extra.append("These stayed in the old folder: %s%s." % (", ".join(job["left"][:3]), "…" if len(job["left"]) > 3 else ""))
    end(job, "done", ". ".join([words, *[e.rstrip(".") for e in extra]]) + ("." if extra else ""), title=a.album,
        album_id=album_number(got or shown(job)) or job["before"], values=None, each=None)


def put_names_back(a, keep):
    """What keep.json holds into the files and beets again. Three times over a while: something else may have beets' library open."""
    for wait in (0, 20, 60):
        time.sleep(wait)
        with D()._action_lock:
            out = helper("back", {"aid": a.id, "keep": keep, "room": room()})
        if out.get("ok"):
            break
    return out


def take_back(job, a, keep):
    """The writing stopped. What was written goes back, and the job has failed with nothing changed."""
    out = put_names_back(a, keep)
    D().nd_rescan_async()
    if not out.get("ok"):
        note(job, half=True)                           # start() has it tried again
        raise No("It stopped in the middle, and Doctor couldn't take all of it back: %s It tries again when it next starts." % job.get("why"))
    note(job, half=False)
    raise No("Nothing was changed: %s" % job.get("why"))


def shown(job):
    """{song in Navidrome: how Navidrome has it now}."""
    ids, out = list(job["songs"].values()), {}
    if not D().nd_on():
        return out
    try:
        for n in range(0, len(ids), 50):
            out.update({s["id"]: s for s in nd_songs(id=ids[n:n + 50])})
    except Exception as e:
        print("album: Navidrome didn't answer:", e, flush=True)
    return out


def album_number(songs):
    """Navidrome's number of the album these songs are on now."""
    return most(s.get("albumId") for s in songs.values())


def as_read(song, rel, mtime_ns):
    """Whether Navidrome has read a file as it is now: at this path, and no later than this time. Its "updatedAt" is the time of the
    file it read, and a file with a later one is what its scan looks for."""
    if not song or song.get("missing") or not D().nd_matches(nfc(song.get("path")), [nfc(rel)]):
        return False
    m = re.match(r"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.(\d+))?", song.get("updatedAt") or "")
    if not m:
        return False
    at = calendar.timegm(time.strptime(m.group(1), "%Y-%m-%dT%H:%M:%S")) * 1000 + int(((m.group(2) or "") + "000")[:3])
    zone = re.search(r"([+-])(\d\d):(\d\d)$", song["updatedAt"])
    if zone:
        at -= (1 if zone.group(1) == "+" else -1) * (int(zone.group(2)) * 60 + int(zone.group(3))) * 60000
    ms = mtime_ns // 1000000
    return at >= ms if at % 1000 else at // 1000 >= ms // 1000


def heard(job, a):
    """Waits until Navidrome has every song of the job as its file is now, and asks it to look when it hasn't. What it
    has then, or None when it didn't come to that."""
    d, asked, limit = D(), 0, time.time() + NAVIDROME
    if not d.nd_on():
        return {}
    want = {}
    for i in a.items():
        path = d.p(i.path)
        if str(i.id) in job["songs"] and os.path.isfile(path):
            want[job["songs"][str(i.id)]] = (d.rel(path), os.stat(path).st_mtime_ns)
    while True:
        try:
            got = shown(job)
            if all(as_read(got.get(k), *v) for k, v in want.items()):
                return got
            if time.time() - asked > 3 and not d.subsonic("getScanStatus").get("scanStatus", {}).get("scanning"):
                asked = time.time()
                d.subsonic("startScan")
        except Exception as e:
            print("album: Navidrome didn't answer:", e, flush=True)
            time.sleep(2)
        if time.time() > limit:
            return None
        time.sleep(0.4)


def carry(job, a):
    """What Doctor knows of the files goes with them: "It's fine", and what the nightly check said, which it asks again."""
    d = D()
    now = {str(i.id): d.p(i.path) for i in a.items()}
    with d._action_lock:
        ignore = d.load_ignore()
        new, data = set(), d.health()
        for song, f in (job.get("files") or {}).items():
            if not f.get("old") or not os.path.isfile(now.get(song, "")):
                continue
            st = os.stat(now[song])
            stat = [st.st_size, int(st.st_mtime)]
            if d.fine_key(f["path"], f["old"]) in ignore:
                new.add(d.fine_key(now[song], stat))
            with d._health["lock"]:
                for book, rest in ((data.get("files") or {}, lambda v: [0, *v[3:]]), (data.get("ends") or {}, lambda v: v[2:])):
                    had = book.pop(d.rel(f["path"]), None)
                    if had and had[:2] == f["old"]:
                        book[d.rel(now[song])] = [*stat, *rest(had)]
        if new - ignore:
            d.save_ignore(ignore | new)
        d.health_save()


def name(a, songs, title, disambig, before=None):
    """A job for another title or disambiguation."""
    title, disambig = name_typed(a, title, disambig)
    values = {k: v for k, v in (("album", title), ("albumdisambig", disambig)) if v != (a.get(k) or "")}
    if not values and folder_of(a.id, {}) == D().rel(folders(a)[0]):
        raise No("Nothing to change.")
    return queue("name", a, songs, values=values, before=before)


def rename(aid, title=None, disambig=None):
    """Atlas's Rename, on the web. The same job; the page waits for it a little. (message, {"title", "disambig"} or None)."""
    d = D()
    a = d.LIB.get_album(int(aid))
    if not a:
        return "That album isn't in beets any more.", None
    if title is not None and not one_line(title):
        return "Couldn't rename: the album needs a title.", None
    after = dict(zip(("title", "disambig"), name_typed(a, title, disambig)))
    try:
        job = name(a, in_navidrome(a.items()) if d.nd_on() else {}, title, disambig)
    except OSError as e:                               # without Navidrome nobody can tell when the folder may move
        print("album: Navidrome didn't answer:", e, flush=True)
        return "Couldn't rename: Navidrome doesn't answer right now.", None
    except No as e:
        return str(e) if str(e).startswith("Nothing") else "Couldn't rename: %s" % e, after if str(e).startswith("Nothing") else None
    limit = time.time() + 40
    while job["state"] in ("waits", "works") and time.time() < limit:
        time.sleep(0.05)
    if job["state"] == "failed":
        return "Couldn't rename: " + job["words"], None
    if job["state"] == "waits" or job["step"] == "write":
        return "It is renamed as soon as Doctor is done with what it is at.", after
    if job["state"] == "works":
        return "Renamed. The folder follows once Navidrome has read the new name.", after
    msg = "Renamed." + (" beets moved the folder to match." if job.get("folder") else "") + (" " + job["stays"] if job.get("stays") else "")
    if job.get("unread"):
        msg += " beets couldn't write the new name into %s, so other apps still show the old one there." % plural(len(job["unread"]), "file")
    if job.get("left"):
        msg += " Some files stayed in the old folder: " + ", ".join(job["left"][:3]) + ("…" if len(job["left"]) > 3 else "") + "."
    return msg, after


# ---------------------------------------------------------------- covers

def run_cover(job):
    """Another cover: fetched and made in the room first, which can take minutes. Then the old ones into the trash, the new in."""
    d = D()
    if job["step"] in (None, "get"):
        note(job, step="get", words="Starts" if job.get("undoes") else "Making the moving cover" if job.get("moving") else "Getting the cover")
        if not job.get("undoes"):
            clear_room(job)
            out = script("get", {"find": job["find"], "moving": job["moving"], "out": os.path.join(room(), job["job"])})
            if not out.get("ok"):
                raise No("Nothing was changed: " + str(out.get("why") or "the cover couldn't be fetched."))
            note(job, new=out["files"])
        note(job, step="put", mark=cover_mark(job), words="Putting the old cover back" if job.get("undoes") else "Putting it in")
    with alone(job):
        if job["step"] == "put":
            with d._action_lock:
                a = the_album(job)
                folder = d.album_dir(a)
                if not folder or not d.inside_library(folder):
                    raise No("Nothing was changed: the album's songs aren't in one folder, so a cover can't be placed safely.")
                put_in(job, a, folder)
            note(job, step="show", batch=job["batch"] if job["out"] else None, words="Navidrome takes it in")
        if job["step"] == "show":
            a = the_album(job)
            looked()
            limit = time.time() + 20
            while D().nd_on() and cover_mark(job) == job["mark"] and time.time() < limit:
                time.sleep(0.3)
    words = ("The old cover of %s is back" if job.get("undoes") else "Moving cover ready: %s" if job["moving"] else "%s has a new cover") % a.album
    end(job, "done", words, title=a.album, album_id=album_number(shown(job)) or job["before"])


def put_in(job, a, folder):
    """Every cover that is there goes into one trash batch and the new ones take their place. Undo is the same, with what is in
    the batch of the first job as the new ones. Done twice, it does what was left to do."""
    d, back = D(), job.get("undoes")
    first = next((j for j in jobs() if j["job"] == back), None) if back else None
    if not job.get("batch"):
        if back:
            old = first.get("batch")
            new = [[path, os.path.basename(path)] for path in d.inbox.batch_files(old)] if old else []
        else:
            new = job["new"]
        label = "cover %s - %s" % (a.albumartist, a.album)
        gone = d.cover_files(folder)
        batch = d.new_batch(label)
        d.inbox.stamp(batch, label, "cover", job=job["job"])
        note(job, batch=batch, out=[os.path.basename(p) for p in gone], new=new, art=os.path.basename(d.p(a.artpath)) if a.artpath else None, rel=d.rel(folder))
    ways = [(os.path.join(folder, n), os.path.join(job["batch"], job["rel"], n)) for n in job["out"]] + [(src, os.path.join(folder, n)) for src, n in job["new"]]
    try:
        for src, to in ways:
            if os.path.isfile(src) and not os.path.exists(to):
                os.makedirs(os.path.dirname(to), exist_ok=True)
                d.intake.move_any(src, to)
        names = [name for _, name in job["new"]]
        art = first["art"] if first else next((n for n in names if n != "cover.webp"), names[0])
        a.artpath = os.fsencode(os.path.join(folder, art)) if art and os.path.isfile(os.path.join(folder, art)) else None
        a.store()
    except Exception as e:
        traceback.print_exc()
        for src, to in reversed(ways):
            if os.path.isfile(to) and not os.path.exists(src):
                d.intake.move_any(to, src)
        if not d.inbox.batch_files(job["batch"]):
            shutil.rmtree(job["batch"], ignore_errors=True)
        raise No("Nothing was changed: %s" % e)
    if not job["out"]:                                 # there was none
        shutil.rmtree(job["batch"], ignore_errors=True)
    if first and first.get("batch"):
        shutil.rmtree(first["batch"], ignore_errors=True)
    d.clear_finding(a.id, "cover")
    if not back:
        tag = tag_of(a)
        rec = d.inbox.read_json(home("covers", tag + ".json"), {})
        rec.setdefault("used", {})[job["find"]["key"]] = [sized(os.path.join(folder, n)) for n in names]
        save("covers", tag, rec)


def cover_mark(job):
    """What Navidrome tells an album's pictures apart by. It is in the number it gives the cover (al-…_mark), and comes up to some seconds
    after its look (4 in tests/navidrome/album.sh). Until then the old number already brings the new picture, and an app that asks
    would keep that under the wrong one: so a cover is only done once the mark is another."""
    d = D()
    try:
        return d.nd_api("GET", "/api/album/" + quote(job["before"], safe="")).get("imageHash") if d.nd_on() and job["before"] else None
    except Exception as e:
        print("album: Navidrome didn't answer:", e, flush=True)
        return None


def looked():
    """Has Navidrome look, and waits until that look is over: when none was running, the next one that ends began after now. A cover
    that isn't taken in yet is at Navidrome's next look, so nothing depends on it."""
    d, last, limit = D(), None, time.time() + 60
    while d.nd_on() and time.time() < limit:
        try:
            st = d.subsonic("getScanStatus").get("scanStatus", {})
            if not st.get("scanning"):
                if last is None:
                    last = st.get("lastScan") or ""
                    d.subsonic("startScan")
                elif (st.get("lastScan") or "") != last:
                    return
        except Exception as e:
            print("album: Navidrome didn't answer:", e, flush=True)
            time.sleep(2)
        time.sleep(0.2)


def clear_room(job=None):
    """What was being made and never put in: this job's, or that of every job that is over. A song's spare copy stays."""
    with _st["lock"]:
        at_work = [j["job"] for j in jobs() if j["state"] == "works" and j is not job]
    for name in os.listdir(room()):
        if name != ".ndignore" and not name.startswith("safe") and not any(name.startswith(j) for j in at_work):
            with contextlib.suppress(OSError):
                os.remove(os.path.join(room(), name))


def undo(jid):
    with _st["lock"]:
        job = next((j for j in jobs() if j["job"] == jid), None)
        if not job:
            raise No("That was too long ago to undo.")
        if not undoable(job):
            if job["state"] == "undone":
                raise No("That is undone already.")
            if job.get("undoes"):
                raise No("An Undo can't be undone.")
            if any(j["album"] == job["album"] and group(j) == group(job) and j["state"] in ("waits", "works") for j in jobs()):
                raise No("%s already has a job in line. Wait until it is done." % job["title"])
            raise No("That can't be undone any more." if job["state"] != "done" or time.time() > job["until"] else
                     "Something else was done to the album since. Undo that first." if by_tag(job["album"]) else "That album isn't in the library any more as it was.")
        return queue(job["kind"], by_tag(job["album"]), job["songs"], undoes=jid, moving=job.get("moving"), before=job["album_id"])


def restore(batch):
    """Restore on a cover's trash batch: the same as Undo. None when no job knows it."""
    job = next((j for j in list(jobs()) if j.get("batch") and os.path.realpath(j["batch"]) == os.path.realpath(batch)), None)
    if not job:
        return None
    if job.get("undoes"):
        return "Refused: this cover was taken out by an Undo. Choose it again in the album's settings."
    try:
        undo(job["job"])
    except No as e:
        return "Refused: %s" % e
    return "The old cover of %s is on its way back." % job["title"]


def tidy():
    """Once a job is over: what is older than Undo goes, and what was found for albums long ago."""
    now = time.time()
    with _st["lock"]:
        old = [j for j in jobs() if j.get("ended") and now - j["ended"] > D().inbox.TRASH_DAYS * 86400 + 3600]
        for j in old:
            shutil.rmtree(os.path.dirname(home(j["job"], "x")), ignore_errors=True)
            jobs().remove(j)
        if old:
            note({})
    wanted = set()
    for kind, kept in (("covers", COVERS_KEPT), ("releases", RELEASES_KEPT)):
        for name in os.listdir(os.path.dirname(home(kind, "x"))):
            path = home(kind, name)
            if now - os.path.getmtime(path) > max(kept, 7 * 86400) and (kind, name[:-5]) not in _st["looks"]:
                os.remove(path)
            elif kind == "covers" and name.endswith(".json"):
                wanted |= {f.get(k) for f in D().inbox.read_json(path, {}).get("finds") or [] for k in ("still", "film")}
    for name in os.listdir(os.path.dirname(home("pics", "x"))):
        if name not in wanted and now - os.path.getmtime(home("pics", name)) > COVERS_KEPT:
            os.remove(home("pics", name))


def start():
    """Goes on with what was in line, and with a job that was stopped in the middle."""
    with _st["lock"]:
        for j in jobs():
            if j.get("half"):
                note(j, state="works", step="back", ended=None)
        waiting = [j for j in jobs() if j["state"] in ("waits", "works")]
        _st["worker"] = threading.Thread(target=worker, daemon=True)
        _st["worker"].start()
    if waiting:
        print("album: %s in line from before" % plural(len(waiting), "job"), flush=True)


# ---------------------------------------------------------------- what the apps ask

def get(path, query):
    """(status, answer) of a GET below api/album/: an object, or the bytes of a JPEG."""
    q = {k: v[0] for k, v in parse_qs(query, keep_blank_values=True).items()}
    parts = path.split("/")
    try:
        if parts[0] == "jobs" and len(parts) == 1:
            return 200, all_jobs()
        if parts[0] == "picture" and len(parts) == 2:
            if re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{1,200}\.jpg", parts[1]) and os.path.isfile(home("pics", parts[1])):
                with open(home("pics", parts[1]), "rb") as f:
                    return 200, f.read()
            raise No("That picture isn't there any more.", "gone", 404)
        what = {1: lambda: about(parts[0]), 2: {"songs": lambda: whole(parts[0]),
                                                "folder": lambda: folder(parts[0], q.get("title"), q.get("disambig")), "covers": lambda: covers_found(parts[0]),
                                                "releases": lambda: releases_found(parts[0]), "changes": lambda: changes(parts[0], q.get("key"))}.get(parts[-1])}.get(len(parts))
        if not what:
            raise No("Doctor doesn't know that.", "unknown", 404)
        return 200, what()
    except No as e:
        return e.code, {"ok": False, "why": e.why, "msg": str(e)}


def action(f):
    """(ok, message, {more}) of a press."""
    op = f.get("op")
    try:
        if op == "album_set_undo":
            job = undo(f.get("job"))
            return True, "On its way back.", {"job": told(job)}
        a, songs = find(f.get("id"))
        if op == "album_set_covers":
            look("covers", a, look_for_covers)
            return True, "Looking on Apple Music and MusicBrainz.", {"looking": True}
        if op == "album_set_releases":
            look("releases", a, look_for_releases, one_line(f.get("words"))[:500])
            return True, "Looking on MusicBrainz.", {"looking": True}
        if op == "album_set_name":
            job = name(a, songs, f.get("title"), f.get("disambig"), f["id"])
            return True, "%s is being renamed." % a.album, {"job": told(job)}
        if op == "album_set_cover":
            find_ = next((x for x in record("covers", a, COVERS_KEPT).get("finds") or [] if x["key"] == f.get("key")), None)
            if not find_:
                raise No("That cover isn't in the list any more. Look again.")
            moving = f.get("moving") in ("1", "true", "yes")
            if moving and not find_["moves"]:
                raise No("That one doesn't move.")
            if not D().album_dir(a):
                raise No("The album's songs aren't in one folder, so a cover can't be placed safely.")
            job = queue("cover", a, songs, find=find_, moving=moving, before=f["id"])
            return True, "The moving cover is being made on the NAS." if moving else "The cover is being fetched.", {"job": told(job)}
        if op == "album_set_release":
            r = a_find(a, f.get("key"))
            if set(r["values"]) != {str(i.id) for i in a.items()}:
                raise No("The album has other songs now than when Doctor looked. Look again.")
            job = queue("release", a, songs, values=r["album"], each=r["values"], release=r["key"], before=f["id"])
            return True, "%s is being imported again." % a.album, {"job": told(job)}
        return False, "Unknown action.", {}
    except No as e:
        return False, str(e), {"why": e.why}


# ---------------------------------------------------------------- by itself: asking outside, and making a cover

def say(**what):
    print(json.dumps(what), flush=True)


def look_outside(q):
    """Apple Music's editions of an album (at most 8) and MusicBrainz's own cover, each with a small picture as soon as it is there.
    Apple gets the artist's and the album's name, and its own numbers."""
    import fixcover as fc
    al, why = q["al"], []
    al["mb_albumid"], al["mb_releasegroupid"] = al["mb_albumid"] or "", al["mb_releasegroupid"] or ""

    def kept(data, name):
        if not data or fc.kind(data) != ".jpg":
            return None
        name = re.sub(r"[^A-Za-z0-9._-]", "", "%s-%s.jpg" % (q["mark"], name))
        with open(os.path.join(q["pics"], name), "wb") as f:
            f.write(data)
        return name
    search, failed = fc.ac.search_albums, []

    def searching(*how):
        try:
            return search(*how)
        except Exception:
            failed.append(how)
            raise
    fc.ac.search_albums = searching
    try:
        eds = fc.editions(al, names_only=True)[0]
    except Exception as e:
        eds = []
        failed.append(e)
        print(e, flush=True)
    if failed and not eds:
        why.append("Apple Music didn't answer.")
    for e in eds:
        key = "%s-%s" % (e["sf"], e["id"])
        try:
            still = kept(fc.apple_picture(e["art"], SMALL), key + "-still")
        except Exception as x:
            print(key, x, flush=True)
            still = None
        try:
            film = kept(fc.apple_picture(e["film"], SMALL), key + "-film") if e["moves"] else None
        except Exception as x:
            print(key, x, flush=True)
            film = None
        if e["art"].get("url"):
            say(find={"key": key, "name": e["name"], "source": "Apple Music", "artist": e["artist"], "year": e["year"] or None, "songs": e["songs"], "moves": e["moves"],
                      "side": fc.side_of(e["art"]), "still": still, "film": film, "apple": {"id": e["id"], "sf": e["sf"], "art": e["art"]}})
    for what, i in fc.caa_places(al):
        try:
            r = fc.caa_picture(what, i, "-500")
            if r.status_code == 404:
                continue
            r.raise_for_status()
            still = kept(r.content, what + "-still")
            if still:
                own = what == "release"
                say(find={"key": "mb-" + i, "name": "This release" if own else "Another release of it", "source": "MusicBrainz", "artist": al["albumartist"],
                          "year": al["year"] if own and al["year"] not in ("", "0") else None, "songs": al["songs"] if own else None, "moves": False,
                          "side": caa_side(fc, what, i), "still": still, "film": None, "caa": [what, i]})
                break
        except Exception as e:
            why.append("MusicBrainz's Cover Art Archive didn't answer.")
            print(e, flush=True)
            break
    say(ok=True, why=" ".join(why) or None)


def caa_side(fc, what, i):
    """How large the archive's own picture is, from its first bytes. None when they don't say."""
    import cover_upgrade as cu
    try:
        r = fc.caa_picture(what, i, "", headers={"Range": "bytes=0-262143"}, stream=True)
        r.raise_for_status()
        with tempfile.NamedTemporaryFile() as f:
            f.write(next(r.iter_content(262144), b""))
            f.flush()
            info = cu.image_info(f.name)
        r.close()
        return min(max(info[:2]), fc.LARGEST) if info else None
    except Exception as e:
        print(e, flush=True)
        return None


def fetch(q):
    """The cover of one find, as large as there is one up to 4000 px, and the moving one as fixanimcover makes it: under 18 MB, or
    Navidrome shows an empty picture."""
    import argparse
    import fixcover as fc
    f, files = q["find"], []
    if f.get("apple"):
        data = fc.apple_picture(f["apple"]["art"])
    else:
        r = fc.caa_picture(*f["caa"], "")
        if r.status_code != 200 or not fc.kind(r.content):
            r = fc.caa_picture(*f["caa"])
        r.raise_for_status()
        data = r.content
    ext = fc.kind(data or b"")
    if not ext:
        return say(ok=False, why="%s didn't give the cover." % f["source"])
    still = q["out"] + "-still" + ext
    with open(still, "wb") as fh:
        fh.write(data)
    from PIL import Image
    Image.MAX_IMAGE_PIXELS = None
    with Image.open(still) as im:
        if max(im.size) > fc.LARGEST or len(data) > 18 * 1048576:      # somebody's scan: no player wants that
            im = im.convert("RGB")
            im.thumbnail((fc.LARGEST, fc.LARGEST))
            os.remove(still)
            ext, still = ".jpg", q["out"] + "-still.jpg"
            im.save(still, "JPEG", quality=95)
        else:
            im.load()                                                  # all of it came
    files.append([still, "cover" + ext])
    if q["moving"]:
        import cover_upgrade as cu
        how = dict(zip(fc.ENCODE[1::2], fc.ENCODE[2::2]))
        args = argparse.Namespace(max_mb=18, max_size=int(how["--max-size"]), fps=int(how["--fps"]), quality=int(how["--quality"]), debug=True)
        tmp, info = q["out"] + "-film.webp", None
        for url, w, h, codecs in cu.pick_attempts(cu.motion_sources(f["apple"]["id"], fc.ac.get_token(), f["apple"]["sf"]) or [], args.max_size):
            res, large = cu.encode_fit(url, w, tmp, args)
            info = cu.image_info(tmp) if res.returncode == 0 and os.path.exists(tmp) else None
            if info and info[2]:
                break
            print("%dx%d %s: %s" % (w, h, codecs, "too large" if large else (res.stderr or "")[-400:]), flush=True)
            info = None
            if large:
                return say(ok=False, why="the moving cover doesn't fit under 18 MB, and Navidrome shows none that is larger than 20.")
        if not info:
            return say(ok=False, why="Apple's moving cover couldn't be made into one Navidrome shows.")
        files.append([tmp, "cover.webp"])
    say(ok=True, files=files)


if __name__ == "__main__" and sys.argv[1:2] in (["look"], ["get"]):
    asked = json.loads(sys.stdin.read())
    sys.path.insert(0, asked["scripts"])
    {"look": look_outside, "get": fetch}[sys.argv[1]](asked)
