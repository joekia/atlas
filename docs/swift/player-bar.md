# Player bar: exact spec from today's app

Read from source only; nothing was run. Checked a second time against the source, Dec 26, 2026. Paths are under `/Users/joey/Code/atlas_desktop_client/`. Short names: `index.html`, `*.css`, `*.js` = `app/ui/…`; `bar.rs`, `player.rs`, `playing.rs`, `waveform.rs`, `play.rs`, `queue.rs` = `engine/src/…`; `main.rs` = `app/src/main.rs`.
"**Derived**" = worked out from the CSS cascade or arithmetic, not stated in a line and not measured on screen. CSS px = SwiftUI pt. Eight-digit hex is RRGGBBAA (`#ffffff23` = white at 35/255 = 13.7%).

Build traps, in short:
1. The bar is a flat strip across the window's foot, not the floating rounded card of `design/README.md` / `.ma-player`. It has no fill of its own.
2. Its inset is a fixed 24 left and right; the page above uses `--edge` = clamp(24, 3.1vw, 66) (orbits.css:3), so the two do not line up in wide windows.
3. Icons are drawn at 16×16 from a 14 box (the `width="14"` attribute is overridden), so strokes are 1.714 pt.
4. The heart always has margin-left −8.
5. The dial is another one since Dec 31, 2026: `docs/VOLUME.md` goes before all that is said of it here. The volume label comes from the engine, not from the dial.
6. There is no hover state, time bubble or thumb on the waveform.

---

## 1. Tokens and fonts

| Token | Value | tokens.css |
|---|---|---|
| ground | #050505 | :4 |
| surface-2 | #161616 | :6 |
| line-strong | #6a6a6a | :8 |
| ink | #ecebe7 | :9 |
| ink-muted | #9a9893 | :10 |
| ink-faint | #85837d | :11 |
| ink-inverse | #050505 | :12 |
| signal | #ff4a2e | :13 |
| bitperfect | #4fd6e8 | :14 |
| lab | #a8b86e | :15 |
| space-2 / -3 / -4 | 8 / 12 / 16 | :21-23 |
| radius-pill | 999 | :30 |

Literals the bar uses that have **no token**:

| Hex | Where |
|---|---|
| #f0f1f3 | bar text (player.css:23), signal detail text (:57) |
| #a5a9b1 | artist/album line (:33), resting icons (:40), times (:42), mode word (:52) |
| #ffffff23 | hairline on top of the bar (:22) |
| #ffffff36 border + #ffffff0b fill | keys that are on (:41) |
| #101215 fill + #ffffff30 border | popover, message, news line (:55; news.css:74) |
| #f1f4f8, #717882, #5a6069, #ffca85 | wave heard, ahead, not arrived, playhead (player.js:106, :113, :116) |
| #b5c1cf | dial `--metal` (player.css:61). `--screen` #d6e3ef is declared there and not used in player.css |
| #bac2cb | volume label (:106) |
| white | main key hovered (:39) |

Fonts (fonts.css:3-7): IBM Plex Sans 400/500/600; IBM Plex Mono has **one file, Regular, declared for 400–500**, so weight 500 mono looks regular. Agency FB is not used in the bar. Body default: Plex Sans 14/20, ink (components.css:3, `body.ma-root` index.html:43); text is antialiased and not selectable (app.css:6). The whole bar uses tabular numerals (player.css:23).

---

## 2. Frame and layout

### 2.1 The strip
- `position: fixed; inset: auto 24px 0; z-index: 10` (player.css:19): left 24, right 24, bottom 0.
- Height `--deck` = **clamp(80, 10.6% of window height, 116)** (player.css:2, :22), border included. 80 up to a height of 755; 116 from 1094.
- Top border 1 px #ffffff23, only as wide as the bar (window − 48).
- No background: ground, or whatever glow lies behind the page, shows through. On the map it is explicitly transparent (orbits.css:103).
- The page above is `100vh − deck` high (app.css:40).
- Items are centred in what is under the hairline (**derived**: middle = 1 + (deck − 1) / 2 from the strip's top; 40.5 at 80).
- Hidden until someone is signed in (index.html:304; app.js:104).
- Window: 1280×828 at first, minimum 900×600, title bar overlaid (app/tauri.conf.json).

### 2.2 The grid
Six columns, items centred vertically (player.css:20-21):

`[song] [transport] [time] [signal path] [dial] [side keys]`

`minmax(0, P%) auto minmax(120px, 1fr) auto auto auto`. P is a share of the bar's width (window − 48), and column 1 gives way first when room is short.

| Window width | P | Column gap | Song's inner gap | Transport gap | Time gap | Small keys | Side gap | Side keys | Lines |
|---|---|---|---|---|---|---|---|---|---|
| > 1100 | 27% | clamp(12, 1.6vw, 30) | 12 | 4 | 10 | 36×36 | 4 | 36×36 | :20-21, :25, :34-36, :42; components.css:40 |
| ≤ 1100 | 26% | 10 | 8 | 0 | 6 | 31×32 | 4 | 31×32 | :108-114 |
| ≤ 1040 | 26% | 10 | 8 | 0 | 6 | 31×32 | **0** | 31×32 | :116 |
| ≤ 960 | **24%** | 10 | 8 | 0 | 6 | 31×32 | 0 | **26×32** | :117-120 |

Play is 39×39 at every width (:38). The narrow keys are not circles: radius 999 on 31×32 and 26×32 makes a standing capsule (**derived**). All breakpoints are inclusive `max-width` on the window's width. There is no other breakpoint for the bar; at ≤ 900 only the page's columns change (player.css:4; app.css:89).

**Derived** block widths: transport 199 (> 1100) / 163; side keys 196 (> 1100) / 171 / 155 / 130; dial 52 (54 at 1–2%, where the label has 9 letters).

**Derived** sizes, signal block taken at its widest usual word, "NOT BIT-PERFECT" (15 × 6.4 = 96):

| Window | deck | cover | gap | song col | time col | wave (0:00 times) | title | artist |
|---|---|---|---|---|---|---|---|---|
| 900×600 | 80 | 44 | 10 | 204.5 | 156.5 | 86.9 | 14 | 12 |
| 960×650 | 80 | 44 | 10 | 218.9 | 202.1 | 132.5 | 14 | 12 |
| 1040×700 | 80 | 44 | 10 | 257.9 | 218.1 | 148.5 | 14 | 12 |
| 1100×750 | 80 | 46.5 | 10 | 273.5 | 246.5 | 176.9 | 14 | 12 |
| **1280×828** | 87.8 | 51.3 | 20.5 | 332.6 | 254.0 | 176.4 | 15.74 | 13.44 |
| 1440×900 | 95.4 | 55.8 | 23.0 | 375.8 | 358.0 | 280.4 | 17.71 | 15 |
| 1728×1080 | 114.5 | 67.0 | 27.6 | 453.6 | 545.2 | 467.6 | 18 | 15 |
| 1920×1080 | 114.5 | 67.0 | 30 | 505.4 | 673.6 | 596.0 | 18 | 15 |

The signal block is as wide as its words, so the wave's width changes when the format or mode word does, and when a time goes from 9:59 to 10:00. That is today's behaviour.

---

## 3. Song block (column 1)

Markup index.html:305-317. Inner grid: `clamp(44, 6.2vh, 70) | minmax(0,1fr) | auto`, centred, gap 12 (8 at ≤ 1100) (player.css:25, :110). While the song has a video there is one more `auto` column before the heart (watch.css:65); the heart stays put and the text gives up 48 (39 at ≤ 1100) (**derived**; "nothing else there moves", tools/pages/steps.js).

### 3.1 Cover, a button (`#open-now` > `img#cover`)
- Square, side clamp(44, 6.2vh, 70), radius 3 (player.css:26), fill-cropped, #161616 behind while loading (app.css:100).
- No cover, or it failed: the picture is invisible (`is-missing`, app.css:101); the space and the button stay.
- Tooltip and label: **"Now playing and lyrics"** (index.html:306).
- Press: opens Now playing, or closes it (lyrics.js:45-52, :257).
- Now playing open (`is-on`), or keyboard focus: outline 1 px ink, offset 2 (app.css:224; lyrics.js:58, :70). No hover effect.
- Address: `media://localhost/cover/<id, percent-encoded>/400` (app.js:20, :802). Asked for once per time a song comes, and **not while `settles` is true** (app.js:352, :790-815). Asked again when the connection returns (app.js:1172).
- If the album has a moving cover, a small muted looping video takes the picture's place while the cover is in sight, not with Reduce Motion (moving.js:272-379; commands `moving_albums` → list of album ids, `moving_small {id: album id}` → file name or null; main.rs:1299, :1306).

### 3.2 Text
Column, gap 3, left aligned (player.css:27; app.css:105).

| | Title (`#title`) | Artist and album (`.bar-by`) |
|---|---|---|
| Font | Plex Sans 600, clamp(14, 1.23vw, 18), line height 1.25 (player.css:32) | Plex Sans 400, clamp(12, 1.05vw, 15) (:33), line height 16 (app.css:12) |
| Tracking | −0.022 em | 0 |
| Colour | #f0f1f3 (inherited, :23) | #a5a9b1 |
| **Derived** limits | 14 up to 1138 wide, 18 from 1463 | 12 up to 1143, 15 from 1429 |

- Second line: `artist` `·` `album`, gap 5. The dot only when both are there; an empty name is hidden (app.js:610-616).
- One line each, cut with an ellipsis. Artist and album both shrink. 4 pt of padding below with −4 margin, so that descenders are not cut (player.css:28).
- Each is a button. Enabled: pointing hand, and on hover underlined, offset 3 (:29-30). Focus: outline 1 px ink, offset 2 (:31). Disabled looks the same as enabled.
- **They have no tooltip**, also when cut short.
- Words: `title`, or **"No title"** when empty; nothing current: **"Nothing is playing"**, second line empty (app.js:608-616).
- Title → album (enabled with `album_id`); artist → artist (`artist_id`); album → album (`album_id`) (app.js:1077-1091).

### 3.3 Video key (`#watch-key`)
- Only when the current song's id is in `video_songs` (watch.js:33, :43-51). Icon `video`, **"Watch the video"** (watch.js:537).
- It comes in with opacity 0→1, 300 ms ease-out, not with Reduce Motion (watch.js:49; dressed.js:26). It goes at once.
- Press opens the video, growing out of the cover (watch.js:537).

### 3.4 Heart (`#love`)
- `margin-left: −8px` (watch.css:67). The selector is `#watch-key + #love` and the video key is always in the markup, hidden or not, so this **always** holds. **Derived**: the gap to the text is 4, not 12 (0 at ≤ 1100); between video key and heart the same.
- Icon and words from `keys.love`, §4.2.

---

## 4. Keys

### 4.1 Look of every icon key (`.ma-icon`)
Round (radius 999), 1 px transparent border inside the size, no padding, icon centred (components.css:40; app.css:249). Icon 16×16 (player.css:37).

| State | Icon | Border | Fill | Source |
|---|---|---|---|---|
| Rest | #a5a9b1 | none | none | player.css:40 |
| Hover | #a5a9b1 | line-strong #6a6a6a | none | components.css:41 |
| On (`is-on`, pressed, or queue open) | ink #ecebe7 | #ffffff36 | #ffffff0b | player.css:41 |
| On + hover | the same as On (**derived**: the On rules win) | | | |
| Disabled | ink-faint #85837d | none, also hovered | none | app.css:252-253 |
| Focus (keyboard) | as it stands | + outline 1 px ink, offset 2 | | app.css:255 |
| **Play**, rest | ink-inverse #050505 | none | ink #ecebe7 | components.css:42 |
| **Play**, hover | #050505 | #6a6a6a (**derived**) | white | player.css:39; components.css:41 |
| **Play**, disabled | #050505 | none | ink-faint #85837d | app.css:254 |

A fill lies under the border too (CSS paints it to the outer edge), so with On the 1 px ring is #ffffff36 over #ffffff0b.
Nothing is defined for the moment of the press, and there are **no transitions**: colours and icons change at once. Cursor: hand; arrow when disabled. Each key's tooltip and accessibility label are the same words (app.js:595-602).

### 4.2 The keys, left to right

| Key | Icon | Exact words | Can be pressed | Press |
|---|---|---|---|---|
| Heart | `love` / `loved` | "Love" / "Loved. Press to take it back" | a song is current, Navidrome is reachable, and no earlier press is on its way | `love` |
| Shuffle | `shuffle` | "Shuffle is off" / "Shuffle is on" | always | `player_shuffle {on: null}` |
| Previous | `previous` | "Previous" | a song is current | `player_press {what:"previous"}` |
| Play | `play` / `pause` | "Play" / "Pause" | the queue has songs | `player_press {what:"play"}` |
| Next | `next` | "Next" | the queue has songs | `player_press {what:"next"}` |
| Repeat | `repeat`, `repeat`, `repeatOne` | "Repeat is off" / "Repeat is on for the whole queue" / "Repeat is on for this one song" | always | `player_press {what:"repeat"}` |

Icon names, words, `can` and `on` all come from the engine as `keys` (bar.rs:78-93; can_love player.rs:887). Drawn at app.js:626-630. Before the first answer all six have `can: false` (app.js:214).

- Shuffle and Repeat use the On look; for Repeat both "all" and "one" are on. A loved heart is **not** On: it is filled, in the resting colour #a5a9b1 (it has no `on`).
- Repeat goes off → all → one → off (bar.rs:96-102).
- Previous: from 3.0 s into the song it starts the same song again; before that it goes one back; from the first song it goes to the last when all repeat, and otherwise starts the first again (queue.rs:22, :581-588).
- Next on the last song does nothing unless all repeat (queue.rs:497-505).
- "Pause" shows whenever `goes` is true, also while a song opens. There is no loading sign in the bar.
- Songs that follow each other within 300 ms wait (`settles`): the sound stops and only the one landed on is fetched (player.rs:21, :393-406).
- Heart: while Navidrome is asked, the key is disabled; the icon changes only when the answer is in (playing.rs:421-448). A refusal is said on the bar in red.
- A refusal of Shuffle, and of anything else that is asked of the queue, goes to the queue panel's line `queue-said`, red. While that is out of sight (the queue is shut, or the lyrics stand in its place) the bar says it too, for 8 seconds (app.js, `queueRefuses`). The other keys' refusals go to the bar (app.js:407-413, :712-714).

### 4.3 Side keys (column 6, index.html:348-354)

| Key | Icon | Words at rest | Words when on |
|---|---|---|---|
| Lyrics | `lyrics` | "Lyrics" | "Back to the queue" |
| Lyrics, with Now playing open | `lyrics` | "Lyrics with nothing beside them" | "Show the queue beside the lyrics" |
| Credits | `credits` | "Who made this song" | "Back to the queue" |
| You and this song | `yours` | "You and this song" | "Back to the queue" |
| Queue | `queue` | "Queue" | "Queue" |
| Mini player | `pop` | "Mini player, over your other apps" | "Close the mini player" |

Sources: side.js:32-45, :99; pop.js:60-63. All five are always enabled. The side has one thing in it at a time, so at most one of the first four is on, except that with Now playing open "Lyrics" is on when nothing stands beside the lyrics (side.js:36-39).

- Lyrics, Credits, Yours: a press puts its own in the side place and opens it. A second press puts the queue back, open or shut as it was before (side.js:85-97). Exception: with Now playing open, a second press on Lyrics **always** opens the queue beside the lyrics (side.js:88). Going from one of the three to another does not change what is remembered (side.js:92-93).
- With Now playing open, a press on Lyrics that is not on shuts the side: the words already stand in the middle (side.js:36-38).
- Queue: shows the queue, or shuts the side when the queue is on show already (side.js:100-103).
- The side slides 360 ms cubic-bezier(.3, 0, .1, 1); only with motion allowed (player.css:11-14). Side width 340 (:6). If the side was open already, the new panel fades in 320 ms ease-out (side.js:79; dressed.js:26).
- Mini player: command `mini_toggle`. A failure is said on the bar in red: "The mini player could not be opened or closed: {why}" (main.rs:2054-2057). The state comes back as the event `mini` (true/false) (pop.js:91, :96; main.rs:2036-2058).

### 4.4 Icons, verbatim
Each is `<svg width="14" height="14" viewBox="0 0 14 14">` (app.js:598), shown at 16×16 (scale 1.142857).
`LINE` stands for (app.js:499): `fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"`. No miter limit is given, so SVG's own applies: **4** (Core Graphics and SwiftUI start at 10; set it).

```
shuffle (app.js:583)
  <path d="M1 4h2.5l5 6H12M1 10h2.5l1.6-1.9M7.4 5.9 8.5 4H12M10.5 2.5 12 4l-1.5 1.5M10.5 8.5 12 10l-1.5 1.5" LINE/>
previous (app.js:541)
  <path d="M3 2v10M12 2 5 7l7 5z" fill="currentColor" stroke="currentColor"/>
play (app.js:544)
  <path d="M4 2l8 5-8 5z" fill="currentColor"/>
pause (app.js:543)
  <path d="M4 2h2v10H4zM8 2h2v10H8z" fill="currentColor"/>
next (app.js:542)
  <path d="M11 2v10M2 2l7 5-7 5z" fill="currentColor" stroke="currentColor"/>
repeat (app.js:584)
  <path d="M2 7V4h9M9.5 2.5 11 4 9.5 5.5M12 7v3H3M4.5 8.5 3 10 4.5 11.5" LINE/>
repeatOne (app.js:586)
  <path d="M2 7V4h9M9.5 2.5 11 4 9.5 5.5M12 7v3H3M4.5 8.5 3 10 4.5 11.5M6.4 6.3 7.2 5.8v2.6" LINE/>
love (app.js:545)
  <path d="M7 12 2.2 7.3a2.8 2.8 0 0 1 4-4L7 4.1l.8-.8a2.8 2.8 0 0 1 4 4z" LINE/>
loved (app.js:546)
  <path d="M7 12 2.2 7.3a2.8 2.8 0 0 1 4-4L7 4.1l.8-.8a2.8 2.8 0 0 1 4 4z" fill="currentColor" stroke="currentColor" stroke-width="1.5"/>
video (app.js:507)
  <path d="M1 2.5h12v9H1z" LINE/><path d="M5.6 4.7 9.6 7l-4 2.3z" fill="currentColor"/>
lyrics (app.js:556)
  <path d="M1.5 2h11v7.6H7.2L4.2 12.3V9.6H1.5zM4.2 4.7h5.6M4.2 7h3.6" LINE/>
credits (app.js:562)
  <path d="M4.5 2a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM1 12v-1.6L2.6 8.8h3.8L8 10.4V12M9 3h4M9 6h4M10.5 9H13" LINE/>
yours (app.js:564)
  <path d="M1.5 12.5h11M3 9.4V7.6M7 9.4V2M11 9.4V5" LINE/>
queue (app.js:519)
  <path d="M1 2h12M1 6h12M1 10h5" LINE/><path d="M9 8v5l4-2.5z" fill="currentColor"/>
pop (pop.js:9)
  <path d="M1 2h12v10H1z" LINE/><path d="M7 6.8h4.2v3.4H7z" fill="currentColor"/>
out (app.js:528)
  <path d="M3.5 3.5l7 7M10.5 3.5l-7 7" LINE/>
```

`previous`, `next`: fill **and** a stroke of 1 (SVG's default width, butt ends, miter joins). `loved`: fill and a stroke of 1.5, butt ends.

---

## 5. Time and waveform (column 3)

`[time so far] [scale, takes the rest] [length]`, centred, gap 10 (6 at ≤ 1100) (index.html:325-332; player.css:35, :42).

- Times: Plex Mono 400 12/16 (components.css:5), #a5a9b1. `m:ss`, minutes never turn into hours ("60:05"), rounded down; not a number → "unknown" (app.js:297-303; bar.rs:19-25). Nothing playing: "0:00" on both sides. The right one is the **whole length**, not what is left, and can't be pressed.
- Scale: 32 high (player.css:43). Drawing and slider fill it; the slider is invisible (opacity 0, :44-46).

### 5.1 Drawing (player.js:78-117)
W = scale width, H = 32, middle = 16. `here` = clamp(at / length, 0, 1) × W; 0 when the length is not known. In order:

1. **Bars**: rectangles 2 wide, one every 3, first at x = 0, square ends, centred on the middle. Height = max(1, loud × (H − 2)), so 1 to 30. Colour **#f1f4f8** when `x + 1 <= here`, else **#717882**: a bar is never two-coloured.
2. **Not arrived**: from x = count × 3 to W a line 1 high, **#5a6069**; when `here` is past its start, the stretch up to `here` is drawn over it in #f1f4f8. Not drawn when 2 or less is left.
3. **Playhead**: 2 wide, H − 2 = 30 high, centred vertically, x = clamp(here − 1, 0, W − 2), **#ffca85**. Only when length > 0.

Nothing playing: only the 1 pt line across the whole width. Positions are not rounded to whole dots.

### 5.2 Bars from the data (player.js:52-67)
- `all = floor((W + 1) / 3)`; `share` = 1 when all is here, else min(1, seconds / length), or 0 when the length is not known; `count = floor(all × share)`, 0 without data.
- Bar i covers slices `floor(i × n / (all × share))` up to, not including, `floor((i + 1) × n / (all × share))`, at least one (n = number of slices). Value = root of the mean of the squares.
- Then every bar is divided by the loudest bar (at least 1).

### 5.3 Growing (player.js:12, :38-43, :70-74, :86-94)
New data: each bar goes from the height it has now (0 for a new one) to its new one in **280 ms**, `1 − (1 − t)³`, drawn every frame. With Reduce Motion at once. A resize does not animate.

### 5.4 Asking (player.js:15-48)
- Another song id: the old bars go at once, and `waveform {id}` is asked straight away. The same song again: not asked again.
- Until the state is `here` or `none`: ask again after 120 ms; then after 250 ms each time something new came, else after 1.5 × the last pause, at most 2000 ms.
- `none`, or an error: a line in the record, the plain line stays, not asked again. Nothing is said on screen.

### 5.5 Seeking (app.js:748-786, :1097-1111)
- Range 0 to floor(length), **steps of 1 second**. Enabled only with `can_jump`. Label "Where in the song"; value text "1:07 of 3:41" (player.js:79).
- Pressing or dragging: playhead and left time go to the held place at once; the sound and the lyrics stay where they are. Let go (change, pointer up, key up or blur; the first counts): one `player_press {what:"jump", to: seconds}`.
- A jump shows the new place before the engine answers, and until then the engine's old `at` is ignored (app.js:332, :778-784). If the song changes while it is held, the hold is dropped (app.js:331).
- Focused: the slider's own arrow keys move it by 1 second, and each `change` or key up is one jump (**derived** from step 1 and app.js:1097-1111).
- While held, the playhead and the left time are at whole seconds; while playing, the playhead is at the exact place and only the unseen slider is rounded down (app.js:750-761).
- Keyboard focus: outline 1 px ink around the scale, no offset (player.css:47). Cursor: hand; arrow when disabled (app.css:256-257).
- `at` comes about four times a second from the engine (from the second player as often as the web view's `timeupdate` and like events come, app.js:1017) and is **not interpolated**; it redraws when the playhead has moved by one device pixel (player.js:87-96; player.rs:293-299).

---

## 6. Signal path, the status readout (column 4)

Markup index.html:333-339. Two lines, left aligned, gap 3, **uppercase**, Plex Mono 400, line height 1.45 (player.css:48-49).

| Line | Size | Tracking | Colour |
|---|---|---|---|
| Format (`signal.format`) | 11 | 0 | #f0f1f3 |
| Mode (`signal.mode`) | 10 | 0.04 em | #a5a9b1; tone "exact" bitperfect #4fd6e8; tone "lab" lab #a8b86e (:52-54) |

Tooltip **"Audio details"**. Hover underlines the format line only (:51). Focus: outline 1 px ink, offset 2 (:31). Cursor: hand. No dot and no frame (`.ma-readout` is not used here).

Words (bar.rs:48-61; shown in capitals):

| When | Mode | tone | Detail text |
|---|---|---|---|
| Engine, untouched | Bit-perfect | exact | the engine's line |
| Engine, not untouched | Not bit-perfect | "" | the engine's line |
| Engine, two songs mixing | Mixing | lab | the engine's line |
| The other player | Web player | "" | Playing through the web player. |
| Nobody yet, also while the engine is still opening the song (player.rs:857-864) | Source | "" | Output details appear when playback starts. |

Format: with the engine, what stands before " → " in its line ("FLAC 24/96", "MP3 44.1 kHz"); else Navidrome's word for the file; "Audio" when there is none (bar.rs:56-60). The two are not worded alike for lossy files: the engine says "MP3 44.1 kHz" (decode.rs:43-48), Navidrome's word is "MP3 44.1" (subsonic.rs:215-225), so the line changes when the engine takes the song.

The engine's line (play.rs:209-228, :265-274):
- `FLAC 24/96 → Scarlett Solo 96 kHz`, or with a note `… (mono, sent to both outputs)`
- `<to>. Not bit-perfect: <why>.` with why such as "MP3 is a lossy codec" (reasons play.rs:159-179)
- volume below full: `<to>. Not bit-perfect: the volume here is at 50 percent (-18.1 dB).`; if it was not bit-perfect already: `<line> And the volume here is at 50 percent (-18.1 dB).`; at 0: "0 percent, silent"
- mixing: `<to>. Not bit-perfect: one song is going over into the next.` This one goes before the volume's (deck.rs:595).

### Popover
- Press opens and shuts it. Also shut by a press anywhere outside, and by Esc, which gives the focus back to the readout (player.js:129-138). No animation.
- Right edges aligned, 8 above the readout block. Text width 270, padding 16, border 1: **304 outside (derived)**. Fill #101215, border #ffffff30, square, no shadow (player.css:55-56).
- Heading **"Signal path"**: Plex Mono 11/14, 0.12 em, uppercase, ink-faint (components.css:4). 8 below it the detail: Plex **Mono** (inherited, **derived**) 12/16, #f0f1f3, not uppercase, breaks anywhere (player.css:57).

---

## 7. Volume dial (column 5)

Markup index.html:340-347. A column: wheel 52×52, straight under it the label (gap 0) (player.css:60-70).

**Label**: Plex Mono 400 10 pt, line height 1.25, #bac2cb (:63, :106). Text = `volume.words` from the engine: **"Muted"** at 0, else one decimal and " dB": "0.0 dB" at 100, "-18.1 dB" at 50 (hyphen-minus). Engine: 60 × log10(p/100). Other player: 20 × log10(p/100) (bar.rs:28-33). The markup has "0.0 dB", but the first draw at load empties it (`words: ""`, app.js:215, :623, :1340): until the first answer the label is **blank**, with the needle at 100.

### 7.1 Drawing, back to front (player.css:67-102)
Sizes in pt are **derived** for the 52 wheel. Everything is round.

1. **Wheel**, 52: radial gradient to the nearest side, #050507 up to 72% → transparent at 90%.
2. **Scale**, 52: marks in metal #b5c1cf, one every 13.5°, each 1.8° wide with a 0.2° soft edge, starting at −136° (0° = up, clockwise). Cut to a ring from 88–90% of the radius (22.9–23.4) out to the edge (26), and to the 274° from −137°. **Derived**: 21 marks, centred within 0.1° of −135° … +135°; the gap is at the bottom. Opacity **0.58**.
3. **Socket**, inset 11% (40.56 across): linear 140°, #08090c 5% → #191b20 50% → #090a0b. Shadows: inset 1/2 blur 6 #000; inset 0/0 blur 2 spread 1 #000; outer 0/1.5 blur 1 #ffffff32; outer 0/−1 blur 1 #000.
4. **Grip**, inset 8% of the socket (34.07): elliptical radial centred at 36% 24%, #62666c → #363a40 46% → #191b20 75% → #0d0f12, to the farthest corner. Shadows: inset 1/1 blur 1 #ffffff30; inset −1/−2 blur 2 #00000077; outer 0/3 blur 6 #000000ee.
5. **Face**, inset 19% of the grip (21.12): linear 125°, #2c2f35 → #383c42. Shadows: inset 1/1 blur 2 #1011138f; outer 0/1 blur 1 #ffffff1c.
6. **Needle**, in the grip's box, over the face: 7% × 18% (2.38 × 6.13), top 4% (1.36), left 46.5% (15.84), radius 3 (**derived**: more than half its width, so a capsule of 1.19), metal #b5c1cf, glow 0/0 blur 5 in the same colour.

Only the needle turns, about the centre: **angle = −135 + 2.7 × percent** degrees: 0 → −135°, 50 → 0° (up), 100 → +135° (player.js:121). Change: 95 ms ease-out; at once while held, and with Reduce Motion (player.css:97, :103, :107).

States: hovered, held or focused → scale opacity 1 (:104). Hovered or held → grip with everything in it at brightness 1.18 (:105). Keyboard focus → outline 2 px metal, offset 3, round (:75). These change at once. The page gives the dial the focus at each press (player.js:148), so after a drag its marks stay at opacity 1 until something else takes the focus (**derived**).

### 7.2 Working it (player.js:141-169)
- Main button only. **Left and right only**; up and down do nothing. 240 pt = the whole range (0.4167% per pt); with **Shift** 1200 pt, five times finer, and Shift can be pressed or let go in mid-drag.
- Fractions are carried over; the value is held within 0–100. A command goes out only when the rounded percent changes. Pressing alone changes nothing: it does not jump to the pointer.
- The drag goes on outside the wheel. It ends on release, cancel, or when the window loses focus.
- **Double-click: 100%.** No scroll wheel.
- Focused: the slider's own arrow keys, 1% a step. ⌘↑ / ⌘↓ from anywhere: ±5.
- Cursor: left-right resize (player.css:73).
- Tooltip: **"Drag left or right · Shift for fine adjustment · Double-click for full volume"** (index.html:341). Label "Volume"; value text "54%" (player.js:122).
- Needle turns at once; `player_press {what:"volume", to: 0…100}` follows, and the dB label changes with the answer. While a press is on its way the engine's percent does not move the dial (app.js:623-625, :945-962).
- The volume starts at 100 each time (player.rs:239; deck.rs:419). I found nothing that keeps it between runs.

---

## 8. Messages over the bar

### 8.1 `#bar-said`
- Left edge of the bar, 8 above it (measured from under the hairline). Widest text min(50vw, 580), padding 16, fill #101215, border 1 #ffffff30, square (player.css:55, :58). Plex Sans 12/16, ink-muted #9a9893; when wrong signal #ff4a2e (app.css:12, :21). Without words nothing shows.
- From the engine as `says {number, words, wrong, stays}`: shown when `number` changes. Empty words clear it, whoever wrote there. With `stays` it goes by itself after that many ms with a fade of 300 ms ease-out (at once with Reduce Motion), if the words are still the same (app.js:32-40, :346, :368-372). The first answer after start is different: empty words do not clear, and **a passing line (one with `stays`) is not shown at all**; only a standing one is (app.js:366-372).

Words from the engine:

| Words | wrong | stays | Source |
|---|---|---|---|
| The web player plays this one. Why is in Settings, under Log. | no | 3000 | bar.rs:10; player.rs:330 |
| The sound device went away or was changed. The web player plays the song on. | no | 5000 | bar.rs:12; player.rs:575 |
| The engine stopped playing this song. Why is in Settings, under Log. | yes | stands | bar.rs:14; player.rs:581 |
| This song needs a connection. Choose a song marked ↓. | no | stands | bar.rs:16; player.rs:432 |
| The song could not start: {why} | yes | stands | player.rs:678 |
| This song did not play: {why}. Press Play to try again, or Next. | yes | stands | player.rs:684 |
| The song is here, but the player would not play it ({why}). Press Play to try again, or Next. | yes | stands | player.rs:711 |
| This song could not be fetched. {said} Press Play to try again, or Next. | yes | stands | player.rs:713 |

The page itself adds: a refused `player_press`, `love` or `mini_toggle`: its own text, red (app.js:411, :713; pop.js:96); a refused `love` that reached the engine comes as `says` instead (playing.rs:442-445); why a video could not be asked for, red (watch.js:119); "This song's video isn't on the NAS any more.", red (watch.js:125); "Updated: {what}" or "Updated", 6000 ms, gone without a fade, and left out when something stands there already (updates.js:168-176).

Since Dec 31, 2026 these words and the note of 8.2 stand in the stack of notes at the bottom left, and the words are always the lowest: `docs/NOTICES.md`.
Where that page says otherwise, it holds.

### 8.2 `#bar-news`: a release came in while a song plays
- Same place and look; widest min(70vw, 680), row, gap 16, padding 12 12 12 16 (news.css:74). On the map 64 above the bar, 104 when the queue is open and the window ≤ 1250 (news.css:79-80).
- **"Release {n} is in: {name}"**, Plex Sans 14/20, #f0f1f3; bracket button **"[ What's new ]"** (Plex Mono 11/14, 0.12 em, uppercase, brackets in ink-faint, border line-strong, components.css:8-11); the button's fill on hover is surface-2; close key, icon `out`, "Close", with the bar's own key look and size (36×36, 31×32 at ≤ 1100; player.css:37, :40, :112), margin-left −8 (index.html:356-360; news-screen.js:345-363).
- Fades in and out, 300 ms ease-out. Stays 8 seconds in which it can be read: the count stops while one of its keys is hovered or focused, a message stands in `#bar-said`, a video is open, the window is hidden, or the bar is not on show (news-screen.js:36, :350-358). A message in `#bar-said` hides it (news.css:77). "What's new" opens the screen after an update; Close only takes the line away (news-screen.js:361-363).

### 8.3 Not in the bar
`mix` ("Mixes in on the beat 124 → 126 BPM") is drawn in the queue panel, not here (queue.js:183-195). "No connection" is in the top row; here only the heart goes grey (app.js:1126-1139).

---

## 9. Keyboard

app.js:1227-1314. Works anywhere in the window while the bar is there and no dialog is open. ⌘ and Ctrl count alike.

| Key | Does | Repeats when held |
|---|---|---|
| Space | Play / Pause | no |
| ⌘→ / ⌘← | Next / Previous | no |
| ⌘↑ / ⌘↓ | Volume +5 / −5 | yes |
| ⇧→ / ⇧← | 5 seconds on / back | yes |
| ⌘L | Heart | no |
| F | The picture for the whole screen, when a song is current | no |
| Esc | Leaves a text field; else shuts Settings; else shuts Now playing | |
| ⌘F, ⌘K, / | Search; the first two also select what is in the field. All three end "map alone" | |
| ⌘, | Settings (also in the Mac's menu) | |
| ⌘[, ⌥← | Back | |
| ⌘⇧M | Mini player (Window menu, "Mini Player", main.rs:2158) | |

- While text is typed only Esc, ⌘F/⌘K and ⌘, work. A slider does not count as typing.
- Space on a focused button plays or pauses and does not press that button: the button loses the focus (app.js:1308-1310).
- **No shortcut** for shuffle, repeat, lyrics, credits, you and this song, or the queue.
- Media keys: play, pause, stop, next, previous, seek. With the engine's song the Rust side has them, and shuffle and repeat from the system's panel too (main.rs:1701-1750); else the web view, without those two (app.js:1317-1338).
- Before the first of these: Esc with the signal path open and focused shuts only that (player.js:132-138).
- While a video is open it has the keys to itself (watch.js:462-482).
- While the picture for the whole screen is on, Space, ⌘ with an arrow, ⌘L and ⇧← / ⇧→ still steer the player; any other key, a press or a move of the mouse ends it (room.js:209-234).
- While the screen after an update is open, Space, ⌘ with an arrow, ⌘L and ⇧← / ⇧→ still steer the player; plain ← / → turn its pages unless a slider has the focus, and Esc, ⌘[ and ⌥← shut it (news-screen.js:289-313).
- On the map H hides everything but the map, the bar too, and H or Esc brings it back (orbits.js:129-141).

---

## 10. When the bar changes or goes

| When | What |
|---|---|
| Picture for the whole screen, or a video | hidden (room.css:8; watch.css:6) |
| Map alone (H) | gone (orbits.css:110) |
| Nobody signed in, or signed out | hidden (app.js:104) |
| The pages are being changed for newer ones | hidden for that moment, with everything else (app.css:20) |
| The map's opening | opacity .004, then in with the header (orbits.css:108; orbits.js:470-478) |
| The screen after an update | lies at z 9, over the page and under the bar; the bar stays in use (news.css:4). Cover, names and side keys shut it first (news-screen.js:325-331) |
| Dressed Now playing, artist or album page with colours | artist line, times and mode word become #e8e9eb (artist.css:23); tokens change: line-strong #ffffff7a, ink-muted and ink-faint #e8e9eb, surface-2 #0505055c (artist.css:18) |

**Derived, check it on the Mac**: that artist.css:23 rule is stronger (specificity 2,2,1) than `#signal-path.exact #mode` (2,1,0). So on those pages "BIT-PERFECT" and "MIXING" are #e8e9eb and not cyan or olive. And since ink-faint changes too, a disabled key there is brighter than a resting one, and a disabled Play is a nearly white disc.

A song carried from the map and let go over the bar is added to the end of the queue (orbit-map.js:1089; tools/pages/steps.js:983). The bar shows nothing while that happens. What counts is the whole foot of the window, `deck` high, the 24 at each side included (**derived** from orbit-map.js:1089). Command `queue_add {songs, next: false}` (main.rs:1043); "1 song added to the queue." is said in the library's line, not on the bar (steps.js:986).

---

## 11. Data and commands

### 11.1 Commands of the bar (Tauri `invoke`)

| Command | Arguments | Answer | main.rs |
|---|---|---|---|
| `queue` | none | Answer, always with the queue | :1002 |
| `player_press` | `{what: String, to: f64 or null}` | Answer, or an error text | :1067 |
| `player_shuffle` | `{on: bool or null}` (null = the other of the two) | Answer, or an error text | :1085 |
| `love` | none | Answer, or an error text | :1095 |
| `player_lines` | `{since: u64}` | `{lines: [String], upto: u64}` | :1119 |
| `player_other` | `{said: {number, stands, at, length, why}}` | Answer | :1107 |
| `player_switch` | `{engine: bool}` | Answer | :1113 |
| `waveform` | `{id: String}` | see 11.4, or an error text | :696 |
| `mini` / `mini_toggle` | none | bool / nothing, or an error text | :2043 / :2049 |
| `video_songs` | none | list of song ids | :1252 |
| `look` | `{path}` | String: a line for the record, when a cover fails (app.js:977) | :1139 |
| `moving_albums` / `moving_small` | none / `{id: album id}` | list of album ids / file name or null | :1299 / :1306 |
| `video_of` | `{id}` | `{name, called, seconds, width, height}` or null (videos.rs:157) | :1259 |

`player_press` names (playing.rs:385-398): `play` (toggle), `go`, `stand`, `next`, `previous`, `repeat`, and with a number `jump` (seconds), `step` (seconds on or back), `volume` (0–100, rounded). Any other: `The player has no key called "x".` ⇧→/⇧← use `jump` with the shown place ± 5, not `step` (app.js:938-940).

Events: `player` (an Answer, when something changed by itself), `mini` (bool), `mini-press`, `system-press`, `open-settings` (app.js:730-740; pop.js:91-92).

### 11.2 Answer
`{player: {...shown, turn}}`, and when the queue changed also `songs, at, repeat, shuffle, then, serials, from, sleep, mix, cleared`, and `serial, position` when a song is current (playing.rs:227-235; queue.rs:415-428). **Take `player` only when its `turn` is higher than the last one, and the queue only when `turn` is higher than the last queue's** (app.js:326-355).

### 11.3 `player` fields (player.rs:841-898)

| Field | Type | Feeds |
|---|---|---|
| `song` | song or null | the queue's current song as it is in this answer (player.rs:843, :869): which cover (app.js:352) |
| `serial` | number or null | when the cover is asked for; ends a hold |
| `goes` | bool | playing or about to |
| `moves` | bool | sound comes out now (lyrics, not the bar) |
| `opening` | bool | nothing in the bar |
| `settles` | bool | holds the cover back |
| `at`, `length` | seconds | times, playhead, slider |
| `can_jump` | bool | slider enabled |
| `sound` | id or "" | the song in a player |
| `by` | "engine", "other", null | who has the media keys |
| `play` | number | another one for each play |
| `signal` | `{format, mode, tone, more}` | §6 |
| `keys` | `{play, previous, next, love, shuffle, repeat}`, each `{sign, words, can}`, the last two with `on` | §4 |
| `mix` | `{words, tempo, on}` or null | queue panel |
| `volume` | `{percent, words}` | §7 |
| `says` | `{number, words, wrong, stays}` | §8.1 |
| `other` | `{number, song, from, on, jumps, to}` or null | what the second player must do |
| `engine` | bool | Settings |
| `upto` | number | when to ask `player_lines` |

Song fields the bar reads: `id, title, artist, album, album_id, artist_id, cover, loved`. The bar's text comes from the **queue's** current song, `songs[at]` (app.js:306-308, :605). `readout` and `seconds` are used by the engine. A kept song also has `track` and `disc` (queue.rs:28).

The queue's own fields (queue.rs:406-428): `at` index or null; `repeat` "off", "all", "one"; `shuffle` bool; `then` "play", "stop", "stay" (nothing for a page to do); `serials` one number per song; `from` or null; `sleep` null, "song" or a time in seconds; `mix` the queue's own word, not the player's `mix`: "none", "joined", "next", or null while mixing is off (queue.rs:340-346); `cleared` a count.

Looks: the engine is looked at every 250 ms while it goes, else every second (while a song waits its 300 ms: at the moment that is up), and news is sent only when something changed (player.rs:293-299; playing.rs:296).

### 11.4 `waveform` (waveform.rs:207-242)
- `{state:"here", total, loud}`: all of it. `total` is the file's length in bytes.
- `{state:"arriving", loud, seconds}`: the first so many seconds. `loud` is against the loudest so far, so earlier values can change.
- `{state:"waiting"}`: nothing yet.
- `{state:"none", why}`: can't be measured.

`loud`: numbers 0–255, at most 2048 (:43), usually 1024–2048; each the root of the mean square of a slice, against the loudest slice (:104-108). Asking about another song ends the one being measured (:234-236).

### 11.5 The second player
Today's app gives songs the engine declines to the web view's `<audio>` (index.html:361; app.js:817-1017). The words "Web player" and "The web player plays…" come from the engine and are about that. What a Swift app does here is not decided in these files.

---

## 12. Accessibility and motion
- `#bar-said` and `#bar-news-said` are `role="status"`. The wave and the dB label are hidden from screen readers; the two sliders have the labels and value texts given above.
- Lyrics, Credits, Yours and Mini say pressed or not; Queue says expanded or not. Shuffle and Repeat say how they stand only in their words.
- Reduce Motion: wave and needle at once, no fades of the message or the video key, no slide of the side, no moving cover. The news line's fade stays.

## 13. Not determined
1. Nothing was drawn or measured: everything marked **derived**, the block widths above all, wants a comparison with a picture of today's app.
2. Whether WebKit shows the focus outline after a mouse press on the dial (the page focuses it by hand, player.js:148), and which keys Tab reaches; the second also depends on the Mac's keyboard setting.
3. What Home, End, Page Up and Page Down do on the two sliders: that is WebKit's own, not in the source.
4. How the pointer maps to a value at the ends of the wave: WebKit's own, with a thumb 2 wide (player.css:46). Expected: (x − 1) / (W − 2).
5. Whether Space also opens the signal path when that is focused: the page stops the key's default, but does not take the focus away as it does for buttons.
6. How long tooltips take to come and how they look: the system's.
7. How a right-click on the bar behaves: the bar's own files set nothing.
8. How the CSS inner shadows, `brightness(1.18)` and conic marks compare with SwiftUI's: the values are given, the match has to be judged by eye.
