# Atlas 0.6, step 3: the new front end on real data (design, Dec 1, 2026)

Working notes for building step 3. Read with claude/start-here.md section 4b.

## Shape of the build

- One code base for both copies. The prototype's files (app/js/*.js) get an `A.api` layer:
  - claude.ai copy: `sample.js` + a stub `A.api` that answers at once (prototype keeps working).
  - NAS copy: `real.js` replaces `sample.js`. It fetches the data, sets `window.SAMPLE` in the same shape, then loads the other scripts in order (core, doctor, sky, home, pages, stats, connections, main) with `async = false`.
- Atlas 0.6.0 (`atlas.py`):
  - New app at `/atlas/` (from `atlas/app6/`). The 0.5 app stays at `/atlas/v5/` (from `atlas/app/`) for a few weeks, like the old /doctor/ pages.
  - `GET /atlas/api/lib` builds the prototype's library shape from the build files already on disk (index.json, map.json, album/*.json, artist/*.json, person/*.json, stats.json). It is cached in memory and rebuilt when home.json changes, so no rebuild is needed after install.
  - MusicBrainz search retries once after about 2 s on a 503; if that fails too, the message is "MusicBrainz is busy".
  - User-Agent contact: waiting for Joey's answer (a throwaway email?).
- Doctor stays 2.5 unless a missing op forces 2.6.

## Library shape (`/atlas/api/lib` → window.SAMPLE)

- `albums[]`: `{key, title, artist, artistId, year, fam, tracks[keys], plays, added (unix), credits [[name, role]], len, format, cover}`. Built from index.json plus album/<key>.json (tracks, people, fmt, len, plays).
- `tracks[]`: `{key, title, album, artistId, artist, n, len, fam, plays, bpm, year, g:[x,y,z]}`. `g` comes from map.json xyz, scaled to the prototype's range; tracks without a sound-map point get a stable spot near their album's points, or near their genre family's centre.
- `artists[]`: `{id, name, fam, albums[], tracks, plays}` from index.json artists, with album keys from album files.
- `people[]`: `{id, name, roles{}, albums[], tracks, artists{}, artistId?, topRole, family}` from index.json people plus album people rows.
- `listens`: `{ts[], ti[] (index into tracks, -1 = not in library), to[] (index into outside), outside[{title, artist, album}], user}`, from stats.json (`tracks` rows mapped to library tracks through match keys).
- `wants`: `GET /atlas/api/wants` items. `topMissing`: from home.json / wishlist.json missing top songs.
- `now`: server time.

## Doctor shape (`/doctor/api/state` → S.doctor)

Album keys are `'a' + beets album id` (the same as Atlas's). Doctor albums that Atlas's last build hasn't seen get stub album entries (from Doctor's `albums{}`), so nothing is hidden.

| Prototype field | From Doctor 2.5 |
| --- | --- |
| run | run {finished, took, files, checked, next} |
| damaged [{album, track, kind bad/short, detail, id}] | findings kind decode/short, items with check/detail; item id kept for file_ok |
| dupes [{key, why, albums[{album, folder, tracks, quality, size, keep}]}] | dupes + albums{} |
| trackDupes | trackDupes |
| incomplete [{album, have, of, missing[]}] | incomplete |
| missing [{title, artist, album, path, id}] | missing |
| nocover [keys] | findings kind cover |
| orphans / leftovers | orphans + stray / leftovers |
| navidrome {status, last, pending, ghosts[]} | navidrome |
| trash [{name, size}] | trash.batches |
| backlog / fixed | reports (open / fixed) |
| intake {held[], passed[]} | intake |
| order, split, ndorder, ndmissing findings | shown as album issues ("Track order", "Split in Navidrome") with Fix it → the album page |

## Actions (`POST /doctor/api/action`, token from state; 409 → re-read state, retry once)

| Prototype action | Doctor op | Undo |
| --- | --- | --- |
| It's fine (album) | album_fine {aid} | unignore {keys} |
| Songs play fine | file_ok {ids} | none |
| Check again | health_run | none |
| Get a clean copy | want_clean {aid} | remove the want (Atlas) |
| Report | report_save {aid, kind[], note, from: atlas} | report_delete {id} |
| Report fixed / delete | report_fixed / report_delete {id} | report_reopen (fixed only) |
| Keep this one (dupe) | keep_album {key, id} | none (confirm first; files go to Doctor's trash) |
| Track dupes | ignore {key} | unignore {keys:[key]} |
| Incomplete: want missing | Atlas wants add; complete enough → ignore inc:<aid> | remove / unignore |
| Missing files: remove | forget_item {id} | none (confirm) |
| Orphans: trash | trash_path {path} | none (confirm) |
| Leftovers: trash | trash_leftovers | none (confirm) |
| Navidrome: one / all / scan | nd_remove {id} / nd_remove_all / nd_rescan | none |
| Held: clean copy / keep / trash | want_held {id} / intake_release {id} / intake_trash {id} | none |
| Empty trash | empty_trash | none (confirm) |
| Add cover | cover_add {aid} | none |

Every action re-reads `/doctor/api/state` afterwards, so the page shows what Doctor actually did.

## Wishlist and quick add

- A.want.add/remove/got → `POST /atlas/api/wants` (optimistic, rolled back with a toast on failure). Got it = remove.
- Quick add → `GET /atlas/api/mb/search?q=` (debounced 400 ms, min 2 letters); results carry owned/wanted; covers `api/caa/<mbid>`.
- Covers: album `cover` file → `covers/<file>`; no cover → the drawn cover.

## Status (Dec 1, 2026, about 02:30): built and tested, waiting for Joey to install

- Package `atlas06-step3.tgz`, sha256 `187a59a4d3cee26a3443071c436a1fb565d0a221ac7c7465cb147ba9f10d7156` (about 370 KB). Carries Atlas 0.6.0 (`atlas.py` sha `5d69b8924759`, from 0.5.3 by `claude/scripts/patch_atlas_0_6_0.py`), Doctor 2.6 (`library_doctor.py` sha `c4b5c60a8b83`, from 2.5 by `claude/scripts/patch_doctor_2_6.py`) and the app folder `atlas/app6/` (the dist-nas build).
- install.sh guards Atlas 0.5.3 `0e8638b289c5` and Doctor 2.5 `178202e3dc28`, backs up to `…/beets/backups/atlas06-step3/` (an existing atlas/app6 is moved there too), parse-checks, copies app6 (owner copied from atlas/app, world-readable), restarts both, then checks: Atlas version, Doctor version, the new page is served at /atlas/, the 0.5 pages at /atlas/v5/, `/api/lib` counts (albums, songs, people, listens, sound map on/off), Doctor actions answer 409 to an old token. Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-atlas06-step3.sh` (back to step 2; app6 moved into the backup).
- Install command: `sudo mv /mnt/Main/media/atlas06-step3.tgz /tmp/ && echo "187a59a4d3cee26a3443071c436a1fb565d0a221ac7c7465cb147ba9f10d7156  /tmp/atlas06-step3.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/atlas06-step3 && sudo tar xzf /tmp/atlas06-step3.tgz -C /tmp && sudo bash /tmp/atlas06-step3/install.sh`

### What changed beyond the design above

- Atlas 0.6.0 also: `/atlas` redirects to `/atlas/`, `/atlas/v5` to `/atlas/v5/`; `/api/lib` is gzipped and warmed in the background within a minute of a build or listening sync (`lib_warmer`); a 503 "busy" from MusicBrainz is retried once after 2 s, then answered as 503 "MusicBrainz is busy right now".
- Doctor 2.6: `trash_path` takes library-relative paths; the JSON route answers ok:false for refusals (`API_REFUSED` prefixes), not only errors.
- Front end (source in the prototype artifact, which now also holds js/api.js and js/real.js; build with claude/atlas-0.6/build.py; doctor.js wiring by claude/atlas-0.6/patch_doctor_js.py):
  - api.js: `A.api.doctor(op, fields)` (token, 409 → re-read state and retry once, re-reads state after every action and when the tab comes back after a minute), `A.api.wants`, `A.api.search`.
  - Anything that moves files asks first in a small popover and has no Undo; It's fine, Keep both, Incomplete and report-fixed have a real Undo through Doctor.
  - Big libraries: the sky draws at most 6,000 songs on home (3,000 on phones) and 12,000 in Explore (6,000), most played first then an even spread, always including what a page asks for; Connections shows the 220 best-connected people (150 on phones) plus whoever you open and the people around them; People and Library lists draw 240/180 at a time with a "Show more" button; Stats precomputes each listen's artist and hour once.
  - Covers: `covers/<file>` for library albums, `api/caa/<release group>` for wishlist and MusicBrainz results; any cover that fails turns into a drawn one.
- Not in this step: putting back items from Doctor's trash (Doctor has no op for it; the button is hidden on the NAS), importing "Not in beets" folders from Atlas (it offers Copy the path and Move to trash), User-Agent contact details (waiting for Joey).

### Tests

- Doctor fixture (8 albums, Atlas data built from the same beets library): every page at desktop and phone size with no page errors; driven through the UI: Songs play fine (file_ok), It's fine + Undo (album_fine/unignore), Keep this one on a non-suggested copy with the confirm (keep_album), Report from an album page (report_save with kinds), MusicBrainz quick add (saved to wants.json with source musicbrainz and the release-group id).
- Big synthetic library (2,000 albums, 25,975 songs, 2,855 people, 140,000 listens): `/api/lib` built in 1.9 s, 2.0 MB gzipped (7 MB raw), Atlas at 83 MB RSS. Desktop: ready in 0.6 s, home 57 fps, every page under 0.7 s. Phone with 4× CPU slowdown: ready in 2.1 s, 57 fps, Connections 1.3 s, everything else under 0.6 s. Before the big-library fixes Connections took 40 s (181 s on the phone) and home ran at 26 fps.
- Prototype (sample library) still runs with no console errors.
- Fake-NAS install: wrong base stops with nothing changed, install, rerun refused, rollback to step 2, reinstall.

## Installed, then 0.6.1 fixes (Dec 1, 2026)

Joey installed step 3 and was using the new Atlas by 11:30. His first notes, all fixed in **`atlas061.tgz`** (sha256 `a26f8ed4137b1d911209c6194aa7e17870692f6bf24675eec9c32de76a997a4f`), built and tested Dec 1, waiting for install:

- **Albums duplicated on add** (home wishlist strip showed the new album twice): the add repainted the strip and then the flying cover was inserted again. quickAdd now calls `onBefore()` before `A.want.add`, and the strip repaints once the cover lands. Only the strip was affected; wants.json had one copy.
- **No people photos**: Atlas 0.5 keeps them next to the covers (`covers/ph….webp`; index.json people column 7, artists column 5). `db.who` now carries `photo`; `A.face` shows it (`.face--photo`), falling back to initials if it fails to load.
- **Merge for duplicates** (the old Doctor had "Merge N missing tracks into green"): Doctor 2.7 (`library_doctor.py` sha `963448862b25`, from 2.6 by `claude/scripts/patch_doctor_2_7.py`) adds `keep_album {key, id, merge}`: merge into any copy, not only Doctor's pick; the feed's dupe groups carry `fills {album id: songs it would gain}`. Each copy now offers "Merge into this one (+N songs)" and "Keep only this one" (or "Keep this one" when there's nothing to merge); each group has "They're different, keep both" (ignore, with Undo); two or more groups get "Do all N of Doctor's suggestions" (apply_all).
- **Legacy Library Doctor** button next to the Doctor title (links to /doctor/).
- **"Unknown album" in the Library, and a blank page when opened**: these were open or fixed reports on albums no longer in beets (deleted or re-imported with a new id), shown as placeholder albums. Placeholders now stay out of the Library (`S.extraAlbums`, only in `db.album`), are named from the report ("An album no longer in beets" otherwise), and in Doctor show "Not in beets" with "It was replaced" / "Delete the report". Their album page explains instead of breaking, and any page that throws now shows "This page hit a problem" instead of a blank screen. They're also kept out of the home page's floating covers.
- Front-end changes are made by `claude/atlas-0.6/patch_v061.py` (plus one line in home.js for the floating covers); the prototype artifact holds the updated files.
- install.sh guards Doctor 2.6 `c4b5c60a8b83` and Atlas 0.6.0 `5d69b8924759`, backs up library_doctor.py and the whole app6 folder to `…/beets/backups/atlas061/`, swaps the app in place (Atlas reads app files fresh, no restart), restarts Doctor, prints Doctor's version, how many duplicate groups can be merged, open reports on albums no longer in beets, and that the 0.6.1 app is served. Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-atlas061.sh`.
- Install command: `sudo mv /mnt/Main/media/atlas061.tgz /tmp/ && echo "a26f8ed4137b1d911209c6194aa7e17870692f6bf24675eec9c32de76a997a4f  /tmp/atlas061.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/atlas061 && sudo tar xzf /tmp/atlas061.tgz -C /tmp && sudo bash /tmp/atlas061/install.sh`
- Tests: a library with a two-copy duplicate whose copies each lack songs and a report on a deleted album: Library free of placeholders, the deleted album's page explains, the legacy button, the report deleted from its Doctor row, both merge buttons with the right counts, merging into the copy that wasn't Doctor's pick left one album with all 4 songs, Keep both present, and the wishlist strip gains exactly one cover. Photos: 14 of 14 loaded on People and Connections. No page errors. Fake-NAS install: wrong Doctor stops with nothing changed, install, rerun refused, rollback.

## 0.6.2 (Dec 1, 2026, 11:50): Stats "What you own and what you play"

Joey's screenshot showed the card's bars running off the card, and "Other" dwarfing everything in listens. Fixed in **`atlas062.tgz`** (sha256 `b8167401d1e9d657646aec7521ad8becec36392dde3a4410dcdbb8a2f2333cfc`), which carries everything in 0.6.1 too and installs over either step 3 (Doctor 2.6 → 2.7) or 0.6.1 (keeps Doctor 2.7). Backup `…/beets/backups/atlas062/` (Doctor + the whole app6); rollback `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-atlas062.sh` returns to whatever was there before.

- Bars were scaled by a fixed 2.2× (fine for the sample, too much for a real library); now scaled to the largest share on the card, with the percentages at the end of each row.
- Listens to songs not in the library were counted as "Other". Genre shares (this card and "How your taste drifts") now count only listens to songs in the library, and the card says what share of listens were left out.
- Genre names: "Hip-Hop & rap" → "Hip-hop & rap" (sentence case, R&B kept).
- Install command: `sudo mv /mnt/Main/media/atlas062.tgz /tmp/ && echo "b8167401d1e9d657646aec7521ad8becec36392dde3a4410dcdbb8a2f2333cfc  /tmp/atlas062.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/atlas062 && sudo tar xzf /tmp/atlas062.tgz -C /tmp && sudo bash /tmp/atlas062/install.sh`
- Tested on the big library at desktop and phone width: no bar past the card edge, no page errors; fake-NAS install over Doctor 2.6 and over 2.7, rollback to each.

## 0.6.3 (Dec 1, 2026, 12:50): quick add finds songs and artists

Joey asked to search by song and to list albums by band/artist. **`atlas063.tgz`** (sha256 `308369f9e5a45b3650495fc2e11f2c71ba771ba62ad0c835423acfc67380bf65`) carries Atlas 0.6.3 (`atlas.py` sha `1c3afc69d3fd`, from 0.6.0 by `claude/scripts/patch_atlas_0_6_3.py`), Doctor 2.7 and the 0.6.3 app (front-end changes by `claude/atlas-0.6/patch_v063.py`), so it installs over step 3, 0.6.1 or 0.6.2 (guards Atlas 0.6.0 `5d69b8924759`, Doctor 2.6 or 2.7). It restarts both and checks a live song search ("Pixies - Where Is My Mind") and artist search ("Pixies"). Backup `…/beets/backups/atlas063/` (both scripts + app6); rollback `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-atlas063.sh` puts back exactly what was there.

- **API:** `GET /atlas/api/mb/search?q=&kind=album|song|artist`.
  - `song`: recordings, one per artist + title (videos skipped), each with the album it's best known from (official album first, then EP or single; live and compilations last; oldest first), `rg`, `year`, `length`, `owned` (library song key via match.json rec or artist|title) and `ownedAlbum`, `wanted`.
  - `artist`: `{mbid, name, type, country, about (disambiguation), begin, albums (albums by them in the library)}`.
  - `GET /atlas/api/mb/artist/<mbid>/albums`: browse release groups (album|ep|single, up to 300 in pages of 100), oldest first, each marked owned/wanted.
  - Everything goes through the shared 1.1 s gap and is kept 7 days in `atlas/mbsearch/`. Album search cache keys are unchanged.
- **App:** the quick add (home and Wishlist page) has Albums · Songs · Artists.
  - Songs add a song want (kind song, album and recording id saved).
  - Artists open a releases panel: albums and EPs by default, with toggles for Singles and for Live/compilations. Tapping adds one release and keeps the panel open; "Add all N you don't have" (with Undo); "‹ Artists" goes back.
  - The prototype (sample library) has no mode switch.
- **Tests:** fake MusicBrainz with duplicate recordings, a video and a two-page (130-release) discography. Song rows deduped, owned one marked; a song want saved with its album; artist rows with library counts; panel shows 78 albums/EPs, Singles adds 39 more; one add keeps the panel open and marks the row; add all 77 then Undo; Back works; the home strip matches the count; album mode still works on the Wishlist page; prototype clean; desktop and phone with no page errors. Fake-NAS install over step 3 and over Doctor 2.7, wrong base stops, rerun refused, rollback exact.
