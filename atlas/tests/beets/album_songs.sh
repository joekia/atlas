# The made-up library of the album_*.sh checks, sourced by them: one album with a song of every kind of file that is on the NAS (short and
# silent), each with all sorts of tags and a picture, two albums of one name, and one more. Also beets' settings, a source of releases
# (albumsource.py), a plugin that writes down whatever an import would have told it, and Doctor's settings.
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: [/plugins, /src/tests/beets]
plugins: [albumsource, albumears]
paths:
  default: \$albumartist/(\$year) \$album%aunique{}/\$track \$title
import: {write: yes, copy: yes, quiet: yes, duplicate_action: keep}
musicbrainz: {data_source_mismatch_penalty: 0}
CFG
mkdir -p $T/in/Low $T/in/Same1 $T/in/Same2 $T/in/Solo $T/data $T/review
S="-nostdin -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1"
ffmpeg $S "$T/in/Low/1.flac"; ffmpeg $S "$T/in/Low/2.mp3"; ffmpeg $S -c:a aac "$T/in/Low/3.m4a"; ffmpeg $S -c:a libopus "$T/in/Low/4.opus"
for d in Same1 Same2 Solo; do ffmpeg $S "$T/in/$d/1.flac"; done
/venv/bin/python - "$T" <<'PY'
import io, sys
import mutagen
from mutagen.id3 import TXXX
from mutagen.mp4 import MP4FreeForm
from mediafile import Image, ImageType, MediaFile
from PIL import Image as Draw
T = sys.argv[1]
box = io.BytesIO()
Draw.new("RGB", (90, 90), (200, 40, 40)).save(box, "PNG")
for n, (title, ext) in enumerate((("Alpha", "flac"), ("Bravo", "mp3"), ("Charlie", "m4a"), ("Delta", "opus")), 1):
    path = "%s/in/Low/%d.%s" % (T, n, ext)
    m = MediaFile(path)
    m.update(dict(title=title, artist="Kites", artists=["Kites"], albumartist="Kites", album="Low Tide", albumdisambig="my own words", year=1999, month=3, track=n, tracktotal=4, disc=1, disctotal=1,
                  genres=["Rock", "Folk"], lyrics="[00:01.00]Paper boats, later", bpm=120, initial_key="Am", label="Old Water", country="US", barcode="0123456789012", media="CD", albumtypes=["album"],
                  mb_albumid="fake-old", mb_trackid="o%d" % n, mb_albumartistid="artist-1", mb_artistid="artist-1", catalognum="OW 1", albumartist_sort="Kites (the English name)", artist_sort="Kites (the English name)",
                  comments="ripped by me"))
    m.images = [Image(box.getvalue(), "front", ImageType.front)]
    m.save()
    f = mutagen.File(path)
    for name, value in (("my_own_tag", "kept"), ("albumversion", "Tide (English)"), ("subtitle", "Second name")):
        if ext == "mp3":
            f.tags.add(TXXX(3, name, value))
        elif ext == "m4a":
            f.tags["----:com.apple.iTunes:" + name] = [MP4FreeForm(value.encode())]
        else:
            f.tags[name] = value
    f.save()
for d, name, year in (("Same1", "Same", 2001), ("Same2", "Same", 1994), ("Solo", "Solo", 2005)):
    m = MediaFile("%s/in/%s/1.flac" % (T, d))
    m.update(dict(title=d, artist="Kites", albumartist="Kites", album=name, year=year, track=1))
    m.save()
PY
export BEETSDIR=$T DOCTOR_DATA=$T/data DOCTOR_REVIEW=$T/review DOCTOR_INBOX_TRASH=$T/inbox-trash DOCTOR_INTAKE=$T/intake DOCTOR_QUARANTINE=$T/quarantine \
  DOCTOR_SLSKD_DONE=$T/complete DOCTOR_PY=/venv/bin/python ND_USER= DOCTOR_ATLAS_URL=http://127.0.0.1:9 DOCTOR_ALBUM_WAIT=4 DOCTOR_ALBUM_BEETS=$T/beets_half.py
/venv/bin/beet -c $T/config.yaml import -A $T/in/Low $T/in/Same1 $T/in/Same2 $T/in/Solo >/dev/null 2>&1
/venv/bin/beet -c $T/config.yaml modify -ay "Low Tide" mine=kept >/dev/null 2>&1
/venv/bin/beet -c $T/config.yaml modify -ayW "Low Tide" albumversion="Tide (English)" >/dev/null 2>&1
/venv/bin/beet -c $T/config.yaml modify -yW "album:Low Tide" subtitle="Second name" >/dev/null 2>&1
# album_beets.py as it is, but with a way to break off: $T/break holds which file of a writing fails, and $T/kill at which one of which
# command ("write 2") Doctor and this are killed.
cat > $T/beets_half.py <<'PY'
import os, signal, sys
sys.path.insert(0, "/doctor")
import album_beets as b
T, real, count = os.environ["T"], b.save, [0]
def at(name):
    try:
        what, n = open("%s/%s" % (T, name)).read().split()
        return int(n) if what == sys.argv[1] else 0
    except OSError:
        return 0
def stop():
    os.remove(T + "/kill")
    os.kill(os.getppid(), signal.SIGKILL)
    os.kill(os.getpid(), signal.SIGKILL)
def save(f, path, room):
    count[0] += 1
    if count[0] == at("break"):
        raise OSError("the disk is full.")
    if count[0] == at("kill"):
        b.guard(path, room)                    # the song is half written: its first bytes are gone
        with open(path, "r+b") as fh:
            fh.write(b"\0" * 2000)
        stop()
    real(f, path, room)
b.save = save
if sys.argv[1] == "place":
    from beets.library import Item
    move = Item.move_file
    def moved(self, *a, **k):
        move(self, *a, **k)
        count[0] += 1
        if count[0] == at("kill"):
            stop()
    Item.move_file = moved
b.main()
PY
