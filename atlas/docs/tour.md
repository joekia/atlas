# A tour of Atlas and Library Doctor

For Joey, to find your way around the code and the NAS on your own. Nothing here changes anything: every command
only reads. When you want to change something, ask Claude Code, which follows `CLAUDE.md` (check, package, backup,
rollback).

## The pieces

```
your phone / Mac
   │  https://music.tail37e969.ts.net   (Tailscale; the ts container routes each path)
   ├── /          Navidrome            plays the library
   ├── /atlas/    Atlas                the app: sky, library, wishlist, Inbox, Doctor's pages
   ├── /doctor/   Library Doctor       does the work: health checks, fixes, the download check, imports
   └── :8443      beets-flask          beets' own web page (a backup now)

a download:  Atlas wishlist ─► deepcrate ─► slskd (Soulseek) ─► Doctor's check (intake)
             ─► the Inbox (/music/review) ─► you import ─► library ─► Navidrome
```

Atlas and Doctor are each one Python program (`server/atlas.py`, `doctor/library_doctor.py`) plus a web front end
(`app/`). Atlas's pages call Doctor for anything that touches music files; Doctor calls Atlas to add to or take off
the wishlist; Atlas talks to deepcrate.

## Where things live

| What | On the NAS | From the Mac |
| --- | --- | --- |
| This repo (the code, with its history) | `/mnt/Main/documents/code/atlas_app/atlas` | Finder, Cmd+K, `smb://100.100.152.72/documents`, then `code/atlas` |
| The copies that actually run | `/mnt/Main/apps/beets/config/beets/scripts/` (`atlas.py`, `library_doctor.py`, `doctor_inbox.py`, `doctor_intake.py`, `atlas_beets.py`) | not shared |
| The Atlas web app as deployed | `/mnt/Main/apps/beets/config/beets/atlas/app6/` | not shared |
| Your wishlist | `.../beets/atlas/wants.json` | |
| Playlists read from Spotify links | `.../beets/atlas/playlists/spotify.json` | |
| Earlier versions of your Navidrome playlists | `.../beets/atlas/playlist-memory.db` | |
| Your moments (seconds in songs, kept in the desktop app) | `.../beets/atlas/moments.json` | |
| What every song sounds like, and the model that understands words (Talk a vibe, From here to there) | `.../beets/atlas/vibe/` | |
| The Opus copies for the iPhone (42 GB; can be deleted, they are made again) | `.../beets/atlas/copies/` | |
| Your reports ("Report a problem") | `.../beets/library-doctor/backlog.json` | |
| Everything you've called "It's fine" | `.../beets/library-doctor/ignore.json` | |
| Doctor's check of each download | `.../beets/library-doctor/intake.json` | |
| What the Inbox imported | `.../beets/library-doctor/inbox/history.json` | |
| Which Inbox folders were put together from single songs | `.../beets/library-doctor/inbox/bundles.json` | |
| deepcrate's own records | `/mnt/Main/apps/deepcrate/data/deepcrate.sqlite` (root only) | |
| Music | `/mnt/Main/media/Music/` (`library/`, `review/` = the Inbox, `intake/`, `quarantine/`, `slskd/`) | `smb://100.100.152.72/Music` |

`...` is `/mnt/Main/apps/beets/config`. Secrets sit next to these (`atlas/deepcrate.json`, `atlas/pg.txt`,
`scripts/.am_token.json`): don't open or paste those.

"Review" and "Inbox" are the same place: `/music/review` is the folder, the Inbox is what Atlas calls it.

## The repo, folder by folder

| Folder | What's in it |
| --- | --- |
| `server/atlas.py` | Atlas's server: builds the library data each night, serves the app, keeps the wishlist, talks to deepcrate |
| `server/atlas_memory.py` | Looks at Navidrome's playlists every hour and keeps how each one was before it changed, so the desktop app can bring it back |
| `server/atlas_moments.py` | Keeps your moments for the desktop app, and finds each one's song again when its file was replaced or moved |
| `server/atlas_vibe.py` | Talk a vibe: takes a few words apart ("British, like Lovejoy, sad, slow") and picks songs of yours that sound like them, for the desktop app |
| `server/atlas_way.py` | From here to there: finds the songs of yours between a first and a last one, each a little more like the last, for the desktop app |
| `server/atlas_connect.py` | ATLAS Connect: which of your devices plays what, and presses passed from one to another. In memory only. How the apps talk to it is in `docs/connect.md` |
| `server/atlas_backup.py` | ATLAS Backup: says which files the library has, hands them out, and puts everything else (playlists, hearts, plays, what Atlas and Doctor keep) into one zip, for the desktop app to copy. No sign-in ever goes in |
| `server/atlas_copies.py` | The Opus copies: every song ready made as Opus 320, one after the other in the background, and handed out to an iPhone that takes the whole library with it. A song that only gets new tags or another name keeps its copy |
| `server/atlas_mix.py` | The mix of the day, the same on every device: the first app of a day makes it and hands it over, the others take it from here. Song ids and a day, nothing else |
| `server/atlas_readings.py` | How lyrics in another script sound, in our letters: Japanese, Chinese, Russian and other Cyrillic, Korean, Greek. For the desktop app |
| `server/atlas_readings.dat` | The dictionaries it goes by, packed by `tools/build_readings.py` |
| `doctor/library_doctor.py` | Doctor: scans beets, the nightly health check, duplicates, fixes, its own pages, and the API Atlas calls |
| `doctor/doctor_inbox.py` | The Inbox: beets lookups and imports, the Inbox trash, import history |
| `doctor/doctor_intake.py` | The download check: decodes every file, holds damaged downloads, passes clean ones to the Inbox |
| `doctor/doctor_playlists.py` | Makes and fills the Navidrome playlists you import on Atlas's Playlists page (Doctor has the Navidrome login). In one you changed, a new song goes behind the one it follows in the original |
| `doctor/doctor_album.py` | An album's settings in the apps (another cover, another name, importing it again), and which songs of its release aren't here. Its beets half is `doctor/album_beets.py` |
| `doctor/atlas_beets.py` | The helper Doctor runs to talk to beets. Its nightly fill-in adds what songs lack: the musical key (from Atlas's `songkeys.json`, into the file's key tag), BPM and lyrics |
| `plugins/genrecap.py` | beets' genre plugin: fixes capitals and keeps your top 3 genres on every import |
| `app/js/*.js` | Atlas's pages, one file per area: `doctor.js` (Doctor pages and the wishlist store), `pages.js` (Library, Wishlist…), `inbox.js`, `soulseek.js` (slskd's downloads and Soulseek search, through Atlas's server), `playlists.js` (Playlists: Apple Music's, and Spotify playlists read from a link and imported), `lab.js` (the home page, with New releases since releases1), `wish.js` (the quick add both wishlists use), `add.js` (the quick add page at /atlas/add, `app/add.html`, for the iOS Shortcut; quickadd1), `stats.js` (Stats, and the listening calendar the home page shares), `history.js` (History: every listen by day and session, and its search), `sky.js` (Explore's sky), `real.js` (turns the server's data into what the pages use) |
| `app/css/atlas.css` | All the styling |
| `tests/` | The checks. `run.py` runs them all |
| `deploy/` | The release tools and `nas-state.json`, the record of what's on the NAS |
| `tools/` | `build.py` (builds the app), `nas-check.sh` (syntax checks on the NAS) |
| `docs/` | `nas.md` (how it all runs), `history/` (what happened and why, one file per release), this tour |
| `CLAUDE.md`, `TODO.md` | Claude Code's rules, and the list of open work |

Big files are split into sections with a ruler comment. To see a file's table of contents:

```bash
grep -n "^# -----" /mnt/Main/documents/code/atlas_app/atlas/server/atlas.py
```

## Following one button through the code: "It's fine"

A good way to learn a codebase is to pick one button and follow it all the way down. This is the one you reported
today.

1. **The button.** `app/js/doctor.js`, function `defaultActs`: it draws Fix it / It's fine / the clean-copy pill for
   each album card. The It's fine button carries `data-act="fine"`.
2. **The click.** Further down in `doctor.js`, `ACTIONS.fine` calls `A.doc.fine(key)`, which calls `markFine`. That
   hides the album right away (the `fine` set), takes its clean copy off the wishlist on screen, and shows the toast
   with Undo.
3. **The call.** `markFine` calls `A.api.doctor('album_fine', { aid })`; `app/js/api.js` sends that to Doctor as
   `POST /doctor/api/action`.
4. **Doctor.** `doctor/library_doctor.py`: `api_post` receives it and runs `album_fine(aid, r)`. That writes the album's
   findings into `ignore.json`, closes your report in `backlog.json` (`report_set(..., "fine")`), and calls
   `atlas_unwant(aid)`. It sends back the keys Undo needs.
5. **Atlas.** `server/atlas.py`: `save_wants` gets `{"action": "remove", "ref": "a36"}` and runs `wants_remove`. It
   takes the clean copy out of `wants.json` and queues deepcrate's entry (`DC_DELETE`) and any download still running
   (`DC_STOP`).
6. **deepcrate.** On its next pass (`dc_sync`, a few seconds later), Atlas deletes those in deepcrate.
7. **Undo.** The toast's Undo calls Doctor's `unignore(keys)`, which reverses step 4 and asks for the clean copy again.

To find any of these yourself, search for the name:

```bash
cd /mnt/Main/documents/code/atlas_app/atlas && grep -n "def album_fine\|def unignore\|def atlas_unwant" doctor/library_doctor.py
```

## Another button, shorter: Rename (album page)

1. `app/js/pages.js`, `renameAlbum`: the form (title and disambiguation). `setName` sends
   `A.api.doctor('album_rename', { aid, title, disambig })`.
2. `doctor/library_doctor.py`, `album_rename`: hands it to `doctor/doctor_album.py`, `rename`, which puts a job in line and waits for
   it. The same jobs serve the album's settings in the apps (`api/album/...`, `album_set_...`).
3. `run_names` there does it in the order that keeps hearts and plays: `doctor/album_beets.py write` puts the new names into the
   files and beets; `heard` waits until Navidrome says it has read them; only then `album_beets.py place` moves the folder to match
   beets' path format, and extra files (the animated cover) follow; then Navidrome looks once more, and Atlas rebuilds.
4. Undo in the toast sends the old names back the same way. The disambiguation shows under the album's title once
   Atlas has rebuilt (`dis` in the album files, column 15 of `GET /api/lib`).
5. The same sheet has English names (0.6.23): one for the album, one per song. `setEnglish` sends
   `A.api.doctor('album_english', { aid, english, tracks: { itemId: name } })`; Doctor's `album_english` runs
   `atlas_beets.py english`, which stores `albumversion` on the album and `subtitle` on each song and writes just
   those tags. Navidrome adds them to the title in brackets ("ラブソング (Love Song)"), so Narjo and Feishin show them.
   Nothing moves: neither is in beets' path format. `plugins/engtitles.py` teaches beets the `albumversion` tag (and
   the M4A subtitle tag), and on import fills both from a MusicBrainz pseudo-release when one exists.
6. An artist's English name (0.6.25) is their sort name, not a bracket: Navidrome has no setting to append one, but it
   searches sort names, so Narjo and Feishin find the artist by it. The English name button on an artist's page
   (artists whose name isn't in Latin letters) runs `setArtistEnglish` → `A.api.doctor('artist_english', { name,
   mbid, english })` → Doctor's `artist_english` → `atlas_beets.py artist`, which uses `set_artist_sort` from
   `plugins/engtitles.py` on every album and song that credits them (by MusicBrainz id when there is one, else by
   name) and writes the tags. Atlas reads the most used sort name back (`artist_english_names` in `server/atlas.py`,
   column 7 of the artist rows in `GET /api/lib`). On import, `fill_artist_sorts` gives a new album the name the
   library already has for that artist.

## What the wishlist's download line means

From `server/atlas.py`, `dc_state` (while deepcrate works) and `dc_follow` (after it's done):

| You see | Where it comes from |
| --- | --- |
| Waiting to go to deepcrate / Waiting for deepcrate's next run (hourly) | Atlas hasn't sent it, or deepcrate hasn't picked it up yet |
| Searching Soulseek, Queued in slskd, Downloading n% | deepcrate's task for it |
| Pick a source in deepcrate | deepcrate wants you to choose; the button opens it |
| Downloaded. Doctor is checking the files | deepcrate is done; Doctor's check hasn't written a record yet |
| Downloaded, but n of m files are damaged… | Doctor's check held it (`intake.json`); see it in Doctor |
| In your Inbox. Import it there | It passed and the folder is in `/music/review` |
| Imported (date) / Clean copy imported (date) | The Inbox's history has the import |
| Downloaded, then taken out of the Inbox without importing | It passed, but it's no longer in the Inbox and wasn't imported |
| Only n of m files came through | deepcrate finished, but a file was refused or failed, so slskd kept the rest in `slskd/complete`. Doctor's Downloads page lists it under "Stuck in slskd" |
| Downloaded, but slskd didn't pass it on to Doctor | Every file is in `slskd/complete`, but slskd's hook never moved it |
| No files came through | 30 minutes after deepcrate finished, there's nothing in `slskd/complete`, intake or Doctor's records. Usually the other user refused the files |
| Not in deepcrate any more | deepcrate lost it; Send again |

Two things to know about slskd and deepcrate. slskd hands a folder on to Doctor (its `to-beets.sh` hook) only when
every file in it downloaded, so one refused file strands the album in `slskd/complete`. And deepcrate counts refused
or failed files as completed. That's why the wishlist looks in `slskd/complete` itself (`dc_follow`, `audio_count`)
instead of trusting "completed".

Also: deepcrate keeps one download per "Artist - Album" name and reuses it. Ask for an album
it fetched once before (a clean copy, say) and it would point at the old download and never search. Atlas now spots
that and clears the old one first.

## Looking around yourself

In the TrueNAS shell. These only read.

What changed lately, newest first:

```bash
cd /mnt/Main/documents/code/atlas_app/atlas && git log --oneline | head -20
```

What one change did (use any id from the list):

```bash
cd /mnt/Main/documents/code/atlas_app/atlas && git show --stat fa0f3f5
```

The change itself, line by line (green added, red removed; space to page, q to quit):

```bash
cd /mnt/Main/documents/code/atlas_app/atlas && git show fa0f3f5
```

If git says "dubious ownership", put `-c safe.directory='*'` right after `git`.

Read a file, with search (type `/` and a word, `n` for the next match, `q` to quit):

```bash
less /mnt/Main/documents/code/atlas_app/atlas/doctor/library_doctor.py
```

Find where a word or message appears:

```bash
cd /mnt/Main/documents/code/atlas_app/atlas && grep -rn "Clean copy imported" server app doctor
```

What Atlas and Doctor have been doing (their logs):

```bash
sudo docker logs --tail 60 ix-navidrome-atlas-1
```

```bash
sudo docker logs --tail 60 ix-navidrome-doctor-1
```

Your open reports:

```bash
sudo python3 -c "import json; [print(e['artist'], '-', e['album'], e['kinds']) for e in json.load(open('/mnt/Main/apps/beets/config/beets/library-doctor/backlog.json'))['items'] if e['status'] == 'open']"
```

Run every check (takes about a minute):

```bash
cd /mnt/Main/documents/code/atlas_app/atlas && python3 tests/run.py && bash tools/nas-check.sh
```

On the Mac, open `/Volumes/documents/code/atlas` in any plain-text editor (CotEditor is free and open source) to
read with colours. Don't edit there: changes go through Claude Code so they get tested and packaged.

## How a change gets to the NAS

1. Claude Code changes the code here, bumps the version strings, runs `tests/run.py`, and commits.
2. `deploy/make_release.py NAME` packs only what changed since the last install into `NAME.tgz` on the media share.
3. You paste one install command. It checks the package's checksum and that the NAS still matches the record,
   backs up what it replaces, installs, restarts the containers, checks them, and prints `Done: NAME`.
4. Claude Code runs `deploy/mark_installed.py NAME` so `deploy/nas-state.json` matches the NAS, and commits.
5. Undo any time: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-NAME.sh`.

## How the tests work

Each test makes up a small fake world and checks what the code does in it:

- `tests/test_dupes.py`: made-up duplicate albums, checking which copy Doctor keeps.
- `tests/test_fine.py`: a made-up report and wishlist, checking It's fine and Undo.
- `tests/test_wishlist.py`: a fake deepcrate that behaves like the real one, checking each wishlist state.
- `tests/test_getall.py`: single songs out of a playlist, checking which may be imported without a look.
- `tests/test_deploy.py`: a fake NAS in a temp folder, running a whole release, install and rollback.
- `tests/beets/*.sh` (run by `tools/nas-check.sh`): real beets in a throwaway copy of Doctor's container, for
  imports, delete and restore, Rename, English names (with a stand-in for MusicBrainz) and artists' English names.

Doctor's file only imports on the NAS (it needs beets and Python 3.12), so its tests lift single functions out of
the file (`tests/pyextract.py`) and give them stand-ins for everything else. Reading a test is often the quickest
way to see what a function is meant to do.
