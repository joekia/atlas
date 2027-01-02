#!/usr/bin/env python3
"""
fixcover.py - the `fixcover` and `fixanimcover` commands: put the right cover on one album.

  fixcover [-c] [-f] <album name>        still cover (cover.jpg) from Apple Music or the Cover Art Archive
  fixanimcover [-c] <album name>         animated cover (cover.webp) from Apple Music
      -c  only show what the albums have now        -f  replace a still cover that's already there

An album and its deluxe edition share most of a name but not a cover, so this asks instead of guessing:
  1. which album in the library, when the name matches several (a = all of them, one after the other);
  2. which Apple Music album to take the cover from, when Apple has several editions.
Without a terminal to ask in it lists the choices and changes nothing, except that an edition Apple names exactly
like the album is taken. `id:403` (beets' number, shown in the list) names one album.

Runs inside the beets container, started by fixcover.sh and fixanimcover.sh in /mnt/Main/apps/navidrome (their
source is beside this file). Exits 0 when a cover changed, so the wrapper has Navidrome redo its artwork, 3 when
nothing did, 1 when it was called wrongly.
"""
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import animated_cover as ac  # noqa: E402  (Apple Music's catalogue, its token, and the import hook's matching)

BEET = os.environ.get("BEET_CMD", "/venv/bin/beet").split()
SEP = "\x1f"
MBID = re.compile(r"[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$", re.I)
FIELDS = ("id", "path", "albumartist", "album", "year", "albumdisambig", "mb_albumid", "mb_releasegroupid")
STILL = (".jpg", ".jpeg", ".png")
AUDIO = (".flac", ".m4a", ".mp3", ".ogg", ".opus", ".wav", ".aiff", ".aif", ".wv", ".ape", ".wma")
LARGEST = 4000          # px: no cover is fetched larger than this
ENCODE = ["--force", "--max-size", "1080", "--fps", "24", "--quality", "80"]      # as fixanimcover always has
USAGE = """usage: fixcover [-c] [-f] <album name>     (-c = only show what it has now, -f = replace an existing cover)
       fixanimcover [-c] <album name>
When the name matches several albums it asks which one; id:403 (the number in its list) names one album."""
CAN_ASK = sys.stdin.isatty()


# ---------- the library ----------
def library_albums(query):
    out = subprocess.run([*BEET, "ls", "-a", "-f", SEP.join("$" + f for f in FIELDS), query],
                         capture_output=True, text=True).stdout
    rows = (line.split(SEP) for line in out.splitlines())
    return [dict(zip(FIELDS, r)) for r in rows if len(r) == len(FIELDS)]


def label(al):
    name = al["album"] + (f" [{al['albumdisambig']}]" if al["albumdisambig"] else "")
    return " · ".join(x for x in (al["albumartist"], name, al["year"] if al["year"] not in ("", "0") else "") if x)


def songs(d):
    try:
        return sum(1 for n in os.listdir(d) if n.lower().endswith(AUDIO))
    except OSError:
        return 0


def stills(d):
    try:
        return [os.path.join(d, n) for n in sorted(os.listdir(d))
                if os.path.splitext(n.lower())[0] == "cover" and os.path.splitext(n.lower())[1] in STILL]
    except OSError:
        return []


def has_now(d):
    """One line on the covers a folder has."""
    have = stills(d)
    still = f"{os.path.basename(have[0])}, {os.path.getsize(have[0]) // 1024} KB" if have else "none"
    f = os.path.join(d, "cover.webp")
    if not os.path.isfile(f):
        return f"still: {still} · animated: none"
    with open(f, "rb") as fh:
        h = fh.read(32)
    mb = os.path.getsize(f) / 1048576
    moves = len(h) > 20 and h[12:16] == b"VP8X" and bool(h[20] & 2)
    return (f"still: {still} · animated: cover.webp, {mb:.1f} MB" + ("" if moves else " (a still picture)")
            + ("  << TOO BIG, Navidrome won't show it" if mb >= 20 else ""))


# ---------- asking ----------
def ask(question, count, default=None, letters=""):
    """What the person typed: a number from 1 to count, or one of `letters`. Enter gives `default`; the end of the
    input (Ctrl-D) gives None."""
    while True:
        try:
            got = input(question).strip().lower()
        except EOFError:
            print()
            return None
        if not got:
            return default
        if got.isdigit() and 1 <= int(got) <= count:
            return int(got)
        if len(got) == 1 and got in letters:
            return got
        print("   That isn't one of the choices.")


def pick(rows, first_is_closest, sure):
    """Which of `rows` ((text, thing) pairs) to take the cover from, or None. One choice that is plainly the
    album isn't asked about."""
    if len(rows) == 1 and first_is_closest and sure:
        print("   " + rows[0][0].split("\n")[0])
        return rows[0][1]
    print("   Apple Music has more than one edition:" if len(rows) > 1
          else "   Only one edition has a cover, and it may not be this album:")
    for n, (text, _) in enumerate(rows, 1):
        first, _, rest = text.partition("\n")
        print(f"     {n}  {first}" + ("    <- closest match" if n == 1 and first_is_closest else ""))
        if rest:
            print("        " + rest)
    if not CAN_ASK:
        if first_is_closest and sure:
            print("   No terminal to ask in: taking 1.")
            return rows[0][1]
        print("   Nothing changed for it: there is no terminal to ask which one in.")
        return None
    got = ask(f"   Which cover? A number, {'Enter for 1, ' if first_is_closest else ''}or s to skip: ", len(rows),
              default=1 if first_is_closest else "s", letters="s")
    return None if got in (None, "s") else rows[got - 1][1]


# ---------- Apple Music and the Cover Art Archive ----------
def editions(al, names_only=False):
    """Apple Music's albums that could be this one, in the import hook's order (animated_cover.album_matches: an
    edition named in full like the album first, then name, artist and year), and whether the first is plainly it.
    Plainly means named the same: a matching year alone is enough for the hook, not for taking one unasked here."""
    year = al["year"] if al["year"].isdigit() and al["year"] != "0" else None
    sf, ranked = ac.album_matches(al["albumartist"], al["album"], year, al["albumdisambig"] or None, wide=True, names_only=names_only)
    if not ranked:
        return [], False
    plain = ranked[0][1][1] >= 0.95 or len({ac.norm_full(c[3]) for _, c in ranked}) == 1
    eds = [{"sf": sf, "id": i, "name": c[3], "artist": c[4], "year": c[5], "songs": c[6]} for i, c in ranked[:8]]
    more = ac.amp_get(f"/v1/catalog/{sf}/albums", {"ids": ",".join(e["id"] for e in eds), "extend": "editorialVideo"})
    by = {x["id"]: x.get("attributes") or {} for x in more.get("data", [])}
    for e in eds:
        at = by.get(e["id"], {})
        video = at.get("editorialVideo") or {}
        film = next((v for k in ("motionDetailSquare", "motionSquareVideo1x1") if (v := video.get(k) or {}).get("video")), {})
        e["moves"], e["film"] = bool(film), film.get("previewFrame") or {}      # film: its first picture
        e["art"] = at.get("artwork") or {}
        bits = [e["name"], e["artist"], e["year"], f"{e['songs']} songs" if e["songs"] else "",
                "clean version" if at.get("contentRating") == "clean" else ""]
        e["text"] = " · ".join(b for b in bits if b) + ("\n" + at["url"] if at.get("url") else "")
    return eds, plain


def kind(data):
    if data[:3] == b"\xff\xd8\xff":
        return ".jpg"
    if data[:8] == b"\x89PNG\r\n\x1a\n":
        return ".png"
    return None


def side_of(art, most=LARGEST):
    """How large Apple has a picture, in px, and no larger than `most`."""
    return min(int(art.get("width") or 3000), int(art.get("height") or 3000), most)


def apple_picture(art, most=LARGEST):
    """A picture of Apple's ({"url", "width", "height"}), no larger than `most`. None when it has none."""
    if not art.get("url"):
        return None
    side = str(side_of(art, most))
    r = ac.session.get(art["url"].replace("{w}", side).replace("{h}", side).replace("{f}", "jpg"), timeout=60)
    r.raise_for_status()
    return r.content


def from_apple(e):
    data = apple_picture(e["art"])
    return data and (data, f"Apple Music, {side_of(e['art'])} px")


def caa_places(al):
    """Where the Cover Art Archive could have it: under this very release, else under any release of the album. Only
    MusicBrainz's own numbers: an album from Spotify carries Spotify's in the same field."""
    return [(what, i) for what, i in (("release", al["mb_albumid"]), ("release-group", al["mb_releasegroupid"])) if MBID.match(i or "")]


def caa_picture(what, i, size="-1200", **how):
    """What the archive answers for a front cover: 1200 px, "-500", or "" for the picture as somebody put it there."""
    return ac.session.get(f"https://coverartarchive.org/{what}/{i}/front{size}", timeout=60, **how)


def from_caa(al):
    """The front cover MusicBrainz has for this very release, else for any release of the album."""
    for what, i in caa_places(al):
        r = caa_picture(what, i)
        if r.status_code == 200 and kind(r.content):
            return r.content, "the Cover Art Archive, 1200 px" + ("" if what == "release" else " (not this exact release)")
    return None


# ---------- the two commands ----------
def still(al, force):
    d = al["path"]
    have = stills(d)
    if have and not force:
        print(f"   Already has {os.path.basename(have[0])}. To replace it:  fixcover -f id:{al['id']}")
        return False
    eds, sure = editions(al)
    rows = [(e["text"], e) for e in eds]
    if len(eds) > 1:                      # a choice is coming, so MusicBrainz's own picture is offered with the rest
        caa = from_caa(al)
        if caa:
            rows.append((f"MusicBrainz's cover, from {caa[1]} · {len(caa[0]) // 1024} KB", caa))
    if rows:
        choice = pick(rows, True, sure)
        if choice is None:
            return False                  # skipped, or nobody to ask
        got = choice if isinstance(choice, tuple) else from_apple(choice)
        if not (got and kind(got[0])) and len(eds) == 1:
            got = from_caa(al)            # Apple has the album but no usable picture: MusicBrainz, as before
    else:
        got = from_caa(al)
    if not (got and kind(got[0])):
        print("   No cover found on Apple Music or the Cover Art Archive.")
        return False
    data, where = got
    part = os.path.join(d, ".cover.part")
    with open(part, "wb") as fh:
        fh.write(data)
    for old in have:
        os.replace(old, old + ".old")
    os.replace(part, os.path.join(d, "cover" + kind(data)))
    print(f"   Saved cover{kind(data)} from {where} ({len(data) // 1024} KB).")
    return True


def stamp(f):
    try:
        st = os.stat(f)
        return st.st_mtime_ns, st.st_size
    except OSError:
        return None


def animate(al, _force):
    eds, sure = editions(al)
    moving = [e for e in eds if e["moves"]]
    if not moving:
        print("   Apple Music has no animated cover for it." if eds else "   Apple Music doesn't seem to have it.")
        return False
    for e in eds:
        if not e["moves"]:
            print("   No animated cover on Apple Music: " + e["text"].split("\n")[0])
    choice = pick([(e["text"], e) for e in moving], moving[0] is eds[0], sure)
    if not choice:
        return False
    f = os.path.join(al["path"], "cover.webp")
    before = stamp(f)
    subprocess.run([sys.executable, os.path.join(HERE, "cover_upgrade.py"), "--animated", "--path", al["path"],
                    "--apple-id", choice["id"], "--storefront", choice["sf"], *ENCODE],
                   env=dict(os.environ, AM_TOKEN=ac.get_token()))
    return stamp(f) != before


def main(argv):
    animated = check = force = False
    while argv and argv[0] in ("--animated", "-c", "-f"):
        animated, check, force = animated or argv[0] == "--animated", check or argv[0] == "-c", force or argv[0] == "-f"
        argv = argv[1:]
    query = " ".join(argv).strip()
    if not query:
        print(USAGE)
        return 1
    albums = library_albums(query)
    if not albums:
        print(f"No album matches '{query}'.")
        return 3
    many = len(albums) > 1
    if many:
        print(f"{len(albums)} albums match '{query}':\n")
    for n, al in enumerate(albums, 1):
        print(f"{'  %d  ' % n if many else ''}{label(al)} · {songs(al['path'])} songs · id:{al['id']}")
        print(f"{'     ' if many else '   '}{has_now(al['path'])}")
    if check:
        return 3
    if many and not CAN_ASK:
        print(f"\nNothing changed: there is no terminal to ask which one in. Name one by its number, like this:  "
              f"{'fixanimcover' if animated else 'fixcover'} id:{albums[0]['id']}")
        return 3
    if many:
        got = ask("\nWhich one? A number, a for all of them, or Enter to cancel: ", len(albums), letters="a")
        if got is None:
            print("Cancelled, nothing changed.")
            return 3
        albums = albums if got == "a" else [albums[got - 1]]
    changed = []
    for al in albums:
        if many:
            print("\n" + label(al))
        try:
            if (animate if animated else still)(al, force):
                changed.append(al)
        except Exception as e:
            print(f"   The lookup failed ({e}).")
    if changed:
        print("\nNow:")
        for al in changed:
            print(f"  {label(al)}\n     {has_now(al['path'])}")
    return 0 if changed else 3


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except KeyboardInterrupt:
        print("\nStopped.")
        sys.exit(3)
