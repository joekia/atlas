# Desktop music app for Navidrome + Atlas: plan

Dec 10, 2026 · @Joey · Direction chosen: new Tauri app (Dec 10).

## The goal in one paragraph

A Mac and Windows app for playing the Navidrome library, with Feishin's features (word-synced lyrics, animated covers, smart playlists, bit-perfect output to the Scarlett Solo) and a polished, calm, art-led feel like the one you like in Cider. The look is our own, built from Atlas's design language (Agency FB Bold for headings and big numbers, IBM Plex Sans for body, dark by default), not a copy of Cider's layout or styling. It is also a window into Atlas: credits, connections, the sound map and the Inbox are a click away, and Atlas can send music to the app.

## Direction: a new Tauri app (decided Dec 10)

The app is new, built with Tauri: a Rust backend that holds the audio engine and talks to Navidrome, Atlas and slskd, and a front end that starts from Atlas's own plain JavaScript. The first sessions keep the look clean and plain while the features get right; the polished design pass comes after. It takes the best of Feishin's and Cider's feature sets as a list, not their code or their look.

Set aside: forking Feishin (fastest start, but Electron and a large codebase we didn't write) and only extending Atlas (no fix for bit-perfect output). Cider's code is not usable either: Cider 1 is archived and built around Apple Music, and Cider 2 onward is closed.

## Audio output: bit-perfect to the Scarlett

**The problem:** Feishin's MPV backend uses MPV's CoreAudio exclusive ("hog") mode for bit-perfect output on Mac, and that fails with the Scarlett Solo. Its web backend goes through the browser's mixer, which resamples.

**The approach:** a small native audio engine written in Rust, running in Tauri's backend.

- **Decoding:** FLAC, ALAC, WAV, MP3, AAC and Opus with the Symphonia library, streaming from Navidrome's `stream` endpoint with `format=raw` so the server never transcodes.
- **Mac:** bit-perfect without hog mode. Before each track, set the Scarlett's sample rate to the file's rate through CoreAudio (the same thing Audio MIDI Setup does), then play at that rate with no software volume. Volume stays on the Scarlett's knob, or a clearly marked digital volume that turns bit-perfect off. Hog mode becomes an optional extra, off by default.
- **Windows:** WASAPI exclusive mode, with shared mode as the fallback. Focusrite's ASIO driver is a later option if WASAPI misbehaves.
- **Gapless:** pre-open the next track; when the next track has a different sample rate, switch rates between tracks (a tiny gap is unavoidable there).
- **A visible check:** the player shows the source format and the device's current rate (for example "FLAC 24/96 → Scarlett 96 kHz, bit-perfect") so you can see it is working.
- **Fallback:** the existing web backend stays available for when the Scarlett is unplugged.

This is the riskiest part, so it is proven first (Phase 0) before anything else is built.

**Two listening modes.** Bit-perfect mode sends the file untouched. Audio Lab mode runs the sound through the engine's own processing: EQ, headphone correction, spatialization, crossfades and key/BPM mixing. The player always shows which mode is on, and turning on any Audio Lab feature switches modes, so bit-perfect is never lost by accident.

## How Atlas integration works

Atlas already runs at `music.tail37e969.ts.net/atlas/` on the tailnet, with URL focus links (`?artist= ?album= ?person=`) and JSON data for artists and people. The app talks to it over the tailnet like any browser.

- **App → Atlas:** an Atlas side panel for the playing song: credits, the connections map, the artist's river, and "See on map". It opens Atlas pages inside the app, focused on what is playing.
- **Atlas → App:** "Play" buttons in Atlas (albums, artists, Explore selections, wishlist arrivals) open the app through a custom link (`atlas-player://play?album=...`), or queue in the app if it is running. In a browser without the app, they fall back to Navidrome's play queue.
- **Now playing:** the app reports playback position to Navidrome, so Atlas's live lyrics view and Stats stay in sync.
- **Inbox and Doctor:** a small badge in the app when the Inbox has albums waiting or Doctor finds issues, opening that Atlas page.
- **Animated covers:** the app uses the `cover.webp` files the beets script already writes. Atlas or a small endpoint serves them, since Navidrome only serves still art.
- **To check first:** whether Atlas's album and artist ids match Navidrome's ids, or need a lookup table; and whether Atlas needs a small API (for example "what is this Navidrome id in Atlas") for the panel.

## Features: Joey's dream sheet

Every item on the sheet fits the Tauri plan; Cider's audio plugins are the only thing that can't be used as is, so the app gets its own Audio Lab instead. Phases refer to the roadmap below.

| Feature | How it would work | Phase |
| --- | --- | --- |
| Enthusiast-level audio engine | Rust engine: bit-perfect mode (device rate follows the file, no hog mode on Mac; WASAPI exclusive on Windows), gapless, a format readout | 0 to 2 |
| Synced and word-by-word lyrics | Read what nd-lyrics already finds (word-timed TTML) through Navidrome's OpenSubsonic lyrics call; our own lyrics view with a word highlight | 3 |
| Proper EP, album, mixtape and single split | beets already writes MusicBrainz release types (Album, EP, Single, plus Mixtape/Street, Live, Compilation); Navidrome passes them on; artist pages group by them, with an Atlas override for wrong ones | 2 |
| Smart playlists | Navidrome's smart playlist rules, with an editor in the app | 3 |
| Folders for playlists | Navidrome has no folders, so the folder tree lives in Atlas and points at Navidrome playlists; Narjo still sees the playlists, just without folders | 3 |
| Pop-out mini player | A second small Tauri window, always on top | 3 |
| Animated covers | The `cover.webp` files the beets script writes, served through Atlas | 3 |
| Background | Open question: the sheet's line was cut off (see Decisions) | 3 |
| Smaller covers on a slow line (low priority: most listening is at home) | The app notices a slow line, by a small speed test of its own or by timing the answers it already gets from Navidrome, and then asks for smaller, lighter cover pictures so pages load sooner. Full-size covers again when the line is quick. Asked for Dec 12 | 3 |
| slskd / Soulseek | Search and download from the app, landing in the beets Inbox like Atlas's wishlist does now; the slskd key stays on the NAS, with Atlas making the calls | 4 |
| Custom artist name fonts | A per-artist font and display name saved in Atlas, not in Navidrome or the tags; font files on the NAS; shows in the app and in Atlas | 4 |
| Audio Lab (in the spirit of CiderAudio) | Cider's plugin only runs inside Cider. Ours: parametric EQ, headphone correction from AutoEQ's free measurements, saved presets | 5 |
| Spatialization | Crossfeed for headphones first, then a virtual speaker option, in the Rust engine | 5 |
| Music videos | Video files on the NAS matched to songs in Atlas; now playing can switch to the video | 5 |
| Key and BPM mixing (if possible) | Uses the BPM and key tags from the metadata plan; orders the queue by compatible keys and blends beat-matched transitions | 6 |
| Smart mixing with AI (asked for Dec 12) | Mixes built from how the songs themselves sound. AudioMuse already runs on the NAS and has a sound fingerprint for each song: Atlas reads them for its sound map and mood playlists. The app would ask for "songs that sound like this one" through a small Atlas API, so nothing leaves home. Not looked into yet: what AudioMuse can answer by itself, and what Atlas would have to work out | 6 |
| Autoplay (asked for Dec 12) | When the queue runs out, the app carries on with songs that fit, as Spotify does. It would draw on the smart mixing above and on what Navidrome and Atlas already know (genres, the listening history, the sound map) | 6 |
| Own player, with AirPlay and hand-over (asked for Dec 12) | The player is the app's own design, not Apple's stock one: the player bar of Phase 1 is the start of it. AirPlay is a must on the Mac and on Windows: pick AirPlay speakers from inside the app. The Mac has AirPlay built in. Windows does not, so there the app would have to send AirPlay itself. Not looked into yet. Hand-over like Spotify's: start on one device, carry on or steer from another. Queue sync and the phone remote (below) are the first parts of it | 3 to 4 |
| Jump from the player to the music (asked for Dec 12) | The song, the artist and the album shown in the player bar can be pressed, and go to them in the library. Built Dec 12 in the plain look | 1 |
| Missing songs in playlists (if possible) | Playlists keep songs you don't own as greyed placeholders in Atlas, with "Get it" sending them to slskd; they fill in once imported | 6 |

**From Feishin's and Cider's feature sets**, also planned: a queue sidebar; queue sync through Navidrome so Narjo can pick up where the desktop left off; scrobbling to ListenBrainz through Navidrome (as now); media keys and the OS now-playing controls; phone remote control (Atlas on the phone can be the remote); keyboard shortcuts; ReplayGain and crossfade (Audio Lab mode only); lyrics translation; optional Discord status.

## Roadmap

1. **Phase 0: audio test.** A tiny Rust player on your Mac plays a 16/44.1 and a 24/96 FLAC from Navidrome to the Scarlett, switching rates without hog mode. You confirm in Audio MIDI Setup that the rate follows the file. Same test on Windows with WASAPI exclusive. One or two sessions.
2. **Phase 1: base app.** Tauri app with Atlas's front end code, Navidrome sign-in, browse, search, queue and playback through the web view for now. Plain look. Builds for Mac (and Windows if wanted from day one).
3. **Phase 2: the engine.** The Rust engine replaces web playback: bit-perfect, gapless, the format readout. Release types (EP, album, mixtape, single) on artist pages. You can use it daily from here.
4. **Phase 3: daily-driver features.** Word-by-word lyrics, smart playlists, playlist folders, mini player, animated covers, the background, queue sync, media keys. Then the polished design pass: a prototype first, as with Atlas 0.6.
5. **Phase 4: Atlas and the library.** Atlas side panel and play links, slskd search and download, custom artist fonts, Inbox badge. Needs Atlas releases through the usual repo loop.
6. **Phase 5: Audio Lab.** EQ, headphone correction, spatialization, music videos.
7. **Phase 6: stretch goals.** Key and BPM mixing, smart mixing with AudioMuse, autoplay, missing songs in playlists.

## Where the work happens

Like Atlas, the code lives in a git repo on your Mac (for example `~/Code/<app name>`) and Claude Code works on it there, with a backup remote on the media share. Builds run on the Mac; the Windows build can come from GitHub Actions or a Windows machine.

## Decisions for Joey

1. Background: the dream sheet says "I want a background similar to" and stops. Similar to what?
2. A name for the app.
3. Whether Windows matters from day one or can follow the Mac build.
