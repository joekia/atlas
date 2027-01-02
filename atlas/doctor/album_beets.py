#!/usr/bin/env python3
"""An album's settings (albumset1): what doctor_album.py has done with the same beets, config and plugins as an import.
One command per process, like atlas_beets.py, whose setup this uses:

  album_beets.py look    {"aid", "words"?}
      The releases the album could be, by its tags, by "Artist - Album", or by a link. Each with what would be written: "album" for the
      album, "songs" for each song. Nothing is written.
  album_beets.py write   {"aid", "album": {field: value}, "songs": {song: {field: value}}, "keep": file, "room": folder}
      Those values into the files, where they are, and into beets. What was there is in "keep" before the first file is touched.
  album_beets.py back    {"aid", "keep": file, "room": folder}
      What "keep" holds goes back. Only what the writing changed: words or a key that came since stay.
  album_beets.py place   {"aid", "from": [folder], "to": {song: path} or null, "log": file}
      The files to where beets' paths say (or to "to"), with the cover and whatever else is in the folder.

The question comes as JSON on stdin; the last line of stdout is one JSON object with "ok". Every command can be given again after
it was stopped in the middle, and then finishes.

Why not beets' own import or mbsync: an import has the covers, the words, the tempo and the genres fetched again (fetchart, embedart,
lyrics, autobpm, lastgenre, genrecap, engtitles and the hook for the moving cover all run in one), and would take the album for a copy
of itself. mbsync runs none of them, but writes every field beets knows into the file, takes out tags beets has no value for, and
puts MusicBrainz's spelling over the disambiguation and the English names Joey typed. Here only the fields that differ are
written, and no event is sent that a plugin listens to.
"""
import base64
import io
import json
import os
import sys
import time
import traceback

import atlas_beets as ab                       # beside this file; from here on stdout carries only the answer
from doctor_intake import copy_plain

SORTS = (("artist", "artist_sort"), ("artists", "artists_sort"), ("albumartist", "albumartist_sort"), ("albumartists", "albumartists_sort"))
STAYS = {"lyrics", "bpm", "initial_key", "albumversion", "subtitle", "data_url"}      # never taken from a release
# What belongs to one edition. A release that says nothing of it doesn't keep the last one's.
EDITION = ("label", "catalognum", "barcode", "asin", "country", "media", "disctitle", "albumstatus", "language", "script", "releasegroupdisambig",
           "mb_releasegroupid", "mb_releasetrackid", "mb_workid", "track_alt")
MOST = 8                # releases in a list
APART = 10              # seconds: a song that is further off than this and called otherwise is another song
PICTURES = ("metadata_block_picture", "coverart", "coverartmime", "covr", "apic", "pic")


# ---------------------------------------------------------------- a file's own tags, as they are

def raw(path):
    """{name: what it holds} of every tag in a file except pictures, in a form that can be written down and compared."""
    import mutagen
    from mutagen._vorbis import VComment
    from mutagen.id3 import ID3
    from mutagen.mp4 import MP4Tags
    tags, out = mutagen.File(path).tags, {}
    if tags is None:
        return out
    if isinstance(tags, VComment):
        for k, v in tags:
            if k.lower() not in PICTURES:
                out.setdefault(k.lower(), []).append([k, v])
    elif isinstance(tags, ID3):
        for k, frame in tags.items():
            if k.split(":")[0].lower() not in PICTURES:
                box, f = ID3(), io.BytesIO()
                box.add(frame)
                box.save(f, v1=0, v2_version=4, padding=lambda info: 0)
                out[k] = base64.b64encode(f.getvalue()).decode()
    elif isinstance(tags, MP4Tags):
        for k, v in tags.items():
            if k not in PICTURES:
                out[k] = {"list": [atom(x) for x in v]} if isinstance(v, list) else {"one": atom(v)}
    else:
        raise ValueError("Doctor can't keep the old tags of this kind of file")
    return out


def atom(v):
    if isinstance(v, bytes):                     # MP4FreeForm
        return {"b": base64.b64encode(v).decode(), "kind": int(getattr(v, "dataformat", 1)), "v": int(getattr(v, "version", 0))}
    return {"t": list(v)} if isinstance(v, tuple) else {"x": v}


def put_raw(tags, name, was):
    """One tag as raw() found it; None takes it out."""
    from mutagen._vorbis import VComment
    from mutagen.id3 import ID3
    from mutagen.mp4 import AtomDataType, MP4FreeForm
    if isinstance(tags, VComment):
        tags[:] = [(k, v) for k, v in tags if k.lower() != name] + [(k, v) for k, v in was or []]
    elif isinstance(tags, ID3):
        if name in tags:
            del tags[name]
        if was:
            for frame in ID3(io.BytesIO(base64.b64decode(was))).values():
                tags.add(frame)
    else:
        def made(a):
            if "b" in a:
                try:
                    kind = AtomDataType(a["kind"])
                except ValueError:
                    kind = a["kind"]
                return MP4FreeForm(base64.b64decode(a["b"]), dataformat=kind, version=a["v"])
            return tuple(a["t"]) if "t" in a else a["x"]
        if was is None:
            tags.pop(name, None)
        else:
            tags[name] = [made(a) for a in was["list"]] if "list" in was else made(was["one"])


def differs(before, now):
    """{tag: [before, now]} of what isn't the same; None is not there."""
    return {k: [before.get(k), now.get(k)] for k in {*before, *now} if before.get(k) != now.get(k)}


def opened(path):
    from beets import config
    return ab.open_tags(path, config["id3v23"].get(bool))


def save(f, path, room):
    """Write a file's tags where the file is: a new file would be new in Navidrome too ("date added"). Mostly they fit where the old
    ones were. When they don't, everything behind them has to be pushed along, and a stop in the middle of that would cost
    the song: then a copy waits in the room until it is done (mend puts it back)."""
    def pad(info):
        if info.padding >= 0 and f.type in ("flac", "mp3", "aac", "alac"):
            return info.padding
        guard(path, room)
        return max(4096, info.get_default_padding())
    f.save(padding=pad, **({"v23_sep": None} if f.type == "mp3" and f.id3v23 else {}))
    release(room)


def guard(path, room):
    safe, st = os.path.join(room, "safe"), os.stat(path)
    with open(safe + ".json", "w") as fh:
        json.dump({"path": os.fsencode(path).hex(), "ns": st.st_mtime_ns}, fh)
    copy_plain(path, safe + ".tmp")
    os.replace(safe + ".tmp", safe)


def release(room):
    for name in ("safe", "safe.json", "safe.tmp"):
        try:
            os.remove(os.path.join(room, name))
        except FileNotFoundError:
            pass


def mend(room):
    """A file that was being written when Doctor was stopped gets its bytes back, in the same file."""
    import shutil
    safe = os.path.join(room, "safe")
    if os.path.isfile(safe):
        with open(safe + ".json") as fh:
            was = json.load(fh)
        path = os.fsdecode(bytes.fromhex(was["path"]))
        if os.path.isfile(path):
            with open(safe, "rb") as a, open(path, "r+b") as b:
                shutil.copyfileobj(a, b, 1 << 20)
                b.truncate()
            os.utime(path, ns=(was["ns"], was["ns"]))
            print("mended", path)
    release(room)


# ---------------------------------------------------------------- writing, and back

def album_of(lib, q):
    alb = lib.get_album(int(q["aid"]))
    if alb is None:
        ab.fail("That album isn't in the beets library any more.")
    items = sorted(alb.items(), key=lambda i: (i.disc or 0, i.track or 0, i.id))
    if not items:
        ab.fail("That album has no songs in beets.")
    return alb, items


def holds(model, name):
    """[whether it is there, what it is]: a field of its own can be empty, one that was added can also be missing."""
    return [name in model._fields or name in model.keys(), model.get(name)]


def put_back(model, name, was):
    there, value = was
    if there:
        model[name] = value
    elif name in model.keys():
        del model[name]


def same(a, b):
    return a == b or not a and not b


def as_left(model, name, left):
    """Whether a field is still as the writing left it. An empty one comes back from the library as another kind of empty."""
    return left is None or same(model.get(name), left[1])


def written(path, obj):
    with open(path + ".tmp", "w") as fh:
        json.dump(obj, fh, default=str)
        fh.flush()
        os.fsync(fh.fileno())
    os.replace(path + ".tmp", path)


def read(path):
    try:
        with open(path) as fh:
            return json.load(fh)
    except FileNotFoundError:
        return None


def stat(path):
    st = os.stat(path)
    return [st.st_size, int(st.st_mtime)]


def told(lib, items, keep):
    """What Doctor wants to know of each song: where it is, and its size and time before and now."""
    out = {}
    for i in items:
        path = ab.text(os.fsdecode(i.path))
        was = (keep["songs"].get(str(i.id)) or {}).get("stat")
        out[str(i.id)] = {"path": path, "old": was, "new": stat(path) if os.path.isfile(path) else None}
    return out


def cmd_write(q):
    config, lib = ab.setup(wait=60)
    from beets.library import Item
    ab.english_fields(config)
    mend(q["room"])
    alb, items = album_of(lib, q)
    plan = {str(i.id): {**q["album"], **((q.get("songs") or {}).get(str(i.id)) or {})} for i in items}
    keep, unread = read(q["keep"]), []
    if keep is None:
        keep = {"v": 1, "aid": alb.id, "album": {k: holds(alb, k) for k in q["album"]}, "songs": {}}
        for i in items:
            path, tags = os.fsdecode(i.path), None
            if os.path.isfile(path):
                try:
                    tags = raw(path)
                except Exception as ex:                     # beets and Navidrome can't read it either
                    print("can't read", path, ex)
            keep["songs"][str(i.id)] = {"path": path, "stat": stat(path) if os.path.isfile(path) else None,
                                        "fields": {k: holds(i, k) for k in plan[str(i.id)]}, "tags": tags}
        written(q["keep"], keep)
    for i in items:
        song, path = keep["songs"].get(str(i.id)) or {}, os.fsdecode(i.path)
        if song.get("tags") is None:
            unread.append(os.path.basename(path))
            continue
        want, f, changed = plan[str(i.id)], opened(path), False
        for k in f.sorted_fields():
            if k in want and k in Item._media_fields and not same(getattr(f, k), want[k]):
                if want[k] is None or want[k] == "" or want[k] == []:
                    delattr(f, k)
                else:
                    setattr(f, k, want[k])
                changed = True
        if changed:
            save(f, path, q["room"])
    for i in items:
        song = keep["songs"].get(str(i.id)) or {}
        if song.get("tags") is not None:
            song["diff"] = differs(song["tags"], raw(os.fsdecode(i.path)))
    with lib.transaction():
        for i in items:
            i.update(plan[str(i.id)])
            if i.path and os.path.isfile(os.fsdecode(i.path)):
                i.mtime = i.current_mtime()
            i.store()
            song = keep["songs"].get(str(i.id))
            if song:
                song["now"] = {k: holds(i, k) for k in plan[str(i.id)]}
        alb.update(q["album"])
        alb.store(inherit=False)
        keep["now"] = {k: holds(alb, k) for k in q["album"]}
    written(q["keep"], keep)
    ab.done({"ok": True, "songs": told(lib, items, keep), "unread": unread})


def cmd_back(q):
    config, lib = ab.setup(wait=60)
    ab.english_fields(config)
    mend(q["room"])
    alb, items = album_of(lib, q)
    keep = read(q["keep"])
    if not keep:                                       # it was stopped before anything was written
        ab.done({"ok": True, "songs": {}, "nothing": True})
    before = {str(i.id): stat(os.fsdecode(i.path)) if os.path.isfile(os.fsdecode(i.path)) else None for i in items}
    for i in items:
        song, path = keep["songs"].get(str(i.id)) or {}, os.fsdecode(i.path)
        if song.get("tags") is None or not os.path.isfile(path):
            continue
        now = raw(path)
        back = {k: old for k, (old, new) in (song.get("diff") or differs(song["tags"], now)).items() if now.get(k) == new and new != old}
        if back:
            f = opened(path)
            if f.mgfile.tags is None:
                f.mgfile.add_tags()
            for k, old in back.items():
                put_raw(f.mgfile.tags, k, old)
            save(f, path, q["room"])
    with lib.transaction():
        for i in items:
            song = keep["songs"].get(str(i.id)) or {}
            for k, was in (song.get("fields") or {}).items():
                if as_left(i, k, (song.get("now") or {}).get(k)):
                    put_back(i, k, was)
            if os.path.isfile(os.fsdecode(i.path)):
                i.mtime = i.current_mtime()
            i.store()
        for k, was in keep["album"].items():
            if as_left(alb, k, (keep.get("now") or {}).get(k)):
                put_back(alb, k, was)
        alb.store(inherit=False)
    out = told(lib, items, keep)
    for k, song in out.items():
        song["old"] = before.get(k)
    ab.done({"ok": True, "songs": out})


def cmd_place(q):
    """Like beets' own move, with the name of every file written down before it goes."""
    config, lib = ab.setup(wait=60)
    from beets import util
    alb, items = album_of(lib, q)
    to, log = q.get("to") or {}, {}
    try:
        with open(q["log"]) as fh:
            for line in fh:
                e = json.loads(line)
                log.setdefault(e["song"], [e["from"], e["to"]])[1] = e["to"]
    except FileNotFoundError:
        pass
    for i in items:                                    # moved, and stopped before beets was told
        went = log.get(str(i.id))
        if went and not os.path.isfile(os.fsdecode(i.path)) and os.path.isfile(went[1]):
            i.path = os.fsencode(went[1])
            i.store()
    with open(q["log"], "a") as fh:
        for i in items:
            path = os.fsdecode(i.path)
            if not os.path.isfile(path) or lib.directory not in util.ancestry(i.path):
                continue
            dest = to.get(str(i.id))
            if not dest or dest != path and os.path.exists(dest):
                dest = os.fsdecode(i.destination())
            if dest == path:
                continue
            if not (os.path.exists(dest) and os.path.samefile(path, dest)):
                dest = os.fsdecode(util.unique_path(os.fsencode(dest)))
            fh.write(json.dumps({"song": str(i.id), "from": path, "to": dest}) + "\n")
            fh.flush()
            log.setdefault(str(i.id), [path, dest])[1] = dest
            util.mkdirall(os.fsencode(dest))
            i.move_file(os.fsencode(dest))
            i.store()
    dirs = sorted({os.path.dirname(os.fsdecode(i.path)) for i in items})
    carried, left = [], []
    old = [d for d in q["from"] if d not in dirs]
    if len(old) == 1 and len(dirs) == 1 and os.path.isdir(old[0]):
        art = os.fsdecode(alb.artpath) if alb.artpath else ""
        rest = [e for e in sorted(os.listdir(old[0])) if e not in ab.CLUTTER]
        busy = any(os.path.isdir(os.path.join(old[0], e)) or os.path.splitext(e)[1].lower() in ab.AUDIO_EXT for e in rest)
        for e in rest:
            src, dst = os.path.join(old[0], e), os.path.join(dirs[0], e)
            if src != art and busy or os.path.isdir(src) or os.path.exists(dst):
                left.append(e)
            else:
                ab.move_any(src, dst)
                carried.append(e)
    for d in old:
        if os.path.isdir(d):
            util.prune_dirs(os.fsencode(d), lib.directory, clutter=ab.CLUTTER)      # only what is empty
    if alb.artpath and not os.path.isfile(os.fsdecode(alb.artpath)) and len(dirs) == 1:
        here = os.path.join(dirs[0], os.path.basename(os.fsdecode(alb.artpath)))
        if os.path.isfile(here):
            alb.artpath = os.fsencode(here)
            alb.store()
    ab.done({"ok": True, "moved": bool(old), "dirs": dirs, "from": q["from"], "carried": carried, "left": left, "paths": log})


# ---------------------------------------------------------------- releases

def tidy_genres():
    """What genrecap does with an import's genres, when it is switched on."""
    from beets import plugins
    cap = next((p for p in plugins.find_plugins() if getattr(p, "name", "") == "genrecap"), None)
    return cap.clean if cap else lambda genres: genres


def plain(s):
    return "".join(c for c in (s or "").casefold() if c.isalnum())


def taken(data, has, tidy, other, disambig):
    """What of a release's facts goes onto something that is here (a song or the album)."""
    out = {k: v for k, v in data.items() if k not in STAYS}
    if out.get("genres") and not (genres := tidy(out["genres"])):
        del out["genres"]
    elif "genres" in out:
        out["genres"] = genres
    for name, sort in SORTS:                           # English names of artists are in there, and Joey's own
        if sort in out and has.get(sort) and out.get(name) == has.get(name):
            del out[sort]
    if disambig is not None:
        out["albumdisambig"] = disambig
    english = has.get("subtitle")                      # "爱人错过 Somewhere In Time": the second half has a tag of its own here
    if english and has.get("title") and plain(out.get("title")) == plain(has["title"] + english):
        del out["title"]
    if other:
        out.update({k: None for k in EDITION if not out.get(k) and has.get(k)})
    return out


def another(item, track):
    """Why a song can't be this track, or None."""
    apart = ab.seconds_apart(item, track)
    if apart is not None and apart > APART and not ab.same_title(item.get("title"), getattr(track, "title", None)):
        return "“%s” is not on it." % (item.get("title") or os.path.basename(os.fsdecode(item.path)))
    return None


def facts(info, songs=True):
    media = info.media
    if media and (info.mediums or 1) > 1:
        media = "%d × %s" % (info.mediums, media)
    n = len(info.tracks)
    return " · ".join(str(x) for x in (info.year, info.label, info.country, media, "%d song%s" % (n, "" if n == 1 else "s") if songs else None) if x)


def cmd_look(q):
    config, lib = ab.setup()
    from beets.autotag import match as amatch
    from beets.autotag.source import Source
    config["import"]["timid"] = True                   # the one it has, and the others too
    ab.english_fields(config)
    alb, items = album_of(lib, q)
    source, words, how = Source.from_items(items), ab.one_line(q.get("words")), {}
    if words:
        rid = ab.release_id(words)
        artist, _, name = words.replace(" – ", " - ").replace(" — ", " - ").partition(" - ")
        if rid:
            how = {"search_ids": [rid]}
        elif "://" in words:
            ab.fail("That doesn't look like a MusicBrainz release or a Spotify album.")
        else:
            how = {"search_artist": artist, "search_name": name} if name else {"search_artist": alb.albumartist or source.artist, "search_name": words}
    cands, _ = amatch.tag_album(source, **how)
    tidy, out = tidy_genres(), []
    for m in list(cands)[:MOST]:
        info, n = m.info, len(m.info.tracks)
        now = ab.same_release(info.album_id, alb.mb_albumid)
        fewer = n < len(items)
        no = "It has fewer songs than the album here." if fewer else next((why for i, t in m.mapping.items() if (why := another(i, t))), None)
        # A disambiguation Joey typed stays. One that is the last release's own goes with it.
        own = [c.info.albumdisambig for c in cands if ab.same_release(c.info.album_id, alb.mb_albumid)]
        typed = alb.albumdisambig if alb.albumdisambig and not (own and own[0] == alb.albumdisambig) else None
        out.append({"key": info.album_id, "percent": ab.pct(m.distance), "artist": info.artist, "title": info.album, "facts": facts(info),
                    "words": " · ".join(x for x in (info.data_source or "MusicBrainz", facts(info, False)) if x),
                    "source": info.data_source or "MusicBrainz", "songs": n, "more": len(m.extra_tracks), "fewer": fewer, "no": no, "now": now,
                    "typed": bool(typed), "album": taken(info.item_data, alb, tidy, not now, typed or (info.albumdisambig or "")),
                    "values": {} if no else {str(i.id): taken(data, i, tidy, not now, typed or (info.albumdisambig or "")) for i, data in m.merged_pairs}})
    ab.done({"ok": True, "finds": out, "at": int(time.time())})


def main():
    try:
        q = json.loads(sys.stdin.read() or "{}")
        {"look": cmd_look, "write": cmd_write, "back": cmd_back, "place": cmd_place}[sys.argv[1]](q)
    except SystemExit:
        raise
    except Exception as ex:
        ab.fail(str(ex) or ex.__class__.__name__, trace=traceback.format_exc()[-2000:])


if __name__ == "__main__":
    main()
