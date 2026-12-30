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
bad=0
if [ -z "$NODE" ]; then
  echo "  skipped JavaScript: deepcrate's container isn't there to borrow node from"
else
  sudo -n docker run --rm --network none --entrypoint node -v "$R/app/js:/js:ro" "$NODE" -e '
    const fs = require("fs"); let bad = 0, n = 0;
    for (const f of fs.readdirSync("/js").filter((f) => f.endsWith(".js"))) {
      n++; try { new Function(fs.readFileSync("/js/" + f, "utf8")); } catch (e) { bad++; console.log("  FAIL", f, e.message); }
    }
    console.log("  node " + process.version + ": " + n + " app scripts parse" + (bad ? ", " + bad + " FAILED" : ""));
    process.exit(bad ? 1 : 0);' || bad=1
  # the lyrics component as the NAS build ships it (its fetch taken away) has to parse too, and the page's clock has to keep time
  sudo -n docker run --rm --network none --entrypoint node -v "$R/app/js:/js:ro" -v "$R/tests/lyrics_clock.js:/t/lyrics_clock.js:ro" "$NODE" -e '
    const fs = require("fs");
    try { new Function("const fetch = 0;\n" + fs.readFileSync("/js/vendor/am-lyrics.js", "utf8")); console.log("  node: the lyrics component parses with its fetch taken away"); }
    catch (e) { console.log("  FAIL vendor/am-lyrics.js", e.message); process.exit(1); }' || bad=1
  sudo -n docker run --rm --network none --entrypoint node -v "$R/app/js:/js:ro" -v "$R/tests/lyrics_clock.js:/t/lyrics_clock.js:ro" "$NODE" /t/lyrics_clock.js /js/lyrics.js || bad=1
  # animated covers: which file a cover asks for, when it swaps, and when it goes back to the still one
  sudo -n docker run --rm --network none --entrypoint node -v "$R/app/js:/js:ro" -v "$R/tests/live_cover.js:/t/live_cover.js:ro" "$NODE" /t/live_cover.js /js/core.js || bad=1
  # the album page's link to its MusicBrainz release (or Spotify album)
  sudo -n docker run --rm --network none --entrypoint node -v "$R/app/js:/js:ro" -v "$R/tests/album_id.js:/t/album_id.js:ro" "$NODE" /t/album_id.js /js/pages.js || bad=1
  # the Inbox's question before Replace puts more than one album in the trash
  sudo -n docker run --rm --network none --entrypoint node -v "$R/app/js:/js:ro" -v "$R/tests/inbox_replace.js:/t/inbox_replace.js:ro" "$NODE" /t/inbox_replace.js /js/inbox.js || bad=1
  # the History page: what its search reads as a date, a time or a name, and where a listening session ends
  sudo -n docker run --rm --network none --entrypoint node -v "$R/app/js:/js:ro" -v "$R/tests/history_search.js:/t/history_search.js:ro" "$NODE" /t/history_search.js /js/history.js || bad=1
fi
if [ -z "$PY" ]; then
  echo "  skipped Python 3.12: Atlas's container isn't there to borrow Python from"
else
  sudo -n docker run --rm --network none -v "$R:/src:ro" "$PY" python3 -c '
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
fi
if [ -n "$PY" ]; then
  for t in test_folders.py test_videos.py test_playlist_memory.py test_moments.py test_readings.py test_words.py test_repair_api.py test_connect.py test_english_lyrics.py test_vibe.py test_way.py test_playlists.py test_serve.py test_songkeys.py test_credits.py test_soulseek.py test_spotify_playlists.py test_releases.py test_quickadd.py; do
    out=$(sudo -n docker run --rm --network none -v "$R:/src:ro" "$PY" python3 /src/tests/$t 2>&1) \
      && echo "  python 3.12: tests/$t ($(echo "$out" | tail -1))" || { echo "$out" | grep -v '^  ok'; echo "  FAIL tests/$t"; bad=1; }
  done
  # These need Pillow or numpy, which Atlas's container keeps in Atlas's own folder.
  LIBS=/mnt/Main/apps/beets/config/beets/atlas/py
  # Talk a vibe's numbers, and its model against what AudioMuse's own copy says (its files came with vibemodel1).
  MODEL=/mnt/Main/apps/beets/config/beets/atlas/vibe/model
  out=$(sudo -n docker run --rm --network none -e PYTHONUSERBASE=/libs -v "$LIBS:/libs:ro" $(sudo -n test -f "$MODEL/words.bin" && echo "-v $MODEL:/model:ro") \
    -v "$R:/src:ro" "$PY" python3 /src/tests/vibe_sound.py 2>&1) \
    && echo "  python 3.12: tests/vibe_sound.py ($(echo "$out" | grep skipped; echo "$out" | tail -1))" || { echo "$out" | grep -v '^  ok'; echo "  FAIL tests/vibe_sound.py"; bad=1; }
  # The way between two songs, through libraries that are made up.
  out=$(sudo -n docker run --rm --network none -e PYTHONUSERBASE=/libs -v "$LIBS:/libs:ro" -v "$R:/src:ro" "$PY" python3 /src/tests/way_sound.py 2>&1) \
    && echo "  python 3.12: tests/way_sound.py ($(echo "$out" | tail -1))" || { echo "$out" | grep -v '^  ok'; echo "  FAIL tests/way_sound.py"; bad=1; }
  for t in test_looks.py test_stories.py test_contact.py; do
    out=$(sudo -n docker run --rm --network none -e PYTHONUSERBASE=/libs -v "$LIBS:/libs:ro" -v "$R:/src:ro" "$PY" python3 /src/tests/$t 2>&1) \
      && echo "  python 3.12: tests/$t ($(echo "$out" | tail -1))" || { echo "$out" | grep -v '^  ok'; echo "  FAIL tests/$t"; bad=1; }
  done
fi
DOC=$(img ix-navidrome-doctor-1)
if [ -z "$DOC" ]; then
  echo "  skipped beets: Doctor's container isn't there to borrow beets from"
else
  echo "  beets in Doctor's image: imports with genrecap"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/plugins/genrecap.py:/plugins/genrecap.py:ro" \
    -v "$R/tests/beets/fakesource.py:/plugins/fakesource.py:ro" -v "$R/tests/beets/otherstage.py:/plugins/otherstage.py:ro" \
    -v "$R/tests/beets/genrecap_import.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: delete an album, put it back"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/trash_restore.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: rename an album and its disambiguation"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/rename.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: English names (engtitles plugin, Atlas's editor)"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" -v "$R/plugins:/plugins:ro" \
    -v "$R/tests/beets/english.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: English names Doctor finds by itself (MusicBrainz aliases, Apple, readings)"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" -v "$R/plugins:/plugins:ro" \
    -v "$R/tests/beets/english_find.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: artists' English names (Atlas's editor, carried over on import)"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" -v "$R/plugins:/plugins:ro" \
    -v "$R/tests/beets/artist_english.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: the split1 one-off (titles that carry their English name), apply and rollback"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R:/src:ro" "$DOC" /src/tests/beets/split_titles.sh || bad=1
  echo "  beets in Doctor's image: Inbox imports run beets' hooks with Doctor's Python, keep the animated cover"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/inbox_import.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: Inbox merge into an album you have (live check for copies, same-title guard)"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/inbox_merge.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: two albums under one name in the Inbox (Replace, Merge, Skip), and two editions of one"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/inbox_twins.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: one press for the songs of a playlist's Get all"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/inbox_getall.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: songs of one album that came one by one (one folder, one import, Undo, Take apart, merge)"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/inbox_bundle.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: Spotify album links in the Inbox (lookup, import, merge)"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/inbox_spotify.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: trash one file out of an Inbox folder (JSON API, refusals, Undo puts it back)"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/inbox_file.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: a second copy beets puts on a missing track is marked, and the folder isn't ready"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/inbox_odd.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: the musical key into song files (one tag, never over a key that is there), and the undo"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R/doctor:/doctor:ro" \
    -v "$R/tests/beets/songkeys.sh:/check.sh:ro" "$DOC" /check.sh || bad=1
  echo "  beets in Doctor's image: fixcover and fixanimcover ask which album and which edition, in a real terminal"
  sudo -n docker run --rm --network none --entrypoint sh -v "$R:/src:ro" "$DOC" /src/tests/beets/fixcover.sh || bad=1
fi
ND=$(img ix-navidrome-navidrome-1)
if [ -z "$DOC" ] || [ -z "$ND" ]; then
  echo "  skipped Navidrome: Doctor's or Navidrome's container isn't there to borrow from"
else
  echo "  Navidrome (a throwaway copy, no network out): Doctor makes and fills imported playlists"
  out=$(sudo -n env ND_IMAGE="$ND" DOC_IMAGE="$DOC" bash "$R/tests/navidrome/playlists.sh" 2>&1) \
    && echo "    $(echo "$out" | tail -1)" || { echo "$out" | grep -v '^  ok'; echo "  FAIL tests/navidrome/playlists.sh"; bad=1; }
  echo "  Navidrome (a throwaway copy, a pretend ListenBrainz, no network out): old listens go in once, and stay there"
  out=$(sudo -n env ND_IMAGE="$ND" DOC_IMAGE="$DOC" bash "$R/tests/navidrome/plays.sh" 2>&1) \
    && echo "    $(echo "$out" | tail -1)" || { echo "$out" | grep -v '^  ok'; echo "  FAIL tests/navidrome/plays.sh"; bad=1; }
  echo "  Navidrome (a throwaway copy, no network out): Atlas keeps earlier versions of its playlists, and moments in its songs, and only reads"
  out=$(sudo -n env ND_IMAGE="$ND" DOC_IMAGE="$DOC" bash "$R/tests/navidrome/memory.sh" 2>&1) \
    && echo "    $(echo "$out" | tail -1)" || { echo "$out" | grep -v '^  ok'; echo "  FAIL tests/navidrome/memory.sh"; bad=1; }
  echo "  Navidrome (a throwaway copy, no network out): one song is repaired, stays the same song, and comes back with Undo"
  out=$(sudo -n env ND_IMAGE="$ND" DOC_IMAGE="$DOC" bash "$R/tests/navidrome/repair.sh" 2>&1) \
    && echo "    $(echo "$out" | tail -1)" || { echo "$out" | grep -v '^  ok'; echo "  FAIL tests/navidrome/repair.sh"; bad=1; }
fi
exit $bad
