# Desktop music app for Navidrome + Atlas: plan

Dec 10, 2026 · @Joey · Direction chosen: new Tauri app (Dec 10).

## The goal in one paragraph

A Mac and Windows app for playing the Navidrome library, with Feishin's features (word-synced lyrics, animated covers, smart playlists, bit-perfect output to the Scarlett Solo) and a polished, calm, art-led feel like the one you like in Cider. The look is our own, built from Atlas's design language (Agency FB Bold for headings and big numbers, IBM Plex Sans for body, dark by default), not a copy of Cider's layout or styling. It is also a window into Atlas: credits, connections, the sound map and the Inbox are a click away, and Atlas can send music to the app.

## Direction: a new Tauri app (decided Dec 10)

The app is new, built with Tauri: a Rust backend that holds the audio engine and talks to Navidrome, Atlas and slskd, and a front end that starts from Atlas's own plain JavaScript. The first sessions keep the look clean and plain while the features get right; the polished design pass comes after. It takes the best of Feishin's and Cider's feature sets as a list, not their code or their look.

Set aside: forking Feishin (fastest start, but Electron and a large codebase we didn't write) and only extending Atlas (no fix for bit-perfect output). Cider's code is not usable either: Cider 1 is archived and built around Apple Music, and Cider 2 onward is closed.

## Desktop packaging and updates

Requested Dec 21. Both items are on the backlog.

1. **ATLAS.app.** Build a standalone macOS bundle with Tauri. Test a Finder launch with the network disconnected and the source folder unavailable. Keep the bundle identifier and data locations stable so upgrading preserves sign-in, downloaded music, settings, queue and playback position.
2. **Quick updates from GitHub.** Offer an in-app check that shows the installed and available versions. Use signed, versioned GitHub release artifacts so the installed app needs no Git checkout or developer tools. Publish releases only when the delivery workflow is set up. Check signatures and compatibility before activation. Keep the previous working version if an update fails or the connection drops.
3. **Keep the music playing.** Apply compatible interface changes in place, preserving playback, queue, view and controls. Test during playback and while paused. Native engine or Tauri changes need a new process. Download those in the background and activate on the next normal launch, with an optional earlier relaunch. Never force a restart mid-song.

## Down the road · native apps

Joey, Dec 22: "add down the road, a swift rework for macos and into iOS/iPadOS and closest separate app to get integration into Windows". So it is planned now, after everything on the list, and no longer parked. Nothing is scheduled. It stands on the Roadmap tab under "Down the road".

**Swift on Apple devices.** Start with a SwiftUI Mac player bar and use AppKit for window and keyboard behaviour where needed. Keep playback, the queue, offline storage and Navidrome in the shared Rust engine. Evaluate a small UniFFI bridge for commands and playback events. Compare device changes, gapless playback and offline resume with the Tauri client before considering more screens. Profile Orbits before investing in a Metal renderer. The iPhone and iPad come after the Mac, on the same engine. To decide then: an app of his own stays on an iPhone for a week at a time with a free Apple account, and for longer only with Apple's paid developer membership, which is against "no paid services" unless Joey says otherwise.

**Windows.** The closest match to a Swift app there is a separate app in Windows' own toolkit (WinUI 3), on the same Rust engine, which has its Windows output already. To check first: how the Tauri app does on a real Windows PC, where nothing of this has run yet. If that is good enough, a second app has to be worth the work of keeping it.

## Audio output: bit-perfect to the Scarlett

**The problem:** Feishin's MPV backend uses MPV's CoreAudio exclusive ("hog") mode for bit-perfect output on Mac, and that fails with the Scarlett Solo. Its web backend goes through the browser's mixer, which resamples.

**The approach:** a small native audio engine written in Rust, running in Tauri's backend.

- **Decoding:** FLAC, WAV, MP3 and AAC-LC with Symphonia, plus Ogg Opus with opus-decoder, streaming from Navidrome's `stream` endpoint with `format=raw` so the server never transcodes. ALAC remains a future format.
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
- **Animated covers:** the app uses the `cover.webp` files the beets script already writes. Shown moving wherever a cover is on show (Joey, Dec 23: "animated covers are not playing everywhere, which is the expectation"): large in one place at a time (Now playing while the music plays, or the album's page), and small everywhere else, in a 600 px video of 1 to 3 MB (`listens1`), only while it is in sight (`engine/src/moving.rs`, `app/ui/moving.js`). The large one is a video from Atlas (`/live/<album key>.mp4`, since Atlas 0.6.43): Apple's own film of the cover at its best, up to 2160 px, or one Atlas makes from `cover.webp` where Apple has none. The still picture of a cover drawn large is the file as it is in the library (`/cover/<id>/whole`, `engine/src/media.rs`). Which albums have one is in Atlas's own list (`/api/lib`, column 17, by Navidrome's id in column 13). Never from Navidrome: it hands a moving cover over whole, 1.5 to 79 MB, whatever size is asked for. A grid of those stopped the page and the sound (Dec 12). Everywhere else the app shows the first picture, still (`engine/src/still.rs`).
- **To check first:** whether Atlas's album and artist ids match Navidrome's ids, or need a lookup table; and whether Atlas needs a small API (for example "what is this Navidrome id in Atlas") for the panel.

## Features: Joey's dream sheet

Every item on the sheet fits the Tauri plan; Cider's audio plugins are the only thing that can't be used as is, so the app gets its own Audio Lab instead. Phases refer to the roadmap below.

| Feature | How it would work | Phase |
| --- | --- | --- |
| Enthusiast-level audio engine | Rust engine: bit-perfect mode (device rate follows the file, no hog mode on Mac; WASAPI exclusive on Windows), gapless, a format readout | 0 to 2 |
| Synced and word-by-word lyrics | Read what nd-lyrics already finds (word-timed TTML) through Navidrome's OpenSubsonic lyrics call; our own lyrics view with a word highlight. Built Dec 22, 2026; not run on the Mac yet | 3 |
| Who made this song (on the Roadmap, Dec 22) | A Credits key beside the Lyrics key: everyone who performed, wrote, produced and recorded the song that plays, with their photo and how many songs they are on. A press on a name opens all their songs, with what they did on each. An artist's page ends with who they are connected with, and through whom. Atlas has it from MusicBrainz and the files' tags, song by song (`credits1`), and `engine/src/credits.rs` puts it in words. Where MusicBrainz names nobody, Apple Music does (`credits2`), so about 9 in 10 songs have credits. Built Dec 22, 2026; not run on the Mac yet | 4 |
| Wishlist and new releases (on the Roadmap, Dec 22) | A Wishlist tab: what the library's artists have coming out, with the day; what they put out in the last three months; what is wanted; and what came. A bookmark on any of them puts it on Atlas's own wishlist or takes it off. An artist's page ends with what is not in the library, each with that bookmark. A square on the tab says that something wanted has come. Atlas keeps the lists and looks once a day (`releases1`, `wishapp1` to `wishapp4`); `engine/src/wishes.rs` puts them in words and days. Finding and downloading stay in Atlas. Built Dec 23, 2026; not run on the Mac yet | 4 |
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
| Key and BPM mixing (if possible) | Uses the BPM and key tags from the metadata plan; orders the queue by compatible keys and blends beat-matched transitions. Joey, Dec 22: "song mixing + blending where it tunes tempo down/up to mix into the next song". So near a song's end its tempo, or the next one's, is brought up or down until they match, without changing the pitch, and the two are faded over each other on the beat. Audio Lab mode only: it changes the samples. There by now: nearly every song's BPM, every song's key (songkey1, Dec 16), and the order by tempo and key (`smart.rs`). To build: where the beats fall in each song (a BPM alone doesn't say), stretching time without moving the pitch, and the fade between two songs in the engine | 6 |
| Smart mixing with AI (asked for Dec 12) | Mixes built from how the songs themselves sound. AudioMuse already runs on the NAS and has a sound fingerprint for each song: Atlas reads them for its sound map and mood playlists. The app would ask for "songs that sound like this one" through a small Atlas API, so nothing leaves home. Not looked into yet: what AudioMuse can answer by itself, and what Atlas would have to work out | 6 |
| Smart shuffle, as the default shuffle (asked for Dec 13) | Joey: "a stronger, more algorithmic version of shuffle that fits spotify's 'Smart Shuffle' as default". Today's shuffle (built Dec 13) puts the queue's songs in an order drawn by chance. The smart one would choose the order, and it would be what the shuffle key does unless switched to the plain one. As Claude understands Spotify's: it also mixes in songs that are not in the list but fit it. Here those would come from Joey's own library, through the smart mixing above (AudioMuse's sound fingerprints, by way of a small Atlas API). Not decided yet: whether it only orders the queue's own songs better (no two songs of one artist or album in a row, a run that flows by sound) or also adds songs, how many, and how an added song is marked in the queue | 6 |
| Autoplay (asked for Dec 12) | When the queue runs out, the app carries on with songs that fit, as Spotify does. It would draw on the smart mixing above and on what Navidrome and Atlas already know (genres, the listening history, the sound map) | 6 |
| The big three of Phase 3 (asked for Dec 13) | Joey: "let's start with the first big three for me". **1. Continuous autoplay**, "with a buildout of the 'SMART' algorithm to allow an easier build out of the smart playlists and smart shuffle", on "analyze bpms, genres, and keys to ensure the next song will fit loosely into the previous ones - with a slider option to help decide how much of this you want to be affecting your autoplay". **2. Playlists:** "full integration of playlists, but also with folders", made in the app ("actually create folders with a UI", not a slash in the name), and "custom covers for playlists that sends that data to navidrome". **3. Explore:** "daily mix up front on page", "a couple albums, with daily mix first". The steps are in `TODO.md`, item 5 | 3 |
| What a list shows, chosen from a dropdown (asked for Dec 13) | Joey: "similar to Feishin". Genres, BPM and key, sample rate and bitrate, a song's plays, loved or not, download size, an album's plays, how many tracks, date of release, artist info and photo. Joey: the last "will probably be included anyways when we begin merging atlas web with atlas the app" | 3 |
| Icons for Albums, Songs, Artists; artist photos (asked for Dec 13) | Joey: "Iconize Albums/Songs/Artists. Artists need photo integration, later i know" | 3, photos later |
| Own player, with AirPlay and hand-over (asked for Dec 12) | The player is the app's own design, not Apple's stock one: the player bar of Phase 1 is the start of it. AirPlay is a must on the Mac and on Windows: pick AirPlay speakers from inside the app. The Mac has AirPlay built in. Windows does not, so there the app would have to send AirPlay itself. Not looked into yet. Hand-over like Spotify's: start on one device, carry on or steer from another. Queue sync and the phone remote (below) are the first parts of it | 3 to 4 |
| A volume control with feel, and a dB reading (asked for Dec 12) | Joey: "Make the volume more tactile and have a db reading atop". The volume in the player bar should feel like a control, not a web slider, and show its level in dB above it. Not decided yet: what gives it the feel (steps, the scroll wheel, a bigger grip), and what the reading says in bit-perfect mode, where the app has no volume of its own and the Scarlett's knob sets the level (see "Audio output" above) | 3 |
| Jump from the player to the music (asked for Dec 12) | The song, the artist and the album shown in the player bar can be pressed, and go to them in the library. Built Dec 12 in the plain look | 1 |
| Descriptions of albums and artists (asked for Dec 22) | Joey: "I want indepth descriptions about each album and then each artist". Atlas reads Apple Music's notes and biographies and the Wikipedia articles and keeps them (`server/atlas_stories.py`); an album's and an artist's page starts with three lines and has all of it on Read more (`engine/src/stories.rs`, `app/ui/story.js`). Nothing is made up: what nobody has written about has none | 4 |
| Pinned playlists (asked for Dec 22) | Joey: "Pin playlists, when pinned they will display horizontal above all the other playlists". A row of wide tiles above the rest. Which are pinned would be kept in Atlas beside the folders, so it is the same on every computer. Drafted, waits for his yes | 3 |
| A Favorites tab (asked for Dec 22) | Joey: "shows Favorite Playlist, favorite albums, then favorite artists in two column with Favorite Playlist horizontal above them. Draft this up before shipping". The playlist is his smart playlist "Favorites" (every loved song); albums and artists are the ones with Navidrome's star. Needs a heart on albums and artists in the app: today only the playing song has one. Drafted, waits for his yes | 3 |
| Hide AudioMuse's playlists (asked for Dec 22) | Joey: "disable AudioMuse playlists (too much bloat)", then "option to hide them". A tick in the menu under Show, kept for the next time. They are left out of the Playlists page, the folders' counts and the box a song is added from. In Navidrome and other players they stay. The rule for which are AudioMuse's is `by_audiomuse` in `engine/src/playlists.rs` | 3 |
| Talk a vibe, get a playlist (asked for Dec 22) | Joey: "British vibes, like Lovejoy and Panchiko. Sad, slow." Realistic, and with no chat AI. Tried Dec 22 on the NAS with AudioMuse's own text model (CLAP, which puts words and songs on one map) over all 4,632 songs: the words, the sound of the bands named, and mood, energy and tempo together gave Radiohead, Palace, alt-J, Glass Animals. About 16 seconds to load the model, 0.02 seconds for each search after that. "British" is not a sound: it would come from where the artists are from, which the descriptions bring along. Still open: AudioMuse's web address wants its own sign-in, so either Joey makes Atlas a key for it or Atlas runs the model itself (500 MB). Speaking instead of typing: the Mac's own dictation works in any field | 6 |
| Now playing in the artist's look (asked for Dec 21) | The title in the font picked for the artist, the artist's logo, and the colours of the cover flowing behind it all while the music plays. Joey, Dec 22, of a first draft with the artist's video there: "a bit much, just a subtle background with the colors of the album swishing around". It is the cover itself, laid over itself in turning layers, wound up and made soft, after the article Joey sent (https://www.aadishv.dev/music; the idea, not its code). One key has it plain. Built Dec 22 (`app/ui/dressed.js`) | 3 |
| A playlist for every month (asked for Dec 22) | Joey: "In Atlas, my own personal feature, will be a \"Monthly\" playlist. Similar to Favorites, it'll show the most recent month's playlist and what is in it, with the older months below it in horizontal view with the covert art to the left and name to the right [...] but more compressed so it doesn't intrude the other playlists. In the current month's playlist, if it is not created yet, give an option to create, then give recommendations at the bottom within it to add most played songs so far in the month." Made only when he presses. The suggestions are a list under the songs, each with a plus. What was played most this month comes from the listening history Atlas keeps (`/api/listens`; no new Atlas release). A playlist is a month's when its name is that month, as in his "DECEMBER"; the year is the one it was made in, or the one in its name. A new one is named like the newest there is. Built Dec 22, 2026 (`engine/src/months.rs`, `app/ui/months.js`); not run on the Mac yet. Can be switched off under Show | 3 |
| Artist photos on the Artists tab (asked for Dec 22) | Joey: "add artist photos under the artist category to the roadmap with the redesign on the queue". Built Dec 22 (`engine/src/photos.rs`, `app/ui/artists.js`): cards with a photo, by letter, or the plain list of names from the Show menu. A picture picked by hand comes first, then Atlas's checked photo, then the newest album's cover, whole. The app makes a small copy of each photo once (84 KB) and keeps it, so they are there offline | 3 |
| A Lyrics key (asked for Dec 22) | Joey: "Add a "Lyrics" button that replaces the queue with lyrics, and vice versa." Two keys at the end of the player bar, one for the lyrics and one for the queue: the place at the right has one or the other. On Now playing the lyrics stand in the middle already, so there the key gives them the queue's room. Built Dec 22 (`app/ui/side.js`) | 3 |
| History and stats (on the Roadmap, Dec 22) | Everything listened to since August 2018, 182,238 listens on Dec 23: a year with a square for every day, the numbers, what was played most, artists heard for the first time, by the hour and by the day of the week, what it sounds like against what is in the library, and every session to play again. One field reads names, dates and times: "radiohead last summer at night". The counting is done on this computer, so an answer takes a few thousandths of a second and works offline. Built Dec 23 (`engine/src/history.rs`, `engine/src/when.rs`, `app/ui/history.js`) | 3 |
| Across the room (idea 11, on the Roadmap since Dec 23) | Joey: "Idea 11 will be added between steps 1 and 2". Left alone for a few minutes while music plays, ATLAS becomes a picture for the whole screen: the cover that moves or the artist's video, with the words large enough to read from the couch. Moving the mouse brings the page back. What it needs and when it is done: `docs/IDEAS-PLAN.md`. Built Dec 23. It comes after 3 minutes (1, 3, 5 or 10) with nobody at the computer, only over ATLAS itself, and not while the sleep timer runs. The rule is `engine/src/room.rs`; what the Mac and Windows say and what keeps the screen on, `engine/src/awake.rs`; the picture, `app/ui/room.js` | 3 |
| A new look for the queue (asked for Dec 22) | Joey: "Add to the list, updated queue look". Built Dec 22, 2026 (`app/ui/queue.js`); not run on the Mac yet. Shuffle and repeat stay in the player bar only. He sent a picture of another player's queue as what he likes. What it has, as a list: the song that plays on its own at the top; "continue playing" with where the songs come from and how far in it is (4 of 37); covers and numbers in the list; shuffle, repeat and autoplay above it, and a bin that clears it; how long is left and the time it ends; a sleep timer; a count of what played before. The look is to be our own. Also: drag to another place, autoplay's songs apart | 3 |
| Playlist keys as signs, and the tabs (asked for Dec 22) | Joey: "Iconize these across the app. Play, Pin should be outside with "Delete" as a red trash can with a warning attached. Add a "edit" when hovering over the cover as well as a icon for a edit pencil used else where that incorporates "Rename", "New Cover", "Remove Cover", "move to folder"", in playlists. "Move Explore to the right of Orbits, with each category getting a icon, and a setting to disable the name and just show icon or vice versa." "be able to hide the categories to have a more immersive showing of the song playing (Auto hide on full now playing option? With a hover to bring it down (with a smooth animation))". Built Dec 22 (`app/ui/edit.js`, `app/ui/tabs.js`) | 3 |
| Music videos (asked for Dec 23) | Joey: "also add Apple Music like music video integration that will be supplied through ATLAS web", then "Add it to the roadmap!!! not tonight". The video of a song inside the app, handed over by Atlas. To find out first: where the videos may come from. Apple's own full ones are locked to its players. On the Roadmap after New music | 4 |
| Missing songs in playlists (if possible) | Playlists keep songs you don't own as greyed placeholders in Atlas, with "Get it" sending them to slskd; they fill in once imported | 6 |

**From Feishin's and Cider's feature sets**, also planned: a queue sidebar; queue sync through Navidrome so Narjo can pick up where the desktop left off; scrobbling to ListenBrainz through Navidrome (as now); media keys and the OS now-playing controls; phone remote control (Atlas on the phone can be the remote); keyboard shortcuts; ReplayGain and crossfade (Audio Lab mode only); lyrics translation; optional Discord status.

## Roadmap

1. **Phase 0: audio test.** A tiny Rust player on your Mac plays a 16/44.1 and a 24/96 FLAC from Navidrome to the Scarlett, switching rates without hog mode. You confirm in Audio MIDI Setup that the rate follows the file. Same test on Windows with WASAPI exclusive. One or two sessions.
2. **Phase 1: base app.** Tauri app with Atlas's front end code, Navidrome sign-in, browse, search, queue and playback through the web view for now. Plain look. Builds for Mac (and Windows if wanted from day one).
3. **Phase 2: the engine.** The Rust engine replaces web playback: bit-perfect, gapless, the format readout. Release types (EP, album, mixtape, single) on artist pages. You can use it daily from here.
4. **Phase 3: daily-driver features.** Word-by-word lyrics, smart playlists, playlist folders, mini player, animated covers, the background, queue sync, media keys. Then the polished design pass: a prototype first, as with Atlas 0.6. **Joey, Dec 13, asked whether the large UI overhaul (a mix of Atlas and the new design system) should come before the features: "Features first". The order stays.** **Dec 18: Astra drew the new look as a playground, and Joey asked for a plan to bring it into the app: `docs/REDESIGN.md`. Its order is a proposal and waits for his word.**
5. **Phase 4: Atlas and the library.** Atlas side panel and play links, slskd search and download, custom artist fonts, Inbox badge. Needs Atlas releases through the usual repo loop.
6. **Phase 5: Audio Lab.** EQ, headphone correction, spatialization, music videos.
7. **Phase 6: stretch goals.** Key and BPM mixing, smart mixing with AudioMuse, autoplay, missing songs in playlists.

## What Phase 1 showed (written Dec 12)

Phase 1 is built: an app that signs in to Navidrome, shows the library, searches, lines songs up and plays them through the web view. This is what was learnt on the way. The detail is in `docs/PROJECT.md`, section 6, and the steps for the Mac are in `docs/MAC-APP.md`.

**What ran on Joey's Mac and worked** (an M5 on macOS 27.3 RC1):

- **Tauri 2 builds and runs,** and the pages talk to the Rust side. The fonts and the design looked right.
- **Covers and sound reach the page through the app's own address** (`media://`). The Mac's web view plays a song from it and jumps within it, and Navidrome sends a song in parts, untouched.
- **Sign-in, with the password in the keychain.** One surprise: Navidrome turns every sign-in away for 20 seconds after five wrong ones, and other apps on the same account are caught by it too. The app now says so.
- **Browse and search.** On a line of 6.7 Mbit/s, covers first took the line from the song. Sound now goes first, covers take turns behind it and are kept, and a song starts in 0.3 s where it took 7.5 s.
- **Playing with the Scarlett Solo as the output:** "everything works fine". That is the web view's sound, not the bit-perfect test.

**What ran and showed a problem:**

- **The first queue and player bar:** "Spamming buttons breaks and causes freezing". Every song skipped past was still fetched. Changed so that only the song landed on is. Not yet run again.
- **A song once stopped to wait about 24 s in,** on the slow line. It did not happen again and is not explained. Both sides keep a record of timings for when it does.

**Built and tested on the NAS, not yet run on the Mac:** the changed queue, the next song starting by itself, reporting plays to Navidrome, the tidied layout, the keyboard shortcuts and the media keys.

**What turned out different from the plan above:**

- **The pages were written fresh.** The plan said the front end starts from Atlas's code. It uses Atlas's fonts and design tokens, but none of Atlas's JavaScript: a player's screens ask the Rust side for everything, and Atlas's code is built around its own data. Atlas's code comes in where the app shows Atlas's own things (Phase 4).
- **Every rule lives in the Rust side:** who is signed in, what a page is told, what plays after what, when a song counts as a listen. The pages show things and pass presses along. That is because the NAS can test Rust and can't run a page. It also means the engine of Phase 2 can take over the sound without the rules moving.
- **The code lives on the NAS, not on the Mac.** Claude Code works there. The Mac pulls a copy and runs it. The NAS can't build the app, only check it, so each step waits for a run on the Mac.
- **Keyboard shortcuts and media keys came forward from Phase 3,** because Joey asked. The media keys go through the web view while the web view plays the sound. When the engine plays (Phase 2), the system's controls have to be fed another way. Not looked into yet.
- **Plays are reported to Navidrome already,** with its older `scrobble` call only. Its newer call counts plays by itself, and both together would count each song twice.
- **Nothing has been built or run for Windows.** The engine's code is checked for Windows on the NAS and no more.

**Phase 2 starts without the audio test on the Scarlett** (Phase 0, `docs/MAC-TEST.md`). Joey, Dec 12: "we can continue without Scarlett test". That test was to decide how the engine sets the device's rate, so that part of Phase 2 is built to be tried on any output, and the Scarlett run is still owed.

## Where the work happens

Like Atlas, the code lives in a git repo on your Mac (for example `~/Code/<app name>`) and Claude Code works on it there, with a backup remote on the media share. Builds run on the Mac; the Windows build can come from GitHub Actions or a Windows machine.

## Decisions for Joey

1. Background: the dream sheet says "I want a background similar to" and stops. Similar to what?
2. A name for the app.
3. Whether Windows matters from day one or can follow the Mac build.
