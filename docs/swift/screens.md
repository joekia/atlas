# Parity list: every screen except the player bar and Now playing

Read from the code only. Nothing was built, run or looked at on a Mac.

Checked against the source a second time, by another reader (Dec 26, 2026). What was wrong is corrected in place. What was left out stands under "**Added on checking**" at the end of each section, with the shape of each answer where the pretend Rust side `fake.js` (`tools/pages/fake.js`) has it. Shapes are what the pages are fed in the checks, not the Rust types.

**How to read the cites.** A file with no folder is in `app/ui/`. `S:123` is `tools/pages/steps.js:123`. `absent-steps:25` and the like are `tools/pages/absent-steps.js:25`. A step line is the check that must be true; its words are quoted or shortened. `main.rs`, `row.rs`, `update.rs` are in `app/src/`. `cqw` is 1% of the width of the box the thing is in; `vw`/`vh` 1% of the window. `clamp(a, b, c)` is b, never under a or over c.

**Sizes.** Small: about one view and one command. Medium: several states or own drawing. Large: several views, live asking, many states.

| # | Screen | Size | | # | Screen | Size |
|---|---|---|---|---|---|---|
| 1 | Foundations (tokens, controls, light, kept choices) | large | | 17 | Person, Credits, Connected | medium |
| 2 | Sign-in and first screen | small | | 18 | How are these two connected? | medium |
| 3 | Top row, tabs, window | medium | | 19 | You and this song | medium |
| 4 | Keyboard | small | | 20 | History | large |
| 5 | No connection | small, but touches all | | 21 | Inbox: frame, Waiting, Arrived | large |
| 6 | Library tab | small | | 22 | Inbox: Wanted, Releases | medium |
| 7 | Albums, Songs, Artists lists | medium | | 23 | Soulseek search, review page | large |
| 8 | Album page, stories | medium | | 24 | Inbox: Fixes and repair | large |
| 9 | Search and lyrics search | medium | | 25 | Orbits map (web view inside) | large |
| 10 | Queue panel and side place | large | | 26 | Music videos | medium to large |
| 11 | Explore and Daily mix | medium | | 27 | Across the room | medium |
| 12 | Favorites | medium | | 28 | Moving covers | medium |
| 13 | Playlists, folders, playlist page, menus | large | | 29 | Settings, changelog, Log, updates | medium to large |
| 14 | Your months, songs not here yet, Apple Music imports | medium each | | 30 | Roadmap | small |
| 15 | Smart playlists, Talk a vibe | large, medium | | 31 | What's new | medium |
| 16 | Artist page and The look | large, medium | | 32 | Mini player | medium |

---

## 1. Foundations

### Colours
| Token | Hex | Cite |
|---|---|---|
| ground / ink-inverse | `#050505` | tokens.css:4,12 |
| surface-1 / surface-2 | `#0e0e0e` / `#161616` | tokens.css:5-6 |
| line / line-strong | `#2a2a2a` / `#6a6a6a` | tokens.css:7-8 |
| ink / ink-muted / ink-faint | `#ecebe7` / `#9a9893` / `#85837d` | tokens.css:9-11 |
| signal (red) | `#ff4a2e` | tokens.css:13 |
| bitperfect (cyan) / lab (olive) | `#4fd6e8` / `#a8b86e` | tokens.css:14-15 |
| scrim | `rgba(5,5,5,.62)` | tokens.css:16 |

- Large headings use a raw `#f6f6f4`, which has no token (settings.css:15, shelves.css:5, artists.css:15, and most others).
- **On a page with coloured light the tokens change:** line `#ffffff2e`, line-strong `#ffffff7a`, ink-muted and ink-faint both `#e8e9eb`, surface-2 `#0505055c`, top row clear (artist.css:18-19). The playing row's number is then ink 600 instead of red (artist.css:21). Inside a lit box: line, line-strong and ink-muted as above (favorites.css:3).

### Type
- Display "Agency FB" 700, always upper case. Sans "IBM Plex Sans". Mono "IBM Plex Mono" (tokens.css:17-19). Files and weights: fonts.css:3-7 (Agency 700 only; Sans 400, 500, 600; one Mono file serves 400 and 500).
- Body 14/20 (components.css:3). Label: mono 11/14, 500, tracking .12em, upper case, ink-faint (components.css:4). Data: mono 12/16 (components.css:5). Title 18/24 500 (app.css:10). Small 12/16 ink-muted (app.css:12). display-xl 96/.92 (app.css:9). display-m 40/1 (app.css:110).

### Space, corners, shadow
- 4, 8, 12, 16, 24, 32, 48 (tokens.css:20-26). Corners 0, 2, 20 (player), 999 (pill) (tokens.css:27-30). Float shadow `0 24px 64px rgba(0,0,0,.6)` (tokens.css:31).

### Controls
| Control | Numbers | Cite |
|---|---|---|
| Bracket button | label type in ink, `[ ` and ` ]` in ink-faint, 1px line-strong, padding 8/12, hover surface-2, focus 1px ink offset 2; on: ink background, inverse text; off: ink-faint | components.css:8-12; app.css:27-29,114-115 |
| Sign key | 36x36 pill, clear border, hover line-strong, main: ink background | components.css:40-42 |
| Small key in a row | 32x28, corner 3, 1px line; hidden until the row is pointed at or has the keyboard | app.css:165-166,215-217 |
| Switch | 38x20 square, 1px `#ffffff80`, knob 12x12 `#a3a8b1` at 3px; on: ink filled, knob `#0a0a0a` moved 18px; .16s cubic-bezier(.3,0,.1,1); row min 34 high, gap 24 | app.css:63-76 |
| Text field | mono 12/16, surface-1, 1px line-strong, padding 8/12, min 240 | app.css:32-34 |
| Menu | surface-1, 1px line-strong, `edit-in` .16s ease-out: from −4px and clear | app.css:58,76; edit.css:39,43 |
| Pencil menu | min 190, padding 6, rows min 40, 14px, sign gap 12, hover `#ffffff14` | edit.css:2-7 |
| Question box | 420 wide (window − 48 at most), surface-1, 1px line-strong, scrim behind, inside pad 16, list max 320 high | app.css:205-211 |
| Dangerous question | red border, red warning with sign, red key `#ff4a2e` with `#0a0a0a`, hover `#ff6a52` | edit.css:25-30 |
| Slider | 16 high, ink accent; 180 wide in Settings | app.css:256; settings.css:73 |
| Link | 14/20 ink-muted, 1px line-strong under it, hover ink | app.css:120-121 |

- Menus: arrows go round in it (S:2750), Space presses a row and leaves the music alone (S:2752), Esc closes and goes back to the pencil (S:2757), a press elsewhere closes it and does no more than it would (S:2760).
- The stylesheets put movement under `prefers-reduced-motion: no-preference`, so with less motion asked for most things switch at once (for example app.css:73, queue.css:99, room.css:67). What's new still fades (news-steps:287).

### Light from covers
- Each cover is read as 48x48 dots, turned to OKLab, counted in 24 hues (colours.js:7,130-141). A dot weaker than .045 does not count (colours.js:62). Up to 4 colours; light level .53, stronger x1.35 between .09 and .2 (colours.js:9,108-111). Key colour `--tint`: level .84, strength .07 to .13 (colours.js:126). White, grey and black do not count; a soft cast is used when nothing stands out (colours.js:91-104). Port this file as it is: it is plain arithmetic, and S:2527-2530 and S:2603 test it.
- Cover bytes come from `cover_bytes` (main.rs:1147), pictures added by hand from `pick_bytes` (main.rs:1239).
- Whole-window light: section 16. Box light: 4 soft discs, each 95% x 280% of the box, at (−38%, −130%), (38%, −150%), (−12%, 0), (50%, −20%), dark over it from `#0505054d` to `#05050573`, comes in .6s ease-out (favorites.css:4-11,67).
- Small words must be readable on the light of any sleeve (S:2574, S:2596, S:3106).

### Grids
- Gap 16 (grids.js:9; app.css:134). Card widths come from one place, `grids.js:39-46`: `--card` 150, `--card-artist` 13% between 140 and 185, `--card-half` 14% between 120 and 190, `--card-photo` 206, `--card-wide` 226, `--card-pin` 330 as least widths. Covers stay as large with the queue open as shut (it takes 364 px, grids.js:9) and glide to their place in 360 ms cubic-bezier(.3,0,.1,1) (grids.js:11). S:3269, S:3272, S:3275.

### Pages, Back, and what is kept
- A page answers "same" when nothing changed, and then nothing is drawn anew (library-steps:69). Back brings the page as it was, at the same scroll place (library-steps:53, S:1996, S:3769).
- Choices kept on this computer (localStorage today): `shows`, `tabs`, `tabs-now`, `artist-photos`, `months`, `audiomuse-playlists`, `absent-songs`, `inbox-badge`, `inbox-tab`, `past-view`, `wish-seen`, `news-seen`. Swift needs a home for them; the engine does not hold them.

**Commands used everywhere:** `cover_bytes`, `queue_play`, `queue_add`, `love_song`, `love_mark`, `available`, `song`.
**Size:** large. Everything below stands on it.

**Added on checking**

- Pill `.ma-pill`: mono 11/14, 500, .12em, `ink` ground, `ink-inverse` text, padding 8/16, radius pill. Ghost: 1px `line-strong` inside, no ground (components.css:13-14). Format readout: components.css:17-21. A field with the keyboard: 1px `ink`, offset 2.
- Light, the recipe: a disc is 128 px across, radial, falling off by a cosine (artist.js:24-36). Ground, shines and tint come from `shadesOf` (artist.js:40-53): mood = clamp((light − .5) x .4, −.1, .03); ground is shade(.33 + mood, .085, hue), or a plain shade(.2, soft x .8); the five lights are lighter or darker by 0, 0, −.03, 0, +.05. A card uses the first four (`boxLight`, :61-78). Yellow stays .1 lighter and goes to gold (colours.js:108-111). With many covers they are picked evenly from first to last (artist.js:17-21).
- Large covers: `/whole` laid over `/400` once it is there (library.js:86-101). Why a cover failed is asked of `look` {path} (main.rs:1139; library.js:104-118).
- Card width is worked out in grids.js:15-25, gap 36 (:38). One column at 680 and less. 16 px are kept for the scroll bar (app.css:53) and 16 at the end of a page (:79).
- The header and the side place slide on timers of 500 ms (side.js:70).
- `queue_clear` (main.rs:1131) exists, and no page calls it.

---

## 2. Sign-in and first screen (small)

**Shows** (index.html:46-81; app.js:93-196). "// Desktop client", "ATLAS" at 96px, then one of: "Starting" / "Checking the sign-in."; the form "Sign in to Navidrome" with Address (placeholder `music.example.ts.net`), User name, Password; "Asking Navidrome."; or a failure in red under the form, with a second key "Try again" when trying again can help. Note under the form: "The password is kept in this computer's keychain and nowhere else. The address and the user name are kept with the app's settings."
Page padding 48/32/32, gap 24 (app.css:16). Form box 1px line, pad 16, gap 12, max 760 (app.css:17). Fields in a stack max 420, gap 8 (app.css:24).

**Controls.** Show/Hide: shows the password. Sign in: sends what was typed as it is (app.js:175-179); on failure the password gets the keyboard, selected (:185-186). `https://` is cut off only where the known address is shown in the field (:135-138).

**Must be true**
- Signed out, the form is on show (S:13).
- Started offline: no sign-in, the connection notice, the saved queue ready without playing (S:18-20); only a press on Play starts it, from the saved place (S:41).
- Back online the library opens and the queue is not restarted (S:48); a refused sign-in hides the player (S:60).
- The form begins at least 75 px from the top and the strip there moves the window (row-steps:133,136).

**Commands:** `about` (main.rs:543), `session` (577), `sign_in` (609).

**Added on checking**

- "Try again" is a second key beside "Sign in", in the same form, there only when the answer has `can_retry` (app.js:143; index.html:68).
- Address and user name that are known are filled in, unless something was typed there already (app.js:135-141).
- A wrong password is said in red under the form, and the field gets the keyboard with its text selected (app.js:181-187).
- After signing in the app opens on Orbits. Offline with no saved map it opens on Explore (library.js:887-897).
- On the Mac the form's top padding is the header's height + 16 (orbits.css:12).
- Shape: `session` → {signed_in: true, offline, note} or {signed_in: false, address, user, why, can_retry} (fake.js:341-343). `about` → {name, version, system} (:340).

---

## 3. Top row, tabs and window (medium)

**Window.** 1280x828, least 900x600, overlay title bar, no title, background `#050505` (app/tauri.conf.json:14-20).

**Layout.** `orbits.css` overrules the older numbers in `app.css`.
- Header height clamp(64, 9.1vh, 90). Side padding of the page clamp(24, 3.1vw, 66) (orbits.css:3-4).
- Body: library fills, side place 340 wide, column gap 24, row gap 16; height is the window less the player bar (app.css:40). At 900 wide and less the side goes under the library and both scroll together (app.css:89-97).
- Row: `1fr auto 1fr auto auto`, gap 12 (orbits.css:5): Back, tabs, search, History, Settings. A 12x12 cross at the middle of its foot (orbits.css:6-7).
- The Mac's buttons stand in the row; Back starts 80 px after the edge (orbits.css:10-11; row-steps:36,118). None in full screen (row-steps:114).
- Sign keys 34x34, 1px `#ffffff24`, corner 3, hover `#ffffff0c` with `#ffffff55`; lit: ink with inverse sign (orbits.css:13-18).
- Tabs: Orbits, Explore, Library, Playlists, Favorites, Inbox, signs rings, explore, albums, playlists, love, tray (tabs.js:7,22). 600, clamp(14, 1.15vw, 18), `#a3a4a6`, lit and hover `#fff`, 4px round dot (orbits.css:19-23).
- Signs and names (the default): up to 2100 px wide the sign (16) stands over the name (13), gap 6, tabs clamp(26, 3vw, 54) apart, dot under (orbits.css:50-54). Signs only: 20 px (orbits.css:31). Names only: no sign (orbits.css:28). Row moved 46 px right, not at 1080 and less, where tabs are 22 apart and search 150 wide (orbits.css:16,56-62).
- Search: clamp(150, 17vw, 300) wide, 34 high, 14 sans, only a line under it (orbits.css:39-42). Up to 100 letters.
- Inbox number: mono 600 10/14, ink block at least 14x14, 4 px right of the middle, "99+" above 99 (inbox.css:156; inbox.js:797-810). News: a 7x7 ink square on Inbox (wishes.css:97) and on Settings (news.css:82).

**Controls.** Back goes one page back, leaves Settings and Now playing (library.js:919-923). A tab opens its first page (library.js:944-950). Lit tab: albums, songs, artists, album, artist, person light Library; playlist, smart, import light Playlists; mix, vibe, chain light Explore; soulseek, review light Inbox (library.js:924). Library and Inbox have no name line over the page (library.js:927).
A press on an empty place in the row moves the window; a double press does what the Mac is set to.

**On Now playing** the row slides away after 1400 ms (tabs.js:54): .45s cubic-bezier(.22,.8,.24,1), up 100% + 8 px, clear in .32s (orbits.css:35,38).

**Must be true**
- They fit in every window, whatever they show (S:4413, S:4377). With only signs a tab still says its name (S:4408).
- On a library page they stay (S:4420). On Now playing they slide out (S:4422-4423), come back at the top of the window (S:4429), stay while pointed at or while the keyboard is in there (S:4431, S:4437), and stay for good when that is switched off in Settings (S:4448).
- The window's buttons go and come with the row (row-steps:80,84) and on the map alone (row-steps:98,100).
- Moving the window works between the keys and in the corner, never on the page under it (row-steps:45-51). A press beside the search leaves the field, and closes an open menu (row-steps:60,64). Double press once, and not when the mouse moved meanwhile (row-steps:68,75).

**Commands:** `window_row` (row.rs:12), `window_drag` (30), `window_twice` (36). In SwiftUI these are the window's own work. `badge` (main.rs:1532) for the Dock.

**Added on checking**

- Under the row 1px `line`, on `ground` (app.css:44). The small cross is `#898c90`, 6 px below (orbits.css:6-7). Gap between tabs clamp(22, 2.6vw, 54) (:16). Names only: font clamp(14, 1.08vw, 18); at 1080 and less 13 px, gap 20 (:29, 58-59). Above 2100 the sign stands beside the name, gap 8, dot 11 px at the left (:22-26). Keyboard ring 2px `#dae6f0`, offset 3 (:24).
- Search field: placeholder "Search", at most 100 letters (index.html:91-94); its line is `ink-muted` when it has the keyboard (orbits.css:42). It and its key are off without a connection (app.js:1131).
- On Now playing the row comes back when the pointer is within the header's height + 6 px of the top (tabs.js:74), and stays while there is no connection (:59).
- The keys History and Settings are lit while theirs is open (orbits.css:17-18; library.js:935).
- Window: a 28 px strip at the top moves it where there is no row (window-row.js:8). What counts as a control and so does not move it: :10. The three window buttons go away with the row on Now playing, with the map alone (back when the pointer is above 64 px, :70) and with a video's resting keys (:28-33). A double press counts when it is let go in the same place (:52-60).
- The square for news is on Inbox only while there is no number (inbox.js:803). For a screen reader: "n albums wait" / "n albums you wanted came" (:804).

---

## 4. Keyboard (small)

Handler: app.js:1227-1313, scrolling library.js:957-990. Nothing fires before sign-in or while a question is open (app.js:1229).

| Keys | Does | Repeats when held |
|---|---|---|
| Space | Play or pause | no |
| Cmd+Right / Cmd+Left | next / previous | no |
| Cmd+Up / Cmd+Down | volume +5 / −5 | yes |
| Shift+Right / Shift+Left | 5 s on / back | yes |
| Cmd+F, Cmd+K | search, words selected | |
| / | search | no |
| Cmd+, | Settings | |
| Cmd+[ or Alt+Left | Back | no |
| Cmd+L | love the song | no |
| F | Across the room | no |
| Esc | leaves a field, then Settings, then Now playing | |
| Cmd+R | reads the page again (in Settings: the sound devices); also while typing (library.js:957-968) | |
| Up / Down | scroll 40 | yes |
| Page Up / Page Down | scroll 90% of the page | yes |
| Home / End | top / bottom | |

- Ctrl counts as Cmd. While typing only Esc, Cmd+F, Cmd+K, Cmd+, (app.js:1235-1253) and Cmd+R (library.js:957) work.
- Map: H, R, G, Y, Esc, Enter, Home, +, −, arrows (section 25). Videos and Across the room have their own (26, 27).
- Must be true: Cmd+F reaches the search from the map (S:265, S:365); Space with a key focused plays and does not press that key (app.js:1308).

**Added on checking**

- Cmd+R works while typing too, and before signing in (library.js:957-968).
- `/` puts the keyboard in the search field without selecting; Cmd+F and Cmd+K select what is in it (app.js:1239-1272). All three bring the top row back when the map is alone.
- The system's media keys play, pause, stop, next, previous and seek go to the player (app.js:1317-1338).
- Keys held down repeat only where that helps: volume, on, back (app.js:1258-1260).

---

## 5. No connection (small, touches all)

- Line in the row, where the search is: "No connection" and "for m:ss" (index.html:83-107; orbits.css:43-48; app.css:48). Asked every 2 s (app.js:1180).
- Text in red at the foot of the side place, under the queue, not on the bar: "Navidrome can't be reached. {why} Songs marked ↓ are available offline. Search and edits return when connected." (app.js:1114-1180).
- Songs on this computer have " ↓" after the title, mono ink-muted (app.css:263-267). Others ink-faint, not to be pressed (app.css:268-271). Things that need a line are hidden (app.css:272). Hearts can be seen, not pressed (app.css:171-172).
- Words: "This song needs a connection." (library.js:164; favorites.js:115). "Reconnect to edit playlists." (playlists.js:116). "Opening saved copy." (library.js:657).
- Must be true: saved albums open, edits are hidden (S:34); a song that is not here leaves the queue alone (S:37); an offline mix has the complete files beyond what is on show (S:54).

**Commands:** `line` (main.rs:974), `available` (995), `session`.

**Added on checking**

- The sentence stands in red at the foot of the side place, under the queue (`#no-line-why`, index.html:239; app.js:1129). The top row has "No connection" and "for m:ss" (app.js:1127-1128). The line is asked about every 2 s.
- Titles on songs: "Available offline" / "Requires a connection" (app.js:258). Pressed: "These songs need a connection." (:232). The marks are looked at again every 10 s while a song plays (:265-267).
- Shape: `line` → {up, why, seconds} (fake.js:760). `available` {ids} → the ids that are here (:761).

---

## 6. Library tab (small)

**Shows** (shelves.js; shelves.css). Three parts: Albums (last added), Artists and Songs (most played). Each has its name, how many there are, and "All albums", "All artists", "All songs" at the right.
Name 700 26/1 `#f6f6f4` (shelves.css:5). "All" 500 13/18 ink-muted with a 5 px arrow (shelves.css:7-8). Gap 12, 4 more between parts (shelves.css:2-3).

**Controls.** Name or "All ...": the whole list. Card: opens it. Song: plays it, with the others of the row behind it.

**Must be true**
- Three parts, one under the other, each with its number (library-steps:12). No other name over it and no Show key (:14).
- Albums and artists are one row, whole cards only, in every window (:29).
- A song plays the row (:36). Back returns to the same place (:53). The tab stays lit on an album (:64).
- An empty part is not there (:71). With no music: "Navidrome lists no music yet." (:73). With photos switched off, names (:82).

**Commands:** `library` (main.rs:669), `queue_play`.

**Added on checking**

- What waits says: "Loading your library…" (Orbits), "Getting what you listened to…" (History), "Asking Atlas." (Inbox, imports), "Asking Soulseek.", "Opening the folder." (review), otherwise "Asking Navidrome."; offline "Opening saved copy." (library.js:657).
- Songs played from here have the place {kind: "songs", id: "plays", name: "Most played"} (shelves.js:30).
- The engine gives 14 albums, 14 artists and 8 songs (engine/src/library.rs:14-16). Shape: `library` → {albums{count, newest[]}, artists{count, often[]}, songs{count, most[]}} (fake.js:346).

---

## 7. Albums, Songs and Artists lists (medium)

**Albums** (library.js:428-488). Keys "Added last", "A to Z", "By artist". Grid, 60 at a time, "More". Card: cover, title 14/20 500, second line "artist · year" 12/16 (library.js:129), facts mono 11 ink-faint (app.css:135-138,151-152). Empty: "Navidrome lists no albums." (library.js:487).
Commands `albums` (main.rs:675), `albums_again` (946).

**Songs** (library.js:491-534). Keys "A to Z", "By artist", "Added last", "Most played". 100 at a time. Title "Songs · n". Empty: "Navidrome lists no songs."
Command `songs` (main.rs:682).

**The song row** (library.js:157-201), used nearly everywhere. Columns 28 | 2fr | 1fr | auto | auto | 48 | auto x3, gap 12, padding 8, 1px line under it (app.css:144): number, title with facts, artist, heart, sample rate (min 96), time, Next, Queue, List. With a cover: first column 40, at least 56 high (app.css:174). Playing: title 600, number red (app.css:162-163). The heart of a loved song stays when "Loved" is switched on (app.css:168).
Commands `queue_play` (1009), `queue_add` (1043), `love_song` (1101), `song_keys` (703).

**Show menu** (library.js:214-223). Songs: Genres, BPM and key, Sample rate and bitrate, Plays, Loved, Download size, Year. Albums: Genres, Plays, How many songs, Loved. On at first: sample rate, both Loved. Parts min 232, gap 44, padding 14/18/10 (app.css:58-59).

**Artists** (artists.js; artists.css). Photo 3:2 at 50% 18%, name 700 22/1.05 tracking .01em, "n releases" mono. Columns by `--card-photo` 206, gap 26/16 (artists.css:2-16). A cover in place of a photo stands whole over itself blurred 18 at brightness .55 (:10-11). Photo comes in .45s ease-out; hover 1.035 in .6s cubic-bezier(.2,.7,.2,1) (:6,26-27). Row of letters stays at the top: 30 high, 700 17, hover ink block (:20-22). First of a letter carries it, 18 on ground, 26 wide (:14).
Photos are good for 10 minutes (artists.js:17). Switched off: names in columns of 240, gap 24 (app.css:124).
Commands `artists` (main.rs:657), `artist_photos` (1177).

**Must be true**
- First hundred songs and how many there are (S:2040), More adds a hundred (S:2061), a press lines up what is on show (S:2064).
- The key on show is marked (S:2041). At first the rate shows, genres do not (S:2043). The menu has only what the page can show (S:2045). Esc closes it (S:2058). A page with nothing to choose has no Show (S:2083). The choice is kept (S:2088).
- Row keys stay out of sight until pointed at or reached by keyboard (S:2021, S:2037). Next lines up one song after the current (S:2030), Queue at the end (S:2033), neither starts it (S:2034).
- A loved song's heart stands left of the rate (S:3294); it can be pressed without playing (S:3303); a refusal is said and the heart stays (S:3307); without the rate there is no gap (S:3328).
- Artists: only photos near what is on show are asked for (S:2460); a letter goes to its first artist and the row stays (S:2465); without photos names, and What happened says why (S:2494); nothing hangs out in a small window (S:2497).

**Added on checking**

- Heads of the Show menu: "Songs show", "Albums show", "Artists show" (library.js:274-287), "Playlists show" (absent.js:139). Which pages have it: library.js:219-222. Enter works a switch too (:267).
- After adding: "n songs added to the queue." or "…, to play next." (library.js:148). Empty Artists: "Navidrome lists no artists." (artists.js:150). Thousands have a comma (library.js:533).
- Page sizes, 60 albums and 100 songs, are the engine's (engine/src/browse.rs:29, 31).
- Shapes (fake.js:19-28, 344-347, 364, 589, 614): song {id, title, artist, album, album_id, artist_id, cover, seconds, readout, track, disc, loved, facts{genres, tempo, bitrate, plays, size, year}}; album {id, name, artist, artist_id, year, songs, seconds, cover, loved, facts{genres, plays, songs}}; `albums` → {albums, next}; `songs` → {songs, next (null at the end), total}; `artists` → [{letter, artists[{id, name, albums, cover}]}]; `song_keys` → {song id: "F#m 11A"}.

---

## 8. Album page and stories (medium)

**Shows** (library.js:536-596). Light of its own cover over the window. Cover clamp(172, 19vw, 306) wide; gap clamp(18, 2.6vw, 44) (app.css:276). Title 700 clamp(48, 5.3vw, 88)/.98 tracking .012em (:277). Artist link 17/1.3 (:278). "year  //  n songs  //  time" mono. Keys 39x39, 1px `#ffffff36` (:281): Play, Play Next, Play Last, heart, Add to playlist. Story. Songs, with "Disc n" when there are several.
Song rows here: at least 46 high, gap 4, padding 4/8, artist at most 16cqw, small keys `#f0f1f3` with `#ffffff40` (:285-292). At 640 and less no artist column (:293-297).

**Story** (story.js; story.css). 400 15/1.62, max 74ch, `#d2d1cd` (story.css:4), three lines closed (:11), "Read more" / "Read less". Parts of an article 700 21, closed, "+" and "–" (:18-22). Opens in 260 ms, a late one in 320 ms, cubic-bezier(.2,.7,.2,1) (story.js:60,113). The page waits 400 ms for it (story.js:9,117).

**Must be true**
- Play, Play Next, Play Last in that order (S:2012); keys leave the time in place (S:2024).
- Three lines first, the songs in sight (S:2107); words, never HTML (S:2108); Read more shows where it is from, parts closed (S:2113); a part opens (S:2118); Read less goes back (S:2123).
- A slow story does not hold the page (S:2130); one that can't be had is a line in What happened (S:2132).
- Read again it keeps its light, and the light goes with the album (S:2604). Heart tells Navidrome (S:3077, S:3080).

**Commands:** `album` (main.rs:955), `album_story` (1588), `love_mark` (865), queue commands, `moving_cover` (section 28).

**Added on checking**

- Songs: columns 28 | 1fr | six of auto | 48 (app.css:285). Discs: "Disc n", or "No disc number" (library.js:586). Empty: "Navidrome lists no songs on this album." (:595).
- Where a story is from: `From Wikipedia, “page”  //  CC BY-SA 4.0`, or `From X` (story.js:47-50). One paragraph under 200 letters has no "Read more" (:93-99). Closed from far down, the page goes back to where the text began (:84).
- Shapes: `album` → {the album, discs, tracks[]} (fake.js:347); `album_story` and `artist_story` → null or {facts{since, group, from}, parts[{by, text[{p[]}]}]} (steps.js:2095).

---

## 9. Search and lyrics search (medium)

**Shows** (library.js:598-647,804-818). 400 ms after the last key (library.js:994), or at once on Enter: Artists, Albums, Songs, Lyrics. Headings "Albums · 24" or "Albums · the first 24. More words find fewer." Nothing found: `Nothing found for "x".` (library.js:639) and "Search Soulseek for it". Lyrics (lines.js): a link "n songs have it in the lyrics" above, the songs below with the line, the found words underlined 1px in ink (lines.css:11), when it is sung in a 40 column (lines.css:7), and how it sounds 13 px.

**Controls.** A lyric result plays from a moment before its line and leaves the queue as it was. "More" shows all.

**Must be true**
- Nothing in the lyrics: the search is as it was (lines-steps:15). A few at first (:19), both writings when found by sound (:24), link goes there (:26).
- Plays from a moment before the line (:33), from the start when nobody knows the time (:38). More shows all (:40).
- Slow lyrics (over 400 ms, lines.js:7) do not hold the rest and come in behind (:45-46). "The lyrics were not looked through. ..." and the rest is there (:49). A long line wraps (:55).
- A search from Settings shows what was found (S:2008); songs found have covers and hearts (S:3311).

**Commands:** `search` (main.rs:961), `search_lines` (967), `queue_hear` (1061).

**Added on checking**

- At most 12 artists, 24 albums, 50 songs, and 100 letters of words (engine/src/browse.rs:33-37). Lyrics show 6 first (engine/src/lines.rs:19).
- Title "Search · words". With nothing typed: "Type something to search for." (library.js:639). "Search Soulseek for it" is there whenever there are words (:641-645). Artists are names with their number of albums (:614-619).
- A song that was found plays alone, in place of the queue (library.js:632-633).
- Shapes: `search` → {words, artists, albums, songs, more{artists, albums, songs}} (fake.js:580); `search_lines` {words, all} → {words, total, more, why, songs[{song, line[[text, found]], sound (the same, or null), from (seconds, or null)}]} (:582-588).

---

## 10. Queue panel and the side place (large)

**The side place** (side.js) is 340 wide and holds one of four: queue, lyrics, credits, You and this song. The same key again puts back what was there before: the queue, or nothing when the side was closed (side.js:86-97). Steps S:2144-2192: they stay on another tab (S:2156), the next song's come by themselves (S:2158), in Now playing the lyrics are in the middle once and the queue makes room (S:2163), with nothing at the right they open there (S:2179) and go again (S:2182), also beside the map (S:2187). Lyrics as a side panel: lines 22, plain lines 17, heading 28 (queue.css:105-113).

**Queue shows** (queue.js; queue.css)
- Head: "Queue" 700 28 tracking .012em, padding 14/16/0; keys 32x32 (queue.css:2-14): How closely songs fit, Mix songs into each other, Keep as playlist, Clear what comes after this song (red).
- Card of the playing song: cover 60, title 600 15/21 white, artist `#ffffffd1`, 1px `#ffffff2e`; behind it its cover blurred 22, saturate 1.7, brightness .36; a 2 px white line along the foot moves 1s linear (queue.css:79-86,101).
- Rows: 26 | 40 | 1fr | 54, gap 10, padding 6/16/6/10, title 14/20, hover `#ffffff0f` (queue.css:54-58). Pointed at: dots and cross take the time's place in .12s (:66-71,100).
- Headings: "From" or "Shuffled, from" with name 600 16, "n of m", cover 40; "Added by you"; "Autoplay"; "Next, all mixed" when there are more than 6 parts (queue.js:15); "Before this one", rows at .62 (:60). Names of places: queue.js:31.
- Mix line: 6 px olive dot and words, olive while it mixes (:40-45).
- Foot: time left, "until h:mm", moon (sleep). 100 rows at a time (queue.js:13).
- Empty: "Nothing is lined up. Press a song in an album or in a search." or "No saved queue for this account."

**Controls**
- Press a row: plays it. Number is the grip: pull after 6 px, within 36 px of an edge the list moves exactly 7 px a frame (queue.js:448-456), Esc puts it back, arrows move by one. Held row `#1b1d21` with shadow `0 6px 22px #000a`, others make room in .18s (:74-76).
- Dots or the other mouse button: Play next, Watch the video, Go to the album, Go to the artist, Add to playlist, Take out of the queue. Cross: takes it out.
- Clear: Undo stays 12 s (queue.js:17) with "n songs cleared."
- Moon: After this song, In 15 minutes, In 30 minutes, In 45 minutes, In an hour, Switch it off.
- Rows slide to their place in 300 ms cubic-bezier(.25,.7,.2,1) (queue.js:307), go in 200 ms ease-in, 14 px to the right (:321), parts unfold in 240 ms cubic-bezier(.3,0,.1,1) (:357).
- What stands at the end: "Autoplay lines up songs that fit before this one ends.", "Nothing comes after this song.", "Then the queue starts over.", "This song repeats." (:268).

**Must be true**
- Playing song on a card, then what comes, from where it was played (S:1588); foot says how long and until when (S:1590); the panel ends above the bar (S:1591).
- Songs before come and go with a key (S:1594-1596). Pulling makes room (S:1607) and plays nothing (S:1611); Esc (S:1620); arrows keep the keyboard on the song (S:1624).
- Play next puts it first (S:1633); same menu on the other button (S:1635); cross counts anew (S:1640); clear leaves the playing song (S:1645); Undo (S:1649).
- Sleep: foot says when (S:1656), after this song (S:1662), the next song then waits (S:1665).
- Headings (S:1674, S:1678); first hundred (S:1680); more near the end without moving what is looked at (S:1686); at the end it says what comes (S:1688, S:1690).
- Autoplay on, slider at 70 (S:1726); the number follows the hand, the engine hears on letting go (S:1732-1734); 0 means any song (S:1736); fit counts for shuffle too with autoplay off (S:1740).
- Mixing is off until switched on (S:1747); then the queue says what comes of it, with tempos (S:1749-1751); while it mixes it is olive (S:1754); each line on one line, nothing hangs over (S:1758-1764).
- A queue brought back shows its song on the bar and nothing plays (S:1719).

**Commands:** `queue` (main.rs:1002), `queue_jump` (1049), `queue_remove` (1125), `queue_move` (1019), `queue_mix` (398), `queue_clear_rest` (1025), `queue_undo_clear` (1030), `queue_sleep` (1037), `autoplay` (362), `autoplay_set` (370), `playlist_make` (871).

**Added on checking**

- Keys at the head, left to right: name, count, Autoplay, Mix, Fit, Keep, Clear (index.html:181-189).
- Fit opens a part under the head: "Fit", a slider 0 to 100 in steps of 5, the number, a sentence (index.html:190-197). Words: 0 "Any song", under 35 "Loose", under 70 "Fairly close", under 100 "Close", 100 "Closest" (app.js:453-455).
- "Show the n songs before this one" / "Hide the n songs before this one" (queue.js:237-241). "and n more songs" (:271). Under the heading Autoplay: "Songs that fit the last ones" / "Any songs from the library" (:86).
- Foot words: "x left", "until h:mm", "Stops after this song", "Stops in x", "about h:mm", "This song repeats", "x, over and over" (queue.js:388-392).
- What the menu holds and when: queue.js:115-125. A press on the card opens Now playing (:165). A new row comes in over 260 ms (:305).
- At 900 and less the queue is at most 50vh (queue.css:95-98), the lyrics 60vh (:114-116). Whether the side is open is kept apart for the map (side.js:23-26).
- Shape: `queue` and every command that changes it → {songs[], serials[], at, repeat "off"|"all"|"one", shuffle, from{kind, id, name, cover}, sleep (null, "song", or a time in seconds), mix (null, "joined", …), cleared, player{…}} (fake.js:33, 87, 864). A song that Autoplay added has `auto: true` (:49). `autoplay` → {on, strength} (:829).

---

## 11. Explore and Daily mix (medium)

**Shows** (explore.js). Head of the mix: four covers, the day, "Daily mix", "n songs  //  time", the first four artists "and more", Play, Play Next, Play Last, "Get a new one", "Keep as playlist". Then the vibe line (section 15), rows of albums "Picked for today", played last, added last, played most, and the band "How are these two connected?" after the first row (section 18). Words: "Making another mix." (explore.js:22), "There are no songs to make a mix from yet." (:70).

**Controls.** Covers or name open the mix's own page with its songs. "Get a new one" makes another; Explore has it too.

**Must be true:** mix first (S:1711); albums in one row, as many as fit (S:1713); Play plays all of it (S:1966); no key for its songs, name and covers open it (S:1967, S:1982); own page (S:1970); another mix is another mix, here and there (S:1976-1979).

**Command:** `explore` {day, again, have} (main.rs:710).

**Added on checking**

- From the top: the mix, the line to talk a vibe, "Picked for today", the band of the chain, then "Played last", "Added last", "Played most" (explore.js:87-98; engine/src/daily.rs:127).
- The mix is 30 songs, a row is 8 albums, at most 2 of one artist (engine/src/daily.rs:21-25). Its cover is 200 wide, gap 16, name 40/1 (app.css:104, 110). Keys 39 x 39. The day is "weekday, month day", always in English (explore.js:50).
- Shape: `explore` {day, again, have} → {day, mix[songs], albums[], rows[{label, albums[]}]} (fake.js:615-619).

---

## 12. Favorites (medium)

**Shows** (favorites.js; favorites.css). Band in the light of its covers: "Favorites" 700 clamp(56, 8vw, 128)/.86, "n songs  //  time  //  every song you love", Play, Shuffle, Play Last; under it songs in a strip, covers clamp(108, 9.4vw, 148), gap 14, fading out over the last 90 px (favorites.css:13-20). Then Albums and Artists side by side, gap 24/36, one under the other at 680 and less (:27-32). Artist row clamp(132, 12vw, 184) high, photo at 50% 26%, name up to 52, or logo up to 72 high, dark only behind the words, hover 1px `#ffffff7a` (:36-46).
Empty: favorites.js:194-198, for example "Nothing is loved yet. The heart on the player bar is for the song that plays. Albums and artists have one on their page."

**Must be true:** layout (S:3052); the strip scrolls, the page doesn't (S:3058); a press plays from there on (S:3065); Play Last (S:3068); the heart on the bar has the page asked for again (S:3073), so do hearts on album and artist (S:3084, S:3088); readable on any sleeve and on a white photo (S:3106); empty text (S:3112).

**Commands:** `favorites` (main.rs:859), `artist` (663), `artist_look` (1155), `love_mark`, `love_song`.

**Added on checking**

- Shuffle begins at a song picked by chance and then turns shuffle on (favorites.js:100-103). Keys are 44 and 62. The band's colours come from 8 covers (:89).
- Empty columns: "None yet. An album has a heart on its page." / "None yet. An artist has a heart on their page." (favorites.js:194-195).
- Shape: `favorites` → {songs, seconds, albums, artists[{id, name, albums}]} (fake.js:670-674). `love_song` → the queue; `love_mark` {kind, id, on} → {loved}.

---

## 13. Playlists, folders, a playlist, and the menus (large)

**Playlists page** (playlists.js:576-662). Keys "New playlist", "New smart playlist", "New folder", "Talk a vibe". Then this month's band (section 14), Pinned, "All playlists" with folders first.
- Pinned card: cover 128, name 700 clamp(24, 2.2vw, 32), two lines at most, play key 46 in the cover's colour, 1px line, gap 12 (favorites.css:49-56). Pin and pencil on the cover, out of sight until pointed at (edit.css:33-37).
- Folder: frame 1px line-strong, padding 12, up to four covers, gap 8; lit when something is held over it (app.css:184-186).
- Empty: "There is no playlist yet." / "Nothing in this folder yet. Drag a playlist onto it, or make one here." (playlists.js:660).

**A playlist** (playlists.js:664-721). Cover with "Edit" over it when pointed at (`#050505a3`, mono 500 12, .18s; edit.css:11-14,40). Keys: Play, Play Next, Play Last, Pin, pencil, bin in red. Pencil: Change the rules (smart only), Rename, New cover, Remove cover, Move to folder. Song rows with the number as grip and a cross. Made by rules: "Fills itself with", the rules as chips, the order, and "Change the rules" (:690-692; smart.js:447-454). Filled by Navidrome with no rules we can read: "Navidrome fills this one by itself. Its songs can't be changed here." (:693). Empty: "Nothing in it yet. Songs and albums have a key that adds them here." / "No song fits its rules right now." (:720).
- New cover: any picture, cut to at most 1200, JPEG .9. Words: "Sending the cover to Navidrome.", "That file could not be read as a picture." (:247-251).

**Boxes** (playlists.js:8-97): a name, a yes, a folder, "Add to playlist" with a field to find one or "New: x" (Enter takes the only match).

**Must be true**
- Pulling a song down and up (S:2725, S:2730), without playing it (S:2726); arrows (S:2734); cross (S:2738).
- Keys are signs with names (S:2741), the bin red (S:2742), four things under the pencil (S:2746), "Edit" on the cover, same menu, inside the window (S:2762-2768).
- Rename (S:2773); cover goes out as JPEG and has a new address (S:2779-2780); deleting warns first in red, says what goes and stays (S:2782), Esc leaves it (S:2785), then gone (S:2794).
- Smart ones have no grips (S:2797); the box lists only playlists that can be changed (S:2804); songs go in once (S:2809), or into a new one (S:2815).
- Pins: none means one list (S:2823); pinned stand above, in the order they were pinned (S:2831); play from the card (S:2846).
- Folders: first in the list (S:4746); drag onto one opens nothing (S:4748-4749); folder in folder (S:4752); beside all, stays (S:4754); not offered itself (S:4770); deleting keeps what was in it (S:4775); move from the playlist's page (S:4783); without Atlas every playlist shows, and why (S:4790).
- AudioMuse's playlists can be switched off, and that is kept (S:4801-4816).

**Commands:** `playlists` (main.rs:733), `playlist` (745), `playlist_make` (871), `playlist_rename` (876), `playlist_delete` (881), `playlist_add` (893), `playlist_take`, `playlist_back`, `playlist_places` (`playlist_remove` and `playlist_move` are for one song and no page uses them any more), `playlist_cover` (911), `playlist_pin` (853), `playlist_put` (939), `folder_make` (917), `folder_rename` (922), `folder_move` (927), `folder_delete` (933).
Folders and pins come from Atlas, playlists from Navidrome: both can be away on their own.

**Added on checking**

- A playlist's cover is 200, as on an album. In a playlist that can be changed the cross stands where the List key is elsewhere (playlists.js:702-713). Parts of a new cover that can be seen through become `#050505` (:226-228).
- Pulling a card begins after 8 px (playlists.js:522), a song at once; a 2 px `ink` line shows where it goes; within 40 px of an edge the page moves 12 px a frame (:304-326).
- A folder's page: the way "Playlists / X", its name, pencil with Rename and Move to folder, bin (playlists.js:590-629, 418-429). Folders go at most 8 deep (engine/src/folders.rs:19). Gone: "That folder isn't there any more."
- Words: "New playlist", "Make it", "Cancel", "Rename the playlist", "Find one, or name a new one", "Add n songs to", "New: x", "Not in a folder". What came of adding: playlists.js:204-212.
- Questions: "Take the cover of X off? Navidrome then makes one from its albums." / "Take it off". "Delete the playlist X with its n songs? It goes from Navidrome and every player, and can't be brought back. The songs stay in your library." / "Delete it". "Delete the folder X? The playlists in it stay. They move up one." / "Delete it". The key that cancels has the keyboard first (playlists.js:95).
- Names have at most 200 letters. In the box to add songs Enter takes the only match, or the one of that very name (playlists.js:182-190).
- The pencil's menu stands 6 px under its key and 8 px from the edges (edit.js:34-41). It closes when the page scrolls or the window changes size (:57-58) and on Tab; Home and End work in it.
- Shapes: `playlists` {audiomuse, have} → {lists[{id, name, songs, counted, seconds, cover, turn, fixed, month, folder}], pinned[ids], folders[{id, name, parent, depth, holds[up to 4 ids], counted}], why, imports} (fake.js:305, 621-633); `playlist` → the same card with pinned, tracks[songs with `at` from 1], absent?, rules?{any, parts[], order} (:737); `playlist_make` {name, songs} → {id, name}; `playlist_add` → {added, had} (:744-750); `playlist_take` {id, songs[{at, song}]}, `playlist_back` the same, `playlist_places` {id, songs[{at, song, to}]}, all from 1; `folder_make` {name, parent} → {id}.

### Several songs at once, and a song's menu (several.js, several.css; Joey, Dec 30, 2026)

- Everywhere a song stands in a list of the page: albums, playlists, daily mix, Songs, search, favorites, months, History.
- **Picking:** a pull over the rows (8 px up or down, or 24 aside), Ctrl and a click for one more, Shift and a click up to there, Ctrl+A for all of the list: the one where some are picked, or that is pointed at, or the longest. Where a page has several lists, each of these keeps to one; the years of On this day and the albums of a person are one. While some are picked a plain click picks or lets go. A pull that begins on a picked row lets go of what it passes. Within reach of an edge the page scrolls and goes on picking. A finger holds a song for 420 ms, then taps others or pulls over them.
- **The number moves, the rest of the row picks.** Pulling the number of a picked row moves all that are picked.
- **Letting go:** Escape during a pull voids that pull, Escape again lets go of all, and so do another page and anything done with them. An open menu takes the Escape first.
- **The bar** stands at the foot of the page: "3 songs", Play next, Add to queue, Add to playlist, Take out of the playlist (only in one that can be changed), and a cross. Signs alone where it has 680 px or less.
- **Undo:** "3 songs taken out" with Undo, or Ctrl+Z. The same for a row's own x and for moves.
- **The menu** (right-click, at the pointer): Play, Play next, Add to queue, Add to playlist, Take out of the playlist, Love or Take the heart back (not in the History), Watch the video, Go to the album, Go to the artist (neither on that page itself), Song radio, Pick several. The covers on Favorites have it too, without the last. On a picked one it is for all of them: the first five, and Let them go. A song that is not here yet has what its own key does.
- In a playlist, the daily mix and a month's list the cover (40) stands behind the number.
- Checks: tools/pages/several-steps.js.

---

## 14. Your months, songs that are not here yet, Apple Music imports

### Your months (medium; months.js, months.css)
Band: cover 196 (108 at 560 and less), name 700 clamp(34, 4.6cqw, 58)/.9, keys 40, play 48 in the cover's colour (months.css:4,15,19-20,55-57). Songs in two rows of 42, 214 wide, gap 8/14, sideways, fading over 70 (:24-25). "Played most this month": 12 songs in one row, 246 wide, with a plus (:27, months.js:19). Older months: cards clamp(178, 23cqw, 232), cover 56, name 700 20 (:44-48). With no playlist this month: a plus in the cover's place, "Make it".
- Without one the band says so and makes none (S:2976). The plus makes it with that song (S:2984); the song is not offered again (S:2985); it is not among the others too (S:2986). Older under it, newest first (S:2997). Low, nothing hangs out (S:2999, S:3040). Playing lines up the playlist (S:3008) or what was played most (S:3011). Its page ends with what was played most (S:3018). Can be switched off (S:3029). Without Atlas the rest stands (S:3035).
- Commands `month_played` (main.rs:791; good for 10 min, months.js:19), `month_make` (797), `playlist`, `playlist_add`.

### Songs of a playlist that are not here yet (small to medium; absent.js, absent.css)
Rows at least 56 high, columns 28 | 40 (an empty square where a cover would be) | 2fr | 1fr | 369 (less without the rate), words at .5; an 8 px square: filled in the Inbox, empty on its way, red when it did not come; 1 px line along the foot for how far (absent.css:2-18). Above: "n songs are not here yet.", "Get all n" or "Get the other n", Undo. Asked again every 30 s (absent.js:9).
- absent-steps: they stand where they belong and say how they stand (:25-27); a press on a song plays only what is here (:51); a song can be pulled past them (:66); Get it puts it on the wishlist (:70), bookmark takes it off (:73); one key for all, with Undo for those only (:77-82); refusal is said (:85); look once more for one that did not come (:88); can be hidden, and kept (:93); one in the Inbox leads there (:105).
- Commands `want_add` (1395), `want_remove` (1401), `want_again` (1425), `want_all` (1407), `want_none` (1413).

### Apple Music imports (medium; imports.js, imports.css)
A second tab "Apple Music" beside "Playlists", 700 30, gap 32 (imports.css:2-4), only while something waits. Rows: cover 56, name 500 15/21, facts mono 11, Import, bin (imports.css:10-23). Above: "Import all n", "Delete n copies". A press opens one with its songs, 34 | 2fr | 2fr | 90, at least 40 high, missing ones at .5 (:34-37). Asked every 10 s, tab goes 8 s after the last one (imports.js:9-11).
- imports-steps: no tabs with nothing to import (:14); two with how many (:29); tabs stay where they stood (:40); copies marked (:41); delete with Undo in its place (:64-66); "On its way" (:68); refusal said (:71); copies deleted with one Undo (:88-91), and one that is no copy any more is not (:94); Import all asks first (:99); the tab says it goes, and goes (:107-112).
- Commands `imports` (761), `imports_one` (767), `imports_bring` (773), `imports_delete` (779), `imports_back` (784).

**Added on checking**

- Months: "no playlist yet"; "Nothing in it yet. What you play most is one press away."; "Make it empty, or press the plus of a song below: it is made with that song in it."; "Atlas can't say just now."; "All of it is in the playlist."; "Nothing yet." (months.js:98, 134, 142). The chip of a song that was added fades in 180 ms, the next comes in over 500 ms.
- Not here yet: "n songs are not here yet. Each goes in its place once it is in your library."; "n songs went on your wishlist." (absent.js:93); key "Get it".
- Imports: "Deleted “X”", "All its songs are in another one by this name", "On its way to your playlists", "Not here yet"; the sentences are in imports.js:92-183. A row has its own cover, four covers, or a letter (:38-59).
- Shapes: `month_played` {month, since} → [songs with `heard` "31 plays"] (fake.js:649-653); absent {id, source, songs[{after (number of the song it follows), title, artist, album, seconds, wanted, line, more, stands ""|"here"|"moving"|"wrong", far 0–1, retry, again{kind, title, artist, album, source, note}}]} (absent-steps:14-22); `imports` → {lists[{id, name, here, line[], art, faces[], copy, stands, said}], left, copies[ids]} (fake.js:636; imports-steps:17-24); `imports_one` → the same with songs[{title, artist, album, here}] (:640); `imports_bring` and `imports_delete` → {ids}.

---

## 15. Smart playlists and Talk a vibe

### Smart playlists (large; smart.js, smart.css)
**Shows.** Name (typed large), facts, "It keeps itself up to date by these rules, in every player." (smart.js:284), rules, "Add a rule" with heads The song, Your listening, The library, The file; All / Any; order; at most; "Make the playlist" or "Save the changes"; the songs that fit. With no rules: five examples (smart.js:10-16).
Rule row 140 | auto | 1fr | auto, gap 12, padding 10; its subject 700 24 tracking .02em; fields 34 high, surface-2, 1px `#ffffff80`: number 76, day 190, text 210 (smart.css:10-28). Menu of rules 4 columns of 150; offers 320 wide, list 300 high (smart.css:40-44). At 760 and less the values go under the subject (:52-56).
Asked 180 ms after a change (smart.js:100).

**Must be true** (smart-steps): five examples at first (:38); "Add a rule first." (:41); four heads (:44); genres of the library to pick from (:52), typing narrows (:57), Enter takes the first (:59), the list stays open for another (:60), arrows (:64); how many and how long (:67); named after its rules until it has a name (:68); empty rules do not count (:75); what is wrong is said under the rule (:79); units of time (:88); Any (:100); order and at most (:115); a press on a song plays all from there (:119); Back finds the rules (:123); refusal said, rules stay (:129); its page says what fills it (:133); "Rule 4 isn't finished. Fill it in or take it out." with red fields (:150); Back does not go through the editor (:156); a rule made elsewhere is told and kept (:169); no connection is said, and asked again after (:187-189).
**Commands:** `rules_open` (main.rs:816), `rules_try` (825), `rules_offer` (832), `rules_save` (839).

### Talk a vibe (medium; vibe.js, vibe.css)
**Shows.** A field in display type clamp(32, 3.5vw, 58), on Explore clamp(28, 2.7vw, 42) and at most 960 wide; it grows with the words, up to 400 letters (vibe.css:9,14; vibe.js:10). Five examples 17/26 (vibe.js:8). After asking: the parts it understood as chips 13/18 (fits: ink filled; left out: dashed and struck through; vibe.css:25-28), the songs, "More like it", "Get other songs", "Keep as playlist". While it asks: songs at .45, sign breathes 1.4 s (vibe.css:39-43).
**Must be true:** Atlas warms up while typing (S:2873; good for 10 min, vibe.js:12); Enter goes to its page (S:2889); parts under the words (S:2893); pointing at a song lights its parts (S:2901); a press on a part leaves it out or counts it again, keyboard stays (S:2906-2910); more, until there are none (S:2913-2915); Back finds it as it was (S:2928); words offered as the name (S:2931); no words, no asking (S:2944); why not is said, words stay (S:2951); fits a 760 window (S:2963).
**Commands:** `vibe_ready` (803), `vibe` (809), `playlist_make`.

**Added on checking**

Smart playlists:
- "Songs that fit [All] [Any] of these rules" (the choice only with two rules or more), "Order", "At most" with "all" / "songs" / "% of them", "Shuffled anew whenever it fills.", "Or start from one of these".
- "The songs that fit now" / "The first n of m songs that fit now"; "No song fits right now. It fills once one does."; "Going through your songs…"; "Navidrome can't be reached. The songs come once it can."; "Made elsewhere. It stays as it is."
- Filling in: "Type, then Enter", "Pick from your library", "Pick a playlist", "Or another one", "Or other words", "Nothing like that in your library.", "Nothing left to pick." Name: placeholder "Name it", at most 100 letters. At 760 and less the menu has 2 columns. Keys for the songs: Play, Play Next, Play Last.
- All fields, their ways and the orders, in words: fake.js:316-338, a copy of `rules::offered`.
- Shapes (fake.js:695-725): `rules_open` {id} → {id, name, draft{any, rules[{field, way, values[], words, kept?}], sort, limit, percent, rest}, was, offered{groups[{words, fields[{id, words, from_list, ways[{id, words, takes}]}]}], orders[{id, words}]}}; takes is "", "one", "two", "some", "ago" or "day". `rules_try` {draft} → {count (null without a finished rule), seconds, songs[at most 100], open[rule numbers], wrong[{at, why}], why, name}. `rules_offer` {about, typed, but} → [{value, words, count}]. `rules_save` {id, name, draft, was, folder} → {id, name}; it refuses with "Add a rule first." / "Rule n isn't finished. Fill it in or take it out."

Talk a vibe:
- The line: height 1, tracking .012em, upper case, 1px `line-strong` under it, `ink` once something is typed (vibe.css:6-10). Send key 39 px. At most 400 letters (vibe.js:10). Placeholders "Sad, slow, like Panchiko" (Explore, vibe.js:69) and "Say what you are in the mood for" (:213). Enter sends.
- The five examples, under "Such as": "British, like Lovejoy and Panchiko. Sad, slow", "Driving at night", "90s, loud guitars, no rap", "An hour to fall asleep to", "Warm and happy, a woman sings" (vibe.js:8).
- "Going through your songs…" (:122); "Atlas picks the songs, and it can't be reached. They come once it can." (:117). A part's title: "Leave it out" / "Count it again". Keys: Play, Play Next, Play Last, "Get other songs", "Keep as playlist".
- The playlist is named after the words: signs at the end cut off, first letter large, at most 100 (vibe.js:91-94). Once all were seen, "Get other songs" begins again (:142).
- Shapes: `vibe` {words, off[ids], seen[ids]} → {parts[{id, label, off}], said[], songs[25 with `fits`[labels]], left} (fake.js:656-663); `vibe_ready` → {ready, why}.

---

## 16. Artist page (large) and "The look" (medium)

**Light.** Colours of up to 8 covers (artist.js:14). Five soft discs 120vw x 150vh at (−45vw, −55vh), (30vw, −75vh), (−60vw, 25vh), (35vw, 20vh), and 80vw x 100vh at (−5vw, −30vh) (artist.css:8-13); they drift 38 s, the even ones 31 s, the fifth 23 s, ease-in-out, there and back (:80-85). Over them a dark gradient (:15-16). A new light comes over the old in .7 s, the old goes after 900 ms (:79; artist.js:98).

**Stage.** Video or photo, height min(82vh, 62vw), fitted at 50% 28%, fading out below (artist.css:27-35). A wide still fills the window as a video does; only a still of the kind "photo", with no video, stands at the right (artist.js:161-164), min(66vw, 92vh) wide, at 50% 20% (artist.css:36). The page waits 400 ms for it (artist.js:136).

**Name.** 700, line .86, clamp(44, min(195cqw / letters, 24vh / (.2 + .8 x lines)), 320) (:49). With a stage: 105cqw, 19vh, at most 240 (:53). In another script: smaller, line 1.04 (:51,54). More than 13 letters: two lines as even as can be (artist.js:257-264). Logo in its place, made white when it is dark (:56-62).

**Keys.** 44 round, 1px `#ffffff4d` on `#0505054d`; Play 62 in the cover's colour with a 20 px sign; gap 12 (:63-68): Play, Shuffle, Play Last, heart, The look, videos. Facts: "n releases  //  n songs  //  time  //  first–last", under it since when and from where.

**Below.** Story; releases by kind (heading 700 clamp(24, 2vw, 36), :71) with "Newest first", "Oldest first", "A to Z"; the videos (section 26) right after the first kind, before the others, or alone when there are no releases (artist.js:410-414); "Not in your library" (below); "Connected with" (section 17). Empty: "Navidrome lists no albums for this artist."

**"Not in your library"** (wishes.js:475-505): asked for only near the end of the page (wishes-steps:193); after 700 ms "Asking MusicBrainz what else there is." (wishes.js:477,484); keys "Albums and EPs", "Singles", "Live, demos, remixes"; 12 cards, then "More"; bookmark on each (:201); busy is said with "Try again" (:207); nothing to show, nothing there (:210).

**Must be true**
- Name large, releases by kind with years (S:2509); light in the sleeves' colours (S:2514); no colour, still lit (S:2530); no video, photo or logo: letters (S:2615).
- Video over the photo, silent (S:2626); logo is still said as a name (S:2627); still when out of sight, on again after (S:2634-2636); another order leaves it playing (S:2639); Back brings it back playing (S:2643); none left on other pages (S:2645); one that can't play leaves the photo (S:2650).
- Play: all songs in the order on show (S:2655); Shuffle turns shuffle on (S:2661); Play Last (S:2667); another order takes this one's place, no step for Back (S:2670); long names fit the smallest window (S:2676); no cover, plain ground (S:2692).

**Commands:** `artist` (main.rs:663), `artist_look` (1155), `look_bring` (1245), `artist_story` (1595), `album` (6 at a time for the songs, artist.js:288), `artist_videos` (1266), `artist_missing` (1388), `connected` (1368), `love_mark`.

### The look (picks.js, picks.css)
A menu 340 wide at the right, 14 under the row, at most window − row − bar − 34 high, comes in .22s ease-out from −6 px (picks.css:3-34). "The look" 700 28, "Done".
- Font: list at most 232 high, rows 44, word 21; first "Agency FB", then his own with a cross, then the system faces of picks.js:12-19 that this Mac has. "Add a font", "Capitals".
- Logo: Theirs, Yours, Letters; "Add a logo", "White". Background: Video, Photo, Yours, Colours; "Add a picture"; "Or one cover, with its colours", 5 in a row. "Put everything back".
- Logo at most 1600, background 2560 (picks.js:104-105). Empty room round a logo is cut off, a dark one is shown white.
- Must be true: says how it looks now (S:4623); a font shows at once and is kept (S:4627), video plays on (S:4631); each choice (S:4633-4642); own font for every artist (S:4656), no font is refused in words (S:4661); own logo (S:4663), own picture gives the colours (S:4676); a pick that can't be kept is said (S:4684); fits the smallest window (S:4689); Esc (S:4700); another page closes it and Favorites has the picks (S:4705); font off the list, gone from the page (S:4715); one press puts all back (S:4717).
- Commands `artist_pick` (1209), `pick_bytes` (1239), `pick_file` (1227), `pick_fonts` (1215), `pick_font_drop` (1220).

**Added on checking**

- The order chosen is kept from one artist to the next (artist.js:7-9), and offered only with more than one album (:396). "Getting the songs of X." (:356).
- The top part is at least clamp(200, 36vh, 480) high, gap clamp(12, 2vh, 22) (artist.css:46-47). Name: tracking −.005em. In another script clamp(40, …17vh…, 220), with a stage 14vh and at most 180, tracking −.02em (:51, 54). Logo: min(58cqw, 26vh x wide, 21vh x √wide) (:57-58). A picked font has line 1.04 (:61). Gap between rows of the grid 24 (:76). For the evenness of two lines letters weigh 1, 1.6 or 2.3 (artist.js:249-251). Over a stage the side place is `#050505a8` (artist.css:38).
- "Not in your library": the lists are keys with their numbers; a card says "In your library" once it is here; pointed at, it has a key to find it on Soulseek (wishes.js:154-171).
- The look: `#0b0b0b`, 1px `#ffffff40`, padding 16, gap 24 (picks.css:3-5). The keys for the logo are there only when there is one (picks.js:339-359). A logo counts as dark when less than 97% of it is solid and its mean light is under .35 (:135). Why a file is refused: :113, 116, 134, 141, 234, 242.
- Shapes: `artist` → {id, name, albums[], groups[{kind, label, at[], newest[], oldest[], name[]}]}, the lists being places in `albums` (fake.js:579); `artist_look` → {video, still{…, kind "photo"|"wide"}, logo, font, caps, light, theirs{video, still, logo}, pick} (:138-149); a pick is {font{f|face}, caps, logo "own"|"letters", own_logo{f, w, h, white}, back "photo"|"colours"|"cover"|"own", own_back{f, w, h}, cover}. `pick_file` sends raw bytes with the headers `part` and `name` (picks.js:94). `artist_videos` → [{song, video{name, called, seconds, width, height}}] (fake.js:315, 392).

---

## 17. Credits, a person, and Connected (medium)

**Credits panel** (people.js:56-98; people.css). In the side place. By what they did: face 40, name 14/19, what 12/16, "n songs"; row padding 7/16 (people.css:2-14). Words: "Looking for who made this song.", "Play a song to see who made it.", "Nobody is named for this song yet: not in MusicBrainz, at Apple Music or in its file.", "Who made this song could not be asked for. ..." (people.js:56-64). Up to 40 songs are kept (people.js:87).
**Person page.** Face clamp(150, 21cqw, 300); name clamp(38, ..., 200); what they did; facts; Play, Shuffle, Play Last, "Artist page"; per album cover 60 and title 700 25/1.08, songs with what they did; "Made songs with", columns of 230 (people.css:31-56). Gone: "None of their songs are in the library any more."
**Connected**, on the artist page: cards of `--card-photo`, gap 28/16, under each the people between, "n songs here, m there", "and n more" (people.css:60-65).

**Must be true:** asked only when somebody looks (S:2205); by what they did (S:2207); photo or sign, no number for one song (S:2212); another tab keeps them, asks no more (S:2220); next song's by themselves (S:2222); nobody named (S:2224), can't be asked (S:2226); beside the lyrics in Now playing (S:2238-2242); a name opens a page (S:2248); a song plays all of theirs from there (S:2261); no photo, no way to an artist page (S:2271); smallest window (S:2276); artist's page ends with connections (S:2288), without Atlas it is as it was (S:2301).

**Commands:** `who_made` (main.rs:1333), `person` (1340), `connected` (1368).

**Added on checking**

- A person's columns are at least 230 wide, gap 4/16 (people.css:56). A photo is cut at 50% 18%; the sign for no photo is 46% on `#ffffff12` (:2-6). Panel: head at least 32 high, padding 14/16 (:18-20), heads of parts 16/16/7 (:25); at 900 and less 60vh (:28).
- Song rows 28 | 5fr | 6fr | five of auto | 48; at 760 and less without the rate (:47-54). Name clamp(38, min(185cqw / letters, 17vh / …), 200), in another script clamp(34, …13vh…, 150) (:34-35). Top part gap clamp(20, 3cqw, 44), at least clamp(180, 30vh, 380) (:31).
- Words: "On n songs here", "On n of their songs", "n songs here, m there" (people.js:162-166). "Connected with" has the key to the chain. At most 8 connected and 12 "made songs with" (engine/src/credits.rs:34-35). After a failure or an empty answer it asks again in 5 s (people.js:89).
- Shapes (fake.js:30, 423-446): `who_made` {id} → {people, parts[{name, people[{id, name, photo, did, songs}]}]}; `person` {id, have} → {id, name, photo, did, songs, artist, by[], albums[album with tracks[song with `did`]], with[{id, name, photo, songs}]}; `connected` {id, name, albums} → [{id, name, more, through[{id, name, photo, here, there}]}].

---

## 18. How are these two connected? (medium)

**Shows** (chain.js; chain.css). Two artists 260 square (170 at 700 and less), a line between with faces of 56 (40), "n people between", "Directly" or "Not yet" 42 under the line (dashed when nobody links them) (chain.css:7-30,75-78). "Pick another" chip 500 12/16, 1px `#ffffff66`. Under it every step: face 56, name, the song with whose it is and what they did (:37-45). Keys: Play the chain, Play Next, Play Last, Another way, Two other artists, Keep as playlist.
Picker: min(340, page) wide, at least 300 high, "Type a name", whom nothing links stands apart (:48-58). While it asks: .45 (:34).
Band on Explore: the two names 700 clamp(28, 2.7vw, 42), one 9 px square for each person between, at most 960 wide (:66-73).

**Must be true:** Explore has two of the day, not who is between (S:2318); a song at every step (S:2328-2330); song plays the chain from there (S:2345); another way, and after the last the first again (S:2351-2354); picker ready to type (S:2359), nobody-links apart (S:2360), over the picture with the page where it was (S:2366), accents ignored (S:2372), none (S:2374), Esc (S:2376), arrows and Enter (S:2382), beside it closes (S:2388); not linked yet, can be changed (S:2395); no answer is said, asked again (S:2399-2401); from an artist's page (S:2407); a missing song leaves words (S:2417); long names and five people fit (S:2422-2438).

**Commands:** `chain` {from, to, seen, luck, whole} (main.rs:1348), `chain_ends` (1361), `playlist_make`.

**Added on checking**

- Words: "Going through who made your songs…", "Looking who is linked…", "No artist by that name.", "Nobody links these with X yet", "Nobody links A and B yet: no song of the one names anyone who leads to the other.", "Nobody who made the music leads all the way, so this goes by way of who recorded, mixed or mastered it too.", "…The song can't be fetched right now.", "Keep it". On an artist's page the key is "With anyone else" (chain.js:54-138, 208-229, 263).
- Names of the two ends clamp(24, 3.1cqw, 40), of the steps clamp(24, 2.6cqw, 34). Fade .2s.
- Shapes (fake.js:447-463): `chain` → {from, to, between (null: nobody), people[{id, name, photo, songs, artist}], links[{song, did, who 0|1, desk}], through[ids], more}; without `whole` only `between` is filled. `chain_ends` {other} → [{id, name, between}].

---

## 19. You and this song (medium)

**Shows** (yours.js; yours.css). In the side place, in the colours of the cover. Numbers 700 58/.86, the first 46; from 560 wide all in one line at 50 (yours.css:20-34): "First played" with the date (or "Played once"), "times in all" (or "times, all that day"), "most in one week" with a 7 px white square and when.
Bars: 92 high, 64 when the window is 760 high or less, each at most 24 wide, cover colour at .66, best week white, pointed at white (:41-49,78). Under them from when, "Now".
"Often right after it": cover 40, title 14/20, artist 12/18, keys Next and Queue always in sight (:55-68).
Words: "You have not played this before.", "You played this for the first time ...", "Getting what you listened to.", "Counted up to ....", "Play a song to see since when you know it, and how often you came back.", "What was listened to is not kept on this computer yet. Open this once while connected.", "Plays next.", "At the end of the queue.", "Not in your library any more."
Times: 250 ms before it says to wait, rows can't be pressed for 500 ms after they change, Atlas looked at every 15 min (yours.js:13), what came of a press stays 4 s (:224), old light goes after 700 ms (:195; numbers fade in 200 ms, the box changes height in 400 ms cubic-bezier(.3,0,.1,1), :132,139).

**Must be true** (yours-steps): asked only when somebody looks (:56); song goes with its names, the time and the zones (:60); a bar says when and how much (:70); keys line up and say so in the row (:85-87); a press plays now and the queue is not lost (:92); Atlas once, not for each song (:94); skipping asks for first and last (:100); slow answers in words, not the old numbers (:103); nothing moves when nothing changed (:110-116); a new listen changes the number where it stands (:118); out of sight, no asking (:132); kept when pages change (:138); the light stays the song's own (:157); two quick presses play one song (:169); keyboard stays (:199-208); soft changes, never cut (:221-223); all states have room at every size (:295-297,375); offline says up to when (:332).

**Commands:** `song_past` {id, names, now, zone} (main.rs:1565), `history_look` (1558), `history_songs` (1573), `queue_add`, `queue_jump`.

**Added on checking**

- "never" is 700 34/1 (yours.css:36). Places of the discs :11-15. At 900 and less the panel is 60vh.
- "What was listened to is not kept on this computer yet…" comes from the engine (engine/src/history.rs:157). "There is nothing yet. Atlas gets what you listen to from ListenBrainz." (yours.js:63). "This song needs a connection." (:254). Under a bar "n times" / "not once" (:177). For a song never played it looks again after 5 s (:42).
- Shape (fake.js:293-300): `song_past` → {mark, times, first, lately, until, week{times, told}, bars[{told, times, best}], next[{id, title, artist, album, album_id, times}]}.

---

## 20. History (large)

**Shows** (history.js; history.css), page gap 16.
- Spans 500 13/20: All time, This year, This month, Last 7 days, then each year (:5-8). Field 276x34, up to 120 letters, for example "Radiohead last summer at night" (:9-10). Asked 140 ms after typing (history.js:13). "Read as" chips 13/18; "Press one to look for its words instead."
- Band in the light of the most played album: name 700 clamp(44, min(9cqw, 200cqw / letters), 108)/.9; numbers 700 clamp(28, 4cqw, 46): listens, of music, days, artists, songs; "n in the same time before" (:21-29).
- Year: 54 columns of squares, inset 1.5; shades `#ffffff12`, `#f6f6f447`, `80`, `bf`, `#fff`; today 1px round it, drawn over 2px; month names are keys; Less to More; arrows for years (:32-59).
- Views "Most played" and "Day by day n sessions" 700 clamp(26, 3cqw, 34), 2px under (:62-65).
- Most played: Artists 12, Albums 12, Songs 20 (two columns from 860), "New to you" 8, "More · n" (history.js:11). Song rows 34 | 40 | 1fr | keys | plays, at least 56, a line under each as long as its share (:83-93).
- Charts, three columns from 300: By the hour, By the day (170 high), What it sounds like with a mark for the own library (:101-120).
- Day by day: day 700 clamp(30, 4cqw, 44); session 232 + songs, 8 then "All n songs"; songs around a find at .5 (:123-135).
- Foot: "n listens in all, since .... They come from ListenBrainz, through Atlas."

**Must be true:** all time first (S:3626); keys (S:3629); zones go with the asking (S:3630); a day says date and number (S:3638); arrows leave what is under (S:3641-3644); a day pressed is asked for, pressed again all time (S:3646-3648); days drawn over either way (S:3653-3658); a month by name (S:3660); names, date and time read from words (S:3664), field keeps the keyboard (S:3665); a chip becomes words (S:3673); a late answer never replaces a newer one (S:3679); nothing like it (S:3682); More (S:3689); not in the library, can't be pressed (S:3690); press plays with the others here (S:3703); columns (S:3714-3717); view stays (S:3725-3732); long sessions fold (S:3739-3748), play from there (S:3750); more near the end (S:3755); Back (S:3769); new listens by themselves (S:3772); empty says where it will come from (S:3775); any size (S:3789); offline works, Atlas not asked (S:3794).

**Commands:** `history` {typed, now, zone, year} (main.rs:1544), `history_look` (every 60 s, again after 8 s; 1558), `history_more` (1551), `history_songs` (1573).

**Added on checking**

- Nothing found: "You listened to nothing like that. Try fewer words, or a longer time."; nothing at all: "There is nothing yet. Atlas gets what you listen to from ListenBrainz." (history.js:541). "None of these are in your library any more." (:223). "More of it comes as you go down." (:391).
- One day opens as Day by day, more as Most played, until one of them is pressed (history.js:410-418, 523). Under 10 hours a time is a clock, over it "n h" (:78). The same weekday or hour pressed again takes it out (:456). A session is folded only when it hides more than 2 songs (:365). Key to empty the field: "Clear".
- Chart: "Most from x to y"; pointed at "name // n // %" (:268, 275). Kinds: 116 | 1fr | 36 | 36, bar 8 high, a 2 px mark for what is owned, under .5% left out, "<1%" (history.css:115-120; history.js:288-291); "of what you played" / "of what you own". The year is at most 1400 wide (history.css:32); days apart .22, days to come at .35 (:54-55); squares of the legend 11. At 700 and less a session has one column and the legend goes (:142-147).
- Shapes (fake.js:244-291, 681-692): `history` {typed, now, zone, year} → {mark, read[{kind, label, lead, from, to}], since, all, is_all, listens, seconds, days, artists, songs, before, calendar{year, years[first, last], first, days[], shades[3], from, to, today, listens, on}, top{artists[], albums[], songs[]}, new{count, some[]}, hours[24], week[7], families[{name, colour, listens, own}], sittings{count, some[]}}; a sitting is {at, day, date, name, time, listens, found, seconds, songs[{id, title, artist, album, album_id, time, hit}]}, id null when it is not in the library. `history_look` → {new, running, why}; it is asked up to 5 times while Atlas is at it. `history_more` {typed, from} → {count, some[]}; with `before`, the `at` of the last session on show, in place of `from` it goes on from there, also when more was heard meanwhile.

---

## 21. Inbox: the frame, Waiting, Arrived (large)

**Frame** (inbox-page.js; inbox.css). Five names in one row: Waiting, Fixes, Wanted, Releases, Arrived (inbox-page.js:11), 700 30, gap 30, each with its number; at 860 and less 25 and gap 20; at 720 and less the field stands above (inbox.css:5-10,185-193). Field "Search Soulseek" 250 wide at the right (:8).
It opens with Waiting when something waits, otherwise with the tab that was open last (wishes-steps:153,178). Asks every 2 s while something moves, 15 s while not; the tab's number every 3 min (inbox.js:12); the wishlist every 15 min, 30 s while moving, 12 s while looking (wishes.js:9-11).
A row stays under the pointer while others come in (S:3947-3949).

**Waiting.** A line on how they stand, "Import the n that are ready". Cards at least 380 wide, padding 14, cover 132, in the light of the cover, title 600 17/21 two lines, artist 14/19, an 8 px square (filled when ready) (inbox.css:34-48). Keys: Import, Look at it, Throw it out. "Searches" as chips 13/18 with a cross, "Clear all" (:81-88).
Empty: "Nothing waits. What you get on Soulseek is checked by Doctor, and stands here until you import it." (inbox-page.js:67).

**Arrived.** "Just came in" first (import can be undone), then what was wanted by when it came, then "In the trash" folded, with "Put it back". Cards `--card-artist`, gap 20/16; new ones have a 4 px ink bar on top (inbox.css:91-98). Empty: inbox-page.js:167.

**Must be true**
- The tab and the Dock have the number (S:3806). Five names (S:3813). One key imports all that are ready (S:3817). The tab pressed again changes nothing (S:3820). Cards in the light of their cover (S:3821), nothing hangs out (S:3834). Words lead to what is on its way (S:3840).
- Import (S:3868); what Doctor would not do is said on that album (S:3872); throwing out asks first (S:3875).
- What came opens its album (S:3880, wishes-steps:142), import undone (S:3886), or why not (S:3888); trash (S:3895).
- Doctor away: not said to be gone (S:3898); nobody answers: said, and what was there stays (S:3901-3903). Empty (S:4014), small window (S:4019).
- News of what came marks Inbox and its tab, gone once seen; never at the first start (wishes-steps:24,150-173).

**Commands:** `inbox` (main.rs:1443), `inbox_count` (1450), `inbox_tell` (1462) with what to do: ready, out, undo, restore, look, import, apart, out-file; `badge` (1532); `soulseek_clear` (1526).

**Added on checking**

- Gap between parts 30, between tabs 32 (inbox.css:3, 9). The field is 190 at 860 and less; the cover on a card 96 at 620 and less. The square of a card at work pulses in 1.4 s.
- The key with a number is there from 2 ready ones on (inbox-page.js:56). "n on its way" / "n on their way" opens Wanted (:61-63). "Nothing waits." while something is on its way (:67). Arrived when empty: "Nothing yet. What you import, and what you wanted, stands here once it is in your library." (:167); it is grouped by when.
- Questions: "X goes to the trash and stays there for 14 days. Until then it can be put back." (inbox.js:202-203); "X goes back to the Inbox, out of your library." (:274).
- The engine gives at most 12 that came, 20 in the trash, 8 searches (engine/src/inbox.rs:28-30).
- Shape (fake.js:150-206): `inbox` {now, ahead, have} → {waiting[{key, title, artist, folder, sleeve, state "ready"|"dupe"|"look"|"nomatch"|"error"|"waiting"|"empty", words, facts, percent, doing, failed}], ready[keys], about[], moving[{user, dir, title, artist, sleeve, want, state "active"|"queued"|"partial"|"failed"|"done", words, percent, facts, files[{name, size, state, words, percent}]}], came[{id, title, artist, album, words, day, undo, doing, failed}], out[{id, title, words, doing, failed}], searches[{id, words, line, running}], soulseek{on, words, gone}, inbox_why, days, count{waiting, ready}, busy}. `inbox_count` → {waiting, ready}, or null.

---

## 22. Inbox: Wanted and Releases (medium)

**Wanted** (inbox.css:54-78; wishes.css:63-89). "On its way" first: rows 52 | 40% | 1fr | keys, gap 16, padding 7, keys 34, a 2 px line at the foot that moves 1.6s linear; a press opens the files. "Clear finished". Then "deepcrate looks for these" (or "What you want" when it is switched off) and "Do it myself". Keys on a row: look once more, find on Soulseek, hand over, bookmark. How it stands in label type with the 8 px square (red: wrong).
Words: wishes.js:314-315.

**Releases** (wishes.css:28-60). "Coming out": cards at least 380, cover 116, padding 12, the day 700 26. "New": a picker (Your artists, Guests on your songs, Singles, Not for me), cards `--card-artist`, 24 then "More · n" (wishes.js:13); bookmark 38x38, left out at .28 with "Bring back" over it. "Look again now". An album without a sleeve has its name there, 700 clamp(18, 15cqw, 44).
Words: "Nothing new in the last three months." (wishes.js:444), "Atlas is looking for new releases. It takes a couple of minutes." (:397).

**Must be true** (wishes-steps): on its way first, not on its list as well (:29-31); count (:32); each says how it stands (:33); keys in one line (:39); off says so with a way back (:47-49); hand over and back, other rows stay the same ones (:52-55); empty and switched off are said (:58-60); look once more (:64); Releases (:70-79); More (:90); picker (:92-99); wanting counts one more, nothing else moves (:105-109); refusal (:112); leave out and back (:119-124); look now (:126); small window (:185). Downloads: S:3841-3863.

**Commands:** `wishes` (main.rs:1376), `want_add` (1395), `want_remove` (1401), `want_hand_over` (1419), `want_again` (1425), `release_ignore` (1431), `releases_look` (1437), `soulseek_change` (1520), `soulseek_clear`.

**Added on checking**

- **A third list was left out: "Clean copies", "Albums you have that miss songs or skip"** (wishes.js:308-309). So Wanted has three lists.
- Empty lists: "Nothing. The bookmark on an album puts it here.", "Nothing. The person on a row brings it here." (wishes.js:314-315). "deepcrate is switched off on Atlas, so nothing is looked for by itself." "Taken off your wishlist" (:264).
- Rows glide from list to list. A row taken off stays at .45 with "Put it back". "Clear finished": "Takes them off this list. No file is touched." An open download shows its files as 1fr | 68 | at least 72. Keys: "Stop it", "Ask again for what did not come", "Take it off the list".
- What comes out: title 600 14/19, lit by its sleeve; "Some of its songs are here"; "The day is not known yet". The box to pick from is at least 236 wide (wishes.css:40). `.want-key` is 38, `#ffffff4d` on `#050505b3`; on: `#f6f6f4` with `#050505`.
- Shape (fake.js:222-242): `wishes` → {coming[], fresh[], guests[], singles[], ignored[], each {id, title, artist, artist_id, kind, type, year, day, far, album, wanted}; wants[{id, kind, title, artist, year, line, list "theirs"|"mine"|"clean", stands, far, retry, sleeve, album, quiet?, again{…}}]; arrived[{id, kind, title, artist, album, day, came, when}]; hunting, looked, looking, count{wanted, releases, arrived}}.

---

## 23. Soulseek search and the review page (large)

**Search** (inbox.js; inbox.css:104-121). Title is what was searched for, "still searching". Sort: Best first, Quality, Size, Speed (inbox.js:15). "Lossless", and "MP3 and the like" folded. 20 rows, then more (:14). Row 92 | 1fr | auto | auto (at least 100), gap 16: a 44 high plate `#f6f6f4` with the format 700 21 (lossy: outline only), folder, who has it, "Get". A row opens to its songs, "See all of the folder".
Words: "Asking around. The first answers take a few seconds." / "Nobody who is on Soulseek just now has it. Fewer words find more, and it may be there tomorrow." (inbox.js:481).

**Review** (inbox.css:125-152). Cover clamp(150, 27cqw, 300), name 700 clamp(32, 6.4cqw, 76). "Which release is it?" with rows 62 | 1fr | auto, percent 700 24, 3 px bar on the one picked; field "MusicBrainz link, or Artist - Album". "You have this already": Replace it, Add what is missing, Keep both, each with what it does (inbox.js:18-22). "Track by track" 34 | 1.1fr | 44 | 1fr | 30, at least 38 high, missing in red. "Take apart". "This folder is not in the Inbox any more." (:634).

**Must be true:** lossless first, others folded (S:3908); not asked for twice (S:3915); sorting (S:3923); all of the folder is asked for only then (S:3926-3928); got, or why not (S:3930-3932); asking (S:3941); can't be made (S:3954). Review: track by track (S:3961), what is best (S:3965), another release (S:3976), fewer songs in red (S:3978), more than one album only with their names and a yes (S:3981), import as picked (S:3984), typing stays (S:3990), other names (S:3992), put together from several downloads (S:3994-3996), then back to the Inbox (S:3998). From the wishlist (S:4006) and from the library's search (S:4010). No key under the scroll bar (S:4073).

**Commands:** `soulseek_search` (main.rs:1496), `soulseek_found` (1502), `soulseek_folder` (1508), `soulseek_take` (1514), `soulseek_change`, `inbox_review` (1456), `inbox_tell`.

**Added on checking**

- Search: "More" adds 40 (inbox.js:432). Those with a loss are unfolded when there are none without (:465). While the pointer rests on the list new ones wait behind "Show n more" (:483-495). States: "On its way", "Asked for", "Here", "Some of it came", "It did not come" (:394). `The search for "x" is in the Inbox.` (:128). "Soulseek is still being asked for the search before this one. Try again in a moment." (:109). At most 200 letters. At 620 and less 76 | 1fr | auto, without who has it.
- Review: "All files" is folded (inbox.js:704). Also "As it is", the note "From Spotify", "The files", "Not on this release", "Missing" / "In the trash", "Put together from n downloads of this album." with "Take apart", "What you have has more songs than what comes in.". Under a copy stands what of the folder it has already (`has`). When that is all of it (`whole`, `dup` "here"): "Nothing in this folder is new. It can go to the trash.", no "Add what is missing", and the key at the top is "Throw it out", without the bin beside it, until "Replace it" or "Keep both" is picked. `ask`: right under the head, "Is it the same song?" / "Are they the same songs?" with each `says` and "Yes, the same song" / "Yes, the same songs", which imports again with `dup` "merge" and `same`, the ids. Not while it waits. Keys "Import and replace", "Add what is missing" (only when there is one copy, :542), "Import beside it"; what each does: :18-22. "Replace all n". One file can be thrown out. When the folder is gone, a key "The Inbox". The field to look a release up: 300 wide, at most 300 letters.
- Shapes (fake.js:207-219, 525): `soulseek_found` → {id, words, line, running, lossless[], lossy[]}, each {user, dir, title, parent, quality, fine, facts, line, free, state, songs, files, order{quality, size, speed}, list[{name, size, time}]}; `soulseek_folder` → {songs, files, facts, list[], others[]}; `inbox_review` → {gone: true} or {key, folder, facts, doing, failed, ask[{id, says}], why, searched, waits, albums[{n, name, songs, first, options[{id ("asis" for as it is), title, artist, sleeve, percent, facts, notes[], spotify, tracks[{at, title, time, file, id, off, astray, gone}], others[{file, id, time, gone}], have[{id, title, artist, facts, more, has, whole, album (Navidrome's id, or null)}], dup "skip"|"replace"|"merge"|"keep"|"here"}]}], files[{name, size, song}]}.

---

## 24. Inbox: Fixes and repairing a song (large)

**Shows** (fixes.js; fixes.css). Cards at least 390, padding 14, cover 112. Each thing that is wrong: a sentence, the songs with a 3 px line (red from where it ends, or a red mark), a key to hear it, squares of 13 for the songs an album has, names of what is missing, 4 and "and n more" (fixes.css:7-53; fixes.js:11). "Here twice": copies side by side at least 320, cover 92, "Doctor would keep this one". "Taken out of the library" folded. "Look now". Dealt with: stays at .28 with Undo.
**Repair:** Repair this song, looking (Stop), copies (4, then "and n more"), Get, how far, Doctor plays it through, "Yours" and "New" to be heard from the same moment, put in, Undo.
Words, questions and names of keys come from the Rust side. "Asking Library Doctor." (:267), "Nothing needs a fix. Doctor plays every new song through at night, and what it finds stands here." (:379).

**Must be true:** number on this tab, not on the top one (S:4090-4091); clean copy on the way last (S:4094); each says what is wrong (S:4099); line only where something plays (S:4101); squares or a line (S:4105); names readable (S:4113); heard from a little before, queue stays (S:4121-4124); fine stays, faded, with Undo (S:4130-4139); clean copy (S:4143); two copies ask first (S:4149-4157); out only after a yes (S:4159-4161); back again (S:4167); look now and how far (S:4172); what Doctor could not do (S:4176); Back to this tab (S:4186); nothing wrong (S:4192); small (S:4196). Repair, step by step: repair-steps:29-84; nothing else on the card is drawn anew (repair-steps:46).

**Commands:** `fixes` (main.rs:1469), `fixes_count` (1476), `fixes_song` (1490), `fixes_tell` (1483), `queue_hear` (1061).

**Added on checking**

- The heading "Need a fix" is in the code but not shown (fixes.js:279). Names of missing songs are all shown up to 5 (:103). "A clean copy is on your wishlist" (:213). "The last look was not finished: …" (:377).
- The key to hear is 34; a song row 20 | 1fr | 34, gap 8/10; times of copies 700 22; rows of the other parts have padding 11; fade .25 s.
- Shape (fake.js:161-198): `fixes` → {fixes, about[], checking, wrong, check{key}, busy, count, albums[{key, title, artist, album, cover, facts, wanted, keys[], wrongs[{kind "decode"|"short"|"missing"|"report"|"cover", words, note, quote?, keys[], fine, songs[{id, disc, track, title, words, spot 0–1, ends, from, of?, quiet?, repair?}], names[], far, squares[]}]}], copies[{key, title, artist, keys[], copies[{album, cover, pick, folder, facts, note, keys[]}]}], parts[{name "twice"|"stuck"|"ghosts", title, about, count, keys[], rows[{key, title, words, keys[], lines[{words, keys[]}]}]}], out[]}.
- **Keys come from the engine whole:** {words, what{act, …}, main?, danger?, sign?, sure?{question, yes, warning}}. Pressed, `what` goes to `fixes_tell` as it is (fake.js:163-164). A repair is {state, words, note, far, hear[], copies[{id, …, keys[]}], keys[]} with acts "repair-…" (repair-steps:13-18).

---

## 25. Orbits, the map (large; stays the web one, shown inside)

docs/SWIFT.md:9 says the map stays the one from today's app, shown inside, unless it is not smooth. It is the first tab, so test early whether it is smooth in a web view.

**Around the map** (orbits.js; orbits.css)
- Count at the bottom left: number mono 34, label 10/16 tracking .18em, caption under a 282 px line (orbits.css:131-143). Captions "Orbits by decade, oldest at the centre", "Orbits by year", or grouped by sound.
- Name beside the selected song: 700 25 tracking .02em, artist and album mono 10 (:146-153).
- Left keys: Daily mix, Play song, Next, Add to queue. Right: "All genres", Rings R, Genres G, Order rings by year Y, Zoom out, Zoom in, Reset camera, Hide all but the map H. 34 high, 12 above the bar, edges max(52px, 3.6cqw) of the map's box, gap 7 (:156-168). When the map's box (not the window) is 820 or less the right keys go above the left ones (:179-181).
- Queue slides over the map in .36 s and the map gives way 12 px beside it (S:639, S:641-643).
- Letter keys work anywhere on the map unless something is typed (orbits.js:128-141).
- Notes stay 2.6 s and take no presses (orbits.css:85-90).

**Mouse.** A click selects at once and plays after 300 ms (orbits.js:204); a second within 600 ms opens the album (orbits.js:194; a second press still held when the first one's song is due holds it back, :338). The other button selects only. Held .2 s it lifts the song, to drop on the player bar. Drag turns, Shift+drag pans, wheel zooms.

**Must be true** (outside the drawing itself): on show before Navidrome has answered (S:200); plays are taken over without drawing anew (S:204); new songs wait while a hand is on it (S:218); failures only in the record (S:230); an answer while another page is open changes nothing (S:242); right-click leaves the music alone (S:276); queue keys use the selected song (S:284); H, Esc, double click beside the dots (S:346-381); Back restores filter and camera (S:389-394); click, two clicks (S:432-441); hold, carry, drop on the bar (S:976-983); nothing drawn while nothing moves or when covered (S:884, S:965); one opening per start of the app (S:1365-1383); saved map opens offline (S:1457); empty library (S:1474).

**What must cross between Swift and the web view.** To the map: songs, playing song, music on or off, whether it is covered or hidden, the room it has, less motion. From it: play, queue next or last, select, open album or mix, a song lifted and where it is let go, hide or show the rest, lines for the record, that the opening has been shown.

**Commands:** `orbit_library` {have, saved} (main.rs:688), `queue_play`, `queue_add`.
Not read: orbit-map.js, orbit-grain.js, orbit-ground.js, orbit-look.js.

**Added on checking**

- At 980 and less (of the map's box, not the window) keys have padding 8 and gap 4 (orbits.css:173-176). Play song is a pill, `#ededed` with `#0a0a0a` (:164-167). Ground `#0a0a0a`, crosshair (:116-120). Alone: "H or Esc brings the rest back" for 4 s (:112-115; orbits.js:183).
- It opens from the saved copy and then asks anew (orbits.js:35-44). "Reading your whole library for the first time. This can take a minute." (:42). "No playable songs in this library yet." (:57). At the start of the app the header and the bar wait at most 2.5 s for the opening (:19); a press or a key ends it; with less motion there is none (:456-465).
- Zoom .45 to 12, steps .8 and 1.25 (orbits.js:242-249). Second line "n albums / n artists / n hours" (:290). At a song "time / n plays" (:312). A genre keeps the selection or picks a song in it (:298-304).
- Under 4 px of movement it is still a click; pulling with the other button moves the map; wheel factor .0016, pinch .009; a double click beside the songs hides the rest; Home, arrows, + and − work (orbit-map.js:960-1138). Drawn at most at 2 dots per point.
- The map rests under the room, a video, Settings, Now playing and what's new (orbits.js:408-421).
- Shape (fake.js:590-613): `orbit_library` {have, saved} → null (nothing saved), or {mark, took{songs, asks, atlas, kept}, page[{song, plays, year, family 0–8, g (3 numbers, or null), colour "#rrggbb" or null}]}.

---

## 26. Music videos (medium to large)

**Shows** (watch.js; watch.css). Black over the whole window, growing out of the cover in 560 ms cubic-bezier(.3,.1,.15,1), closing in 420 ms (watch.js:17,108). Behind it a glow of itself, blur 48, brightness .44 (watch.css:7). Title 700 clamp(30, 4.2vw, 64)/.95, artist 500 16; line 5 px; keys 44, main 58; times mono 500 15 (:18-45). Keys go after 2600 ms without the mouse.
On an artist's page a row "Videos": clamp(210, 21vw, 330) wide, 16:9, a 40 px play sign (:70-80).

**Keys.** Space; Left, Right 5 s; Up, Down volume; Cmd+Left, Cmd+Right previous, next; F whole screen; Esc leaves whole screen, then closes. A click plays or pauses, a double click is whole screen.
**Words.** "Loading", "This video can't be played here." with "Try again" and "Close", "This is another video of the song." with "Keep it" and "Undo", "This song's video isn't on the NAS any more." (watch.js:125,344,375).

**Must be true:** no video, no key (S:4208); key on the bar and on the cover in Now playing (S:4212-4216); out of the cover, the song stands still (S:4230-4231); media keys are the video's (S:4232); keys go and come (S:4237-4245); as loud as the music (S:4251); F, Esc (S:4256-4260); goes on where it was left (S:4262); not this video, Undo, another one (S:4268-4275); seen to the end, the queue goes on (S:4282); an artist's videos in a row (S:4292-4312); why it does not come (S:4316-4321); smallest window (S:4334).

**Commands:** `video_songs` (main.rs:1252, every 5 min, watch.js:14), `video_of` (1259), `artist_videos` (1266), `video_shown` (1284), `video_trouble` (1293), `video_wrong` (1273), `queue_ended` (1055), `room_whole` (509).

**Added on checking**

- "Loading" only after 700 ms; on another try "why Trying again." (watch.js:17, 327). `"X" won't show this video any more.` with Undo and Close (:380). The key is called "Not this video" (index.html:283). It opens in 560 ms cubic-bezier(.3, .1, .15, 1) and closes in 420 ms cubic-bezier(.7, 0, .75, .9) (:17, 108).
- Where a video was left is kept when it was past 5 s and under 92% (watch.js:160). Previous after 4 s goes to the start (:459). Volume is cubed (:280). Up and Down change it by 5 and repeat. After a failure who has videos is asked again in 1 min (:14). The glow behind is 9%, drawn every 120 ms (:396-404).
- Dark on the way to the whole screen 260 and back 420 ms. Line 24 high, its grip 6 x 19. Volume clamp(80, 9vw, 130). Gap of the keys 14. Still to film .4 s. At a height of 520 and less the title is 26.
- Row on the artist's page: key "Watch the n videos"; a card says "album · time" and has the album's cover when there is no still. Keys on the video: "The video before", "The next video", "Whole screen" / "Leave the whole screen", "Close the video".

---

## 27. Across the room (medium)

**Shows** (room.js; room.css). The whole screen: cover min(34vw, 58vh) with shadow `0 3vh 9vh #0008`, title in the artist's font, artist 500 max(18, 2.9vh); at the other side the words max(30, min(4.1vw, 7.6vh))/1.13 tracking −.018em. No words: cover min(44vw, 72vh). Sides 6vw, gap 5vw (room.css:22-66). All of it drifts, 230 s a round, at most 1.7vw and 1.6vh (:68-79). No mouse pointer.
**Times.** Asks the rule every 4 s; a nudge under 6 px does nothing; 2600 ms of grace; a scene leaves in 550, waits up to 1500, is turned round after 6 min; a video 9 s (room.js:18-21).
**Controls.** The player's keys steer it and it stays; any other key or a move of the mouse ends it. Settings: Comes by itself, After, It shows (Covers and artists, Covers, Artists' videos; room.js:24), Show it now.

**Must be true:** the rule decides (S:3368); dark first (S:3377); cover, title, words (S:3382-3392); fits television, laptop, small window (S:3407); mouse that only shook (S:3421); player's keys (S:3425); next song the other way round (S:3428); no words, words without times (S:3430-3436); a long song is turned (S:3438); a scene is gone before the next (S:3450); mouse brings the page back as it was (S:3454); F (S:3463); other keys end it and do nothing else (S:3465); stays away from a question (S:3475); key on Now playing (S:3488); moving covers and videos have their turns (S:3491-3560); less motion (S:3567); settings (S:3600-3613).

**Commands:** `room` (main.rs:471), `room_set` (478), `room_ask` {told} (496), `room_whole` (509). In Swift, keeping the screen awake and the whole screen are the app's own work.

**Added on checking**

- **When it comes** (engine/src/room.rs:127-150): it is on, music plays, ATLAS is in front, no question and no news is open, no sleep timer runs, and nothing was touched for the chosen minutes, by the computer's own count too. It goes after 20 s of silence (:13) and when ATLAS is no longer in front, unless it was called by hand. Minutes 1, 3, 5 or 10; as delivered on, 3 minutes, both kinds (:16, 34). The screen is kept awake only on mains, unless called by hand.
- Times (room.js:74, 101, 122, 151): the dark comes in 1800 ms (420 by hand), light 1500, leaving 200 and then 420. A scene comes in 1.1 s and goes in .5 s, a film in 1.4 s (room.css:68-71).
- Title sizes: room.css:29-48; over 34 letters it is broken into even lines (room.js:332); a logo in its place. Covers and videos take turns (:309-314). Words being sung white, the others `#ffffff8c`.
- Shapes: `room` → {on, minutes, shows "both"|…, choices[1, 3, 5, 10]} (fake.js:45, 815); `room_ask` {told{music, still, shown, by_hand, busy, sleeps}} → "come", "go" or "stay".

---

## 28. Moving covers (medium)

(moving.js; moving.css) A video over the still cover on the album page and in Now playing, small ones in grids and on the bar. Comes in 900 ms, goes in 700, asked for after 350 (moving.js:11). At most 32 small ones at once, after 160 ms (:277).
**Must be true:** over the still one, no sound (S:3122-3130); on again after Back (S:3135); nothing behind Settings (S:3137); with the music in Now playing (S:3141-3156); fades to another album (S:3158); skipping asks for nothing (S:3162); less motion: none (S:3166); small one stands in while the large one is on its way, and takes over in time (S:3172-3191); trouble (S:3204-3225); in grids only those in sight (S:3233-3240).
**Commands:** `moving_albums` (main.rs:1299), `moving_small` (1306), `moving_cover` (1313), `moving_anew` (1320), `moving_far` (1327).

**Added on checking**

- The large one has 250 ms before the small one is asked for too (moving.js:11, 75-77). A large one with no picture after 3 s has the small one asked for (:14, 91); 20 s more and it is given up (:186). Where the large one takes over from the small one, it is made ready .6 s ahead (:16). In sight means 15% of it.
- Shapes: `moving_albums` → [album ids] (fake.js:415); `moving_far` → [done, all] in bytes (:407).

---

## 29. Settings, changelog, Log, updates (medium to large)

**Shows** (settings.js:20-80; settings.css; index.html:110-152). Tabs Settings, Log, Roadmap; field "Find a setting" at the right, clamp(140, 28cqw, 240). At most 1080 wide, gap 32 (settings.css:4,7). List of parts 150 wide that stays, gap 24 (:41-45). Heading 700 26, row padding 13, name 15/21, what 12/16 at most 60ch (:51-55). Keys to choose from 13/18, padding 6/12 (:60-68).
Changelog: the newest in one line (figure 700 40, title 700 22), pressed it opens; four before it (settings.js:257), "All n updates", "See it" (settings.css:11-38).

**The settings** (names and words as in settings.js)
| Part | Settings |
|---|---|
| Playing | Keep playing (:22), How close they fit (:24, slider 0 to 100 by 5: Any song, Loose, Fairly close, Close, Closest), Mix songs into each other (:26) |
| Sound | Plays through, Player: Engine or Web (:32) |
| Lyrics | How they sound (:36) |
| Now playing | The artist's look (:40), The artist's logo (:42), Hide the tabs (:44) |
| Tabs and Dock | Tabs show (:48), Inbox number on the icon (:50) |
| Lists | Songs show (:54), Albums show (:56), Photos of artists (:58), Songs that are not here yet (:60), Your months (:62), AudioMuse playlists (:64) |
| Across the room | Comes by itself (:68), After (:70), It shows (:72), Show it now (:74) |
| Updates | GitHub key (:77) |

**Log:** all of what happened, up to 400 lines, "Copy it all", then "Copied" for 2 s (:323).
**Nothing found:** "No setting says that. The field at the top of the window searches your music." (:240).

**Must be true** (settings-steps): newest on top in one line (:15), opens (:21), four before (:27), all (:31); every setting has a name, a line and something to set it with (:37), no name twice (:44); list on the left goes and marks (:49); search marks words and hides the changelog (:60); Esc empties, then leaves (:71,88); what is found can be set there (:75); Log fills the window and copies (:79-83); smaller windows (:95). Updates: S:4831-4852; an answer never restarts by itself (S:4850).
**Only for web pages:** taking new pages while a song plays (`update_show`, `update_alive`, S:4855-4933). A Swift app has nothing to swap: it needs its own way to update, and that is not decided.

**Commands:** `autoplay`, `autoplay_set`, `queue_mix`, `sound_out` (main.rs:1617), `sound_pick` (1627), `player_switch` (1113), `room`, `room_set`, `update` (update.rs:214), `update_check` (240), `update_key` (247), `update_restart` (265).

**Added on checking**

- Tabs stand as History's. Changelog rows 34 | 1fr | 52 | 96, with "Update", "Version x", "New", "Better", "Not out yet". Settings that do nothing at the moment are at .45. Marked words are a block of `ink` (settings.css:58). At 720 and less there is no list at the left; at 560 and less keys stand under their words (:82-98).
- Update words (updates.js:181-188): "This copy runs from the source code. Its updates come with git pull."; "ATLAS gets no updates yet. It needs a GitHub key that can read joekia/atlas and nothing else."; "An update is coming in."; "An update is here. It goes in when you pause for a moment."; "There is a new version of ATLAS. It comes in by itself once it is built."; "A new version is ready. It takes this one's place when you close ATLAS."; "Up to date.". Keys "Check now", "Restart now", "Save"; "Asking GitHub.". On the bar "Updated: x" for 6 s (:173). These are the words for today's app; what a Swift app would say is open.
- Log: "Could not be copied" (settings.js:322). Words of the player's switch: :32.
- Shapes (fake.js:831, 871): `sound_out` → {said, wrong, chosen, devices[{name, said, chosen}]}; `update` → {version, state "current"|…, why, on_show, newest{number, title, made}, looked}; `player_lines` {since} → {lines[], upto}.

---

## 30. Roadmap (small)

(roadmap.js; roadmap.css) A tab in Settings. "The next n ideas" is a small data line, mono 12/16, not large type (roadmap.js:107); "Your ideas, one a week, on Fridays. ATLAS says what is new when one is in, and it leaves this list." (:108). The list :30-46, the first one larger (roadmap.css:28-32). "Down the road" is the large type, 700 clamp(40, 5vw, 80), clamp(56, 7vw, 110) above it (roadmap.css:35), with drawings 16:9.5 made of loved covers (:35-39). Ends with the small line of :111, which speaks of Claude Code.
**Must be true:** S:4344, S:4347, S:4352, S:4356. A release that is in has left the list (news-steps:723).
**Command:** `favorites`.

**Added on checking**

- Sizes: names clamp(22, 2.4cqw, 32), numbers clamp(30, 4cqw, 52); the first one clamp(30, 4cqw, 56) and clamp(56, 9cqw, 120) (roadmap.css:23-32). Label of the first: "Next up".
- 17 ideas are listed; those that news.js has are left out (roadmap.js:29-47, 105). With one left "The last idea", with none "Every idea is in" and "Everything that stood here is in the app." (:107-108).
- Down the road has two rows, "Rebuilt in Swift, for Mac, iPhone and iPad" and "ATLAS on Windows", labelled "Later", with "Ideas" and "Needed from you".

---

## 31. What's new (medium)

**Shows** (news-screen.js, news.js, news-drawings.js; news.css). Over everything but the player bar. Comes in .6 s (news.css:9). ATLAS clamp(28, 2.35vw, 40), "What's new  //  Release n  //  date", a cross. Words left, drawing right, 5fr to 6fr, gap clamp(28, 5vw, 88); name 700 clamp(54, min(7.4vw, 14.4vh), 132)/.86; line clamp(16, 1.3vw, 20)/1.5; "Where it is", "Show me"; "Also in it" along the bottom; with several: their names, Back, Next, Done (:24-69).
It opens by itself once for each release, when nothing plays and nothing is in the way. While a song plays: a line on the bar for 8 s (news-screen.js:36) and a square on the Settings key.
**Keys.** Right, Enter: next. Left: back. Esc closes. Space still plays.

**Must be true** (news-steps): library first, then by itself (:57-59); counted as seen (:60); nothing under it reachable (:63); Space (:78-82); Done (:89-95); from the changelog (:98-110); Show me (:116); not again (:131); several, newest first (:137-152); never before sign-in, over typing or a question (:168-182); with a song only the bar and the square (:188-209); over the map alone, a hidden window, a video or the picture for the whole screen it waits (:346-392,468-576,751-755); sizes (:292-310,626-717).
**Command:** `favorites` for its covers. The one release now in it: "You and this song", 25 December 2026.

**Added on checking**

- Goes in .45 s. Names over 26 letters clamp(38, min(5vw, 9.6vh), 88)/.92 (news.css:37). Words come up 14 px in .7 s cubic-bezier(.3, 0, .1, 1) (:90-91), light in .9 s. A drawing is at most 720 wide, the names of releases at least 136.
- Right on the last page stays there: only Enter or "Done" closes (news-screen.js:309-311). Cmd+F, Cmd+K, Cmd+, and `/` close it and do their work (:306). Date as "Dec 25, 2026". On the bar "Release n is in: name" (:348).
- It opens after three calm looks 300 ms apart (news-screen.js:377-391), and waits up to 6 s for its covers, 1.5 s when it was asked for (:38). The places it can point to: NEWS_PLACES (:14-29). Shape of an entry: news.js:4-12.

---

## 32. Mini player (medium)

**Window** (engine/src/mini.rs:43-48; mini.html; mini.css). Strip 380x104 or with the cover 300x416, 24 from the screen's edge the first time (mini.rs:11), corner 20, 1px `#ffffff2e` at the edge, over all other apps, moved by anything that is not a key. The first press counts.
- Strip: columns 104 | 30 | 38 | 30 | 1fr | 30 | 26, rows 46/34/14, padding 5/10/5/0 (mini.css:9-14). Cover form: rows 300/50/14/42 (:83).
- Title 600 14/19 tracking −.012em, artist 12/16 `#ffffffc2` (cover form 15/20, 13/17) (:38-39,93-94). Time mono 10.5/14. Keys 30, play 34 (38) `#f6f6f4`, small ones 24. Line 3 px (:68).
- Five discs in the cover's colours drift while the music plays (:23-25). Another song comes over the old one in 420 ms ease-in-out; form change: out in 110, back within 700 (mini.js:15).

**Controls.** Previous, Play, Next, heart, line, pin, the other form, back to ATLAS, close. Space, Cmd+Right, Cmd+Left.
**Words.** "Nothing is playing", "Pin: it stays when you hide ATLAS", "Pinned: it stays when you hide ATLAS. Press to let it go", "Larger, with the cover", "Smaller", "Back to ATLAS", "Close the mini player"; on the bar "Mini player, over your other apps".

**Must be true** (mini-steps): key at the end of the bar (:57); told only while it is open (:68,166); empty before it knows (:74); song, cover, colours, place (:76-82); nothing cut (:84); pin (:93-103,174); Space once (:111); line shows the hand, jumps once (:122-128); form change (:144-157); moving cover (:184); no cover (:191); goes by a video while one is on (:200-205); nothing playing (:214); less motion (:235); hours (:236).

**Commands:** `mini` (main.rs:2043), `mini_toggle` (2049), `mini_turn` (2062), `mini_pinned` (2083), `mini_pin` (2089), `mini_back` (2101), `moving_small`. In one Swift app both windows can read the same player state, so the messages between them (pop.js, every 500 ms) are not needed.

**Added on checking**

- The discs are 90vmax and go round in 23, 29, 26, 34 and 31 s; places mini.js:110. Under the words `#05050547` (mini.css:28). Hours are shown only as wide as the strip has room for (mini.js:65). The line let go waits at most 1.5 s for the player (:126). Pointed at `#ffffff66`, small keys `#ffffffc2`. Without a title: "No title".
- The window opens at the bottom right of the screen the large one is on, later where it was left, and grows away from the nearest edges (engine/src/mini.rs:107-136). It is on every desktop, always on top, can't be resized, and the first press on it counts (app/src/main.rs:1916-1930).
- Closing the large window while the small one is open only hides it (main.rs:2113-2126). Closing the small one brings the large one back (:2130-2137). When it is not pinned it hides with ATLAS.
- What the two windows tell each other: pop.js:24-35.

---

# Suggested building order after the player and Now playing

Order by what others stand on, then by what is used most. My judgement, not something the repo lays down.

1. **Foundations** (1), and **a trial of the map in a web view** (25) at the same time. If it is not smooth, that changes the plan, so find out first.
2. **Shell:** sign-in (2), top row and window (3), pages with Back, keyboard (4), no connection (5).
3. **Library:** song row, cards and grids, Show menu, Library tab (6), lists (7), album page and story (8), search (9).
4. **Side place and queue** (10). Lyrics come from Now playing.
5. **Menus, boxes, playlists and folders** (13), then months and songs not here yet (14).
6. **Explore and Daily mix** (11), **Favorites** (12).
7. **Artist page** (16), then The look, credits and people (17), then the chain (18), and its band on Explore.
8. **History** (20), then **You and this song** (19), which uses the same listens.
9. **Orbits** for real (25): the parts round it, dropping a song on the bar, the opening.
10. **Settings, changelog, Log** (29). Each switch is added with the thing it switches; this step makes the page whole.
11. **Inbox:** Wanted and Releases (22), frame with Waiting and Arrived (21), Soulseek and review (23), Fixes and repair (24). Then "Not in your library" on the artist page, and the keys of songs not here yet.
12. **Smart playlists, Talk a vibe** (15), **Apple Music imports** (14).
13. **Moving covers** (28), **music videos** (26), **Across the room** (27), **mini player** (32).
14. **Roadmap** (30), **What's new** (31).

## What depends on what

| This | Needs |
|---|---|
| Every page | tokens, controls, pages with Back, cover loading, `available` for the ↓ mark |
| Coloured light (album, artist, person, chain, Favorites, months, History, Inbox cards, You and this song, mini player) | the port of colours.js |
| Album, playlist, History, search, person, chain, vibe, smart playlists | the song row and the queue commands |
| Queue menu, playlist pencil, sleep timer | the menu and the question box |
| Queue | bar and engine from the player; Keep as playlist needs `playlist_make` |
| Your months, absent songs, imports | playlists; Atlas; absent songs also need the wishlist |
| Explore | mix; the vibe line and the chain band can come later |
| Favorites, Now playing's look, Across the room | `artist_look` and the picks |
| Artist page | light, look, stories; later videos, connections, "Not in your library" |
| You and this song | side place; `history_look` and `song_past` |
| Orbits | bar (for dropping a song), queue, album page, web view |
| Wanted, artist's missing part, absent songs | one wishlist (`wishes`, `want_*`) |
| Fixes | `queue_hear`, which lyrics search uses too |
| Moving covers | album page, Now playing, grids |
| Videos | queue, bar, the whole screen shared with Across the room |
| Across the room | Now playing (words, colours), artist's look, moving covers, videos |
| What's new | bar, changelog, Settings key, and that room, video and map alone can say they are in the way |
| Mini player | player state, moving covers; its keys go to a video while one is on |

Away from home, these stop and say so while the rest goes on: Atlas (folders, pins, vibe, credits, chain, History, Inbox, lyrics search), Navidrome (new pages, search, edits), Library Doctor (Fixes, Waiting), Soulseek.

# More checks, not named in the sections above

From `tools/pages/`, in the words of the checks. The ones about the player bar and Now playing alone are left out.

**3.** S:4392 the tabs have their signs and names, Explore beside Orbits; S:4409 with only names there is no sign; S:4410 "…" is kept for the next time; S:4427 a pointer over the song leaves them there; S:4433 then they go again; S:4435 the keyboard brings them back as well; S:4441 back in the library they are there; row-steps:24 the page asks how the window is, and has room for the buttons; row-steps:26 the word is gone from the row, and stays on what's new; row-steps:53 a press on a tab opens it; row-steps:55 a press on the back key goes back; row-steps:58 a press on the search is for typing; row-steps:104 a press there moves the window and not the map; row-steps:106 and one below it is the map's; row-steps:127 where the window has a title bar the row leaves no room, and is only a row.

**7.** S:2025 pointed at, a song shows Next, Queue and List; S:2046 a switch that is on is filled, and one that is off is an outline with its name in grey; S:2054 switched on, genres, tempo, plays and size show; S:2055 the key from Atlas is there; S:2070 on Albums it has what albums show; S:2079 on Artists it has the photos; S:2454 everyone has a card with their name and how much there is of them; S:2458 photos and covers come in, and a sign for who has neither; S:2461 the first of a letter carries it, and there is a row of them; S:2477 a new pick is on the card when you come back; S:2478 and who has which photo was asked for twice; S:2482 without photos it is the list of names; S:2488 which is kept, and asks for no photos; S:2491 and they come back.

**8.** S:2126 an artist has a story too, and since when and from where.

**9.** lines-steps:29 none is wider than its room.

**10.** S:1629 a song's menu; S:1653 the moon has the sleep timer; S:1695 the name of where they are from goes there; S:1699 and so does its cover; S:1701 songs played from an album say so; S:1703 a press on a song plays it; S:1720 the record says where the queue came from; S:1728 songs that autoplay lined up stand under a heading of their own; S:1738 the switch turns autoplay off and says so; S:1742 and on again; S:1766 and off again; S:2230 the lyrics take their place; S:2232 and they the lyrics'; S:2234 the same key puts the queue back.

**12.** S:3284 every song has its cover, as large as the others and in one line with them; S:3300 the row under the pointer has a heart to press, beside its other keys; S:3319 taken back elsewhere, it is taken back on the page that was kept; S:3334 song, artist and album on the bar are all underlined under the pointer, with room for the line.

**13.** S:2706 the playlists are on show; S:2788 Back shows the playlists with the new name; S:2825 the pin on a card stays out of sight until it is pointed at; S:2836 a card in the list has the same pencil; S:2843 and is changed where it stands; S:2849 and opens; S:2852 it can be unpinned on its own page; S:2855 and is back among the others; S:4758 a folder opens with what is in it; S:4762 an empty folder says what to do; S:4766 dropped on the way up, it goes there; S:4786 and Back shows it gone from the top.

**14.** S:2977 what was played most since the first of the month is offered; S:2988 the next one goes into it; S:2998 a month has its cover at the left and its name at the right; S:3014 another month opens, with nothing offered at its end; S:3023 where a plus adds it; S:3031 and they come back; absent-steps:28 the playlist says how many; absent-steps:29 only what did not come can be looked for again; absent-steps:30 an album that is wanted is not taken off from here; absent-steps:53 one that is not here plays nothing; absent-steps:71 with one left there is no key for all; absent-steps:95 and shown again; absent-steps:109 a playlist that misses nothing has neither rows nor a switch for it; imports-steps:35 the tab lists what waits; imports-steps:36 Playlists stays the part that is open, and there is no Show key; imports-steps:42 the covers: four albums, one, its own, and a letter; imports-steps:76 a press on one opens it, with what is missing greyed; imports-steps:80 deleted there, the tab comes back with its Undo; imports-steps:83 one that is made leaves the tab, and a deleted one keeps its line; imports-steps:101 Cancel leaves it all; imports-steps:105 the trash can above asks with a warning; imports-steps:110 with nothing left it says that the tab goes; imports-steps:125 the other tab leads back.

**15.** S:2868 Explore has a line to say a vibe on, at the left under the daily mix; S:2876 the line grows with what is typed, and no more than that; S:2891 the songs come; S:2894 nothing hangs out of the page; S:2895 the colours of its covers lie behind it; S:2904 a press on a song plays all of them from there; S:2918 other words make another list; S:2921 other songs take the place of these; S:2934 it is kept as a playlist and opened; S:2940 Playlists leads to it as well, ready to type; S:2946 one of the examples is asked for with a press; S:2953 it is asked for again with the page; S:2957 with no song there is a sentence, and nothing to press but the parts; smart-steps:49 Esc closes it; smart-steps:66 a press elsewhere closes it; smart-steps:72 a rule with nothing to fill in counts at once; smart-steps:83 and gone when it is put right; smart-steps:91 nothing lies over something else; smart-steps:104 a rule goes with a press, and so does one of its genres; smart-steps:107 another way to say it keeps the number; smart-steps:112 words are taken when the field is left; smart-steps:137 Back goes to the playlists, where the new one stands; smart-steps:143 the pencil has the rules too; smart-steps:146 the rules open with what is in them, under the name; smart-steps:162 an example fills in its rules; smart-steps:176 in a window … wide all of it is there; smart-steps:179 and so is the list of rules.

**16.** S:2673 an album has a light of its own, not the artist's; S:2675 Back brings the artist's page back lit; S:4668 it can have its own colours; S:4698 it goes on with the page when that is drawn in another order.

**17.** S:2254 what they did fits beside each song; S:2267 who they made songs with is at the end; S:2273 Back leads to the one before; S:2278 nothing hangs out of the page; S:2294 with the photos of the Artists tab; S:2298 a press on who connects them opens theirs; S:2303 somebody who is gone says so; S:2305 the credits are kept when the pages change.

**18.** S:2325 a press leads to them, and it says what it is at; S:2339 what they did fits beside each song; S:2386 where the page was a little further down, what is typed is in sight; S:2391 two others are drawn with a press; S:2420 nothing hangs out of the page; S:2440 nothing hangs out of the page.

**20.** S:3631 what was played most stands in its parts; S:3669 a key changes the date and leaves the rest; S:3685 the cross goes back to all time; S:3696 the counts of the songs stand in one line; S:3711 and one of its keys adds it to the queue; S:3758 with names, a session shows what was found in it; S:3763 and the others around it, paler; S:3796 a song that is not on this computer says that it needs one.

**21.** S:3826 the field for Soulseek is on the right, at the top; S:3877 and then it is gone from the Inbox.

**22.** wishes-steps:38 nothing hangs out of its row; wishes-steps:71 each that comes out has its day and the light of its cover; wishes-steps:76 they stand two beside each other; wishes-steps:77 an album nobody has a sleeve of has its name there; wishes-steps:78 what is on the list is marked, and nothing hangs out of its card; wishes-steps:79 new ones stand in a grid, so many at first, with one key that says whose; wishes-steps:83 a card has its bookmark at once, and the others when it is pointed at; wishes-steps:131 what just came in is not there twice; wishes-steps:135 both kinds of cards are of one size, in one grid; wishes-steps:144 and Back is at the same tab.

**23.** S:3921 there is more, and the ones with a loss; S:3987 one that is not here yet is just imported; S:4023 nor of a search.

**24.** S:4126 a song that Navidrome does not have says so on its album; S:4181 the other tab is as it was; S:4184 a title opens its album.

**25.** S:201 and nothing says that something is still on its way; S:208 the record says which part of it took how long; S:220 then it takes the old one's place, with the camera where it was and the keyboard on it; S:246 back on the map, it is asked for again, and the songs that came since are there; S:259 online opens Orbits with exactly one pickable point per recording; S:280 the map's keys are signs with their names for the pointer and a screen reader; S:291 Enter plays the selected recording exactly once; S:309 Space on the map is the player's Play and Pause, and starts nothing over; S:313 a key pressed after a click draws no frame round the window; S:316 Tab to the map still shows where the keyboard is; S:319 Genres keeps the selection when the shape changes; S:321 the sound map is made smaller about a point 360 from the map's right edge and 170 from its top; S:329 map keys turn, pan and zoom without touching the transport; S:334 genre filter counts only matching tracks and keeps a visible selection; S:387 leaving the map brings the header and the player back; S:444 Back is the map, with that song selected; S:447 a click on the song's name plays it too; S:450 and two go to the album; S:467 zoomed out, each decade that is named has room to itself; S:489 no dots or rings are drawn under the player bar; S:492 the cover's colours lie where the songs are, and there are none where there are no songs; S:529 a zoom starts softly and eases to a stop, with hardly a swing; S:531 the dot under the pointer stays there all the while; S:534 so does a trackpad's flick, that slows down by itself; S:537 at the closest the map gives way and springs back; S:540 a pan eases in and out too; S:549 while it is held, the map stays under the pointer; S:566 let go, it goes on a little and eases to a stop; S:572 a turn goes on as well; S:581 it is still going when the hand comes; S:584 and a hand on the map stops it; S:587 held still and let go, it stays; S:589 home is a glide without the bounce; S:597 asked again with nothing new, the map says nothing; S:648 the map's two rows of keys stand clear of each other; S:649 Daily mix stands to the left of Play song; S:658 it opens today's mix, and Back is the map again; S:662 the map, queue and global controls fit at minimum size; S:803 from close by the grain puts no more points into the window than it holds at home, wherever the camera is and however the disc is tilted; S:805 and the window stays full: just past home hardly a point more is drawn, at zoom 2 the window holds nine tenths of home's, and from close by all the copies are drawn; S:841 a quick move of the camera writes nothing into What happened; S:842 a slow one writes one line there, of numbers only: what the move was, how fast its pictures came and how much grain they had; S:844 the line says where the camera stood when the move began, not where its first picture had brought it; S:845 and it is not written while the next move has begun and has no picture yet, but after that move; S:846 and not another within ten seconds; S:851 and in order by year too; S:869 a song is drawn in its album's colour, and one whose album has none in its genre's; S:870 the count is small, in the face of the data, inside the frame at the bottom left; S:875 what the selected song is and how the map is worked is said to a screen reader, and not shown; S:887 after the pointer has crossed it, it rests again; S:892 while a song plays the map drifts; S:911 a pointer that rests on the map beside the songs does not hold it; S:914 nor does one on the top row; S:918 nor does one at the top of the map alone, as in full screen; S:925 among the songs it holds the map, so that a song can be pressed…; S:928 on no song it lets go after some seconds; S:937 and a song that drifts by under it does not stop the map again; S:947 a pointer that moves takes hold again, and on a song it holds the map for as long as it is there…; S:969 paused, the map comes to rest again; S:1001 what it says there is a note: a song under it can be pointed at, and it goes by itself; S:1007 and what says that something went wrong stays, and takes the pointer; S:1015 a short click still plays the song, and the screen reader is told which; S:1036 a press holds its song a fifth of a second after the button went down, however slowly the pictures come; S:1055 a second click whose button is still down when the first one's song is due holds the song back, and opens the album; S:1072 a second click on the song's name whose button is still down when the song is due holds it back too; S:1094 a second press that turns the map lets the song play while its button is still down; S:1116 a tap and then two fingers: the tapped song plays all the same; S:1183 … on a song the glass has set apart selects the song that is named there, and plays nothing; S:1187 a click on a place the glass has emptied means no song, and the glass stays; S:1200 left with a song pointed at, the map does not keep the pointing hand; S:1216 a second click that comes when the map has begun to turn opens the album, and hides nothing; S:1226 off the page the map holds no layer; S:1230 opened and left twenty times, the map still draws with WebGL, and no other picture lost its own; S:1237 when the graphics chip takes a context away, the map goes on with plain layers; S:1255 a hand that holds the map still with the button down has all the grain under it, and the map rests; S:1290 on a screen that shows 30 pictures a second, three late pictures take no grain away; S:1291 a step of the guard is in the picture at once: from close by the copies are gone a second and a half after the pictures became slow; S:1292 and it does not take a second step before the first is drawn: a quarter of the grain goes, not more; S:1312 the last step of a camera that is sent home from close by moves no song by more than two fifths of a page dot; S:1349 a wheel that pushes against the end of the zoom is called a move, not a turn; S:1350 a minute in which the browser stood still is not written as a picture that took a minute; S:1351 a slow move in the two seconds after the map has come onto the page writes no line, and one after that does; S:1420 at the next start it plays again, and a press runs it out; S:1426 the header and the bar are drawn once, too faint to see, before anything of the opening moves; S:1430 the first tails are filled before anything of the opening moves, and nothing of them is seen; S:1431 run out, the header and the bar are there at once, and together; S:1436 with less motion asked for there is no opening, now or later; S:1443 and a press lifts no song: it is a click; S:1450 with no WebGL the map still has its ground, and rests; S:1464 12,000 songs fit and reduced motion switches instantly; S:1466 reduced motion zooms at once, with no bounce; S:1478 and what stands in the map's place stands at the top left under the header; S:1487 and says the same at the next visit.

**26.** S:4235 it says what it is, and how long; S:4236 nothing of it stands out of the window; S:4247 the keyboard's own play key goes on with it; S:4249 the arrows move in it; S:4291 the dark does not stay when it ends on the way to the whole screen; S:4327 a video that is gone takes its key with it.

**27.** S:3378 then the picture has the whole screen; S:3408 all of it drifts; S:3442 and the one after it is not lost to that; S:3452 the record says how smoothly it went; S:3469 a change of mind on the way is heard; S:3473 it goes when the rule says so; S:3589 over an artist's page the title is as large as anywhere; S:3590 and the page's own video rests until it is back; S:3595 then it goes on.

**28.** S:3133 an album whose cover stands still has only that one; S:3159 and nothing is left of it on the graphics chip; S:3167 and the record says why; S:3244 a press on a moving cover opens the album; S:3246 the cover on the player bar moves too; S:3249 with less motion asked for, none of them do.

**29.** S:4075 and the page is not wider than its room for that; S:4938 a narrow window shows the settings too; settings-steps:29 a press on one says what was in it; settings-steps:34 another press closes it; settings-steps:45 and none is wider than its room; settings-steps:64 "…" finds "…"; settings-steps:67 a song is not found here, and it says where to look; settings-steps:69 signs are only signs; settings-steps:85 a search from there goes to the settings.

**32.** mini-steps:61 with it the bar still fits in a window … wide; mini-steps:71 once it is there, the key says so; mini-steps:83 every key has its sign and says what it does; mini-steps:84 nothing on it is cut or lies over something else; mini-steps:85 the window is moved by anything on it that is not a key; mini-steps:96 pressed, it is lit and full, and the Rust side is told; mini-steps:100 pressed again it lets go; mini-steps:108 its play key pauses the music, and becomes Play; mini-steps:109 the colours stand still then; mini-steps:117 next, previous and the heart are the player bar's; mini-steps:132 another song comes over the one before; mini-steps:133 and nothing is left of that; mini-steps:134 a loved one has its heart full; mini-steps:135 a long title is cut at the end, and stands whole in its tip; mini-steps:151 the pin is there in this form too, at the left of the cover; mini-steps:161 one key leads back to ATLAS, one closes it; mini-steps:181 a small window that is there first is told all the same; mini-steps:186 and rests with the music; mini-steps:203 and its keys are the video's; mini-steps:216 and nothing lies over something else then; mini-steps:226 new pages find the small window open, and tell it how things stand.

# What I could not determine

1. Whether the map is smooth in a web view inside a SwiftUI app. Of its code the part for mouse and keys was read (orbit-map.js:960-1138), and not how it draws (orbit-grain.js, orbit-ground.js, orbit-look.js, the rest of orbit-map.js).
2. The Rust types behind the answers. The shapes in each section are those of `fake.js` and of what the pages use. A field that no page reads, or that is null only now and then, may be missing. Shapes not written out: `room_set`, `sound_pick`, `inbox_tell` and `want_*` beyond what the sections say, and the inside of `player`, which is the player's spec.
3. How anything really looks on the Mac: the widths of Agency FB, the cost of large blurs and drifting discs in SwiftUI.
4. How a Swift app gets its updates. Today's way swaps web pages.
5. Where the choices kept in localStorage should live, and whether today's values are to be taken over. docs/SWIFT.md says never to write to today's app's folders.
6. The engine's own rules for releases: only their answers were seen. The rule for Across the room was read, see section 27.
7. (Settled.) Colours, spaces, corners and the shadow in `design/tokens.json` are the same as in `tokens.css`. The type styles of tokens.json (display-xl 96/.92 and so on) have no properties in tokens.css.
8. player.css, dressed.css, sung.css and most of moving.js were not read closely: they belong mostly to the player.
9. No step was run. "Must be true" is what the checks ask, not what I saw pass.
