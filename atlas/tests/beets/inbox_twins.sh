#!/bin/sh
# Two albums by one artist under one name, with real beets and Doctor's own code, run by tools/nas-check.sh inside a
# throwaway copy of Doctor's container (no network). /doctor holds doctor/ from the repo.
# Dec 22: the Inbox folder "green album" (Weezer, 2001) came in with "Replace the copy you have", and the whole 1994
# album went to the trash with the one song of the 2001 one, because both are "Weezer" by Weezer.
#  - Replace, Merge and Skip only touch a copy of the same album; the other album of that name stays as it is
#  - with only the other album in the library the folder is ready, and beets doesn't skip it either
#  - another edition of the same album is still a copy
#  - more than one copy to replace: nothing happens until each was named (year, number of songs) and agreed to
#  - without MusicBrainz's word (files imported as they are): another year and other songs make another album
# Prints one line per check, exits 1 if any failed.
set -e
T=$(mktemp -d)
mkdir -p $T/plugins $T/review $T/data
cat > $T/plugins/twinsource.py <<'PY'
import json, os
from beets.autotag.hooks import AlbumInfo, TrackInfo
from beets.metadata_plugins import MetadataSourcePlugin

RELEASES = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "releases.json")))


class TwinSourcePlugin(MetadataSourcePlugin):
    def _album(self, rid):
        r = RELEASES[rid]
        n = len(r["titles"])
        tracks = [TrackInfo(title=t, index=i, medium=1, medium_index=i, medium_total=n, length=1.0,
                            track_id="%s-%d" % (rid, i), artist=r["artist"]) for i, t in enumerate(r["titles"], 1)]
        return AlbumInfo(tracks, album=r["album"], album_id=rid, artist=r["artist"], artist_id="a-" + r["artist"],
                         year=r["year"], original_year=r["original"], releasegroup_id=r["rg"], mediums=1,
                         albumdisambig=r["note"], data_source="MusicBrainz")

    def candidates(self, items, artist, album, va_likely):
        return [self._album(k) for k, r in RELEASES.items() if r["artist"] == artist and r["album"] == album]

    def item_candidates(self, item, artist, title):
        return []

    def album_for_id(self, album_id):
        return self._album(album_id) if album_id in RELEASES else None

    def track_for_id(self, track_id):
        return None
PY
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: [$T/plugins]
plugins: [twinsource]
original_date: yes
import:
  write: yes
  copy: yes
  quiet: yes
paths:
  default: \$albumartist/(\$year) \$album%aunique{}/\$track \$title
CFG
ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/silence.flac
echo '{}' > $T/plugins/releases.json
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls >/dev/null 2>&1
PATH=/usr/local/bin:/usr/bin:/bin BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review \
DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake DOCTOR_QUARANTINE=$T/quarantine DOCTOR_SLSKD_DONE=$T/complete \
DOCTOR_PY=/venv/bin/python ND_USER= /venv/bin/python - "$T" <<'PY'
import importlib.util, json, os, shutil, sys
import mutagen
T = sys.argv[1]
sys.path.insert(0, "/doctor")
spec = importlib.util.spec_from_file_location("library_doctor", "/doctor/library_doctor.py")
ld = importlib.util.module_from_spec(spec)
sys.modules["__main__"] = ld          # the inbox and intake reach Doctor through __main__
spec.loader.exec_module(ld)
inbox = ld.inbox
bad = 0
def check(name, ok, detail=""):
    global bad
    bad += not ok
    print("  %s %s%s" % ("ok  " if ok else "FAIL", name, "" if ok else "  " + str(detail)))

BLUE = ["My Name", "No One", "The World", "Buddy"]          # the 1994 album
GREEN = ["Dont Let Go", "Photograph", "Hash Pipe", "Island"]     # the 2001 album, same artist, same name
RELEASES = {}
def release(artist, titles, year, rg, note="", original=None):
    rid = "%08d-0000-4000-8000-000000000000" % (len(RELEASES) + 1)
    RELEASES[rid] = {"artist": artist, "album": artist, "titles": titles, "year": year, "original": original or year,
                     "rg": rg, "note": note}
    with open(os.path.join(T, "plugins", "releases.json"), "w") as f:
        json.dump(RELEASES, f)
    return rid

def folder(name, artist, titles, year=None, only=None, sub="", **tags):
    """An Inbox folder: a self-titled album's songs (only: just these track numbers)."""
    d = os.path.join(T, "review", name, sub)
    os.makedirs(d, exist_ok=True)
    for i, t in enumerate(titles, 1):
        if only and i not in only:
            continue
        p = os.path.join(d, "%02d.flac" % i)
        shutil.copy(os.path.join(T, "silence.flac"), p)
        f = mutagen.File(p)
        f.update(dict({"album": artist, "albumartist": artist, "artist": artist, "title": t, "tracknumber": str(i)},
                      **({"date": str(year)} if year else {}), **tags))
        f.save()
    return name

def look(name):
    """beets' lookup, saved, and read back the way the Inbox page reads it: (entry, albums, state)."""
    inbox._st["list"] = (0, None)
    e = inbox.entry(inbox.key_of(name))
    inbox.do_lookup(e)
    rec = inbox.lookup_of(e)
    return e, (rec.get("result") or {}).get("albums") or [], inbox.state_of(e, rec, inbox.best_of(rec))

def dups_of(album, rid):
    return sorted(d["id"] for c in album["candidates"] if c["info"]["id"] == rid for d in c["dups"])

def run(name, choices, dup, **more):
    inbox._st["list"] = (0, None)
    return inbox.run_import(dict({"key": inbox.key_of(name), "choices": choices, "dup": dup}, **more))

def bring(name, choice):
    """Into the library whatever is there already."""
    look(name)
    before = {a.id for a in ld.LIB.albums()}
    msg = run(name, ["0=" + choice], "keep")
    new = [a.id for a in ld.LIB.albums() if a.id not in before]
    if len(new) != 1:
        raise SystemExit("couldn't set up %s: %s" % (name, msg))
    return new[0]

def songs(aid):
    a = ld.LIB.get_album(aid)
    return sorted(i.title for i in a.items() if os.path.exists(os.fsdecode(i.path))) if a else None
def mine(artist):
    """The albums of an artist in the library: how many songs each has, by year."""
    return sorted((a.year, len(songs(a.id))) for a in ld.LIB.albums() if a.albumartist == artist)
def waiting(name):
    d = os.path.join(T, "review", name)
    return sum(f.endswith(".flac") for _, _, fs in os.walk(d) for f in fs)
def replaced():
    """The songs in the newest trash batch of replaced albums."""
    b = next((b for b in inbox.api_bin()["batches"] if b["origin"] == "replace"), None)
    return sorted(os.path.basename(f)[3:-5] for f in inbox.batch_files(inbox.batch_path(b["id"])) if f.endswith(".flac")) if b else []

print("  Replace, with the 1994 album and one song of the 2001 one in the library")
blue, green = release("Rep", BLUE, 1994, "rg-rep-blue"), release("Rep", GREEN, 2001, "rg-rep-green")
b_id = bring(folder("rep blue", "Rep", BLUE, 1994), blue)
g_id = bring(folder("rep one", "Rep", GREEN, 2001, only=[4]), green)
e, albums, state = look(folder("green album", "Rep", GREEN, 2001))
check("the copies named are the 2001 album's only", dups_of(albums[0], green) == [g_id], dups_of(albums[0], green))
check("  and for the 1994 match, the 1994 album only", dups_of(albums[0], blue) == [b_id], dups_of(albums[0], blue))
msg = run("green album", ["0=" + green], "replace")
check("the 1994 album is still there, all its songs with it", songs(b_id) == sorted(BLUE), (songs(b_id), msg))
check("  the one song of the 2001 album is in the trash, nothing else", replaced() == ["Island"], replaced())
check("  the whole 2001 album is in", mine("Rep") == [(1994, 4), (2001, 4)] and "The copy you had is in the trash" in msg, (mine("Rep"), msg))
msg = inbox.run_undo({"hid": inbox.history()[-1]["id"]})
check("  Undo: the one song is back, the folder is back, the 1994 album untouched",
      mine("Rep") == [(1994, 4), (2001, 1)] and waiting("green album") == 4 and songs(b_id) == sorted(BLUE), (mine("Rep"), msg))

print("  Skip, or nothing asked: only the 1994 album in the library")
blue, green = release("Ski", BLUE, 1994, "rg-ski-blue"), release("Ski", GREEN, 2001, "rg-ski-green")
b_id = bring(folder("ski blue", "Ski", BLUE, 1994), blue)
e, albums, state = look(folder("ski green", "Ski", GREEN, 2001))
check("no copy is named, and the folder is ready", dups_of(albums[0], green) == [] and state == "ready", (dups_of(albums[0], green), state))
queued = []
real_queue, inbox.queue = inbox.queue, lambda job: queued.append(job) or job
msg = inbox.action({"op": "inbox_import_best", "_multi": {"keys": [e["key"]]}})
inbox.queue = real_queue
check("  Import all ready takes it", len(queued) == 1, msg)
msg = inbox.run_import(queued[0]) if queued else "not queued"
check("  and beets doesn't skip it for the 1994 album's name", mine("Ski") == [(1994, 4), (2001, 4)] and msg.startswith("Imported"), (mine("Ski"), msg))
e, albums, state = look(folder("ski again", "Ski", GREEN, 2001))
check("the same album once more is a copy", state == "dupe" and len(dups_of(albums[0], green)) == 1, (state, dups_of(albums[0], green)))
msg = run("ski again", ["0=" + green], "skip")
check("  Skip leaves it in the Inbox and says why", "you already have this album" in msg and msg.startswith("Couldn't import")
      and waiting("ski again") == 4 and mine("Ski") == [(1994, 4), (2001, 4)], (msg, mine("Ski")))

print("  Merge, with the 1994 album and part of the 2001 one in the library")
blue, green = release("Mer", BLUE, 1994, "rg-mer-blue"), release("Mer", GREEN, 2001, "rg-mer-green")
b_id = bring(folder("mer blue", "Mer", BLUE, 1994), blue)
g_id = bring(folder("mer part", "Mer", GREEN, 2001, only=[1, 2]), green)
look(folder("mer green", "Mer", GREEN, 2001, only=[2, 3, 4]))
msg = run("mer green", ["0=" + green], "merge")
check("the missing songs go into the 2001 album, the 1994 one doesn't count as a second copy",
      msg.startswith("Added 2 songs to Mer – Mer") and songs(g_id) == sorted(GREEN), (msg, songs(g_id)))
check("  the 1994 album is untouched", songs(b_id) == sorted(BLUE) and mine("Mer") == [(1994, 4), (2001, 4)], mine("Mer"))
folder("mer only", "Mer", ["Other %d" % i for i in range(1, 5)], 2008)
red = release("Mer", ["Other %d" % i for i in range(1, 5)], 2008, "rg-mer-red")
look("mer only")
msg = run("mer only", ["0=" + red], "merge")
check("  Merge with no copy of the album to merge into: it comes in on its own", mine("Mer") == [(1994, 4), (2001, 4), (2008, 4)], (msg, mine("Mer")))

print("  Two editions of one album")
std = release("Edi", GREEN, 2001, "rg-edi")
dlx = release("Edi", GREEN + ["Bonus 1", "Bonus 2"], 2021, "rg-edi", "deluxe", original=2001)
jpn = release("Edi", GREEN + ["I Do"], 2002, "rg-edi", "Japan", original=2001)
s_id = bring(folder("edi std", "Edi", GREEN, 2001), std)
e, albums, state = look(folder("edi deluxe", "Edi", GREEN + ["Bonus 1", "Bonus 2"], 2021))
check("another edition is still a copy", dups_of(albums[0], dlx) == [s_id] and state == "dupe", (dups_of(albums[0], dlx), state))
msg = run("edi deluxe", ["0=" + dlx], "skip")
check("  Skip skips it", "you already have this album" in msg and waiting("edi deluxe") == 6, msg)
msg = run("edi deluxe", ["0=" + dlx], "replace")
check("  Replace replaces it", mine("Edi") == [(2001, 6)] and replaced() == sorted(GREEN), (msg, mine("Edi"), replaced()))
bring(folder("edi japan", "Edi", GREEN + ["I Do"], 2002), jpn)
e, albums, state = look(folder("edi third", "Edi", GREEN, 2001))
ids = dups_of(albums[0], std)
check("two copies of it: both are named", len(ids) == 2, ids)
ask = {"op": "inbox_import", "key": e["key"], "dup": "replace", "_multi": {"choice": ["0=" + std]}}
msg = inbox.action(ask)
check("  Replace without a yes to both: names each with its year and songs, does nothing",
      msg.startswith("Error") and "Edi – Edi (2001, 6 songs)" in msg and "Edi – Edi (2001, 5 songs)" in msg
      and not inbox._st["jobs"], msg)
check("  the same from the job itself", "6 songs" in run("edi third", ["0=" + std], "replace") and waiting("edi third") == 4
      and mine("Edi") == [(2001, 5), (2001, 6)], mine("Edi"))
msg = run("edi third", ["0=" + std], "replace", replace=[str(ids[0])])
check("  and with a yes to one of the two", "6 songs" in msg and mine("Edi") == [(2001, 5), (2001, 6)], msg)
msg = inbox.action(dict(ask, _multi={"choice": ["0=" + std], "replace": [str(i) for i in ids]}))
job = inbox._st["jobs"].pop() if inbox._st["jobs"] else {}
check("  named and agreed to: it goes ahead", msg.startswith("Importing") and inbox.run_import(job).startswith("Imported")
      and mine("Edi") == [(2001, 4)] and len(replaced()) == 11, (msg, mine("Edi"), replaced()))

print("  Files imported as they are: their own tags and titles decide")
a_id = bring(folder("asi blue", "Asi", BLUE, 1994), "asis")
e, albums, state = look(folder("asi green", "Asi", GREEN, 2001))
check("another year and other songs: another album", albums[0]["asisDups"] == [], albums[0]["asisDups"])
msg = run("asi green", ["0=asis"], "skip")
check("  it comes in beside the first", mine("Asi") == [(1994, 4), (2001, 4)] and songs(a_id) == sorted(BLUE), (msg, mine("Asi")))
e, albums, state = look(folder("asi reissue", "Asi", BLUE, 2019))
check("another year, the same songs: a copy (a reissue)", [d["id"] for d in albums[0]["asisDups"]] == [a_id], albums[0]["asisDups"])
e, albums, state = look(folder("asi undated", "Asi", ["New %d" % i for i in range(4)]))
check("no year to go by: Doctor asks, as before", len(albums[0]["asisDups"]) == 2, albums[0]["asisDups"])
e, albums, state = look(folder("asi tagged", "Asi", BLUE, 1994, musicbrainz_releasegroupid="rg-x"))
check("a release group on one side only says nothing", [d["id"] for d in albums[0]["asisDups"]] == [a_id], albums[0]["asisDups"])

print("  Both albums in one Inbox folder")
blue, green = release("Box", BLUE, 1994, "rg-box-blue"), release("Box", GREEN, 2001, "rg-box-green")
folder("box", "Box", BLUE, 1994, sub="1994")
e, albums, state = look(folder("box", "Box", GREEN, 2001, sub="2001"))
pick = ["%d=%s" % (a["n"], blue if a["dir"] == "1994" else green) for a in albums]
check("two albums, neither of them a copy", len(albums) == 2 and state == "ready", (len(albums), state))
msg = run("box", pick, "skip")
check("  both come in", mine("Box") == [(1994, 4), (2001, 4)], (msg, mine("Box")))
three = release("Box", ["Red %d" % i for i in range(1, 5)], 2008, "rg-box-red")
folder("box 2", "Box", GREEN, 2001, sub="2001")
e, albums, state = look(folder("box 2", "Box", ["Red %d" % i for i in range(1, 5)], 2008, sub="2008"))
msg = run("box 2", ["%d=%s" % (a["n"], green if a["dir"] == "2001" else three) for a in albums], "skip")
check("one you have and one you don't, with Skip: the new one comes in, the other stays in the Inbox",
      mine("Box") == [(1994, 4), (2001, 4), (2008, 4)] and waiting("box 2") == 4 and "1 album(s) in the folder skipped" in msg, (msg, mine("Box")))
check("  the history says why", [s["why"] for s in inbox.history()[-1]["skipped"]] == ["you already have this album, so it was skipped"],
      inbox.history()[-1]["skipped"])
twice = release("Two", BLUE, 1994, "rg-two")
folder("two", "Two", BLUE, 1994, sub="cd")
e, albums, state = look(folder("two", "Two", BLUE, 1994, sub="web"))
msg = run("two", ["%d=%s" % (a["n"], twice) for a in albums], "skip")
check("the same album twice in a folder: one comes in, the other stays", len(albums) == 2 and mine("Two") == [(1994, 4)]
      and waiting("two") == 4, (len(albums), msg, mine("Two")))
sys.exit(1 if bad else 0)
PY
