#!/bin/sh
# An album's settings (doctor/doctor_album.py, album_beets.py): another name, and importing it again as another release, with real beets,
# Doctor's own code and API and a stand-in Navidrome (album_here.py), run by tools/nas-check.sh inside a throwaway copy of Doctor's container
# (no network). The releases come from a test plugin. What a real Navidrome does is tests/navidrome/album.sh.
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
export T
. /src/tests/beets/album_songs.sh
/venv/bin/python - <<'PY'
import os, re, time
from album_here import LIB, T, album, albums, ask, check, done, everything, folder, ld, nd, number, over, press, until, wrong
from mediafile import MediaFile
nd.scan()
low, same1 = album("Low Tide"), next(a for a in ld.LIB.albums() if a.album == "Same" and a.year == 2001)
sid = {s["title"]: s["id"] for s in nd.songs.values()}
ids = lambda: {t: next((s["id"] for s in nd.songs.values() if s["title"] == t and not s["missing"]), None) for t in sid}
low_id = number(low)

print("-- what it is")
code, a = ask("api/album/" + low_id)
check("an album by Navidrome's number: title, songs, format, folder, release", code == 200 and (a["title"], a["disambig"], a["artist"], a["year"], a["songs"], a["folder"])
      == ("Low Tide", "my own words", "Kites", 1999, 4, "Kites/(1999) Low Tide") and a["release"]["id"] == "fake-old" and a["how"] == "matched" and a["size"] > 1000 and a["job"] is None, a)
check("  the picture inside the songs is the cover when the folder has none", a["cover"]["shown"] == "still" and a["cover"]["still"]["inside"] and a["cover"]["still"]["side"] == 90 and a["cover"]["moving"] is None, a["cover"])
code, pic = ask(a["cover"]["still"]["picture"])
check("  and comes as a JPEG", code == 200 and pic[:3] == b"\xff\xd8\xff", (code, pic[:20]))
code, a = ask("api/album/nobody")
check("a number Navidrome doesn't have: 404, gone", code == 404 and a["why"] == "gone" and not a["ok"], a)
nd.top = "deep/library/"
check("Navidrome's folder may start above beets'", ask("api/album/" + low_id)[1]["aid"] == low.id)
nd.top = ""
moved = next(s for s in nd.songs.values() if s["album"] == "Solo")
was, moved["albumId"] = moved["albumId"], low_id
code, a = ask("api/album/" + low_id)
check("two albums of beets under one number: 404, two, and nothing is guessed", code == 404 and a["why"] == "two", a)
moved["albumId"] = was
nd.up = False
code, a = ask("api/album/" + low_id)
check("Navidrome away: 503", code == 503 and a["why"] == "navidrome", a)
nd.up = True
check("an address nobody knows, and a picture that isn't there", ask("api/album/" + low_id + "/other")[0] == 404 and ask("api/album/picture/x.jpg")[0] == 404 and ask("api/album/picture/..%2Fjobs.json")[0] == 404)

print("-- every song of its release (wholealbum1)")
code, a = ask("api/album/" + low_id + "/songs")
check("no release of MusicBrainz's: it says so", code == 200 and (a["state"], a["release"], a["rows"], a["aid"]) == ("none", None, [], low.id), a)
pattern, ld.albumset.MBID = ld.albumset.MBID, re.compile("fake-old$")
have = sorted(low.items(), key=lambda i: (i.disc, i.track))
ld.mb_cache()["fake-old"] = {"v": 2, "media": [{"position": 1, "format": "CD", "tracks": [
    {"id": "x%d" % n, "pos": n, "number": str(n), "title": t, "length": 1000, "artist": "Kites", "rec": None, "video": False} for n, t in enumerate([i.title for i in have] + ["Not here"], 1)]}]}
code, a = ask("api/album/" + low_id + "/songs")
ld.albumset.MBID = pattern
ld.mb_cache().pop("fake-old")
check("  with one: each of its songs by Navidrome's number, and the one that is missing", code == 200 and a["state"] == "known"
      and [(r["title"], r["song"]) for r in a["rows"]] == [(i.title, sid[i.title]) for i in have] + [("Not here", None)] and not a["others"], a)

print("-- what its folder would be called")
before = everything(low)
code, a = ask("api/album/%s/folder?title=High+Tide&disambig=" % low_id)
check("the folder for another title", code == 200 and a == {"ok": True, "folder": "Kites/(1999) High Tide", "moves": True}, a)
a = ask("api/album/%s/folder?title=Low+Tide&disambig=x" % low_id)[1]
check("a disambiguation that no twin needs doesn't move it", a == {"ok": True, "folder": "Kites/(1999) Low Tide", "moves": False}, a)
a = ask("api/album/%s/folder?title=Same&disambig=blue+album" % number(same1))[1]
check("where the year tells two of a name apart, beets writes it as it does", a["folder"].startswith("Kites/(2001) Same"), a)
t = time.time()
ask("api/album/%s/folder?title=Another" % low_id)
check("no title: 400, and asking changed nothing", ask("api/album/%s/folder?title=+" % low_id)[0] == 400 and not wrong(before, everything(low)), wrong(before, everything(low)))

print("-- another name")
for extra in ("cover.webp", "booklet.pdf"):
    open(os.path.join(LIB, folder(low), extra), "w").close()
before, scans = everything(low), len(nd.seen)
code, a = press("album_set_name", id=low_id, title="High Tide", disambig="other words")
check("a job, with its number", code == 200 and a["ok"] and a["job"]["kind"] == "name" and len(a["job"]["job"]) == 10, a)
job = over((code, a))
low = album("High Tide")
check("it is done, and says so", job["state"] == "done" and job["words"] == "Low Tide [my own words] is now High Tide [other words]" and job["undo"], job)
check("Navidrome read the names where the files were, and then the folder moved",
      ["Kites/(1999) Low Tide" in s[0] and "High Tide" in s[1] for s in nd.seen[scans:]][:2] == [True, False] and "Kites/(1999) High Tide" in nd.seen[-1][0], nd.seen[scans:])
check("every song is the song it was, and the album has another number", ids() == sid and job["before"] == low_id and job["album_id"] == number(low) != low_id, (ids(), job))
after = everything(low)
check("the same files, with the new name in each and nothing else changed", all(after[i.id][3] == before[i.id][3] and after[i.id][2] == before[i.id][2] for i in low.items())
      and all(MediaFile(os.fsdecode(i.path)).album == "High Tide" and MediaFile(os.fsdecode(i.path)).albumdisambig == "other words" for i in low.items())
      and all(len(set(after[i.id][1]) ^ set(before[i.id][1])) in (2, 4) for i in low.items()), {i.id: set(after[i.id][1]) ^ set(before[i.id][1]) for i in low.items()})
check("the moving cover and the booklet went with it", {"cover.webp", "booklet.pdf"} <= set(after["inside"]), after["inside"])
check("the old number is gone, the new one is the album", ask("api/album/" + low_id)[0] == 404 and ask("api/album/" + number(low))[1]["title"] == "High Tide")
code, a = press("album_set_name", id=number(low), title="High Tide", disambig="other words")
check("the same again: nothing to change", code == 400 and a["msg"] == "Nothing to change.", a)
for i in low.items():                                  # a word and a key that came since
    m = MediaFile(os.fsdecode(i.path)); m.lyrics = "Words that came later"; m.save(); i.lyrics = "Words that came later"; i.store()
job = over(press("album_set_undo", job=job["job"]))
back = everything(album("Low Tide"))
later = {k: v for k, v in wrong(before, back).items() if k != "album"}
check("Undo: the names, the folder and every other tag are as they were", job["state"] == "done" and job["words"] == "Low Tide [my own words] has its old name back" and back["folder"] == before["folder"]
      and back["inside"] == before["inside"] and not wrong(before["album"], back["album"]) and ids() == sid and number(album("Low Tide")) == low_id, (job, wrong(before["album"], back["album"])))
check("  but words that came since stay", all("Words that came later" in repr(v[1][1]) and len(set(v[0][1]) ^ set(v[1][1])) <= 2 for v in later.values()) and len(later) == 4, later)
code, a = press("album_set_undo", job=job["job"])
check("an Undo can't be undone", code == 400 and a["msg"] == "An Undo can't be undone.", a)
first = next(j for j in ask("api/album/jobs")[1]["done"] if j["job"] == job["undoes"])
check("the first job says it was taken back", first["state"] == "undone" and not first["undo"] and press("album_set_undo", job=first["job"])[1]["msg"] == "That is undone already.", first)

print("-- when Navidrome doesn't read it")
low = album("Low Tide")
before = everything(low)
nd.reads = False
job = over(press("album_set_name", id=low_id, title="High Tide"))
check("the folder stays, and the job says why", job["state"] == "done" and folder(album("High Tide")) == "Kites/(1999) Low Tide" and "so the folder keeps its old name" in job["words"], job)
nd.reads = True
nd.scan()
job = over(press("album_set_name", id=number(album("High Tide")), title="High Tide"))
check("pressed again later, with the same name: only the folder follows", job["state"] == "done" and folder(album("High Tide")) == "Kites/(1999) High Tide" and ids() == sid, job)
for _ in range(2):
    j = next(j for j in ask("api/album/jobs")[1]["done"] if j["undo"] and j["kind"] == "name")
    job = over(press("album_set_undo", job=j["job"]))
check("both taken back, the last one first", job["state"] == "done" and not wrong(before, everything(album("Low Tide"))) and ids() == sid, (job, wrong(before, everything(album("Low Tide")))))

print("-- what else it could be")
low = album("Low Tide")
check("nothing looked up yet", ask("api/album/%s/releases" % low_id)[1] == {"ok": True, "looking": False, "looked": None, "words": None, "why": None, "finds": []}, ask("api/album/%s/releases" % low_id))
check("a look is started", press("album_set_releases", id=low_id)[1]["looking"] is True)
found = until(lambda: (r := ask("api/album/%s/releases" % low_id)[1])["looked"] and r)
by = {f["key"]: f for f in found["finds"]}
check("the releases, each with what tells them apart", {"fake-old", "fake-new", "fake-short", "fake-other"} <= set(by) and by["fake-new"]["facts"] == "2009 · Deep Water · JP · CD · 5 songs"
      and by["fake-new"]["more"] == 1 and by["fake-new"]["title"] == "Low Tide (Remastered)" and by["fake-new"]["percent"] > 30, found)
check("the one it is now is marked", by["fake-old"]["now"] and not by["fake-new"]["now"], by)
check("fewer songs than here: it says so", by["fake-short"]["fewer"] and by["fake-short"]["no"] == "It has fewer songs than the album here.", by["fake-short"])
check("other songs under those numbers: it says which", not by["fake-other"]["fewer"] and by["fake-other"]["no"] == "“Alpha” is not on it.", by["fake-other"])
code, a = press("album_set_release", id=low_id, key="fake-short")
check("a release with fewer songs is refused with the reason", code == 400 and a["msg"] == "It can't be used. It has fewer songs than the album here.", a)
code, c = ask("api/album/%s/changes?key=fake-new" % low_id)
rows = {(r["what"]): (r["old"], r["new"]) for r in c["changes"]}
check("what would change, in words", code == 200 and rows["Release"][1] == "FakeSource · 2009 · Deep Water · JP · CD" and rows["Title"] == ("Low Tide", "Low Tide (Remastered)") and rows["Year"] == ("1999", "2009")
      and rows["Label"] == ("Old Water", "Deep Water") and rows["Song 1"] == ("Alpha", "Alpha (2009)") and rows["Song 2, place"] == ("2", "3") and "Disambiguation" not in rows, c)
check("  the folder, and what stays", c["folder"] == {"old": "Kites/(1999) Low Tide", "new": "Kites/(2009) Low Tide (Remastered)"} and {"Your cover", "Your disambiguation", "Lyrics", "Tempo and key", "English names"} <= set(c["stays"])
      and c["more"] > 0, c)
check("a release nobody listed", ask("api/album/%s/changes?key=x" % low_id)[0] == 404)
check("asking changed nothing", not wrong(before, everything(low)))

print("-- import it again")
open(T + "/heard", "w").close()
scans = len(nd.seen)
job = over(press("album_set_release", id=low_id, key="fake-new"))
new = album("Low Tide (Remastered)")
after = everything(new)
m = {i.title: MediaFile(os.fsdecode(i.path)) for i in new.items()}
one = m.get("Alpha (2009)")
check("done, and every song is the song it was", job["state"] == "done" and job["words"] == "Low Tide (Remastered) is imported again" and [next((s["id"] for s in nd.songs.values() if s["path"] == os.path.join(folder(new), f) and not s["missing"]), None) for f in sorted(
      f for f in after["inside"] if f[0] == "0")] == [sid["Alpha"], sid["Charlie"], sid["Bravo"], sid["Delta"]], (job, after["inside"], nd.songs))
check("the tags are the release's", one and (one.album, one.year, one.label, one.country, one.mb_albumid, one.mb_trackid, one.track, one.tracktotal) == ("Low Tide (Remastered)", 2009, "Deep Water", "JP", "fake-new", "n1", 1, 5), m)
check("lyrics, tempo, key, English names, pictures and your disambiguation stay", one and "later" in one.lyrics and one.bpm == 120 and one.initial_key == "Am" and one.albumdisambig == "my own words"
      and (after[low_first := min(k for k in after if isinstance(k, int))][2] == before[low_first][2]) and {"cover.webp", "booklet.pdf"} <= set(after["inside"]) and "Second name" in repr(after[low_first][1]), after)
check("a tag nobody knows stays too", "MY_OWN_TAG=kept" in "".join(repr(v[1]) for k, v in after.items() if isinstance(k, int)).replace("', '", "=").upper().replace("KEPT", "kept"), after[low_first])
check("what only the old release had is gone", one and not one.barcode and new.get("barcode") in (None, ""), one and one.barcode)
check("beets has it: the release, the date it was added, its own fields", new.mb_albumid == "fake-new" and new.added == before["album"]["added"] and new.get("mine") == "kept" and new.get("data_source") == "FakeSource", after["album"])
check("no plugin of an import was asked for anything", open(T + "/heard").read() == "", open(T + "/heard").read())
check("first the names, then the folder", ["Kites/(1999) Low Tide" in s[0] and "Low Tide (Remastered)" in s[1] for s in nd.seen[scans:]][:2] == [True, False], nd.seen[scans:])
job = over(press("album_set_undo", job=job["job"]))
check("Undo: every tag, file name, folder and field is as it was", job["state"] == "done" and job["words"] == "Low Tide is as it was before" and not wrong(before, everything(album("Low Tide"))), (job, wrong(before, everything(album("Low Tide")))))
check("  and so are Navidrome's songs and the album's number", ids() == sid and number(album("Low Tide")) == low_id)

print("-- look with words")
press("album_set_releases", id=low_id, words="Other Kites - Far Away")
found = until(lambda: (r := ask("api/album/%s/releases" % low_id)[1])["looked"] and r["words"] and r)
check("by artist and album, beside the one it has", found["words"] == "Other Kites - Far Away" and {f["key"]: f["now"] for f in found["finds"]} == {"fake-far": False, "fake-old": True}, found)
press("album_set_releases", id=low_id, words="https://example.org/release/1")
found = until(lambda: (r := ask("api/album/%s/releases" % low_id)[1])["looked"] and r["words"] != "Other Kites - Far Away" and r)
check("a link to somewhere else: it says so", found["finds"] == [] and found["why"] == "That doesn't look like a MusicBrainz release or a Spotify album.", found)

print("-- one at a time, and not while the Inbox works")
ld.inbox._st["work"].acquire()
a1 = press("album_set_name", id=low_id, title="Lower Tide")
until(lambda: (ask("api/album/jobs")[1]["now"] or {}).get("words") == "Waits for the Inbox", 10)
a2 = press("album_set_name", id=number(album("Solo")), title="Duet")
a3 = press("album_set_name", id=low_id, title="Lowest Tide")
j = ask("api/album/jobs")[1]
check("while the Inbox works it waits, and the next one waits for it", j["now"]["words"] == "Waits for the Inbox" and [x["words"] for x in j["next"]] == ["Waits for the new name of Low Tide"], j)
check("a second job for the same album is refused", a3[0] == 400 and "already has a job in line" in a3[1]["msg"], a3)
check("the album says what it is at", ask("api/album/" + low_id)[1]["job"]["job"] == a1[1]["job"]["job"])
ld.inbox._st["work"].release()
check("then both are done, in line", over(a1)["state"] == "done" and over(a2)["state"] == "done" and album("Lower Tide") and album("Duet"))
for x in (a2, a1):
    over(press("album_set_undo", job=x[1]["job"]["job"]))

print("-- when the files can't be written")
low = album("Low Tide")
before = everything(low)
open(T + "/break", "w").write("write 3")                     # the third file breaks off while it is written
job = over(press("album_set_name", id=low_id, title="High Tide"))
check("what was written is taken back, and the job says nothing was changed", job["state"] == "failed" and job["words"].startswith("Nothing was changed:") and not wrong(before, everything(album("Low Tide"))) and not job["undo"],
      (job, wrong(before, everything(album("Low Tide")))))
os.remove(T + "/break")
check("Navidrome's songs are the same ones after all of this", ids() == sid, (ids(), sid))
done()
PY
