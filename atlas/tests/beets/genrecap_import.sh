#!/bin/sh
# Real beets imports with genrecap, run by tools/nas-check.sh inside a throwaway copy of Doctor's container (no
# network). /plugins holds plugins/genrecap.py. The two test plugins are next to this script: fakesource offers an
# album with MusicBrainz-style lowercase genres, otherstage is a do-nothing import stage like fetchart or autobpm.
# The test files carry lowercase genre tags too, for the as-is import.
# Prints one line per check and exits 1 if any failed.
set -e
T=$(mktemp -d)
printf 'electronic\nidm\nbreakbeat\nambient\njazz\nhip hop\n' > $T/genres.txt
cat > $T/config.yaml <<CFG
directory: $T/lib
library: $T/lib.db
pluginpath: [/plugins, /src/tests/beets]
plugins: [fakesource, genrecap, otherstage]
fakesource:
  data_source_mismatch_penalty: 0.0
genrecap:
  count: 3
  whitelist: $T/genres.txt
import:
  write: yes
  copy: yes
  quiet: yes
  quiet_fallback: skip
CFG
mkdir -p $T/in
for n in 1 2; do ffmpeg -loglevel error -f lavfi -i anullsrc=r=44100:cl=stereo -t 1 $T/in/0$n.flac; done
/venv/bin/python - "$T" <<'PY'
import sys, mutagen
for n in (1, 2):
    f = mutagen.File("%s/in/0%d.flac" % (sys.argv[1], n))
    f.update(album="Test", albumartist="X", artist="X", title="Song %d" % n, tracknumber=str(n), barcode="123")
    f["genre"] = ["electronic", "idm", "breakbeat", "ambient"]
    f.save()
PY
run() {
  rm -rf $T/lib $T/lib.db
  BEETSDIR=$T /venv/bin/beet -c $T/config.yaml import "$@" $T/in >/dev/null 2>&1
  BEETSDIR=$T /venv/bin/beet -c $T/config.yaml ls -a -f '$genres'
}
bad=0
check() {
  got_db=$1; want=$2; name=$3
  got_files=$(/venv/bin/python -c "import glob, mutagen; print(sorted({'; '.join(mutagen.File(p).get('genre') or []) for p in glob.glob('$T/lib/**/*.flac', recursive=True)}))")
  if [ "$got_db" = "$want" ] && [ "$got_files" = "['$want']" ]; then echo "  ok   $name"; else echo "  FAIL $name: beets has '$got_db', the files have $got_files"; bad=1; fi
}
check "$(run)" "Electronic; IDM; Breakbeat" "a matched import: capitals fixed and the top 3 kept, in beets and in the files"
check "$(run --set 'genres=jazz; hip hop; lo-fi hip hop')" "Jazz; Hip Hop; Lo-Fi Hip Hop" "genres set at import keep every one, with capitals fixed"
check "$(run -A)" "Electronic; IDM; Breakbeat" "an as-is import (beets writes no tags): genrecap writes the genre tag itself"
barcodes=$(/venv/bin/python -c "import glob, mutagen; print(sorted({''.join(mutagen.File(p).get('barcode') or []) for p in glob.glob('$T/lib/**/*.flac', recursive=True)}))")
if [ "$barcodes" = "['123']" ]; then echo "  ok     and leaves the other tags alone"; else echo "  FAIL   other tags changed: barcode $barcodes"; bad=1; fi
rm -rf $T
exit $bad
