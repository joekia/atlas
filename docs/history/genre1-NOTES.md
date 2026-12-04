# genre1 and genre2: genrecap tidies genres on every import (Dec 4, 2026)

TODO #5. genrecap plugin only (`plugins/genrecap.py`, deployed to the beets folder's `plugins/`). Doctor restarted;
Atlas untouched.

## What Joey saw

Albums imported from the Inbox had lowercase, uncapped genres in their files ("electronic, electroacoustic,
breakbeat" for Computer Controlled Acoustic Instruments, Part 2 in Feishin), though genrecap is set to fix capitals
and keep the top 3.

## What was found

- genrecap does load in Doctor's import helper (its `check` lists it). The problem was when it ran.
- It listened to `import_task_apply`. beets 2.14 sends that before the album exists (`_apply_choice` in
  `beets/importer/stages.py`), so genrecap only tidied the tracks in memory. Then `task.add` creates the album,
  applies MusicBrainz's album fields to it (lowercase genres) and stores it, which copies them onto the tracks in the
  library. Each later import stage (fetchart, autobpm, lyrics) reloads the tracks from the library, so the lowercase
  genres are what beets wrote into the files.
- beets writes tags only when it applied a match. For an as-is import (most Bandcamp releases) nothing tidied the
  files at all.
- 105 albums in the library have untidy genres: 45 only need capitals, 60 also have more than 3 (mostly broad ones
  like rock and pop listed 4th or later) or genres not on `genres.txt`.

## What changed

- genre1: genrecap is an import stage. beets runs those after the album is added and before it writes the files.
  Genres typed at import (the Inbox's genre field) keep every genre and only get their capitals fixed.
- genre2: for an as-is import, genrecap writes the genre tag itself (that tag only) once the files are in place.
- The plugin is in the repo now (`adopt-genrecap` in `deploy/nas-state.json`: a byte-identical copy, hash recorded by
  hand), so it ships like any other file.

## Checks

- `tests/beets/genrecap_import.sh`, run by `tools/nas-check.sh` in Doctor's image with real beets 2.14 and no
  network: a test source offers an album with MusicBrainz-style lowercase genres, and a do-nothing stage stands in for
  fetchart. Matched import, genres set at import, as-is import, and other tags left alone: the old plugin fails, the
  new one passes all four.
- `tests/run.py` all pass (the deploy test's fake NAS now makes each target's folder).

## Packages

- `genre1.tgz` sha256 `5f3191210135bea60d94bde35122f2b02197271f7270fda228e9a2da3e090e4b` (commit 2292679).
- `genre2.tgz` sha256 `b2497f442f05cd60d88e6fc7badbd3de417a2647da1e4a347b4ff3f4949c7994` (commit b70c95e).

Undo (newest first):

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-genre2.sh
```

## Installed

Dec 4, 2026, by Claude Code: genre1 then genre2, both `Done`. The live plugin's hash matches the repo; Doctor's helper
loads every configured plugin.

## The albums already in the library: tidied Dec 4

`docs/examples/genre1-tidy.py` tidies them the way genrecap now does on import. It backs up `library.db` and every
album's and track's genres (`backups/genre1-library/`), sets the tidy genres in beets, and writes only the genre tag
into each file (a plain beets write would also erase the barcode tag that 11 tracks have in their files but not in
beets). It refuses to run twice. Tested first on a scratch library in Doctor's image: preview, apply, refused second
apply, rollback.

The first attempt was blocked by Claude Code's permission check (a bulk rewrite of tags in the music files). Joey then
said "run it", and Claude Code ran `--apply` at 18:17 UTC Dec 4:

- `Tidied 105 album(s), 1886 file(s)`, no file it couldn't write, `Albums still untidy: 0`.
- A separate read-only check: all 105 albums have the planned genres in beets; all 1,886 tracks have them in beets
  and in the file's genre tag; nothing left untidy. Barcodes: 21 of the 22 tracks that had one in the file still do
  (the 22nd, "leech", had none before).
- Atlas rebuilt by itself at 18:20 UTC (rebuild1), 44 s, no error.

Navidrome picks up the changed files on its next scan, and Doctor's nightly check decodes them again.

Undo, from the TrueNAS shell (puts back every genre from `before.json`, in beets and in the files):

```
cd /mnt/Main/documents/code/atlas && sudo docker exec -i -e BEETSDIR=/config/beets ix-navidrome-doctor-1 /venv/bin/python - --rollback < docs/examples/genre1-tidy.py
```
