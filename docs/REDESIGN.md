# Bringing the new design into the app: plan

Dec 18, 2026 · written for Joey, who asked for it: "How can I get a comprehensive plan to integrate this UI into the current planning?"

## Dec 21 · Current desktop implementation

The player, Now playing, album controls, navigation, Orbits, the map alone, the icons and the waveform passed Mac review. The fog on the map and the waveform that grows are ready for the next Mac run. The earlier rollout below records proposals. Use [the Mac checklist](MAC-CHECKLIST.md) for open checks. Keep web and NAS services separate from this client work.

- **Player.** Reserve 10.6% of window height, clamped to 80–116 px. Use a 39 px play disc, 32 px time scale, 2 px amber playhead and the song's own waveform: a 2 px bar every 3 px, as tall as that moment is loud against the loudest one, bright where it was heard. `engine/src/waveform.rs` measures it from the kept song as it arrives, so it grows from the left. What has not come is a plain line, never a made-up waveform. The output summary opens the full engine explanation. Toggle the existing queue without rebuilding its rows.
- **Volume.** The knob with the ring of light, since Dec 31, 2026: `docs/VOLUME.md`.
- **Now playing.** The small sleeve toggles lyrics and the large one opens the album. The backdrop reuses the cached cover. Agency FB sets the title, Plex Sans sets lyrics and Plex Mono sets the readouts.
- **Albums.** Use the release’s own art for background light. Keep Play, Play Next and Play Last in sequence, followed by the existing playlist action. Single-track actions appear on hover and keyboard focus, as icons in every list.
- **Navigation.** One header holds Back, the ATLAS wordmark, six tabs with a sign and a name each, search, and the keys for History and Settings, filled while theirs is open. Orbits opens first. Library is one page of three parts, each with the way to its whole list; the Inbox has five names in one row (drawn for Joey and chosen by them, Dec 24, 2026: "Library will be B", "Inbox will be 1"). The name stands under its sign in a window narrower than 2100 px. Both Command-K and Control-K focus the existing search.
- **Orbits.** The desktop port in `app/ui/orbit-map.js` uses the playground camera, sound projection, perspective, play-count scaling and annual bands. The drawing rests between interactions. Only the recording buffers participate in picking. The filter changes the visible counts. A pick selects the recording and its title plays it. Next and Add to queue keep the playing song intact. Every point is a song: no dust, no fixed stars, no glow of its own. Behind them lies a soft fog, as in ATLAS web: each song gives a little of its genre's colour to the space round it. It thins out up close and goes on under the player bar, where nothing else is drawn. Zoomed out, dots get finer and closer to one colour, song names go and a decade is named only where it has 30 px to itself. H, or a double-click beside the dots, hides everything but the map; Esc brings it back; G, R and Y switch views. Space always pauses.
- **Data.** `engine/src/orbits.rs` reads Navidrome in batches of 500, matching ATLAS coordinates by recording ID. It uses the higher play count from the two sources. Missing coordinates use the album or genre region. Without ATLAS metadata the recordings remain available under Other. The daily mix remains separate in Explore. Refresh with Command-R or Control-R.
- **History.** One field says what is on show: names, dates and times in any order. Every key and every day of the calendar writes into it, so there is one way to ask and it can always be read. The band takes its light from the album played most in that time. Squares go from faint to white, never coloured. What is not in the library is paler and can't be pressed. `app/ui/history.js`.
- **Across the room.** Two pictures: the cover on its own colours, and the artist's video over the whole screen. Where a song has both, each has its turn. The words are Now playing's own, about 7% of the screen high. With none to follow, the title stands large beside a larger cover. All of it drifts by a few dots a second and every song has it the other way round, so that nothing burns into a television. The page goes dark, then the window changes, then the picture comes: the window is never seen to jump. `app/ui/room.js`.
- **Next visual work.** Use verified artist assets only.

## What this is

Astra (ChatGPT, through Codex) drew a new look for the app as a **design playground**: a page you open in a browser, with pretend music. It has the screens and the controls. It has no features: a silent clock, sample songs, a queue kept in memory. It reaches nothing.

The real app (`app/`, `engine/`) is the other way round. It plays the library bit-perfect and knows the queue, the playlists and the daily mix. It still wears the plain look.

This plan joins the two: screen by screen, the real app takes the playground's look, and gets the features a screen shows that the app does not have yet.

## Where the design is

- In this repo since Dec 19 (Joey: "Okay, bring it in"): `design/playground/`. Open `design/playground/index.html` in a browser.
- **The handoff:** `design/playground/handoff/README.md`. Sizes, colours, the Orbits formulas, and which app command each control maps to, with 16 pictures and `screens/measurements.json`. Each step's "Locked" and "Mapped" stages start from it.
- **The Orbits drawing:** `design/briefs/orbits/README.md` says what it must be; `design/playground/map.js` is the port of Atlas's own drawing.
- It came from GitHub `joekia/atlas`, pull request 2, last commit `bbeca3c`.

## Who does what

- **Joey** decides the look and says when a screen is locked.
- **Astra** designs, in the playground, and sends pull requests. Nothing else. It does not need the NAS.
- **Claude Code** watches for pull requests, reviews and tests them, tells Joey, and brings them in on his yes. It builds every screen into the real app, builds the missing features in Rust, and makes the Atlas releases.

## How one screen goes from picture to app

1. **Locked.** Joey says the screen is right, or right except for named things. Nothing is built from a screen he still dislikes.
2. **Mapped.** Each control on the screen is matched to what the engine already does. What has no match is a feature to build.
3. **Built.** The rule lives in Rust (`engine/`), tested on the NAS. The page (`app/ui/`) shows it and passes presses along.
4. **Checked on the NAS.** `tools/nas-cargo.sh test`, `tools/nas-check-targets.sh`, `tools/nas-check-app.sh`, `tools/check-pages.py`, `tools/nas-show-pages.sh` with a new step for the screen.
5. **Committed**, one step at a time.
6. **Run on the Mac** by Joey, from `docs/MAC-APP.md`. What the run shows is fixed before the next screen.

## What carries over from the playground, and what does not

**Carries over:** the layout of each screen, the sizes and spacing, the colours, the type, the shape of each control (the dials, the ruled lists, the top line), and how the screens link to each other.

**Does not carry over:**
- **The code as it is.** It runs on sample data and its own clock. The app's pages are rewritten in the app's own way, on the design tokens and the `ma-` classes.
- **The studio around the preview:** Adjust, Compare, Save view, Moodboard. Those are Astra's tools, not part of the app.
- **The sample music, the sample lyrics and the two backdrop pictures.**
- **The pretend controls:** the EQ button, the management panels. They get real when their feature is built (steps 11 and 12).

## To decide before step 1

1. **The typefaces.** Answered in part, Dec 19. Joey to Astra: "Keep the large text, bring back Agency FB in areas where it was originally. The current font's are not working for me." So Agency FB is the display face again (headings, big numbers, labels, as in Atlas), and the large sizes stay. Still to hear: the text and data faces. My reading, not his words: IBM Plex Sans and IBM Plex Mono, as the design rules say. Settle it on Astra's next update.
2. **Square or soft.** The design rules say square corners, with the floating player as the one rounded thing. The playground has round buttons and dials. Is that the new rule?
3. **The order below**, and whether it replaces "Features first".
4. **Which screens are locked today.** As of Dec 18 Joey is not happy with the design yet. Step 1 waits for the shell and at least one screen.

## Joey's notes to Astra, Dec 19

Sent by Joey with the Orbits brief (`design/briefs/orbits/README.md`). His words:

- "Keep the large text, bring back Agency FB in areas where it was originally. The current font's are not working for me."
- "on highlighting specific songs in "albums", show a "Next" and "add to queue" option."
- "Add a "songs" tab which shows all songs."
- "Then, wrap this up into a nice handoff with exact aesthetic and ui desgins for easy replication across other agents."

What that means for the app, checked in the code Dec 19:

- **Next and Add to queue on one song.** In the app already, since Dec 12: every song row has `+ Next`, `+ Queue` and `+ List`, which show when the row is pointed at (`songRow` in `app/ui/library.js`). An earlier line here said a song row only plays. That was wrong. What is left is the look: the handoff names them `Next` and `Add to queue`.
- **A Songs tab.** The app has a Songs list already (`go-songs`). The design gets a place for it.
- **The handoff.** When Astra sends it, it becomes the source for each step's "Locked" stage below, and this plan points at it.

## The steps, in order

Each step says what the playground shows, what is real today, and what is still to build.

### 1. Colours and type

- **Shows:** near-black ground, bone text, hairlines, mono labels, the three state colours.
- **Real today:** `design/tokens.json`, `app/ui/tokens.css`, `app/ui/components.css`, in the plain look.
- **To build:** the playground's values written into the tokens (after decisions 1 and 2), and `design/README.md` brought in step. No page changes its layout yet, but every page changes its feel.
- **Mac:** blur and backdrops are tried here first, on WKWebView. Windows (WebView2) is owed the same test.

### 2. The shell: top line, menu, player bar

- **Shows:** `ATLAS` in plain capitals, five places in a row (Orbits, Albums, Artists, Playlists, History), a menu button, search, the player bar with cover, heart, three keys, a waveform line, the format readout, a volume dial with a dB reading, the queue button.
- **Real today:** all of the player bar's work: play, pause, jump, volume, love, shuffle, repeat, the queue, the format readout, the media keys (`queue_*`, `engine_*`, `love`, `playing` in `app/src/main.rs`). Search. The settings tab (`SOUND OUT`, `WHAT HAPPENED`). `NO CONNECTION`.
- **To build:** the new top line and bar. The volume as a dial with the dB reading (asked for Dec 12: "Make the volume more tactile and have a db reading atop"). The waveform line: a real one needs the song's shape worked out in Rust; a plain line is the fallback, to decide. The EQ button stays hidden until step 12.
- **Not in the design yet:** the queue panel, search results as a page, the settings tab, the sign-in screen, the `NO CONNECTION` notice. Astra is asked for them (see "Asked of the design").

### 3. Now playing, with lyrics

- **Shows:** the cover large, the song and artist, timed lyrics you can press to jump, the signal readout, the cover's colour as light behind it all.
- **Real today:** the song, the cover, the format, the jump (`engine_jump`), the time.
- **To build:**
  - **Lyrics.** The engine asks Navidrome for the song's words (OpenSubsonic `getLyricsBySongId`, with `enhanced=true`; nd-lyrics already finds word-timed TTML). A new part in `engine/` reads the answer into timed lines, tested on the NAS against the pretend Navidrome. Line by line first, word by word after. A song with no words says so.
  - **The backdrop** from the cover (theme 1, "Art as light").
  - **The moving cover**, here only, from Atlas's small copies (`/live/<album key>.webp?s=1`). Never from Navidrome (`docs/PLAN.md`, "Animated covers").
- **To check first:** what the real Navidrome answers for a song with word timing, and for one with none. Needs one read-only call from Joey's Mac or the NAS.

### 4. Albums

- **Shows:** a shelf of covers at the left and the chosen album's songs at the right, changing in place; a strip view; play, play next, play last.
- **Real today:** albums, an album's songs, covers, release types, the Show menu (`albums`, `album`, `look`), and Play, Play next and Add to queue (`queue_add`).
- **To build:** the shelf-and-list layout.

### 5. Playlists

- **Shows:** a ruled list with plays, resolution, bitrate and heart on each row; one Edit menu (rename, new cover, cover off, move to folder); delete with undo.
- **Real today:** all of it but undo: `playlist_*`, `folder_*`, `playlist_cover`, with the folders kept by Atlas 0.6.30.
- **To build:** the layout, and undo for delete.

### 6. Artists

- **Shows:** a wide photo behind the artist's name, the name in the artist's own lettering, the albums in a row with years, a Credits link.
- **Real today:** artist pages grouped by release type (`artist`).
- **To build, in two parts:**
  - **6a, no Atlas change:** the layout, with a backdrop made from the artist's covers.
  - **6b, needs Atlas:** a photo and a name font for each artist, saved in Atlas (`docs/PLAN.md`, "Custom artist name fonts"). One small Atlas API and one Atlas release.

### 7. Autoplay and smart shuffle

No screen holds this up. It is a feature Joey has asked for since Dec 13, and **it can move to any place in this order**, first included.

- **Real today:** the rule (`engine/src/smart.rs`, `next` with a strength from 0 to 100), the keys from Atlas, the daily mix as its first user.
- **To build:** autoplay when the queue runs out, with the next song in the queue before the playing one ends (`Queue::follows` is asked early, for no gap). A switch and the strength slider. Smart shuffle as the default shuffle. This is section A of Phase 3 in `TODO.md`.
- **Automixing** (crossfade, beat-matched blends) changes the samples, so it belongs to Audio Lab mode, step 12.

### 8. Orbits

- **Shows:** the whole library as Atlas's home page draws it: every song a dot, on orbits by decade (Rings) or placed by how it sounds (Genres), one song followed, the wishlist on an orbit outside. Play mix plays the daily mix.
- **Real today:** the drawing itself, in `design/playground/map.js` (redraws in under 4 ms with 4,348 songs on the NAS). The daily mix (`engine/src/daily.rs`, `explore`).
- **To build:** the data. For every song the drawing needs its Navidrome id, year, genre family and colour, play count and three sound numbers, plus the wishlist's count. Atlas's `GET api/lib` has all of these but the Navidrome id per song, which is to check. So: a reader for Atlas's library in `engine/src/atlas.rs`, one command, and the page. Tried on the Mac early: the canvas and its glow are what WKWebView may draw slowly.

### 9. History and stats

- **Shows:** a week with one mark per song, sessions you can replay, search by song or time, the most played albums.
- **Built Dec 23, 2026.** `engine/src/history.rs` keeps every listen on this computer and does all the counting; `engine/src/when.rs` reads what is typed; `app/ui/history.js` is the tab. Atlas gives the listens under Navidrome's ids (`GET api/listens?by=nd`, Atlas 0.6.53) and looks for new ones when asked.

### 10. Credits and connections

- **Shows:** a short list of people and roles for an artist, and band members to follow.
- **Real today:** built Dec 22, drawn by the app (`app/ui/people.js`, `engine/src/credits.rs`): who made the song that plays, at the right of the window; a page for each person; and "Connected with" on an artist's page. Since Dec 24 also the chain of people between any two artists (`app/ui/chain.js`, `engine/src/credits/chain.rs`).

### 11. The Atlas tools: Wishlist, Soulseek, Inbox, Doctor

- **Shows:** four sample panels under the menu.
- **Real today:** the Wishlist (`app/ui/wishes.js`, `engine/src/wishes.rs`), and Soulseek and the Inbox (`app/ui/inbox.js`, `engine/src/inbox.rs`), built Dec 23, and what Doctor finds (`app/ui/fixes.js`, `engine/src/fixes.rs`, Dec 24). Since Dec 25 all of it is one tab, the Inbox: Waiting, Fixes, Wanted, Releases, Arrived (`app/ui/inbox-page.js`).
- **To build:** Doctor's suggestions for English names, which are still on Atlas's page. "Play" buttons in Atlas that open the app (`atlas-player://play?album=...`). Native panels only where the web page inside the app falls short. The slskd key stays on the NAS; Atlas makes the calls.

### 12. Audio Lab, behind the EQ button

- **Shows:** an EQ button in the player bar.
- **Real today:** bit-perfect mode only.
- **To build:** Phase 5 of `docs/PLAN.md`: EQ, headphone correction, crossfade and blends. The bar always says which mode is on.

## What Atlas has to give

Each line is a small change in `../atlas`, released by Atlas's own loop, one at a time.

| For step | What | Known today |
| --- | --- | --- |
| 3 | The small moving cover | Atlas makes them already |
| 6b | An artist's photo and name font | New |
| 8 | Where a song sits on the sound map | Atlas reads AudioMuse already; an API for the app is new |
| 9 | Listening history and stats as data | Done: `GET /atlas/api/listens?by=nd`, and `POST` to look for new ones (Atlas 0.6.53) |
| 10 | Credits and connections as data, and ids that match Navidrome's | Done: `GET /atlas/api/credits` (Atlas 0.6.47) |
| 11 | Where a wanted album is in Navidrome, and covers sharper than 250 px for what is not in the library | Done: `nd`, `came` and `was` in `GET /atlas/api/wants` and `api/releases`, `api/caa/<id>?s=500` (Atlas 0.6.49 to 0.6.52) |
| 11 | A count of what waits in the Inbox | Done: from Doctor's own Inbox answer |
| 11 | A count of what waits in Doctor | Done: on the Fixes tab, from Doctor's own state |

## Asked of the design

The app has these and the playground does not draw them yet. Astra is asked for each before its step:

- The sign-in screen.
- The settings tab: `SOUND OUT`, `WHAT HAPPENED`.
- The queue panel.
- Search results.
- The Songs list with its Show menu.
- `NO CONNECTION`, a song that will not play, an empty library, a slow line.
- Explore's albums under the daily mix.
- A small window, for the mini player. Built Dec 24, 2026 without a drawing (`app/ui/mini.css`): round corners as in docs/PROJECT.md, white on the colours of the cover.
- The editor of smart playlists. Built Dec 24, 2026 without a drawing (`app/ui/smart.css`): the head of Talk a vibe, one row for each rule, the songs under it.
- The songs of a playlist that are not here yet. Built Dec 24, 2026 without a drawing (`app/ui/absent.css`): a greyed row in its place, with the Wishlist's squares for how it stands.
- The same row on an album's page, Jan 2, 2027, as drawn in `hub/full-album-draft`. Not drawn: the headings of discs that are missing whole, "Not on this release", "Show all N" on a long release, and a small window.
- The Apple Music tab on Playlists. Built Dec 24, 2026 without a drawing (`app/ui/imports.css`): the Wishlist's tabs, and a row for each playlist.

## What stays as it is

- Every rule in Rust, where the NAS can test it. Pages only show things and pass presses along, and never get a sign-in.
- Bit-perfect by default. Nothing in the new look touches the samples.
- An original design. Features from Feishin and Cider as a list, never their code, layout or styling.
- Small tested steps, each one committed, each one run on the Mac before the next.
