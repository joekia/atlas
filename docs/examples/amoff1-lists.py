"""AudioMuse's mixes in Navidrome, for amoff1-install.sh and amoff1-rollback.sh. Runs inside Doctor's container, which has
the Navidrome login. Only the playlists Doctor itself lists as AudioMuse's (moodlists.json) are ever touched.

  save     prints them with their songs, as JSON
  delete   reads that JSON on stdin and deletes exactly those, each only while it still has the name it was saved with
  restore  reads it and makes them again, under AudioMuse's names, so Doctor takes them up and names them as before
"""
import hashlib
import json
import os
import secrets
import sys
import urllib.parse
import urllib.request


def nd(method, **params):
    salt = secrets.token_hex(6)
    user, word = os.environ["ND_USER"], os.environ["ND_PASS"]
    body = urllib.parse.urlencode(dict(u=user, t=hashlib.md5((word + salt).encode()).hexdigest(), s=salt, v="1.16.1", c="library-doctor", f="json", **params), doseq=True)
    url = os.environ.get("ND_URL", "http://127.0.0.1:4533").rstrip("/") + "/rest/" + method
    with urllib.request.urlopen(urllib.request.Request(url, data=body.encode()), timeout=60) as r:
        out = json.load(r)["subsonic-response"]
    if out.get("status") != "ok":
        sys.exit("Navidrome said no to %s: %s" % (method, out.get("error", {}).get("message", "")))
    return out


def here():
    return {str(p["id"]): p for p in nd("getPlaylists").get("playlists", {}).get("playlist", []) or []}


what = sys.argv[1]
if what == "save":
    folder = os.environ.get("DOCTOR_DATA") or os.path.join(os.environ["BEETSDIR"], "library-doctor")
    with open(os.path.join(folder, "moodlists.json")) as f:
        managed = json.load(f)["managed"]
    now, out = here(), []
    for pid, m in managed.items():
        if pid not in now:
            continue
        name = now[pid]["name"]
        if name not in (m.get("named"), m["friendly"], m["original"]):
            continue                    # renamed by hand: it is Joey's
        songs = nd("getPlaylist", id=pid)["playlist"].get("entry", [])
        out.append({"id": pid, "name": name, "original": m["original"], "songs": [s["id"] for s in songs]})
    json.dump(out, sys.stdout, ensure_ascii=False, indent=1)
elif what == "delete":
    saved, now, gone = json.load(sys.stdin), here(), 0
    for p in saved:
        if p["id"] in now and now[p["id"]]["name"] == p["name"]:
            nd("deletePlaylist", id=p["id"])
            gone += 1
    left = [p["name"] for p in saved if p["id"] in here()]
    if left:
        sys.exit("still there: " + ", ".join(left))
    print("%d mixes deleted, read back" % gone)
elif what == "restore":
    saved, names = json.load(sys.stdin), {p["name"] for p in here().values()}
    made = 0
    for p in saved:
        if p["original"] not in names and p["name"] not in names:
            nd("createPlaylist", name=p["original"], songId=p["songs"])
            made += 1
    print("%d mixes made again" % made)
