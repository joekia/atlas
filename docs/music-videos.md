# Music videos: handoff to the Atlas session

Written Dec 23, 2026 by the session that builds the desktop app (`../atlas_desktop_client`). Steps 2 to 4 were built and
installed the same day (musicvid1). Joey wants no YouTube player, so steps 5 and 6 are off. Step 7 is Vidarr: see "How the folder is filled". Nothing is built in the desktop app yet. Every fact below was checked that day unless it says otherwise.

## The job

Joey, Dec 23: "also add Apple Music like music video integration that will be supplied through ATLAS web", and later: "I'm
going to head the Music Video idea off to Atlas Web session, not here."

- **This session (Atlas):** know which song has a video, hand it over, and show it on Atlas's own pages.
- **The desktop session:** a Video key on Now playing, once Atlas answers. It needs only what is under "What the app needs".

**Ask Joey first, before building.** He was asked twice and has not answered: when a song has no video file, should YouTube's
own player open, or should there be no video? YouTube finds far more, but Google sees what he watches, and his rule is
"nothing that sells or mines his data". Everything except steps 5 and 6 is the same either way, so start there.

## Where videos can come from

Eight songs were tried, mostly well-known: All My Friends, Stressed Out, Call Me What You Like (Lovejoy),
D>E>A>T>H>M>E>T>A>L (Panchiko), No Surprises, Feel Good Inc., The Less I Know The Better, Around the World.

| Source | Found | Good | Bad |
|---|---|---|---|
| **His own files** | not tried | Best picture, no ads, nothing leaves home | Somebody has to collect them |
| **YouTube's player** | 6 of 8 | Free, whole videos | Ads, Google sees it, 2 of the 6 were fan uploads |
| **Apple's previews** | 5 of 8 | Free, not locked, up to 1920 px wide | 30 seconds only |
| **Apple's whole videos** | not tried | The closest to Apple Music | Locked to Apple's players, and a developer membership is $99 a year: out |

- Neither YouTube nor Apple had Lovejoy or Panchiko.
- **Apple's previews:** `https://itunes.apple.com/search?entity=musicVideo&term=ARTIST+TITLE`, field `previewUrl`, an MP4 of
  7 to 19 MB. About 20 questions a minute. Some are 640 px wide, some 1920: the file's name says which.
- **YouTube's id for a song:** TheAudioDB, `searchtrack.php?s=ARTIST&t=TITLE`, field `strMusicVid`, with its free key `123`.
  Reported at 30 questions a minute (not checked at the source). Whether a video may play elsewhere:
  `https://www.youtube.com/oembed?format=json&url=...`. That also gives the channel's name, which tells an official upload
  from a fan's. MusicBrainz has a few as well, but turned most of these questions away that day (503).
- **Downloading from YouTube** is against its terms ("not allowed to access, reproduce, download"), and its developer rules
  forbid storing copies. The desktop session advised Joey to leave it out. Atlas should not do it by itself.

## Filling the folder

Joey asked "is there a rarr app?". There is, and he already runs what they lean on: Prowlarr, Lidarr, Radarr, Sonarr and
qBittorrent. Their pages and one script were read. **None of these was installed or tried.**

| App | Gets videos from | Standing |
|---|---|---|
| [Vidarr](https://github.com/chese79/Vidarr) | YouTube first, then indexers with qBittorrent or SABnzbd | 16 stars, since August 2026, nearly all by one person. Reads artists from Navidrome |
| [MVidarr](https://github.com/prefect421/mvidarr) | YouTube | 48 stars, busy, needs MariaDB and Redis |
| [Fuzzbin](https://github.com/asotbz/Fuzzbin) | YouTube, and files that are there | 0 stars, busy |
| [arr-scripts](https://github.com/RandomNinjaAtk/arr-scripts), `lidarr/Video.service.bash` | IMVDb for which video, yt-dlp to get it | 1,499 stars, runs inside Lidarr |

- All four mainly download from YouTube, with the trouble above. Not known: whether Vidarr can be told to skip YouTube, and
  whether his indexers have music videos.
- None of them knows Soulseek. Atlas does: its search can look for video files too. A search, a look into a folder and a Get
  stay Joey's to press.
- **So Atlas reads a plain folder and does not care who filled it.** Vidarr is young. If it stops, nothing breaks.
- Installing any of them changes TrueNAS: ask Joey first.

## What is on the NAS

- **The folder: `/mnt/Main/media/Music/videos`** (made Dec 23 with Joey's yes, empty).
  - Atlas already sees it as `/music/videos`, read-only: its container has all of `media/Music`. No app needs changing.
  - Navidrome does not: it only has `media/Music/library`. That matters, because it could take an `.mp4` for a song.
  - qBittorrent, Radarr and Plex see all of `/mnt/Main/media`. Lidarr sees `media/Music`.
  - Never chmod under Music.
- **Atlas can run ffmpeg after all:** the standalone one at `/config/beets/bin/ffmpeg` (`FFMPEG` in `server/atlas.py`, used
  for the animated covers). So an MKV could be repacked by Atlas into its own folder. Not built: an MKV is listed as left
  over. Length and size are read out of the MP4's own header.
- **What plays:** MP4 with H.264 or HEVC and AAC is safe in Safari and in the desktop app (both WebKit). Many shared videos
  are MKV and will not play. Repacking an MKV that holds H.264 is quick and loses nothing.
- **Already there to build on, in `server/atlas.py`:** `send_part` (a file or a part of it, `Range`), `look` (the artists'
  videos), `norm_title`, and the once-a-build background run in `looks_run`.
- `send_part` always sends `Referrer-Policy: no-referrer`. Fine for files, wrong for the YouTube page (below).

## What the app needs

**Answered since musicvid1 (server 0.6.57, Dec 23): the desktop session can start its half.** `server/atlas_videos.py`:

- `GET api/videos` → `{mark, songs: {"<Navidrome song id>": "file"}, left: [{name, why}]}`. All of them at once. `mark`
  changes when a song gets another video, and is "" when no song has one. `left` is every file that isn't used, and why.
  `?by=t` gives Atlas's own song keys instead (its web pages use those).
- `GET api/video/<song id>` → `{file: {name, called, seconds, width, height} or null, tube: null}`. `called` is the file's
  own name, to show; `name` is its address. 404 when the song isn't in the library.
- `GET videos/<name>` → the file as `video/mp4`, with `Range`. The name changes when the file does, so it can be kept.
- `GET videos/<name without .mp4>.jpg` → a still of it, `image/jpeg`, at most 960 px wide, made beforehand (0.6.62). 404
  while there is none.
- `POST api/video` `{action: "wrong", song, which: "file", name}` → answers like `GET api/video`, with the next best file or
  none. It counts for that recording on every album it is on. `{action: "right", ...}` with the same fields is the undo.
- `tube` is always null and there is no `tube/<id>` page: Joey said "No YouTube" (Dec 23). A song without a file has no video.

The app reaches Atlas at `https://music.tail37e969.ts.net/atlas/` (or `100.100.152.72`), never at a LAN address, and its pages
are never given a sign-in. Its Rust side fetches files and hands them to the page.

## Rules that decide the design

1. **YouTube only through its own player, and only after a press.** Nothing of YouTube's loads before that, not even a
   thumbnail from its servers. Use `youtube-nocookie.com`.
2. **YouTube refuses a player that does not say where it is** (error 153). In the app the page's own address is not a web
   address, so the player has to sit in Atlas's page `tube/<id>`. That page alone needs
   `Referrer-Policy: strict-origin-when-cross-origin`, a `frame-src` for YouTube, and `frame-ancestors` that let the app in
   (Atlas's say `'self'` now). The app's own rules must allow Atlas's page in a frame: the desktop session does that.
   **Not tried yet, and the riskiest part:** make a bare `tube/<id>` first and have Joey open it in the app.
3. **YouTube's rules:** the player at least 200 px each way, nothing drawn over it, its sound not taken away or replaced, and
   never playing out of sight. So the song pauses and the video plays with its own sound.
4. **His own files have no such limits,** but his lossless song only fits under a video of the same length. Often it does
   not: Apple lists the video of "All My Friends" at 4:19 and 4:27, and the album's song is far longer. Start with the video's
   own sound. The lossless song under it is a later step, only where the lengths agree to a second, and judged by ear.
5. **A wrong video is worse than none.** Match on artist and title with `norm_title`, and leave out what says live, lyric,
   visualizer, cover, remix or making of, unless the song says so too.
6. **What leaves the house:** an artist and a title, nothing else, and no contact address in the User-Agent. Every new place
   that is asked gets a line in `tests/test_contact.py`.
7. **Look and feel, from Joey about other videos:** no hard cuts, no blurry pictures, no bloat. An artist's video behind Now
   playing was "a bit much", so a music video is something he opens, never a background.

## How the folder is filled (Dec 23)

Joey: "The goal is to autopopulate all music videos of the songs, download them from Vidarr, compress them and then when in
use uncompress so they don't take up tons of storage", and, told that Vidarr downloads from YouTube: "yes youtube, apologies i
misread as in playing direct from youtube". So: downloads from YouTube are fine, a YouTube player is not.

- **The app `vidarr`** (TrueNAS custom app, `vidarr/compose.yaml`, pinned to one image). No port is open and no owner account
  was made: only the helper talks to it. It has its own folders in `/mnt/Main/apps/vidarr` and nothing of the music.
  Its API key is in its database: never print it. No Google sign-in, no cookies.
- **The helper `vidarr-fill`** (`vidarr/fill.py`, in the same app and image; the running copy is `/mnt/Main/apps/vidarr/fill/`)
  takes the songs in `atlas/video-want/want.json` one after another, has Vidarr look for each, and moves what comes to
  `/videos` as "Artist/Artist - Title.mp4". What was asked is in `config/fill.json`. Vidarr's own searches are switched off:
  it works by artist and would fetch every video by one, owned or not.
- **Atlas writes that list** (`Videos.want`): songs without a video, the most played first; no remixes, live takes, interludes.
- **Vidarr can't write to the music folder itself:** it does a chmod after each copy, and that folder refuses chmod.
- **The downloader:** the yt-dlp in the image (October) got "403 Forbidden" on every third file. `config/bin/yt-dlp` is the
  project's own current one, brought up to date weekly. `config/xdg/yt-dlp/config` (`vidarr/yt-dlp.conf`)
  has it take H.264 with AAC. Don't write `res:1080` there: it makes 4K the "worst" version, which is the one Vidarr samples.
- **Places to jump to:** YouTube's H.264 marks open GOPs as keyframes, and WebKit gave up when a jump landed there (the same
  spots every time). `true_starts` in the helper takes them out of the file's list; picture and sound stay identical.
- **Which video is a song's** the helper decides itself (`fitting`). Vidarr's search takes only what is called "official
  video", so it missed Radiohead's Creep, reads no Cyrillic, and would take a fan's upload that says it is official.
  Now it has to come from a verified channel or one with the artist's name.
- **The trial (Gorillaz, Dec 23):** 61 songs, 13 videos, by Vidarr's own rule.
- **The whole library** (videofill1): Atlas writes the list, about 4,000 songs, and the helper takes one every half minute.
- **Compressing (measured on Dirty Harry, 4:55, 1080p):** YouTube's H.264 is about 103 MB and plays as it is. Vidarr's own pick
  (VP9, 107 MB) as HEVC: crf 23 107 MB, crf 26 77 MB, 4.5 minutes on 8 cores. Zipping 100 MB of video saves 0.2%.

**Atlas's Videos page** (videopage1, Dec 24) shows how far the helper is, every video, and the songs without one with the day
they are tried again (`GET api/videos/progress`, `Videos.progress`; the page is in `app/js/videos.js`).

## Steps

Each is a release of its own, by the release path in `CLAUDE.md`. 2, 3 and 4 are done, in one release (musicvid1), and
tried with made-up videos in Chromium and WebKit, never yet with a real one or on a real phone.

1. **Asked and answered, Dec 23:** no YouTube. The folder: yes, made.
2. **Files to songs.** Atlas reads the folder in its background run and matches each file to Navidrome's songs. Done when
   `api/videos` is right for a test folder with a match, a live version, an MKV, a file of an unknown artist and two files for
   one song, and when an empty or missing folder is not an error.
3. **Handing them over.** `api/video/<id>` and `videos/<name>`. Done when Safari can jump to the middle of a large file.
4. **On Atlas's pages.** A Video key where a song has one, a player that opens and closes softly, Escape closes it, and
   "wrong video" with its undo. Done when it works on the phone as well.
5. **(Off: Joey said no.) YouTube, if Joey said yes: the player alone.** `tube/<id>`, tried by Joey in the app before anything is built on it.
6. **(Off: Joey said no.) YouTube, the finding.** TheAudioDB, checked with `oembed`, official uploads first, the answer kept and asked again
   rarely. Done when a song with a file never asks YouTube.
7. **Filling it.** Compare Vidarr with the Lidarr script, tell Joey what each would do, and install one only on his yes.

**Hand back** after step 3: write under "What the app needs" what the answers became, commit, and tell Joey the desktop
session can start its half.

## Sources

[YouTube's rules for its player](https://developers.google.com/youtube/terms/required-minimum-functionality) ·
[YouTube's developer rules](https://developers.google.com/youtube/terms/developer-policies) ·
[YouTube's terms](https://www.youtube.com/static?template=terms&gl=US) ·
[Apple's search](https://performance-partners.apple.com/resources/documentation/itunes-store-web-service-search-api/) ·
[Apple's membership](https://developer.apple.com/programs/whats-included/) ·
[yt-dlp's guide](https://github.com/yt-dlp/yt-dlp/wiki/PO-Token-Guide)
