# Project ATLAS: the knowledge base

Dec 10, 2026. Updated Dec 11 with the first engine code, a check of every FLAC file in the library, the code that plays to a sound device, and a review of that code (sections 8 to 11). Written by Claude Code on the NAS after reading both repos (`atlas/` and `atlas_desktop_client/`), running Atlas's tests, and checking the facts Phase 0 leans on.

This file is the base to build from: what exists, what was decided, what the new app has to talk to, what is wrong today, and what is still open. The rules live in the three `CLAUDE.md` files; this file explains and points. If this file and the code disagree, the code is right: fix the file.

Every fact in the Dec 10 text was read from a file, a test run or a primary source that day, or comes from Joey's own messages in that day's session (quoted as such; they are not saved in the repo). Where something was not checked, it says so. A second reader then checked that text against both repos, claim by claim, and its corrections are in.

The Dec 11 text (section 8, group H in section 10, questions 10 and 11) comes from that day's builds, test runs and the check of the library. A reviewer and a second reader checked it as it stood at commit `320d179`, and their corrections are in. The playing code, its tests and the Mac steps were then read by four reviewers (the sixth review, section 8), and what they found is fixed. What this file says about all that has had no second reader.

## Contents

1. What we are building
2. Working with Joey
3. The system today (the NAS and its services)
4. Atlas, the web app
5. Library Doctor
6. The desktop client: decisions, stack, design
7. What the client talks to
8. Phase 0 in detail
9. The NAS as a place to write code
10. Problems found in the review (nothing fixed yet)
11. Open questions for Joey
12. Words used here

---

## 1. What we are building

**Project ATLAS** is a Mac and Windows desktop music player for Joey's Navidrome library. It replaces Feishin (whose features Joey uses) and Cider (whose calm, art-led feel he likes). It is also a window into Atlas, the music companion web app that already runs on the NAS.

Three things make it worth building instead of using what exists:

1. **Bit-perfect output to the Focusrite Scarlett Solo.** Feishin's MPV backend needs CoreAudio's exclusive "hog" mode on the Mac, and hog mode fails with the Scarlett. Its web backend goes through the browser's mixer, which resamples. The new app has its own small audio engine in Rust that sets the Scarlett's sample rate to each file's rate and sends the samples untouched, without hog mode.
2. **Atlas next door.** Credits, the connections map, the sound map, the Inbox and Doctor are one click from the song that is playing, and Atlas can send music to the app.
3. **Its own look.** A black instrument panel where the album art is the only colour. Built from Atlas's design language and Joey's moodboard, never from Feishin's or Cider's layout or code.

What was set aside, and why (decided Dec 10):

| Option | Why not |
| --- | --- |
| Fork Feishin | Fastest start, but Electron and a large codebase we didn't write |
| Only extend Atlas | A web page can't fix bit-perfect output |
| Use Cider's code | Cider 1 is archived and built around Apple Music; Cider 2 onward is closed |

The two halves:

| | Atlas (exists) | Desktop client (new) |
| --- | --- | --- |
| What | Web app: sound map, library, wishlist, connections, stats, history, lyrics view, Inbox, Doctor | Player: browse, search, queue, bit-perfect playback, lyrics, animated covers, Audio Lab |
| Where it runs | The NAS, at `/atlas/` | Joey's Mac and Windows machines |
| Code | `atlas/` (Python server, plain JS front end) | `atlas_desktop_client/` (Tauri 2: Rust + plain JS) |
| Plays audio | No. It follows other players | Yes. That is its job |
| State on Dec 10 | Server 0.6.25, app 0.6.46, Doctor 2.19.2, Inbox 2.9.0, intake 2.5; 71 releases recorded; last one `history1` | Starter files committed (`72c693b`); no code yet |

---

## 2. Working with Joey

Most of these rules are in both repos' `CLAUDE.md`. A few are in one only (commands for Joey, and when to ask first: `atlas/`; original design, and the keychain: the client). Each folder's rules apply inside it.

- **Step by step.** Small tested steps, each committed. When a step is done, say what the next one is.
- **Consistency, not firefighting.** Read-only check first, then a tested change. In Atlas that means the release path (package, checksum guard, backup, check, rollback). Never a quick fix straight on the NAS.
- **Don't assume, check.** When an answer depends on the NAS, Navidrome, the Mac or the Scarlett, run a read-only check or ask Joey to run one and paste the output.
- **Plain words.** Say what happened and what he should do, in short sentences.
- **Commands for Joey:** one paste, with `sudo`, no lines starting with `#` (he pastes into the TrueNAS shell).
- **Secrets are never printed or committed:** Navidrome login, slskd API key, deepcrate password, ListenBrainz token, Postgres password, Apple Music token. His contact email is never echoed. In the client, credentials go in the OS keychain (env vars while prototyping).
- **No paid services, nothing that sells or mines his data.**
- **Addresses:** `music.tail37e969.ts.net` or `100.100.152.72`. Never LAN IPs.
- **Original design.** Feishin and Cider are a list of features, never a source of code, layout or styling.
- **Two repos, two histories.** Commit each on its own. The client never changes Atlas from its own repo: what it needs from Atlas is changed in `atlas/` and goes out through Atlas's release loop, one release at a time.
- **In `atlas/`, when debugging:** build the fix and install it through the release path without stopping to ask, check it live, then tell Joey what changed and how to undo it. **Ask first only** before deleting or moving music, or changing anything outside the releases (slskd, beets config, TrueNAS apps). The Dec 10 line below overrides this for now.
- **Dec 10, for this review:** nothing in `atlas/` is changed. Problems are listed (section 10) and Joey decides which get fixed.

---

## 3. The system today

### The pieces

```
Joey's Mac / phone / Windows PC
   │  https://music.tail37e969.ts.net        (Tailscale; one sidecar container routes each path)
   ├── /          Navidrome            holds and serves the library (Subsonic / OpenSubsonic API)
   ├── /atlas/    Atlas                the companion web app
   ├── /doctor/   Library Doctor       health checks, fixes, the download check, imports, lyrics rows
   └── :8443      beets-flask          beets' own web page (a quiet backup)

A download:  Atlas wishlist ─► deepcrate ─► slskd (Soulseek) ─► Doctor's check (intake)
             ─► the Inbox (/music/review) ─► Joey imports ─► library ─► Navidrome scan ─► Atlas rebuild
```

The desktop client joins at the top line: it is one more device on the tailnet, talking to Navidrome for music and to Atlas for everything Atlas knows.

### Containers (TrueNAS custom app `navidrome`, all on the Tailscale sidecar's network)

| Container | What | Listens |
| --- | --- | --- |
| `ix-navidrome-ts-1` | Tailscale sidecar, hostname `music`. Routes 443 `/` → 4533, `/doctor` → 8020, `/atlas` → 8030; 8443 → 5001 | the tailnet |
| `ix-navidrome-navidrome-1` | Navidrome 0.65.0 (as checked Dec 9). Reads only `/mnt/Main/media/Music/library` | 4533 |
| `ix-navidrome-doctor-1` | Library Doctor, the Inbox, the intake check. beets-flask image: Python 3.12, beets 2.14, ffmpeg | 8020, on every interface (`docs/nas.md` says 127.0.0.1; section 10, B12) |
| `ix-navidrome-atlas-1` | Atlas. `python:3.12-slim`, user 568 | 127.0.0.1:8030 |
| `ix-navidrome-beets-1` | beets-flask, a quiet backup | 5001 |

Other apps on the NAS: slskd (`ix-slskd-slskd-1`, 5030), deepcrate 0.1.29 (`ix-deepcrate-deepcrate-1`, 8095), AudioMuse (its Postgres is read by Atlas as `atlas_ro`).

### Paths

| What | On the NAS |
| --- | --- |
| Both repos | `/mnt/Main/documents/code/atlas_app/` (`atlas/`, `atlas_desktop_client/`) |
| beets config folder (`/config/beets` in containers) | `/mnt/Main/apps/beets/config/beets` |
| The copies of Atlas and Doctor that actually run | `…/beets/scripts/` |
| The Atlas front end as deployed | `…/beets/atlas/app6/` |
| Atlas's data (`lib.json`, `live.json`, `live/`, `wants.json`, `settings.json`, caches) | `…/beets/atlas/` |
| Doctor's state | `…/beets/library-doctor/` |
| Backups per release, repo bundles per release | `…/beets/backups/<release>/`, `…/beets/repo-backups/<release>.bundle` |
| Music (`/music` in containers) | `/mnt/Main/media/Music/`: `library/`, `review/` (the Inbox), `intake/`, `quarantine/`, `slskd/` |
| Release packages are dropped here | `/mnt/Main/media` |

Secrets sit next to these (`atlas/deepcrate.json`, `atlas/pg.txt`, `scripts/.am_token.json`). Never open or paste them.

### Outside services, and what is sent to each

| Service | Used for | Rule |
| --- | --- | --- |
| MusicBrainz, Cover Art Archive | Lookups, quick add, English names, covers | About one request a second; User-Agent carries the contact from `settings.json` |
| Wikidata, Wikimedia Commons | Lineage and people's photos | Read-only |
| Deezer (its search and its image host) | Artists' photos when Wikimedia has none, on each build | Sent the artist's name and one song title. No account. The User-Agent carries the contact (section 10, A3) |
| ListenBrainz | Listening history, daily playlists | Listens are public there (accepted) |
| LRCLIB | Lyrics at import (beets' lyrics plugin) | No account |
| Apple (US catalogue; music.apple.com) | English names; animated covers | Sent artist and album name only; no contact in the User-Agent |
| Soulseek (through slskd, driven by deepcrate) | Downloads | Key stays on the NAS |

Last.fm was dropped (its API went paid). Nothing needs an account that costs money.

---

## 4. Atlas, the web app

Atlas's own instructions are `atlas/CLAUDE.md` (rules and "facts that bite"), `atlas/docs/nas.md` (how it runs), `atlas/docs/tour.md` (a walk through the code) and `atlas/docs/history/` (notes for many releases, not all; start with `start-here.md`). This section is the map a client builder needs. Line numbers are for the code as of release `history1` (commit `c6f390a`).

### What it does

| Address | Page | What it is | Ground |
| --- | --- | --- | --- |
| `#home`, `#lab`, or nothing | Home | The followed song, Wanted, albums that need a fix, the people, the listening calendar | black |
| `#explore`, `#explore-<id>` | Explore | The sound map: every song a point, placed by how it sounds | black |
| `#library` | Library | Album grid | white |
| `#album-<album key>` | Album | Tracks, credits, Rename and English names, Report, Delete, Lyrics per song | white |
| `#people`, `#person-<id>` | People | Artists and credited people share one page | black |
| `#connections`, `-<id>`, `-map`, `-list` | Connections | The tree of who worked with whom, lineage from MusicBrainz and Wikidata | black |
| `#wishlist` | Wishlist | What is wanted, and where each download is | black |
| `#playlists`, `#playlist-<id>` | Playlists | Playlists imported from Apple Music, each song matched to the library. (The Spotify tool only makes a preview so far.) These are not Navidrome's playlists | black |
| `#stats` | Stats | Listening numbers | white |
| `#history` | History | Every listen by day and session, with a search that reads dates and times | black |
| `#lyrics` | Lyrics | Follows whatever is playing in another player, word by word | black |
| `#inbox`, `-<key>`, `-trash`, `-history` | Inbox | Downloads waiting to be imported | white |
| `#doctor`, `-<tab>`, `-<id>` | Doctor | Library health and fixes | white |

**Atlas plays no audio.** No audio element, no stream call, no play button, no queue, no player bar. It links to Navidrome's front page once, in the home page footer. The player half of the desktop app is new work, not a port.

### Code map

| Path | Size | What |
| --- | --- | --- |
| `server/atlas.py` | 3,431 lines | The server and the nightly builder, one file, standard library plus numpy, Pillow, psycopg, and umap for the sound map's full layout |
| `doctor/library_doctor.py` | 3,636 | Doctor: scans, the nightly check, fixes, its pages, the API Atlas calls |
| `doctor/doctor_inbox.py` | 1,066 | The Inbox: beets lookups and imports, trash, history |
| `doctor/doctor_intake.py` | 615 | The download check |
| `doctor/atlas_beets.py` | 915 | The helper Doctor runs to talk to beets |
| `doctor/doctor_lyrics.py` | 223 | What is playing, and Navidrome's lyrics as rows and TTML |
| `plugins/genrecap.py`, `plugins/engtitles.py` | 155, 641 | beets plugins: genres; English names |
| `scripts/animated_cover.py` | 426 | beets hook that fetches Apple Music's animated cover as `cover.webp` |
| `app/js/*.js` | about 6,600 without vendor | The front end, one file per area |
| `app/css/atlas.css` | 1,298 | All the styling |
| `deploy/` | | Release tools and `nas-state.json`, the record of what is on the NAS |
| `tests/` | 14 Python suites, 3 JS, `beets/*.sh` | `python3 tests/run.py` runs the Python ones; `tools/nas-check.sh` adds JS, Python 3.12 and real beets in throwaway containers |
| `tools/` | | `build.py` (builds the app), `nas-check.sh`, the Spotify, Apple and ListenBrainz import tools |

### The server

- One Python program on `127.0.0.1:8030` inside the sidecar's network, HTTP/1.0, one request per connection. Every path works with or without the `/atlas` prefix.
- **No sign-in of any kind.** No token, cookie or session. The tailnet is the only wall: anyone who can reach `/atlas/` can read everything and change the wishlist, which starts real downloads.
- **POSTs must look same-site** (`same_site`, lines 3249 to 3256). A request with a `Sec-Fetch-Site` header must say `same-origin` or `none`. Without that header, an `Origin` header must match `Host` or `X-Forwarded-Host`. A request with neither header passes. That is how Doctor calls Atlas.
- **No CORS headers**, on anything.
- **Content-Security-Policy on every page and API answer** (lines 3057 to 3059; not on 304s or the `/atlas` redirect): `default-src 'self'`, `connect-src 'self'`, `frame-ancestors 'self'`, with inline script and style allowed. So an Atlas page cannot fetch from another origin or a local port, and Atlas cannot be shown in a frame on another origin. Links and navigations, including to a custom link scheme, are not restricted.

What those three facts mean for the desktop app is in section 7.

#### GET

| Path | Returns |
| --- | --- |
| `/api/lib` | The whole library as rows (below). ETag and gzip. 503 before the first build |
| `/api/listens` | `{dt[], ti[], to[], outside[[title, artist, release]]}`: every listen. `dt` is the gaps between timestamps, `ti` indexes into the library's tracks (or -1), `to` into `outside` |
| `/covers/<file>` | A WebP from Atlas's covers folder: an album's 720 px still, or a 600 px photo of an artist or person (artist row column 5, person row column 9). Cached for 7 days by name |
| `/live/<album key>.webp` | The album's animated cover, streamed in pieces. With `?s=1`: the small copy (400 px, stepping down to 320 and 256 px until it is under 2 MB), or 404 while it isn't made. Never the big file in place of the small one |
| `/fonts/<file>` | The font files |
| `/api/status` | `{state: idle/building/error, step, started, finished, error, version, counts, listens}` |
| `/api/settings` | `{"listenbrainz": name}` only |
| `/api/wants` | `{items[], count, deepcrate{on, ok, error, checked, link, paused}}` |
| `/api/playlists`, `/api/playlists/<id>` | Imported playlists and their songs, each `have`, `wanted` or `missing` |
| `/api/audiomuse/clustering` | Whether AudioMuse is clustering now |
| `/api/lyrics`, `/api/lyrics/search?q=`, `/api/lyrics/<track key>` | Which songs have stored lyrics; a search inside lyrics; one song's stored lines (from beets, not from Navidrome) |
| `/api/lineage/<artist mbid>` | Members, bands, offshoots, influences. 202 while it is being built |
| `/api/mb/search?q=&kind=`, `/api/mb/artist/<mbid>/albums` | MusicBrainz through Atlas, each result marked owned or wanted |
| `/api/caa/<release-group mbid>` | A 250 px cover from the Cover Art Archive |

#### POST

| Path | Body | What |
| --- | --- | --- |
| `/api/wants` | `action`: `add`, `remove`, `retry`, `hold`, `deepcrate` | The wishlist. Writes `wants.json`; deepcrate follows |
| `/api/playlists` | `{action: "wish", id}` or `{action: "unwish", ids}` | A playlist's missing songs onto the wishlist, and its Undo |
| `/api/settings` | `{"listenbrainz": name}` | Sets the ListenBrainz user |
| `/api/rebuild` | none | Builds now. 409 if already building |

There is no route about playing, queues or players in Atlas. "What is playing" lives in Doctor (section 5).

### The build

A build reads everything and writes the files the app loads. It runs when `lib.json` is missing, nightly at 10:10 UTC, two minutes after beets' library file last changed (at most every ten minutes), and on `POST /api/rebuild`. One build at a time.

In order:

1. Read beets (a copy of `library.db`).
2. Read Navidrome (a copy of `navidrome.db`), for play counts and album ids.
3. Read AudioMuse (Postgres), for moods and sound fingerprints.
4. Genre families, then MusicBrainz credits (cached 120 days), then people and artists.
5. Covers: a 720 px still and an accent colour per album, and which albums have an animated `cover.webp`.
6. English names, photos, the sound map, listens.
7. Write `match.json`, `lib.json` and `live.json`, and start making small animated covers in the background.

Files in Atlas's folder (`…/beets/atlas/`). The JSON files and the lookup caches are never served as files, only through the API. `covers/` is served at `/covers/<file>` and the small animated covers at `/live/<key>.webp?s=1`:

| File | Holds |
| --- | --- |
| `lib.json` | The last build as rows, plus each song's sound fingerprint check (`prints`). Deleting it and rebuilding gives a fresh sound map |
| `match.json` | Lookups by MusicBrainz recording id, by artist and title, and by release group, for matching listens and wishlist items to the library |
| `live.json` | `{album key: path of its animated cover}` |
| `live/<key>.v2.webp` | The small animated covers |
| `listens.json` | ListenBrainz history, synced every 30 minutes |
| `wants.json`, `settings.json`, `playlists/*.json` | The wishlist, settings, imported playlists |
| `covers/`, `mb/`, `mbsearch/`, `caa/`, `lineage/`, `photos.json`, `cache.json` | Caches |

The sound map holds still: a song keeps its place between builds, a new song lands among the five that sound most like it, and the whole map is laid out again only when new songs outnumber placed ones.

### The library as the app sees it: `GET /api/lib`

Top level: `{v: 2, now, user, generated, counts{albums, tracks, hours, artists, people, missing, analyzed, plays}, map, families[[name, colour] × 9], albums[], tracks[], artists[], people[], topMissing[], listensN}`. Rows are arrays; the front end reads them by position (`expandLib` in `app/js/real.js`). New fields are added at the end of a row, in `lib_rows`, never as a file of their own.

**Album row**

| # | Field | # | Field |
| --- | --- | --- | --- |
| 0 | key, `a<beets album id>` | 9 | MusicBrainz release id |
| 1 | title | 10 | credits `[[name, role, person id]]`, up to 12 |
| 2 | album artist | 11 | accent colour from the cover |
| 3 | artist id (null for compilations) | 12 | beets `albumtype` |
| 4 | year | 13 | **Navidrome album id** |
| 5 | genre family index | 14 | last played (Unix time, 0 = never) |
| 6 | added (day) | 15 | disambiguation |
| 7 | format, like `FLAC 24/96` | 16 | English name |
| 8 | cover file name in `covers/` | 17 | 1 if it has an animated cover |

**Track row:** 0 key `t<beets item id>`, 1 title, 2 album key, 3 artist id (null = the album's), 4 artist (null = the album's), 5 track number, 6 seconds, 7 plays (from Navidrome), 8 BPM, 9 disc, 10 place on the sound map `[x, y, z]` or null, 11 English name.

**Artist row:** 0 id, 1 name, 2 family, 3 songs, 4 plays, 5 picture file, 6 album keys, 7 English name.

**Person row:** 0 id, 1 name, 2 `{role: songs}`, 3 album keys, 4 songs, 5 `{artist id: songs}`, 6 the artist id when the person is also an artist, 7 top role, 8 role family (production, engineering, writing, performance), 9 photo file.

### Ids

| Thing | Id | Note |
| --- | --- | --- |
| Album | `a<beets album id>` | Not a forever-id: an album that is imported again gets a new number |
| Song | `t<beets item id>` | Not a forever-id either: beets hands a removed song's number to the next one imported |
| Artist | MusicBrainz artist id when beets has one; else `x` plus 16 hex characters from the name | |
| Person (credits) | Same scheme, shared with artists | |
| Wishlist item | 12 hex characters | |
| Inbox folder | 12 hex characters | |

**Navidrome ids.** During a build Atlas matches every Navidrome song to a beets song, by path first and then by MusicBrainz recording id (`nd_to_track`, lines 2880 to 2895). It uses the match for play counts and the sound map, then throws it away. What leaves the server:

- The Navidrome **album** id: yes, album row column 13.
- The Navidrome **song** id: no. Not in `lib.json`, `match.json` or any answer Atlas gives.
- A Navidrome **artist** id: no, nowhere.

(Doctor is the one place Navidrome song ids show up: `GET /doctor/api/playing` returns the song id and album id of whatever is playing, and `GET /doctor/api/lyrics` takes a song id. Neither maps an id to a beets song.)

This answers the plan's "to check first". Albums can be looked up both ways today. Songs can't, and the desktop app will hold Navidrome song ids. Section 7 has the options.

### The front end

- **Boot.** `index.html` holds the shells that survive page changes (menu button, search button, `<main id="main">`, the menu, the sheet, the pop, the curtain, the toast) and a black splash with the wordmark. Classic scripts, no modules, in a fixed order that three places must agree on (`index.html`, `tools/build.py`, `real.js`; a test checks).
- **One global, `window.Atlas` (`A`).** Every file is a function that hangs things on it. Helpers, the library index `A.db`, covers, the router, toast, sheet, pop, menu and search are in `core.js`. The event bus (`A.on`, `A.emit`) is in `doctor.js`.
- **Pages.** `A.pages.<name> = { theme, title, needs?, render(main, r) → cleanup }`. The router is hash-only (`core.js` lines 293 to 298). `main` is the same element for every page; only its contents are replaced.
- **Two grounds.** `html[data-time='void']` (black: #0A0A0A ground, #EDEDED ink) and `'paper'` (white: #F2F2F0, #0B0B0B). Nothing else. Only music carries colour, plus four status colours. A disc-shaped curtain plays between pages of different grounds.
- **Live data or sample data.** On the NAS, `real.js` fetches the library, Doctor's state and the wishlist, turns rows into objects, then loads the other scripts. In the claude.ai prototype copy, `sample.js` makes a pretend library and every action is pretend. The switch everywhere is `A.live`.
- **The library is indexed once**, when the scripts load. A player whose library changes while it runs needs that changed.
- **Covers.** `A.cover` gives `covers/<file>`, else the Cover Art Archive proxy, else a drawn cover. `A.coverImg` and `A.art` mark an album that has an animated cover with `data-live`; one watcher in `core.js` (`liveWatch`) swaps the animated file in while the cover is on screen and back out when it leaves. The album's own big file is used only for the large cover on the album page and the Lyrics page; everything else gets the small copy. Nothing animated with reduced motion or data saving.
- **The Lyrics page** asks Doctor every 1.5 s where the song is, runs its own clock in between (a difference under 0.35 s is eased in; a bigger one is a seek), asks once per song for the words, and hands TTML to the `am-lyrics` web component.

#### What can be reused in the desktop app

| File | Verdict | Why |
| --- | --- | --- |
| `core.js` | Reuse, with changes | The useful heart: helpers, `A.db`, covers, router, toast, sheet, pop, menu, search, reveal. Needs its own routes, pluggable cover addresses, the event bus moved in, and the index built on demand |
| `real.js` | Reuse part | `expandLib` is the contract with `/api/lib`. The loader and Doctor parts are Atlas-only |
| `api.js` | Pattern only | Keep the shape and the error handling; every call goes through Rust instead of `fetch` |
| `pages.js` | Reuse, with changes | Library grid, Album, People and Person are screens a player needs. Take out Rename, Report, Delete and the Wishlist; add play controls |
| `lyrics.js` | Reuse the idea | In a player the clock is the engine's own position, so the polling, the guessing and the nudge go. The design system has its own LyricLine, so `am-lyrics` may not come along |
| `stats.js`, `history.js` | Reuse, with changes | The calendar and the history search work on the listens shape. `readQuery` in `history.js` is pure and has its own tests |
| `sky.js`, `connections.js` | Reuse later | The sound map and the tree, for the Atlas panel |
| `sample.js` | Reuse as a fixture | Lets the UI run with no server |
| `doctor.js`, `inbox.js`, `wish.js`, `playlists.js`, `lab.js` | Atlas-only | Doctor, the Inbox, the wishlist, imported playlists, the home narrative |
| `atlas.css` | Reuse the generic parts | Base, type, layout, controls, sheet, toast, track rows, skeletons. The client's own tokens and `ma-` classes come first |

`tests/test_lab.py` pins many exact strings in these files. Atlas's copies must not be edited for the client's sake; the client works on its own copies.

#### Third-party code and fonts in Atlas

| File | Version | Licence | Note for the client |
| --- | --- | --- | --- |
| `gsap.min.js` | 3.15.1 | GreenSock's standard licence ("All rights reserved", free to use, not open source) | Used all over Atlas's front end. The client can avoid it with CSS and the browser's own animation; a choice to make in Phase 1 |
| `lenis.min.js` | 1.3.29 | No notice in the file | Smooth scrolling, used in one place |
| `am-lyrics.js` | 1.10.0 | MPL-2.0 (bundles Lit, BSD-3; tslib, 0BSD) | Its source can call outside lyric services, and the copy in the repo is the unguarded one. Section 7 lists the four parts of Atlas's guard; a copy in the client needs all four |
| Agency FB Bold (`.ttf`, `.woff2`) | 1.01 | "Copyright (c) 1995, The Font Bureau, Inc. All rights reserved". No licence file in the repo | Joey's own design system uses it. Bundling it inside an app is his call |
| IBM Plex Sans and Mono (`.woff2`) | | SIL OFL 1.1, text included | Free to bundle |

### How a change reaches the NAS

1. Change the code, bump the version string of every deployed file touched, run `python3 tests/run.py`, commit.
2. `python3 deploy/make_release.py NAME --note "…" --to /mnt/Main/media` packs only what changed. It refuses uncommitted changes, an unbumped version, and a name used before.
3. Run the printed install command. It checks the package's checksum and that the NAS still matches `deploy/nas-state.json`, backs up what it replaces, installs, restarts the containers and checks them.
4. `Done: NAME` → `python3 deploy/mark_installed.py NAME`, commit, check it live. `STOP:` → nothing changed on the NAS; fix and release under a new name.
5. Undo: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-NAME.sh`, then `mark_installed.py NAME --rolled-back`.

One release at a time. Anything outside `deploy/targets.json` (beets config, compose, TrueNAS apps, slskd) needs a one-off package in the same style (`docs/examples/`).

On Dec 10 `python3 tests/run.py` passed in full on the NAS ("All checks passed"), and the app it builds is byte-identical to the installed one.

---

## 5. Library Doctor

Doctor does the work that touches music files. Atlas's pages call it; it calls Atlas for the wishlist and a rebuild. It is the only one of the two that talks to Navidrome's API.

### The server

- One Python program on port 8020 (the code binds every interface, `library_doctor.py` line 3634), reached as `/doctor/`. Paths work with or without the `/doctor` prefix.
- **No sign-in.** Reads are open. Writes need a token: a random string made when Doctor starts, handed out by `GET /api/state`, new on every restart. A write with an old token gets 409 `{stale: true}`: read the state again and retry.
- `POST /api/action` has the same same-site rule as Atlas and must be sent as JSON. Doctor's old form POSTs (any other path; its own older pages use them) check the token only. No CORS headers anywhere.

### Routes a client would use

| Path | Returns |
| --- | --- |
| `GET /api/playing` | `{ok, players[]}`: every player with a song on. Below |
| `GET /api/lyrics?id=<Navidrome song id>` | `{ok, id, timing: words/lines/plain/none, ttml, text, lang, backing, voices}`. Below |
| `GET /api/state` | Everything Doctor knows: the write token, library stats, the last health run, findings per album, duplicates, incomplete albums, Navidrome's missing entries, trash, reports, `intake` (held, passed, stuck), `inbox{version, count}`, mood playlists, English-name suggestions |
| `GET /api/album/<beets album id>` | One album: files with their check results, findings, duplicates, what is missing, cover, report |
| `GET /api/inbox`, `/api/inbox/item/<key>`, `/api/inbox/history`, `/api/bin` | The Inbox list, one folder with its candidates, what was imported, both trashes |
| `GET /cover/<beets album id>` | The album's cover as beets has it |
| `POST /api/action` | `{token, op, …}`. Every change: trash, keep, fix, rename, English names, reports, intake and Inbox actions. Answers `{ok, msg, undo}` |

For the Inbox badge in the desktop app, `GET /api/state` already has what is needed: `inbox.count`, `findings`, `reports`, `intake.held`.

Albums and songs in Doctor's answers carry beets ids. (Inbox folders and held downloads have keys of their own.) Outside `/api/playing` and `/api/lyrics`, a Navidrome id appears in one place: `state.navidrome.missing[].id`, Navidrome's id for a missing entry. Nothing maps a Navidrome song id to a beets song; Doctor's only bridge is the file path.

### How Doctor talks to Navidrome

This is the pattern the desktop app repeats, so it is spelled out (`subsonic()`, lines 680 to 688):

```
GET {Navidrome}/rest/<method>?u=<user>&t=<md5(password + salt)>&s=<salt, new each call>&v=1.16.1&c=library-doctor&f=json
```

The password itself is never sent. The answer is JSON under `subsonic-response`; a `status` other than `ok` is an error. Doctor's login comes from the container's `ND_USER` and `ND_PASS`. For deleting Navidrome's "missing" entries it also uses Navidrome's own API (`POST /auth/login`, then an `X-ND-Authorization: Bearer` header), which needs an admin login.

**What is playing.** One call: `getNowPlaying`. From each entry Doctor reads `id`, `albumId`, `title`, `displayArtist` or `artist`, `album`, `duration`, `playerName`, `playerId`, `username`, `minutesAgo`, and, when the player sends OpenSubsonic's `reportPlayback`, `positionMs`, `state` and `playbackRate`. It answers a row per player:

`{key, player, id, title, artist, album, albumId, length (ms), pos (ms), rate, state, reported, exact}`

- A player that reports its position: `reported: true`, and `pos`, `state` and `rate` are Navidrome's own. Navidrome keeps the position moving between the player's reports. Feishin and Narjo both do this (checked Dec 9).
- A player that doesn't: Doctor times the song from when it first saw it. `reported: false`, and a pause or a seek can't be followed.

**Lyrics.** One call: `getLyricsBySongId` with `id` and `enhanced=true`. The answer is `lyricsList.structuredLyrics[]`, a list of layers.

- Doctor takes the `main` layer with the finest timing: words, then lines, then plain text.
- From a layer it reads `lang`, `offset`, `synced` and `line[]{start, end, value}`.
- For word timing it reads `agents[]{id, role}` (roles `main`, `voice`, `group`, `bg`) and `cueLine[]{index, start, end, value, agentId, cue[]}`. Each `cue` is `{start, end, value, byteStart, byteEnd}`.
- `byteStart` and `byteEnd` are byte positions in the line's UTF-8 text, both inclusive.

It answers with the TTML that Apple Music uses: a `<p begin end ttm:agent>` per line and a `<span begin end>` per word (a space after a span ends a word). Backing vocals sit inside `<span ttm:role="x-bg">`.

`doctor/doctor_lyrics.py` is 223 lines of pure functions with 31 tests (`tests/test_lyrics.py`). It is the reference for reading Navidrome's word-timed lyrics, whichever language the client's version is written in.

### Jobs that run by themselves

| Job | When (container time, EST) | What |
| --- | --- | --- |
| Health check | Nightly 04:30 | Decodes every new or changed file, compares paths and track numbers with Navidrome. Flags only |
| English names | After each health check | Suggestions from MusicBrainz and Apple. Never written until Joey uses one |
| BPM and lyrics fill-in | Nightly 05:15 | beets' autobpm and lyrics plugins for songs that lack them |
| Mood playlists | Every 10 s | Gives AudioMuse's `_automatic` playlists readable names; their ids change with every AudioMuse run |
| Navidrome cleanup | After a trash, or every 10 minutes | Rescan, then remove "missing" entries for files Doctor removed |
| Intake | Every 20 s | Checks downloads that have been still for 90 s |
| Inbox lookups, Inbox jobs | Every 30 s; a queue, one at a time | beets lookups; imports, trash, undo, restore |
| Trash sweep | Hourly | Deletes trash batches older than 14 days |

### A download, step by step

1. slskd finishes a folder; its hook moves it to `/music/intake`. (A folder with any failed file never gets there: it shows under "Stuck in slskd".)
2. Intake checks every file: readable, a full ffmpeg decode, FLAC checksum. One bad file sends the folder to `/music/quarantine`; otherwise it moves to `/music/review`.
3. The Inbox looks the folder up with beets and shows candidates. "You already have this album" is asked of the library each time, never saved.
4. Joey imports. It is always a move. beets' plugins run: MusicBrainz, genres, English names, cover art, BPM, lyrics, and the animated-cover hook.
5. Navidrome rescans. Atlas rebuilds a few minutes later.

### What the tags hold, and who writes them

The desktop app plans to group artist pages by release type and later mix by BPM and key. Counted on Dec 10 in a throwaway copy of beets' library (335 albums, 4,306 songs):

| Data | Written by | State |
| --- | --- | --- |
| `albumtype` (one value) | beets, from MusicBrainz | album 247, single 48, ep 39, compilation 1. This is all Atlas and Doctor pass on (album row column 12) |
| `albumtypes` (a list) | beets, from MusicBrainz | Carries the second word: soundtrack 7, compilation 9, live 9, remix 2, mixtape/street 2. **Nothing in the Atlas repo reads it** |
| BPM | beets' autobpm, at import and nightly | 4,287 of 4,306 songs |
| Key (`initial_key`) | Nobody | 53 songs, from tags the files came with |
| ReplayGain | Nobody | About a quarter of songs, from tags the files came with |
| Lyrics | beets' lyrics plugin (LRCLIB) | 2,941 songs, 2,312 of them timed |
| English names (`albumversion`, `subtitle`) | The engtitles plugin and Atlas's Rename sheet | 6 albums |

What follows from it:

- EP and Single can be read from Atlas today. Live, Mixtape, Soundtrack and Remix can't: they are only in `albumtypes`. Compilation mostly can't either: one album has it as its `albumtype`, the other eight only in `albumtypes`. The client reads them from Navidrome, or Atlas grows a column. What Navidrome passes on for these files has not been checked.
- Key mixing (Phase 6) has almost no data yet. Something would have to analyse the library first.
- ReplayGain (an Audio Lab feature) covers a quarter of the library. The same.

---

## 6. The desktop client: decisions, stack, design

### Decisions so far

| When | Decision | Where it is written |
| --- | --- | --- |
| Dec 10 | A new Tauri 2 app, not a Feishin fork and not an Atlas extension | `docs/PLAN.md` |
| Dec 10 | Front end in plain JavaScript, no framework, starting from Atlas's front end code. Code that is reused is copied into this repo | `CLAUDE.md` |
| Dec 10 | The audio engine is ours, in Rust: Symphonia decodes, Navidrome streams with `format=raw` so it never transcodes | `CLAUDE.md`, `docs/PLAN.md` |
| Dec 10 | Mac: the device's sample rate follows the file, no hog mode by default, no software volume in bit-perfect mode. Windows: WASAPI exclusive, shared mode as fallback | `docs/PLAN.md` |
| Dec 10 | Two listening modes, bit-perfect and Audio Lab. Turning on any Audio Lab feature switches modes, and the player always shows which is on | `docs/PLAN.md` |
| Dec 10 | The riskiest part is proven first: Phase 0 is a command-line audio test, and nothing else is built until it passes on the Mac | `TODO.md`, `docs/PHASE0.md` |
| Dec 10 | The code lives on the NAS; Mac builds and the audio test happen on Joey's Mac from a pulled copy | `CLAUDE.md` |
| Dec 10 | On the NAS, Rust builds and tests in a throwaway Docker container, not on the host | Joey, in the Dec 10 session; `tools/nas-cargo.sh` |
| Dec 10 | Early phases stay simple. Joey's first message in the Dec 10 session: "Phase 0, such as the rust engine, will be simplistic in nature as we get the first steps done" | Only here; the message is not saved in the repo |
| Dec 10 | The look is the design system in `design/`: black ground, bone ink, hairlines, mono labels, colour only from album art plus three state colours | `design/README.md` |
| Dec 11 | Phase 1 starts before Phase 0 has passed on the Scarlett. Joey chose "Start Phase 1 now" when asked. Phase 1 plays through the web view and does not lean on the engine. The Scarlett test still decides the engine's design before Phase 2 | Joey, in the Dec 11 session |

Not decided yet: see section 11.

### The stack

| Layer | Choice | Notes |
| --- | --- | --- |
| Shell | Tauri 2 | System web view: WKWebView on Mac, WebView2 (Chromium) on Windows. Visual effects (blur, animated backdrops, animated WebP) must be tried on both |
| Front end | Plain HTML, CSS, JavaScript | No framework, few dependencies, like Atlas. Tokens from `design/tokens.json` as CSS custom properties; classes with the `ma-` prefix from `design/components/bundle.css` |
| Backend | Rust | Holds the audio engine and talks to Navidrome, Atlas and (through Atlas) slskd |
| Decoding | Symphonia and opus-decoder | FLAC, WAV, MP3, AAC-LC, Ogg Opus |
| Output, Mac | CoreAudio | Set the device's nominal sample rate per track; float samples at exactly that rate; no hog mode |
| Output, Windows | WASAPI exclusive | cpal's WASAPI backend looks shared-only (section 8), so a crate that does exclusive mode is needed. Focusrite's ASIO driver only if WASAPI misbehaves |
| Credentials | OS keychain | Env vars `ND_URL`, `ND_USER`, `ND_PASS` while prototyping |
| Tests | `cargo test` for the engine | See section 9 for what the NAS can and can't run |

### The engine, as it should end up

```
Navidrome stream (format=raw)  ─►  decoder (Symphonia)  ─►  [ Audio Lab: EQ, correction, spatial, crossfade ]  ─►  output device
        or a local file                                        (skipped entirely in bit-perfect mode)              at the file's own rate
```

- **Bit-perfect mode:** the decoded samples reach the device unchanged. No resampling, no volume scaling, no dither. Volume is the Scarlett's knob.
- **Audio Lab mode:** the same path with processing switched in. Any digital volume control belongs here, clearly marked.
- **Gapless:** the next track is opened before the current one ends. A change of sample rate between tracks is allowed a tiny gap.
- **The visible check:** the FormatReadout shows the source format and the device's current rate, for example `FLAC 24/96 → SCARLETT 96 KHZ`, with the mode's colour. The engine provides the text.
- **Fallback:** when the Scarlett is unplugged, playback goes through the web view or the default device, and the readout says so in a full sentence.

Phase 0 builds only the first, smallest version of this (section 8).

### The design system (`design/`)

**The idea**, in the design README's words: "The chrome is an instrument; the art is the light." Everything the app draws itself is black, bone white and grey, square, ruled with 1px hairlines and labelled in mono. Colour enters only through the music.

| Token group | Values |
| --- | --- |
| Ground and surfaces | `ground` #050505, `surface-1` #0e0e0e (panels), `surface-2` #161616 (hover, the player) |
| Lines | `line` #2a2a2a (decorative hairlines), `line-strong` #6a6a6a (control borders, focus) |
| Ink | `ink` #ecebe7 (bone, not white), `ink-muted` #9a9893, `ink-faint` #85837d (only on ground or surface-1), `ink-inverse` #050505 |
| State | `bitperfect` #4fd6e8 (untouched audio), `lab` #a8b86e (Audio Lab is changing the sound), `signal` #ff4a2e (live: now playing, recording, errors). Dots, 1px marks and short mono words only; never large fills, never button colours; `bitperfect` and `lab` never together |
| Scrim | `rgba(5,5,5,0.62)` over the blurred art backdrop |
| Type | Display: Agency FB Bold, uppercase (96 / 48 / 28 px). Text: IBM Plex Sans (title 18, body 14, small 12, lyric 34). Mono: IBM Plex Mono (label 11 with 0.12em tracking, data 12, data-l 16) |
| Spacing | 4, 8, 12, 16, 24, 32, 48 px |
| Radius | 0 by default; 2 px chips; 20 px for the floating player and mini player only; pills for the one main action |
| Shadow | One: `shadow-float`, on the floating player and mini player |

- **Components** (CSS classes, no React): PlayerBar (the floating player, the one soft shape), FormatReadout, TrackRow, Button (bracket button and pill), LyricLine.
- **The art layer:** now playing fills the window with the cover, blurred about 80px, drifting slowly, under the scrim. An animated `cover.webp` is used for both the art and the backdrop when the album has one. Every other screen stays black.
- **Motion:** slow, never bouncy. 240ms ease-out for panels and hovers; 600ms page transitions with the art as one shared element; 20 to 40 s per backdrop drift; lyrics words fade in 120ms. With the OS "reduce motion" setting: no drift, cross-fades only.
- **Voice:** labels are nouns in caps (`QUEUE`, `PLAYING NEXT`), often framed with `//` or brackets; messages are full sentences ("Scarlett not found. Playing through the Mac's speakers.").
- **Custom artist fonts:** an artist can carry its own display face, stored in Atlas; it replaces Agency FB on that artist's pages and on now playing.

**The moodboard** (`design/moodboard.jpg`): the top-left tile is the reference for now playing: a full-window blurred cover (blue, from the album art), the cover on the left, "Now Playing" and "Playing Next" on the right. The rest is the chrome's language: black and white technical print (mission-patch headers, mono type inside ruled frames, `//` and brackets), wireframe globes, point clouds, contour terrain, dither, orbital diagrams, HUD corner ticks, and white pills on black for the few soft controls.

**Reference files in `design/` that are not in git:** five screen recordings (`Recording 2026-12-07 201424.mp4`, `Screen Recording 2026-12-07 201247.mp4`, `Untitled_loop_browser.mp4`, `(2)`, `(3)`; 63 MB together). They have not been watched: the NAS has nothing that plays video. `Screenshot 2026-12-07 200816.png` is in git: a yellow page with a cross-hair cursor, hairline rules and mono capitals.

**What the design system does not have yet** (work for Phase 1, not problems to fix now):

- No CSS file turns `tokens.json` into the custom properties (`--ground`, `--ink`, `--font-mono`, `--space-3`…) that `bundle.css` uses. Something has to generate or hand-write it.
- No motion or blur tokens, though the README gives the numbers.
- The fonts are not in this repo. `bundle.css` loads IBM Plex Sans, IBM Plex Mono and Barlow Condensed (the stand-in for Agency FB) from Google Fonts for now (section 10, D3). Agency FB itself still has to be copied from `atlas/app/fonts/`.

### Features and phases

`docs/PLAN.md` holds the full sheet with how each feature would work. In short:

| Phase | What | Done when |
| --- | --- | --- |
| 0 | Audio test: a command-line Rust player, `audio-probe` | Joey hears a 16/44.1 and a 24/96 FLAC, sees the rate follow the file in Audio MIDI Setup, and the code is committed |
| 1 | Base app: Tauri 2, Atlas-style front end, Navidrome sign-in (keychain), browse, search, queue; playback through the web view for now; plain look | It builds for Mac and plays the library |
| 2 | The engine in the app: bit-perfect, gapless, the FormatReadout. Release types (album, EP, single, mixtape) on artist pages | Usable daily |
| 3 | Daily-driver features: word-by-word lyrics, smart playlists, playlist folders, mini player, animated covers, the backdrop, queue sync, media keys. Then the polished design pass, prototype first | |
| 4 | Atlas and the library: Atlas side panel, play links from Atlas, slskd search and download, custom artist fonts, Inbox badge. Needs Atlas releases | |
| 5 | Audio Lab: parametric EQ, headphone correction (AutoEQ's free measurements), crossfeed and virtual speakers, music videos | |
| 6 | Stretch: key and BPM mixing, missing songs as placeholders in playlists | |

**Atlas releases the phases need.** The table says Phase 4, but Atlas work starts earlier:

- Phase 2: release types beyond album, EP and single, and the override for wrong ones, need Atlas to pass more on (section 5), unless Navidrome turns out to carry them.
- Phase 3: playlist folders live in Atlas.
- Phase 4: the panel, play links, slskd, artist fonts.
- Phases 5 and 6: music videos matched to songs, and missing-song placeholders, live in Atlas.

Atlas releases go one at a time. The first one made for the client has to get past two problems in the release tool (section 10, G1 and G2).

Also planned, from Feishin's and Cider's feature lists: a queue sidebar; queue sync through Navidrome so Narjo (the phone player) can pick up where the desktop left off; scrobbling to ListenBrainz through Navidrome; media keys and the OS now-playing controls; phone remote (Atlas on the phone); keyboard shortcuts; ReplayGain and crossfade (Audio Lab only); lyrics translation; optional Discord status.

### Phase 1, as it is being built (started Dec 11)

**Where the code is.** `app/` is the Tauri app: a small Rust program (`app/src/main.rs`) that opens the window and passes the pages' commands to `shared/`, which the Swift app runs on too, and the pages themselves in `app/ui/` (plain HTML, CSS and JavaScript, no build step). Rust code that needs no window goes where the NAS can test it, not into `app/`: the NAS cannot run `cargo test` on anything that depends on Tauri.

**What the NAS can and can't do with it.**

- **It can type-check the app for the Mac:** `tools/nas-check-app.sh`. That checks the Rust code against Tauri 2.13.0 and Apple's interfaces, and checks `tauri.conf.json`, the capabilities and the icons, since Tauri reads them while compiling. Tried with a mistake planted in the Rust code and one in `tauri.conf.json`: both were caught.
- **How:** one of Tauri's libraries compiles a little Objective-C for the Mac. The NAS has no compiler for that. A type-check never reads the result, so `tools/stub/cc` and `tools/stub/ar` stand in and make empty files.
- **It can't build, run or show the app.** No window has been seen on the NAS. It has no JavaScript engine either (no Node), so nothing runs the pages' scripts there. What a page looks like and whether its script works is seen on the Mac only.
- **It can look for slips in the pages:** `tools/check-pages.py`. Brackets and quotes that do not pair up, an id or a command that does not exist, a file that is not there, anything the content security policy would block. Tried with four slips planted: all four caught. It is a rough check and no more.
- **Windows is not checked.** Tauri's build for Windows wants Microsoft's resource compiler or `llvm-rc`, and the container has neither.

**Settled with Joey on Dec 11:**

- **Name:** `Atlas`, the same as the web app. "Atlas is fine, that's the goal." It is the window's title, the product name, and the name Navidrome lists the app under (its Players list, and Atlas's Lyrics page: "Following Atlas, word by word").
- **Identifier:** `local.atlas.desktop`. Joey has no domain to name it after. The Mac files the app's settings and its keychain entry under this, so it stays.

**Still placeholders:**

- **Icon:** drawn by a script (a bone square frame on black).
- **The Mac first.** Nothing in the code is Mac-only so far, and nothing has been tried on Windows.

**Rules the pages keep.**

- Nothing is fetched from the network by a page. The design system's stylesheet began with a line that fetched fonts from Google: the app's copy leaves it out, and the fonts are files in `app/ui/fonts/` (copied from Atlas).
- A content security policy is set in `tauri.conf.json`: pages may load only the app's own files, and may talk only to the Rust side. No inline scripts and no `style=` attributes: both are blocked by it.
- Pages reach Rust through `window.__TAURI__.core.invoke`. There is no bundler.

**How a cover and a song reach the page (step 2).** Section 7 left this open. What is built:

- **The page gets an address only the app understands:** `media://localhost/cover/<id>/<size>` in a picture, `media://localhost/song/<id>` in a player. (Windows spells it `http://media.localhost/...`. The page picks the spelling from what `about` says the system is.) No sign-in is in it, and the content security policy lets pictures and players load from there and nowhere else outside the app.
- **Tauri hands each such request to Rust** (`register_asynchronous_uri_scheme_protocol`, in `app/src/main.rs`). Rust answers on a thread of its own, since the answer waits on Navidrome.
- **What is answered is decided in the engine, `engine/src/media.rs`,** which knows nothing of Tauri and is tested on the NAS against the pretend Navidrome. It takes the id out of the address, asks Navidrome, and turns a failure into a status and a plain sentence. An id may hold any mark: the page writes it into the address with `encodeURIComponent`, this side turns it back, and it reaches Navidrome as a value in the call, never as part of the call's address. A test sends an id shaped like extra settings (`a&u=someone`) and checks that Navidrome gets it as the id and that the call is still made as the signed-in user.
- **A song goes out in parts.** A player asks for "bytes 0 to 1", then "from byte 0 on", and from somewhere else when the listener jumps. Each answer holds 1 MB at most, however much was asked for, and says which bytes it holds. The answer with a song's first byte holds 256 KB at most (since Dec 11): a player gets nothing of an answer until all of it is there, and on a slow line a whole megabyte made the start wait. The player asks for what follows. Tauri's own file protocol does the same (read in its source, `protocol/asset.rs`: `MAX_LEN`). So a song starts before all of it has arrived, a jump is one small call, and no answer is ever big. This matters because Tauri hands a whole answer over in one piece: it cannot stream one.
- **Each part is asked of Navidrome as a part:** `stream?id=…&format=raw` with a `Range` header (new in the client: `Server::stream_part`). The real Navidrome honours it: jumps worked on the Mac (Dec 11). Had it sent the whole song instead, a part from the start would still work and a jump would fail with a sentence that says so.
- **A cover goes out whole,** scaled by Navidrome to the size the page names (`getCoverArt`, new in the client: `Server::cover`).

**Settled on the Mac, Dec 11:** the Mac's web view lets a player (an `<audio>` element) load from the app's own address, and jump. The fallback that was kept in mind, a small server inside the app on `127.0.0.1`, is not needed for sound. **Open:** why the cover did not load (step 2, above).

**The test screen (gone since step 6).** A box under the first one: paste a song id, press `[ LOAD ]`. It shows the cover, the title, Navidrome's word on the format, the Mac's plain player, two buttons that jump, and a record of what the picture and the player reported. It reads the sign-in from `ND_URL`, `ND_USER` and `ND_PASS`, as the audio test does. It goes when browsing is built.

**Left as it is in step 2.**

- **Navidrome sees the app as `audio-probe`,** the audio test's name. The app gets its own name in Navidrome's Players list when the app's name is settled (step 3).
- **Nothing is kept.** Every part is fetched from Navidrome when asked for, and a cover is kept only as long as the web view keeps it (the answer allows an hour).
- **No play is reported or counted.** `reportPlayback` and scrobbling come with the player (step 6). Since Dec 12 plays are reported: "Reporting plays", below.
- **Any page in the app can ask for any cover or song.** The app shows only its own pages.

**Sign-in (step 3).**

- **The address and the user name** are kept in `sign-in.json` in the app's settings folder (on the Mac, `~/Library/Application Support/local.atlas.desktop/`). Neither is a secret.
- **The password is kept in the system's keychain and nowhere else:** Keychain Services on the Mac, the Credential Manager on Windows, through the `keyring` library (4.2.0). The entry is filed under the app's identifier and named `user@address`.
- **Only a sign-in that Navidrome accepts is kept.** The app pings first. A refused or unreachable sign-in writes nothing.
- **A run starts by asking who is signed in.** The kept sign-in is checked with Navidrome once. If it holds, nothing is typed. If Navidrome can't be reached, the form is shown with the reason and a `[ TRY AGAIN ]`, and the password stays in the keychain. If Navidrome no longer takes the password, the form asks for it again.
- **Navidrome turns sign-ins away after several wrong ones, and does not say so.** Found on the Mac, Dec 11: Joey signed out, tried a wrong password many times over, then the right one, and was told it was wrong. Read in Navidrome's code (`server/subsonic/auth_limiter.go`, in its releases from 0.64.1): it counts the wrong sign-ins for a user name from one address. After five inside twenty seconds (its settings `AuthRequestLimit` and `AuthWindowLength`, as they come) it turns every try away until the twenty seconds are over, the right password too. It answers such a try exactly as it answers a wrong password, on purpose, so the app can't tell the two apart. Tries it turns away are not counted, so the wait does not grow. The app keeps its own count of refusals (`account::Tries`). From the sixth refusal inside twenty seconds the screen says: "Navidrome refused that. After 5 wrong tries it turns every try away for up to 20 seconds, the right password too. Wait 20 seconds, then try once." The app holds nothing back itself. **Not covered:** wrong tries from another device under the same user name, which the app can't see, and a server whose two settings were changed. Joey ran the fixed build on Dec 11 and said "everything works". Feishin on the same Mac was signed out during the block too: Navidrome refuses every call under the user name while it lasts, whichever app makes it. **So once signed in, the app must not sign itself out on one refusal.**
- **The password field.** A password that did not work is left marked, so that typing puts a new one in its place and does not add to its end. `[ SHOW ]` shows what is typed.
- **Signing out** takes the password out of the keychain. The address and user name stay, to fill in the form.
- **The audio test's three settings still work,** for building the app: when `ND_URL`, `ND_USER` and `ND_PASS` are all set, the app signs in from them and reads and writes nothing.
- **The page holds the password only while it is typed.** It hands it to the Rust side with the sign-in command and keeps nothing. No command gives a password back.
- **Where the code is.** The rules above are `engine/src/account.rs`, tested on the NAS against the pretend Navidrome with a pretend keychain (the `Vault` trait). The real keychain is about twenty lines in `app/src/main.rs`. **Nothing on the NAS can run those lines:** they are type-checked for the Mac and no more.
- **Known nuisance while building:** to the Mac's keychain a rebuilt app is a new app, so after each rebuild the Mac may ask for the Mac password before it hands the Navidrome password over. A finished, signed app is asked once.
- **Not known until it runs on the Mac:** whether the keychain calls work as the library says, and how often the Mac asks.

**Browse (step 4).**

- **What is shown:** albums in a grid (added last, A to Z, or by artist, 60 at a time with `[ MORE ]`), every artist by letter, an artist's albums, and an album with its songs. Pressing a song plays it in the test player. `[ BACK ]` puts back what was on show before, as it was drawn and where it was scrolled to, without asking Navidrome again.
- **The calls** are Navidrome's `getAlbumList2`, `getArtists`, `getArtist` and `getAlbum` (`engine/src/subsonic.rs`). An entry with no id is left out, since it can't be asked about again. A year of 0 is no year.
- **What a page is told** is made in `engine/src/browse.rs`, as JSON with only what a page needs: names, ids, counts. It is tested on the NAS against a pretend Navidrome. The app's commands (`artists`, `artist`, `albums`, `album`, `song`, and `search` since step 5) pass it along and add nothing.
- **A refusal once signed in does not sign the app out.** It is most likely Navidrome's block after wrong passwords, so the screen says that and to try again in a moment.
- **Covers take turns, behind the sound** (`media::Desk` and `media::Gate`). A grid asks for dozens of covers at once. Navidrome works on a few at a time, lines up to a hundred more, and answers the rest "too many". And on a slow line every cover on its way takes a share from the song. So: three covers are asked for at a time, and one at a time while a part of a song is on its way. The cover asked for last goes first, since it is the one on screen now. A picture is only asked for once it comes near view. Sound never waits.
- **A cover that was fetched is kept** in memory until the app closes, up to 64 MB, the one asked for longest ago making room. It is kept for the person signed in, on that server. Most cover ids change when the cover does. A disc's cover id (`dc-…:1`) does not, so a changed disc cover shows after the app is started again.
- **First run on the Mac, Dec 11, on a line of 6.7 Mbit/s (a speed test Joey ran): it works, and it was laggy.** The grid, an album page and playing a song from it all worked, on Navidrome 0.65.0. But many covers in the grid were still empty squares, the cover in the test player stayed empty for 12 s and more, and a song took 7.5 s to be ready ("no more is arriving" at 3 s). Joey: "laggy, not giving me full playback". Six covers were then fetched at a time, with no regard for the song. Seven things sharing 6.7 Mbit/s leaves the song under 1 Mbit/s, and a 24-bit FLAC needs about 1.5 to 2. That is what the turns above are for. **Not yet run again on the Mac.** What "not full playback" was exactly (stops, or pauses to wait) is not known, and whether the Mac reached the NAS directly or through a Tailscale relay is not known.
- **Second run on the Mac, Dec 11, same line.** A song was ready in 0.29 s and playing at 0.33 s (it was 7.5 s). Then two things went wrong. The cover in the test player loaded 31.5 s after it was asked for. And the song had reached only 0:24 after 32.5 s of playing: it stopped to wait, about 24 s in. Joey: "its now buffering around 30secs". **Why is not known.** The first 256 KB came in 0.29 s, about 7 Mbit/s, so the line was not the limit at that moment. Two guesses, neither checked: Navidrome takes long over some covers (the first time it makes one at a size), and a cover asked for while a song loads waits for every cover already on its way; or a call to Navidrome hung until its 30-second limit. So that the next run shows it, the desk writes a line for each thing it asks of Navidrome (to the Terminal window: what, the wait for a turn, the time Navidrome took, the rate, what else was on its way), and the page's record says every ten seconds how far the song has arrived and says when a song that should be playing has stopped.
- **Cover ids do hold marks:** the ids in Joey's records are `dc-4eMkl6Pw9FZKaj1QCIz41h:1`, with a colon. The first version took only letters, digits and `-_.~`, so this is very likely why the cover of step 2 did not load.
- **"Could not start, AbortError" when changing songs is not a failure.** The web view gives that answer to every request to play that is open when the old song is dropped, and the new request has just been made. The song plays. The record now says so. If a web view did stop there, the player is asked once more when enough has arrived.
- **A long answer is taken whole.** The list of every artist in a big library is a few million bytes. The limit on an answer went from 4 MB to 32 MB.
- **The order of an artist's albums and an album's songs is Navidrome's.** Nothing is sorted again here. Grouping by release type (album, EP, single) is for later.
- **The pages** are `app/ui/library.js` and the layout in `app/ui/app.css`. **Nothing on the NAS can run them.** `tools/check-pages.py` finds slips only.
- **Not known until it runs on the Mac:** whether covers load, how a grid of covers feels, and how long the list of all artists takes.

- **Third run on the Mac, Dec 12, with the Scarlett Solo as the output.** Joey: "Trying on Scarlett Solo, everything works fine." He pasted no record. So the stop in the second run is not explained, and what was different is not known (the output, the line, the song). Nothing was changed for it between the two runs but the timing lines, which stay in. This is the web view's sound, through the Mac's mixer. It says nothing about the bit-perfect test of section 8.

**Search (step 5).**

- **What is shown:** a search box in the library. A search starts a moment (0.4 s) after the last key, or at once with `[ SEARCH ]` or Return. What is found shows as artists, albums and songs, in Navidrome's order: 12 artists, 24 albums and 50 songs at most. A list that was cut says so. Pressing an artist or an album goes there, and a song plays in the test player.
- **The call** is Navidrome's `search3` (`Server::search` in `engine/src/subsonic.rs`). What a page is told is made by `browse::search`, and the app's `search` command passes it along.
- **The words are tidied first:** no space at either end, one space between words. They go to Navidrome as one value, whatever marks they hold, so they can't change the call.
- **No words asks Navidrome nothing.** Navidrome takes an empty search to mean everything in the library.
- **A search is 100 characters at most.** Longer is refused in a sentence, unasked.
- **How it is known that there is more:** one more of each kind is asked for than is shown. When it comes, the list says there is more.
- **An answer with no search result in it is said as a failure,** not shown as "nothing found". Navidrome sends an empty result when it finds nothing (read from its source, and seen on the Mac: below).
- **Back and searching.** The first search can be gone back from. A search typed after another takes its place, so Back does not walk through each thing typed. What the last search found stays on show until the next one answers. Going back to a search puts its words in the box again.
- **Not built:** more than the first 12, 24 and 50; going from a found song to its album; a key that jumps to the search box.
- **Ran on the Mac, Dec 12.** Joey tried the four things he was given: results as you type; pressing a found artist, album and song; a search that finds nothing; one letter, where the lists say they show only the first ones. His words: "all 4 requests come back clean". So Navidrome does send an empty result when it finds nothing. Not said: names with marks, Back after several searches, and how quick typing feels.
- **A key to refresh, added Dec 12 (Joey asked for it).** `Ctrl+R` or `Command+R` asks Navidrome again for what is on show (`refresh` in `app/ui/library.js`). The song plays on, because the page is not loaded again. What is on show stays until the new answer comes. Not yet run on the Mac.
- **Asking again draws nothing unless something is new, added Dec 12 (Joey asked for it).** Joey: "I can refresh Albums as many times as I want, which I don't see with other platforms". Each press used to fetch and draw the whole page again, covers and all.
  - **The rule is on the Rust side** (`engine/src/browse.rs`). Every answer a page puts on show comes as `{mark, page}`. The mark is an md5 of the answer, as the page gets it. A page that asks again sends the mark back (`have`), and `unless_had` hands back `{same: true}` when the new answer has the same mark. Navidrome is asked every time, so "nothing new" is never a guess. Only what a page shows goes into the mark: a play count that went up does not count as new.
  - **Albums** can be several pages long. The page keeps one mark for each page of 60 it has on show. `albums_again` asks for each of those pages again, in order, and stops at the first that has changed. All the same: `{same: true}`. One changed: the first page comes back and the list starts again from its first 60. An album added past what is on show changes nothing on show, so it counts as nothing new. `[ MORE ]` asks Navidrome fresh. More than 20 pages on show (`MOST_CHECKED`) are not checked: the list just starts again.
  - **The page** says `Nothing new.` and touches nothing. When something is new, it draws it and goes back to where it was scrolled. A failure is said, and what is on show stays. Going to the place that is on show already (`ALBUMS` while the albums are on show, the order they are in, `Search` on the same words) goes to its top and asks the same way, and adds nothing to Back. One answer is awaited at a time, however fast the presses come.
  - **Cost of a press when nothing is new:** one small call to Navidrome for each page of albums on show (one, for anything else). No cover is asked for.
  - **Tests:** 3 new ones in `engine/tests/browse.rs`, against a pretend library that changes. 15 breakages of the new code: 14 caught, and the one left only changes the number 20, which the tests follow. Nothing on the NAS can run the page. Not yet run on the Mac.
- **Asked for on Dec 12, for later, low priority:** smaller covers when the line is slow. It is on the feature sheet in `docs/PLAN.md`.

**The queue and the player bar (step 6).**

- **The queue is kept by the Rust side** (`engine/src/queue.rs`), not by the page. It holds the songs lined up, which one is current, and how it repeats (off, all, one). Each change answers with the whole queue and with what the player should do next: `play` the current song from its start, `stop`, or `stay` as it is. So no rule about what plays after what lives in a page, the rules are tested on the NAS, and the engine of Phase 2 can play from the same queue.
- **The rules.** Playing a list puts it in the queue's place and starts the song pressed. Songs can be added right after the current one or at the end, and that never changes what is playing. A song that ends is followed by the next. After the last one the sound stops, or the queue starts over when all repeat. When one repeats, the song that ended plays again, and a press on Next still goes on. Previous starts the same song again once it is 3 seconds in, and before that goes to the song before. Taking the current song out plays the one after it. Taking out the last current song stops the sound and leaves no song current. A queue holds 10,000 songs at most.
- **What a song in the queue is.** The page hands back songs as `browse` told them. The queue keeps the eleven known fields only, each a text or a whole number, and refuses anything with no proper id. The id is the only part that ends up in an address.
- **The app's commands** are `queue` (how it stands) and `queue_play`, `queue_add`, `queue_jump`, `queue_next`, `queue_previous`, `queue_ended`, `queue_remove`, `queue_clear`, `queue_repeat`. They pass along and add nothing. Signing out empties the queue.
- **Since Dec 25, 2026** the player's keys, what comes of them and what the bar says are the engine's (`engine/src/player.rs`, `playing.rs`, `bar.rs`), and the page only shows it: `player_press` and `player_...` in the place of `queue_next`, `queue_previous`, `queue_repeat` and all of `engine_...`. How a version of ATLAS is joined to it is in `docs/PLAYER.md`.
- **The page** (`app/ui/app.js`) shows the queue in the left column and plays the current song in a hidden player. The player bar is the app's own: cover, title, keys, a slider for the place in the song, volume. It floats, rounded and shadowed, as the design system says the player does. The Mac's stock player controls are gone. The record of what happened is kept, folded shut.
- **In the library,** pressing a song on an album lines the whole album up and starts there. A song found by a search plays alone. Each song's row has `+ NEXT` and `+ QUEUE`, and an album has `[ PLAY ]`, `[ PLAY NEXT ]` and `[ ADD TO QUEUE ]`.
- **Not built:** shuffle, moving songs within the queue, keyboard and media keys, keeping the queue when the app closes, and queue sync through Navidrome.
- **Plays are reported to Navidrome since Dec 12.** It was held back at first, because every song played while testing then counts as a listen. Joey was asked and said yes. How it works is under "Reporting plays" below.
- **Quick presses, Dec 12.** Joey ran the first version: "Spamming buttons breaks and causes freezing". Which buttons and what broke is not known. Each change of song put the song in the player, and each one put there was asked of Navidrome, also the ones passed over at once: many quick presses were many songs fetched at the same time. Now a song asked for by itself starts at once, and when another follows within 0.3 s the sound stops and only the song landed on is put in the player, 0.3 s after the last press (`playSong` in `app/ui/app.js`). Not yet run on the Mac. If it still freezes, the next thing to look at is what the Rust side does with a song request the web view has given up on.
- **The bar's song, artist and album go to them** (Joey asked, Dec 12). The title and the album go to the album in the library, the artist to the artist. They use the ids Navidrome gives with each song.

**Reporting plays (Dec 12).**

- **Two calls, both Navidrome's `scrobble`.** When a song is put in the player: `submission=false`, which Navidrome shows as "playing now". Once enough has been heard: `submission=true` with the time the song started, which counts one play in Navidrome and goes on to ListenBrainz.
- **Enough is half the song or four minutes, whichever comes first.** When the length is not known, four minutes. The page counts the seconds really heard: a jump forward is not listening.
- **Once for each play, kept by the Rust side** (`engine/src/listens.rs`). Each start of a song is a play with a number. The page says every ten seconds heard, at the song's end, and when another song takes its place, how much of that play was heard. The first time that is enough, Navidrome is told. What is said about a play that is over counts for nothing. A listen Navidrome could not be told of is tried again at the next word, while the song is still the current play.
- **Read from Navidrome 0.65.0's source on Dec 12** (`server/subsonic/media_annotation.go`, `core/scrobbler/play_tracker.go`, `utils/req/req.go`): "playing now" counts nothing. Each `submission=true` counts one play, with no check for the same listen sent twice. The time is in milliseconds since 1970. This settles "Counting plays (to check)" in section 7 for the `scrobble` call.
- **`reportPlayback` is not sent.** In 0.65.0 it counts a play by itself when it is told a song stopped past half or four minutes. Sent together with the calls above, every song would count twice. When the app sends it later, so that Atlas's Lyrics page can follow the song, it must go with `ignoreScrobble=true`, or the `scrobble` call must go.
- **A play is lost** when Navidrome can't be reached from the moment a song has been heard enough until it ends, and when the app is closed before that moment. Nothing is kept to send later.
- **There is no switch to turn reporting off.** Test plays count.
- **The app's commands** are `playing` and `heard`. Signing out forgets the play.
- **Not known until it runs on the Mac:** that the play count goes up by one, and that the listen reaches ListenBrainz and Atlas's History.
- **A song that fails does not skip to the next.** The bar says why in red. A run of failures would otherwise race through the queue.
- **Not known until it runs on the Mac:** whether the next song starts by itself when one ends (the web view may want a press), how the bar looks, and how the sliders feel.

**The plain look, tidied (step 7).**

- **The layout once signed in:** a line along the top that stays while the page scrolls (the name, `[ BACK ] [ ALBUMS ] [ ARTISTS ]`, the search box, who is signed in, `[ SIGN OUT ]`), the library under it, the queue in a column at the right that stays put, and the player bar floating along the bottom. The boxes from the first steps are gone. Under 900 px of width the queue goes under the library.
- **The player bar is in three parts.** The song at the left, the three keys and the slider in the middle, repeat and volume at the right. The two outer parts are always equally wide, so the keys sit in the middle of the window. The middle part is twice as wide as an outer one, so the slider grows and shrinks with the window (Joey asked for both, Dec 12).
- **Keys (Joey asked, Dec 12),** the ones most players share: Space plays or pauses. Command or Ctrl with Right or Left is the next or previous song, with Up or Down louder or quieter. Shift with Right or Left moves 5 seconds. Command or Ctrl with F, or `/`, goes to the search box, and Esc leaves it. Command or Ctrl with `[`, or Alt with Left, goes back. None fires while text is being typed, except the two for search. They are listed in the app under `KEYS`.
- **The keyboard's own media keys and the system's controls** go through the web view's Media Session: the page says what is playing (title, artist, album, cover) and takes play, pause, next, previous and a jump. On the Mac that is Now Playing, on Windows the media controls. **This works only while the web view plays the sound.** With the engine of Phase 2 the system has to be told another way.
- **The song that is playing is marked** wherever the library lists it: its number in the signal colour, as the design system has it. The small `+ NEXT` and `+ QUEUE` keys show only on the row the pointer or the keyboard is on.
- **Who is signed in** is a short name in the top line. The full sentence, with Navidrome's version, is in small print under the queue.
- **A second reader went through the page scripts before the first run** (Dec 12), since nothing on the NAS can run them. It found nothing that would stop the page loading, and ten things that would go wrong in use. All are fixed. The ones that mattered: a pause pressed before a song had started was undone when the song arrived; after a failed song the Play key read `PAUSE`; the failure message in the bar was cut short; the right column could reach under the player bar; Back could show an empty library after a place that had not loaded; a song skipped past its half was not counted as a listen, and playing the last song again was not a play of its own.
- **What is heard is counted against the clock on the wall.** Each time the song moves, the page adds how far it moved, and never more than the time that passed. So a jump forward counts for nothing, and a hidden window, where the web view looks less often, still counts in full.
- **First run on the Mac, Dec 12: three faults.** Joey: "\"Back\" stutters the app for about 2 seconds." "App is stuttering when tabbing in and out. The audio has just stopped completely when tabbed out. I have a youtube video playing as well, and it takes about 2 seconds to restart playing after I come back in". And a screenshot: `Oblivion` (Tame Impala, Deadbeat, FLAC 24/96) "did not play: this kind of file or address is not supported". He did not say which of the eight things in the list worked, and pasted no record.
  - **Second run, with the record (Dec 12).** Joey: "Loading albums page cause stuttering in music, then completely stops the music. can't load more albums under \"MORE\" Tab." "Page is unresponsive and does not want to load. I can't adjust volume or manipulate buttons. Audio cuts out more and more."
  - **The cause: covers that move.** 68 albums have an animated `cover.webp` (Apple Music's, saved by Atlas's beets hook) and one has an animated `cover.gif`. 1.5 to 79 MB each, 16 MB in the middle, 1,048 MB in all. **Navidrome 0.65.0 hands a moving cover over whole, whatever `size` is asked for.** Seen in Joey's Terminal lines: a dozen answers of 10 to 19 MB to `/cover/…/400` for one grid of sixty, each the size of a `cover.webp` in the library to the byte. `docs/PLAN.md` said "Navidrome only serves still art". That was wrong, and is put right there.
  - **What it did to the page.** A dozen moving pictures of up to 2048 px at once: the record says `STOOD STILL` for 0.8 to 6.5 s, again and again, for as long as the album grid was on show, and "on screen 3879 ms after" for the grid itself. The page asks for a song 64 KB at a time, so a page that stands still gets no more of the song: the sound broke up, then stopped. Each visit to the grid fetched some 200 MB again, since a cover over 4 MB is not kept. One cover (79 MB) is over the 32 MB limit and failed.
  - **Fixed in Rust: `engine/src/still.rs`.** The client reads a cover as it arrives. When it turns out to move, it waits for the first picture only, hands that on as a file of its own, and hangs up. Nothing is decoded: a moving WebP holds each picture as a whole WebP picture in a frame, and a moving GIF holds its first picture ahead of the rest. A moving cover whose first picture can't be had is refused, never handed over whole.
  - **Checked against the library** (mounted read-only, Dec 12): all 68 WebP files and the GIF come out as one still picture that opens (Pillow) at the cover's own size, 7 to 161 KB. 5.0 MB read in place of 1,048 MB. The 296 `cover.jpg` and 31 `cover.png` are left as they are.
  - **What it does not do.** Scale the picture: it keeps the file's size, 360 to 2048 px. Carry a colour profile over. Pick the best picture: the first is where the movement starts, and for Weezer (1994) that is the blue with no band on it. Atlas has a 720 px still for every album, which would be the better source.
  - **Not known until it runs:** whether moving covers were all of it. `[ MORE ]` was most likely pressed while the page stood still (the record now has a line per press). The sound stopping in the background is probably the same cause.
  - **`backgroundThrottling: disabled`** (`app/tauri.conf.json`, the first answer to this, before the record): a guess that the record does not bear out. Kept, since a player must go on in the background. Not proven to matter.
  - **Quick presses:** the record shows twenty songs skipped through, each loaded and started, and no freeze.
  - **`Oblivion` (24/96): the file is sound.** The file was looked at on the NAS, read-only, Dec 12. It decodes from its first sample to its last with nothing wrong (`audio-probe verify`, 268.97 s). Its layout is the same as the other eleven songs of the album: FLAC 24/96, two channels, blocks of 4,608 samples, a 63 KB picture, sound from byte 263,373. So the file is not the cause. What the message meant: by the HTML standard a player says "not supported" (error 4) whenever the first fetch of a song fails, whatever the reason, and "the network failed" (error 2) only once a song has started to load. The failure was in the first run of step 7, when the album grid had stopped the page and every piece of a song was fetched as it was asked for. Most likely the first fetch failed. That can't be proven now: the record of that run did not hold what the Rust side answered. Checked and ruled out before that: that the first 256 KB of the file hold no sound (true of 3,226 of the library's 4,267 FLAC files, which play). **Fixed since:** a song is fetched ahead and a failed fetch is tried again, so a first fetch no longer fails at once. And when a player fails, the app asks for the song's start itself (`Desk::look_at_song`, the `song_look` command) and the bar says which it is: the song could not be fetched, with the reason, or it is here and the player would not play it. That look takes four bytes. The one before it (`look`) fetched the whole song again to describe it. Joey played it after that change, Dec 12: "everything works".
  - **The record** is kept from song to song (400 lines), and says when the page is hidden or shown, when another app is in front, when the page stood still for more than 0.7 s, how long Back, More and each place in the library took, and, when a song fails, what the Rust side answers for the same song. It is what found this.
- **A song is fetched ahead of the player and kept, added Dec 12.** Joey: "On network connectivity issues, the app drops the song instantly and doesn't do any caching of the song file". His record the same day, of a 24/192 song: 2.9 s to start, then `STOPPED TO WAIT at 0:00` for 7 s.
  - **The cause.** The player asks for a song about 64 KB at a time. Each piece was one call to Navidrome, made when it was asked for, and nothing was kept. The first piece asked for after the line dropped failed, and a player gives a song up on one failed piece. At 24/192 the player needs about a dozen such calls a second.
  - **The fix is on the Rust side.** `engine/src/ahead.rs` is a song's file as far as it has arrived: the bytes at their places, which stretches are here, and what to fetch next. `Desk::answer_ahead` in `engine/src/media.rs` does the fetching and answers the player from it. The app calls it in place of `Desk::answer`.
  - **How it goes.** The first one to ask for a song starts a fetch of the whole file: the first 256 KB, then 1 MB at a time, from where the player is. A jump to a place that is not here is fetched next, and what was skipped after it. No byte is fetched twice.
  - **A line that drops.** A failed try is tried again after 1 s, then 2, 4 and 8 s, and every 8 s from then on, for as long as the song is the one asked for last. Only "can't be reached" and an HTTP 5xx count as passing. "No such song" and the like fail at once, as before. A player that asks for a piece that is not here is kept waiting up to 30 s, and then told 504 with a sentence.
  - **What is kept.** Up to 512 MB of songs, in memory, the one asked for longest ago going first. A song bigger than that, or of a length Navidrome does not say, is not kept: it is answered piece by piece as before. Songs are kept under the server, the user and the id, and all are put away on signing out. Nothing goes to disk.
  - **One at a time.** Only the song asked for last is fetched ahead. Another song's fetch stops after the part that is on its way, and goes on from there if that song is asked for again.
  - **Then the next song in the queue** (added after Joey chose "After my Mac run", and the run came back). `Queue::after` names the song that plays when the current one ends: the next in line, or the first after the last when all repeat. Nothing when one song repeats or the sound would stop. The app tells the desk after every change to the queue (`lined_up` in `app/src/main.rs`, `Desk::then`). The desk fetches that song once the one asked for last needs no more fetching. Only one song is ever "the next": naming another stops the first where it is. A next song that does not fit in the room beside the one playing is not fetched: it costs one call to learn its size. A next song that fails is left alone until the player asks for it.
  - **A file that changes on the server part way** fails with a sentence. Parts of two files are never put together.
  - **Covers.** A part that the player is waiting for counts as sound at the gate, so covers go one at a time behind it. A part fetched with nobody waiting does not.
  - **The record** in the Terminal has a line for each part fetched ahead, each failed try, and `all of it is here`. Pieces answered from memory leave no line.
  - **First run on the Mac, Dec 12** (Joey pasted the record, no words). Albums: 71 ms to answer, on screen 33 ms after, no `STOOD STILL` anywhere, so the moving covers were the stutter. A 24/44.1 song played from 0:00 past 2:30 while Navidrome could not be reached. No failure in the record. One oddity: a jump made while the line was down never said "jumped", and the next start of the same song said "jumped to 1:23" where 0:00 was asked for. It reads as the Mac's player finishing the old jump late. It came right on the next press. Not in the record: `Command+R`, a 24/192 song, a drop of more than 30 s, the Terminal lines.
  - **The window no longer scrolls, Dec 12** (Joey: "the entire UI bounces back up, which the media player itself shouldn't. The only thing that should is the album view"). The page was what scrolled, so pulling it past its end moved everything, the fixed player bar too. Now `.hello.is-in` fills the window and hides what overflows, `html` has `overscroll-behavior: none`, and the library is its own scrolling box (`app/ui/app.css`). A box named `rest` is around the library and the queue: in a wide window it is `display: contents`, at the narrowest (900 px) it is the one box that scrolls, with the queue under the library. `scroller()` in `app/ui/library.js` says which box scrolls, and Back, refresh and "go to the top" use it. The keys that scroll a page are passed to that box. Bracket buttons got `white-space: nowrap` and `flex: none`, after `[ REPEAT OFF ]` broke onto two lines in a small window. Not run on the Mac yet.
  - **Second run on the Mac, Dec 12.** Joey answered the five things he was given: the next song came by itself ("all good on this end"), the sound went on across a song's end with Wi-Fi off ("song loads"), 24/192 "plays fine", `Command+R` says "nothing new", a long drop and Play "yeah it works". No record was pasted, so the late jump of the first run is not explained.
  - **`NO CONNECTION` in the top line, added Dec 12** (Joey: "add a \"No Connection\" to the top to detail the connection drop"). The Navidrome client keeps track (`Server::line` in `engine/src/subsonic.rs`): every call it makes says how the line stands. A call that Navidrome answered, even with a refusal, shows it is up. One that could not reach it, a part of a song cut off on the way, and an HTTP 500 or higher from what stands in front of it show it is down. The page asks every 2 s (`line` command, `browse::line`). The Rust side answers from what it knows, and asks Navidrome itself, with a ping that gives up after 4 s, only when that is older than 10 s while up or 3 s while down. One check at a time. The page shows the words in red beside the name with how long ("for 0:42"), why in small print under the queue, and two lines in the record. Up to about 12 s to show when nothing is being fetched, about 5 s to go. Tests: 5 in `engine/tests/line.rs`. 14 breakages: all caught. Not run on the Mac yet.
  - **Songs on disk, added Dec 12** (Joey: "we can do songs on disk next"). `engine/src/kept.rs` is the folder: one file a song, a first line (`atlas-song 1 <length> <kind>`) and then the song byte for byte. A file is written under another name (`.part`) and renamed when whole. A file whose length is not what its first line says is deleted when the folder is read. Names are an md5 of the server, the user and the song's id. The folder has room of its own (`SONGS_ON_DISK`, 4 GB): the song asked for longest ago goes first, and that order is kept in the files' dates so it outlives the app. Only `*.song` and `*.part` are ever touched.
  - **How the desk uses it** (`Desk::keep_on_disk`, called from the app's `setup` with the cache folder). When a song is all here it is copied out, written with nothing held, adopted, and taken out of the memory. A part of a song that is on disk and not on the shelf is read from its file. The first time such a song is asked for after the app is opened, a thread asks Navidrome for byte 0 to learn the file's length now: another length, or "no such song", deletes the kept one. No answer leaves it. A kept file that can't be read is deleted and the song is fetched. A song on disk counts as "all here" for the next-song rule, and a next song that is on disk is not fetched. Signing out deletes them all. A folder that can't be used changes nothing: the song stays in memory, and the record says why.
  - **Tests for songs on disk:** 7 in `engine/tests/kept.rs` (the folder alone) and 7 in `engine/tests/kept_songs.rs` (the desk with a folder: a song plays after the app is "opened again" with no line, a changed or removed file on the server deletes the kept one, room, signing out, a damaged file, a folder that can't be used). 35 breakages: 33 caught at once. One was an argument that did nothing, now gone. One showed a gap, now tested: a song being written at the moment of signing out is not kept. The tests also caught two slips of mine on the way: the order of "asked for longest ago" was not saved within one run of the app, and an older test passed only by lucky timing.
  - **What it does not do yet.** Fetch more than one song past the one playing. Let the library be browsed with no connection: lists come from Navidrome each time and the queue is forgotten on closing, so a freshly opened app with no connection has kept songs and no way to reach them. Notice a file that was changed on the server to one of the very same length. Go on by itself after the 30 s are up: the page shows the failure and Play must be pressed. Notice a file that changed on the server after the song was kept: the kept one plays until the app is closed.
  - **Not known until it runs on the Mac:** how the Mac's player takes a piece that is long in coming, and whether 24/192 now starts without standing still.
  - **Tests:** 6 in `engine/tests/ahead.rs`, 14 in `engine/tests/kept_songs.rs` against a pretend Navidrome whose line can drop, 1 for `Queue::after` in `engine/tests/queue.rs`. 11 breakages of the next-song code: all caught. 37 breakages of the new code: 35 caught. One of the two left was a line that did nothing, now gone. The other is a slip in timing (a part counted as waited for just after the player was served) that the test for it catches about one run in three: that test found it in the code, and it is fixed.
- **Not known until it runs on the Mac:** all of it. Nothing on the NAS can draw a page. In doubt most: whether the Mac's media keys reach the app, whether Now Playing shows the cover (it is given by the app's own address), and how the top line holds at narrow widths.

**The steps.**

1. **An app that opens. Done Dec 11.** It ran on Joey's Mac: the window opened, and the page got its answer from the Rust side every time he asked (26 times). So Tauri builds there, the content security policy lets the page talk to Rust, and commands work. He did not say whether the fonts and layout looked as described.
2. **How covers and sound reach the page.** Written Dec 11. **Run on the Mac the same day: the sound works, the cover did not load.** What the record showed: the song was found in 0.13 s; the player said it was ready (3:10 long) at 0.71 s and played; a jump to 3:01 took 0.7 s and a jump to 1:35 took 0.5 s. So the two things that could not be known are settled: the Mac's web view lets a player load from the app's own address, with jumps, and the real Navidrome sends parts of a `format=raw` song. The cover failed 0.02 s after it was asked for. That is too quick for a call to Navidrome (the player's first calls took a few tenths of a second), so the app itself turned it down, or the web view did. **Not known which.** A page is not told why a picture fails, so the screen now asks the Rust side what it answers for the same address and records that (`look`, and `media::describe`). Ids are no longer held to letters, digits and `-_.~`: the id is taken out of the address (`%3A` back to `:`) and handed to Navidrome as a value, which cannot change the call. Joey also confirmed the fonts and the design of step 1 look right. How it works is below.
3. **Sign in to Navidrome, with the password in the keychain. Done Dec 11.** It ran on Joey's Mac. He found that a right password after many wrong ones was refused (Navidrome's own block, see "Sign-in" above). After the fix, his words: "everything works". He did not paste the record, so two things are still not known in his words: whether the cover of step 2 now loads, and which version his Navidrome is. The album grid of step 4 shows the first at a glance.
4. **Browse: artists, albums, an album's songs.** Written Dec 11. **Ran on the Mac the same day: it works, and on a slow line it was laggy.** Changed so that sound goes first. Run again: a song started at once, then stopped to wait 24 s in. Run a third time on Dec 12, with the Scarlett Solo as the output: "everything works fine". The stop in the second run is not explained. Which of the eight things in `docs/MAC-APP.md`, step 4, he tried is not known in his words.
5. **Search. Done Dec 12.** Tested on the NAS against the pretend Navidrome. Ran on Joey's Mac the same day: "all 4 requests come back clean".
6. **The queue and the player bar, with sound through the web view.** Written Dec 12. The queue's rules are tested on the NAS. Joey ran the first version: "Spamming buttons breaks and causes freezing". Changed since: quick presses load only the song landed on, plays are reported to Navidrome, and the bar's song, artist and album go to them. Not yet run again: `docs/MAC-APP.md`, step 6.
7. **The plain look, tidied.** Written Dec 12, with the player bar centred, keyboard shortcuts and media keys. What Phase 1 showed is written into `docs/PLAN.md`. Not yet run on the Mac: `docs/MAC-APP.md`, step 7.

### Phase 2, as planned (written Dec 12; steps 1 to 9 are built and have run on the Mac, steps 10 and 11 are built, 11 has run on the Mac, and 10 has but for its two Scarlett checks)

The Rust engine plays the sound in the app, in place of the web view's own player. Joey read the steps and said "go ahead step 1" (Dec 12). He has not been asked about each of the others. Each step is small, is tested on the NAS, gets a commit of its own, and ends in something to run on the Mac.

**What the code has today** (read Dec 12):

- **A player that plays a list from its start to its end** (`Player` in `engine/src/play.rs`). It sets the device's rate, plays songs of one rate back to back with nothing between, and gives the verdict `bit-perfect` or `NOT bit-perfect:` and why. It is what `audio-probe play` runs.
- **The device code** (`engine/src/output.rs`, through cpal 0.18.2): list the devices, open one at a rate, read the rate back. It has run on the Mac from the command line, on AirPods Max at 48 kHz only. It has never run inside the app, and a change of rate has never been tried on any device.
- **The song store** (`Desk` in `engine/src/media.rs`): a song fetched ahead, kept in memory, then on disk. It hands a song out in pieces of 1 MB at most, as answers for the page's player.
- **The page plays the sound** (`<audio id="player">` in `app/ui/index.html`, driven by `app/ui/app.js`). The page also counts the seconds heard, says when a song ended, and feeds the Mac's Now Playing panel.

**What the engine can't do yet, and a player needs:**

| Missing | Where | Step |
| --- | --- | --- |
| Read a song from the store. The store only answers a page's player | `media.rs` | 2, written Dec 12 |
| Stop a song part way, and start another | `play.rs`: the loop runs to the song's end | 3 |
| Pause and go on. Say where in the song it is | `play.rs`, `Feed` | 4 |
| Jump within a song | `decode.rs`: the decoder only reads forward | 5 |
| Take the next song from the queue by itself | `queue.rs` is asked by the page today | 6 |
| Count the seconds heard | The page does it today | 7 |
| Feed the Mac's Now Playing panel and take the media keys | The web view does it today, and only while it plays the sound | 8 |
| Six channels (10 songs) | Surround output is still pending | Retain the existing fallback |

**Rules for every step:**

- **The web player stays, as the way back.** A switch in the app says who plays: `WEB` or `ENGINE`. It starts on `WEB`. It moves to `ENGINE` by default only in step 12, after Joey has heard the engine and said so.
- **A song the engine can't play goes to the web player by itself, and the bar says why in a sentence.** That is: a kind it does not read, more channels than the device has, and a device that does not offer the file's rate (the AirPods Max at 44.1 kHz). The engine never changes a sample to make a song fit.
- **The device's rate is set by cpal first** (rung 1 of section 8), since that is built. Our own CoreAudio code (rung 2) comes only if a run shows cpal falls short. The record says three numbers each time: the rate the device was at, the rate it was asked for, and the rate it reports after.
- **It plays to the device with "Scarlett" in its name, or else to the Mac's default output,** as `audio-probe play` does. Picking a device in the app is step 10.
- **Every rule is in `engine/`,** tested there against the pretend Navidrome and the pretend device. `app/src/main.rs` passes along. The pages show and pass presses along.
- **Nothing from Phase 1 is lost:** songs fetched ahead and kept on disk, `NO CONNECTION`, plays told to Navidrome, the queue's rules, the keys.

**The steps.**

1. **What the Mac plays through. No sound.** The app asks the system for its output devices and shows them: each one's name, which is the default, the rate it runs at now, the rates it offers, and which one the engine would play to. This is the first time the device code runs inside the app.
   - *Tested on the NAS:* what the page is told, from a pretend list of devices. The Mac code is type-checked.
   - *On the Mac:* open the app, read the device lines, paste them. It tells us what the Mac plays through without anyone guessing, and whether the Scarlett's name has "Scarlett" in it.
   - **Written Dec 12. Ran on the Mac the same day:** the list came inside the app. Three devices, no Scarlett: `V423`, `Joey’s AirPods Max` (the default, 24 and 48 kHz only) and `MacBook Pro Speakers` (44.1, 48, 88.2 and 96 kHz). All ran at 48 kHz. Not said: whether the rates match Audio MIDI Setup, and whether a song still plays as it did. The table is in `docs/MAC-APP.md`, "Phase 2, step 1".
     - **The Mac's own speakers offer four of the library's five rates.** So the engine can be heard on nearly every song, and a change of rate tried, with the speakers as the Mac's default output and no Scarlett. The AirPods Max would leave all but the 48 kHz songs to the web player.
     - **What a page is told is worded in `engine/src/sound.rs`** (`sound::devices`): each device in a line, the choice in a sentence, and the same as lines for the record, each starting `sound out:`. The choice is `play::pick`'s, the rule `audio-probe play` uses.
     - **`Listed`, the description of a device, moved from `output.rs` to `play.rs`,** so that code which runs on the NAS can be handed one. `output::list` fills it in as before.
     - **The app's command is `sound_out`.** It calls `output::list` where waiting holds nothing up, and passes the answer along. It opens no device and changes no rate.
     - **The page** shows a box `SOUND OUT` in the right column, open, with `[ ASK AGAIN ]`, and writes the lines into the record. It asks once when someone is signed in.
     - **The rate "now"** is what the sound library gives as the device's own setting (`default_output_config`). Whether that is the rate Audio MIDI Setup shows is for the Mac run.
     - **Tests:** 11 in `engine/tests/sound.rs`, from made-up lists: a Scarlett beside another default, no Scarlett, no default, no device, a list that could not be had, a device whose rate or offers can't be read, one that offers nothing, two Scarletts.
     - **Deliberate breakages:** 28 of `sound.rs`, in a scratch copy. 27 were caught at once. One got through: the rate said for the default output could be another device's, because both devices in that test ran at 48,000 Hz. The test now has them at different rates, and all 28 are caught. The first try at this run proved nothing: its build output sat in a folder that can't run programs, so the unbroken code failed too. The run now stops when the unbroken code does not pass.
     - **What no test reaches:** `output::list` itself, and the page. The app is type-checked for the Mac and `tools/check-pages.py` finds no slip.
2. **The engine reads a song from the store.** A reader over `Desk` that a decoder can use: it reads forward and can jump, waits for a part that has not come, and reads a kept song from disk. It fetches nothing a second time, and it marks the song as the one asked for last, so fetching ahead goes on as now. Still no sound from the engine.
   - *Tested on the NAS:* the bytes are the file's bytes. A FLAC read this way decodes exact. A line that drops makes the reader wait, not fail. A song on disk is read with no line at all.
   - *On the Mac:* play a song as now (web player). The record gets one more line: what the engine read from the store, what the song is, and `decode exact`.
   - **Written Dec 12. Ran on the Mac the same day:** two 16/44.1 songs were read from the store and decoded exact, in 2.2 and 2.1 s of decoding for songs of 2:25 and 2:42. So a debug build decodes about 70 times faster than a song plays, which is enough to play from. Three songs passed over with Next got no line. Nothing failed. Not tried: a song on disk, 24/96 or 24/192, MP3 or AAC. Not said: what Joey heard. The table is in `docs/MAC-APP.md`, "Phase 2, step 2".
     - **The reader is `engine/src/reader.rs`** (`SongReader`, handed out by `Desk::reader`). It is a plain reader that can also jump. It asks the store for the song's bytes from one place on (`Desk::take`), and the store answers from what it has fetched ahead, in memory or on disk, exactly as it answers a page's player. So nothing is fetched twice, and the reader's asking counts as a player's: the song becomes the one asked for last, and fetching ahead goes on from where the reader is.
     - **A part that has not come is waited for.** A page's player is told "504" after 30 s and gives the song up. The reader asks again in place of that, for as long as the line is down. A song that can't be had (no such song, a file that changed on the server part way) fails with the store's own sentence.
     - **A reader is stopped from outside,** by a flag. Without it, a reader of a song nobody plays any more would wait for ever, and each asking would make that song the one asked for last again, which stops the fetching of the song that does play. The flag is looked at before each asking, so a reader that is waiting stops when that wait is over: 30 s at the most.
     - **A song that is not kept** (bigger than the room for songs, or of a length Navidrome does not say) is read a part at a time from Navidrome, as it is for a player. For such a song a line that drops is a failure, not a wait.
     - **What is seen on the Mac: `sound::read_check`.** The app's `engine_read` command has the engine read the song that was just put in the player and decode all of it, on a thread of its own, playing nothing. The bytes go through `source::counted`, as for `audio-probe verify`, so what follows a FLAC file's last block is kept from the decoder. The answer is one line for the record: how many bytes, what the song is, `Decode: exact` or what is wrong, and two times (all of it, and the wait for bytes). Only one reading runs at a time: asking for the next stops the one before, and so does signing out. The page writes no line for a song that has since been left.
     - **It was temporary, and went with step 3.** The engine reads the song to play it now. `read_check`, the `engine_read` command and the page's call are gone, with their six tests. What they checked is checked of the player in `engine/tests/deck.rs`.
     - **Changed in step 3: a waiting reader stops at once.** The flag is now also looked at ten times a second while the store keeps the reader waiting for a part (`STOP_LOOK` in `media.rs`), so a stop no longer waits out the 30 s.
     - **Found on the way: the app did not build Symphonia the way the engine does.** `engine/Cargo.toml` builds all seven Symphonia crates without overflow checks, because its sums are meant to wrap and a debug build turns each wrap into a crash. Cargo reads such settings only from the Cargo.toml of what is being built. So in the app, which is always run as a debug build on the Mac, they did nothing. Nothing had decoded in the app until now. `app/Cargo.toml` now has the same seven entries, and `tools/nas-check-app.sh` stops when the two lists differ (tried with one entry taken out: it stopped).
     - **Not known until it runs:** how fast a debug build decodes. The engine crate itself is built unoptimised in the app. The line's two times say it. If it is too slow to play from, the app's debug build gets the decoder optimised before step 3.
     - **Tests:** 18 in `engine/tests/reader.rs`, against a pretend Navidrome whose line can drop. The bytes are the file's, and each is asked of Navidrome once. A song a player has taken is read with the line down. A jump is read from exactly there, and fetched first. A line that drops makes the reader wait ten times as long as a player would, and the song then comes whole. A stopped reader gives up. A song on disk is read after the app is "opened again" with no line. A FLAC of more than a megabyte decodes exact through several parts. A tag after the audio, a file with no checksum, a damaged block, a file that is no FLAC, a song Navidrome does not have, and a stopped reading each get their own words.
     - **Deliberate breakages:** 34, of `reader.rs`, of `Desk::take` and of `read_check`, in a scratch copy. 32 were caught at once. One made the tests wait for ever, where it should fail them: a reader that never looks at its stop flag. The tests that wait for a reader now give up after ten seconds, and it is caught. The last is not caught and stays: the check that every byte arrived before a verdict is given (`if !bytes.complete`). No test reaches it, because a reading that fails is already caught one step earlier. `audio-probe verify` and `play` keep the same backup check.
     - **What no test reaches:** the app's `engine_read` command and the page's call. They are type-checked for the Mac, and `tools/check-pages.py` finds no slip.
3. **The first sound from the engine: one song, from its start.** With the switch on `ENGINE`, a song that is pressed is played by the engine: from the store, to the device, at the file's own rate. Pressing another song stops it and plays that one. The record says the three rates and the verdict. The web player is silent meanwhile.
   - *Not yet in this step:* pause, the time in the bar, a jump, the next song by itself, plays counted. The switch goes back to `WEB` with one press.
   - *Tested on the NAS:* against the pretend device. Every sample of a song arrives, in order. A song stopped part way closes the device and is not called a gap. A song the engine can't play is handed to the web player with the reason.
   - *On the Mac:* switch to `ENGINE`, play a song, say what was heard, paste the record. On the Scarlett with Audio MIDI Setup open, this is also the first look at a change of rate.
   - **Written Dec 12. Ran on the Mac the same day: the engine plays.** Joey: "Audio is playing". The bar read `FLAC 24/44.1 -> MacBook Pro Speakers 44100 Hz, bit-perfect`, so the device opened from the engine's thread and reports the file's rate. He found the bar dead meanwhile (the time at 0:00, a pause that starts the song again), which is how this step was built and is step 4. The media keys other than Space do not reach the app while the engine plays: step 8. Not said: how it sounded, and the record's lines. The steps and the run are in `docs/MAC-APP.md`, "Phase 2, step 3".
     - **The engine's player for the app is `engine/src/deck.rs`** (`Deck`). `Player` in `play.rs` plays a list from start to end and can't be told anything meanwhile, so it stays what `audio-probe play` runs. `Deck` uses the same parts: `play::plan` decides what to ask the device for, `play::verdict` whether it is bit-perfect, `play::Feed` is the queue to the device.
     - **One thread plays.** It makes the device (anew for each song), decodes, and fills the queue. The device never leaves that thread.
     - **`Deck::play` waits for an answer,** `{then, play, said}`: `engine` when the device is open and the song is going, `web` with the reason when the engine does not play this song, `nothing` when another song was asked for meanwhile. Plays are numbered, so a page can tell an old answer from a new one.
     - **What goes to the web view's player:** a kind of file the decoder does not read, a file with no audio in it, a rate the device does not offer, more channels than the device has, a device that can't be found or opened, and a song whose bytes can't be had. The engine never converts to make a song fit. The device is not asked for until the song has given its first samples, so a song the engine won't play never changes the device's rate.
     - **A song is stopped in one way,** by a stop or by a newer song: its flag is set, which its reader looks at, and the queue to the device is cut. The playing thread finds out at whichever it is at, and the flag is what tells a stop from something going wrong. A song whose flag is set before the device is asked for never opens it. `Feed::cut` is new: it throws away what is queued, so the device gets silence from its next asking on, and it tells whoever is filling the queue. Before, the only way to end early was `Feed::fail`, which lets two seconds of queued sound play out.
     - **The record's three rates.** `Output::rate_now` is new: the rate the device runs at before it is opened. The line is `engine: the device was at 48000 Hz before, was asked for 44100 Hz, and reports 44100 Hz now.` Before it comes the readout `FLAC 16/44.1 -> device 44100 Hz, bit-perfect`, which is also the answer's sentence and is shown on the bar. At the song's end: `engine: played to its end.` and whether the device was ever left waiting (a gap), fell behind, or stopped asking.
     - **What a page is told** (`Deck::told`): how the newest play stands (`opening`, `playing`, `ended`, `stopped`, `declined`, `failed`), and the record's lines after a number the page gives. The page asks twice a second. That was chosen over the engine sending news to the page, because asking is a plain command, and commands are what `tools/check-pages.py` can check.
     - **The app** (`app/src/main.rs`): `engine_play` hands the deck a reader from the store (`Desk::reader`) and waits where waiting holds nothing up, `engine_stop`, `engine_state`. The deck is made when the app starts and opens no device until a song is played through it. Signing out stops it. The device is the first with "Scarlett" in its name, or else the system's default.
     - **The page** (`app/ui/app.js`, "The engine"): the switch in the box `SOUND OUT`, starting on the web view. With it on the engine, `loadSong` empties the web view's player and asks the engine. On `web` it puts the song in the web view's player after all. When the engine says a song ended, the page asks the queue what comes next (`queue_ended`), as it does when the web view's player ends: so the next song starts, after a short silence. The Play key stops an engine song and starts it again from its start. The page counts no listening while the engine plays, so no play is counted.
     - **Not done here, and known:** no pause, no time, no jump, no volume (the engine plays at full level), no plays counted. Each song opens the device anew, which costs the 0.3 s the device code waits after opening and the 0.4 s it waits before closing. The device is left at the last song's rate.
     - **Tests:** 28 in `engine/tests/deck.rs`, against a pretend device that hands back every sample it was given. A song arrives sample for sample, also a long one, a 24/96 one after a 16/44.1 one (each asks for its own rate), and a mono one on both outputs. The record's lines are compared whole. A stop part way and a stop while the end plays out: the device hears nothing more, in under two seconds. A newer song takes the place of the one playing. Songs passed over before they opened are answered `nothing` and open no device: while they waited for bytes, while they waited their turn, while their start was being read, and while the device was being opened. No device is left open after an end, a stop or a failure. Each kind of song that goes to the web view, with its sentence. A device that reports another rate plays and is not called bit-perfect. A device that goes away, in the middle of a song and while its end plays out. A damaged song. A tag after the audio. A gap, made by a song whose bytes halt half way. The oldest lines go after 200. A song from the store through the pretend Navidrome: whole, fetched once, played again with the line down. A song whose line drops is waited for, and a stop then takes under two seconds though the store would wait five.
     - **A fault in the tests' pretend device, found on the way:** it looked twice at whether the song's end had been called, and an end called between the two looks made it leave with the song still queued. The test then waited for ever. It looks once now. And the deck's tests now end as a failure after a minute, so a player that waits for ever fails them.
     - **A second reading of the change, by a fresh reader (Dec 12),** since nothing on the NAS runs the page. It found five slips, all put right: a page loaded again left the engine playing, with nothing on the page to stop it (the page now stops the engine when it starts); a song paused in the web view went on in the web view after the switch (it is taken out of the web view's player); the switch pressed in the moment after a quick Next started the song twice; an answer of the engine's could be acted on after the sound was stopped; and a song stopped while its start was being read still opened the device (it has a test now). Left as it is: a press of Play in the last half second of an engine song stops it, and the next song then does not start by itself.
     - **Deliberate breakages:** 49, of `deck.rs`, of the new parts of `Feed` and of the store's wait, in a scratch copy. 40 were caught at once. One made the tests wait for ever (an older song whose flag is never set): the one-minute limit catches it now. Of the other 8: two got a test each and are caught (a stop while the device is being opened, a device left open). Three showed a check that was made twice, so that breaking one of the two changed nothing: each is made once now, and breaking it is caught. One is caught since that change. Two stay uncaught. The first is the backup check that every byte arrived before a song is called ended (`if !tally.bytes().complete`): as in step 2, no test reaches it, because a reading that fails is caught one step earlier. The second is giving up on a device that takes nothing at a song's end: it waits ten seconds, and a test of ten seconds was not written, because pause (step 4) changes that part. (Step 4 made that time settable and tests it.) Five more breakages on the lines changed after that: four caught. The fifth passes by a queue that says the device has gone: the same is then said at the song's end, later, so no test tells the two apart.
     - **What no test reaches:** the real device (`output.rs`), the app's three commands, and the page. They are type-checked for the Mac, and `tools/check-pages.py` finds no slip. So whether any sound comes out is not known.
4. **Pause, go on, and the time.** Play and Pause work on the engine. The bar's time and slider follow it: the engine says where it is, from the count of samples the device has taken. Space and the bar's keys go to the engine.
   - *Tested on the NAS:* a pause loses and repeats no sample and counts as no gap. The place said is the place of the sample going out.
   - *On the Mac:* pause and go on a few times. Watch the time against the song.
   - **Written Dec 12. Ran on the Mac the same day:** "all good on step 4." Nothing more was said, so whether a pause clicks was not named. The steps are in `docs/MAC-APP.md`, "Phase 2, step 4".
     - **A pause holds the queue to the device** (`Feed::hold`, `Feed::go_on` in `play.rs`). The device stays open and goes on asking. While the queue is held it is given silence, and nothing is counted: not a gap, and no sample leaves the queue. So the music goes on from the very next sample. The sound is cut between two samples with no fade, since a fade would change samples. Whether that clicks is for the Mac to say.
     - **A pause is not a stuck device.** The decoder waits to put more in the queue for as long as the pause lasts, and so does the wait for a song's end to play out. Without a pause, a device that takes nothing is given up after ten seconds, as before. `Deck::gives_up_after` sets that time, so the tests need not wait ten seconds: this is the part step 3 left untested.
     - **`Deck::pause` and `Deck::go_on`.** A song that is paused while it is still being opened starts paused. A new song always starts unpaused. A paused song is stopped like any other.
     - **The place in the song** is the count of samples the device has taken, over the samples in a second (`at` in `Deck::told`, in seconds, with `length` from the file's own count of frames). It stands still in a pause, stays where it was after a stop, and is the song's length after its end. It can be ahead of the sound by the device's own buffer.
     - **The app:** `engine_pause`, `engine_go_on`. **The page:** the Play key pauses the engine's song or goes on with it, and starts it again only when it is over. The time and the slider are drawn from what the engine says, asked four times a second. The slider stays unmovable until step 5. Previous is told the engine's time. An answer about how the engine stands that was asked for before a press of Play is not followed, so the key does not flick back.
     - **Tests:** 7 more in `engine/tests/deck.rs`, 35 in all. The pretend device stops asking at an exact sample, the song is paused there, and the device then asks all through the pause: it is handed nothing, the place stands still at that sample, and after going on every sample of the song has arrived once, with no gap counted. A song paused while its device was being opened starts paused and is not heard until it goes on. A pause four times as long as the time a stuck device is given, with the queue full and at a song's end: nothing fails. A device that asks for nothing, with no pause: given up, at a song's end and in its middle. A paused song stops at once and keeps its place. A pause does not carry over to the next song. The place and length of one song are not said of the next.
     - **Deliberate breakages:** 27, of the pause in `Feed`, of `Deck::pause` and `go_on`, of the place and length, and of the time a stuck device is given, in a scratch copy. All 27 were caught. Two lines were taken out before the run because breaking them changed nothing: a new song clears a pause in one place, and two more places did the same.
     - **What no test reaches:** the real device in a pause, the two commands, and the page. Type-checked for the Mac, and `tools/check-pages.py` finds no slip.
5. **A jump within the song.** The slider and Shift with Left or Right move the engine. The decoder jumps to the sample asked for. A jump to a part that has not arrived makes the store fetch from there, as it does for the web player.
   - *Tested on the NAS:* after a jump, the samples are the file's samples from exactly that place on. The guards around Symphonia (section 8) still hold after a jump.
   - *On the Mac:* jump forward, back, near the end, and while the line is off.
   - **Written Dec 12. Ran on the Mac the same day, on the Scarlett: "jumps worked".** The steps are in `docs/MAC-APP.md`, "Phase 2, step 5".
     - **Until now the engine read a song front to back, once** (`source::counted`). A jump needs a source the decoder can move about in. That is `source::jumpable`, over any reader that can be read from any place: the store's reader can. It reads the song only where the decoder asks, so a song that is still arriving is fetched in the order it plays.
     - **What follows the audio is still kept from the decoder.** 158 files in the library have a tag or leftover bytes after their last block, and Symphonia then drops that block (section 8). Read front to back, the last 256 KB are held back until the end is known. The jumpable source does the same its own way: no byte of the file's last 256 KB is handed on until all of them are read and the true end of the audio is found in them.
     - **The source does not tell Symphonia its length.** Symphonia looks for tags at the end of any source that says how long it is, before it reads the start. For a song that is still arriving that would fetch the song's end first, for every song. A test holds the order of fetching.
     - **A song whose length Navidrome does not say** can't be read that way. It is read front to back as before, plays whole, and says no to a jump with a line in the record.
     - **`Decoder::seek` goes to an exact frame.** Symphonia lands on the block that holds the place. The decoder hands on that block from the place on, so the first sample out is the one asked for. `block_start` says where a block really starts, and the place in the song is counted from that, not from what was asked.
     - **Found by the tests: Symphonia's FLAC reader can lose a block after a move.** It keeps the pieces of blocks it has read, and clears them after a move only when its search for the block had to step forward. A move that lands on the very byte the search began at (the song's first block, or any move in a short file) leaves the old pieces in. Seen twice here: a jump in a short song after its end had been decoded lost the last block, and a jump to the start handed on a block of the old place first. So the file is opened anew for every jump, and the fresh reader, which has read nothing, is moved. This is one more row for section 8, and one more thing Symphonia's authors could be told.
     - **The guards hold after a jump:** a block is handed on only when it is whole, and blocks are asked where they start from the first one after the jump on. Damage found before a jump is kept. What a jump gives up is the file's checksum, which is of the whole song in order: after a jump it is not held against the song, and neither is the count of frames.
     - **The queue to the device is emptied when the jump is asked** (`Feed::flush`), not when the decoder gets there. From that moment the device is given silence and the queue takes nothing, until the playing thread has the first block of the new place and opens it again (`Feed::refill`). So nothing of the old place goes out after a jump, and nothing of an older jump when two follow each other. The silence is not a gap. A jump while a song's end plays out calls the end off.
     - **`Deck::jump`.** The place said is the new one at once. A place before the start is the start. A place past the end ends the song. A jump in a pause stays paused.
     - **A known limit: a jump into a part that has not arrived waits for it.** Symphonia finds the place by halving, and each look reads the song there, which the store fetches. With the line off that waits, and the playing thread waits with it: a second jump is not taken until the line is back. A stop, another song and a pause still work at once. To be looked at again if it bothers on the Mac.
     - **The app:** `engine_jump`. **The page:** the slider is live while the engine has a song, and letting go jumps. Shift with Left or Right and the system's own seek jump too. An answer about where the song is that was asked for before a jump is not drawn, so the slider does not flick back.
     - **Tests:** 13 more in `engine/tests/deck.rs` (48 in all), 5 of the source in `engine/tests/jumpable.rs`, and 2 of the queue in `play.rs`. A jump from a known sample goes on from exactly the sample asked for, and nothing of the two seconds that were queued is heard. Ten places in one song: its start, both sides of a block's edge, the middle of a block, the last block, the last frame. A WAV song. Back, in a pause. Two jumps in a row. Before the start, no number at all, past the end. While the end plays out. A song from the store with a tag after its audio: far in, back, and into its last second, each exact and with nothing called damage. Damage after a jump and damage before one are both said. A song of unknown length plays whole and says no. A reader whose every other read is interrupted loses nothing. A jump that waits for a part that has not come, with the line down: a newer jump is the one made when the line is back, and another song asked for meanwhile starts at once from its own start. The source by itself: a file comes through byte for byte however much is asked at a time, a tag after the audio does not, and places are counted from the end of the audio.
     - **Deliberate breakages:** 53, of the source, of `Decoder::seek`, of the queue's flush and of `Deck::jump`, in a scratch copy. 40 were caught at once. Of the other 13: ten got a test and are caught. Two showed lines that changed nothing, and those are gone. One stays uncaught: the decoder passes over a block that ends before the place asked for, in case Symphonia lands a block early. It never did in any test, so no test reaches that line. Three more breakages on the lines changed after that: all caught.
     - **What no test reaches:** the real device, the command, and the page's slider and keys. Type-checked for the Mac, and `tools/check-pages.py` finds no slip.
6. **Song after song, with no gap.** The engine takes the next song from the queue itself (`Queue::ended`, `Queue::after`) and opens it early from the store. Two songs of one rate meet with nothing between. Another rate: the device plays out, changes rate, and goes on. Next, Previous, a press in the queue, and repeat all work on the engine. The page is told when the song changes.
   - *Tested on the NAS:* the pretend device gets two songs back to back, with no silence and no sample lost. Repeat off, all and one. A change of rate in the middle of a queue.
   - **How it is built.**
     - **The queue:** `Queue::follows` names the song an end would play, without moving. It differs from `Queue::after` (what is fetched ahead): it names the same song again when one repeats. `Queue::followed` moves the queue as `ended` does, and tells the player to stay as it is. A test goes through every place in a queue of three and of one, with each way of repeating, and holds the two against `ended`.
     - **The deck:** `Deck::follow_with` takes a way to ask what follows. The playing thread asks when a song's last block is queued. A song whose plan for the device is the same (rate, channels, layout) is opened and decoded into the same `Feed`. The count of samples at which it starts is kept (`Feed::end_of_queue`), and what is told changes to the new song when the device has taken that many. It gets its play number then. Any other song is let go, and asked for again when the queue has played out: it is given back to the thread's loop as the next thing to play, on a device opened anew. Either way `told` carries `song` (the name the song was given, its id in the app) and `follows` (the play it came after by itself).
     - A jump in the song the device has lets go of the song queued behind, and what follows is asked for again at the new end. A stop, or another song asked for, lets go of it too.
     - Very short songs: with a song queued behind, the device is not kept waiting for a head start (`Feed::flow_now`).
     - Each song's gaps are counted from its own start in the queue.
     - **The app:** at start-up it tells the deck to ask the queue (`Lined::follows`) and to read the song from the store, as for a song that is pressed. New command `queue_follow`. `engine_play` names the play by the song's id.
     - **The page:** when the engine says it is on a later play that followed by itself, the page moves the queue on, shows the song, and starts its listen. If the queue's song is not the engine's (the queue was changed in the last moments), the queue's song is asked for. A followed song that the engine declines goes to the web player.
   - **Found by the tests while it was built:** two very short songs in a row hung (the device waited for a head start that could not come); after a jump the boundary was counted from all that was ever queued, not from what was in the queue.
   - **Broken on purpose:** 41 breakages of the new lines. 33 were caught at once. For 5 of the rest a test was added (the new song's length; a stop just as a song has played out; a followed song on a new device can be stopped; nothing of the old song is told while the device opens anew), and they are caught now. 1 was a spare line and is gone: a pause was cleared when a song followed on a new device. 2 are left uncaught. One: saying a song has ended for a moment though another follows. That shows for too short a time to test. Two: each song's gaps counted from its own start. A test for it was unsteady, because the pretend device empties the queue far faster than a real one, and was taken out.
   - **One failure not explained:** one run of all the tests, right after the breakage run, had one failing test. Its name was not kept. It did not come back in 6 more runs of all the tests and 25 of the deck's.
   - **Known limit:** a change to the queue in a song's last two seconds comes after the engine has taken the next song. The page puts it right, after up to a quarter of a second of the wrong song.
   - **Written Dec 12. Ran on the Mac the same day: "All of the requests pass!"** The steps are in `docs/MAC-APP.md`, "Phase 2, step 6".
   - *On the Mac:* an album that runs on from song to song (a live one). Then a 16/44.1 song followed by a 24/96 one.
7. **Plays are counted by the Rust side.** The seconds heard come from the samples the device took, so a jump still counts for nothing. `listens.rs` is told by the engine. The page stops counting while the engine plays.
   - *Tested on the NAS:* against the pretend Navidrome. Half the song or four minutes, once for each play.
   - *On the Mac:* play a song past its half and see the play count go up by one in Navidrome.
   - *Until this step,* songs played by the engine are not counted.
   - **How it is built.**
     - **The deck:** `Deck::tell_with` names who is told. The playing thread says `Played::Started {play, song, length}` when the device starts to get a song, and `Played::Heard {play, seconds}` each time five more seconds of it have gone out (`HEARD_EVERY`) and once more when the song is over: ended, stopped or broken off. The seconds are the samples the device took since the song's first one, so a jump and a pause add nothing. At a join in the same queue, the last word on the song before comes first, then the start of the next. A song the engine declines says nothing.
     - **`listens::follow`:** gives a sender for those words and runs a thread that makes the same two calls the page makes for the web player: `Listens::started` and `Listens::heard`. So the rule (half, or four minutes, once) is still in one place. The engine never waits for Navidrome. With nobody signed in nothing is told. Its lines for the record go through `Deck::say`.
     - **The app:** joins the two at start-up. **The page:** `leaveListen` says the last word on a web player song and then counts nothing while the engine plays. A song the engine declines is counted by the page again.
   - **Broken on purpose:** 25 breakages of the new lines. 21 were caught at once. The other 4 got tests (a third song in one queue; what is heard of a play that is over; a length that is not known; signing out ends the play) and are caught now.
   - **Known limit:** when a web player song is started while an engine song plays, the engine song's last word can arrive after the new song's start, and is dropped. That loses a listen only if the song crossed its half in the five seconds before.
   - **Written Dec 12. Ran on the Mac Dec 13: "Listen count goes up by one half way through".** The steps are in `docs/MAC-APP.md`, "Phase 2, step 7".
8. **The Mac's Now Playing panel and the media keys.** The system is told what plays by the Rust side, and its play, pause, next and previous reach the engine. **Not looked into yet:** which of Apple's interfaces, and whether a library does it. The step starts with reading, and says what it found before anything is built.
   - *Tested on the NAS:* what the system is told, and what each of its presses does. The Mac code is type-checked and no more.
   - **What the reading found (Dec 13). Nothing is built yet.**
     - **Today** the page tells the web view (`navigator.mediaSession` in `app/ui/app.js`), and the web view tells the Mac. That only works while the web view's own player makes the sound. With the engine playing, the web view is silent, so the Mac does not treat the app as the one playing. That is why only Space worked in step 3.
     - **Apple's interfaces** are two classes of the MediaPlayer framework: `MPNowPlayingInfoCenter` (what plays, how far, playing or paused) and `MPRemoteCommandCenter` (play, pause, next, previous, a jump). On the Mac the app says itself whether it plays, through `playbackState`. Windows has its own: the System Media Transport Controls.
     - **A library does both:** `souvlaki` 0.9.3, MIT licence, read from its source on the NAS. One interface for the Mac and for Windows. It takes a title, artist, album, length, a cover as an address, playing or paused with the place, and hands back presses: play, pause, toggle, next, previous, set the place. On the Mac it needs the app's own event loop, which Tauri has. On Windows it needs the window's handle. It uses the older `objc` crate, not the `objc2` the rest of the app has. Not checked: when it was last worked on, and who else uses it.
     - **The other way** is to write the Mac part by hand on `objc2-media-player` 0.3.2 (the bindings to Apple's framework, same family as what cpal already uses), and the Windows part later. More code that the NAS can only type-check.
     - **The cover:** the library loads it from an address the Mac can open by itself. The app's `media:` address is not one, and Navidrome's address would carry the sign-in, so it is never used. The cover would be written to a file in the app's cache folder and named by its path.
     - **Not known until it runs on the Mac:** whether the web view still claims Now Playing when it plays a song the engine declined, and the two then get in each other's way. Whether the keyboard's keys reach the app at once or only after it has played once.
     - **Agreed with Joey, Dec 13:** `souvlaki`, pinned to one exact version and used from one small file in the app, with the rules in the engine, which knows nothing of the library. Integration past what the library can do is allowed and comes later. Windows gets the song shown and the four presses, no more. Alcove's notch is part of the step's checks on the Mac.
     - **Then Joey asked what else there is. Read from each crate's source on the NAS, Dec 13:**
       - `playwire` 2.2.0 (MIT or Apache): the same three systems behind one interface, written on `objc2`, the family the app already has. No "like". Newer than souvlaki. Its author calls souvlaki unmaintained, which is out of date: souvlaki 0.9.3 is on Rust's 2024 edition.
       - `mediaplayer` 0.5.1 (MIT or Apache): the Mac only. The fullest: it has like, dislike and bookmark. It builds a piece of Swift, so the NAS could not type-check it.
       - `tauri-plugin-media` 0.1.2: a Tauri plugin, early, on the older `objc`.
       - `objc2-media-player` 0.3.2: Apple's whole framework with nothing on top. Everything can be done with it, by hand.
       - Not checked for any of them: how many apps use it, and how long since its last change.
     - **Joey chose `playwire`, Dec 13** ("Use playwire"). It sits on the same `objc2` family as the sound output, so the app has one way of talking to the Mac.
     - **Built Dec 13.**
       - **The rule, `engine/src/system.rs`:** `shown` makes what the controls show from what the queue and the deck say: the queue's words for the song, the engine's place and length (Navidrome's length until the song is open), paused or not, whether Next leads anywhere, whether the song can be jumped in. Only while the engine has the queue's current song. `Watch::look` gives that at every look, and a clear, once, when the engine has had no song for a second and a half (`GRACE`), so the panel does not flicker between two songs. `press` says what a press does: play, pause and a jump go straight to the deck while it has a song; Next and Previous always go to the page; with no song in the engine every press goes to the page, for the web player.
       - **The deck** now says `jumpable` in what it tells.
       - **The app:** one part of `app/src/main.rs` knows the library. It looks twice a second and tells the controls. It writes the cover to a file in the app's cache folder (`now-playing/`) and gives that file's address: Navidrome's address is never handed over. Presses for the page are sent as the event `system-press`.
       - **The page:** tells the web view that nothing plays while the engine has the song, and acts on `system-press`.
       - **Checks:** 7 new tests. 31 breakages of the rule, all caught.
       - **Not checked:** the Windows part of the app code (the window's handle) is not type-checked by anything on the NAS. No cover on Windows: its controls take no file.
     - **How it would be built (the plan before it was built):** the rule goes into the engine where the NAS tests it: from what the deck says and the queue's song, what the system is told, and for each press what is done. The app holds only the calls to the library. The page stops telling the web view while the engine plays.
   - *On the Mac:* the keyboard's media keys, the Now Playing panel, headphones taken off.
9. **The favourite (new, Dec 13).** Agreed with Joey in a round of questions:
   - A favourite is Navidrome's own star on the song, whatever each system calls it. One button sets it and takes it off.
   - It is needed on the Mac and on Windows, so it is built in the app first: a heart on the player bar for the song that plays. Hearts on album rows and a list of favourites come later. What the button is called and which sign it shows is decided in this step.
   - On the Mac Joey wants it in the Now Playing panel and in Alcove's notch (Alcove shows the app's cover, length and name today). Whether either shows a "like" button for another maker's app is not known: Apple has the command (`likeCommand`), but developers on Apple's forums say it stopped showing on the iPhone from iOS 16, and nothing was found for the Mac. So before any code for it, Joey runs a short test on his Mac. If no button shows, the Mac's button is dropped and a keyboard shortcut stands in, working while the app is in front.
   - On Windows the heart is in the app only.
   - **The test is written, Dec 13.** Started with `ATLAS_LIKE_TEST` set, the app switches on Apple's like, dislike and bookmark commands (`like_test` in `app/src/main.rs`, on `objc2-media-player`, the crate playwire is built on) and says in the Terminal window when one is pressed. Nothing is starred. Type-checked for the Mac on the NAS. Not run yet. The steps are in `docs/MAC-APP.md`, "The like test".
   - *Tested on the NAS:* the star and unstar calls against the pretend Navidrome, and the rule for the button.
   - **The test ran, Dec 13:** "no like button". Joey then tried Apple's own Music app: the free place in the panel is its shuffle button. So the panel has no favourite for any app, and the Mac's button is dropped. The test's code is out of the app again.
   - **Built Dec 13.**
     - **Navidrome:** `Server::star` and `Server::unstar`. A song's `starred` is read from every answer that carries songs.
     - **Songs** are told with `loved`, true or false (`browse.rs`), and the queue keeps it (`queue.rs`): true only when the page says true. `Queue::loved` gives the current song's id and standing. `Queue::set_loved` marks every place the song has in the queue.
     - **The rule, `engine/src/loved.rs`:** `toggle` stars the current song, or takes the star off when it has one, and only then changes the queue. When Navidrome can't be told, the queue stays as it was and the reason comes back. Navidrome is asked with the queue let go.
     - **The app:** the command `love`. **The page:** a `Love` button on the bar that reads `Loved` when the song has the star, and Command or Ctrl with L. A second press waits for the first.
     - **Checks:** 4 new tests and 3 older ones widened. 17 breakages, all caught.
     - **Known limit, which Joey hit at once (Dec 13: "Replaying the song resets the love and also nothing carries over"):** a list of songs on show keeps what it knew when it was fetched, so a song started again from such a list showed as not loved. **Fixed Dec 13:** when a song starts, Navidrome is asked whether it has the star (`loved::refresh`, command `love_check`, `checkLoved` in the page), and the queue's song is marked as it says. 2 more tests. **Ran Dec 13:** "It communicates to navidrome but the UI flickers when I re-play the song". So the real Navidrome takes the star. The flicker was the heart drawn empty from the page's old word and filled a moment later. (Joey after the next run, Dec 13: "Heart doesn't flicker.") **Fixed Dec 13:** the queue keeps what it learnt of each song while the app runs (`Queue::set_loved` records it, songs that come in are marked by it, signing out forgets it), and the page draws nothing again when Navidrome's answer changes nothing. 1 more test, 9 breakages, all caught. Not run yet.
     - **Open:** the word on the button.
   - **Shuffle, added Dec 13.** Joey: "Yes, add shuffle".
     - **The rule, `Queue::shuffle(on, seed)`:** on, the current song goes first and stays current, and the other songs are put in a new order after it. The order they were lined up in is kept, to go back to. Off, they go back to it, with the same song current. The player stays as it is either way. Each song in the queue has a number of its own, so two places of one song are told apart. The order comes from a small run of numbers (xorshift) that starts at `seed`: the app gives the clock, the tests give fixed seeds.
     - With shuffle on, a list that is played starts with the song pressed and shuffles the rest. Songs added while it is on are not mixed in, and have the same place in the straight order. Clearing the queue leaves shuffle on.
     - What a page is told of the queue now has `shuffle`.
     - **The system's controls** (`system.rs`): what is shown carries `shuffle` and `repeat`, and a press on either goes to the page, which changes the queue.
     - **The app:** the command `queue_shuffle`. **The page:** a `Shuffle off` / `Shuffle on` button.
     - **Checks:** 7 new tests. 32 breakages: 27 caught at once, 2 more after two tests were tightened, 1 spare line taken out. 2 are left uncaught, both in `clear`: emptying the songs' numbers and the straight order. Leaving them full changes nothing that can be seen, because numbers with no song are passed over.
     - **Ran on the Mac Dec 13:** "shuffle does work".
     - **"Shuffle is not being read in Alcove though"** (Joey, Dec 13). The cause found in playwire's source: on the Mac it takes the press but never sets the commands' current mode, so the Mac is not told whether shuffle or repeat is on. The app tells it now, by hand, when either changes (`mac_modes` in `app/src/main.rs`). This is the first piece of integration outside the library. Ran Dec 13: "Still nothing for Alcove." So Alcove does not read shuffle from what an app tells the Mac, and there is nothing more to tell it. The fix stays in.
   - **The bar's keys are icons, Dec 13.** Joey's first run of the bar with `Love` and `Shuffle` on it showed the keys lying over each other at the window's first size (1280 wide): "We are going to need some icons for this." The six keys use the design system's `ma-icon` now, with signs drawn in the page (`SIGNS` in `app/ui/app.js`): thin lines with square ends, 1.5 wide, in a square of 14. Play is the one filled key, as the PlayerBar component says. A key that is on has a line round it; `Loved` is a filled heart. Words are kept as each key's label and tooltip.
   - **Written Dec 13. Ran on the Mac the same day, with shuffle and the icon keys: "Looks good. Love button works, shuffle does work."** Joey asked then for a smart shuffle as the default, for later: it is in `docs/PLAN.md`'s feature list.
10. **The format readout, and which device.** The bar shows the engine's line the way the design system has it: `FLAC 24/96 → SCARLETT SOLO 96 KHZ` in the bit-perfect colour, or a full sentence when it is not. The device can be picked in the app. A device that goes away, or whose rate something else changes, is said, and the song goes on through the web player.
   - *Tested on the NAS:* each line the readout can show. A pretend device that goes away part way.
   - *On the Mac:* unplug the device while a song plays. Change the rate in Audio MIDI Setup while a song plays.
   - **Built Dec 13.**
     - **The readout:** `play::shown` gives, from the same facts as the record's line, what the bar shows: `FLAC 24/96 → Scarlett Solo 96 kHz` and that it is bit-perfect, or a sentence that says it is not and why. The deck tells it as `short` and `exact`. The page puts it in the design system's `ma-readout`, in capitals, with the cyan dot and `BIT-PERFECT`; when it is not, a sentence in the signal colour. Navidrome's own word on the file is left out of the bar meanwhile.
     - **Choosing a device:** `play::pick_chosen` plays to the chosen device when one of that exact name is connected, and otherwise to the usual one with a line that says so. `output::open_chosen` opens by it. `sound::devices` takes the choice, marks the chosen device and words the choice. The choice is kept as text made and read by `sound::keep` and `sound::kept`. **The app:** it holds the choice, reads it at start-up from `sound-out.json` in its settings folder, and has the command `sound_pick`. **The page:** a key beside each device, and one to go back.
     - **A device that goes away:** the deck tells a play that broke off because of the device (it went away, its rate was changed, it stopped taking samples) from one that broke off because of the song: `device_lost`. The page then has the web player play the song on from the place the engine got to. The next song goes to the engine again.
     - **Found while it was built:** no test had a song break off part way by itself. One was added.
     - **Checks:** 8 new tests and 5 older ones widened. 31 breakages: 30 caught at once, the last after one more check was added to a test.
     - **News that changed nothing, Dec 22, 2026.** Joey's record: the device said its rate was changed, though it still ran at 44100 Hz, and the song went to the web player at 0:00. The sound library stops the device on any such news without looking at the rate. Now `Feed::rate_told` tells news that changed nothing from a real change: the deck starts the device again and goes on with the sample that was next, at most three times in a minute (`Deck`, `AGAIN_AT_MOST`). A real change of rate, or a device that went away, is still taken for lost. Tested with a made-up device; not run on the Mac yet.
     - **Known limit:** the part of a song the web player plays after taking it over is not counted towards a listen.
   - **Written Dec 13. Not run on the Mac yet.** The steps are in `docs/MAC-APP.md`, "Phase 2, step 10".
11. **The volume.** Bit-perfect has no volume of its own. **To decide with Joey first:** the slider at full is untouched, and below full it is a marked digital volume that turns the readout to `NOT bit-perfect`. Or there is no slider while the engine plays, and the level is the device's knob and the Mac's own volume.
   - **Decided Dec 13, Joey:** "Slider, marked below full".
   - **Built Dec 13.**
     - **The rule:** `play::gain(percent)` turns the slider into a gain. 100 is full. Below it the gain is the cube of the share, which sounds even: half the slider is 18 dB down. `play::decibels` says how far down a place on the slider is.
     - **In the queue to the device** (`Feed::with_volume`): at full, every sample goes out as it came, by the same lines of code as before. Below full, each sample is multiplied down. A change of volume moves a little with each sample, over a few hundredths of a second, so there is no click.
     - **The deck** (`Deck::set_volume`) holds the volume for every song. Below full, what it tells for the bar is never bit-perfect, and the line says why: `Not bit-perfect: the volume here is at 50 percent (-18.1 dB).` The record gets a line when the volume leaves full while a song plays, when it comes back, and when a song starts below full. What it tells now has `volume` and `db` too.
     - **The app and the page:** the command `engine_volume`. The bar's slider and the volume keys set the engine's volume and the web player's together.
     - **Checks:** 6 new tests. 27 breakages: 25 caught at once, one more after a test was added. The last is not caught: on the way up the gain may pass the one asked for by less than a step for one sample, and is put right at the next. Nothing hears that.
     - **Known limits:** the volume is not kept when the app is closed: it starts at full. Below full nothing is added to hide the rounding (no dither), which matters most for 16-bit devices at low volume. The dB reading above the slider that Joey asked for Dec 12 is not shown yet: the number is told (`db`), the look is Phase 3.
   - **Ran on the Mac, Dec 13.** Joey: "all good on 11".
12. **The engine by default.** After Joey has heard it and said so. The switch starts on `ENGINE`. The web player stays for what the engine can't play. `docs/MAC-TEST.md` is run on the Scarlett before this step or at it, whichever comes first.
    - **Done Dec 13.** Joey: "ive heard the engine on scarlett, do Step 13 and Step 12." The page starts with the engine playing, each time the app is opened. The key in `SOUND OUT` now reads `Play through the web view`. Nothing in Rust changed. **Ran on the Mac, Dec 13:** "Step 12 is good by the way". **Not said by Joey:** whether `docs/MAC-TEST.md`, the command-line test, was run.
13. **Release types on artist pages** (album, EP, single, and the rest). First a check of what Navidrome passes on for these files: that has not been looked at. Then an artist's page is grouped by them.
    - **Looked at, Dec 13, from the NAS, reading only:**
      - **The files have the tags.** Of 400 first songs of albums, every one has `RELEASETYPE` (and `MUSICBRAINZ_ALBUMTYPE`): 293 album, 38 single, 30 EP, and beside the main type soundtrack, compilation, live, remix and mixtape/street.
      - **Navidrome is 0.65.0 and speaks OpenSubsonic** (its unsigned answer to `ping` says so). OpenSubsonic gives each album a list, `releaseTypes`, and a mark, `isCompilation`.
      - **Not looked at:** what the real Navidrome answers for a real artist. The NAS has no sign-in for it, and its folder is closed to this user. The first run on the Mac shows it.
    - **Built Dec 13.** `subsonic::Album` reads `releaseTypes` and `isCompilation`. `browse::kind` says which kind an album is shown under, and `browse::artist` tells the page the groups: Albums, EPs, Singles, Mixtapes, Live, Compilations, Soundtracks, Remixes, DJ mixes, Demos, Other releases, in that order, those with nothing left out. A type beside the main one wins: a live album is under Live. With no word on any album there are no groups and the page shows one list, as before. The page (`app/ui/library.js`) draws a label and a grid for each group.
    - **Checks:** 2 new tests. 18 breakages: 16 caught at once, 2 after the test was widened.
    - **Known limits:** in a group the albums are in the order Navidrome gives them. An album the artist only appears on is wherever its own type puts it.
    - **Ran on the Mac, Dec 13.** Joey: "Live versions are separate. Proper grouping, I want be to able to sort by year." So the real Navidrome passes the types on.
    - **Sorting, built Dec 13:** each group comes with its places three ways (`newest`, `oldest`, `name`; `by_year`, `by_name` in `browse.rs`). An album with no year is last both ways. The page has three keys, `Newest first`, `Oldest first`, `A to Z`; it starts on newest first and keeps the choice from artist to artist while the app runs. The group's heading is now `label`. 11 breakages: 10 caught at once, one after a test's names were changed. **Ran on the Mac, Dec 13:** "it works".

**Not in these steps:**

- **Windows.** The engine there needs exclusive mode through another library (section 8). Question 3 of section 11 is still open.
- **Six channels.** Ten surround songs are separate from the 59 lossy tracks. For the later decoder work see the Dec 21 note below.
- **Converting the rate for a device that does not offer the file's rate.** That is Audio Lab's kind of work (Phase 5). Until then such a song goes through the web player.
- **A queue between the decoder and the device with no lock in it** (section 8). The record of each run says the longest the device was kept waiting. It is built only if that number says so.

**Open for Joey:**

- What the Mac plays through day to day. Step 1 shows it.
- Which Scarlett Solo (section 11, question 2). Still owed, with the test.
- The volume (step 11).

---

## 7. What the client talks to

### The one rule that shapes everything

**Every call to Navidrome, Atlas and Doctor is made by the Rust side, never by JavaScript in the web view.** Three facts force it:

1. Atlas and Doctor send no CORS headers, so a page from another origin (the app's own pages are one) cannot read their answers.
2. A POST from the app's own pages would never get through. Before sending it, the browser asks the server whether another origin may, and neither server answers that question. Their same-site check also refuses an `Origin` that isn't theirs. A request with no `Origin` and no `Sec-Fetch-Site` header passes, which is what Rust's HTTP client sends. (Reasoned from the headers; not yet tried in a real Tauri window.)
3. The Navidrome password must stay out of the page. Rust holds it (from the keychain) and signs each call.

So the front end asks Rust for things (Tauri commands), and Rust talks to the servers. This was already the plan ("a Rust backend that talks to Navidrome, Atlas and slskd"); the review found it is also the only way that works.

### How pictures and sound reach the page (not settled)

**Built on Dec 11 for Navidrome's covers and songs: section 6, "How a cover and a song reach the page".** What follows is the question as the review left it.

The rule above is about API calls. Covers and audio are different: the page needs an address to put in an `<img>` or an audio element.

- **Navidrome's covers and streams.** A `getCoverArt` or `stream` address carries `u`, `t` and `s`, and that trio works for every other call too. Putting one in the page hands the page a working login. The likely answer is an address only the app understands, which Rust serves by fetching from Navidrome itself. Tauri has a way to register one. How it behaves with large audio files and seeking has not been read or tried. This matters from Phase 1, which plays through the web view.
- **Atlas's covers.** `/atlas/covers/…` and `/atlas/live/…` need no sign-in, and a page may show an image from another origin without CORS. So the page can load them by address. Reading an image's pixels (to pull colours out of a cover) does need CORS. Do that in Rust, or use the accent colour Atlas already gives (album row column 11).

Decide this at the start of Phase 1, with a small test in a real Tauri window on both systems.

### Navidrome (Subsonic and OpenSubsonic)

Base: `https://music.tail37e969.ts.net/rest/<method>`. Every call carries `u`, `t` (md5 of password plus salt), `s` (the salt, new each call), `v=1.16.1`, `c` (the client's name) and `f=json`. Doctor's `subsonic()` is the working example (section 5).

The client's name matters: Navidrome keeps a row per client in its Players list, and Atlas's Lyrics page shows that name ("Following Feishin, word by word"). Pick it once with the app's name and keep it. A made-up probe name leaves a stray row: the Phase 0 tool signs in as `audio-probe`, so its first run against the real Navidrome adds one. It can be deleted in Navidrome's Players list.

| Need | Call | Note |
| --- | --- | --- |
| Check the sign-in | `ping` | |
| What the server supports | `getOpenSubsonicExtensions` | Navidrome 0.65.0 lists `playbackReport` 1 and `songLyrics` 1 and 2 (checked Dec 9) |
| Browse | `getArtists`, `getArtist`, `getAlbum`, `getAlbumList2`, `getGenres`, `getSong` | |
| Search | `search3` | Navidrome searches sort names, so an artist's English name finds them |
| Still covers | `getCoverArt` | Animated covers come from Atlas, below |
| Play | `stream?id=…&format=raw` | `raw` means the file as it is, never transcoded |
| Tell Navidrome what is playing | `reportPlayback` | Below. This is what Atlas's Lyrics page follows |
| Count a play | `scrobble`, or `reportPlayback` alone | Not checked which. Below |
| Lyrics | `getLyricsBySongId?id=…&enhanced=true` | Word timing, backing vocals, second voices. Section 5 has the shape |
| Queue across devices | `savePlayQueue`, `getPlayQueue` | So Narjo can pick up where the desktop left off |
| Playlists | `getPlaylists`, `getPlaylist`, `createPlaylist`, `updatePlaylist`, `deletePlaylist` | |
| Stars and ratings | `star`, `unstar`, `setRating` | |
| Smart playlists | Navidrome's own rules | How to create and edit them through an API has not been checked |

These are the standard method names. Each is to be confirmed against the real server the first time it is used, with a read-only call.

**`reportPlayback`** (OpenSubsonic `playbackReport`, read from the spec on Dec 10): `GET /rest/reportPlayback` with `mediaId`, `mediaType` (`song`), `positionMs`, `state` (`starting`, `playing`, `paused` or `stopped`), and optionally `playbackRate` (default 1.0) and `ignoreScrobble`. Call it at least on every change of state; it may also be called every few seconds. Navidrome works out the position between calls and puts `positionMs`, `state` and `playbackRate` in `getNowPlaying`.

That is the whole contract with Atlas's Lyrics page: if the desktop app sends `reportPlayback` on start, pause, resume, seek and stop, the page follows it exactly, with nothing new built in Atlas.

**Counting plays (checked Dec 12 for `scrobble`, see "Reporting plays" in section 6).** Atlas's Stats and History come from ListenBrainz, which Navidrome feeds, and from Navidrome's own play counts. In Navidrome 0.65.0 the older `scrobble` call counts a play each time it is sent with `submission=true`, and `reportPlayback` counts one by itself when a song is reported stopped past half or four minutes. The app sends `scrobble` only. Sending both would count every song twice. A play that is counted during development is a real listen, public on ListenBrainz and shown in Atlas's History. `ignoreScrobble` is there for `reportPlayback`.

**Things in Navidrome the client should not lean on too hard:**

- Mood playlists made by AudioMuse get new ids on every AudioMuse run.
- A "replace" import or a delete-then-restore in Doctor can give songs new Navidrome ids (section 10, B2). Stars, play counts and playlist entries for the old ids may not carry over.
- An English album name on an album without a MusicBrainz id changes its Navidrome id.
- **Names arrive with the English already added.** Navidrome appends an album's English name and a song's English name in brackets ("ラブソング (Love Song)"), on by default. Atlas's rows keep the two apart (album column 16, song column 11). So the same song can have one title from Navidrome and another from Atlas, and printing both shows the English twice. Joey's rule (Dec 7): "original (English)" in clients, never by changing a title or an artist tag. An artist's English name is their sort name only. Navidrome has no setting to show it, and its PreferSortTags setting is not to be turned on without asking.

### Atlas and Doctor

What exists today and is useful to the app as it is:

| Need | Where | Note |
| --- | --- | --- |
| Credits, people, the sound map, families, English names, formats | `GET /atlas/api/lib` | One big answer. Revalidate with its ETag instead of re-downloading |
| Listening history | `GET /atlas/api/listens` | Joined to the library by row position. Fetch both and check their ETags carry the same tag (section 10, A8) |
| Animated covers | `GET /atlas/live/<album key>.webp`, `?s=1` for the small one | Which albums have one: album row column 17. The key comes from the Navidrome album id through column 13 |
| Is the library built, which version | `GET /atlas/api/status` | |
| The wishlist | `GET` and `POST /atlas/api/wants` | Adding to it starts a real download |
| Inbox and Doctor badge | `GET /doctor/api/state` | `inbox.count`, findings, reports, held downloads |
| Lineage | `GET /atlas/api/lineage/<artist mbid>` | |
| Search inside stored lyrics | `GET /atlas/api/lyrics/search?q=` | |

**Opening Atlas inside the app.** Atlas forbids being framed by another origin (`frame-ancestors 'self'`), so the "Atlas side panel" can't be an iframe in the app's page. It has to be a web view of its own that goes to the Atlas address directly. It also can't be told what to show through the query string: **the `?artist= ?album= ?person=` links named in `CLAUDE.md` and `docs/PLAN.md` do not exist.** Atlas's real deep links are hash routes:

| To show | Address |
| --- | --- |
| An album | `/atlas/#album-<album key>` |
| An artist or a person | `/atlas/#person-<id>` |
| A song, album or artist on the sound map | `/atlas/#explore-<t…, a… or artist id>` |
| Someone's connections | `/atlas/#connections-<id>` |
| The Inbox, Doctor, the Lyrics page | `/atlas/#inbox`, `/atlas/#doctor`, `/atlas/#lyrics` |

**Atlas to the app.** Nothing exists yet. Atlas has no play buttons. The plan's custom link (`atlas-player://play?album=…`) can be opened from an Atlas page. An Atlas page cannot talk to a port on the Mac (`connect-src 'self'`). So "queue it if the app is already running" has to go through the link handler or through the server. From a phone, a link can't reach the Mac at all; that needs a relay on the NAS.

**Two things the plan's panel assumed that aren't so.**

- The plan's panel shows "the artist's river". Atlas has no such page now. It was `rivers.js` in the 0.5 app; the 0.6 app has no such file.
- A web view of Atlas's own pages brings Atlas's menu, search, splash and curtain with it. It has a slightly different black (#0A0A0A against the app's #050505), and a white ground on the Library, album, Stats, Doctor and Inbox pages. The design system says every other screen in the app stays black. The other way is a panel the app draws itself from Atlas's data (`/api/lib`, lineage). That is a choice for Joey (section 11, question 8).

### The id gap

The app will hold Navidrome ids. Atlas speaks beets ids. Today:

| | Navidrome → Atlas | Atlas → Navidrome |
| --- | --- | --- |
| Album | Yes: search album rows for column 13 | Yes: column 13 |
| Song | **No** | **No** |
| Artist | No direct id. By MusicBrainz artist id, when both have one | The same |

**This decides what Phase 1 reads.** Atlas's Library, Album and People pages are fed by `/api/lib`, whose songs have no Navidrome id. So nothing on a copied Atlas page can be played as it is. Recommended for Phase 1: Navidrome is the source for browsing and playing (its ids play). Atlas's page code is reused for layout and helpers. Atlas's data is joined per album through column 13 (credits, animated covers, accent colour). To be confirmed when Phase 1 starts.

Ways to close the song gap after that, for Joey to choose between (not needed for Phase 0):

1. **A new column in Atlas's track rows** with the Navidrome song id. Atlas already works the match out in every build and discards it, so this is a small change in `lib_rows`, added at the end of the row so the web app is unaffected. It needs an Atlas release.
2. **No Atlas change:** match in the client by album (column 13) plus disc and track number. Works for most songs, breaks on odd albums.
3. **Ask Navidrome for MusicBrainz ids** and match on those. Depends on every song having one; Atlas's track rows don't carry one either.

Option 1 is the clean one. Until then, everything album-level (credits, animated covers, the Atlas panel for the playing album) works with what exists.

### Small Atlas APIs the plan calls for (one half-exists, the rest don't)

| For | What Atlas would hold |
| --- | --- |
| Playlist folders | A folder tree that points at Navidrome playlist ids |
| Custom artist fonts | A display font and display name per artist; the font files |
| Missing songs in playlists | Half there. For imported playlists, `/api/playlists/<id>` already marks each song `have`, `wanted` or `missing`, and `wish` sends the missing ones to the wishlist. Not yet tied to Navidrome's playlists |
| slskd search and download | Atlas makes the calls so the slskd key stays on the NAS. Today Atlas only reaches slskd through deepcrate and by reading folders |
| Release types beyond album, EP and single | `albumtypes` passed on, and an override for wrong ones |
| The song id gap | Above |
| Play links | Play buttons in Atlas that open the app |

Each one is a change in `atlas/`, released through Atlas's loop, one release at a time.

**Coming to Navidrome whenever Joey says go:** the Spotify and Apple Music imports (Atlas's `TODO.md`, items 10 and 11) are waiting for his go-ahead. Together they would star about 850 songs and make 74 playlists in Navidrome. Design the playlist, folder and star screens with that in mind.

### Animated covers on now playing

The design uses the animated cover for the art and for the blurred backdrop. What Atlas's release notes add:

- The album's own animated file is 15 MB on average and 76 MB at the largest. The small copy is under 2 MB.
- The backdrop is blurred about 80px, so the small copy is enough for it. Only the big art needs the album's own file.
- An animated WebP in an `<img>` can't be paused when the music pauses, and it starts over when the page repaints.
- `/live/` answers with an ETag and takes no range requests. Keep fetched files on disk and re-check them; don't trust the name.
- Atlas's rules carry over: nothing animated with reduced motion or data saving, and never the big file in a grid.

### The lyrics component, if it is ever copied

The design system has its own LyricLine, and `doctor_lyrics.py` shows how to read Navidrome's timing. So the client may never need Atlas's `am-lyrics` component. If it is copied anyway, know this first. The file in Atlas's repo (`app/js/vendor/am-lyrics.js`) is the published one, unguarded. It holds the addresses of outside lyric services and a translation service, and it accepts a song's title, artist and album as attributes. Giving it those is its normal use, and doing so would send what Joey plays to third parties. Atlas's guard has four parts, and none comes along with the file:

1. It is handed TTML only. Never a title, artist, album or ISRC, so it has nothing to look up.
2. The `no-auto-alternates` attribute is set, which switches its translation calls off.
3. Atlas's build puts one line in front of the served copy that takes `fetch` away inside it (`tools/build.py`).
4. Atlas's Content-Security-Policy refuses outside requests from the page.

---

## 8. Phase 0 in detail

### The goal

Prove on Joey's Mac that a small Rust program plays FLACs from Navidrome to the Scarlett Solo bit-perfectly, without hog mode. A command-line tool named `audio-probe`, in `engine/`, which later becomes the engine crate. `docs/PHASE0.md` is the spec; this section adds what was checked and how to keep it simple.

### The simple version

Four commands. All four are built (Dec 11). `verify` and `ping` are tested on the NAS. `devices` and `play` are tested on the NAS as far as that goes: their logic against a pretend device, and their Mac code type-checked. **They have never run on a Mac.** `docs/MAC-TEST.md` is the test that settles them.

| Command | What it does | Runs on |
| --- | --- | --- |
| `audio-probe verify <file or song id>…` | **Built.** Decodes a file, or a song streamed from Navidrome, and prints what it is (`FLAC 24/96, 2 channels`). For FLAC it checks the decoded samples against the checksum FLAC keeps in its own header, which proves the decode is exact. It says when audio is missing, when the file holds bytes that are not audio, and when nothing can be proven. It also prints a count and an md5 of the bytes it read. For a song it compares the count with the size Navidrome lists | NAS and Mac |
| `audio-probe ping` | **Built.** Checks the Navidrome address and sign-in | Mac (the NAS shell can't reach Navidrome) |
| `audio-probe devices` | **Built, not yet run on a Mac.** Lists the output devices: which is the system's default, the rate each is running at now, and the channels and rates it offers | Mac. (Builds for Windows too.) |
| `audio-probe play [--device <part of its name>] <file or song id>…` | **Built, not yet run on a Mac.** Plays local files or Navidrome songs one after another, setting the device's rate to each one's rate first. Prints one line per song: `FLAC 24/96 -> Scarlett Solo 96000 Hz, bit-perfect`, or `NOT bit-perfect:` and why, or what went wrong. At the end it says whether the device was ever left waiting for samples, or said it fell behind. It ends with status 0 only when every song played whole, bit-perfect and with no gap. Plays to the device with "Scarlett" in its name, or else the system's default output, unless `--device` names another | Mac. (Builds for Windows too, where it always says `NOT bit-perfect`: below.) |

`verify` and `ping` are not in `docs/PHASE0.md`. `verify` is the one part of "bit-perfect" that can be proven without the Mac or the Scarlett. `ping` is the first thing to run on the Mac: it shows the address, the sign-in and HTTPS all work before any sound is tried.

Navidrome is reached through three settings in the environment, the ones `docs/PHASE0.md` names: `ND_URL` (https only), `ND_USER` and `ND_PASS`. That is for Phase 0. The app will use the keychain. A redirect is never followed, and no proxy is taken from the environment, so the signed call goes to that address and nowhere else.

`play` takes more than one song because two of the spec's tests need it: a 16/44.1 file then a 24/96 file back to back (test 1), and two songs at the same rate with no gap (test 4). When the next song has the same rate, its samples follow on in the same stream. That is all "gapless" has to mean in Phase 0.

**Where the test files come from.** The Mac can mount the music itself: the `Music` share (`smb://100.100.152.72/Music`), with the library under `library/`. That gives `play` its local files. It is also the easy way to prove Navidrome sends a file untouched: on the Mac, compare a checksum of the `format=raw` stream with the same file on the share.

The files, each small:

```
engine/
  Cargo.toml, Cargo.lock
  rust-toolchain.toml   Rust is pinned to 1.100.1, the same on the NAS and the Mac
  src/lib.rs        the engine as a library
  src/main.rs       the audio-probe command
  src/subsonic.rs   signed Navidrome calls (salt + token); never prints the password or the address called
  src/source.rs     a local file or a Navidrome stream, read once, every byte counted and hashed; read ahead for `play`
  src/bounds.rs     where a FLAC file's audio starts and ends, and how long each block of it really is
  src/decode.rs     what the file is (kind, rate, bits, channels) and its samples
  src/play.rs       playing, all of it that needs no device: what to ask a device for, the bit-perfect verdict,
                    the queue between the decoder and the device, and the loop that plays song after song
  src/output.rs     the device itself, through cpal: list devices, open one, hand it samples (Mac and Windows only)
  tests/            the tests, a pretend Navidrome, a pretend sound device, and four small FLAC files made with
                    the reference encoder
tools/nas-cargo.sh          runs cargo on the NAS (section 9)
tools/nas-check-targets.sh  type-checks the engine for the Mac and for Windows, on the NAS (section 9)
docs/MAC-TEST.md            the steps for Joey's Mac
```

`output.rs` is compiled only on the Mac and on Windows. It is kept thin on purpose, because the NAS can't run it: every decision is in `play.rs`, which runs and is tested everywhere. That goes for turning samples into the device's kind of number too: the queue does it, so `output.rs` has no conversion to get wrong. On the NAS, `devices` and `play` say that this build has no sound output.

**The Navidrome client is behind a switch** (the `navidrome` feature in `Cargo.toml`, on by default). It is switched off in one place only: the type-check for the Mac and for Windows on the NAS, because the HTTPS library compiles C code and the NAS has no C compiler for those systems. A build without it says so when asked for `ping` or a song id. A normal build on the Mac has it.

### What the engine has to play

Counted on Dec 10 in a throwaway copy of beets' library (4,306 songs):

| | Songs |
| --- | --- |
| FLAC | 4,247 |
| MP3 | 39 |
| AAC | 19 |
| Opus | 1 |

| Rate and depth | Songs |
| --- | --- |
| 44.1 kHz, 16-bit | 2,288 |
| 44.1 kHz, 24-bit | 651 |
| 96 kHz, 24-bit | 634 |
| 48 kHz, 24-bit | 564 |
| 192 kHz, 24-bit | 93 |
| 48 kHz, 16-bit | 21 |
| 88.2 kHz, 24-bit | 15 |

These rows add up to 4,266. The other 40 are lossy files, which have no bit depth: the 39 MP3s (44.1 kHz) and the one Opus file (48 kHz).

4,294 songs are stereo, 2 are mono, and 10 have six channels.

**On disk there are 20 more FLAC files.** The Dec 11 check (below) read the files themselves and found 4,267 FLAC files in the library, against 4,247 here. All 20 are 24-bit 96 kHz: 654 on disk, 634 in this table. Every other row matches. **Not checked:** whether the 20 arrived after the count, or are files beets does not list.

So the engine switches between five rates (44.1, 48, 88.2, 96 and 192 kHz), nearly everything is FLAC, and nothing in the library is stored as 32-bit. The ten six-channel songs can't go untouched to a two-output device; they wait for a later phase.

**Files that are not clean.** Checked Dec 11: see "What the library check found" below. In short, 163 of the library's 4,267 FLAC files fail the reference decoder's test, and 162 of those play whole all the same. The engine still needs a rule for a song that won't decode: skip it and say so.

**Dec 21 update.** The desktop engine now reads MP3, AAC-LC in M4A and mono or stereo Ogg Opus. Symphonia handles the containers, MP3 and AAC. The Rust crate `opus-decoder` decodes Opus at 48 kHz. All three use the existing device and queue, and always report lossy output. MP3 uses the decoder's trim, Opus uses pre-skip and the last granule, and AAC uses iTunSMPB when its length agrees with the sample table. AAC files with only an edit list can retain encoder delay. Do not promise gapless joins for those files.

The opt-in test decoded 39 MP3, 19 AAC and one Opus file and sought to the midpoint of each. To repeat on the NAS, build `bash tools/nas-cargo.sh test --release --locked --no-default-features --test lossy` first, then run the following. The library mount is read-only and the container has no network.

```sh
ATLAS_MUSIC_DIR=/mnt/Main/media/Music/library bash tools/nas-cargo.sh test --release --locked --no-default-features --test lossy -- --ignored --nocapture
```

**Checked Dec 11, in Symphonia 0.6.1's own list:** it decodes FLAC, MP3, AAC-LC (in MP4 files), ALAC, Vorbis and WAV. **It does not decode Opus.** The plan lists Opus, and one song in the library is Opus: that song needs another decoder later, or the engine skips it. The same list says AAC has no gapless support. Only FLAC and WAV are switched on and tested so far. Two kinds are refused on purpose (below): FLAC of more than 24 bits, and WAV with floating-point samples. Nothing in the library is either.

### Two rungs for output on the Mac

1. **Rung 1: cpal.** Ask cpal for an output stream on the Scarlett at the file's rate. cpal's CoreAudio backend changes the device's rate itself and waits for the change to land (checked in its source, below). Then read the device's rate back and print the truth. This is very little code.
2. **Rung 2, only if rung 1 falls short:** our own CoreAudio code: set `kAudioDevicePropertyNominalSampleRate`, wait for the property to change, and feed the device directly. More code, full control.

Rung 1 is tried first because Phase 0 is meant to be simple. Joey's test decides whether rung 2 is needed: the rate must follow the file in Audio MIDI Setup, and, if his Scarlett has Loopback, a recording of the output must match the source sample for sample.

### Facts checked on Dec 10 (primary sources)

- **cpal changes the device's rate on the Mac.** In cpal's master branch, `build_output_stream_raw` first tries to set the stream's physical format. If that fails, or the rate is still more than 1 Hz off, it calls `set_sample_rate`. That function reads the rates the device supports, sets `kAudioDevicePropertyNominalSampleRate`, and waits until the device reports the new rate. Files: `src/host/coreaudio/macos/device.rs` and `format.rs` in `github.com/RustAudio/cpal`. That is master (0.19.0, unreleased); the released version is 0.18.2, which does the same (checked Dec 11, below).
- **cpal's Apple bindings** are `coreaudio-rs` 0.14 and `objc2-core-audio` 0.3, not bindgen. They need no Apple SDK to be type-checked (tried Dec 11, below).
- **Windows:** the `wasapi` crate (0.28.0, `github.com/HEnquist/wasapi-rs`) supports exclusive mode: `StreamMode::EventsExclusive` or `PollingExclusive`, passed to `AudioClient::initialize_client`, on a device taken from its `DeviceEnumerator` (not the default-device shortcut). cpal's WASAPI backend initialises in shared mode in the part of the source that was read; treat it as shared-only until shown otherwise.
- **Navidrome 0.65.0** (checked by an earlier session on Dec 9) lists the OpenSubsonic extensions `playbackReport` 1 and `songLyrics` 1 and 2.

### Facts checked on Dec 11 (by building, and by reading the code in use)

- **Versions in use:** Rust 1.100.1, Symphonia 0.6.1, ureq 3.6.0, cpal 0.18.2 (with coreaudio-rs 0.14.2 under it on the Mac).
- **Symphonia's FLAC decoder** hands out 32-bit whole numbers with the sample in the top bits: a 16-bit sample is shifted up 16 places, a 24-bit one 8. Asked to verify, it keeps an MD5 of everything it decodes and says at the end whether it equals the one in the file's header. (`symphonia-bundle-flac-0.6.1/src/decoder.rs`.) The engine's tests confirm both.
- **cpal 0.18.2 changes the device's rate on the Mac**, like master. `build_output_stream_raw` first tries to set the device's physical format (bit depth and rate together). If that fails it sets the nominal sample rate. (`src/host/coreaudio/macos/device.rs`, lines 819 to 849.) **Which way it goes depends on the device.** One whose hardware takes 32-bit floats goes the first way: Audio MIDI Setup shows Joey's AirPods Max like that. One with whole-number formats only, like the Scarlett, goes the second. So a run on one device says nothing about the change of rate on the other.
- **A cpal stream does not run until it is told to play.** So a pause before that call gives the device nothing, and a pause after it gives the device silence.
- **On the Mac, cpal 0.18.2 offers 32-bit floats and nothing else** (`supported_output_configs`, same file). So the engine sends floats, as `docs/PHASE0.md` says. A float holds 24 bits exactly, and the tests prove that for every 24-bit value.
- **Corrected Dec 11: cpal's 24-bit whole numbers are no use on the Mac.** An earlier note here said to try `SampleFormat::I24` first. Its Mac code tells the system those numbers are 32 bits wide and does not shift them up (`asbd_from_config`). They would play 48 dB too quiet, with the low 8 bits lost. Not used.
- **With floats, cpal does not set the Scarlett's bit depth.** It looks for a hardware format that is itself float (`find_matching_physical_format` in coreaudio-rs). A device like the Scarlett has only whole-number formats, so none fits, and cpal then sets the rate alone. The bit depth stays as Audio MIDI Setup has it. Joey reads it there during the test: it should say 24-bit.
- **A device picked from cpal's list stays the device played to.** Only its "default output device" follows the system when the default changes. So the engine always picks from the list, even when it wants the default.
- **cpal tells a playing stream three things** (`src/host/coreaudio/macos/mod.rs`, read again Dec 11 by a reviewer):
  - **The device says its rate was changed.** cpal does not look at the rate: any such news stops the stream, and cpal stops it itself before it reports. That covers a change by another program, a change that changed nothing, and cpal's own change if news of it comes late. cpal starts listening only after its own change has landed, so the last should not happen. **Not known** whether it does. The engine reads the rate when the news comes, and its words say which case it is.
  - **The device is gone.** The engine stops and says so.
  - **The device fell behind** (an overload: one round of its work ran late). That is about the device's timing, whatever the queue held. The engine counts it only while music is going out.
- **cpal 0.18.2 has no hog mode, and its Windows side is shared-mode only** (it also asks Windows to convert the rate for it). Both read in its source. So D10 and the `wasapi` crate plan stand, and `play` on Windows always says `NOT bit-perfect`.
- **cpal names a device through `description()` and `id()`.** The old `name()` is gone.
- **The NAS can type-check Mac audio code.** cpal 0.18.2 and its Apple bindings pass `cargo check --target aarch64-apple-darwin` in the container, with no Apple SDK. The check caught a real mistake in the test code. It cannot link or run anything.
- **But not the whole engine.** The HTTPS library (aws-lc) compiles C code for the target, and the container has no Apple C compiler. With the Navidrome client left out, the engine type-checks for the Mac and for Windows. That is why the client is behind a switch, and `tools/nas-check-targets.sh` runs the check with it off (section 9).
- **HTTPS:** ureq's default is rustls with aws-lc-rs. The other choice, ring, is marked "deprecated" by rustls 0.23.48. The default builds in the container with gcc alone. **Not checked:** HTTPS itself. The tests talk plain http to a pretend server on the same machine.

### What the library check found (Dec 11)

`verify` was run on every FLAC file under `/mnt/Main/media/Music/library`: 4,521 files, 4,267 in the library itself and 254 in Doctor's trash folder (`.doctor-trash`). The folder was mounted read-only and the container had no network. The reference decoder (`flac -t`, version 1.4.2) was run on the same files, the same way. Nothing was changed.

| What | Library | Trash | The reference decoder says |
| --- | --- | --- | --- |
| Decodes exact: the samples match the file's own checksum, nothing odd | 3,272 | 227 | OK |
| Nothing wrong found, but the file carries no checksum, so nothing proves it | 832 | 12 | OK |
| Exact, with **bytes after the audio** that are not audio | 153 | 5 | Fails |
| Whole, with **zero bytes after the audio** (6 exact, 3 with no checksum) | 9 | 0 | Fails |
| **Bytes in the middle** that are not audio, and no checksum | 1 | 0 | Fails |
| Cut short or damaged | 0 | 10 | Fails |

The two decoders agree on every file: each file the reference decoder fails is in one of the last four rows, and each file it passes is in the first two.

- **Bytes after the audio, 153 files.** 93 are by Portugal. The Man, across 11 albums: between 12 and 6,085 leftover bytes follow the last block. 60 are by Cosmo Sheldrake: an ID3v1 tag (128 bytes) and one stray byte. Symphonia takes such bytes for part of the last block, fails that block's check, and drops it: the song ends up to a tenth of a second early, which would be a gap between tracks. It never says a block was dropped. The most it gives is an "unexpected end of file" after the last block it kept. The engine now finds where the audio ends and hands the decoder nothing past it. All 153 then match their checksums.
- **Zero bytes after the audio, 9 files** (Radiohead's OK Computer OKNOTOK 4, flipturn 4, Saint Motel 1), from 518 bytes to 1.3 MB. The engine cuts them off like any other bytes after the audio when the end of the audio is within the last 256 KB of the file. A longer run, like the 1.3 MB one, goes to Symphonia, which copes with zeros by itself. Either way `verify` counts them and says they are there.
- **Bytes in the middle, 1 file**: Current Joys, Wild Heart, track 08. It holds a damaged copy of one block and a second copy of three others, 61,426 bytes in all, then carries on. Symphonia skips them, reports no error, and every frame of the song comes out in order. The file has no checksum, so nothing proves the audio around the skipped part. `verify` calls it a problem.
- **No checksum, 836 library files** in all (the 832, the 3 with zero bytes, and the one damaged in the middle), from more than 40 artists. Whatever made them left the checksum empty. For these `verify` can only say that no audio is missing.
- **Atlas's list of 49 damaged files** (`damaged.txt`, dated Nov 27): matched by artist and title, 38 are in the library today, and both decoders pass all 38. 11 match nothing. **Not checked:** whether those 38 were replaced since Nov 27, or the list was made with a different test.

### How Symphonia 0.6.1 behaves, and what the engine does about it

Each of these was seen happen, on a library file or on a file made to show it, but for the one about tags at the end, which was read in Symphonia's code. Every row but the last two has a test in the engine. The last two are not guarded.

| Symphonia | The engine |
| --- | --- |
| Drops a FLAC block whose own check fails, and reports no error | Asks every block where in the song it starts. A gap is a hole, and holes are counted |
| Never works out where a block ends. It takes everything up to the next block's start, or the end of the file, for one block. So bytes after the last block are taken for part of it, and the block fails its check and is dropped | Finds the last block from the file's own count of frames, reads it to its true end, and hands the decoder nothing past that (`bounds.rs`). The last 256 KB of a file are held back until the end is known |
| Skips bytes in the middle that it can't read as a block, and reports no error | Works out each block's own length, adds them up, and compares the sum with the bytes between the start and the end of the audio |
| Takes zero bytes, or a whole copy of an earlier block, for part of the block before them. They leave that block's check as it was | The same sum: only a block's own length counts as audio, so these show up as bytes that are not audio |
| Checks only the last two bytes of what it takes for a block. A damaged block with other bytes after it gets through when those two happen to fit, one time in 65,536, and is decoded as if it were good | A block that does not end where its own bytes say it ends is counted as damage, and its samples are not handed on |
| Says "unsupported" for a damaged block that reads like something it has no code for, and would stop the decode there | The same guard: such a block is not whole. It counts as one damaged block and the decode carries on |
| Gives an "unexpected end of file" error at the end of a file that holds fewer frames than it says | Taken as the end. The count of frames shows what is missing |
| Decodes 32-bit stereo FLAC to wrong samples (the difference between the channels needs 33 bits; it reads 32) | Refuses FLAC of more than 24 bits. A reviewer measured up to two thirds of the samples wrong |
| Clips and rounds floating-point WAV on the way to whole numbers | Refuses floating-point WAV |
| Crashes in a debug build when its sums wrap around: on a damaged FLAC block, or on a WAV header that gives an absurd number of channels | `Cargo.toml` builds all seven Symphonia crates the release way in every build, and a test holds that list to `Cargo.lock`. The sums then wrap without a crash, and `verify` reports a problem for the file and goes on to the next |
| Does not ask again after an interrupted read, and loses a block | The source asks again |
| After a move within a FLAC file, keeps the pieces of blocks it had read, unless its search for the block had to step forward. A move that lands on the very byte the search began at then loses a block, or hands one on out of place (seen Dec 12) | Opens the file anew for every jump, and moves the fresh reader (`Decoder::seek`) |
| Looks for tags at the end of any source that says its length, before reading the start | The source the app's player reads through does not say its length |
| Searches only the first 1 MB for the start of a FLAC file behind a tag | The `id3v2` feature is on, so a tag in front is stepped over whatever its size. The engine's own search for the start of the audio steps over such tags too |
| Refuses three rare kinds of FLAC file that the reference decoder takes: an empty one, one whose header gives two different block sizes while its blocks are numbered the simple way, and one whose blocks are numbered by sample while its header gives one block size | Nothing. `verify` says the file ends before its audio starts, or is numbered in a way this build can't read. Not to be mistaken for damage |
| Loses a block that has two or more places inside it that read like the start of a block, right at the start of a file | Nothing. Seen only in a reviewer's hand-made file. The hole would be counted |

**What this means for the plan.** Symphonia is good enough for FLAC of up to 24 bits, which is all of the library, as long as the engine keeps these guards around it. It is worth telling Symphonia's authors about the first five rows, the 32-bit one and the crash. That is Joey's call: it would be a public bug report.

### How the engine code was checked

- **525 tests**, run on the NAS in the container. 242 of them also run on the build without the Navidrome client (`tools/nas-cargo.sh test --no-default-features`).
- **Deliberate breakages:** one line of the engine changed at a time, in a scratch copy, to see that a test fails.
  - 30 for covers that move (Dec 12, `still.rs` and the client's cover call). 27 were caught at once. 2 got a test each and were caught then. The last changes nothing: it moves a limit by one byte, and the place it guards is always an even number of bytes in.
  - 161 before the sixth review: 100 in the decoding and `verify` code, 61 in the playing code and the new commands. 11 were not caught at first, and each got a new test. 158 were caught then. Of the other 3, 2 are in a backup guard that no test file can reach (below). The last one switches the Navidrome client off by default in `Cargo.toml`: no test can see that from inside, and `ping` would show it at once.
  - 30 more after the sixth review, on the lines its fixes changed and on the breakages its test reviewer had found the tests let through. 28 were caught at once. The other 2 each got a test, and all 30 are caught now.
  - The earlier breakages in the two files those fixes touched (`play.rs` and `main.rs`, 94 runs) were then run again on the new code. 11 no longer fitted the changed lines and were made again for the new ones. Every one is caught, as before. So the three that are not caught are the same three as before the review.
  - 26 more on the code that says where a gap fell and why (below, "The first runs on the Mac"). 24 were caught at once. The other 2 each got a test, and all 26 are caught now.
  - 25 more on reading ahead. 22 were caught at once. One got a test and is caught now. The last two swapped which of `verify` and `play` reads ahead. Nothing could catch them while that choice sat in the Mac's half of `main.rs`. The opening of a thing for `play` has since moved into code that runs on the NAS too, with tests for a file and for a pretend Navidrome, and both are caught now.
  - 18 more on opening the next song early. All 18 are caught.
  - 27 more on what Phase 1 added to the engine: covers and parts of a song from Navidrome, and the answers to the app's pages (section 6). 25 were caught at once and one got a test. The last is in a backup check that can't be reached: a whole song that arrives shorter than announced. The HTTP library already fails that read, and the check behind it is kept in case it ever does not.
  - 21 more on sign-in (section 6). All 21 are caught.
  - 9 more on the count of wrong sign-ins. 8 were caught at once. The ninth (a refusal exactly twenty seconds old) is caught since a test was added for it.
  - 25 more on browsing and the gate for covers (section 6). All 25 are caught. Two of them made a test wait for ever, which stalls a run and tells nobody anything, so that test now gives up after 20 seconds and fails.
  - 20 more on the turns for covers, the kept covers and a song's small first answer. 17 were caught at once. Three got through and are caught since tests were added: the next in line was not told there was room, a cover bigger than all the room pushed the others out, and sound waited behind covers.
  - 27 more on search (section 6). All 27 are caught.
  - 50 more on the queue (section 6). 49 were caught at once. The fiftieth was a slip in the breakage itself: it changed nothing. Made again so that it does break the code, it is caught.
  - 26 more on reporting plays (section 6). 24 were caught at once. One did not build, and is caught since it was made again. The last showed a check that did nothing (whether a song's length is endless: the four-minute cap already covers that), so the check was taken out.
- **A fault in the breakage test itself, found and fixed Dec 11.** The tool that runs the breakages did not always rebuild a file after putting it back. So a breakage in `main.rs` could be tested on top of the breakage before it, and count as caught when it was not. Every breakage is now built from scratch, and all of them were run again that way. Two of the 100 that this file listed as caught were not: a matching checksum was taken as proof when a block was out of place, and the "end of the file is damaged" note could show for a file with more frames than it says. Both are in what `verify` decides, and both have a test now. An earlier line here said 57 breakages on the first code were all caught. That count came from the same tool, and that code has since changed, so it can't be run again and is not repeated.
- **Five reviews** by separate reviewers who had not seen the code before. The first four: secrets and the Navidrome calls; the tool's words and the NAS tooling; exactness of the decode; the tests themselves. 42 findings. The fifth, on the code after those fixes: the end-of-audio code, what `verify` says, and this file. Each of its three reviewers was followed by a second one whose job was to disprove the findings. 28 findings.
- **What the fifth review found.** The worst: the end of the audio was taken to be the last place where the last block's check came out right. With a damaged last block and other bytes after it, some place often fits by chance. The block was then cut to fit and its wrong samples passed as good. No library file was in that state. That is why a block is now read to its true end, and trusted only when its check is right at exactly that byte. The same reading fixed three more: bytes riding along on a block were counted as audio; a tag in front of a file switched the guards off; a cut-off copy of the last block after the audio turned a good file into a damaged one.
- **A damage test** over 978 FLAC files that the fifth review's reviewers made with the reference encoder, in many bit depths, rates, channel counts and block sizes. About 1.1 million made cases:
  - 193,644 with bytes added after the audio. 192,258 of them are in files that say their length. In all but 399 of those, all the audio came out and the cut was at the exact byte. The 399 are files with blocks so big that the last block and the added bytes together are longer than the 256 KB held back: in 391 of them the last block was lost, as with Symphonia alone (below). The other 1,386 cases are in the 7 files that don't say their length: there too added bytes cost the last block, unless they are a tag (below).
  - 224,845 with part of a second copy of the last block added, in files that say their length. All the audio came out and the cut was at the exact byte.
  - 4,220 with zero bytes put between two blocks. Every one was counted.
  - 342,300 with the last block damaged, most with other bytes after it, each tried with and without its checksum. Nothing was ever cut to make a damaged block fit. Five came out looking clean, all without a checksum. One is a damaged block that passes its own check, the one time in 65,536: the reference decoder passes that file too. Four are files that say neither their length nor a checksum, with the whole last block overwritten by zeros: `verify` says zeros follow the audio and that the file can't be proven whole.
  - This test also found a fault of its own: a damaged block that Symphonia's reader let through (row five of the table above). The guard for it was added, and the test run again.
  - The files and the test program are kept outside the repo, in `~/.cache/atlas-desktop-client/damage-test/` on the NAS (249 MB; `run.sh` there runs it, about 6 minutes). It is not part of `cargo test`, and the folder can be deleted.
- **The check of the whole library**, above, run again on the final code. Every file gets the same verdict as before, and every block of every file was read to its true end. For four files the count of bytes after the audio went up, the largest from 1,018 to 5,528: bytes that leave the last block's check as it was used to be counted as part of it.

- **A sixth review, Dec 11, of the playing code,** by four reviewers who had not seen it. One read the queue and the playing logic, and ran its own trials against them. One read the device code against cpal's own source. One went through the commands and the Mac steps as a first-time reader. One read the tests, and broke the code to see what they let through. They found no way for a sample to be lost, repeated or put out of order without the tool saying so, and no way for it to hang. What they did find:
  - **Lines the tool could print that were untrue.** `no gaps` after the device had broken a song off. A device that fell behind before the music started, counted as a gap in the sound. A device failure printed under the next song's name. A file with no audio in it, played as a success. `NOT bit-perfect` with an exit status of 0. Each is fixed and has a test.
  - **The pause before the music was in the wrong place.** It ran before the device was started, so the device got no silence first. It runs after now.
  - **cpal stops a stream on any news of a change of rate,** which could be news of the tool's own change (the facts above). Not seen, and it can't be on the NAS. The tool now reads the rate and says which case it is.
  - **Holes in the tests.** Nothing timed a wake-up, so a decoder left asleep only made the tests slower. The queue's size was held only for a toy queue. In the playing tests the decoder never had to wait on a full queue. No test reached "the device stopped taking samples". Each has a test now.
  - **The Mac steps** had several places that would have stopped or misled a first run: a password line that lost backslashes, a `!` in a file's name, an update command that did not rebuild. `docs/MAC-TEST.md` was rewritten, with a version of the listening steps for the AirPods Max.
  - **What can't be fixed from the NAS.** No test on any machine runs `output.rs` or the Mac half of `main.rs` (about 260 lines together). The type-check catches a wrong type and nothing else: a reviewer planted three mistakes in `output.rs` at once, and every check still passed. One of the three was floats sent unscaled. That can't be written there any more: the queue does the conversion, and that is tested. The other two (the rate not read back, the pause at the end left out) are for the Mac test to show.

**Not checked by anyone but the tests and these runs:** the fixes made after the fifth review, and the fixes made after the sixth. **Not tested at all:** a real Navidrome, HTTPS, the Mac, a real sound device, `output.rs` and the Mac's `devices` and `play` commands as they run, and any file kind but FLAC and WAV.

**Left as it is, on purpose:**

- A damaged block passes its own 16-bit check one time in 65,536, here as in any FLAC decoder. The file's checksum of its samples then shows it. In a file with no checksum, nothing does.
- A count of frames in the header that disagrees with what decodes is a problem to `verify`, even when the samples match the checksum. The reference decoder passes a file whose count is too low. `verify` then adds that the audio is whole and it is the count that is wrong.
- A FLAC file that does not say how long it is: only an ID3v1 tag right after a whole block is cut from its end. Any other leftover bytes cost it the last block, as with Symphonia alone, because nothing tells which block is the last. No file under the library folder is like that: all 4,521 say their length (read from their headers, Dec 11).
- A FLAC file with no count of frames and no checksum looks whole when it is cut off exactly between two blocks, or when its last block is overwritten by zeros. `verify` says it can't be proven whole.
- Something in front of a FLAC file's audio that is not an ID3v2 tag: nothing is cut and the bytes can't be accounted for. `verify` says so, and calls it a problem when the file has no checksum. No file under the library folder has anything in front, tag or not.
- The end of the audio is looked for only in the last 256 KB of a file. When the last block and what follows it are longer than that together, the end is not found. Zero bytes then go to Symphonia, which copes with them, and they are still counted. Any other leftover bytes cost the last block, as with Symphonia alone, and `verify` reports the frames that are missing. The library is far from this: the biggest block in any of the 4,521 files is 55 KB (from the files' own headers), and the most that follows one, zeros aside, is 6 KB.
- A block the decoder refuses is counted as damage, and the decode carries on. Every such block that is known is caught one step earlier now, as a block that is not whole, so no test file reaches this guard. It stays as a backup. Two of the breakages above are in it.
- An APE tag after the audio is cut off like any other leftover bytes, but no test file has one.
- `verify` does not compare a song's md5 with its file's md5 by itself. It prints both; the two lines must be equal.
- What `verify` decides is tested through the tool's output, not as a function of its own. A reviewer suggested moving it into the library. Worth doing when the app needs the same verdicts.
- If the decoder ever crashes on a file, the whole run stops. No file is known to do it. The player will need a guard, so one bad song can't stop the music.
- The tool signs in to Navidrome as `audio-probe` (section 7). The app's name is not chosen yet.
- A few small behaviours that no test holds: a blank setting counts as a missing one; the file's ending is passed to the decoder as a hint; and the HTTP library's own "https only" switch, a second lock behind the engine's check of the address.

### The playing code (Dec 11): how `play` works

For each song, in order:

1. **Open it** (a file, or a Navidrome stream) and read what it is: kind, rate, bits, channels. From here on its bytes are **read ahead** of the decoder, by a thread of their own, as fast as they come. Up to 32 MB are held ready: over two minutes of a 24-bit 48 kHz FLAC. So a network share or a stream that stalls for a while does not stop the music, as long as enough was read before it stalled. Every byte still comes out once and in order, and is counted and hashed as before. (`verify` does not read ahead: it has no need to.) **The next song in the list is opened early:** 20 seconds before this one has been decoded to its end, by a thread of its own. What there is to say of it is kept until its turn. So a song that is slow to open is ready when the one before it ends. A song shorter than 20 seconds, or one that does not say how long it is, has the next one opened at its start. An opening that took a second or more is said: `Note: this took 3.1 s to open.`
2. **Ask the device what it offers, and decide what to ask of it.** The rate is the file's own or the song is not played: the device is never opened at a rate near the file's. A mono file goes to both outputs. A file with more channels than the device has is not played: nothing is mixed down.
3. **Open the device, or keep it open.** This waits for the song's first samples: a file with no audio in it never touches the device. If the device is already open at that rate, the song's samples follow the last song's in the same stream, with nothing in between. That is all "gapless" is. If the rate differs, what is still queued is played out first, the device is closed, and it is opened again at the new rate. cpal sets the device's rate and waits for the change to land (up to 3 seconds). The engine starts the device, lets it run on silence for 0.3 seconds, and only then hands it music.
4. **Read the device's rate back and print the readout.** It says `bit-perfect` only when all of these hold: the rate read back is the file's rate; the file's samples have no more bits than get through (24, as floats); and the output is not one that always changes the sound (Windows shared mode). Otherwise it says `NOT bit-perfect:` and the reason, and still plays. The readout is printed when the song starts. It says how the song is being sent, not that all of it arrived: what goes wrong later is said later.
5. **Decode into a queue that the device empties.** The queue holds 2 seconds of sound. The decoder fills it and waits when it is full. The device takes what it wants, when it wants. It is fed nothing until a quarter of a second is waiting, so it does not start and then stall.
6. **Count the gaps, and say where and why.** When the device asks and nothing is there, it gets silence. Silence with music before it and music after it is a gap. The end of a run says `no gaps`, or how many, and for the first ten where each fell and how long it was: `0:47 into song 2: 1.30 s of silence`. Three more things are kept apart from gaps, because each points at another cause:
   - **The device says it fell behind** (an overload). Counted only while music is going out.
   - **The device stops asking for samples** for half a second or more while music is going out: it was paused or held up. The sound stops for that long and nothing is lost.
   - **The song's bytes were slow to arrive.** A note under the song, in one of three forms. The place the bytes come from once took a second or more to answer, and what had been read ahead covered it: `the place this song's bytes come from once took 3.1 s to answer. They had been read ahead: the decoder never waited more than 0.1 s`. Or the decoder itself once waited a second or more, which can be a gap. Or all its waits together took half the time the song plays for. That is how a slow network share or a slow stream shows.

   On a real device the last line is always how long the tool kept the device waiting at worst when it asked for music: `Note: the device was answered within 0.08 ms each time it asked for music.` A device asks every hundredth of a second or so. An answer slower than that can be a click, and would point at the lock in the queue (below). After the device has broken a song off, nothing is said about gaps: the sound was not whole.
7. **Say what was wrong.** A song with damaged blocks, a checksum that does not match, or fewer frames than it says is played as far as it is whole, and is called a problem, with a pointer to `verify`. A dropped connection, a device that goes away, and news that the device's rate was changed all stop the song and say why. When the end of a song is lost because the device failed while the next song was starting, the line says it was the song before. The tool exits with 0 only when every song played whole, bit-perfect and with no gap. Any problem, or a `NOT bit-perfect`, makes it 1.

**What the readout's `bit-perfect` means.** Every sample of the file was handed to the device unchanged, and the device said it was running at the file's rate. That is what the engine can vouch for. What macOS does after that can't be seen from inside the tool: the table below says how each part is proven.

**How it was checked on the NAS.** There is no sound device there, so the tests play to a pretend one: a thread that asks for samples the way a device does and keeps everything it is handed.

- What reaches the device is compared with the file, sample for sample: as floats and as whole numbers, for 16-bit, 24-bit and mono test files.
- Three songs at one rate reach the device back to back, with nothing added and nothing lost, through one opening of the device.
- 44.1 kHz, then 96 kHz, then 44.1 kHz: the device is opened three times, and each song arrives whole in its own opening.
- A device that reports another rate than it was asked for, one that reports none, and Windows shared mode are each called `NOT bit-perfect`, in words that say why.
- A rate the device does not offer, and too many channels: the song is skipped and said, and the next one plays.
- A damaged song, a dropped connection, a device that goes away in the middle, and a device that asks for samples faster than they can be decoded: each is said, and no sample is lost or repeated. For the last, the count of gaps the tool gives is the pretend device's own count.
- A device that takes nothing at first: the decoder fills the queue to exactly two seconds and waits. Once the device takes samples, every one arrives in order, the next song right behind, with no silence handed over in between.
- A device that can't be opened, one that can't say what it offers, one that goes away at a change of rate, one that says it fell behind before, during and after the music.
- A decoder waiting on the device is woken within five seconds when the device takes samples or fails, and gives up when the device stops asking. (It gives up after 10 seconds. The tests use a shorter time.)
- The Mac and Windows code is type-checked on the NAS, tests included (`tools/nas-check-targets.sh`, section 9). That catches a wrong type and nothing else. A wrong type planted in the Mac code on purpose was caught.

**How the pretend device differs from a real one.** It asks for samples as fast as it can, or only when some are waiting. A real device asks at the music's pace, from the sound system's own thread. It opens and closes at once, where a real one takes up to 3 seconds. It always asks for the same amount. So nothing here shows what happens at the real pace or during the real waits. One reviewer did run a pretend device at the music's pace, outside the tests: two songs arrived whole, with nothing between them.

**The first runs on the Mac (Dec 11).** Joey ran `play` on his M5 (macOS 27.3 RC1) to AirPods Max on USB-C, with files on the music share. Only what he pasted or said is here.

- **It plays.** Two 24-bit 48 kHz songs went out one after the other. The readout was `FLAC 24/48 -> Joey’s AirPods Max 48000 Hz, bit-perfect` for each. So the build, cpal's device list, the pick by name and the sound path all work on that Mac.
- **One cut, heard and reported.** Part way into the second song the sound cut, and the run ended with `the device was left waiting for samples once`. His headphones were half off at the time. **Not known** which build that was. In the build before the sixth review's fixes, that line was also printed when the device said it fell behind. So it was the queue running dry, or the device falling behind, and the line could not say which. From the next build on the two are told apart.
- **A click** on a second run: two tracks in a row from a live album (flipturn, Live from Orlando, tracks 1 and 2). **Not known** where in the run, or what the tool printed.
- **Checked on the NAS: those two files join cleanly.** The reference decoder's last samples of track 1 and first samples of track 2 were compared. The step from one to the other is no bigger than the steps around it (505,185 on the left channel, where the usual step nearby is 294,693 and one in a hundred is over 1,462,879), and the music is near full level there. So a click at that join is not in the files. If that is where it was, the playing put it there.
- **What was done about it.** The tool could not say how long a gap was, where it fell, or why. It says all three now (step 6 above), and it notices a device that stops asking, which it did not before.
- **The clicks were not at the join.** Joey heard two on that run: one in the middle and one nearer the end.
- **From the Mac's own disk: clean.** On the new build he copied the two live tracks to the Mac and played them from there. "Everything is good."
- **From the share, on the new build: still broken.** The sound broke for about a second during the first track. **Not known:** when, and what the tool printed. He did not paste the output.
- **So the share is the cause, as far as this shows.** Same build, same songs, same headphones: clean from the disk and broken from the share. What is not shown is how long the share stalls, since no output from a broken run has been seen. The old code read a song's bytes at the moment the decoder needed them, with only the 2 seconds in the queue to spare.
- **The fix: read ahead** (step 1 above). Written and tested on the NAS the same day. Then run on the Mac: see "From the share, with reading ahead" below.
- **Navidrome on the Mac:** `ping` signed in. That is the first real Navidrome and the first HTTPS for this tool. Its output was not pasted.
- **From the share, with reading ahead: no gaps, and the share's stalls are now seen.** The same two live tracks, pasted in full. Under song 1: `the place this song's bytes come from once took 7.5 s to answer. They had been read ahead: the decoder never waited more than 0.2 s`. Under song 2 the same, with 15.2 s. Then `no gaps`, and `the device was answered within 0.01 ms`. So one read of the share took 7.5 and 15.2 seconds, far more than the 2 seconds the old code could ride out, and reading ahead covered both. **Not known:** why the share stalls that long, and whether reading 32 MB in one go makes its stalls longer than they were. Joey did not say what he heard on this run.
- **Two songs played from Navidrome streams.** Tommy Newport, "Just to Be Ironic" then "Gold", both 24/48, by their song ids. Both readouts said `bit-perfect`. The run ended with one gap: `0:00 into song 2: 1.13 s of silence`, and `the device was answered within 0.02 ms`. No note about slow bytes. So streams play, and the gap was exactly where the songs meet. The cause: the second song was opened only when the first had been decoded, about 2 seconds before its sound ended, and opening it from Navidrome (two calls, then the first bytes) took about a second longer than that. **The fix: open the next song 20 seconds early** (step 1 above). Written and tested on the NAS.
- **The same two songs again, with the early opening: no gaps.** Both `bit-perfect`, then `The device was never left waiting for samples: no gaps` and `the device was answered within 0.03 ms`. No note about a slow opening, so the second song took under a second to open this time. **Not known:** why it took longer on the run before. Joey: "Everything sounded clean."
- **`cargo test` on the Mac: one line seen.** Joey pasted `test result: ok. 0 passed; 0 failed; 0 ignored`, which is the last of the eight lines. The other seven have not been seen, so this is not yet a pass.
- **The AirPods Max offer 24,000 and 48,000 Hz only.** Two 24/44.1 songs given to `play` by their Navidrome ids were looked up, opened as streams and read as far as their format, then refused: `the device can't run at the file's rate, 44100 Hz. It offers: 24000, 48000 Hz. Not played.` As designed. Joey asked why a lower rate can't just be played: the app will need an honest answer for devices like this one, which is to convert the rate and say `NOT bit-perfect` (section 6, the two listening modes). The Phase 0 tool does not convert.
- **Navidrome sends the file untouched (one song checked).** `verify` took one song both ways on the Mac: by its Navidrome id, and as the file on the share. Молчат Дома, "дома молчат", FLAC 16/44.1. Both gave 7,804,800 frames, `Decode: exact`, 15,079,032 bytes and md5 `6b95763e8ce24202d86b2858a217844b`, and the size matched what Navidrome lists. The file on the NAS itself has the same size and md5 (`md5sum`, read only). So `format=raw` gives the file's own bytes, and a stream decodes exactly. It is one song: it shows the path works, not that every file comes through the same.

**What only the Mac can show.** Most of this is still open.

- Whether cpal's change of rate works on the Scarlett, and whether Focusrite's own app fights it.
- Whether cpal's own change of rate stops the stream it has just opened (the facts above). The sign: the first song after each change of rate stops at once, and the line says the device still runs at the right rate.
- Whether the start of a song is swallowed after a change of rate, or its end cut off when the device closes. The two pauses (0.3 seconds of silence before the first sample, 0.4 seconds after the last) are guesses.
- Whether the device says it fell behind when nothing is wrong, which would make a clean run end with a problem.
- Whether macOS hands the floats to the Scarlett untouched.
- What `devices` prints, and whether the Scarlett's name has "Scarlett" in it.
- Whether the device's own messages (unplugged, rate changed, fell behind) arrive as cpal's source says they do.

**Left as it is, on purpose:**

- **No hog mode,** so no `--hog` flag yet (D10 in section 10). cpal has none.
- **On Windows it plays but is never bit-perfect:** cpal uses shared mode, where Windows mixes and resamples. Exclusive mode needs the `wasapi` crate, and is a later step.
- **No volume control.** The file goes out at full level, as bit-perfect playback must. `docs/MAC-TEST.md` says to turn the Scarlett's knob down first, or the Mac's volume for headphones.
- **The Scarlett's bit depth is not set,** only its rate (see the facts above). It stays as Audio MIDI Setup has it.
- **The device is left at the last song's rate** when the tool ends.
- **No seeking and no skipping.** Each song plays from its start to its end. Ctrl+C stops.
- **A song is not checked before it plays.** `play` plays what decodes and says so afterwards if something was wrong. `verify` is the check.
- **The queue takes a lock each time the device asks for samples.** If the decoder is held up while it has the lock, the device waits. That can be a click. The tool now measures the longest such wait and prints it at the end of every run on a real device, so the first runs on the Mac can show whether this matters. The app's engine will want a queue with no lock either way.
- **Reading ahead has limits.** It holds 32 MB at most, which is under a minute of a 24-bit 192 kHz file. It helps only with what was read before a stall: a share that stalls at the very start of a song, or for longer than what is held, still keeps the decoder waiting. The tool says so when it happens.
- **A song that takes more than 20 seconds to open** still leaves the device waiting where it meets the song before it. The tool says so: a gap at `0:00 into song 2`, and how long the opening took.
- **A stream opened early waits.** Its first 32 MB are read at once. The rest of a bigger file stays on the connection, unread, until the song starts: up to about 22 seconds. Whether Navidrome or the tailnet would drop a connection left that long is **not known**. If one did, the tool would say the connection dropped.
- **Two songs' bytes can be held at once** while one plays and the next waits: up to 64 MB.
- **A thread that is reading ahead from a place that never answers** stays until the tool ends. Nothing waits for it.
- **Silence before the first sample or after the last is not a gap.** So a slow start is not reported, only a break in the middle.
- **A device with more than two outputs** gets a mono or stereo file on its first two, and silence on the rest.
- **Without a device named "Scarlett" it plays to the system's default output,** and says so first.
- **`bit-perfect` knows nothing of the device's bit depth,** or of a volume control or other processing after the hand-over. cpal can't read or set the first, and the second is out of sight. A 24-bit file to a device set to 16 bits still reads `bit-perfect`. The word is meant for the Scarlett, with Audio MIDI Setup open beside it. Reading the bit depth needs the engine's own CoreAudio code (rung 2).
- **The pause after the last sample is fixed at 0.4 seconds.** Enough for a wired device. Over AirPlay or Bluetooth, which hold more sound, the end of the last song would be cut.
- **The device's rate is compared as a whole number.** A device that reports 44,099.999 Hz would be called `NOT bit-perfect`.
- **A Mac that sleeps for more than 10 seconds in the middle of a song,** or the tool stopped with Ctrl+Z for that long: on waking, the tool says the device stopped taking samples.
- **Two devices with the same name** are told apart only by which one is the system's default output.

### What "bit-perfect" rests on, and how each part is proven

| Claim | Why it should hold | How it is proven |
| --- | --- | --- |
| Navidrome sends the file untouched | `format=raw` on the `stream` call | `verify` prints a byte count and an md5 for a song and for a file. The two lines must be equal. Built Dec 11; **still to run on the Mac** |
| Decoding is exact | Symphonia is a lossless decoder for FLAC | `verify`: decoded samples match the FLAC header's checksum. **Proven Dec 11** for the test files (16/44.1, 24/96 and 24/48 mono; the tests also compare every sample with the numbers the files were made from), and for the 3,431 library files that carry a checksum. The other 836 library files carry none, so nothing can prove them; one of those is damaged (below) |
| 16-bit and 24-bit samples survive the trip through 32-bit float | A 32-bit float holds 24 bits exactly | A unit test over every 24-bit value. **Passes (Dec 11).** Files stored as 32-bit integers would not survive; `verify` says so if one turns up |
| Every decoded sample is handed to the device, once and in order | The queue between the decoder and the device adds nothing and drops nothing | Tests against a pretend device compare what it was handed with the file. **Passes (Dec 11)** |
| The device runs at the file's rate | The engine sets it before playing | Audio MIDI Setup shows 44,100 then 96,000 Hz; the probe prints the rate it read back. **Still to run on the Mac** |
| macOS changes nothing on the way | No resampling at a matching rate; the Scarlett has no software volume; nothing else is playing | Loopback recording compared with the source (4th-gen Scarlett), or by ear and by the readout if there is no Loopback |

Without hog mode, another app's sound is mixed in if it plays at the same time. That is the accepted trade: bit-perfect whenever ATLAS is the only thing playing. macOS alert sounds can be sent to the built-in speakers in System Settings so they never reach the Scarlett.

### What can be tested where

| | NAS (Linux; no Scarlett, nobody listening) | Joey's Mac |
| --- | --- | --- |
| Signed Navidrome URLs | Yes: unit tests | |
| Decoding and `verify` | Yes | Yes |
| Sample conversion | Yes: unit tests | |
| The logic of playing: what to ask the device for, the queue, the verdict, one song after another | Yes: against a pretend device | Yes |
| Device list, rate switching, real sound | No | Yes: this is the test |
| Type-checking the Mac and Windows output code | Yes, without linking: `tools/nas-check-targets.sh` | Yes |
| Building the Mac binary | No | Yes |

### Risks

1. **cpal's path may not be bit-transparent** (it plays through an AudioUnit that can convert formats). Rung 2 is the answer.
2. **The rate change takes a moment** and may click or drop the first samples. Wait for the change to land, then start a little later. As built: cpal waits for the change (up to 3 seconds), then the engine starts the device and gives it 0.3 seconds of silence before the music. Whether that is enough is for the Mac test.
3. **Focusrite's own app** can also set the sample rate. To check with Joey whether it fights the change.
4. **Streaming and seeking.** Seeking in a stream needs HTTP range requests. Phase 0 can play from the start only; seeking comes with the real engine in Phase 2.
5. **Mono and multichannel files.** The Scarlett has two outputs. A mono file has to be sent to both; more than two channels is out of scope for now. As built: mono goes to both, and a file with more channels than the device has is refused in plain words.
6. **Gapless across a rate change** has an unavoidable small gap. Accepted in the plan.

### The next step

In order:

1. **Done Dec 10.** Joey chose a Docker container for Rust on the NAS (section 9).
2. **Done Dec 11.** `engine/` has `subsonic.rs`, `source.rs`, `bounds.rs`, `decode.rs`, `verify` and `ping`. `tools/nas-cargo.sh test` passes. Five reviews were run on it. What they found is fixed, or is listed under "Left as it is" above. `verify` was run on every FLAC file in the library.
3. **Done Dec 11.** The output code (rung 1, cpal 0.18.2), `devices` and `play`, with the Navidrome client behind a switch. Four reviewers then read it, and what they found is fixed (the sixth review, above). 300 tests pass on the NAS (with Phase 1's additions), and the Mac and Windows code type-checks there.
4. **Under way, on the Mac: `docs/MAC-TEST.md`.** Joey's Mac is an M5 on macOS 27.3 RC1. On Dec 11 he started the steps with AirPods Max on USB-C, not the Scarlett: that can show the build, `verify`, `ping`, and sound at 48 kHz, but not a change of rate. The first runs made sound. Songs played from the music share cut out now and then, and from the Mac's own disk they did not ("The first runs on the Mac", above). `play` now reads ahead, and a run from the share then had no gaps while the share stalled for 7.5 and 15.2 seconds. `ping` signed in to the real Navidrome, `verify` showed it sends a file untouched, and two songs played from its streams, with one gap where they met. `play` now opens the next song 20 seconds early, and the same two songs then played with no gap. Still to do on the Mac: `cargo test`, and everything that needs the Scarlett (a change of rate above all). The steps: get the code from the `documents` share, `cargo test`, `devices`, `verify`, `ping`, and the listening test. Expect the first run to turn up things to fix: rung 2 (our own CoreAudio code) is the answer only if cpal's way can't be made to work.
5. Write what worked into `docs/PLAN.md`, then Phase 1.

---

## 9. The NAS as a place to write code

Read on Dec 10 from the shell Claude Code runs in.

| Fact | Value |
| --- | --- |
| User | `agent` (uid 3001). Home `/mnt/Main/home/agent/agent` |
| Reading and writing both repos | Works. Checked by making and removing an empty file in each folder. By their mode bits `agent` should not be able to write to either folder (`atlas/` is `drwxrwx---` owned by `user`; `atlas_desktop_client/` is `drwxr-xr-x` owned by `truenas_admin`). ZFS ACLs grant the access |
| `sudo` | Works without a password for `agent` |
| OS | Debian 12 base (TrueNAS SCALE), x86_64, 20 cores, 62 GB RAM |
| Python | 3.11.9, no pip. Atlas's deploy tools and tests are standard library only and stay 3.9-compatible |
| git | 2.39.5. Both repos are owned by other users, so git needs `-c safe.directory=$PWD` on every command (or it stops with "dubious ownership") |
| Rust | Not on the host. Since Dec 11 cargo runs in a throwaway container: `tools/nas-cargo.sh test` (below) |
| C compiler | **None.** No `cc`, `gcc`, `clang`, `make` or `pkg-config`. Only the bare linker `ld` |
| Node, ffmpeg | Not installed. `tools/nas-check.sh` borrows the images of running apps (node from deepcrate's, Python 3.12 from Atlas's, beets and ffmpeg from Doctor's) and runs each check in a throwaway container |
| Docker | Present. `agent` can't use it directly (the socket refuses); it works through `sudo` |
| Internet | Works from the host (`static.rust-lang.org` answered) |
| `/tmp` | Mounted so that nothing in it can be run (`noexec`). A program copied there can't be started, not even from a container that mounts the folder. Claude Code's scratch folder is under `/tmp`. Programs to run go under `~/.cache/atlas-desktop-client/` |
| Reaching Navidrome and Atlas from the host shell | Not directly. `music.tail37e969.ts.net` does not resolve from the host, and `100.100.152.72:443` answers with a self-signed certificate. Atlas's tools reach the services inside their containers |

### What this means for Rust

`rustup` installs into `agent`'s home without sudo (the starter `TODO.md` said so; not tried). But Rust needs a C compiler to link programs, and several crates this project will use compile C code. The NAS has none, and TrueNAS does not let packages be installed on the host. So `cargo test` cannot work on the bare host. The ways through:

| Way | How | Cost |
| --- | --- | --- |
| **A. A throwaway Rust container.** Chosen by Joey, Dec 10 | `sudo docker run --rm` with the official `rust` image and the repo mounted, the same way `tools/nas-check.sh` borrows containers for Atlas's checks. Nothing is installed on the host | One new Docker image on the NAS: `rust:1.100.1-slim-bookworm`, 918 MB |
| B. rustup plus a stand-in compiler in `agent`'s home | rustup, plus Zig used as the C compiler and linker. No sudo, no Docker | Unusual setup; more to go wrong; not tried |
| C. Build only on the Mac | The NAS only edits; every build and test is Joey running a command and pasting the output | Slow loop; breaks "small tested steps" |

**How way A is set up (Dec 11).** `tools/nas-cargo.sh <cargo arguments>` runs cargo inside the official Rust image, pinned to the version in `engine/rust-toolchain.toml`. Each run is a new container, removed when it ends. It runs as `agent`, not root. It can touch two places: `engine/` in the repo, and `~/.cache/atlas-desktop-client/` in `agent`'s home, which holds downloaded crates and all build output. So nothing built on the NAS lands in the repo folder, and a Mac build from the same folder never meets Linux files. On the Mac none of this applies: plain `cargo test`.

The container sees nothing else: not the music, not the home folder, not the settings in the shell. To let it read music, name a folder: `ATLAS_MUSIC_DIR=/mnt/Main/media/Music/library tools/nas-cargo.sh run --release -- verify /music/<artist>/<album>/<file>`. The folder appears inside as `/music`, read-only, and for that run the container has no network at all.

For a long run over many files, build once (`tools/nas-cargo.sh build --release`), copy `~/.cache/atlas-desktop-client/target/release/audio-probe` to another folder under `~/.cache/atlas-desktop-client/`, and run that copy in the same image. `cargo run` builds again whenever the source has changed, so editing during a long run breaks the rest of it. (That happened on Dec 11.) The check of the whole library takes about 12 minutes, six files at a time.

**The check for the Mac and for Windows (Dec 11).** `tools/nas-check-targets.sh` type-checks the engine, tests included, for an Apple-silicon Mac and for Windows, in the same kind of throwaway container. Another system can be named: `tools/nas-check-targets.sh x86_64-apple-darwin` is an Intel Mac, and passed on Dec 11. It checks that the code is well-formed and fits the libraries it calls, cpal and through it Apple's and Microsoft's sound interfaces. It links nothing, runs nothing, and proves nothing about sound. The Navidrome client is left out of this check, because its HTTPS library needs a C compiler for the target. The script keeps two more folders under `~/.cache/atlas-desktop-client/`: `rustup` (Rust's own files for the two systems, about 420 MB, fetched on the first run) and `target-cross` (what the check builds). Both can be deleted.

The NAS never plays to the Scarlett and never builds the Mac app. Those stay on the Mac. (The NAS does have onboard audio. It is not used.)

### On the Mac (to check with Joey, nothing assumed)

The steps are in `docs/MAC-TEST.md`. It asks for these before anything is run:

- Whether Rust is installed (`cargo --version`), and whether Apple's command line tools are (Atlas's README had him install them).
- How the repo gets there. The `documents` share mounts on the Mac; building straight on a network share is slow, so `docs/MAC-TEST.md` has Joey clone from the share into a local folder, and pull from it later. That is a way to get the code, not a backup: neither repo has a git remote today (section 10, F7).
- The Mac's chip and macOS version, and which Scarlett Solo generation (the 4th has Loopback). **Answered in part, Dec 11:** Apple silicon (M5), macOS 27.3 RC1. The Scarlett's generation is still open.

---

## 10. Problems found in the review (nothing fixed yet)

Joey's instruction for this review (Dec 10): change nothing in `atlas/`, list the problems, ask before fixing any. So this is a list, not a record of fixes. Nothing here has been touched.

**How they were found.** Three reviewers each read one part in full: `server/atlas.py`, everything under `doctor/` with the plugins and the cover script, and everything under `app/`. Then each serious finding got a second look, either from a second reader whose job was to disprove it, or from Claude reading the lines directly.

**How to read the marks.**

- **✔ checked twice**: two independent readings of the code agree.
- **• reported once**: one reviewer found it; the second look was cut off by a usage limit on Dec 10. Likely right, not yet double-checked.

Groups A to G come from reading code. Nothing was run against the live system to make a problem happen. Group H is different: it comes from running `verify` and the reference decoder over the library's files, read-only. Line numbers are for commit `c6f390a`.

### What matters most

Five to look at first, in this order:

1. **C1**: the Inbox can send the wrong release when importing. It writes tags and moves music.
2. **B1**: a trashed download, if restored, lands in the library without any check.
3. **B2**: replacing an album can drop its stars, ratings, play counts and playlist entries in Navidrome.
4. **A2**: one failed read of Navidrome's database makes Atlas publish zero plays and no Navidrome album ids for a day. The desktop app will lean on those ids.
5. **A3**: the contact email is printed in Atlas's log at every start and sent to services other than MusicBrainz.

No finding leads to music being deleted for good without the 14-day trash in between.

### A. Atlas's server (`server/atlas.py`)

All twelve checked twice.

| # | Weight | What is wrong | When it bites |
| --- | --- | --- | --- |
| A1 | medium | **A MusicBrainz outage can stall a build for many hours.** `mb_cached` (lines 475 to 500) tries each failing lookup four times with waits, logs nothing for most errors, and never gives up. The budget is 2,000 lookups per build | Cached credits all go stale together after 120 days. If MusicBrainz is down that night, the build holds its lock for 17 hours or more, and imports don't reach the Library |
| A2 | medium | **A failed Navidrome read publishes zeros.** `read_navidrome` sets an `ok` flag that nothing reads (lines 360 to 384). If the database file is missing or unreadable, the build still succeeds | Every play count is 0, every album's Navidrome id is empty, and moods are gone, until the next good build |
| A3 | medium | **The contact email goes further than the rules allow.** The start-up log line (3422) prints the full User-Agent, which carries the contact. The same User-Agent goes to every outside service: Deezer's search and image hosts, Wikidata, Wikimedia, ListenBrainz and the Cover Art Archive, not only MusicBrainz | Every start writes the address into the container log, which the tour tells Joey to paste. Deezer, a commercial service, gets the address with artist and song names |
| A4 | medium | **No time limit on AudioMuse's database queries** (lines 414 and 447). Only connecting has one | AudioMuse holds a lock during an update: the build hangs for good, holding its lock. The clustering check can also open a new connection per poll |
| A5 | medium | **Covers can show stale for a week.** A thumbnail keeps its name (`a12-720.webp`) when its content changes, and is served with a 7-day cache. It is also written in place, not through a temp file | "Use this cover" in Doctor, or a new album that reuses a removed album's number, shows the old cover. A client should revalidate covers, not trust the name |
| A6 | low | **A quick Undo leaves an orphan in deepcrate.** `dc_sync` sends an item, then saves its id; an Undo in between has no id to delete | A playlist's "wish all" followed by Undo: deepcrate downloads something nobody wants |
| A7 | low | **An unexpected error closes the connection with no answer.** `do_GET` and `do_POST` have no catch-all; `save_settings` doesn't check the body is an object | A client must treat a dropped connection as a server error |
| A8 | low | **The library and the listens can come from different builds.** They are two requests joined by row position | A build lands between the two: every listen points at the wrong song. Their ETags share a tag, so a client can compare them |
| A9 | low | **A build killed by a restart isn't retried.** The start time of the last build is restored after a restart, so the watcher thinks beets hasn't changed | A release that restarts Atlas mid-build: the new import waits for the next beets change or the nightly build |
| A10 | low | **`settings.json` has no lock and loads leniently.** An unreadable file loads as empty and the next save writes that back | The contact and the deepcrate off switch are lost; deepcrate switches itself back on. `wants.json` has the guard; settings doesn't |
| A11 | low | **One malformed AudioMuse row fails the whole build** (line 425, outside the `try`) | Every build fails until the row is gone |
| A12 | low | **Two narrow gaps in request checks.** `Origin: null` passes the same-site check when two other headers are absent; a `Content-Length` of exactly -1 reads past the size cap | Hard to reach through Tailscale; worth closing |

Reported once, lower weight: a bad night for MusicBrainz or Wikidata hides people's photos for 30 days; three files are written in place where a crash could leave them cut short; the caches (`mbsearch/`, `caa/`, `lineage/`, covers of removed albums) are never pruned; build-time lookups ignore the `ATLAS_MB_URL` override; raw error text (database host, file paths, no passwords) reaches `/api/status`; some dead code (`mb_two_fields`' unused parameter, unread keys in `match.json`, one-time migrations that still run).

**Done well:** state files go through a temp file and a rename; the wishlist has one lock and refuses to overwrite a file it can't read; paths are checked before anything is served; every outside call has a timeout; one shared gate keeps MusicBrainz to a request a second; deepcrate's password never leaves the server.

### B. Library Doctor (`doctor/`)

| # | Weight | Check | What is wrong | When it bites |
| --- | --- | --- | --- | --- |
| B1 | medium | ✔ | **Restoring a trashed download puts it straight into the library.** Trashing a held or stuck download (`doctor_intake.py` 484 and 533) puts it in the library's trash marked as a library batch. Restore (`doctor_inbox.py` 608 to 656) moves such a batch to `<library>/<folder>/` and adds it to beets from its raw tags | A download held for damaged files is trashed, then restored from Inbox → Trash. It skips quarantine, the Inbox and matching |
| B2 | medium | ✔ | **Replace removes the album's Navidrome entries before the new files arrive.** `run_import` trashes the old copy and wakes the Navidrome cleanup at once (line 773), before the import starts. The cleanup rescans and deletes the "missing" entries for those paths (`nd_sync`, `library_doctor.py` 746 to 765). Doctor's own page says those entries are what let play counts survive a file coming back | "Replace the copy you have" on a starred album in playlists: the new files arrive as new songs. The same for Delete album, then Restore. Whether the import ever wins the race was not tested |
| B3 | medium | • | **Intake moves a folder without checking it is still the folder it checked.** It checks the files it listed at the start, then moves the whole folder | A second disc arrives during the decode: its files reach the Inbox unchecked. During a copy across datasets, late files are deleted with the source |
| B4 | low | • | Undo isn't refused on the server for a merged import; only the page hides the button | A hand-made request, or a click in the seconds before a merge finishes, moves the original album out of the library |
| B5 | low | • | Replace with several albums in one folder trashes every old copy up front and restores them only if the whole import fails | One album imports, one is skipped: the skipped album's old copy stays in the trash |
| B6 | low | • | Restoring one trashed song makes a second, one-song album; every restore gives new beets ids | "It's fine" entries, reports and English-name suggestions for the old id go stale |
| B7 | low | • | One bad "Disc" folder blocks the whole intake queue: the nesting step is outside the `try` | Every later download waits |
| B8 | low | • | The copy being kept isn't re-checked before the others are trashed | Two conflicting clicks on one duplicate group, back to back: both copies end up in the trash |
| B9 | low | • | A search that starts with a dash (an artist named "-M-") breaks the lookup | "beets stopped without an answer" |
| B10 | low | • | Songs merged into an album don't get the album's English name | |
| B11 | low | • | `ignore.json` and `nd-pending.json` are written in place; a read error counts as an empty list | A crash mid-write loses every "It's fine" |
| B12 | low | ✔ for the first part | **Doctor listens on every interface** (line 3634), though `docs/nas.md` says 127.0.0.1. It hands its write token to anyone who asks for `/api/state`, and error pages show full tracebacks | Whether port 8020 is reachable from outside the containers depends on the TrueNAS app's network settings; not checked |
| B13 | low | • | Job results are labelled from the first words of the message | "You have more than one copy…" is stored as done; "Nothing could be added…" as failed though the import happened |

Reported once, lower weight: the nightly fill-in waits on its child with no limit; the job queue lives in memory, so a restart mid-replace leaves the old copy in the trash with no history record; albums without MusicBrainz ids are matched by title with brackets stripped, so a studio album and its "(Live)" namesake can count as duplicates.

**Done well:** every subprocess is an argument list, never a shell string; removal is always a move to a dated trash batch with a 14-day clock; replace is trash-first with automatic restore when the import fails; moves across datasets are staged, size-checked and never chmod; the lyrics module is pure functions with escaping and a checked song id.

### C. Atlas's front end (`app/`)

The first three share one cause. A page's `render` gets the same `<main>` element every time, and only its contents are replaced. A listener that a page adds to that element with `addEventListener` stays after the page is left, unless the page's cleanup removes it. Three pages don't. `lyrics.js` shows the right pattern (it removes its listener).

| # | Weight | Check | What is wrong | When it bites |
| --- | --- | --- | --- | --- |
| C1 | high | ✔ | **The Inbox can import a folder as another folder's release.** Each visit to an Inbox page adds four more listeners (`inbox.js` 281 to 301); the cleanup only clears a flag the handlers don't check. A stale listener from folder K1 records a pick made in folder K2 under K1's name. Doctor checks only that the pick looks like an id | Open folder K1, go back, open K2, choose a different match in K2, return to K1, press Import. K1's files are tagged and filed as K2's album. On K1 the only hint is that no match looks selected. Typing in "Edit tags" leaks across folders the same way |
| C2 | medium | ✔ | **Wishlist buttons act twice from the second visit on** (`pages.js` 552 to 576; the cleanup at 597 to 602 removes only the bus and the poll). The reviewer rated this high | Hold flips and flips back; the deepcrate switch does the same; Got and Try again are sent twice; Remove's second run throws |
| C3 | medium | ✔ | **A playlist page keeps acting for the playlist opened before it** (`playlists.js` 179 to 191). The reviewer rated this high | Open playlist A, then B, press "+ Wishlist" on a row in B: the same row number of A also goes on the wishlist, which is a real request and can start a real download |
| C4 | medium | ✔ | **File names are put into the page unescaped** on Doctor's leftover-folders list (`doctor.js` 489: `l.files.join(', ')`). Everything beside it is escaped, and Doctor's own page escapes the same value | A file whose name is an HTML tag, left alone in a library folder, would run as script in Atlas, with Doctor's write token within reach. It needs such a file to get into the library first, which the normal import path doesn't do |
| C5 | medium | • | A pop opened right after another closes is emptied 180 ms later by the first one's closing animation (`core.js` 271 to 275) | Two Delete buttons pressed in a row |
| C6 | medium | • | On touch, a tap is swallowed after panning the connections tree (`connections.js` 750) | The next tap on a bubble does nothing |
| C7 | low | • | Stats shows "since Invalid Date" and bars of no height when there are no listens or the listens didn't load. History handles the same case properly | |
| C8 | low | ✔ | **The 404 page asks for a theme that no longer exists** (`404.html` line 2: `data-time="midnight"`). The stylesheet has only `void` and `paper` | The page's colours are undefined |
| C9 | low | • | The sheet says it is a modal dialog but doesn't keep focus inside; `/` opens Search over an open sheet | A half-written report is replaced |
| C10 | low | ✔ | Doctor and Inbox leave `main.onclick` set after they are left (`doctor.js` 697, `inbox.js` 302) | Harmless today because no other page uses the same attribute names. A future page that did would fire Doctor actions |
| C11 | low | • | Two timers on Explore aren't cleared and can fire on a sky that is gone | |

Dead code: `connections.js` 123 (`const focusId = null` makes two blocks unreachable); a few CSS rules and keyframes left from before the redesign.

**Done well:** one escaping helper used almost everywhere; pages that own canvases and observers tear them down fully; optimistic updates with rollback and Undo; an error boundary around every page; reduced motion honoured in CSS and JavaScript; the lyrics component pinned by hash with its network access removed.

**For the desktop client:** C1, C2, C3 and C10 have the same cause. Any page code copied from Atlas must remove what it adds to the shared element, or be given a fresh element per page.

### D. The desktop client's starter files

| # | Where | What is wrong | What is true |
| --- | --- | --- | --- |
| D1 | `CLAUDE.md` line 25, `docs/PLAN.md` line 34 | Both say Atlas has URL focus links `?artist= ?album= ?person=` | ✔ They don't exist, in the code or in the repo's history. Atlas's links are hash routes (section 7) |
| D2 | `CLAUDE.md` line 25; `docs/PLAN.md` "Where the work happens" | The Atlas repo is given as `~/Code/atlas`; the plan says the code lives on the Mac | Both repos are on the NAS under `/mnt/Main/documents/code/atlas_app/`. `CLAUDE.md` says so itself four lines later |
| D3 | `design/components/bundle.css` line 1 | Loads IBM Plex Sans, IBM Plex Mono and Barlow Condensed from Google Fonts | Atlas's rule is that nothing loads from the internet, and the app would call Google at every start. The Plex files are in `atlas/app/fonts/` with their licence, free to copy in |
| D4 | `CLAUDE.md` "Where things live" and "Tests" | "The NAS can write and test the Rust… code" and "`cargo test` for the engine" | The NAS has no Rust and no C compiler (section 9). True only after question 1 in section 11 is answered |
| D5 | `docs/PLAN.md`, the release-types row | "beets already writes MusicBrainz release types (Album, EP, Single, plus Mixtape/Street, Live, Compilation); Navidrome passes them on" | Album, EP and Single are in `albumtype` (and Compilation, for one album). Live and Mixtape/Street, and Compilation for the other albums, are only in `albumtypes`, which nothing in Atlas reads. What Navidrome passes on has not been checked |
| D6 | `docs/PLAN.md`, key and BPM mixing | "Uses the BPM and key tags" | BPM covers nearly every song. Key is on 53 of 4,306, and nothing writes it |
| D7 | `docs/PLAN.md` decisions 1; `TODO.md` | The plan still asks "similar to what?" about the background; `TODO.md` asks to confirm the moodboard's top-left tile; the design README already assumes it | One question, asked three ways (section 11, question 5) |
| D8 | `design/README.md` | Says the moodboard is "in Assets" | It is `design/moodboard.jpg` |
| D9 | `KICKOFF.md` | The kickoff prompt | Done. It can go |
| D10 | `docs/PHASE0.md`, the `--hog` flag | A flag to try hog mode for comparison | Fine as a plan, but cpal has no hog mode, so this one flag needs CoreAudio code of our own even on rung 1. It can wait until the comparison is wanted. Dec 11: `play` was built without it |

### E. Atlas's instructions and notes that have drifted

| # | Where | Says | True today |
| --- | --- | --- | --- |
| E1 | `CLAUDE.md` line 45; `docs/tour.md` (eight commands, a table row and the Mac path); `.impeccable/live/roots.json` | The repo is at `/mnt/Main/documents/code/atlas` | It moved to `/mnt/Main/documents/code/atlas_app/atlas`. The tour's commands fail as written |
| E2 | `README.md` | Setup on the Mac: `~/Code/atlas`, a backup remote on the media share | The repo is on the NAS and has no remote (`CLAUDE.md` says so) |
| E3 | `TODO.md` | "As of Dec 4" | The header says Dec 4, 39 recorded installs ago. The file was last edited Dec 6. Still open by its own account: damaged FLACs (6), slskd leftovers (8), the other beets scripts (9), the Spotify and Apple imports (10, 11) |
| E4 | `docs/nas.md` line 23 | Doctor listens on 127.0.0.1:8020 | The code binds every interface (B12) |
| E5 | `docs/nas.md` line 34, `docs/tour.md` line 30 and its folder table | Five deployed files (six in the tour's folder table, which has `genrecap.py`) | `deploy/targets.json` deploys nine: also `doctor_lyrics.py`, both plugins and `animated_cover.py` |
| E6 | `app/js/real.js` header comment | Album columns up to 15, track columns up to 10 | The code reads album 16 and 17 and track 11 |
| E7 | `docs/nas.md` lines 27 and 41 | Atlas reads AudioMuse's `map_projection_data`; `settings.json` holds two things | The code never queries that table; `settings.json` also holds `deepcrate_off` |
| E8 | `docs/tour.md` line 105 | "`dis` in the album files" | There have been no per-album files since 0.6.24 |
| E9 | `CLAUDE.md` lines 110 to 111 | "A merge has no Undo" | Only the page enforces that (B4) |
| E10 | `CLAUDE.md` Design line | "dark by default (some Atlas pages have their own brighter themes)" | Two grounds, `void` and `paper`, as the same file says further down |
| E11 | `docs/history/spotify1-NOTES.md`, `apple1-NOTES.md` | The exports are in `/mnt/Main/documents/code/` | They moved into `/mnt/Main/documents/code/streaming_imports/` |
| E12 | Docstrings in `doctor_inbox.py`, `doctor_intake.py`, `atlas.py` | Versions 2.8 and 2.2.1; "Atlas only reads" | 2.9.0 and 2.5; Atlas also writes to deepcrate |

### F. Housekeeping

| # | What | Note |
| --- | --- | --- |
| F1 | **Work in `atlas/` that is not committed:** `tools/lb_import.py`, `tools/apple_export.py`, `tests/test_lb_import.py`, and `data/` (which holds `apple-listens.json`, 2.8 MB of listening history) | The test isn't in `tests/run.py`. `data/` isn't in `.gitignore`, so a careless `git add -A` would commit personal data. `.claude/` and `.impeccable/` are untracked too |
| F2 | `/mnt/Main/home/agent/agent/claude/.credentials.json` is readable by every user on the NAS by its mode bits | Not opened. Worth tightening |
| F3 | `/mnt/Main/documents/code/streaming_imports/` holds the raw Spotify and Apple exports, including payment, address and identity files, beside an old `atlas-repo.tgz` | Not opened. It is in no repo; keep it that way |
| F4 | `agent` has `sudo` without a password | Atlas's release loop depends on it. Worth knowing that anything running as `agent` has the whole NAS |
| F5 | What the review itself read from the live system | The beets `config.yaml` and `library.db` (read-only, counts only), and whether `settings.json` has a contact (yes; not printed). A throwaway copy of `library.db` was made in the session's scratch folder for the counts in sections 5 and 8, and deleted |
| F6 | What the review itself wrote | An empty test file in each repo folder, removed at once. `python3 tests/run.py` rebuilt `atlas/dist-nas/` (ignored by git) before the "change nothing" instruction arrived; it is byte-identical to the installed app |
| F7 | **The client repo has one copy and no backup.** Neither repo has a git remote. Atlas is covered another way: every release saves a copy of its repo on the NAS. The client has no releases, so nothing saves it. Whether the `documents` share is snapshotted has not been checked | The plan asked for a backup remote on the media share. Worth setting up before real code lands (section 11, question 9) |

### G. The release tools (`deploy/`)

Read once, by Claude: `make_release.py`, `mark_installed.py`, and the install and rollback scripts every package carries.

| # | Weight | What is wrong | When it bites |
| --- | --- | --- | --- |
| G1 | medium | **Every release since Dec 7 was built with `--allow-dirty`**, a flag `make_release.py` calls "for tests only". 31 of the 50 release records say `dirty: true`: all of them from `engtitles1` (Dec 7, 17:38) to `history1`. The tool refuses to build when `git status` shows anything, and untracked files count. `data/apple-listens.json` appeared at 17:35 that day, then `.claude/` and `.impeccable/` (F1) | The guard "the package must match a commit" has been off for 31 releases. An uncommitted edit to a deployed file would ship without anyone noticing, and the repo copy saved on the NAS with each release would not contain it. Nothing suggests that has happened |
| G2 | medium | **The release tool can't run plain git where the repo is now.** As `agent`, `git` in `atlas/` stops with "dubious ownership" unless told the folder is safe. `make_release.py` calls plain `git`, so its first step would stop with "not a git repository". How earlier sessions got past this is not recorded | The next Atlas release, at its first command. To check before one is needed |
| G3 | low | **`Done:` doesn't mean healthy.** The check before installing is that the new files parse. After the restart the installer asks Atlas and Doctor for their versions and prints `Done:` whatever they answer, including "no answer yet" | A file that parses but fails when it starts: the install "succeeds" and `mark_installed.py` records it. Reading the two version lines above `Done:` is the real check |
| G4 | low | Stale wording: `mark_installed.py` asks "was it made… on this Mac?"; `make_release.py` points at Finder and `/Volumes/media` | |

**Done well:** nothing is changed until every file on the NAS matches the record, the package matches its checksums, the containers are running and their Python can parse the new code. The backup is checked against the original before anything is replaced. Any failure after that puts everything back. A rollback refuses if a later release changed the same files. All of it is tested end to end on a pretend NAS (35 checks, passing).

### H. The library's files (found Dec 11 by `verify`; nothing changed)

Not code, and not found by reading: `verify` and the reference decoder were run over the files, read-only. The same rule holds: listed, not touched. The numbers and the detail are in section 8, "What the library check found".

| # | How bad | What | What it means |
| --- | --- | --- | --- |
| H1 | low | **153 FLAC files have bytes after their audio** (93 Portugal. The Man, 60 Cosmo Sheldrake). The audio is whole and matches its checksum | The reference decoder fails them, and so would any check built on it. A player that doesn't guard against it (Symphonia, by itself) drops the last block of each. The desktop engine now guards. Cleaning the files would mean rewriting them: ask first |
| H2 | low | **9 FLAC files end in zero bytes**, up to 1.3 MB | Harmless to play. The reference decoder fails them |
| H3 | medium | **One file is damaged in the middle and has no checksum**: Current Joys, Wild Heart, track 08 | It plays, and no frame is missing by count. Nothing can prove the audio is right. A fresh copy would settle it |
| H4 | low | **836 library FLAC files carry no checksum** | Damage inside a block is still caught, because each block has its own check, and a missing block shows in the count of frames. What can't be shown is that the blocks decode to the samples the encoder was given. Nothing to fix; worth knowing when a file sounds wrong |
| H5 | to check | **Atlas's `damaged.txt` lists 49 files, and the 38 still in the library pass both decoders** | Either they were replaced since Nov 27 and the list is stale, or the list was made by a stricter test. Atlas's `TODO.md` item 6 plans work from this list |
| H6 | low | **Doctor's trash holds 254 FLAC files**, 10 of them cut short or damaged | As expected for a trash folder. Listed only because the check read them |

### Not reviewed yet

Cut off by the usage limit on Dec 10, and still owed:

- **The second look** at every finding marked "•" above.
- **The rest of the tools:** `deploy/nashash.py`, the compare half of `deploy/fingerprint.py`, `tools/nas-check.sh`, and the four import tools beyond their headers (`tools/spotify_import.py`, `apple_import.py`, `apple_export.py`, `lb_import.py`). The first two import tools only read and report. `lb_import.py` sends listens to ListenBrainz and has been used (its log is dated Dec 7); it is one of the uncommitted files.
- **The tests themselves** were run, not read.

**What the fact-check of this file could not reach:**

- The running system: containers, ports, the Tailscale setup, the deployed copies. Sections 3 and 4 were checked against Atlas's docs and release record, not the live NAS.
- The web facts in section 8 (cpal, the `wasapi` crate, the OpenSubsonic spec). They were read once on Dec 10 and not read again.
- Navidrome's own behaviour for the calls in section 7 that Atlas and Doctor never make.

---

## 11. Open questions for Joey

In the order they block work.

1. **Answered Dec 10: Rust builds and tests on the NAS in a throwaway Docker container.** Set up as `tools/nas-cargo.sh` (section 9).
2. **Which Scarlett Solo, and which Mac?** **Answered in part, Dec 11:** the Mac is an M5 on macOS 27.3 RC1, and the first runs are on AirPods Max over USB-C (48 kHz, 2 channels, 32-bit float in Audio MIDI Setup). **Still open:** the generation of the Scarlett (the 4th has Loopback, which lets bit-perfect be proven by recording), and whether Rust is already on the Mac. The Scarlett is needed for the change-of-rate test.
3. **Windows from day one, or after the Mac build?** Joey's first message in the Dec 10 session says "a Windows and MacOS client". The plan still lists this as open. It decides whether Phase 0 includes the WASAPI probe. The plan's Windows build comes from GitHub Actions or a Windows machine. GitHub Actions would mean putting the code on GitHub, which is Joey's call.
4. **The app's name.** **Answered Dec 11: `Atlas`,** the same as the web app. Joey: "Atlas is fine, that's the goal." "Project ATLAS" in Joey's first message on Dec 10; the repo says "working name". If the app is called Atlas, the web app and the player share a name: fine, or does one get a second word? The name also sets the client name Navidrome shows in its Players list and the link scheme (`atlas-player://` in the plan).
5. **The now-playing backdrop.** `TODO.md` asks to confirm it is the moodboard's top-left tile (the full-window blurred cover). The design README already assumes so; `docs/PLAN.md` still lists it as unanswered.
6. **The five recordings in `design/`.** Kept out of git because they are 63 MB. Say if they should go in, or what each one shows, since the NAS can't play them.
7. **Which review problems to fix** (section 10), and in which order. Nothing has been touched.
8. **The Atlas panel: Atlas's own pages, or a panel the app draws?** Atlas's pages in a window are quick, but they bring their own menu, a different black, and white pages (section 7). A panel drawn by the app matches the design system and is more work. Phase 4.
9. **Where does the client repo's backup live, and how does the Mac get the code?** Neither repo has a remote (section 10, F7). A bare repo on a share the Mac can mount would do both.
10. **The 163 library files that are not clean** (section 10, H1 to H3). Leave them, since the engine copes? Have the extra bytes taken off (that rewrites 162 files; ask-first under Atlas's rules)? Get a fresh copy of the one damaged in the middle?
11. **Tell Symphonia's authors?** Several of its habits cost audio or hide damage (section 8). A bug report is public and would carry no detail of the library. Joey's call.

---

## 12. Words used here

| Word | Meaning |
| --- | --- |
| Atlas | The companion web app at `/atlas/`. Also, since Dec 10, the project name for the desktop player |
| Library Doctor, Doctor | The service that checks the library's health, checks downloads, runs imports and answers "what is playing" and lyrics for Atlas |
| The Inbox, Review | The same place: the folder `/music/review`, shown in Atlas as the Inbox |
| Intake | Doctor's check of each download (decode plus FLAC checksum) before it reaches the Inbox |
| beets | The tagger and library database. The one writer of tags |
| Navidrome | The music server. Speaks the Subsonic and OpenSubsonic APIs |
| nd-lyrics | The Navidrome plugin that finds word-timed lyrics |
| Narjo | The phone player Joey uses |
| Feishin, Cider | The desktop players ATLAS replaces. Feature lists only |
| slskd, deepcrate | The Soulseek client, and the tool that drives it from wishlists |
| AudioMuse | Sound analysis: the fingerprints behind the sound map and the mood playlists |
| The Scarlett | Focusrite Scarlett Solo, the USB audio interface the music plays through |
| Bit-perfect | The samples in the file reach the device unchanged: no resampling, no volume scaling, no mixing |
| Frame | One sample for each channel at one moment. A second of CD sound is 44,100 frames |
| Block | A FLAC file stores its audio in blocks, most often 4,096 frames each. Every block carries its number and a check of its own bytes. FLAC's own papers call a block a "frame" |
| A block's check | A 16-bit number at the end of every FLAC block, worked out from the block's bytes (a CRC). When it does not fit, the block is damaged. A damaged block still fits by chance one time in 65,536 |
| Checksum (of the samples) | An MD5 of all the decoded samples, which the encoder keeps in the FLAC file's header. When the decoded samples give the same MD5, the decode is exact. Some files carry none |
| md5 (of the bytes) | An MD5 of the file's bytes as they were read. Two copies with the same md5 are the same file |
| The reference decoder | `flac`, the program from the people who define the format. `flac -t` tests a file |
| ID3 tag | Song facts in the MP3 style. An ID3v2 tag sits in front of a file. An ID3v1 tag is 128 bytes at the end, starting with the letters TAG. Neither belongs in a FLAC file, but some programs add them |
| Symphonia | The Rust library that decodes the audio |
| `audio-probe`, `verify` | The Phase 0 command-line tool in `engine/`, and its command that decodes a file and says whether the decode is proven exact |
| Debug build, release build | Two ways Rust builds a program. A debug build (`cargo test`, `cargo run`) stops with a crash when a sum overflows. A release build lets it wrap around |
| Gap | In `play`: silence the device was given between music and more music, because no samples were ready for it. Counted, and said at the end of a run |
| Overload | The device's own word that it fell behind: one round of its work ran late. It can be heard as a click or a gap. Counted apart from gaps, only while music is going out, and said at the end of a run |
| Hog mode | CoreAudio's exclusive access to a device. mpv needs it for bit-perfect; it fails with the Scarlett |
| Nominal sample rate | The rate a CoreAudio device is set to run at; what Audio MIDI Setup shows as Format |
| Audio Lab | The mode where the engine changes the sound on purpose: EQ, headphone correction, spatial, crossfade |
| FormatReadout | The small readout that shows the mode, the file's format and the device's rate |
| A release (Atlas) | A named package (`history1`, `live4`…) that puts changed files on the NAS with a checksum guard, a backup and a rollback script |
| The tailnet | Joey's Tailscale network. The only way to reach any of this |
