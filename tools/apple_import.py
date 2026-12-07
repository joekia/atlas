#!/usr/bin/env python3
"""Bring an Apple Music export into the music stack. DRY RUN: reads, matches and reports; changes nothing.

  sudo python3 tools/apple_import.py "/mnt/Main/documents/code/Apple Music Import/Apple Music Activity" --out DIR

Reads the export's library tracks and playlists (the .json folders), and Apple Music - Favorites.csv, plus a read-only
copy of Navidrome's database and Atlas's wishlist. Never opens the identifier, social or play-activity files.

Writes DIR/apple-plan.json (what an import would do, item by item), DIR/apple-preview.html (the same, to read) and
DIR/playlists-apple.json (every playlist with its songs, for Atlas's Playlists page).

Matching is spotify_import.py's (Atlas's title and artist folding, then a looser pass reported separately).
"""
import argparse
import collections
import csv
import json
import os
import shutil
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from spotify_import import (ALBUM_WANT, ATLAS, CSS, ND_DB, SPOT, Library, esc, fold, fold_artist, load_json,  # noqa: E402
                            read_navidrome, snapshot, song_row, table, want_keys)

SKIP_KINDS = {"Folder": "a folder of playlists", "Subscribed Playlist": "a playlist you follow (Apple's export has no songs for it)"}
SAME_AS_LOVES = "Favorites Playlist"


def export_json(export, name):
    d = os.path.join(export, name)
    if os.path.isdir(d):
        f = next((x for x in sorted(os.listdir(d)) if x.endswith(".json")), None)
        return load_json(os.path.join(d, f), []) if f else []
    return load_json(d, [])


def read_export(export):
    tracks = {t["Track Identifier"]: t for t in export_json(export, "Apple Music Library Tracks.json")}
    playlists = export_json(export, "Apple Music Library Playlists.json")
    favs = []
    path = os.path.join(export, "Apple Music - Favorites.csv")
    if os.path.exists(path):
        with open(path, encoding="utf-8-sig") as f:
            favs = list(csv.DictReader(f))
    return tracks, playlists, favs


def sp(t):
    """An Apple library track in the shape spotify_import's matcher takes."""
    return {"artist": t.get("Artist") or t.get("Album Artist") or "", "track": t.get("Title") or "", "album": t.get("Album") or "",
            "uri": "apple:%s" % (t.get("Apple Music Track Identifier") or t.get("Track Identifier"))}


def split_desc(lib, desc, kind):
    """Favorites.csv says "Artist - Album": try every split, since either side may have " - " in it."""
    parts = desc.split(" - ")
    for i in range(1, len(parts)):
        artist, name = " - ".join(parts[:i]), " - ".join(parts[i:])
        x = lib.album(artist, name) if kind == "album" else None
        if x:
            return artist, name, x
    return (parts[0], " - ".join(parts[1:]) if len(parts) > 1 else "", None)


def plan(export, lib, wants):
    tracks, playlists, favs = read_export(export)
    have_want = want_keys(wants)
    match = {}

    def row(tid):
        if tid not in match:
            t = tracks.get(tid)
            if not t:
                match[tid] = None
            else:
                s = sp(t)
                song, how = lib.song(s["artist"], s["track"], s["album"])
                r = song_row(s, song, how)
                r["year"] = t.get("Track Year") or ""
                r["length"] = round((t.get("Track Duration") or 0) / 1000)
                match[tid] = r
        return match[tid]

    loves = [row(tid) for tid, t in tracks.items() if t.get("Favorite Status - Track") is True]
    banned = [sp(t) for t in tracks.values() if t.get("Track Like Rating") == "banned"]

    lists, skipped, export_lists = [], [], []
    taken = {fold(p["name"]) for p in lib.nd["playlists"]}
    for n, p in enumerate(playlists):
        kind = p.get("Container Type") or "Playlist"
        name = (p.get("Title") or "").strip() or "Untitled playlist %d" % (n + 1)
        ids = p.get("Playlist Item Identifiers") or []
        if kind in SKIP_KINDS:
            skipped.append({"name": name, "why": SKIP_KINDS[kind]})
            continue
        if not ids:
            skipped.append({"name": name, "why": "empty"})
            continue
        rows = [r for r in (row(i) for i in ids) if r]
        entry = {"id": "am%s" % p.get("Container Identifier", n), "name": name, "kind": kind, "items": rows,
                 "added": (p.get("Added Date") or "")[:10], "modified": (p.get("Playlist Items Modified Date") or "")[:10],
                 "name_taken": fold(name) in taken, "same_as_loves": kind == SAME_AS_LOVES,
                 "make": kind != SAME_AS_LOVES and any(r.get("nd_id") for r in rows)}
        lists.append(entry)
        export_lists.append({"id": entry["id"], "name": name, "source": "Apple Music", "kind": kind,
                             "added": entry["added"], "modified": entry["modified"],
                             "items": [{"artist": r["artist"], "title": r["title"], "album": r["album"], "year": r["year"],
                                        "length": r["length"]} for r in rows]})
    lists.sort(key=lambda x: (-len(x["items"]), x["name"].lower()))

    albums, artists, disliked = [], [], []
    for f in favs:
        kind, pref, desc = f.get("Favorite Type"), f.get("Preference"), f.get("Item Description") or ""
        if pref == "DISLIKE":
            disliked.append({"kind": kind, "name": desc})
            continue
        if pref != "LIKE":
            continue
        if kind == "Album":
            artist, name, x = split_desc(lib, desc, "album")
            albums.append({"artist": artist, "album": name, "nd_id": x and x["id"], "starred": bool(x and x["starred"]),
                           "wanted": ("album", fold(artist), fold(name)) in have_want})
        elif kind == "Artist":
            x = lib.artist(desc)
            artists.append({"name": desc, "nd_id": x and x["id"], "starred": bool(x and x["starred"])})

    groups = collections.OrderedDict()
    for r in loves:
        if not r.get("nd_id"):
            titles = groups.setdefault((r["artist"], r["album"]), [])
            if r["title"] not in titles:
                titles.append(r["title"])
    have_albums = collections.Counter((fold_artist(s["album_artist"]), fold(s["album"])) for s in lib.nd["songs"])
    missing = []
    for (artist, album), titles in groups.items():
        g = {"artist": artist, "album": album, "songs": titles, "have_some": have_albums.get((fold_artist(artist), fold(album)), 0),
             "suggest": "album" if len(titles) >= ALBUM_WANT else "songs"}
        g["wanted"] = (("album", fold(artist), fold(album)) in have_want if g["suggest"] == "album"
                       else all(("song", fold(artist), fold(t)) in have_want for t in titles))
        missing.append(g)
    missing.sort(key=lambda g: (-len(g["songs"]), g["artist"].lower()))

    return {"made": int(time.time()), "export": export, "library_songs": len(tracks), "loves": loves, "banned": banned,
            "playlists": lists, "skipped": skipped, "albums": albums, "artists": artists, "disliked": disliked,
            "missing": missing, "navidrome": {"songs": len(lib.nd["songs"]), "starred_songs": lib.nd["starred_songs"],
                                              "playlists": [p["name"] for p in lib.nd["playlists"]]},
            "export_playlists": export_lists}


def render(p):
    loves = p["loves"]
    hit = [r for r in loves if r.get("nd_id")]
    loose = [r for r in hit if r["how"] == "loose"]
    new_stars = len({r["nd_id"] for r in hit if not r["starred"]})
    miss = [r for r in loves if not r.get("nd_id")]
    alb_want = [g for g in p["missing"] if g["suggest"] == "album" and not g["wanted"]]
    song_want = [g for g in p["missing"] if g["suggest"] == "songs" and not g["wanted"]]
    n_song_want = sum(len(g["songs"]) for g in song_want)
    make = [x for x in p["playlists"] if x["make"]]
    o = ["<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'>",
         "<title>Apple Music import: dry run</title><style>%s</style><main>" % CSS,
         "<h1>Apple Music import: dry run</h1>",
         "<div class=mute>Made %s from your Apple Music export. Nothing has been imported or changed.</div>"
         % time.strftime("%b %-d, %Y %H:%M UTC", time.gmtime(p["made"])),
         "<p class=lead>Your Apple Music library has %d songs; Navidrome has %d. Of your %d loved songs, <b>%d are in "
         "your library</b> and <b>%d aren't</b>.</p>" % (p["library_songs"], p["navidrome"]["songs"], len(loves), len(hit), len(miss)),
         "<div class=tiles>",
         "<div class=tile><b>%d</b>loves to star</div>" % new_stars,
         "<div class=tile><b>%d</b>playlists to make</div>" % len(make),
         "<div class=tile><b>%d</b>missing albums for the wishlist</div>" % len(alb_want),
         "<div class=tile><b>%d</b>missing single songs</div>" % n_song_want,
         "</div>"]

    o.append("<h2>1. Loves → favorites (stars) in Navidrome</h2>")
    o.append("<div class='card do'>Star the <b>%d</b> loved songs you have (%d are starred already). They show under "
             "Starred in every Navidrome app and in your <b>Favorites</b> smart playlist. Nothing is unstarred.</div>"
             % (new_stars, len({r["nd_id"] for r in hit if r["starred"]})))
    if loose:
        o.append("<details><summary>%d loose matches, worth a look</summary>%s</details>" % (len(loose), table(loose, SPOT)))
    o.append("<details><summary>All %d matched loves</summary>%s</details>" % (len(hit), table(hit, SPOT)))
    if p["albums"] or p["artists"]:
        o.append("<div class='card do'>")
        for a in p["albums"]:
            state = ('<span class=ok>in your library, will be starred</span>' if a["nd_id"] and not a["starred"] else
                     '<span class=ok>already starred</span>' if a["nd_id"] else
                     '<span class=mute>already on your wishlist</span>' if a["wanted"] else
                     '<span class=warn>not in your library: goes on the wishlist</span>')
            o.append("Album %s — %s: %s<br>" % (esc(a["artist"]), esc(a["album"]), state))
        got = [a for a in p["artists"] if a["nd_id"]]
        o.append("<b>%d</b> of your %d favorite artists are in your library and get starred%s.</div>" % (
            len(got), len(p["artists"]), ": " + esc(", ".join(a["name"] for a in got)) if got else ""))

    o.append("<h2>2. Playlists → Navidrome playlists</h2>")
    o.append("<div class='card do'><b>%d</b> playlists have at least one song you own and become Navidrome playlists "
             "with those songs, in Apple's order. The rest of their songs are on Atlas's new Playlists page, with a "
             "button to put a playlist's missing songs on the wishlist. A name Navidrome already uses gets "
             "\"(Apple Music)\" after it. Your existing Navidrome playlists are left alone.</div>" % len(make))
    o.append(table(p["playlists"], [
        ("Playlist", lambda x: esc(x["name"]) + (" <span class=warn>(name taken)</span>" if x["name_taken"] else "")),
        ("In your library", lambda x: "%d of %d" % (sum(1 for r in x["items"] if r.get("nd_id")), len(x["items"]))),
        ("Navidrome", lambda x: "<span class=mute>covered by the stars</span>" if x["same_as_loves"] else
         "<span class=ok>made</span>" if x["make"] else "<span class=mute>not yet (no songs you own)</span>")]))
    if p["skipped"]:
        o.append("<details><summary>%d not brought over</summary>%s</details>" % (len(p["skipped"]), table(
            p["skipped"], [("Name", lambda x: esc(x["name"])), ("Why", lambda x: esc(x["why"]))])))

    o.append("<h2>3. Loves you don't have → the wishlist</h2>")
    o.append("<div class='card ask'><b>Your call.</b> %d loved songs aren't in your library, from %d albums:<br>"
             "· <b>%d albums</b> with %d or more loved songs: ask deepcrate for the album.<br>"
             "· <b>%d songs</b> from albums with one or two: ask for just the song.<br>That's %d downloads on Soulseek "
             "if all of it goes.</div>" % (len(miss), len(p["missing"]), len(alb_want), ALBUM_WANT, n_song_want,
                                            len(alb_want) + n_song_want))
    o.append("<details><summary>The %d albums</summary>%s</details>" % (len(alb_want), table(alb_want, [
        ("Artist", lambda g: esc(g["artist"])), ("Album", lambda g: esc(g["album"])), ("Loved songs", lambda g: str(len(g["songs"]))),
        ("Note", lambda g: "you have %d of its songs" % g["have_some"] if g["have_some"] else "")])))
    o.append("<details><summary>The %d single songs</summary>%s</details>" % (n_song_want, table(
        [dict(artist=g["artist"], album=g["album"], title=t) for g in song_want for t in g["songs"]],
        [("Artist", lambda r: esc(r["artist"])), ("Song", lambda r: esc(r["title"])), ("Album", lambda r: esc(r["album"]))])))

    o.append("<h2>4. Dislikes → noted only</h2><div class='card skip'>%d disliked items and %d songs you told Apple "
             "never to play are kept off the wishlist. Nothing in Navidrome changes for them.</div>"
             % (len(p["disliked"]), len(p["banned"])))
    o.append("<h2>Not used</h2><div class='card skip mute'>Play history, account identifiers and social posts aren't "
             "read.</div></main>")
    return "".join(o)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("export")
    ap.add_argument("--out", required=True)
    ap.add_argument("--navidrome-db", default=ND_DB)
    ap.add_argument("--atlas", default=ATLAS)
    a = ap.parse_args()
    tmp = tempfile.mkdtemp(prefix="apple-preview-")
    try:
        nd = read_navidrome(snapshot(a.navidrome_db, tmp))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    p = plan(a.export, Library(nd), load_json(os.path.join(a.atlas, "wants.json"), {}))
    os.makedirs(a.out, exist_ok=True)
    lists = p.pop("export_playlists")
    with open(os.path.join(a.out, "apple-plan.json"), "w", encoding="utf-8") as f:
        json.dump(p, f, indent=1, ensure_ascii=False)
    with open(os.path.join(a.out, "playlists-apple.json"), "w", encoding="utf-8") as f:
        json.dump({"made": p["made"], "source": "Apple Music", "playlists": lists}, f, ensure_ascii=False)
    with open(os.path.join(a.out, "apple-preview.html"), "w", encoding="utf-8") as f:
        f.write(render(p))
    hit = sum(1 for r in p["loves"] if r.get("nd_id"))
    print("loves: %d, in library: %d (loose: %d), missing: %d" % (
        len(p["loves"]), hit, sum(1 for r in p["loves"] if r.get("how") == "loose"), len(p["loves"]) - hit))
    print("playlists: %d brought over, %d to make in Navidrome, %d skipped" % (
        len(p["playlists"]), sum(1 for x in p["playlists"] if x["make"]), len(p["skipped"])))
    print("playlist songs: %d, in library: %d" % (sum(len(x["items"]) for x in p["playlists"]),
                                                  sum(1 for x in p["playlists"] for r in x["items"] if r.get("nd_id"))))
    print("albums liked: %d (in library %d), artists liked: %d (in library %d)" % (
        len(p["albums"]), sum(1 for x in p["albums"] if x["nd_id"]), len(p["artists"]), sum(1 for x in p["artists"] if x["nd_id"])))
    print("missing loves: albums %d, single songs %d" % (sum(1 for g in p["missing"] if g["suggest"] == "album"),
                                                         sum(len(g["songs"]) for g in p["missing"] if g["suggest"] == "songs")))
    print("wrote", a.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
