#!/usr/bin/env python3
"""Bring a Spotify account export into the music stack. PREVIEW ONLY for now: it reads, matches and reports.

  sudo python3 tools/spotify_import.py "/mnt/Main/documents/code/Spotify Account Data" --out DIR

Reads the export's YourLibrary.json (liked songs, saved albums, followed and blocked artists), Playlist1.json
(playlists) and StreamingHistory_music_0.json (the last year of plays), plus a read-only copy of Navidrome's
database, Atlas's wishlist (wants.json) and Atlas's ListenBrainz listens (listens.json). It never opens the export's
personal files (address, identity, payments, ads).

Writes DIR/spotify-plan.json (what an import would do, item by item) and DIR/spotify-preview.html (the same, to
read). Nothing in Navidrome, beets, the wishlist or ListenBrainz is changed.

Matching is the one Atlas and nd_history.py use (title with "Remastered", "feat." and the like taken off, then the
artist), plus a looser pass that drops anything in brackets or after " - " from the title, reported separately.
"""
import argparse
import bisect
import calendar
import collections
import html
import json
import os
import re
import shutil
import sqlite3
import sys
import tempfile
import time
import unicodedata

ND_DB = "/mnt/Main/apps/navidrome/data/navidrome.db"
ATLAS = "/mnt/Main/apps/beets/config/beets/atlas"
MIN_PLAY_MS = 30000          # ListenBrainz and Spotify both count a play from 30 seconds
SAME_PLAY = 600              # a ListenBrainz listen within 10 minutes of a Spotify play is that play
ALBUM_WANT = 3               # missing liked songs from one album that make it worth asking for the album


# ---- matching, as in atlas.py and nd_history.py

def text(v):
    if v is None:
        return ""
    if isinstance(v, bytes):
        return v.decode("utf-8", "replace")
    return str(v)


def fold(name):
    s = unicodedata.normalize("NFKD", text(name))
    s = "".join(c for c in s if not unicodedata.combining(c)).lower().replace("&", "and")
    s = re.sub(r"[\W_]+", "", s)
    return s or text(name).strip().lower()


def norm_title(s):
    s = re.sub(r"\s*[\(\[][^\)\]]*\b(remaster(ed)?|feat\.?|ft\.?|featuring|version|mono|stereo|bonus|deluxe|edition|"
               r"expanded|anniversary|edit)\b[^\)\]]*[\)\]]", "", text(s), flags=re.I)
    s = re.sub(r"\s+-\s+[^-]*\b(remaster(ed)?|version|mono|stereo|edit|live)\b.*$", "", s, flags=re.I)
    return fold(s)


def loose_title(s):
    s = re.sub(r"\s*[\(\[][^\)\]]*[\)\]]", "", text(s)).replace("+", " and ")
    s = re.sub(r"\s+-\s+.*$", "", s)
    return fold(s)


def fold_artist(name):
    f = fold(name)
    return f[3:] if f.startswith("the") and len(f) > 6 else f


# ---- reading

def snapshot(src, tmp):
    dst = os.path.join(tmp, os.path.basename(src))
    s = sqlite3.connect("file:%s?mode=ro" % src, uri=True)
    d = sqlite3.connect(dst)
    s.backup(d)
    d.close()
    s.close()
    return dst


def read_navidrome(db):
    con = sqlite3.connect(db)
    con.row_factory = sqlite3.Row
    uid = con.execute("select id from user order by is_admin desc, created_at limit 1").fetchone()[0]
    names = collections.defaultdict(set)
    for r in con.execute("select m.media_file_id, a.name from media_file_artists m join artist a on a.id = m.artist_id "
                         "where m.role in ('artist', 'albumartist', 'performer')"):
        names[r[0]].add(fold_artist(r[1]))
    stars = {(r[0], r[1]) for r in con.execute("select item_type, item_id from annotation where user_id = ? and starred",
                                               (uid,))}
    songs = []
    for r in con.execute("select id, title, artist, album_artist, album, album_id, artist_id, path, compilation, duration "
                         "from media_file where not missing"):
        s = dict(r)
        s["arts"] = names[s["id"]] | {fold_artist(s["artist"]), fold_artist(s["album_artist"])}
        s["starred"] = ("media_file", s["id"]) in stars
        songs.append(s)
    albums = [dict(r) for r in con.execute("select id, name, album_artist from album")]
    for a in albums:
        a["starred"] = ("album", a["id"]) in stars
    artists = [dict(r) for r in con.execute("select id, name from artist")]
    for a in artists:
        a["starred"] = ("artist", a["id"]) in stars
    playlists = [dict(r) for r in con.execute("select id, name, song_count, rules from playlist")]
    con.close()
    return {"songs": songs, "albums": albums, "artists": artists, "playlists": playlists,
            "starred_songs": sum(1 for s in songs if s["starred"])}


class Library:
    def __init__(self, nd):
        self.nd = nd
        self.by_norm = collections.defaultdict(list)
        self.by_loose = collections.defaultdict(list)
        for s in nd["songs"]:
            self.by_norm[norm_title(s["title"])].append(s)
            self.by_loose[loose_title(s["title"])].append(s)

    @staticmethod
    def artist_ok(artist, song):
        a = fold_artist(artist)
        if a in song["arts"]:
            return True
        return len(a) >= 4 and any(len(x) >= 4 and (a in x or x in a) for x in song["arts"])

    def song(self, artist, title, album):
        """Best library song for a Spotify track, and how it matched ("same" or "loose"), or (None, None)."""
        for how, index, key in (("same", self.by_norm, norm_title(title)), ("loose", self.by_loose, loose_title(title))):
            cands = [s for s in index.get(key, []) if self.artist_ok(artist, s)]
            if cands:
                al = fold(album)
                cands.sort(key=lambda s: (fold(s["album"]) == al, al and (al in fold(s["album"]) or fold(s["album"]) in al),
                                          not s["compilation"], -abs(len(fold(s["album"])) - len(al))), reverse=True)
                return cands[0], how
        return None, None

    def album(self, artist, name):
        """The library album for a saved Spotify album: same name, else same name without brackets or subtitle."""
        a = fold_artist(artist)
        mine = [x for x in self.nd["albums"] if fold_artist(x["album_artist"]) == a or a in fold_artist(x["album_artist"])]
        for key in (fold, loose_title):
            x = next((x for x in mine if key(x["name"]) == key(name)), None)
            if x:
                return x
        return None

    def artist(self, name):
        a = fold_artist(name)
        return next((x for x in self.nd["artists"] if fold_artist(x["name"]) == a), None)


def load_json(path, default=None):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except FileNotFoundError:
        return default


def want_keys(wants):
    keys = set()
    for w in (wants or {}).get("items", []):
        keys.add((w.get("kind"), fold(w.get("artist")), fold(w.get("title"))))
    return keys


# ---- the plan

def song_row(sp, song, how):
    row = {"artist": sp["artist"], "title": sp["track"], "album": sp.get("album", ""), "uri": sp.get("uri", "")}
    if song:
        row.update(nd_id=song["id"], how=how, nd_artist=song["artist"], nd_title=song["title"], nd_album=song["album"],
                   starred=song["starred"])
    return row


def plan(export, lib, wants, listens):
    yl = load_json(os.path.join(export, "YourLibrary.json"), {})
    pls = (load_json(os.path.join(export, "Playlist1.json"), {}) or {}).get("playlists", [])
    hist = load_json(os.path.join(export, "StreamingHistory_music_0.json"), []) or []
    have_want = want_keys(wants)

    likes = []
    seen = set()
    for t in yl.get("tracks", []):
        song, how = lib.song(t["artist"], t["track"], t["album"])
        row = song_row(t, song, how)
        if song and song["id"] in seen:
            row["duplicate"] = True      # two Spotify likes for one library song (single and album copies)
        if song:
            seen.add(song["id"])
        likes.append(row)

    playlists = []
    taken = {fold(p["name"]) for p in lib.nd["playlists"]}
    for p in pls:
        rows = []
        for it in p.get("items", []):
            t = it.get("track")
            if not t:
                rows.append({"other": next((k for k, v in it.items() if v and k not in ("addedDate",)), "item")})
                continue
            sp = {"artist": t["artistName"], "track": t["trackName"], "album": t["albumName"], "uri": t["trackUri"]}
            song, how = lib.song(sp["artist"], sp["track"], sp["album"])
            r = song_row(sp, song, how)
            r["added"] = it.get("addedDate", "")
            rows.append(r)
        playlists.append({"name": p["name"], "modified": p.get("lastModifiedDate", ""), "items": rows,
                          "name_taken": fold(p["name"]) in taken, "make": any(r.get("nd_id") for r in rows)})

    albums = []
    for a in yl.get("albums", []):
        x = lib.album(a["artist"], a["album"])
        albums.append({"artist": a["artist"], "album": a["album"], "nd_id": x and x["id"], "starred": bool(x and x["starred"]),
                       "wanted": ("album", fold(a["artist"]), fold(a["album"])) in have_want})

    followed = []
    for a in yl.get("artists", []):
        x = lib.artist(a["name"])
        followed.append({"name": a["name"], "nd_id": x and x["id"], "starred": bool(x and x["starred"])})

    blocked = []
    for a in yl.get("bannedArtists", []):
        n = sum(1 for s in lib.nd["songs"] if fold_artist(a["name"]) in s["arts"])
        blocked.append({"name": a["name"], "songs_in_library": n})

    # Missing songs from the likes and the playlists, grouped by album, for the wishlist.
    groups = collections.OrderedDict()
    where = collections.defaultdict(set)
    for src, rows in [("liked", likes)] + [(pl["name"], pl["items"]) for pl in playlists]:
        for r in rows:
            if "other" in r or r.get("nd_id"):
                continue
            titles = groups.setdefault((r["artist"], r["album"]), [])
            if r["title"] not in titles:
                titles.append(r["title"])
            where[(r["artist"], r["album"])].add(src)
    have_albums = collections.Counter((fold_artist(s["album_artist"]), fold(s["album"])) for s in lib.nd["songs"])
    missing = []
    for (artist, album), titles in groups.items():
        g = {"artist": artist, "album": album, "songs": titles, "from": sorted(where[(artist, album)]),
             "have_some": have_albums.get((fold_artist(artist), fold(album)), 0)}
        if len(titles) >= ALBUM_WANT:
            g["suggest"] = "album"
            g["wanted"] = ("album", fold(artist), fold(album)) in have_want
        else:
            g["suggest"] = "songs"
            g["wanted"] = all(("song", fold(artist), fold(t)) in have_want for t in titles)
        missing.append(g)
    missing.sort(key=lambda g: (-len(g["songs"]), g["artist"].lower()))

    # Listening history against ListenBrainz.
    lb = collections.defaultdict(list)
    for row in (listens or {}).get("rows", []):
        lb[norm_title(row[2])].append(row[0])
    for v in lb.values():
        v.sort()
    counted = [x for x in hist if x.get("msPlayed", 0) >= MIN_PLAY_MS]
    already = 0
    for x in counted:
        end = calendar.timegm(time.strptime(x["endTime"], "%Y-%m-%d %H:%M"))
        ts = lb.get(norm_title(x["trackName"]), [])
        i = bisect.bisect_left(ts, end - x["msPlayed"] / 1000 - SAME_PLAY)
        already += i < len(ts) and ts[i] <= end + SAME_PLAY
    history = {"plays": len(hist), "counted": len(counted), "in_listenbrainz": already,
               "first": hist[0]["endTime"] if hist else "", "last": hist[-1]["endTime"] if hist else ""}

    return {"made": int(time.time()), "export": export, "likes": likes, "playlists": playlists, "albums": albums,
            "followed": followed, "blocked": blocked, "missing": missing, "history": history,
            "navidrome": {"songs": len(lib.nd["songs"]), "starred_songs": lib.nd["starred_songs"],
                          "playlists": [p["name"] for p in lib.nd["playlists"]]},
            "wishlist_items": len((wants or {}).get("items", []))}


# ---- the readable preview

CSS = """
:root{color-scheme:light dark;--bg:#fbfaf7;--fg:#1d1d1b;--mute:#6b6a64;--line:#e4e1d8;--card:#fff;--ok:#2f7d4f;--warn:#a5620b;--no:#a33a3a}
@media (prefers-color-scheme:dark){:root{--bg:#161614;--fg:#ecebe6;--mute:#9b9a92;--line:#33322e;--card:#1e1e1b;--ok:#6cc08f;--warn:#e0a447;--no:#e07a7a}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif}
main{max-width:920px;margin:0 auto;padding:32px 20px 80px}h1{font-size:26px;margin:0 0 4px}h2{font-size:19px;margin:36px 0 8px}
.mute{color:var(--mute)}.lead{font-size:16px;margin:12px 0 20px}
.tiles{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:10px;margin:18px 0}
.tile{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:12px 14px}.tile b{display:block;font-size:24px}
.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:14px 16px;margin:10px 0}
.do{border-left:4px solid var(--ok)}.skip{border-left:4px solid var(--mute)}.ask{border-left:4px solid var(--warn)}
details{margin:6px 0}summary{cursor:pointer;color:var(--mute)}table{border-collapse:collapse;width:100%;font-size:13.5px;margin-top:6px}
td,th{text-align:left;padding:4px 8px 4px 0;border-bottom:1px solid var(--line);vertical-align:top}th{color:var(--mute);font-weight:500}
.ok{color:var(--ok)}.warn{color:var(--warn)}.no{color:var(--no)}code{font-size:13px}
"""


def esc(s):
    return html.escape(text(s))


def table(rows, cols):
    out = ["<table><tr>%s</tr>" % "".join("<th>%s</th>" % esc(c) for c, _ in cols)]
    for r in rows:
        out.append("<tr>%s</tr>" % "".join("<td>%s</td>" % f(r) for _, f in cols))
    return "".join(out) + "</table>"


def lib_cell(r):
    if not r.get("nd_id"):
        return '<span class="no">not in library</span>'
    note = "" if r["how"] == "same" else ' <span class="warn">(loose match)</span>'
    return "%s — %s <span class=mute>· %s</span>%s" % (esc(r["nd_artist"]), esc(r["nd_title"]), esc(r["nd_album"]), note)


SPOT = [("Spotify", lambda r: "%s — %s <span class=mute>· %s</span>" % (esc(r["artist"]), esc(r["title"]), esc(r["album"]))),
        ("Your library", lib_cell)]


def render(p):
    likes = p["likes"]
    hit = [r for r in likes if r.get("nd_id")]
    loose = [r for r in hit if r["how"] == "loose"]
    new_stars = len({r["nd_id"] for r in hit if not r["starred"]})
    miss = [r for r in likes if not r.get("nd_id")]
    alb_want = [g for g in p["missing"] if g["suggest"] == "album" and not g["wanted"]]
    song_want = [g for g in p["missing"] if g["suggest"] == "songs" and not g["wanted"]]
    n_song_want = sum(len(g["songs"]) for g in song_want)
    h = p["history"]
    o = ["<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'>",
         "<title>Spotify import preview</title><style>%s</style><main>" % CSS,
         "<h1>Spotify import preview</h1>",
         "<div class=mute>Made %s from your Spotify export. Nothing has been imported.</div>"
         % time.strftime("%b %-d, %Y %H:%M UTC", time.gmtime(p["made"])),
         "<p class=lead>Your library has %d songs in Navidrome. Of your %d Spotify liked songs, <b>%d are in it</b> and "
         "<b>%d aren't</b>.</p>" % (p["navidrome"]["songs"], len(likes), len(hit), len(miss)),
         "<div class=tiles>",
         "<div class=tile><b>%d</b>liked songs to star</div>" % new_stars,
         "<div class=tile><b>%d</b> of %d playlists to make now</div>" % (sum(1 for x in p["playlists"] if x["make"]),
                                                                         len(p["playlists"])),
         "<div class=tile><b>%d</b>missing albums for the wishlist</div>" % len(alb_want),
         "<div class=tile><b>%d</b>missing single songs</div>" % n_song_want,
         "</div>"]

    o.append("<h2>1. Liked songs → stars in Navidrome</h2>")
    o.append("<div class='card do'>Star the <b>%d</b> liked songs you have (%d are starred already). They show up under "
             "Starred in every Navidrome app, and in your <b>Favorites</b> smart playlist. Nothing you starred yourself "
             "is unstarred.</div>" % (new_stars, len({r["nd_id"] for r in hit if r["starred"]})))
    if loose:
        o.append("<details><summary>%d loose matches, worth a look (title matched without its brackets or "
                 "subtitle)</summary>%s</details>" % (len(loose), table(loose, SPOT)))
    o.append("<details><summary>All %d matched liked songs</summary>%s</details>" % (len(hit), table(hit, SPOT)))

    o.append("<h2>2. Playlists → Navidrome playlists</h2>")
    for pl in p["playlists"]:
        rows = [r for r in pl["items"] if "other" not in r]
        got = [r for r in rows if r.get("nd_id")]
        if pl["make"]:
            msg = "%d of %d songs are in your library and go into a new Navidrome playlist, in Spotify's order." % (
                len(got), len(rows))
        else:
            msg = ("None of its %d songs are in your library yet, so it isn't made now. Its songs are in the wishlist "
                   "suggestions below; running the import again later makes it from what has arrived." % len(rows))
        o.append("<div class='card %s'><b>%s</b> <span class=mute>· edited %s</span><br>%s%s</div>"
                 % ("do" if pl["make"] else "skip", esc(pl["name"]), esc(pl["modified"]), msg,
                    " <span class=warn>A Navidrome playlist already has this name.</span>" if pl["name_taken"] else ""))
        o.append("<details><summary>Songs</summary>%s</details>" % table(rows, SPOT))
    o.append("<p class=mute>Your existing Navidrome playlists (%s) are left alone.</p>" % esc(", ".join(p["navidrome"]["playlists"])))

    o.append("<h2>3. Saved albums and followed artist → stars</h2><div class='card do'>")
    for a in p["albums"]:
        state = ('<span class=ok>in your library, will be starred</span>' if a["nd_id"] and not a["starred"] else
                 '<span class=ok>in your library, already starred</span>' if a["nd_id"] else
                 '<span class=mute>already on your wishlist</span>' if a["wanted"] else
                 '<span class=warn>not in your library: goes on the wishlist</span>')
        o.append("%s — %s: %s<br>" % (esc(a["artist"]), esc(a["album"]), state))
    for a in p["followed"]:
        state = ('<span class=ok>in your library, will be starred</span>' if a["nd_id"] and not a["starred"] else
                 '<span class=ok>already starred</span>' if a["nd_id"] else '<span class=mute>not in your library</span>')
        o.append("Artist %s: %s<br>" % (esc(a["name"]), state))
    o.append("</div>")

    n_missing = sum(len(g["songs"]) for g in p["missing"])
    already = [g for g in p["missing"] if g["wanted"]]
    o.append("<h2>4. Songs you don't have → the wishlist</h2>")
    o.append("<div class='card ask'><b>Your call.</b> %d songs from your likes and playlists aren't in your library "
             "(%d liked, the rest from playlists), from %d albums. Grouped by album:<br>"
             "· <b>%d albums</b> with %d or more of those songs: ask deepcrate for the whole album.<br>"
             "· <b>%d songs</b> from albums with one or two: ask for just the song (deepcrate fetches the album or "
             "single it's on).<br>Sending all of it at once would queue %d downloads on Soulseek. I'd start with the "
             "albums.%s</div>" % (n_missing, len(miss), len(p["missing"]), len(alb_want), ALBUM_WANT, n_song_want,
                                   len(alb_want) + n_song_want,
                                   " %d are on your wishlist already and are left as they are." % len(already) if already else ""))
    o.append("<details><summary>The %d albums</summary>%s</details>" % (len(alb_want), table(alb_want, [
        ("Artist", lambda g: esc(g["artist"])), ("Album", lambda g: esc(g["album"])),
        ("Songs", lambda g: str(len(g["songs"]))),
        ("From", lambda g: esc(", ".join(g["from"]))),
        ("Note", lambda g: "you have %d of its songs" % g["have_some"] if g["have_some"] else "")])))
    o.append("<details><summary>The %d single songs</summary>%s</details>" % (n_song_want, table(
        [dict(artist=g["artist"], album=g["album"], title=t, src=", ".join(g["from"])) for g in song_want for t in g["songs"]],
        [("Artist", lambda r: esc(r["artist"])), ("Song", lambda r: esc(r["title"])), ("Album", lambda r: esc(r["album"])),
         ("From", lambda r: esc(r["src"]))])))

    o.append("<h2>5. Listening history → skipped</h2>")
    o.append("<div class='card skip'>Spotify's export has %d plays from %s to %s (%d of 30 seconds or more). "
             "<b>%d of those %d are already in your ListenBrainz</b>, which has been collecting your Spotify plays "
             "by itself, and Atlas's Stats page and Navidrome's play counts read from there. Importing them again "
             "would count them twice, so this step does nothing.</div>"
             % (h["plays"], esc(h["first"][:10]), esc(h["last"][:10]), h["counted"], h["in_listenbrainz"], h["counted"]))

    o.append("<h2>6. Blocked artists → noted only</h2><div class='card skip'>")
    o.append(", ".join("%s%s" % (esc(b["name"]), " <span class=warn>(%d songs in your library)</span>" % b["songs_in_library"]
                                 if b["songs_in_library"] else "") for b in p["blocked"]))
    o.append("<br><span class=mute>Navidrome has no way to hide an artist, so nothing changes. They're left out of "
             "the wishlist.</span></div>")

    o.append("<h2>Not used</h2><div class='card skip mute'>Podcasts, search history, Wrapped, ads and account details "
             "aren't music, so they're not read.</div></main>")
    return "".join(o)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("export")
    ap.add_argument("--out", required=True)
    ap.add_argument("--navidrome-db", default=ND_DB)
    ap.add_argument("--atlas", default=ATLAS)
    a = ap.parse_args()
    tmp = tempfile.mkdtemp(prefix="spotify-preview-")
    try:
        nd = read_navidrome(snapshot(a.navidrome_db, tmp))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    p = plan(a.export, Library(nd), load_json(os.path.join(a.atlas, "wants.json"), {}),
             load_json(os.path.join(a.atlas, "listens.json"), {}))
    os.makedirs(a.out, exist_ok=True)
    with open(os.path.join(a.out, "spotify-plan.json"), "w", encoding="utf-8") as f:
        json.dump(p, f, indent=1, ensure_ascii=False)
    with open(os.path.join(a.out, "spotify-preview.html"), "w", encoding="utf-8") as f:
        f.write(render(p))
    hit = sum(1 for r in p["likes"] if r.get("nd_id"))
    print("liked songs: %d, in library: %d (loose: %d), missing: %d" % (
        len(p["likes"]), hit, sum(1 for r in p["likes"] if r.get("how") == "loose"), len(p["likes"]) - hit))
    for pl in p["playlists"]:
        rows = [r for r in pl["items"] if "other" not in r]
        print("playlist %r: %d of %d" % (pl["name"], sum(1 for r in rows if r.get("nd_id")), len(rows)))
    print("missing albums (>= %d liked): %d, single songs: %d" % (
        ALBUM_WANT, sum(1 for g in p["missing"] if g["suggest"] == "album"),
        sum(len(g["songs"]) for g in p["missing"] if g["suggest"] == "songs")))
    print("history: %(counted)d plays, %(in_listenbrainz)d already in ListenBrainz" % p["history"])
    print("wrote", a.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
