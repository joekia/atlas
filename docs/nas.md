# How the music stack runs on the NAS

Reference for anyone changing code in this repo. History and the reasons behind each choice are in `docs/history/`
(start with `start-here.md`).

## Reaching it

- TrueNAS SCALE, Tailscale IP `100.100.152.72`. Joey uses the tailnet name (`music.tail37e969.ts.net`) or that IP,
  never LAN addresses or localhost.
- Joey runs commands in the TrueNAS shell as `truenas_admin` with `sudo`, then pastes the output back.
- Web: Navidrome `https://music.tail37e969.ts.net/`, Atlas `/atlas/`, Library Doctor `/doctor/`,
  beets-flask `:8443`.
- SMB shares: `media` → `/mnt/Main/media` (packages are dropped here), `Music` → `/mnt/Main/media/Music`.
  On the Mac: Finder, Cmd+K, `smb://100.100.152.72/media`; it mounts as `/Volumes/media`.

## Containers (TrueNAS custom app `navidrome`, all on the Tailscale sidecar's network)

| Container | What | Notes |
| --- | --- | --- |
| `ix-navidrome-ts-1` | Tailscale sidecar, hostname `music` | Serve config `/mnt/Main/apps/navidrome/ts-config/serve.json`: 443 `/` → 4533, `/doctor` → 8020, `/atlas` → 8030; 8443 `/` → 5001. Keep all four routes. |
| `ix-navidrome-navidrome-1` | Navidrome | Reads only `/mnt/Main/media/Music/library` (as `/music`). Data `/mnt/Main/apps/navidrome/data`. |
| `ix-navidrome-beets-1` | beets-flask (web UI for beets) | A quiet backup since safety1. Reads `/config/beets-flask/config.yaml` only at start. Refuses to run unless beets' `import.copy` is true and `import.move` false (see TODO). |
| `ix-navidrome-doctor-1` | Library Doctor + the Inbox + the intake check | Image `metasauce/beets-flask`, `/venv/bin/python` 3.12, beets 2.14, ffmpeg, `/usr/bin/uv`. Listens on 127.0.0.1:8020. Mounts `/config` and `/music` read-write. Time zone EST. Env: `BEETSDIR=/config/beets`, `DOCTOR_BASE=/doctor`, `ND_USER`/`ND_PASS` (secret). |
| `ix-navidrome-atlas-1` | Atlas | Image `python:3.12-slim`, user 568:568, 127.0.0.1:8030. `/config` is read-only except `/config/beets/atlas`. Packages from `atlas/requirements.txt` into `atlas/py`. Nightly build 10:10 UTC (`ATLAS_BUILD_UTC`), plus one two minutes after beets' library changes (`ATLAS_REBUILD_QUIET`, at most every `ATLAS_REBUILD_GAP` seconds); `POST /api/rebuild` builds now. |

Other apps: `ix-slskd-slskd-1` (Soulseek, 5030; Atlas's Soulseek page reaches it through its container's gateway with
its own key, soulseek1), `ix-deepcrate-deepcrate-1` (deepcrate 0.1.29, 8095),
AudioMuse (Postgres read by Atlas as `atlas_ro`: score, embedding, track_server_map, map_projection_data, and
task_status since `amtasks1`, `docs/examples/amtasks1-install.sh`, and clap_embedding since `vibemodel1`,
`docs/examples/vibemodel1-install.sh`).
`atlas-english` (english1): llama.cpp with Gemma 4 E4B and `english/english.py`, no network, folder `/mnt/Main/apps/atlas-english`, works
in `atlas/english/`. `vidarr` and `vidarr-fill`: the music videos (`docs/music-videos.md`).

## Paths

The beets config folder is `/mnt/Main/apps/beets/config/beets` on the NAS and `/config/beets` in the containers.

- `scripts/`: `atlas.py`, `library_doctor.py`, `doctor_inbox.py`, `doctor_intake.py`, `doctor_album.py`, `atlas_beets.py`, `album_beets.py` (some of the files this
  repo deploys), plus `rollback-<release>.sh`, `set-contact.sh`, `lyrics-check.sh`, `deepcrate-check.sh` and older
  scripts (credits, top songs, history import, animated covers).
- `atlas/app6/`: the Atlas front end (built from `app/`). `atlas/lib.json`: the last build, as the rows the app
  loads (0.6.24; before that a `data/` folder of some 2,000 files), and where each song sits on the sound map
  (0.6.25: a build keeps those places; delete the file and rebuild for a fresh map). `covers`, `mb`, `lineage`:
  Atlas's caches.
  `atlas/settings.json` (ListenBrainz user, MusicBrainz contact), `atlas/wants.json` (wishlist; since quickadd1 an
  item added as is carries `typed` and Atlas's MusicBrainz options as `match`, and one from the quick add page its
  `link`),
  `atlas/playlist-folders.json` (the folders of his Navidrome playlists, made in the desktop app; the one before the last
  save is `playlist-folders.prev.json`).
  `atlas/playlist-memory.db` (the earlier versions of Navidrome's playlists, for the desktop app, looked for every hour;
  plmemory1. SQLite, at most 200 MB. Not made again when deleted: the versions in it are gone then. The daily snapshot of
  this folder has it).
  `atlas/moments.json` (Joey's moments, the seconds in songs kept in the desktop app; moments1. Not made again when
  deleted. The daily snapshot of this folder has it).
  `atlas/vibe/` (Talk a vibe, vibe1: `songs.npz`, what each song sounds like, written by every build; `model/`, 240 MB,
  out of AudioMuse's image by the one-off `vibemodel1`).
  `atlas/live/` (of each animated cover a small copy and a video for the player app, Apple's own at its best where the
  picture is the same, about 3 GB; remade when missing),
  `atlas/copies/` (every song of the library once more as Opus 320, for an iPhone that takes all of it with it; copies1. About
  42 GB for 5,211 songs, one file for each sound, named by it. `known.json` in it says which file has which sound. All of it can be
  deleted: Atlas makes it again at its next look, in about three hours. It is not in ATLAS Backup. The daily snapshot of the beets
  folder does have it, because a snapshot can't leave a folder out: a copy that stays costs nothing there, one that is deleted
  frees its room only after 14 days. Nothing is made while the NAS has less than 200 GB free. `copies_off` in `settings.json`
  stops the making),
  `atlas/video-want/` (the songs without a video, for Vidarr's helper, and
  how far it is), `atlas/video-stills/` (a picture of each video, remade
  when missing), `atlas/videos.json` (what is in each music video file), `atlas/videos-at.json`
  (where each song is in its video; remade when missing, about half an hour) and `atlas/videos-wrong.json` (the ones Joey said are wrong),
  `atlas/looks/` (videos, photos and logos of the artists, from Apple Music and Wikimedia, about 400 MB, for the
  artists' pages of the desktop app; `looks.json` beside it says whose is what. Both can be deleted: they are fetched
  again).
  `atlas/stories/` and `atlas/stories.json` (what there is to read about each album and artist, from Apple Music and
  Wikipedia, a few MB, for the desktop app; stories1. Both can be deleted: they are read again).
  `atlas/playlists/` (imported playlists: `apple.json`, and `spotify.json` from Spotify links, spotplay1),
  `atlas/playlists-removed.json` (the ones Joey deleted from the page before importing them, plhold1),
  `atlas/nd-playlists.json` (the playlists Doctor keeps in Navidrome; Doctor's record of them is
  `library-doctor/nd-playlists.json`).
  `atlas/nd-plays/` (old listens for Navidrome, ndhistory1: the batch for Doctor, a record of each for the undo, and the
  last three copies of Navidrome's database, which hold sign-ins: the folder opens to the `apps` user and group only,
  whatever mode a file asks for, and Atlas serves none of it; Doctor's side is
  `library-doctor/nd-plays.json`, and the record of the one done by hand on Dec 23 is in `library-doctor/nd-history/`).
  `atlas/releases.json` (new releases by the library's artists from the daily MusicBrainz pass, releases1).
  `atlas/songkeys.json` (each song's musical key: AudioMuse's, kept by Atlas for good, and what the song's own tag
  says; songkey1. Not a secret: "key" there is the key a song is in).
  `atlas/credits.json` (who made each song, by Navidrome's ids, for the desktop app; credits1. Each build writes it),
  `atlas/credits-gaps.json` (the songs MusicBrainz names nobody for; each build writes it) and
  `atlas/apple-credits.json` (whom Apple Music names for them; credits2, `scripts/atlas_credits.py`).
  Secrets, never print them: `atlas/deepcrate.json`, `atlas/pg.txt`, `atlas/slskd.json` (Atlas's slskd key, slskdkey1),
  `atlas/listenbrainz-token.txt` (Joey's ListenBrainz token, topsongs1; put in with
  `sudo python3 /mnt/Main/apps/beets/config/beets/scripts/lb_token.py`, taken out with `--clear` behind it).
- `library-doctor/`: Doctor's state (health, backlog, intake, ignore, lookups, history), `mb-cache.json` (the songs of releases, from
  MusicBrainz: the incomplete albums', and those somebody opened in an app; it can be fetched again), `pylib-3.12/` (librosa,
  resampy, beautifulsoup4 for autobpm and lyrics), `backfill.json`, `backfill-keys.jsonl` (every song file the
  fill-in wrote a key into: the key, and the file's size and time before and after; songkey1), `keys-on` (the key
  step's switch: no file, no keys written), `album/` (an album's settings, albumset1: `jobs.json`, what was done to albums in the
  last 14 days, `jobs/<job>/keep.json`, the old tags an Undo writes back, and what looks found with their small pictures).
- `plugins/genrecap.py`, `plugins/engtitles.py` (English names), `config.yaml` (beets), `genres.txt`.
- `backups/<release>/`: what each release replaced. `repo-backups/<release>.bundle`: a copy of this repo per release.

Music (`/music` = `/mnt/Main/media/Music`):

- `library/` (ZFS dataset): the library. `library/.doctor-trash/` holds Doctor's trash (hidden from Navidrome).
  `library/.doctor-album/` is where a new cover waits while it is made, and a spare copy of a song while its tags are written.
- `review/` (dataset): what the Inbox shows. `inbox/` (dataset): beets-flask's Drop folder.
- `intake/`, `quarantine/`: plain folders for the download check. `.inbox-trash/`: the Inbox's trash (14 days).
- `slskd/complete`, `slskd/incomplete`: slskd's folders.

## How a download becomes a library album

deepcrate (wishlist from Atlas, ListenBrainz picks) → slskd downloads → slskd's hook
(`/mnt/Main/apps/slskd/data/scripts/to-beets.sh`, `INBOX=/music/intake`) → Doctor's intake check (decode + FLAC MD5;
damaged → quarantine) → `/music/review` → Atlas Inbox (beets lookup in Doctor; Joey imports, always as a move,
lyrics and BPM written at import) → library → Navidrome scan. Atlas builds again two minutes after beets' library
last changed (at most every ten minutes; `rebuild_watcher` in `server/atlas.py`), so imports show in the Library a few
minutes later. That includes Doctor's nightly key, BPM and lyrics fill-in (05:15 EST), which runs just after the
10:10 UTC nightly build.

A new song gets its musical key the same way round (songkey1): Navidrome scans it, AudioMuse analyses it and works
out a key, Atlas's next build takes that into `atlas/songkeys.json`, and the next 05:15 fill-in writes it into the
file's key tag (INITIALKEY in FLAC and Opus, TKEY in MP3, the iTunes atom in M4A) and into beets, marked
`atlas_key_source = audiomuse`. So a key arrives a night or two after the import, never at it. A file that has a key
under any name is left alone. `atlas_beets.py songkeys-undo` takes the written keys back out and
switches the step off (`songkeys-on` switches it on). To remove songkey1 altogether: the undo first, then the
release's rollback, because the older helper has no undo.

The wishlist follows each item the whole way (`dc_sync` in `server/atlas.py`, every 2 to 10 minutes): deepcrate's task
while it searches and downloads, then Doctor's records: `intake.json` (checked, held), `/music/review` (in the Inbox),
`inbox/history.json` (imported). A clean copy (`why: replace`) counts as got once the Inbox imports it. deepcrate
reuses its task for an "Artist - Title" it fetched before, so Atlas deletes such an old finished task (deepcrate drops
the wishlist entry with it) and sends the item again. "It's fine" in Doctor takes the album's clean copy off the
wishlist, and Atlas stops deepcrate's download.

Adding a folder to an album that is here goes by the songs' titles. One written in signs ("D ☰ ☰ P $ P Λ C E") is known by its
letters and its length together, and a song as long as its track under another name is asked about on the folder's page.

A download Joey deletes in the Inbox instead of importing puts its wishlist item on his own list (`hold`, and `dropped`
in `wants.json`), so it isn't searched for again. Atlas sees it in the Inbox's trash (`.inbox-trash/*/.batch.json`).
Restoring the folder takes that back; "Send to deepcrate" has another copy looked for.

Songs of one album that came in one by one, each in a folder of its own, are put together in one folder before beets
looks them up (`bundle_pass` in `doctor/doctor_inbox.py`). `library-doctor/inbox/bundles.json` says which file came from
which folder: "Take apart" on the folder's page goes by it, and so does the wishlist.

What one "Get all" of a playlist asked for is one import (`bundles` in `GET api/wants`). Atlas knows which Inbox folders are
those songs', Doctor says which of them can go in without a look (`single` in `api/inbox`) and which album each goes into (`into`), and one press sends all of those
(`inbox_import_bundle`). Another version than the one asked for (live, a remix, an edit) always waits for a look. The players show it as one card; Atlas's own Inbox page still has a card for each folder.

slskd runs `to-beets.sh` (moving a folder from `/music/slskd/complete` to `/music/intake`) only when every file in it
downloaded, and deepcrate counts refused or failed files as completed. So after deepcrate says completed, the wishlist
also counts the songs in `slskd/complete` against deepcrate's file count ("Only 22 of 34 files came through"), and
Doctor's Downloads page lists the folders left there ("Stuck in slskd", `stuck()` in `doctor/doctor_intake.py`) with
Send on (to intake) and Move to trash. Doctor's intake moves a folder named "Disc" or "CD 1" under its album's name
from the tags before checking it.

## Rules the code has to respect

- `/music/review`, `/music/library` and the Music dataset root refuse chmod. Never chmod under Music in an
  installer. Moves between datasets copy contents only (see `move_any` in `doctor/doctor_intake.py`); beets'
  own `util.move` is fine.
- beets 2.14: `genre` and `composer` became the list fields `genres` and `composers`. Setting the old names makes a
  flex attribute that never reaches the files. `set_fields` values are templates, so typed `$` and `%` need escaping.
- MusicBrainz: about one request a second per IP; a User-Agent with the contact from `settings.json`. Nobody
  else gets that address (`ua_for` in `server/atlas.py`).
- Snapshots: periodic tasks 5 (`Main/media/Music/library`) and 6 (`Main/apps/beets/config/beets`), daily at
  00:00, kept 14 days. The media share itself is not snapshotted.
