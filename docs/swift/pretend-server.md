# Running the engine and a Mac app without Joey's library

Read from source only, in `/Users/joey/Code/atlas_desktop_client` on branch `swift/first-run`. Nothing was built, run or played.
Paths are relative to the repo. `common` = `engine/tests/common/mod.rs`. Items marked **Proposal** are not in the repo.

## 1. Short answer

- The engine already accepts a plain `http://127.0.0.1:PORT` server (engine/src/subsonic.rs:309-316, 782-796). No engine change is needed for that.
- The smallest set for one playing song: `ping`, `stream` with byte ranges, `getSong`. Add `getCoverArt`, `getLyricsBySongId`, `scrobble`, `star`/`unstar` for a complete player, and `getRandomSongs` while autoplay is on. All else may be refused.
- The tests' pretend server is one Rust file with no HTTP library: `FakeNavidrome` (common:403-528). The tests' pretend sound devices implement the trait `Output` (engine/src/play.rs:902-930).
- The song fixtures are 0.1 s to 1.27 s long: enough for decoding tests, too short to look at a player. Longer made-up songs are needed (section 6).
- There is no silent output device outside the tests. A Swift app that must make no sound needs one passed into `Deck::new` (section 5).
- Do not run today's Tauri app for this: it uses `local.atlas.desktop` folders (section 8).

## 2. Rules any server must meet (engine/src/subsonic.rs)

| Rule | Where |
|---|---|
| Plain http only for host exactly `127.0.0.1`, `::1` or `localhost`; anything else needs https | 309-316, 782-796 |
| User and password must not be empty | 317 |
| GET `{base}/rest/{method}`, **no `.view` suffix**, params `u, t, s, v=1.16.1, c, f=json` plus its own | 673-695 |
| `t` = md5(password + salt), salt = 24 hex characters | 763-776 |
| `c` is `audio-probe` by default, `Atlas` in the app | 26; app/src/main.rs:96 |
| Redirects are never followed | 724; engine/tests/subsonic.rs:194-208 |
| Only 200 is accepted; 206 only when a range was asked for | 710-715 |
| Status 500 or more, or no answer, marks the line as down. Any other answer, a refusal too, marks it as up. Atlas calls never change it (atlas.rs:85-95) | 698-709, 392-402 |
| While the line is down the engine does not ask for hearts, Atlas's keys or autoplay's songs, and a song that is not on disk has no follower | playing.rs:183, 370; app/src/main.rs:336, 437, 2267 |
| Times: connect 10 s, answer/read 30 s, line check 4 s, ping for a kept sign-in 2 s | 320, 728-730; 258; 412 |
| Line checks are extra `ping` calls: the pages ask every 2 s, and a ping goes out only when the last news is older than 10 s (up) or 3 s (down) | app/ui/app.js:1180; engine/src/browse.rs:45-46; 372-385 |
| User-Agent is `audio-probe/<version>`, also in the app; no proxy | 725-727 |
| A song or picture answered with a JSON/XML content type is read as a refusal, so send `audio/flac`, `image/jpeg` and so on | 737-748 |
| Largest: JSON 32 MB, one song part 8 MB, picture 32 MB, one parameter 512 bytes | 29, 39, 37, 35 |

Success and failure (common:323-334):

```json
{"subsonic-response":{"status":"ok","version":"1.16.1","type":"navidrome","serverVersion":"0.65.0","openSubsonic":true, ...}}
{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":70,"message":"not found"}}}
```

Code 40 = wrong sign-in, 70 = not found. Both come with HTTP 200. Only `status` is needed for a call to count as good (805-806); `type` and `serverVersion` make the words "navidrome 0.65.0" (account.rs:118-120).

A real Navidrome turns every try away for up to 20 s after 5 wrong ones, the right password too, and the sign-in screen has its own sentence for that from the 6th refusal in 20 s on (account.rs:73-97, 214-221). A server that always answers code 40 is enough to show it.

### Byte ranges

- Asked: `Range: bytes=A-B`. Answer 206 with `Content-Range: bytes A-B/TOTAL`, exactly those bytes (587-618).
- The first byte must be the one asked for; the last may not be later than asked.
- 200 with the whole file is accepted only when the ask starts at 0, and then needs a `Content-Length` (603-608). Past the end: 416 with `bytes */TOTAL` (common:348-359).
- An answer with fewer bytes than its `Content-Range` says counts as a dropped line (612-616).
- Give a real TOTAL, not `*`: without it the song is not kept (engine/src/media.rs:874-883).
- The store asks 256 KB first, then up to 1 MB at a time (media.rs:67, 63, 839). The next song in the queue is fetched once the current one is all here, but only when the app names it with `Desk::then` (608-641; app/src/main.rs:435-441).
- With a folder on disk (`keep_on_disk`), a kept song is compared once per run with `bytes=0-0`, and deleted when its length has changed or the answer is code 70 (701-708, 975-988). Without that folder songs stay in memory only, up to 512 MB (77).
- When the line drops or the answer is 500-599, the store tries again after 1 s, doubling to 8 s, for as long as the song is wanted (85-86, 906-921, 1041-1043). It does not give up. The 30 s (82) is how long one wait for a part lasts; the engine's reader then simply waits again (engine/src/reader.rs:66-88).
- Any other failure (403, 404, code 70) stops the fetch at once. The next press tries anew (727-729, 923-934).

## 3. Endpoints the player needs

### 3a. Must answer

**`GET /rest/ping`**: sign-in (subsonic.rs:405; engine/src/account.rs:112-116). Answer: the bare "ok" envelope.

**`GET /rest/stream?id=s-1&format=raw`** (subsonic.rs:567, 576-618): the file's own bytes, never re-encoded, ranges as above. The app always sends a range; the command line (`verify`, `play`) sends none and wants 200 with the whole file (576-581).

**`GET /rest/getSong?id=s-1`**: asked at every song start, when a queue is brought back, and when the line returns, for the heart (engine/src/player.rs:358, 372, 459; engine/src/playing.rs:182-204, 292-295). The player reads only `starred` from it: what is on screen comes from the queue. The command line also uses `title`, `artist`, `suffix` and `size` (engine/src/main.rs:157-161). If it fails, the song still plays and the record gets a line. Put together from engine/tests/subsonic.rs:19 and 282, so size and duration do not belong to one file:

```json
"song":{"id":"s-1","title":"Test Tone","artist":"The Fixtures","album":"Phase 0","suffix":"flac",
 "contentType":"audio/flac","size":29728,"bitDepth":24,"samplingRate":96000,"channelCount":2,
 "duration":187,"coverArt":"mf-song-1_66f1","starred":"2026-12-13T10:00:00Z"}
```

- `starred` is a date string. Left out = not loved. `duration` is whole seconds: a fraction reads as none (852).
- `track`, `discNumber`, `bpm`, `bitRate`, `year`: 0 means not known (826-829).
- Also read: `track, discNumber, albumId, artistId, artists[{id}], genres[{name}], genre, bpm, bitRate, playCount, year` (subsonic.rs:844-871).
- Readout made from it: `FLAC 24/48`, `MP3 44.1` (215-225).

### 3b. For a complete player

**`GET /rest/getCoverArt?id=..&size=..`** (subsonic.rs:625-650): picture bytes. `size` is optional. The pages' addresses allow 1 to 4096 or whole (media.rs:122-127). Today's pages use 400, 1200 and whole (app/ui/app.js:682, 23; library.js:62, 86); the system's Now Playing uses 400 (app/src/main.rs:1839). At most 3 are asked at once (main.rs:93, 2211).

**`GET /rest/getLyricsBySongId?id=..&enhanced=true`** (subsonic.rs:441-444): section 4. Mixing asks for it too, for both songs (mixing.rs:78).

**`GET /rest/scrobble`** (subsonic.rs:546-562): `submission=false` at the start; `submission=true&time=<ms>` once half the song or 240 s was heard, whichever comes first (engine/src/listens.rs:28-36). What was heard is looked at every 5 s of music (engine/src/deck.rs:135). `time` is when the play started. A failed `submission=true` is sent again at the next look (listens.rs:98-105). Answer: bare "ok".

These calls come only from `listens::follow` (132-139). Without it, as in `table()`, no play is ever reported: that is the switch for test runs.

**`GET /rest/star?id=..` and `/rest/unstar?id=..`** (518-525): bare "ok". Refuse one song with code 70 to see the failed heart, as engine/tests/playing.rs:139 does.

**`GET /rest/getRandomSongs?size=..`** (488-491): autoplay asks when fewer than 2 songs follow the current one and repeat is off (engine/src/queue.rs:25, 361-366), and a new app starts with autoplay **on** (engine/src/autoplay.rs:40-45). It asks `size=300`, then `/atlas/api/songkeys`, then `getSong` for the queue's last 3 songs, and lines up 5 at most (24-30, 119-127). It takes only songs from 60 to 900 s (engine/src/daily.rs:29), one per artist, none already in the queue (95-114). Answer `"randomSongs":{}` to have it add nothing.

### 3c. Atlas, same host, under `/atlas`

No sign-in is sent to Atlas (engine/src/atlas.rs:8).

| Endpoint | When | Example | If missing |
|---|---|---|---|
| `GET /atlas/api/songkeys?by=nd` | shuffle on for the first time, autoplay, mixing (playing.rs:369-373; autoplay.rs:122; engine/src/mixing.rs:73) | `{"songs":{"s-1":{"use":"Am"},"s-2":{"use":"C"}}}` (tests/playing.rs:141) | goes on without keys |
| `POST /atlas/api/readings` | a line in kana, Han, Hangul, Cyrillic or Greek has no sound of its own (engine/src/sounds.rs:24-31, 112-123). Waits 4 s at most (20) | ask `{"lines":["небо да","Hello"]}`, answer `{"lines":[[[0,4,"nebo"],[5,7,"da"]],null]}` (cut from tests/sounds.rs:101-102): from, to (not included), sound, counted in letters; one entry for each line asked, or it is ignored (133-135) | words shown, reason in `no_sound`, for a 404 too |
| `POST /atlas/api/english` | every song with words and no English set (engine/src/english.rs:43-55). Waits 3 s at most (20) | ask `{"id":"s-1","lines":["Дом","Oh yeah"]}`, answer `{"of":"ru","state":"made","by":"a model","lines":["The house",null]}` (tests/english.rs:53-54) | 404/405, or a `state` other than `made`: nothing said. Other errors: `no_english` |

Error form: `{"error":"Not now."}` with a 4xx/5xx status, shown as "Atlas says: Not now."; without it "Atlas answered with HTTP N." (atlas.rs:80-83). No answer: "Atlas can't be reached: ..." (303). Library Doctor, under `/doctor`, has its sentence in `msg`, not `error`, and is named "Library Doctor" (76, 81).

Around the player, optional, all may be 404:

| Endpoint | Answer | Files it leads to |
|---|---|---|
| `/atlas/api/lib` (moving covers) | `{"v":2,"albums":[[...18 fields...]],"tracks":[]}`: place 0 is Atlas's key, 13 Navidrome's album id, 17 is 1 when the cover moves (tests/moving.rs:54-56, 74) | `/atlas/live/<key>.mp4` and `?s=1` for the small one, in ranges (206) with an `ETag`; 304 to `If-None-Match` (tests/moving.rs:75-80; engine/src/moving.rs:187) |
| `/atlas/api/looks` | `{"artists":[{"id","name","albums":["al-1"],"video":{"f","w","h","s"},"still":{"f","w","h","kind"},"logo":{"f","w","h"}}]}` (tests/looks.rs:51-59) | `/atlas/looks/<f>`, ranges (looks.rs:118) |
| `/atlas/api/stories` | `{"albums":{"al-1":"<f>.json"},"artists":[{"id","name","albums","f"}]}` (tests/stories.rs:48-50) | `/atlas/stories/<f>`: `{"facts":{},"parts":[{"by","text":[{"p":["..",{"i":".."}]}]}]}` (44-46; stories.rs:55) |
| `/atlas/api/credits` | `{"v","at","people","what","albums","artists","songs"}` (tests/credits.rs:35-55) | `/atlas/covers/<name>.webp` (credits.rs:286) |
| `/atlas/api/videos`, `/api/video/<song id>` | `{"mark","songs":{"s1":"file"},"left":[]}`; `{"file":{"name","called","seconds","width","height"},"tube":null}` (tests/videos.rs:64-66, 106-113) | `/atlas/videos/<name>.mp4` and `.jpg` (202-203) |
| `/atlas/api/listens?by=nd` | one large answer, gzip, `ETag` (tests/history.rs:56-68, 84-92) | - |

`f` is 20 hex digits and an ending; other names are never asked for (engine/src/shelf.rs:75-82). Other screens (wishes, inbox, folders, imports, orbits, months, vibe, lyric search) use more endpoints, not listed here.

### 3d. Library, only if songs are picked on screen

A test app can put songs straight into the queue and skip these. The queue takes (tests/playing.rs:125-127; fields engine/src/queue.rs:28):

```json
{"id":"s-1","title":"S-1","artist":"Slowdive","seconds":3,"loved":false}
```

plus `album, album_id, artist_id, cover, readout, track, disc`, and when known `bpm`, `genres` (list of names), and the marks `auto` and `added` (queue.rs:174-192). Numbers must be whole and not negative, or they are dropped (167).

| Endpoint | Holder inside the envelope |
|---|---|
| `getArtists` | `"artists":{"index":[{"name":"M","artist":[{"id":"ar-2","name":"Mira Vale","albumCount":1}]}]}` (tests/credits.rs:77-80) |
| `getArtist` | `"artist":{"id","name","albumCount","coverArt","starred","album":[...]}` (subsonic.rs:458-463; tests/browse.rs:29-32) |
| `getAlbum` | `"album":{"id","name","artist","artistId","year","coverArt","songCount","duration","song":[...]}` (tests/browse.rs:34-38, tests/credits.rs:69) |
| `getAlbumList2?type&size&offset` | `"albumList2":{"album":[...]}`, `{}` when empty; `size` 500 at most; `type` is newest, alphabeticalByName, alphabeticalByArtist, recent, frequent or random (subsonic.rs:200-208, 467-472) |
| `search3`, `getStarred2`, `getPlaylists` | `"searchResult3":{}`, `"starred2":{}`, `"playlists":{}` when empty |
| Navidrome's own API: `POST /auth/login`, `GET /api/song`, `GET /api/playlist/{id}/tracks` | login takes `{"username","password"}` and answers `{"token":"t"}`; later calls carry `X-ND-Authorization: Bearer t`; songs are a bare JSON list, header `X-Total-Count`; different field names (`sampleRate`, `channels`, `trackNumber`, `starred` true/false, `duration` with fractions); in a playlist `id` is the place as text and `mediaFileId` the song (engine/src/subsonic/native.rs:69-122, 125-134, 165-197, 280-293). This login sends the password itself |

More examples: engine/tests/browse.rs:57-68, library.rs:16-33, playlists.rs:21-31, orbits.rs:29-37.

## 4. Timed lyrics

Holder: `"lyricsList":{"structuredLyrics":[ ... ]}`. No lyrics: `"lyricsList":{}`, which is not a failure (tests/lyrics.rs:160-167).

By the line (tests/lyrics.rs:158):

```json
[{"lang":"en","synced":true,"line":[{"start":1000,"value":"Paper boats"}]}]
```

Without times: `"synced":false,"line":[{"value":"Plain boats"}]` (tests/lyrics.rs:121).

By the word, with a backing voice (tests/lyrics.rs:107-111):

```json
[{"synced":true,"offset":200,"agents":[{"id":"a","role":"main"},{"id":"b","role":"bg"}],"cueLine":[
 {"index":0,"start":1000,"end":3000,"value":"Hold on","agentId":"a","cue":[
   {"start":1000,"end":1500,"byteStart":0,"byteEnd":3},{"start":1500,"end":3000,"byteStart":5,"byteEnd":6}]},
 {"index":0,"start":2000,"end":2600,"value":"ooh ooh","agentId":"b","cue":[
   {"start":2000,"end":2300,"byteStart":0,"byteEnd":2},{"start":2300,"end":2600,"byteStart":4,"byteEnd":6}]}]}]
```

- Times are milliseconds. A positive `offset` makes words come sooner (1000 becomes 800; tests/lyrics.rs:112).
- `byteStart`/`byteEnd` count UTF-8 bytes, not letters, and `byteEnd` is included (tests/lyrics.rs:79-80).
- Roles: `main`, `voice` (second singer), `group`, `bg` (engine/src/lyrics.rs:182-187). Backing words go with the line of the same `index` (tests/lyrics.rs:53-56).
- `kind`: `main`, `translation`, `pronunciation`; left out = `main`. Of the `main` sets the best timing wins: words, then lines, then plain, and the first of equals (lyrics.rs:50-60, 241-247).
- A `translation` counts only with `lang` en, eng or en-..; a `pronunciation` only in our letters. Both are matched to lines that start within 50 ms (english.rs:23-26; sounds.rs:22, 41-46, 57-60). With them neither `/readings` nor `/english` is asked.
- A cue without `end` lasts to the next one. Cues may carry their own `value`, used when the byte places do not fit (lyrics.rs:115-120, 159-163).
- Fixed times: a last line with no end lasts 5000 ms; a line comes forward up to 220 ms early, but not before the line before it is over; 5000 ms or more with no singing, the song's start included, gets a row of its own (`rest`) (lyrics.rs:23-30, 354-380).
- On screen (lyrics.rs:337-340): "These lyrics have no times, so they do not follow the song." and "Navidrome has no lyrics for this song."

## 5. How the tests fake things

### The server (common:298-528)

- `FakeNavidrome::start(answer)` (412): one caller at a time, closes each connection. `start_with_open_lines(answer)` (426): a thread per connection, keep-alive. The second is the model to follow for an app.
- Both bind `127.0.0.1:0` (a free port) and give `base`. `calls()` returns every request, for checks. Sign-in is **not** checked.
- `answer` is a function from `Call` (path, decoded query, headers, body) to `Reply`. Makers: `page, json, ok, refused, audio, audio_cut_off, file, redirect` (315-361). `file` does the byte ranges.
- Best example: engine/tests/playing.rs:131-144. Ids starting with `s` are a 3 s FLAC, `short-1` is 0.1 s, `x…` is 50,000 bytes of noise that no decoder takes, `s-2` is loved, `s-9` refuses its heart, everything else is code 70.
- Trouble on the line: engine/tests/kept_songs.rs:66-81 (slow, 502, 403, changed file), engine/tests/line.rs.
- The engine's own command-line tool reuses this module in its tests by `#[path]` (engine/src/main.rs:454-456).

### The sound device

- Trait `Output` (play.rs:902-930). Required: `name`, `offers`, `start(plan, feed)` (returns the rate read back), `stop`. Optional: `start_again, rate_now, moved, never_exact`.
- `Deck::new` takes a closure that returns the device (engine/src/deck.rs:87-89), so a device is swapped without touching the engine.
- Simplest one: tests/playing.rs:29-80, "Pretend Solo", 44,100 Hz stereo F32 only. A thread takes 512 samples from the feed, then sleeps 1.2 ms, so 3 s pass in under one.
- Fullest one: `Rig`, engine/tests/deck.rs:27-256. Records every sample, can refuse, fail, hold, be slow or change device. Its real pace is a 5,800 µs sleep per 256 frames (211), which is about 44.1 kHz.
- The smallest complete wiring of queue, store, server, deck and player is `table()` in tests/playing.rs:147-169, with the `Has` and `House` traits at 93-115. It leaves out: reporting plays (`listens::follow`), fetching the next song ahead (`Desk::then` in `lined_up`), autoplay, mixing and any folder on disk. Its patience is 500/10/40 ms, not the real 30/1/8 s (150).
- A device that takes nothing for 10 s while music is queued is given up on (engine/src/deck.rs:85); paused music does not count (play.rs:561-564). The queue holds 2 s and starts to flow at a quarter of a second (play.rs:2113-2116).
- The real device (engine/src/output.rs) exists only in Mac and Windows builds, and no test runs it.

**Proposal: a silent device for the Swift app's test runs.** Same shape as "Pretend Solo", but offering 44.1/48/88.2/96/176.4/192 kHz (one `Offer` each, 2 channels, `Wire::F32`, as deck.rs:96 and 160-163 of the tests), pulling a block at each moment it is due at `plan.rate` whether or not samples wait, throwing them away and returning `Some(plan.rate)`. Count the moments from the start, not by a sleep per block: sleeps add up and the song would run slow. It must keep pulling while paused (it gets silence) and stop at `is_played_out()`. The clock, waveform, lyrics, gapless joins and "Bit-perfect" then behave as in real use, with no sound. Volume 0 is not a substitute: it turns the signal to "Not bit-perfect" (play.rs:1474).

### The pages (tools/pages)

- `fake.js` replaces `window.__TAURI__` with made-up answers. No HTTP and no sound, so it can't serve a Swift app, but its answers show the exact shape of every command and good sample content.
- Songs `s-n`, albums `al-n`, artists `ar-n`, covers `c-n`; length 180 + (n*37)%140 s; loved when n%4 is 0 (19-28). Lyrics by song number (774-803): 4 none, 3 plain, 60 and up by the word with second singer, backing voice, a rest of about 20 s, Korean and Japanese; all others 6 lines, one every 10 s, each 9 s long. Waveform of 1,200 values from 0 to 255: 40 for the first fifth, then 145 to 255, a hole at 720-759 (804-813).
- `show.js:22-29` draws covers as 400x400 SVG: ground `hsl(h,35%,30%)`, a 220x220 square at 90,90 in `hsl(h+40,45%,55%)`, h from the id. `show.js:82-85` uses a 12 s clip with sound.

### Not usable for this

- `tools/navidrome/songs.py` with `tools/nas-navidrome.sh`: a real throwaway Navidrome, but in Docker on the NAS only. 60 **silent** songs of 2 to 8 s (48 FLAC at 44.1/48/96, 12 MP3), no covers, no lyrics. It says how real tags look: genres, BPM, key, sort names, release types.
- `tools/stub/{ar,cc,rc}`: stand-in compilers for type checks. Not a server.

## 6. Fixtures (engine/tests/fixtures)

Read from file headers and with `afinfo`; frame counts of the lossy ones are what the engine decodes (engine/tests/lossy.rs:40-53).

| File | Bytes | Format | Rate | Bits | Channels | Frames | Length |
|---|---|---|---|---|---|---|---|
| tone-16-44.flac | 10,351 | FLAC | 44,100 | 16 | 2 | 4,410 | 0.1 s |
| tone-24-96.flac | 29,728 | FLAC | 96,000 | 24 | 2 | 9,600 | 0.1 s |
| tone-24-48-mono.flac | 9,357 | FLAC | 48,000 | 24 | 1 | 4,800 | 0.1 s |
| tone-32-48.flac | 23,356 | FLAC | 48,000 | 32 | 2 | 4,800 | 0.1 s, there to be refused (common:21-23) |
| tone.mp3 | 15,693 | MP3 | 44,100 | - | 2 | 55,125 | 1.25 s |
| tone.m4a | 16,381 | AAC | 44,100 | - | 2 | 56,149 | about 1.27 s in the engine; the file itself says 55,125 frames, 1.25 s |
| tone.opus | 22,009 | Opus | 48,000 | - | 2 | 60,000 | 1.25 s |

- The lossy tones are 440 Hz left, 880 Hz right, made for 96 kbit/s (fixtures/lossy.sh). The FLACs come from `make_fixtures.rs` and `make.sh`, on the NAS.
- No fixture has a cover, tags for the screen, or lyrics.

Longer songs can be made without new tools, from `common`:

- `wav(samples, bits, rate, channels)` (71): whole-number samples of any rate; the engine plays 16- and 24-bit WAV (engine/tests/decode.rs:94-97) but refuses WAV of floating-point numbers (313).
- `plain_flac(samples, channels, block)` (150): 16-bit/44.1 only and under 2,048 blocks, so about 190 s at a block of 4,096, longer with a bigger one (65,535 at most). Nothing is packed: about 10 MB a minute.
- `beating(rate, bpm, first, beats, rings, root)` (533): 24-bit stereo with drums and chords. Best for a waveform that looks like music, and for mixing. For `plain_flac` its samples must be brought down to 16 bits first (`>> 8`).
- `signal` (38) is a test tone with noise, 100 samples to a wave (441 Hz at 44.1 kHz). Its first two samples are the lowest and highest there are: a loud click if it is ever played out loud. `noise` (133) is a file that is no music.

`/opt/homebrew/bin/ffmpeg`, `ffprobe` and `flac` are on this Mac, so FLAC, MP3 and PNG/JPEG covers could be made there as well. Not tried. Python has no PIL.

## 7. Proposal: the small pretend server (described, not written)

**Shape.** A test-only program built like `start_with_open_lines`, on a fixed port on `127.0.0.1` and no other address. Files are made once into a scratch folder and read from there. Any non-empty user and password pass; no real sign-in is ever typed. It prints its address, writes each request without `u`, `t` and `s`, and stops with the test.

**Songs.** 3 albums, 8 songs, invented names:

| Id | File | Cover | Lyrics | Shows |
|---|---|---|---|---|
| s-1 | FLAC 16/44.1, 3 min, album 1 track 1 | c-1 | by the word, with second singer, backing voice, a rest of 5 s or more | the main case |
| s-2 | FLAC 16/44.1, album 1 track 2, the second half of one `beating` song cut in two: `signal` starts over each time | c-1 | by the line | gapless join, `starred` |
| s-3 | WAV or FLAC 24/96 | c-2 | plain | rate change |
| s-4 | FLAC 24/48 | c-2 | `{}` | no lyrics |
| s-5 | MP3 44.1 | c-3 | Japanese or Russian by the word, with `/readings` and `/english` | sound and English under the line |
| s-6 | 10 s FLAC | none (code 70) | none | song end, missing cover |
| s-9 | any of the above | c-3 | none | heart refused |
| x-1 | noise | c-3 | none | a file the engine refuses |

- `size` must be the file's exact bytes; `duration`, `bitDepth` and `samplingRate` must match the file.
- Songs and covers are kept by address, user and id (media.rs:459, 1026-1028). When a file changes, change its id or the port.

**Covers.** PNG or JPEG, square, at least 800 px, a different strong colour per album so colour-from-art shows. Same bytes for every `size` is accepted. Avoid SVG: the engine passes any type on untouched (engine/src/still.rs:43-44), and native image loading of it was not checked.

**Everything else.** `scrobble`, `star`, `unstar`: "ok" and one line in the log; keep hearts in memory so `getSong` agrees. `getRandomSongs`: empty, or songs of a minute or more to see autoplay. `/atlas/api/songkeys`, `/readings`, `/english`: fixed answers. Other `/atlas`: 404 with `{"error":"not found"}`; other `/doctor`: 404 with `{"msg":"not found"}`. Other `/rest`: code 70.

**Switches worth having.** Line down (503), slow answers, connection cut in mid-song, sign-in refused (code 40). For the cut, `audio_cut_off` alone is not enough on a server with open lines: that one does not close the connection after the short answer (common:435, 451-504), so the caller would wait its 30 s. Close the line, as `start` does. `audio_cut_off` also answers 200, so a cut further into the song needs a 206 of its own.

## 8. Running against it

- **Engine tests:** `cargo test` in `engine/` on the Mac (docs/MAC-TEST.md:88). cargo is installed at `~/.cargo/bin`. Ignored unless asked for: `make_fixtures`, `rules_real`, the library run in `lossy.rs:57` and one in `updates.rs:593`. Server and devices are pretend, so no library and no sound.
- **Command line:** set `ND_URL=http://127.0.0.1:PORT`, `ND_USER`, `ND_PASS` to test values, then `audio-probe ping`, `verify <id>`, `devices`, `play <id>` (engine/src/main.rs:1-43, 151-162). `play` makes real sound; `verify` does not.
- **Swift app:** `Server::new(address, user, password)`, `Deck::new` with the silent device, the wiring of `table()`, then what the Tauri app adds at app/src/main.rs:2207-2292. Use the app's own identifier, cache folder and keychain service. The sign-in screen's address check accepts `http://127.0.0.1:PORT` (account.rs:106-109). `Vault` (account.rs:32-38) can be faked, so tests need no keychain.
- **Today's Tauri app: do not use it for this.** With all three `ND_` values set it skips the kept sign-in (account.rs:163-176), but it still opens `local.atlas.desktop` cache and settings folders (main.rs:2215-2255; tauri.conf.json:4), which docs/SWIFT.md forbids. A `cargo run` does not look for updates (app/src/update.rs:27-28, 153-157); an installed app does.
- docs/SWIFT.md also asks that tests report no plays or hearts to Joey's Navidrome, play nothing out loud and leave nothing running. A 127.0.0.1 address, the silent device and stopping the server afterwards meet all three.

## 9. Not determined

- Nothing here was tried. Whether `cargo test` passes on this Mac today was not checked.
- What a real Navidrome sends beyond the tests' examples, above all for covers and word-timed lyrics.
- Whether macOS lets a Swift app's own players (AVFoundation, WKWebView) load `http://127.0.0.1` without an App Transport Security exception. The engine's Rust client does not go through that system.
- Whether the "other player" for files the engine refuses will exist in the Swift app, and so what `x-1` should show there. docs/PLAYER.md:35-48 says a Swift version can use Apple's, and what it has to do. Today the engine hands such a song over: `by` is `other`, the signal reads "Web player" (tests/playing.rs:291-299). The same happens when the device can't be opened or nobody is signed in (305-309, 411-416), so a Swift app without that player must answer it or the song stands still.
- Whether the engine plays 32-bit whole-number WAV: not looked up.
