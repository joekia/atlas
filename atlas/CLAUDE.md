# Atlas + Library Doctor

Joey's self-hosted music companion, running on his TrueNAS NAS next to Navidrome:

- **Atlas** (`server/atlas.py` + `app/`): the web app at `/atlas/`. Sound map, library, wishlist, connections,
  stats, the listening history, the Inbox, and Doctor's issues.
- **Library Doctor** (`doctor/`): library health, the download check (intake), and the Inbox engine (beets lookups
  and imports). Served at `/doctor/` and through Atlas.

How it all runs: `docs/nas.md`. What happened so far and why: `docs/history/` (start with `start-here.md`).
Open work: `TODO.md`. A walk through the code for Joey: `docs/tour.md` (keep it current when paths or flows change).

## Working with Joey

- He wants consistency, not firefighting: a read-only check first, then a tested package with a checksum guard,
  a backup, a check, and a rollback. Never a quick fix straight on the NAS.
- When debugging, build the fix and install it on the NAS yourself (Dec 4, 2026: "your entire job is to push updates
  direct to NAS when debugging"). Don't stop to ask "should I build it?" or "should I install it?". Still go through
  the release path below, then check it live and tell him what changed and how to undo it. Ask first only before
  deleting or moving his music, or changing something outside the releases (slskd, beets config, TrueNAS apps).
- Go step by step. When a step is done, say what the next thing to tackle is.
- Commands for Joey to run himself: one paste, with `sudo`, and no lines starting with `#` (he pastes into the TrueNAS
  shell).
- Never print secrets (slskd API keys, deepcrate password, ListenBrainz token, Postgres password, Navidrome login,
  Apple Music token), and don't echo his contact email; mask it.
- No paid services and nothing that sells or mines his data. "No cost" includes his data not being sold.
- Addresses: the tailnet name `music.tail37e969.ts.net` or `100.100.152.72`. Never LAN IPs.
- Design: Agency FB Bold for headings, big numbers and labels only; IBM Plex Sans for body text and tables;
  dark by default (some Atlas pages have their own brighter themes). Fonts are in `app/fonts/`.
- Write plainly: say what happened and what he should do, in short sentences.
- Don't assume, check: when an answer depends on what's on the NAS, ask for a read-only check
  (`python3 deploy/fingerprint.py` prints one for the deployed files).

## The repo

- `app/`: the Atlas front end. `tools/build.py nas` builds `dist-nas/` (what goes to `atlas/app6` on the NAS).
  `tools/build.py artifact` builds the claude.ai prototype copy.
- `server/atlas.py`: Atlas's builder and server. `doctor/`: Doctor, the Inbox, the intake check, and
  `atlas_beets.py` (the beets helper Doctor runs as a subprocess).
- `deploy/`: the release tools. `targets.json` says where each file goes. `nas-state.json` is the record of what's
  on the NAS now. Only `mark_installed.py` changes it.
- `tests/run.py`: every check. `tests/test_deploy.py`: the release tools, end to end, on a fake NAS.
  `tests/test_wishlist.py`: the deepcrate hand-off against a fake deepcrate. Doctor's tests lift single functions out
  of `library_doctor.py` with `tests/pyextract.py`.
- The working copy lives on the NAS at `/mnt/Main/documents/code/atlas_app/atlas` (the `documents` share; moved
  there Dec 10, beside `atlas_desktop_client`). There's no Python
  3.12 or node on the NAS: `bash tools/nas-check.sh` runs both syntax checks in throwaway containers. git there may
  need `-c safe.directory=$PWD`.
- `plugins/genrecap.py`: beets' genre plugin (deployed to `plugins/` in the beets folder). `tests/beets/` and the
  third part of `tools/nas-check.sh` run real beets imports with it in Doctor's image.
- `scripts/animated_cover.py`: beets' `album_imported` hook (Apple Music animated `cover.webp`), deployed to the beets
  `scripts/` folder; `am_hunt.py` there reuses its token code. `tests/test_amtoken.py`.
- `scripts/fixcover.py`: Joey's `fixcover` and `fixanimcover` commands (still and animated cover for one album).
  `scripts/cover_upgrade.py` does the animated encode. `scripts/fixcover.sh` and `fixanimcover.sh` are the two
  small files his aliases run, in `/mnt/Main/apps/navidrome`, where releases don't reach (the one-off `covercmd1`
  put them there; change them the same way). `tests/test_fixcover.py`, `tests/beets/fixcover.sh`.
- `docs/examples/`: earlier one-off packages (config edits), the pattern for changes the generic installer can't make.

## Changing code

1. Make the change. Keep the style of the file you're in.
2. Bump the version string of every deployed file you change: `VERSION` in `server/atlas.py`, `DOCTOR_VERSION`,
   `INBOX_VERSION`, `INTAKE_VERSION` in `doctor/`, and `VERSION` in `tools/build.py` for any change under `app/`
   (browsers cache by it). `make_release.py` refuses otherwise.
3. `python3 tests/run.py`. Everything must pass. Add tests for new behaviour where the file has them.
4. Commit with a message that says what changed for Joey.

## Getting a change onto the NAS

1. Make sure the record is right: if anything might have changed on the NAS outside this repo, run
   `python3 deploy/fingerprint.py`, have Joey paste the command, then compare his output with
   `python3 deploy/fingerprint.py --compare` (paste it on stdin). If it disagrees, stop and find out why.
2. `python3 deploy/make_release.py NAME --note "..." --to /Volumes/media` (the media share must be mounted;
   without `--to`, Joey drags `release/NAME.tgz` into it). Names are short and new every time (e.g. `dupes1`);
   the NAS keeps a backup folder per name. The package holds only what changed.
3. Run the printed install command yourself (on the NAS, `--to /mnt/Main/media` puts the package where it expects).
4. Read its output.
   - It ends with `Done: NAME`: run `python3 deploy/mark_installed.py NAME` and commit. The repo has no remote, so
     there's nothing to push. Then check the change live (logs, the API) and tell Joey what he should see.
   - It says `STOP:`: nothing changed on the NAS. Don't run mark_installed. Read the reason, fix, make a new release
     with a new name.
5. If it has to come back out (`sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-NAME.sh`), run
   `python3 deploy/mark_installed.py NAME --rolled-back` and commit.

One release at a time: don't build the next one until the last is installed or abandoned.

## What the generic installer doesn't cover

It replaces the files in `deploy/targets.json` and the app folder, and restarts their containers. Anything else
(beets `config.yaml`, beets-flask config, compose or TrueNAS app changes, snapshot tasks, slskd) needs a one-off
package in the same style: checks that stop with nothing changed, a backup, a rollback script, a read-back of what it
wrote, tested on a fake NAS first. See `docs/examples/`. Add a new file to `targets.json` if it should be deployed
the normal way from then on.

## Facts that bite

- `/music/review`, `/music/library` and the Music dataset root refuse chmod. Never chmod under Music.
- beets 2.14 uses `genres`/`composers` lists. It sends `import_task_apply` before the album exists and then copies
  the match's album fields onto it, so a plugin that changes what gets imported must be an import stage. It writes
  tags only when it applied a match (not for as-is imports). Doctor's Python is 3.12 and `library_doctor.py` uses 3.12-only
  syntax; the Mac's own Python is 3.9, so the tools in `deploy/` and `tests/` stay 3.9-compatible and standard
  library only.
- The installer's shell scripts stay compatible with macOS's bash 3.2 (the tests run them on the Mac).
- Atlas builds at 10:10 UTC and again two minutes after beets' library file changes (at most every ten minutes),
  so new imports show a few minutes later. Anything that writes to beets triggers a build.
- deepcrate keeps one download task per "Artist - Title" and reuses it for any later request with that name, and
  deleting a task (`DELETE /api/v1/downloads`) also deletes its wishlist entry. Atlas works around both
  (`task_is_old`, `dc_forget_old`, `wants_retry` in `server/atlas.py`).
- Doctor's container has `/venv/bin` off its PATH, so a bare `python3` there is the system Python (no requests, no
  beets). The Inbox helper puts `/venv/bin` first, because beets' hook runs `python3 animated_cover.py`.
- The Inbox's "you already have this album" (replace, keep both, merge, skip) is asked of the library each time a
  lookup is read (`have_already` in `doctor/doctor_inbox.py`), never saved with the lookup: a folder looked up
  before its album came in used to get no choice at all, and beets then skipped it. Merge is Doctor's, not beets':
  the folder is imported as the release of the album you have (`--same-titles` makes the helper refuse a file whose
  title isn't that track's), then `merge_songs` moves the songs the album lacks into it and trashes the rest. A
  merge has no Undo in the history. Tested with real beets in `tests/beets/inbox_merge.sh`.
- Titles written in signs (signs1; Joey, Dec 30: "DEEP SPACE" was refused because Blank Banshee 0 has it as "D ☰ ☰ P $ P Λ C E").
  `spelled` in `doctor/doctor_intake.py` reads the signs as letters. That is a guess, so it only ever says "the same song" together
  with a length within `BY_LOOK` seconds (`same_title`, `same_song`). Cyrillic letters are letters there, never signs. A copy in the library
  says which of the folder's files it has (`there` in `api/inbox/item`), and a page offers no merge when that is all of them. A file that is as long as
  the track it would go on, under another name, is asked about after the merge was refused (`ask`): a yes comes back as `same`, and Doctor
  takes only what it asked.
- Same artist and same name isn't always the same album (samename1, Dec 22: importing Weezer's 2001 album with Replace
  put the whole 1994 "Weezer" in the trash). `other_album` in `doctor/doctor_inbox.py` says which are clearly other
  albums: another MusicBrainz release group, or without one on both sides another original year and less than half the
  titles in common. Those are never offered or counted as copies; editions of one album are, and so is anything
  unsure. beets only knows the name (its `duplicate_keys`), so for Skip Doctor hands it `N=skip` for the copies and
  `--dup keep` for the rest. Replace with more than one album to go names each (year, songs) and needs a yes: the page
  asks and sends the ids it named (`replace`), and Doctor refuses without them (`unasked`).
  `tests/test_inbox_copies.py`, `tests/inbox_replace.js`, `tests/beets/inbox_twins.sh`.
  Doctor's Duplicates page goes by the same rule (`duplicate_groups` in `doctor/library_doctor.py`, samename2): the
  same artist and title joins two albums only when neither is clearly another one, also not through a third album; a
  shared release group or folder always joins. `tests/test_dupes.py`.
- Songs of one album that were downloaded one by one are one Inbox folder (bundle1, Joey, Dec 24: "can we bundle multiple
  song downloads that are under the same album as one album import after some parsing?"). `bundle_pass` in
  `doctor/doctor_inbox.py` runs before the lookups and goes by the tags only. It touches nothing it isn't sure of: a whole
  album, songs of two albums, a song the others already have, and an album named like its artist without a year or
  MusicBrainz number in common (Weezer) stay as they came. `inbox/bundles.json` holds what came from where and is
  written before a file moves; "Take apart" goes by it and marks those folders `apart`, so they are left alone. A job and
  a bundle never run at once (`_st["work"]`). A merge (`--same-titles`) now leaves a song that isn't on the release in the
  Inbox and takes the rest; it used to refuse them all. `tests/test_bundles.py`, `tests/beets/inbox_bundle.sh`.
- "Get all" of a playlist is one import (getall1; Joey, Dec 29: "the songs/searches will hold a trigger that will bundle them all under
  one import button"). Atlas marks each wish with the playlists that asked for it (`batch` in `wants.json`) and tells what came of them:
  `bundles` in `GET api/wants` (`wants_bundles`), with the Inbox keys of their folders. `null` there means it doesn't know yet (after a
  start), not none. Doctor says how each folder stands as a single song: `single` in `api/inbox` (`single_of`: ready, merge, here,
  look, or null), and `inbox_import_bundle {keys}` takes in the ready and merge ones, each decided again when its turn comes. beets'
  percent says nothing about one song of an album (32% off one of twenty), so `single_of` goes by the song: file, track and wish must
  name the same one (`song_name`), by the same artist, within 10 s, and nothing about the release or the recording may say another take
  than the wish does (`kinds`: beets puts only "album" in `albumtype`, "live" is in `albumtypes`). `song_name` drops only the notes that
  are known to say nothing ("2011 Remaster", "feat."); any other makes it another song, so a note nobody thought of is a look and never
  a wrong song. Don't turn that round into a list of bad words: the first try was one, and club mixes and live takes went in. A merge
  goes in as the release of the copy he has, so the song has to be right on that one. What a merge leaves in the Inbox is `stayed` in
  `inbox/history.json`, and `dc_follow` goes by it. The card shows at each song which album it goes into (into1; Joey, Dec 30: "Yes,
  show it"): `into` in `api/inbox` (`goes_into`) is the release `single_of` picked, or the copy he has, and not beets' first match, which
  can be the song's single while it goes on its album. `tests/test_getall.py`, `tests/test_wishlist.py`, `tests/beets/inbox_getall.sh`.
- One file out of an Inbox folder (filetrash1, Joey, Dec 18: "an option to delete a specific file from the import"):
  the bin on a file's row in Track by track sends `inbox_trash_file {key, rel}`. Doctor moves just that file to a trash
  batch of its own (origin `file`, kept under the folder's name, so Restore and the toast's Undo put it back in place),
  then beets looks the folder up again first, with the same typed search. Until it has, the row says "In the trash" and
  Import waits. `file_in` refuses anything that isn't a plain file inside the folder. `tests/beets/inbox_file.sh`.
- A file on the wrong track isn't "ready" (wrongtrack1, Joey's "Yes, fix it", Dec 19). beets put a second copy of a
  song (01 - Dying In Reverse.mp3 beside the FLAC) on the missing track 8 "Cherry Cola", so nothing looked missing.
  At 90%+ that folder would read as ready, and "Import all ready" would bring the copy in as "Cherry Cola".
  `misplaced(c)` in doctor_inbox.py marks a row when the file's title (or its name without the number) is another
  track's and not the one it sits on (`looksLike`, `copy` when that track has its own file), and `state_of` doesn't
  call it ready. It only goes by titles that name a track on the release: a title in another language or a typo is
  still beets' call. `tests/beets/inbox_odd.sh` (real beets makes the same mapping).
- Apple Music's web token is found by scraping music.apple.com. Its form changes: in late Nov 2026 the JWT header
  started `eyJ0` instead of `eyJh`. If animated covers stop, run the script by hand and read its first line.
- Who made each song (credits1, 0.6.47; "Who made this song" in the desktop app): a build keeps the credits song by
  song in `atlas/credits.json`, with the instruments, under Navidrome's ids (`credits_rows`, `GET api/credits`).
  Atlas's own pages use them added up (`lib_rows`). `tests/test_credits.py`.
  Where MusicBrainz names nobody, Apple Music does (credits2, 0.6.48; Joey, Dec 22: "Do both", asked about the 1,728
  songs without credits): `server/atlas_credits.py` runs after the stories, on the songs a build wrote down as gaps
  (`credits_gaps`), and starts one more build when it found somebody new. MusicBrainz always wins, then Apple, then the
  tags. Only Apple's own numbers for the artist (from the looks) and the album are sent. A song counts as Apple's on an
  album of the same name (numbers in it must agree: "Beat Tape 40" is not 41) with the same title and length; live
  against studio only at the same length to 1.5 s. Asked again after 180 days, after 30 with songs still missing. Raise
  `CREDITS_V` when the matching or `role_of` changes. Apple has no names for mixtapes it doesn't sell, and a few albums
  it sells have none either.
- Every song gets its musical key (songkey1, Joey's "What would be best for longevity and redundancy, do", Dec 16).
  "key" in these names is the key a song is in, never an API key; `atlas/songkeys.json` is not a secret. AudioMuse
  works a key out for every song (`score.key`, `score.scale`). Atlas keeps its own copy for good (`songkeys_merge` in
  `server/atlas.py`, written by each build, served by `GET api/songkeys`, `?by=nd` for Navidrome ids) and Doctor's
  nightly fill-in writes it into each song file's own key tag and into beets (`fill_key` in `doctor/atlas_beets.py`),
  so the key outlives AudioMuse and Atlas both. The rules, each learnt on this library:
  a worked-out key is a guess (it was the tagged key for about half of the 135 songs that had one), so it is marked
  wherever it goes (`src` in Atlas's rows, `atlas_key_source` and `atlas_key_written` in beets, lines in
  `library-doctor/backfill-keys.jsonl`, the first one before the file is saved) and a key that is in a file under any name (INITIALKEY, KEY, TKEY, the M4A
  atom) is never written over or beside: beets can't see a Vorbis KEY tag, Navidrome reads both. Only the short name
  goes to beets ("A#m"): it stores "A# minor" as "Am". One tag is written, with MediaFile, never `item.write` or
  `try_write`, which push every beets field into the file and take out tags beets has no value for. The file first,
  then beets: the weekly `beet update -M` (TrueNAS cron, Sundays 04:17) copies files' tags over beets', so a key in
  beets alone is wiped. `lib.items("initial_key::^$")` finds nothing (missing keys are NULL). Never empty Atlas's file
  because AudioMuse was silent or the file unreadable; a kept key belongs to a path, not to a beets number. Navidrome
  0.65 reads the tag (smart playlists, its own API) but no Subsonic answer carries a key, so players ask Atlas.
  A written file gets a new time: Doctor plays it through again the next night, and `carried_fine` in
  `doctor/doctor_inbox.py` moves an "It's fine" mark to the new time. The step runs only while
  `library-doctor/keys-on` is there (`atlas_beets.py songkeys-on`). `atlas_beets.py songkeys-undo` takes the written
  keys out again and removes the switch; keys corrected by hand stay. Undo first, then roll back: the old helper has
  no undo. Run the helper as Doctor's own user, never `docker exec -u 0` (a root-owned list stops the writing). Never
  retry a failed `item.store()` in the same process: beets has forgotten what had changed, or hangs on its own lock. `tests/test_songkeys.py`, `tests/beets/songkeys.sh`. docs/history/songkey1-NOTES.md.
- AudioMuse's weekly clustering is off since Dec 23 (Joey: "im also sick of the genre playlists made by audiomuse. can
  we disable them please"): `enabled` is false on its row in AudioMuse's `cron` table, the same as its Scheduled Tasks
  page would set. Its analysis (keys, the sound map) still runs. What follows is for when it's on again.
- AudioMuse's clustering deletes every Navidrome playlist ending in `_automatic` and makes a new set. Doctor 2.14
  renames each set to readable names (`moodlists.json` in Doctor's data folder keeps the AudioMuse names). Doctor 2.15
  gives them their AudioMuse names back while a run is going (Atlas's `GET /api/audiomuse/clustering` reads
  AudioMuse's `task_status`, which `atlas_ro` may read since the one-off `amtasks1`), so AudioMuse's cleanup replaces
  them; if that's missed, Doctor deletes the old set itself when a fresh one appears. A mix renamed by hand is left
  alone. `DOCTOR_MOOD_NAMES=0` turns it off. An AudioMuse update that rebuilds `task_status` drops the grant: the
  endpoint then says `running: null` and Doctor falls back to swapping after the refresh.
- English names for foreign titles (Joey, Dec 7): "original (English)" in clients, never by changing `$album` or
  `$title` (beets would move folders; animated covers break with a suffix). The album's goes in `albumversion`, a
  song's in `subtitle`; Navidrome appends both in brackets (AppendAlbumVersion/AppendSubtitle, on by default).
  `albumversion` wins over the MusicBrainz album comment (albumdisambig) in clients, but albumdisambig stays in beets
  and in folder names. `plugins/engtitles.py` fills them from MusicBrainz pseudo-releases (on import, or
  `beet engtitles -p`); everything else is typed in Atlas's Rename sheet. Not mbpseudo: it can't run next to the
  musicbrainz plugin, takes any Latin-script pseudo-release (romaji too), and skips ones with no script set. Not
  `import.languages: en` either: it swaps artist names for English aliases on import, which renames folders.
  An English name on an album without a MusicBrainz ID changes its Navidrome ID (albumversion is in PID.Album).
  One exception to "never by changing `$title`" (Joey, Dec 8: "both"): titles MusicBrainz lists with the English
  run on after the original (告五人's "爱人错过 Somewhere In Time") were split by the one-off
  `docs/examples/split1-titles.py`; a MusicBrainz retag puts them back. docs/history/split1-NOTES.md, which also
  says where the draft of English names for everything else is waiting for his approval.
- Artists' English names (Joey, Dec 7): the artist's sort name (artist_sort, artists_sort, albumartist_sort,
  albumartists_sort), never the artist tag (beets would move folders, Navidrome would make a new artist, scrobbles
  would stop matching). Navidrome searches sort names, so Narjo and Feishin find 草東沒有派對 by "No Party"; it has no
  setting to show them in brackets. MusicBrainz fills most; Atlas's English-name button on an artist's page sets the
  rest (`atlas_beets.py artist`). Atlas shows "Last, First" sort names as "First Last". engtitles carries a name over
  to a new album by the same artist on import, never when two artists share the name. A MusicBrainz retag puts
  MusicBrainz's spelling back on that album. Don't turn on Navidrome's PreferSortTags without asking Joey.
- The redesign (Joey, Dec 7; he picked the System shape) is the design of every page since Dec 8 ("push the new
  format to ATLAS"; it had been a switch). The home page is `app/js/lab.js`, page `lab`, at the plain address,
  `#home` and `#lab`; the loading splash in `index.html` is its black ground and wordmark. Its order since Dec 8:
  the song, Wanted, the albums that need a fix, the people, the listening calendar (centred). Its rules: two greys
  (`[data-time='void']` and `'paper'`), only music carries colour (songs, genres, covers) plus the status colours
  (on a fix row: Fix blue `--info`, It's fine green, Clean copy red, as he asked), Agency FB in capitals with Plex
  Mono detail beneath it, square corners, nothing from the internet. `tests/test_lab.py` holds those.
  docs/history/lab1-NOTES.md, lab3-NOTES.md, home1-NOTES.md, wish1-NOTES.md.
- The Dec 8 cleanup (lean1; Joey: "less bloat… I know we keep stapling things on"). Gone: the home before this
  one (`home.js`, `#home-old`), the five old page colours and their night-to-morning scale (a page's `theme` is
  `'void'` or `'paper'`, nothing else), the skin switch (`data-skin`), ScrollTrigger (`A.reveal` in `core.js`
  does the one thing it was still used for), the moon in `sky.js` (it is Explore's sky only now). What the old
  home shared lives in `wish.js` (quick add, a wanted cover) and `stats.js` (the calendar, the year's facts).
  Before adding a rule or a helper, look for the one that is already there; before keeping an old one "for now",
  ask whether anything still uses it. The 0.5 app at `/atlas/v5/` went the same day (v5off1: "Remove .5"), with
  its connections graph and Deezer previews. Its last leftovers went Dec 9 (onefile1, v5gone1: "Yes, clean up"): a
  build used to write some 2,000 files into `atlas/data/` for the 0.5 pages and `build_lib` put the library back
  together from them. Now `_build` hands its tables to `lib_rows`, which writes the rows `GET api/lib` sends into one
  file, `atlas/lib.json`; `build_lib` adds the listens and each album's last play. Nothing is served from a data
  folder, and a build no longer asks MusicBrainz for discographies or works out nearest sounds (both fed 0.5 pages
  only). Need a new field in the app? Add it to `lib_rows`, not to a file of its own.
- Covers ask, they don't guess (Joey, Dec 12: "I have a deluxe and regular version but they have nearly identical
  names and have different covers", coverpick1 and covercmd1). `fixcover <name>` and `fixanimcover <name>` ask which
  album when the name matches several, and which Apple Music edition when Apple has several. Without a terminal
  they list and change nothing. Don't make either pick between editions by itself again.
- One ranking of Apple's editions for the import hook and the two commands (`album_matches` in
  `scripts/animated_cover.py`; covermatch1, Joey's "Yes, fix it"): an edition named in full like the album goes
  first, whatever its year, when the name says which edition it is (text in brackets or a disambiguation), because
  beets gives a deluxe edition the original's year. A bare name ("Weezer") says nothing, so there the year decides
  as before. Don't put the year back above a full name.
- slskd rescans what it shares once a day (slskdscan1, Joey's "Yes, daily rescan", Dec 13): `shares.cache.retention:
  1440` at the end of `/mnt/Main/apps/slskd/data/slskd.yml`. Before it slskd never rescanned by itself and kept
  offering the library of Nov 19; an album replaced since went out at its old sizes, and downloads of it timed out.
  slskd rereads slskd.yml by itself (no restart) and checks hourly; it refuses less than 60 minutes. Folders starting
  with a dot (`.doctor-trash`) are never shared. slskd.yml holds deepcrate's API key: never print it.
- slskd in Atlas (soulseek1 and the one-off slskdkey1, Joey's "1.", Dec 14): the Soulseek page (`app/js/soulseek.js`,
  `#soulseek`, `#soulseek-search`) works through Atlas's server (`slskd_view`, `slskd_search`, `slskd_action`;
  `GET api/slskd`, `GET api/slskd/search/<id>`, `POST api/slskd`). Atlas's own key is in `atlas/slskd.json` and in
  slskd.yml as `api_keys.atlas` (readwrite, cidr 172.16.0.0/12): never print either, never send it to the browser.
- slskd's searches in Atlas (searches1, Joey, Dec 18: "show current searches, not just the latest one pushed"):
  `GET api/slskd/searches` (`slskd_searches`) lists them under the search box, running first, and each opens its
  results. slskd 0.26 can answer a new search with "Only one concurrent operation is permitted…" and still run it
  (nine "Tweaker Poem" searches ran while the page said "The search didn't go", so he kept pressing). So
  `slskd_search_start` checks whether its id started before calling it a failure, and asks again (three tries) only
  if it didn't. Starting a search stays Joey's press; tests use the fake slskd in `tests/test_soulseek.py`.
  Atlas isn't on slskd's Docker network; it reaches slskd's published port 5030 through its container's gateway.
  The key sits inside deepcrate's marked block in slskd.yml, so deepcrate's rollback takes it too (the page then says
  slskd refused the key). A search, Get, Stop or Try again reaches other people on Soulseek: Joey's to press, never
  a test's. `tests/test_soulseek.py` (fake slskd). docs/history/soulseek1-NOTES.md.
- A page's listeners on `#main` go when you leave it (dupsearch1, Joey, Dec 19: "Searches keep duplicating when only
  pasted once"). `#main` stays between pages, and pages add listeners to it in `render`, so each visit added
  another: eleven trips between Downloads and Search meant eleven searches per paste. The router's `unmount` now
  swaps `#main` for an empty copy of itself. Don't keep a reference to `#main` across pages. The server also follows
  a running search for the same words (started in the last 2 minutes) instead of starting another.
- settings.json is never saved over by a read that failed (settings1, Dec 20: one save wrote only
  `{"deepcrate_off": true}` over it on Dec 18 and History and Stats went to 0; the review in
  atlas_desktop_client/docs/PROJECT.md had it as A10). Change it only through `change_settings(fn)` (a lock, a strict
  read, `settings.prev.json` kept); a file that is there but unreadable makes saves refuse with a 503, not write {}.
  At start, `settings_heal()` puts a missing `listenbrainz` key back from listens.json's `user` (a username cleared
  on purpose is saved as "", and stays cleared).
- A playlist that isn't imported yet is deleted by holding its card down (plhold1, Joey, Dec 23: "a hold down to
  delete a playlist waiting to be imported. i have a ton of duplicates"): `holdDown` in `app/js/playlists.js`, the
  Delete key, or Delete on its page. No question first: the toast has Undo, and the Deleted filter puts any back.
  Atlas only hides it (`atlas/playlists-removed.json`, POST api/playlists `remove` / `restore`), so a new Apple import
  doesn't bring it back; reading a Spotify link again does. An imported one is refused. Deleting is Joey's to press.
- A playlist shows its own Apple Music cover (plcovers1, Joey, Dec 22: "pull the png's of my playlists"). Only a
  playlist Joey has shared has one to get: Apple's export gives it a public ID (`pl.u-…`), and Apple's catalogue gives
  its cover without a sign-in (`tools/apple_covers.py`, through `atlas_looks.Apple`; only the IDs go to Apple).
  Covers go in `atlas/playlists/covers/<id>.jpg` (800 px); the server adds `art` to a playlist when the file is
  there and serves it at `plcovers/`; the card and the playlist page use it, else the grid of album covers. A
  never-shared playlist would need Joey's Apple Music sign-in (a MusicKit user token): not done. The full-size
  originals are in `streaming_imports/Apple Music Import/Playlist Covers/`. `tests/test_playlists.py`.
- An album's page links the ID beets matched it to (mbidlink1, Joey, Dec 22: "Link the musicbrainz ID that albums use"):
  `idLink(a.mb)` in `app/js/pages.js`, at the end of the album's meta line, as a MusicBrainz release, or as a Spotify
  album for the 22-letter Spotify IDs in the same field. Not on the Library's cards: each card is one link already.
  The server keeps a Spotify ID's capitals (`album_id`; they used to be lowercased, breaking the link). `tests/album_id.js`.
- Soulseek lives in the Inbox (slskmerge1, Joey, Dec 19: "merge Soulseek and Inbox", with a list of asks). The Inbox's
  tabs are Inbox · Downloads · Search · History; Trash is the button next to the filters; "Soulseek stats" is a
  panel under the tabs on every Inbox view (slskd's History: `GET api/slskd/stats?range=` from slskd's
  `/telemetry/reports/transfers/summary` and `/histogram`, added up like slskd's page: every transfer in any state,
  finished or not, with the finished count beside it; distinct peers is slskd's own sum of the Succeeded upload and
  download people). soulseek.js is no page of its own any more: `A.slsk.mount(el, 'downloads'|'search')`
  and `A.slsk.stats(el)`, hosted by inbox.js; `#soulseek` and `#soulseek-search` lead to `#inbox-downloads` and
  `#inbox-search`. Downloads are compact like slskd's list, every folder's files shown, with Fold all. Searches open in
  place, several at once, each following its answers live; answers sort by best, bit depth and sample rate, bitrate
  (a lossless file's comes from size and length), size or speed. "Search for more files in this folder" asks the
  peer for the folder (`POST /users/{u}/directory`, action `browse`), and Get with `whole` (or "Get whole folders")
  queues everything in it. Clear all (press twice) stops and forgets slskd's searches; ✕ forgets one. Nothing there
  touches a file. Looking in a folder reaches the peer, like a search: Joey's press.
- Library has tabs (slskmerge1, Joey: "'Library' and 'Playlists' can be merged under just Library"): Albums and
  Playlists (`#library-playlists`, `A.playlistsTab`), which opens on "Not imported yet": the Apple Music and Spotify
  playlists Doctor doesn't keep a Navidrome copy of. `#playlists` leads there; the Playlists tile is gone; playlist
  pages are white now. Search the library also lists Atlas's pages (`FINDS` in core.js: Soulseek, Playlists,
  Wishlist, Trash...). Home's new releases have Ignore (`releases-ignored.json`, `POST api/releases` action
  `ignore`/`unignore`; by MusicBrainz ID, else artist and title), with Undo and "N ignored / Show them".
- New releases on the home page (releases1, Joey's "Any artist I currently have in my library, pull recent releases
  and store it on the front page, below wishlist above fixes", Dec 15): once a day (`releases_loop`, 2 min after a
  start, never during a build, an hour after a failure) Atlas asks MusicBrainz which release groups the library's
  artists (every artist in lib.json with a MusicBrainz ID, featured ones too) put out from 180 days back to two years
  ahead: `arid:(… OR …) AND firstreleasedate:[from TO to]`, 25 artists to a search, through `mb_gate`, so 317 artists
  are 13 searches (about 2 minutes). Only those IDs go out. Albums, EPs and singles; compilations, DJ mixes and the
  spoken kinds are left out; live, remix and soundtrack are kept and labelled. Kept in `atlas/releases.json`;
  `GET /api/releases` marks each one owned / wanted (`mark_albums`), `POST {"action":"check"}` is Look again now.
  The home page's section (`lab.js`, chapter New, between Wanted and the fixes) shows the last 90 days in three tabs
  (Albums & EPs, Singles, Coming), Want it adds to the wishlist (source `releases`), and pointing at a row lights up
  its artists' songs. Artists without an ID are named under it. `tests/test_releases.py` (fake MusicBrainz).
  docs/history/releases1-NOTES.md.
  The desktop app's Wishlist tab reads the same (wishapp1, 0.6.49): whatever is in the library also says Navidrome's
  id and when it came in (`nd`, `came`; `at_navidrome`), in `api/releases`, `api/wants` and an artist's discography,
  and `api/caa/<release group>?s=500|1200` gives a sharper cover than the 250 px Atlas's own pages use.
  Its History tab reads `GET api/listens?by=nd` (listens1, 0.6.53; `listens_by_nd`): every listen under Navidrome's ids,
  in one answer whose ETag changes only with what is in it, and `POST api/listens {"action":"check"}` looks for new
  listens now (at most once a minute; a look that finds nothing leaves listens.json its time). `tests/test_serve.py`.
  A single whose song is already here, on an album or by itself, says `song` (wishapp2). A clean copy (`why: replace`) says which album it is wanted of (`was`, wishapp3), and once it came, `nd` is a number that still has its title, else the album it was wanted of (`clean_copy_at`, wishapp4: beets reuses numbers).
- The quick add page and matches for what was added as is (quickadd1, Joey's TikTok Shortcut, Dec 18):
  `/atlas/add` (`app/add.html` + `app/js/add.js`, its own small page on atlas.css; not in the tile menu, keep it out)
  is for an iOS Shortcut in the share sheet: `?q=` fills the search, a link in it (the TikTok video) is kept on what
  gets added as `link` (never fetched). Songs first, Albums second, source `quickadd`. "Add as is" sends `typed: true`
  (the main quick add in `wish.js` does too); `typed_loop` (a minute after a start, on every typed add, every ten
  minutes) asks MusicBrainz once per typed item, through `mb_gate`, both ways round ("Song - Artist" is TikTok's
  order), and keeps up to three options on the item as `match` (`none` asks again in a week, `error` in ten minutes:
  MusicBrainz's search is often busy). Ranking, learnt on musicbrainz.org: an exact title before a "(… version)",
  an artist in the library, then the recording on the most releases (originals are on dozens, covers on one to
  three; MusicBrainz scores them all the same), then the earliest; live / mix / remix in the title or MusicBrainz's
  note only when typed. Nothing changes until Joey presses Use this: `POST api/wants` `match` (takes the option's ID,
  title, artist, album, year; deepcrate's entry under the typed name goes and the item is sent again), `unmatch`
  (Undo), `nomatch` (None of these). Shown on the Wishlist page and on /add. The search box's "A - B" reads both
  ways round too (`mb_two_fields`; quickadd2, server 0.6.32, after the live page found nothing for
  "Espresso - Sabrina Carpenter"), and kept searches start again under the "2|" key. `tests/test_quickadd.py` (fake
  MusicBrainz). docs/history/quickadd1-NOTES.md has the Shortcut's steps.
- Spotify playlists from a link (spotplay1, Joey's "If i send over a public playlist, ATLAS gathers as much as it can
  and shoots back the amount it can gather and what it can't" and "Navidrome playlist + get the rest", Dec 14): the
  Playlists page reads a public playlist through Atlas's server, with no account and no key, from Spotify's two public
  pages: the embed player (the first 100 songs) and the playlist's page as served to a program (name, owner, real
  length, albums of the first 30). Songs past 100 can't be read that way, and the page says how many. Spotify's Web
  API was left alone: since Feb 2026 it needs Premium and returns only playlists you own. Reading those pages isn't
  allowed by Spotify's terms; Joey chose it knowing that. Only the playlist's ID goes to Spotify, with `SP_UA` (never
  the contact address `UA` carries). Kept in `atlas/playlists/spotify.json`. Import = the missing songs onto the
  wishlist + `atlas/nd-playlists.json` (Navidrome ids of the songs in the library, in order; rewritten after every
  build, from `match.json`'s new `nd` map), which Doctor (`doctor/doctor_playlists.py`, it has the Navidrome login)
  turns into a Navidrome playlist: made once, rewritten while untouched, only added to once Joey changes it there,
  left deleted if he deletes it, never a playlist Doctor didn't make. Doctor's record: `library-doctor/nd-playlists.json`.
  Reading a playlist and Import are Joey's to press, never a test's. Tests: `tests/test_spotify_playlists.py` (fake
  Spotify), `tests/test_doctor_playlists.py` (fake Navidrome), `tests/navidrome/playlists.sh` (a throwaway real
  Navidrome, from nas-check). Since plimport1 (Joey's "Yes, add it") every playlist has Import, Apple Music's too;
  there's no Import all. docs/history/spotplay1-NOTES.md.
- **Songs that are not here yet (0.6.66, Doctor 2.22.1, plgap1):** the desktop app shows an imported playlist's missing songs
  greyed where they belong. `GET api/playlists?nd=<Navidrome's id>` (`playlist_behind`) gives the playlist behind one of
  Navidrome's in order: an id for a song that is here, name and wishlist item for one that isn't. A title spelled otherwise
  counts as here (`near_title`: Spotify's "Jynweythek" is beets' "Jynweythek Ylow") only by the same artist, at the same
  length to 2 s, with the same numbers and marks (live, remix). In a playlist Joey changed, Doctor adds a new song at the end and
  then moves it behind the one it follows in Atlas's list (`put_in_place`), with Navidrome's own API: Subsonic's places are
  off when a file is away. An album that came without the song no longer counts as "on the wishlist".
  `tests/test_playlists.py`, `tests/test_doctor_playlists.py`, `tests/navidrome/playlists.sh`.
- **Importing from the desktop app (0.6.67, amtab1; Joey, Dec 24: "We can do the Apple Music tab"):** `POST api/playlists` takes
  `ids` for `import`, `remove` and `restore`. An import with `ids` puts nothing on the wishlist: the app shows the missing songs
  in the playlist, each with its own "Get it" (all 126 would be 5,700 songs for deepcrate at once). `within` on a playlist
  names the one by the same name that has all its songs (`playlists_within`), `faces` are its covers as Navidrome's songs.
- **An imported playlist's cover (Doctor 2.23.0, plcovers2; Joey, Dec 25: "it was there in the web view, but when I imported it
  into Atlas app, it didn't carry over"):** Doctor puts `atlas/playlists/covers/<key>.jpg` on the playlist in Navidrome, once
  (`give_cover`; `cover` and `coverBy` in its record): never over a picture that is there, never again after Joey takes it off.
  Same tests as plgap1, `tests/navidrome/playlists.sh` with a real upload.
- **Old listens into Navidrome (0.6.54, ndhistory1; Joey: "I 1) don't want overlap in listening history 2) don't wish to
  keep asking when I add an album"):** after each build `atlas_plays.py` works out which ListenBrainz listens Navidrome
  is missing, copies Navidrome's database (the last three, `atlas/nd-plays/`; they hold sign-ins) and writes
  `atlas/nd-plays/now.json`; Doctor (`doctor/doctor_plays.py`) gives them to Navidrome through its scrobble call with
  their old dates; Atlas reads them back (`settle`) and stops for good when something doesn't add up. Navidrome would
  pass such plays on to ListenBrainz, so Doctor uses a client of its own, `atlas-history`, with "scrobble to external
  services" off, and checks that before every 50. Keep its name and User-Agent: with another one Navidrome makes a new
  client, switched on. Never two batches at once (`LEASE`, `TOO_OLD`), never one twice. The switch is on the History
  page (`plays_off` in settings.json, `GET`/`POST api/plays`). Navidrome's database keeps its dates (`play_date`,
  `created_at`...) as milliseconds since 0.66 and as text before: read one with `atlas_plays.when`, as our older records
  still hold text (nddates1, 0.6.77). The undo is `tools/nd_history.py`: Navidrome stopped, ask Joey. Tests: `tests/test_nd_history.py`, `tests/navidrome/plays.sh` (a real one). docs/history/ndhistory1-NOTES.md.
- **Folders of playlists (0.6.30, folders1):** Navidrome has none, so the desktop app makes them and Atlas keeps them in
  `atlas/playlist-folders.json`, served and saved whole by `GET`/`POST api/playlist-folders` (`folders_load`,
  `folders_save` in `server/atlas.py`). A save names the version it started from; an older one gets 409 and the newer
  set. A file that can't be read is an error, never "no folders". Atlas's own pages don't use them. `tests/test_folders.py`.
- **Playlists with a memory (0.6.56, plmemory1):** `server/atlas_memory.py` looks at Navidrome's playlists every hour and
  keeps the ones whose name, comment or songs changed, and the deleted ones, in `atlas/playlist-memory.db`, for the desktop
  app: `GET`/`POST api/playlist-memory` (the shapes are at the top of the file). Smart playlists and AudioMuse's mixes are
  left out. It reads Navidrome's database where it is, on a read-only connection in one transaction: in WAL mode that
  holds up nobody, and `snapshot_db`'s copy can catch the file between two writes. A look that shows no songs, no
  playlists or only empty ones counts for nothing (`Unsure`), and a kept file that can't be read is never written over.
  Which versions stay is in `KEEP`, the most it may weigh in `MOST`. Atlas never brings anything back itself: the app does
  that through Navidrome, after a `look`, so that what it replaces is kept too. A deleted one comes back under a new id,
  and `"action": "back"` lets its versions go on under that. Navidrome's Subsonic answers leave out
  songs whose file is away, its database has them. `tests/test_playlist_memory.py`, `tests/navidrome/memory.sh` (a real
  one). docs/history/plmemory1-NOTES.md.
- **Moments (0.6.58, moments1):** `server/atlas_moments.py` keeps the seconds in songs that got Joey in
  `atlas/moments.json`, for the desktop app: `GET`/`POST api/moments` (the shapes are at the top of the file). Each
  Navidrome user has their own list (`who`). The app makes the ids, so a request can be sent again; an id that was taken
  away stays away for good. It reads Navidrome's database like the playlist memory (`reading`, `songs_in`) and finds a
  song again with the same `Finder`. Navidrome gives a file that was away and purged a new id, so another album's copy
  of the recording only stands in for it and is never kept as the song itself (`follow`). `tests/test_moments.py`, the
  end of `tests/navidrome/memory.sh` (a real one). docs/history/moments1-NOTES.md.
- **Music videos (0.6.57, musicvid1; Joey, Dec 23: "Apple Music like music video integration that will be supplied through
  ATLAS web"):** `server/atlas_videos.py` reads the plain folder `/music/videos` (`media/Music/videos`; no folder is no
  videos), every ten minutes and after a build, and matches files to songs by name. A wrong video is worse than none: live,
  remix, lyric, cover... has to be on both sides, two live takes or remixes must share a word, and songs on a live album
  count as live. Only MP4 with H.264/HEVC and AAC is offered; `left` in `GET api/videos` says why a file isn't. "Wrong
  video" is kept in `atlas/videos-wrong.json`. Raise `VIDEOS_V` when what is read out of a file changes. The key and the
  player are in `app/js/videos.js` (album pages, the Lyrics page). Atlas asks YouTube nothing and has no player of
  theirs (Joey, Dec 23). The folder is filled by the app `vidarr` and its helper `vidarr/fill.py` (Joey: "yes youtube"), from
  the list Atlas writes to `atlas/video-want/want.json`; both live outside the releases.
  Where the song is in its video (0.6.74, videosync1; Joey, Dec 26: "match waveform/audio comparison?"): `places()` compares
  the loudness of three bands, in a process of its own, once per song and video, five minutes at a time. Kept in
  `atlas/videos-at.json`, told as `at` in `GET api/video/<id>`. Raise `SYNC_V` when it finds other places.
- **An artist's best known songs (topsongs1, Joey, Dec 27: "Yes, build it", the iPhone's artist page):**
  `GET api/topsongs/<artist's MusicBrainz id>`, from ListenBrainz's popularity list, kept a week in `atlas/mbsearch/top-<id>.json`.
  Each song says whether it is here (`nd`, `owned`) or on the wishlist (`wanted`); the wishlist takes one with kind "song",
  source "top-songs". ListenBrainz tells it only to a token: Joey puts it in with `scripts/lb_token.py` in the terminal,
  never through chat. No token is 409 with `why: "token"`. Without one some artists answer from ListenBrainz's cache;
  don't lean on that.
  The Videos page (`#videos`, videopage1, 0.6.63; Joey, Dec 24: "add a page in Atlas that shows video progress") reads
  `GET api/videos/progress`: the helper leaves where it is in `atlas/video-want/progress.json` before every song, and one
  that wrote nothing for 45 minutes counts as not running. The plan and the API for the desktop app: `docs/music-videos.md`.
  `tests/test_videos.py`.
- **Talk a vibe (0.6.59, vibe1; Joey, Dec 22: "Talk a vibe, build a playlist"):** `server/atlas_vibe.py` takes what somebody
  writes in the desktop app apart into parts (`read`: words and names by lists, no chat AI) and picks songs by AudioMuse's
  fingerprints (`pick`); `GET`/`POST api/vibe`, the shapes are at the top of the file. The word half of AudioMuse's CLAP
  model is in `atlas/vibe/model/` as plain numbers and runs on numpy (`Model`); the one-off `vibemodel1` put it there and
  gave `atlas_ro` SELECT on `clap_embedding` (Joey: "Yes, read only"). A build writes `atlas/vibe/songs.npz` and keeps the
  sounds it had when AudioMuse is silent or refuses. A mood is always a description and its opposite (`SOUNDS`): one alone picks
  badly. An activity ("gym") has to be put into sounds (`MOODS`). Try a changed list on the real library, not only on the
  tests. What somebody writes never goes to the log. Raise `SONGS_V` when what is in songs.npz changes.
  numpy gets two threads in Atlas (`OPENBLAS_NUM_THREADS`, vibe2): one for each of the 20 cores made a phrase 50 times
  slower whenever the NAS was busy. `tests/test_vibe.py`, `tests/vibe_sound.py` (numpy, from nas-check). docs/history/vibe1-NOTES.md.
- **Finding a song by its words (0.6.69, lyricfind1):** `server/atlas_words.py`, `GET api/lyrics/search?q=&by=nd`, for the
  players: Navidrome's lyrics, Navidrome's ids, the second of the line. Without `by=nd` it is the page's own search in
  beets' lyrics, which stays as it is. The index is made ahead and looked over beside a search, never before one; keep a
  search under 100 ms (12 ms on Dec 25, 2026 with 3,407 songs). `tests/test_words.py`.
- **Repairing one song (0.6.70, Doctor 2.24.0, repair1; Joey, Dec 25: "You can do yes to adding the draft for the fixes"):**
  one file from Soulseek takes the place of a song that breaks off, from the desktop app's Fixes. `server/atlas_repair.py`
  (`GET`/`POST api/repair`) searches and asks for the one file, `doctor/doctor_repair.py` takes it out of the intake by its
  exact size before the Inbox can have it, checks it, and swaps (`repair_put`, `repair_undo`, `repair_away`). Search, get and
  put are Joey's presses, never a test's. Navidrome tells a song by its tags, so the new file gets all of the old one's and
  only the same kind of file is offered (FLAC for FLAC); `tests/navidrome/repair.sh` proves with a real Navidrome that
  hearts, plays and playlists stay, also after Undo: run it after any change there. The old file is in the trash (origin
  `repair`), and Restore there is the same as Undo. `ends` in `api/state` says whether a short song breaks off or dies away.
  How alike two files sound (`same`) was measured on this library; measure again before changing `SAME` or `OTHER`.
  `tests/test_repair_api.py`. docs/history/repair1-NOTES.md.
- **An album's settings (Doctor 2.28.0, albumset1; Joey, Jan 1, 2027: another cover, another name, importing it again under another release,
  from the apps):** `doctor/doctor_album.py` (addresses `api/album/...`, jobs `album_set_...`) and its beets half `doctor/album_beets.py`. Atlas's
  Rename is one of those jobs. **The order is the point:** tags first, in the same file (a new file would be new in Navidrome), then Navidrome
  reads them, and only then the folder moves. Path and tags changed at once lose hearts, plays, playlist places and the date added. Navidrome
  has read a file when a song's `updatedAt` is no older than the file (`as_read`); if it doesn't say so in time, the folder stays. The album gets
  another number in Navidrome, and keeps its own heart and stars. An import again never goes through beets' import or `mbsync`: those
  fetch covers, words, tempo and genres again or write over what Joey typed; only fields that differ are written. Navidrome 0.66 puts a
  mark of the picture in a cover's number and makes it some seconds after its scan, so a cover's job waits for that (`cover_mark`). Every step is
  written down before it is done and can be done twice. Run `tests/navidrome/album.sh` and `tests/beets/album_*.sh` (from nas-check) after any change there.
- **The whole album (Doctor 2.29.0, server 0.6.86, wholealbum1; Joey, Jan 2, 2027: "autopopulate the other songs that aren't there and have it be
  able to be bookmarked"):** the album's page in the apps shows the release's songs that aren't in the library, greyed, each with a bookmark.
  Doctor lines them up (`lined_up`, which goes on where `tracklist` stops; `GET api/album/<Navidrome's id>/songs`), Atlas adds the wishlist
  (`album_behind`, the same address below `/atlas/`). **What is there must never show as missing:** a file goes on a row by its track's number, its
  recording, its title, or its place with the same length; videos are left out as beets does. It answers from `mb-cache.json`. A release that
  isn't in it is asked of MusicBrainz by `mb_prefetch`, in the background, before the others; none is asked when the files' own numbers say that
  all are there. "Bookmark all" is one wish for the album, a clean copy (`why: replace`, `ref`): a plain one would count as arrived at once. So
  would a song whose name is in the library already, so its wish is one too. The form is in `hub/BUILD-JAN-2.md`, part 6. `tests/test_whole_album.py`.
- **English under foreign lyrics (0.6.71, english1; Joey, Dec 26: "Yes, install it", about the translator):** `server/atlas_english.py`,
  `GET`/`POST api/english`. Which songs are foreign goes by their words (`sort_out`), and only the languages that were tried
  and passed get any (`LANGUAGES`; `docs/english-lyrics-trial.md` has the counts, try another one the same way first). The translator
  is the TrueNAS app `atlas-english` (`english/compose.yaml`, helper `english/english.py`, both outside the releases): Gemma 4 E4B
  in llama.cpp, no network, 8 GB at most, in memory only while there is something to do. They meet in `atlas/english/`:
  `want.json`, `made/<key>.json`, `progress.json`. It works only while Atlas touches `go`, which is while nothing plays; a fresh
  `hold` file stops it for five minutes. No song file or tag is touched, no lyric leaves the NAS or goes to the log. Raise `V`
  when another model or prompt makes better lines. The search finds the English too (`how: "english"`), only with `&english=1`.
  `tests/test_english_lyrics.py`. docs/history/english-lyrics-NOTES.md.
- **ATLAS Connect (0.6.76, connect1; Joey, Dec 27: "being able to see what device is playing what, then being able to control that
  device from another"):** `server/atlas_connect.py` keeps the list of devices and passes commands from one to another. The
  protocol is `docs/connect.md`, and the players are built against it: change it and the code together, and only by adding.
  Everything is in memory, and nothing of it goes to the log. A question stays open up to 25 s, on a thread of its own. It has no
  sign-in, like the rest of Atlas. A command makes one of Joey's devices play or stop: a test uses made-up devices, never his.
  `tests/test_connect.py`.
- **One Daily mix for all devices (0.6.86, wholealbum1; Joey, Jan 2, 2027: "1 Yes"):** `server/atlas_mix.py` keeps the mix of each day and never
  makes one; the apps do. A new one counts only when it names the mark of the one it takes the place of, and the answer is always the mix
  that holds, so two devices at once end with one. Ids and a day go in, nothing else. A new one wakes Connect's open questions (`mix`).
  The same day Connect got `name` (a device is given a name from another one) and `beside` in `load` ("Play there": the sender plays on).
  Then `add` (0.6.87: songs go into another device's queue, for who controls it. Joey, Jan 2: "once you are under a device you a
  controlling the media of that device").
  The agreement with the apps is in `hub/BUILD-JAN-2.md`. `tests/test_daily_mix.py`, `tests/test_connect.py`.
- **ATLAS Backup (0.6.82, backup1; Joey, Dec 28: "Backup all"):** `server/atlas_backup.py` says what there is and hands it out; the
  copying is the desktop app's (`engine/src/backup.rs` there), and the shapes are at the top of the file. No sign-in ever goes in:
  what goes in is a list, never Navidrome's own database or beets' config. A new file of Atlas's or Doctor's that can't be worked out
  or fetched again belongs on that list. Keep the zip small, the app waits three minutes for it: the photos Navidrome fetches for
  itself (`artwork/hashed`) made it 3.7 GB. An empty library is an error, never an empty list. `tests/test_backup.py`.
- **The Opus copies (0.6.85, copies1; Joey, Jan 1, 2027, "Yes, add offline search", to a question that named 42 GB of them):** `server/atlas_copies.py`
  makes every song of the library ahead as Opus 320, so that an iPhone can take all of it with exact sizes and go on where a song broke
  off; the shapes are at the top of the file, the agreement with the apps is in `hub/BUILD-JAN-1.md`. A copy goes by the sound: the
  MD5 in the FLAC, or, for the fifth of the library that has none there, how many bytes its sound has and a piece of it. So Rename and
  the nightly fill-in cost no new copy; only an MP3, M4A or Opus with new tags does. A file ffmpeg complained about goes by its
  time, because a whole one in its place can have the same MD5. A look that shows a fifth fewer songs at once counts for nothing for
  three days, a song that went stays on the list for one day (a rename takes it away for a moment, and a phone takes 404 for gone), its
  copy for five. iOS asks for the files by itself over days: keep the addresses, the marks and what 404, 409 and 410 mean, and
  `If-Range` in `send_part`. The making is `nice 19`, one at a time by day and two from 01:00 to 08:00 New York time; the container's
  clock is UTC. The switch is `copies_off` in settings.json (`POST api/copies`), on no page yet; the foot of the home page says how far it is.
  `tests/test_copies.py` (with `ATLAS_FFMPEG` set it makes real copies too).
- **From here to there (0.6.64, way1):** `server/atlas_way.py` finds the way between two songs for the desktop app;
  `GET`/`POST api/way`, the shapes and the rules of the list are at the top of the file. It reads nothing of its own:
  the songs are the ones Talk a vibe has open (`Vibe.sounds`, which doesn't need the model), one copy in memory, and
  `Ground` holds no fingerprints. Songs go in the order they lie between the two, each more like the last one than the
  song before it, and the way with the least trouble wins (`road`). Change a number there only with
  `tools/way_numbers.py`, which measures it against the straight line, neighbors and songs at random. "jump" and
  "good" are claims: they have to hold by the numbers. `tests/test_way.py`, `tests/way_sound.py` (numpy, from
  nas-check). docs/history/way1-NOTES.md.
- **What artists' pages are dressed in (0.6.38, looks1; Joey, Dec 21: "What bout the videos Apple Music uses?", "Build
  it"):** `server/atlas_looks.py` saves, for the album artists, the video, wide photo and logo of Apple Music's own
  artist page (the catalogue behind music.apple.com, asked like `animated_cover.py` does; not an official service) and
  Wikimedia's logo or photo where Apple has none. It runs in the background at a start and after each build, an artist
  again after 14 days, a failed one the next day. Files and `looks.json` are in `atlas/looks/`, about 400 MB; what is
  saved stays when Apple stops answering. `GET api/looks` lists them by Navidrome album ids, `GET looks/<file>`
  answers ranges. Only the desktop app shows them. Which Apple artist is his comes from the MusicBrainz page's link;
  without one a search counts only with an album in common. Artists whose Apple pictures are only a logo are in
  `PICKS`, chosen by eye. Apple's videos are in fragments with a clock that starts at 10 s; `whole()` rewrites the
  index, never the pictures. Raise `LOOKS_V` when what is made of a picture changes. `tests/test_looks.py` (fake Apple).
  An artist with a video has Apple's photo of them beside it as `photo` (artphoto1, 0.6.45): the video's first
  picture need not show anybody, and the desktop app's Artists tab wants a face. Where Apple's is only a sign,
  `BESIDE` says what to take, chosen by eye (artphoto2).
- **What there is to read (0.6.39, stories1; Joey, Dec 22: "I want indepth descriptions about each album and then each
  artist"):** `server/atlas_stories.py` reads Apple Music's album notes and biographies, and the English Wikipedia
  article, for every album and album artist, after the looks. An album's note comes from the artist's own list at
  Apple, matched by title and by live / remix / demo marks, never from a search; the article comes from Wikidata by the
  MusicBrainz ids (its ordinary API; the query service lets this address ask next to nothing), and `about_it` drops one
  that doesn't name what it is meant to be about. Nothing is made up: an album nobody has written about has no story, and don't have a model write one. Kept as blocks of plain text, never HTML, in
  `atlas/stories/`; `GET api/stories` lists them by Navidrome album ids, `GET stories/<file>` gives one. Wikipedia
  and Wikidata take about ten requests a minute from here: it starts at one in 1.1 s, goes slower once told to (HTTP
  429), and asked to wait over 2 minutes it ends the run until the next day. The first pass over the library takes about
  half an hour in the background. Wikipedia's text is CC BY-SA, so what shows it names and links the
  article. Raise `STORIES_V` when the way a story is made changes. Wikipedia, Wikidata and Wikimedia are asked with `PLAIN_UA`. `tests/test_stories.py` (fake Apple and Wikipedia).
- **Joey's contact address goes to MusicBrainz and nobody else (contact2; Joey, Dec 22: "Take it out"):** it is in `UA` in
  `server/atlas.py` and in Doctor's `mb_ua()`. `http_get` picks the name by address (`ua_for`); any other request is made
  with `PLAIN_UA` (Doctor: `MB_UA`). A new lookup gets a line in `tests/test_contact.py`.
- The Inbox takes MusicBrainz and Spotify (spotlink1, Joey's "Add Spotify links", Dec 14): a release in the search box
  or as the match is a MusicBrainz release or a Spotify album (`release_id` in `atlas_beets.py`, `SPOTIFY_ALBUM` and
  `CHOICE` in `doctor_inbox.py`). Spotify's IDs are case-sensitive: never lowercase one. beets puts any source's ID
  in `mb_albumid`, so an album from Spotify carries a 22-letter Spotify ID there (`data_source: Spotify`); code that
  sends `mb_albumid` to MusicBrainz or the Cover Art Archive should check its shape first. `tests/beets/inbox_spotify.sh`.
- History (Joey, Dec 10: "Make it like Spotify's history", history1, app 0.6.46): `app/js/history.js`, `#history`.
  Every listen, newest first, under the day its session began; a session ends after half an hour of silence
  (`sessionsOf`). One search box reads names, dates and times (`readQuery`): each date or time it understood shows
  as a chip, and pressing a chip puts those words in quotes, which always means words. It is all worked out in
  the browser from the listens the app already loads: no new endpoint. A new way to write a date or a time goes
  in `readQuery` with a case in `tests/history_search.js` (run by `tools/nas-check.sh`, in three time zones by hand).
- The sound map holds still (Joey, Dec 9: "Stay still.", still1, Atlas 0.6.25). A build used to run the layout
  again from the last one, so every song crept a little each night with nothing changed. Now `sound_map` keeps each
  song's place from the last build (the places in `lib.json`), `sound_layout` puts a new song among the five that
  sound most like it, and the whole map is laid out only when the new songs outnumber the placed ones. A place is
  tied to the fingerprint it was made from (`prints` in `lib.json`), because beets reuses a removed song's number.
  Don't bring back a layout that runs on every build. A fresh map on purpose: delete `atlas/lib.json`, then rebuild.
- deepcrate's off switch (Joey, Dec 8). The switch at the top of the Wishlist page (`settings.json`
  `deepcrate_off`) stops everything going to deepcrate; one item's "I'll find it" (`hold` in `wants.json`) keeps
  that item his. Either way `dc_take_back` stops what deepcrate hasn't finished and drops its entry; a download
  that already finished is still followed. The Wishlist shows two lists (deepcrate's, his) and rows drag between
  them. Incomplete albums show there too: completing one is a fresh copy of the whole album (`why: replace`, like a
  clean copy), because Doctor only knows a few of the missing songs' names and an album want by name would read as
  already in the library. "Top songs you're missing" is off unless switched on (kept in the browser).
- The wishlist follows a download after deepcrate by reading Doctor's `intake.json`, `inbox/history.json` and
  `inbox/bundles.json` and looking in `/music/review` and the Inbox's trash (all read-only from Atlas). Change those formats
  and `dc_follow` has to follow.
- A download deleted in the Inbox goes to his own list (bundle1, 0.6.65; Joey, Dec 24: "it moves it to "Do it myself"
  instead of having deepcrate re-search"). `dc_sync` sets `hold` and `dropped` (the deepcrate task it was) on the item. Before,
  nothing was written down, and switching deepcrate off and on had every such download searched for again. A Restore from
  the trash takes both off, unless the item was his already; "Send to deepcrate" (`wants_hold`) forgets that download. A
  folder that went without Doctor's trash counts only when it is gone at two looks in a row.

The quick add also takes a MusicBrainz ID or a musicbrainz.org link (mbid1, Dec 8; Joey: "use the ID to search
  musicbrainz and populate the data"): `mb_id_rows` in `server/atlas.py` looks it up as what the tab asks for (under
  Albums a release's ID gives its album) and answers `"is": kind` when the page should switch tabs. A not-found ID
  must stay different from MusicBrainz being busy.

English names Doctor finds by itself (english1, Dec 8; Joey: "Can I not build it to pull from something automatically
  without agent help?", then "Also ask Apple"). After the nightly check Doctor (`run_english`) asks the beets helper
  (`atlas_beets.py english-find`) which albums still lack an English name and has `plugins/engtitles.py`'s `suggest`
  look, per name: MusicBrainz's English edition, MusicBrainz aliases, Apple's US catalogue (songs matched by length,
  never by track number: `line_up`), then a reading in Latin letters for Cyrillic, Greek and Korean only (unidecode
  got 4 of 24 Chinese titles wrong, so Chinese and Japanese get none). Results wait in Doctor's `english.json` and reach Atlas as
  `state.english`; Doctor's "English names" tab and the Rename sheet show them. Rules: they are suggestions and are
  never written until Joey uses one (through the existing `album_english`); Apple is sent the artist and album name
  and nothing else, with a User-Agent that has no contact in it; a suggestion counts only while its name is still
  empty; Skip is the ignore key `english:<album id>`. Don't add a source that needs an account or sends more. When
  the way names are found changes, bump `ENGLISH_V` so Doctor drops what it has and looks again.
  The names stay official (Joey, Dec 9: "Not now. Keep it official."): MusicBrainz and Apple, plus the marked
  readings. Don't load hand-made or agent-made names into the suggestions.

Live lyrics (live1, Dec 9; Joey: "an Apple Music-style live lyrics view in Atlas for whatever I'm playing in Narjo
  or Feishin"). The Lyrics page (`app/js/lyrics.js`) asks Doctor every 1.5 s where the song is (`GET api/playing`,
  Navidrome's getNowPlaying) and once per song for the words (`GET api/lyrics?id=`, getLyricsBySongId with
  enhanced=true); `doctor/doctor_lyrics.py` turns the answers into rows and TTML. The words are drawn by the
  am-lyrics web component (`app/js/vendor/am-lyrics.js`, MPL-2.0, the published file byte for byte: `tools/build.py`
  checks its hash). Rules: no traffic sniffing and no Navidrome plugin of ours, only Navidrome's own API; the
  component is only ever handed TTML and never a title, artist or ISRC, so it has nothing to look up, and the NAS
  build takes its `fetch` away (Atlas's CSP blocks outside requests as well); the page can follow a player, never
  move it. A player that sends OpenSubsonic's reportPlayback (Feishin does, checked Dec 9) is followed exactly,
  pause and seek included. One that doesn't is timed from when its song was first seen and the page must keep saying
  that a pause or a seek isn't followed. Narjo sends it too: Joey said "It follows" (Dec 9), and the same evening
  Doctor's `api/playing` showed Narjo with `reported: true`. Lyrics come from whatever Navidrome picks (ND_LYRICSPRIORITY: nd-lyrics before the files'
  own); Atlas doesn't choose or store them. To move to a newer am-lyrics, read its source again for new network
  paths, replace the file, and update `AM_LYRICS` and the NOTICE.

Animated covers (live2 and live3, Dec 9; Joey: "also intergrate live album covers", then "Album page too" and
  "whenever the cover is shown"). The build marks an album whose folder has an animated `cover.webp` (`live_cover`
  in `server/atlas.py` reads the WebP header's animation flag): column 17 of an album's row in `GET api/lib`, and
  `atlas/live.json` ({album key: path}; like `lib.json` it sits in Atlas's folder, none of which is served as files).
  `GET live/<album key>.webp` passes that one file on in pieces: the path must be in live.json, be named cover.webp
  and sit under the music folder. The files are big (56 albums, 15 MB on average, 76 MB the largest), so Atlas also
  makes a small copy of each (`live_small`: 400 px and at most 12 frames a second, stepping down `LIVE_SMALL` until
  it is under 2 MB; `atlas/live/<key>.v<LIVE_SMALL_V>.webp`, `?s=1` on the same address), in the background when it
  starts and after each build. Raise `LIVE_SMALL_V` when the recipe changes and the copies are made again. The desktop app
  gets videos instead: `live/<key>.mp4`, Apple's own (`live_video`, 10 to 90 MB), and `?s=1` the same at 600 px, 1 to 3 MB
  (`live_clip`, listens1), which it plays wherever a cover is drawn small. In the app one piece of
  `core.js` does all of it (`A.liveAttr`, `liveWatch`): a cover of such an album carries `data-live`, and while it
  is on screen it swaps to the animated one once that has fully arrived, and goes back to the still one off screen.
  Only the big cover on the album page and the Lyrics page asks for the album's own file; every other cover gets the
  small copy, never the big one (a grid of 15 MB files would be hundreds of MB). Nothing is asked for with reduced
  motion or when the browser saves data. A new place that draws an album's cover by hand adds `${A.liveAttr(album)}`
  to its `<img>`; `A.coverImg` and `A.art` already do. The 3D pages don't draw covers.

## Agent skills

Set up Dec 12, 2026 for Matt Pocock's engineering skills (the `mattpocock-skills` plugin).

### Issue tracker

Issues and specs are markdown files under `.scratch/<feature>/` in this repo. This repo has no remote of its own: it reaches GitHub as the `atlas/` folder of the private joekia/atlas repo (with atlas_desktop_client beside it), brought in with `git subtree` ("Bring in atlas from the NAS" merges), and only when Joey asks. `TODO.md` stays the list of open work. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default labels, written as a `Status:` line in each issue file: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root, made when first needed. See `docs/agents/domain.md`.
