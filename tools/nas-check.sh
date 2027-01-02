#!/bin/bash
# Checks for when the repo is on the NAS itself, which has neither Python 3.12, node nor beets.
#
#   bash tools/nas-check.sh
#
# Borrows the images of apps that are already running: Atlas's (Python 3.12), deepcrate's (node) and Doctor's (beets,
# for real imports with genrecap, deleting and restoring an album, and renaming one: tests/beets/). Each check
# runs in a throwaway container with no network and the repo mounted read-only, so nothing can change. Needs sudo for
# docker. tests/run.py does everything else and runs fine on the NAS's own Python.
set -u
R=$(cd "$(dirname "$0")/.." && pwd)
img() { sudo -n docker inspect "$1" --format '{{.Image}}' 2>/dev/null; }
PY=$(img ix-navidrome-atlas-1)
NODE=$(img ix-deepcrate-deepcrate-1)
DOC=$(img ix-navidrome-doctor-1)
ND=$(img ix-navidrome-navidrome-1)
# What Atlas's container keeps in Atlas's own folder: Pillow and numpy, and the model of Talk a vibe (vibemodel1).
LIBS=/mnt/Main/apps/beets/config/beets/atlas/py
MODEL=/mnt/Main/apps/beets/config/beets/atlas/vibe/model
FFMPEG=/mnt/Main/apps/beets/config/beets/bin/ffmpeg
bad=0

# A command in a throwaway container without a network: `box OPTIONS... IMAGE COMMAND...`.
box() { sudo -n docker run --rm --network none "$@"; }
# A script in tests/ and the page's file it tries.
node_test() { box --entrypoint node -v "$R/app/js:/js:ro" -v "$R/tests:/t:ro" "$NODE" "/t/$1" "/js/$2" || bad=1; }
# Runs a command and shows its last line, or everything that went wrong: `last BEFORE NAME COMMAND...`.
last() {
  local before=$1 name=$2 out
  shift 2
  if out=$("$@" 2>&1); then echo "$before$(echo "$out" | grep '^  skipped'; echo "$out" | tail -1)"
  else echo "$out" | grep -v '^  ok'; echo "  FAIL tests/$name"; bad=1; fi
}
py_test() { last "  python 3.12: tests/$1: " "$1" box "${@:2}" -v "$R:/src:ro" "$PY" python3 "/src/tests/$1"; }
# A script in tests/beets/, with real beets and Doctor's own code.
beets_test() {
  echo "  beets in Doctor's image: $1"
  box --entrypoint sh -v "$R:/src:ro" -v "$R/doctor:/doctor:ro" -v "$R/plugins:/plugins:ro" -e PYTHONPATH=/src/tests/beets "$DOC" "/src/tests/beets/$2" || bad=1
}
navidrome_test() {
  echo "  Navidrome (a throwaway copy, no network out): $1"
  last "    " "navidrome/$2" sudo -n env ND_IMAGE="$ND" DOC_IMAGE="$DOC" bash "$R/tests/navidrome/$2"
}

if [ -z "$NODE" ]; then
  echo "  skipped JavaScript: deepcrate's container isn't there to borrow node from"
else
  box --entrypoint node -v "$R/app/js:/js:ro" "$NODE" -e '
    const fs = require("fs"); let bad = 0, n = 0;
    for (const f of fs.readdirSync("/js").filter((f) => f.endsWith(".js"))) {
      n++; try { new Function(fs.readFileSync("/js/" + f, "utf8")); } catch (e) { bad++; console.log("  FAIL", f, e.message); }
    }
    console.log("  node " + process.version + ": " + n + " app scripts parse" + (bad ? ", " + bad + " FAILED" : ""));
    process.exit(bad ? 1 : 0);' || bad=1
  # the lyrics component as the NAS build ships it (its fetch taken away) has to parse too, and the page's clock has to keep time
  box --entrypoint node -v "$R/app/js:/js:ro" "$NODE" -e '
    const fs = require("fs");
    try { new Function("const fetch = 0;\n" + fs.readFileSync("/js/vendor/am-lyrics.js", "utf8")); console.log("  node: the lyrics component parses with its fetch taken away"); }
    catch (e) { console.log("  FAIL vendor/am-lyrics.js", e.message); process.exit(1); }' || bad=1
  node_test lyrics_clock.js lyrics.js
  node_test live_cover.js core.js             # animated covers: which file a cover asks for, when it swaps, and when it goes back
  node_test album_id.js pages.js              # the album page's link to its MusicBrainz release (or Spotify album)
  node_test inbox_replace.js inbox.js         # the Inbox's question before Replace puts more than one album in the trash
  node_test history_search.js history.js      # what History's search reads as a date, a time or a name, and where a session ends
fi
if [ -z "$PY" ]; then
  echo "  skipped Python 3.12: Atlas's container isn't there to borrow Python from"
else
  box -v "$R:/src:ro" "$PY" python3 -c '
import glob, sys
bad = 0
for f in sorted(sum((glob.glob("/src/%s/*.py" % d) for d in ("server", "doctor", "plugins", "scripts", "tests", "deploy", "tools")), [])):
    try:
        compile(open(f, encoding="utf-8").read(), f, "exec")
    except SyntaxError as e:
        bad += 1
        print("  FAIL", f[5:], e)
print("  python %d.%d: every .py compiles" % sys.version_info[:2] if not bad else "  %d FAILED" % bad)
sys.exit(1 if bad else 0)' || bad=1
  for t in test_folders.py test_videos.py test_playlist_memory.py test_moments.py test_readings.py test_words.py test_repair_api.py test_album.py test_whole_album.py test_connect.py test_daily_mix.py test_backup.py test_english_lyrics.py test_vibe.py test_way.py test_playlists.py test_serve.py test_songkeys.py test_credits.py test_soulseek.py test_spotify_playlists.py test_releases.py test_quickadd.py; do
    py_test $t
  done
  for t in test_looks.py test_stories.py test_contact.py way_sound.py; do
    py_test $t -e PYTHONUSERBASE=/libs -v "$LIBS:/libs:ro"
  done
  # The Opus copies, with the ffmpeg that makes them.
  py_test test_copies.py $(sudo -n test -f "$FFMPEG" && echo "-v $FFMPEG:/ffmpeg:ro -e ATLAS_FFMPEG=/ffmpeg")
  # Talk a vibe's numbers, and its model against what AudioMuse's own copy says.
  py_test vibe_sound.py -e PYTHONUSERBASE=/libs -v "$LIBS:/libs:ro" $(sudo -n test -f "$MODEL/words.bin" && echo "-v $MODEL:/model:ro")
fi
if [ -z "$DOC" ]; then
  echo "  skipped beets: Doctor's container isn't there to borrow beets from"
else
  beets_test "imports with genrecap" genrecap_import.sh
  beets_test "delete an album, put it back" trash_restore.sh
  beets_test "rename an album and its disambiguation" rename.sh
  beets_test "English names (engtitles plugin, Atlas's editor)" english.sh
  beets_test "English names Doctor finds by itself (MusicBrainz aliases, Apple, readings)" english_find.sh
  beets_test "artists' English names (Atlas's editor, carried over on import)" artist_english.sh
  beets_test "the split1 one-off (titles that carry their English name), apply and rollback" split_titles.sh
  beets_test "Inbox imports run beets' hooks with Doctor's Python, keep the animated cover" inbox_import.sh
  beets_test "Inbox merge into an album you have (live check for copies, same-title guard)" inbox_merge.sh
  beets_test "two albums under one name in the Inbox (Replace, Merge, Skip), and two editions of one" inbox_twins.sh
  beets_test "one press for the songs of a playlist's Get all" inbox_getall.sh
  beets_test "songs of one album that came one by one (one folder, one import, Undo, Take apart, merge)" inbox_bundle.sh
  beets_test "Spotify album links in the Inbox (lookup, import, merge)" inbox_spotify.sh
  beets_test "trash one file out of an Inbox folder (JSON API, refusals, Undo puts it back)" inbox_file.sh
  beets_test "a second copy beets puts on a missing track is marked, and the folder isn't ready" inbox_odd.sh
  beets_test "the musical key into song files (one tag, never over a key that is there), and the undo" songkeys.sh
  beets_test "an album's settings: another name, importing it again, and their Undo" album_names.sh
  beets_test "an album's settings: covers, still and moving, and their Undo (a made-up Apple Music)" album_cover.sh
  beets_test "an album's settings: Doctor is killed in the middle and finishes at the next start (3 minutes)" album_stop.sh
  beets_test "fixcover and fixanimcover ask which album and which edition, in a real terminal" fixcover.sh
fi
if [ -z "$DOC" ] || [ -z "$ND" ]; then
  echo "  skipped Navidrome: Doctor's or Navidrome's container isn't there to borrow from"
else
  navidrome_test "Doctor makes and fills imported playlists" playlists.sh
  navidrome_test "old listens go in once, and stay there (a pretend ListenBrainz)" plays.sh
  navidrome_test "Atlas keeps earlier versions of its playlists, and moments in its songs, and only reads" memory.sh
  navidrome_test "an album's name, release and cover change, and every song and the album keep what Navidrome knows of them" album.sh
  navidrome_test "one song is repaired, stays the same song, and comes back with Undo" repair.sh
fi
exit $bad
