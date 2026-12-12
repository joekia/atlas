#!/bin/sh
# fixcover and fixanimcover with real beets and a real terminal, run by tools/nas-check.sh inside a throwaway copy of
# Doctor's container (no network). /src is the repo. The library is a regular album and its deluxe edition, the pair
# that used to get one cover between them. Apple Music and the encoder are stood in for; beets, the listing, the
# questions typed into a pseudo-terminal, the folder that gets the file and cover_upgrade.py's own swap are real.
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
plugins: []
paths:
  default: \$albumartist/(\$year) \$album%aunique{}/\$track \$title
import:
  write: yes
  copy: yes
  quiet: yes
  duplicate_action: keep
CFG
mkdir -p $T/in/Reg $T/in/Dlx $T/in/Other $T/py $T/scripts
for d in Reg/01 Reg/02 Dlx/01 Dlx/02 Dlx/03 Other/01; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/in/$d.flac; done
/venv/bin/python - "$T" <<'TAGS'
import sys, mutagen
T = sys.argv[1]
for d, album, songs in (("Reg", "Portal", 2), ("Dlx", "Portal (The Otherside)", 3), ("Other", "Find a Way", 1)):
    for n in range(1, songs + 1):
        f = mutagen.File("%s/in/%s/0%d.flac" % (T, d, n))
        f.update(album=album, albumartist="Balu Brigada", artist="Balu Brigada", title="%s %d" % (d, n), tracknumber=str(n), date="2025")
        f.save()
TAGS
BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import -A $T/in/Reg $T/in/Dlx $T/in/Other >/dev/null 2>&1

# Apple Music, the Cover Art Archive and the encoder, stood in for. Python loads sitecustomize by itself, so the
# catalogue is made up before fixcover.py imports animated_cover; cover_upgrade.py gets its encoder swapped below.
: > $T/py/am_hls_fix.py
cat > $T/py/sitecustomize.py <<'STANDIN'
import os, types
CATALOG = {"222": ("Portal (The Otherside)", "2026-12-04", 16), "111": ("Portal", "2025-08-29", 12)}


def _apple(ac):
    ac.search_albums = lambda sf, term: [{"id": i, "attributes": {"name": n, "artistName": "Balu Brigada", "releaseDate": d, "trackCount": t}}
                                         for i, (n, d, t) in CATALOG.items()] if sf == "us" else []
    ac.amp_get = lambda path, params=None: {"data": [{"id": i, "attributes": {
        "name": CATALOG[i][0], "url": "https://music.apple.com/us/album/x/" + i,
        "artwork": {"url": "https://art.example/%s/{w}x{h}.{f}" % i, "width": 4000, "height": 4000},
        "editorialVideo": {"motionDetailSquare": {"video": "https://video.example/%s.m3u8" % i}}}} for i in (params or {}).get("ids", "").split(",")]}
    ac.session.get = lambda url, **kw: types.SimpleNamespace(status_code=200 if "art.example" in url else 404, raise_for_status=lambda: None,
                                                             content=b"\xff\xd8\xff apple " + url.split("/")[3].encode())
    ac.get_token = lambda refresh=False: "TOKEN-FOR-TESTS"
    ac.time = types.SimpleNamespace(sleep=lambda s: None)


def _encoder(cu):
    cu.motion_sources = lambda aid, token, sf: [("https://video.example/%s.m3u8" % aid, 1080, 1080, "avc1")]

    def encode_fit(url, w, tmp, args):          # an animated WebP's header (VP8X, animation flag, 1080 x 1080), named by its source
        with open(tmp, "wb") as f:
            f.write(b"RIFF\x00\x00\x00\x00WEBPVP8X\x0a\x00\x00\x00\x02\x00\x00\x00" + (1079).to_bytes(3, "little") * 2 + b" from " + url.encode())
        return types.SimpleNamespace(returncode=0, stderr=""), False
    cu.encode_fit = encode_fit


if os.environ.get("FIXCOVER_TEST"):
    import animated_cover
    _apple(animated_cover)
STANDIN
# cover_upgrade.py is started as a script, so its encoder can't be swapped from outside: the test's scripts folder
# holds a copy with the stand-in called just before its `if __name__` guard. The rest of the file is as released.
cp /src/scripts/fixcover.py /src/scripts/animated_cover.py $T/scripts/
/venv/bin/python - "$T" <<'COPY'
import sys
T = sys.argv[1]
src = open("/src/scripts/cover_upgrade.py", encoding="utf-8").read().rstrip("\n") + "\n"
guard = '\n\nif __name__ == "__main__":\n    main()\n'
assert src.endswith(guard), "cover_upgrade.py no longer ends with its __main__ guard"
open(T + "/scripts/cover_upgrade.py", "w", encoding="utf-8").write(
    src[:-len(guard)] + "\n\nimport sitecustomize\nsitecustomize._encoder(sys.modules[__name__])\n" + guard)
COPY
cat > $T/interm.py <<'TTY'
"""Run a command in a pseudo-terminal, type the given lines, print what it showed and exit with its code."""
import os, pty, select, subprocess, sys
typed, cmd = sys.argv[1], sys.argv[2:]
master, slave = pty.openpty()
p = subprocess.Popen(cmd, stdin=slave, stdout=slave, stderr=slave, close_fds=True)
os.close(slave)
os.write(master, typed.encode().decode("unicode_escape").encode())
out = b""
while True:
    r, _, _ = select.select([master], [], [], 0.2)
    if r:
        try:
            chunk = os.read(master, 4096)
        except OSError:
            break
        if not chunk:
            break
        out += chunk
    elif p.poll() is not None:
        break
sys.stdout.write(out.decode("utf-8", "replace").replace("\r\n", "\n"))
sys.exit(p.wait())
TTY
mkdir -p /config/beets          # where cover_upgrade.py writes its report; this container is thrown away
export BEETSDIR=$T BEET_CMD="/venv/bin/beet -c $T/config.yaml" PYTHONPATH=$T/py:$T/scripts FIXCOVER_TEST=1 AM_TOKEN=TOKEN-FOR-TESTS
FC="/venv/bin/python $T/scripts/fixcover.py"
REG="$T/lib/Balu Brigada/(2025) Portal"
DLX="$T/lib/Balu Brigada/(2025) Portal (The Otherside)"
bad=0
check() { if [ "$2" = ok ]; then echo "  ok   $1"; else echo "  FAIL $1"; echo "$3" | sed 's/^/       /' | head -40; bad=1; fi; }
has() { case "$1" in *"$2"*) return 0;; esac; return 1; }
covers() { ls "$1" | grep -v '\.flac$' | tr '\n' ' '; }

set +e
out=$($FC -c portal </dev/null 2>&1); code=$?
if [ $code = 3 ] && has "$out" "2 albums match 'portal':" && has "$out" "Balu Brigada · Portal · 2025 · 2 songs · id:" \
   && has "$out" "Balu Brigada · Portal (The Otherside) · 2025 · 3 songs · id:" && ! has "$out" "Find a Way"; then r=ok; else r=no; fi
check "real beets: -c lists the two albums the name matches, with their songs and beets' numbers, and not a third" $r "$out"

out=$($FC --animated portal </dev/null 2>&1); code=$?
if [ $code = 3 ] && has "$out" "Nothing changed: there is no terminal to ask which one in." && has "$out" "fixanimcover id:" \
   && [ -z "$(covers "$REG")$(covers "$DLX")" ]; then r=ok; else r=no; fi
check "no terminal: two matches are listed and nothing is written" $r "$out"

out=$(/venv/bin/python $T/interm.py '\n' $FC --animated portal 2>&1); code=$?
if [ $code = 3 ] && has "$out" "Which one? A number, a for all of them, or Enter to cancel:" && has "$out" "Cancelled, nothing changed." \
   && [ -z "$(covers "$REG")$(covers "$DLX")" ]; then r=ok; else r=no; fi
check "in a terminal it asks which album, and Enter cancels" $r "$out"

out=$(/venv/bin/python $T/interm.py '2\n\n' $FC --animated portal 2>&1); code=$?
if [ $code = 0 ] && has "$out" "1  Portal (The Otherside) · Balu Brigada · 2026 · 16 songs    <- named most like the album" \
   && has "$out" "[1/1] Balu Brigada - Portal (The Otherside): animated -> 1080x1080" \
   && [ "$(covers "$DLX")" = "cover.webp " ] && grep -q "from https://video.example/222.m3u8" "$DLX/cover.webp" && [ -z "$(covers "$REG")" ]; then r=ok; else r=no; fi
check "typing 2 then Enter: cover_upgrade.py puts the deluxe edition's animated cover in the deluxe folder only" $r "$out
REG: $(covers "$REG")
DLX: $(covers "$DLX")"

out=$(/venv/bin/python $T/interm.py 'a\n\n\n' $FC --animated portal 2>&1); code=$?
if [ $code = 0 ] && grep -q "from https://video.example/111.m3u8" "$REG/cover.webp" && grep -q "from https://video.example/222.m3u8" "$DLX/cover.webp" \
   && has "$out" "Now:"; then r=ok; else r=no; fi
check "a, Enter, Enter: each album gets the animated cover of its own edition" $r "$out"

out=$(/venv/bin/python $T/interm.py '1\n2\n' $FC portal 2>&1); code=$?
if [ $code = 0 ] && [ "$(covers "$REG")" = "cover.jpg cover.webp " ] && grep -q "apple 222" "$REG/cover.jpg" && [ "$(covers "$DLX")" = "cover.webp " ]; then r=ok; else r=no; fi
check "fixcover: album 1, edition 2 on purpose: that still cover lands in album 1's folder and nowhere else" $r "$out
REG: $(covers "$REG")
DLX: $(covers "$DLX")"

id=$($FC -c "the otherside" </dev/null | sed -n 's/.* · id:\([0-9]*\)$/\1/p' | head -1)
out=$($FC id:$id </dev/null 2>&1); code=$?
if [ $code = 0 ] && grep -q "apple 222" "$DLX/cover.jpg" && has "$out" "No terminal to ask in: taking 1."; then r=ok; else r=no; fi
check "id:N names one album, and with no terminal the edition named exactly like it is taken" $r "$out"

rm -rf "$T"
exit $bad
