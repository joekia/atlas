# live1 (Dec 9): live lyrics for what is playing

Joey: "an Apple Music-style live lyrics view in Atlas for whatever I'm playing in Narjo or Feishin. The word being
sung should grow and glow, and backing vocals should show. Start from the am-lyrics web component." Sync through
Navidrome's own API (OpenSubsonic playbackReport), no traffic sniffing, no new Navidrome plugin.

Doctor 2.19.0, app 0.6.41. The Atlas server is unchanged.

## What was checked first (read-only, Dec 9)

- Navidrome 0.65.0 lists `playbackReport` 1 and `songLyrics` 1 and 2.
- Feishin sends reportPlayback: its getNowPlaying entry carries `positionMs`, `state` and `playbackRate`, and
  Navidrome moves the position itself between Feishin's reports (16 polls a second apart drifted 1 ms).
- Narjo could not be checked: it wasn't playing. Navidrome's player list shows it was last used that evening, and
  that it saves the play queue. The page says which way it is following, so the first song played in Narjo answers it.
- getLyricsBySongId with enhanced=true gives word timing: 17 songs asked, all 17 word-timed, 5 with backing vocals
  (agents with role `bg`), 2 with a second voice. `ND_LYRICSPRIORITY` already puts nd-lyrics before the files.

## What it does

- Menu > Lyrics (`#lyrics`). Cover, title, artist and album of what is playing, the time, and the words filling the
  rest of the screen: the line being sung is bright, each word lights as it is sung, backing vocals sit under their
  line in smaller type, a second singer's lines sit on the right.
- A player that reports its position is followed exactly, pause and seek included. The page asks Doctor every 1.5 s
  and runs its own clock in between. A difference under 0.35 s is eased in at up to a fifth faster or slower, so the
  words never jump back; a bigger one is a seek and jumps.
- A player that doesn't report is timed from when its song was first seen. That is exact only if the page was open
  when the song started; otherwise Navidrome only says how many whole minutes ago it started and the place is a
  guess. The page says so in words, and says a pause or a seek won't be followed. Tapping the line being sung lines
  the words up; Earlier and Later move them a quarter second.
- Earlier / Later also work for a reporting player (for a speaker that lags) and are kept per player in the browser.
- Two players at once: a chip for each, the playing one first.
- Lyrics with only line timing light a line at a time and the page says so. Lyrics with no timing are shown as plain
  text. No lyrics says so.

## Where

- `doctor/doctor_lyrics.py` (new, no beets, standard library): `players()` and `lyrics()`.
  `doctor/library_doctor.py`: `api_playing`, `api_song_lyrics`, routes `GET /api/playing` and `GET /api/lyrics`.
- `app/js/lyrics.js` (new): the page, the clock (`makeClock`), the nudge. `app/css/atlas.css`: "live lyrics".
- `app/js/vendor/am-lyrics.js`: `dist/src/am-lyrics.js` from npm `@uimaxbai/am-lyrics@1.10.0` (its gitHead is the
  repo's e97175a, and the package's source files are the same as the repo's). 357 KB, 82 KB gzipped, loaded only
  when the Lyrics page opens. `tools/build.py` checks its hash, puts the no-fetch line in front, copies the NOTICE.
- Tests: `tests/test_lyrics.py` (31), `tests/lyrics_clock.js` (10, run by `tools/nas-check.sh`), 9 checks in
  `tests/test_lab.py`.

## What leaves the NAS

Nothing new from Atlas or Doctor. Read from the component's source: it can ask lrc.red, BiniLyrics, LyricsPlus,
Spicy Lyrics, Unison, LRCLIB, Genius, Spotify (through a third party's token service) and Google Translate. None of
that can run here: it is handed TTML only (its own lookup is skipped then), it is never given a title, artist, album
or ISRC, `no-auto-alternates` switches Google off, the build removes `fetch` inside the module, and Atlas's
Content-Security-Policy (`connect-src 'self'`) refuses outside requests from the page anyway.
Navidrome's nd-lyrics plugin does look lyrics up outside when a song is asked for; that is Navidrome's setting, not
this release's.

## Not done, not checked

- Narjo: whether it reports its position (see above). Later that day Joey played a song in Narjo with the page open
  and said "It follows". While checking live2 that evening, Doctor's `api/playing` showed Narjo playing with
  `reported: true`, and the page said "Following Narjo, word by word."
- The motion was looked at in a headless browser, which doesn't run the component's animations: still frames showed
  the right line, the lit words, backing vocals and the right-hand singer. See it move in a real browser.
- The claude.ai copy has no player and no component; its Lyrics page says so.
- Translations and romanised readings that Navidrome may return as extra layers are not shown.
- Probing Navidrome with a made-up client name left one row, "atlas-probe", in Navidrome's Players list. It is
  harmless and can be deleted there.

## Undo

    sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-live1.sh
