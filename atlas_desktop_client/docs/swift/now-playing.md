# NOW PLAYING: one-to-one spec for SwiftUI

Read from the source at commit 3350d3a3, nothing was run. CSS and JS files are in `app/ui/`, Rust in `engine/src/` or `app/src/`. px = points. `vh`/`vw` = 1% of the window's content height/width. `cqw` = 1% of the width of the box `.now-song` (the left column). "Calm" = the system asks for reduced motion (`isCalm()`, dressed.js:25). Sizes marked (calculated) are my arithmetic from the CSS, not measured on a screen.

Things that are easy to get wrong:

- There is **no three-dots menu on Now playing itself**. The dots are on the queue's card and rows (queue.js:115-125, 140, 168). See 9.4.
- Now playing takes the **library's place only**. Header, player bar and side panel stay (index.html:153-177, lyrics.js:45-62).
- It opens with a fade of the left column and of the words, and **closes with no motion at all** (lyrics.js:61, 64-73).
- There is one lyrics view. It is moved between Now playing, the side panel and the whole-screen picture (side.js:35, 46-51).

---

## 1. Parts

Order in the markup (index.html:153-177):

1. `#now-flow`, the moving colours, put first by script (dressed.js:64-67). Behind everything, over the whole window.
2. Left, `#now-song`: cover key `#now-album` with `#now-cover`; `#now-watch` "Video"; `#now-text` with the title `#now-title`, then the logo (optional), then `#now-by`.
3. Right, `#now-words`: a line with the label "Lyrics" and the keys; a small line `#now-said`; the scrolling box `#words`.

Outside it: `#cover-light`, the plain glow (index.html:44); `#side`, the panel (179-241); `#bar`, the player bar (304-362).

Reading order of keys over the lyrics (index.html:165-173): label "Lyrics", [ Follow ], how it sounds, "By a machine", English, the look, whole screen.

---

## 2. Colours and type

### 2.1 Tokens used (tokens.css:4-31)

| Token | Value |
|---|---|
| ground | #050505 |
| surface-1 / surface-2 | #0e0e0e / #161616 |
| line / line-strong | #2a2a2a / #6a6a6a |
| ink / ink-muted / ink-faint | #ecebe7 / #9a9893 / #85837d |
| ink-inverse | #050505 |
| signal / bitperfect / lab | #ff4a2e / #4fd6e8 / #a8b86e |
| font-display | Agency FB (700), Barlow Condensed, Arial Narrow |
| font-sans / font-mono | IBM Plex Sans / IBM Plex Mono |
| space 1,2,3,4,6,8,12 | 4, 8, 12, 16, 24, 32, 48 |

Font files: Agency FB 700; Plex Sans 400, 500, 600; Plex Mono, one Regular file declared for 400-500 (fonts.css:3-7). So "500 mono" is drawn from the Regular file.

### 2.2 Tokens change while it is dressed (artist.css:18-23)

While `#now` is on show **and** dressed (section 4), for the whole window, side panel and bar included:

| Token | Becomes |
|---|---|
| line | #ffffff2e |
| line-strong | #ffffff7a |
| ink-muted, ink-faint | #e8e9eb |
| surface-2 | #0505055c |

Also #e8e9eb then: header tabs that are not on, `.bar-by`, `.bar-time`, `#mode` (artist.css:23). Two things follow from how CSS weighs that rule (worked out, not seen):

- It beats `#signal-path.exact #mode` and `.lab #mode` (player.css:53-54): `:has()` and `:is()` each count as one id, so it has two ids, two classes and an element against two ids and a class. **On dressed Now playing "Bit-perfect" and "Mixing" are #e8e9eb, not cyan or olive.** That looks unintended, since the design system keeps the state colours. Ask Joey which one to build.
- The same line names the search placeholder, but `::placeholder` does not count inside `:is()`. So the rule does nothing for it. It turns #e8e9eb all the same: its own colour is `var(--ink-faint)` (app.css:33), and that token is swapped by the table above.

### 2.3 Text styles

| What | Style | Source |
|---|---|---|
| Title, plain | Agency FB 700, clamp(22, 4.6vh, 36), line 1, tracking .012em, uppercase, ink | app.css:237, dressed.css:23 |
| Title, dressed | Agency FB 700, clamp(22, min(1.92 x column width / letters, 6.2vh), 54), line .9, tracking -.005em, uppercase, #f6f6f4, left margin -.02em | dressed.css:25 |
| Title, dressed, other script | clamp(20, min(same, 5.2vh), 44), line 1.1, margin 0 | dressed.css:26 |
| Title, dressed, picked font | size as dressed, line 1.06, tracking 0, margin 0, no synthetic bold | dressed.css:27, artist.css:61 |
| By line, plain | Plex Sans 400, 16/20, #a5a9b1, 8 above | app.css:11, 238 |
| By line, dressed | Plex Sans 400, 16/22, #e8e9eb, margin 0 | dressed.css:32 |
| Label "Lyrics" (on Now playing) | Plex Mono 500, 11/14, .12em, uppercase, ink-faint | components.css:4 |
| "Lyrics" (in the side panel) | Agency FB 700, 28/28, .012em, uppercase, ink | queue.css:109 |
| `#now-said` | Plex Sans 12/16, ink-muted, or signal when wrong | app.css:12, 21 |
| "By a machine" | Plex Mono 11/16, ink-faint, one line | sung.css:51, components.css:5 |
| Bracket button (Follow) | Plex Mono 500, 11/14, .12em, uppercase, border 1 line-strong, padding 8 12, "[ " and " ]" in ink-faint; hover fill surface-2 | components.css:8-11 |

The 36-72 size in app.css:237 is never seen: the plain and the dressed rule each override it.

---

## 3. Layout

### 3.1 The window (app.css:40-57, player.css:2-9, orbits.css:3-5)

- Window: opens 1280 x 828, least 900 x 600 (app/tauri.conf.json:14-17). The title bar is an overlay with a hidden title (18-19).
- `deck` (bar height) = clamp(80, 10.6vh, 116) (player.css:2)
- `header` = clamp(64, 9.1vh, 90); `edge` = clamp(24, 3.1vw, 66) (orbits.css:3)
- Page: height 100vh - deck, side padding `edge`, rows `header` / rest with a 16 gap, columns `1fr` / `340` with a 24 gap (app.css:40, orbits.css:4).
- Side shut, width >= 901: second column 0, column gap 0 (player.css:7).

### 3.2 Now playing's own box (app.css:225, dressed.css:17-23)

- Padding 20 above and below, clamp(18, 3vw, 48) left and right.
- Two columns 4 : 5, gap clamp(24, 4vw, 72), both centred vertically. Nothing scrolls out of the box.
- `text` = clamp(96, 19vh, 172): the least height of the text block, so the cover stays put from song to song.
- Cover side = min(column width, 53vh, 100vh - deck - text - 170). Square. 18 under it (app.css:235). When the column is wider than the cover, the cover stands at the column's **left**, in line with the title; it is not centred (dressed.css:21, app.css:223).
- Left column: at most the box's height, scrolls if it must (app.css:234).
- Right column: at most the box's height; with timed lyrics exactly the box's height (app.css:239, sung.css:18). Children 12 apart; the key line is at least 32 high (app.css:239-240). In the key line the label takes the free room, so the keys stand at the right; gap 8; it wraps when it must (app.css:22, 241).
- `#now-said` stays in the column when empty, so there are 12 + 12 between the key line and the words (app.css:239, index.html:174).

### 3.3 At each width (calculated)

| Window | Side | deck / header / edge | Box w x h | Left col | Right col | Cover | Limited by | text | Lyric size | Plain title |
|---|---|---|---|---|---|---|---|---|---|---|
| 900x600 | under it, or none | 80 / 64 / 27.9 | 844 x 420 | 335 | 419 | 236 | height | 114 | 21 | 27.6 |
| 901x600 | open | 80 / 64 / 27.9 | 481 x 440 | 174 | 217 | 174 | column | 114 | 21 | 27.6 |
| 901x600 | shut | same | 845 x 440 | 336 | 419 | 236 | height | 114 | 21 | 27.6 |
| 960x600 | open | 80 / 64 / 29.8 | 537 x 440 | 196 | 245 | 196 | column | 114 | 21 | 27.6 |
| 960x600 | shut | same | 901 x 440 | 357 | 447 | 236 | height | 114 | 21 | 27.6 |
| 1100x700 | open | 80 / 64 / 34.1 | 668 x 540 | 248 | 310 | 248 | column | 133 | 23.7 | 32.2 |
| 1100x700 | shut | same | 1032 x 540 | 410 | 512 | 317 | height | 133 | 23.7 | 32.2 |
| **1280x828** | open | 87.8 / 75.3 / 39.7 | 837 x 649 | 315 | 394 | 315 | column | 157.3 | 27.5 | 36 |
| **1280x828** | shut | same | 1201 x 649 | 477 | 596 | 412.9 | height | 157.3 | 27.5 | 36 |
| 1440x900 | open | 95.4 / 81.9 / 44.6 | 987 x 707 | 375 | 468 | 375 | column | 171 | 31 | 36 |
| 1440x900 | shut | same | 1351 x 707 | 536 | 670 | 463.6 | height | 171 | 31 | 36 |
| 1728x1117 | open | 116 / 90 / 53.6 | 1257 x 895 | 485 | 607 | 485 | column | 172 | 37.2 | 36 |
| 1728x1117 | shut | same | 1621 x 895 | 647 | 809 | 592 | 53vh | 172 | 37.2 | 36 |
| 1920x1080 | open | 114.5 / 90 / 59.5 | 1437 x 860 | 564 | 705 | 564 | column | 172 | 38 | 36 |
| 1920x1080 | shut | same | 1801 x 860 | 726 | 907 | 572.4 | 53vh | 172 | 38 | 36 |
| 2560x1440 | open | 116 / 90 / 66 | 2064 x 1218 | 843 | 1053 | 763.2 | 53vh | 172 | 38 | 36 |
| 2560x1440 | shut | same | 2428 x 1218 | 1004 | 1256 | 763.2 | 53vh | 172 | 38 | 36 |

### 3.4 Width 900 and under

Since the least window width is 900, this is the 900-wide window only.

- One column. Library and side panel are one under the other, 16 apart, and scroll together in one box, with 16 at the end (app.css:89-97).
- `#now` is exactly 100vh - deck - 100 high (app.css:243).
- The queue's list is at most 50vh (queue.css:95-98). Lyrics, credits and "You and this song" are 60vh high (queue.css:114-116, people.css:28, yours.css:72).
- Shut, the side panel is not there (player.css:4). A side key also scrolls the panel into view, smoothly unless calm (side.js:80-81).

### 3.5 The header slides away (tabs.js:51-80, orbits.css:33-38)

- 1400 ms after Now playing opened, unless: the pointer is within header height + 6 of the top, something in the header has the focus, or "No connection" shows (tabs.js:54-74).
- Out: moves up by its own height + 8, opacity to 0, takes no presses. Transform .45s cubic-bezier(.22,.8,.24,1), opacity .32s ease-out. Its room stays empty: the layout does not move.
- Back at once when the pointer comes to the top; then 1400 ms again after it leaves.
- The Mac's three window buttons go and come with it: `window_row {away}` (window-row.js:28-40).
- Setting "Hide the tabs", kept as `tabs-now` = "leave" (default) or "stay" (tabs.js:18, 43-47).
- On Now playing the header has no fill; its 1px line under it stays (app.css:44, 233).

---

## 4. Dressed or plain

- **Dressed** is the default: the artist's lettering and the flowing colours. **Plain**: Agency FB title and the soft glow. Kept as `now-look` = "dressed" / "plain" (dressed.js:9-17, 471-475).
- Dressed needs a song: with none it is always plain (dressed.js:439).
- Key `#now-look` (brush), hidden without a song and in the side panel (dressed.js:423-429, queue.css:110). Words: on "The artist's look is on. Press to have it plain", off "Dress it in the artist's look".
- Logo instead of the name: off by default, kept as `now-logo` = "on" / "off" (dressed.js:11-14, 465-469).
- Settings, group "Now playing" (settings.js:39-45): "The artist's look", "Their lettering, and the album's colours moving behind it."; "The artist's logo", "In the place of their name, under the song. An artist who has none keeps the name."; "Hide the tabs", "They slide away while Now playing is open. Point at the top of the window to bring them back."

---

## 5. Cover

- Address `/cover/<id>/400` first, then `/cover/<id>/whole` (dressed.js:313, 339-344; library.js:86). Square, fill and crop, ground surface-2 while empty (app.css:100). The image has **no rounded corners**; only the key's focus ring has radius 3 (app.css:223-224).
- New song: the new 400 is decoded, laid over the old one and faded in over 500 ms ease-out; the old one is then removed; then the whole picture replaces it with no fade (dressed.js:324-344). Same address: nothing happens (316). No previous picture, or calm: no fade (335, dressed.js:26).
- No cover: the picture is not drawn, its square stays (app.css:101, dressed.js:318-322).
- Press: goes to the album, which closes Now playing (app.js:1077-1085, library.js:723-729). "Open album". Disabled without `album_id` (dressed.js:314).

### 5.1 "Video" key on the cover (watch.css:60-64, watch.js:43-51, 547-548)

Only for a song that has a music video. 14 from the cover's left, top = cover side - 54, height 40, padding 0 15 0 12, gap 9, Plex Sans 600 15/1, #f6f6f4 on #050505c7, border 1 #ffffff7a. Hover: fill and border #f6f6f4, text #0a0a0a. Focus: 2px white, offset 2. Sign `video` 16x16. Comes in over 300 ms ease-out.

### 5.2 Moving cover (moving.js:11-270)

- Lies exactly over the still cover (moving.css:3), silent, looped. Not for calm.
- Asked for 350 ms after a cover is on show (`MOVING_WAIT`). Begins only while music goes; one that has begun stays when paused and holds its picture (moving.js:33-35, 204).
- `moving_cover` (large). Not here within 250 ms: `moving_small` plays meanwhile. The large one is made ready 0.6 s ahead of the small one, waited for at most 3000 ms, and takes over at the same place (moving.js:77-81, 145-154).
- In: opacity over 900 ms ease-out. Out: 700 ms ease-in-out (moving.js:127, 268).
- Large one with no picture after 3000 ms: the small one is asked for; given up after 20 s. A file that fails is fetched anew once with `moving_anew {file}` (moving.js:88-110). A failed fetch is asked again every 20 s (84-87). The small one is asked for also when the fetch of the large one failed. The 20 s count only while the window can be seen. An album with no large file (null) gets no small one here either.
- A large one that says it plays but stands still is looked at 8 times, 500 ms apart, after the 900 ms fade; then the small one goes on in its place (moving.js:129-138).
- When the system refuses to play (Low Power Mode): tried again after 2 s, then 3 times as long each time, up to 60 s, and at the next press or key (moving.js:213-254).
- Plays only while the window can be seen and no music video is on (204).

---

## 6. Backdrop

Two layers, both window-sized and behind header, side panel and bar, which have no fill on Now playing (app.css:227-233).

### 6.1 Plain glow, `#cover-light` (app.css:231)

The 400 cover, fill and crop, in a box 200 larger than the window on each side. opacity .27; blur 78, then saturation 1.25, then brightness .8; masked left to right: full until 25%, 40% from 80% on. On show whenever Now playing is (232). No fade, no motion. It stays under the flowing colours, which cover it fully. No cover: no glow (dressed.js:315). With a new song it changes at once, while the cover above it fades (324).

### 6.2 Flowing colours: what is done

Fades in and out over .7s ease-out (dressed.css:5-9). Off when plain or when the cover's colours can't be read (dressed.js:289-293, 451-452).

**A. Cover to dots.** `cover_bytes {path:"/cover/<id>/400"}` gives the picture's bytes. Drawn at 48x48, high quality (colours.js:130-141).

**B. Make it wearable** (dressed.js:81-106). To 24x24: each cell is the mean of its 2x2 dots in OKLab. Then, over the 576 cells:

    lights, strengths = sorted L, sorted hypot(a,b)
    darkest = lights[floor(576*.08)]                 // index 46
    range   = max(.25, lights[floor(576*.94)] - darkest)   // index 541
    mood    = .05 * lights[288]
    gain    = clamp(.15 / (strengths[floor(576*.9)] or 1), 1.35, 2.6)   // index 518
    main    = OKLab a, b of shines[0]                // 6.4
    for each cell:
      strength = hypot(a,b);  hue = atan2(b,a)/2pi, wrapped to 0..1
      much   = soft(strength/.07)
      more   = strength ? min(.19, strength*gain)/strength : 0
      yellow = .06 * much * max(0, 1 - |hue-.28|/.08)
      L' = .17 + mood + clamp01((L-darkest)/range) * (.21 + .1*much) + yellow
      a' = a*more*much + main.a*.6*(1-much)
      b' = b*more*much + main.b*.6*(1-much)

`soft(x)` = x²(3-2x), x clamped to 0..1 (dressed.js:73).

**C. Each step: a 96 x 60 grid** (dressed.js:46, 215-255). `t` = flowed seconds (starts at 40), `high` = window height / width, `turn` = 2pi.

Four layers `[half, spin, away, round, start]` (dressed.js:55):

| half | spin | away | round | start |
|---|---|---|---|---|
| .66 | .013 | 0 | 0 | .05 |
| .44 | -.027 | .13 | .017 | .3 |
| .32 | -.021 | .29 | -.026 | .62 |
| .22 | .031 | .34 | .033 | .1 |

    layer: angle = turn*(spin*t+start); path = turn*(round*t+start)
           x = away*cos(path);  y = away*high*1.3*sin(path)
           cos, sin = cos(angle)/half, sin(angle)/half;  under = (away == 0)
    wound  = turn * .46 * (1 + .3*sin(.11*t))
    middle = (.1*sin(.07*t+1), .1*high*sin(.09*t))
    dot:   across = (col+.5)/96 - .5 - middle.x
           down   = ((row+.5)/60 - .5)*high - middle.y
           near   = max(0, 1 - hypot(across,down)/.72);  angle = wound*near²
           x = across*cos(angle) - down*sin(angle) + middle.x
           y = across*sin(angle) + down*cos(angle) + middle.y
    colour = 0; for each layer in order:
           left = x-layer.x; top = y-layer.y
           u = left*cos + top*sin;  v = top*cos - left*sin
           much = under ? 1 : 1 - soft((hypot(u,v)-.5)/.6)
           sample = bilinear of the 24x24 at ((u*.5+.5)*24-.5, (v*.5+.5)*24-.5), each clamped to 0..22.999
           colour += (sample - colour)*much

Then soften each channel: box mean of 9 dots (4 to each side, edges repeated) along rows, then columns, all of it twice (dressed.js:59, 109-120, 250-255).

**D. Draw** (dressed.js:134-161). A fragment shader over the window, **one dot per point** (not per pixel, 191-194). Grid texture: 96x60 RGBA16F, linear, clamped. Per dot: bicubic B-spline over 16 neighbours done with 4 linear reads; multiply L, a and b by

    dim(down) = 1 - .32*soft(1 - down/.24) - .4*soft((down-.66)/.34)     // down: 0 top, 1 foot

then OKLab to linear sRGB, clamp, encode, and add noise of (sum of two chances - 1)/255 per channel. The hash is at 139-143. Copy the shader to Metal; note GL counts y from the foot.

**E. Time** (dressed.js:264-283). Worked out only when 30 ms or more have passed, so about 30 times a second; `passed` is capped at 100 ms, 33 for the first.

    goal  = playing.goes and not calm ? 1 : 0
    speed moves towards goal by at most passed/1600          // starts and rests over 1.6 s
    mix   = calm ? 1 : min(1, mix + passed/1400)             // old cover to new, straight, over 1.4 s
    t    += passed/1000 * .8 * speed
    stop entirely when speed == 0, goal == 0 and mix == 1

**F. New song** (dressed.js:286-305). Same cover id: nothing. Else the new 24x24 is mixed in from **what is on show now**, also half way through an earlier change (75, 300). The first one is there at once (mix 1), under the .7s fade.

### 6.3 Runs only while seen

On Now playing and dressed, or behind the whole-screen picture (dressed.js:261). With no music it comes to rest and uses nothing. While the graphics context is lost the plain glow shows (204-213).

### 6.4 `shines[0]`, the main colour (colours.js, artist.js:40-53)

- `standOut` (colours.js:54-87) on the 48x48 dots: 24 hue bins; dots with OKLab strength < .045 are left out; weight = min(1, strength/FULL[bin])² x common(hue), common(h) = 1 - .6 max(0, 1 - |h-.1|/.13); each picture divided by (sum + dots.length x .012), where dots.length is the byte count, 9216. Bin score = own + .6 of each neighbour. Take the highest up to 4 times; stop under .04 x pictures or under .1 of the first; clear 2 bins to each side.
- The hue and strength of what is found come from the weighted sums of a and b over that bin and its two neighbours, not from the bin's middle (colours.js:82-83).
- FULL[bin] = the largest strength a screen can show for that hue at lightness .5, .65 or .8 (colours.js:34-48).
- `mood` = clamp((lightness-.5)*.4, -.1, .03); lightness = mean OKLab L of every fourth dot (colours.js:114-123).
- With a colour: shade(.53 + .1y + mood, clamp(strength*1.35, .09, .2), hue - .035y), y = max(0, 1-|hue-.28|/.08) (colours.js:108-111).
- With none: shade(.42 + mood, soft, hue) with the cast's hue and soft = clamp(cast*3.2, .035, .075), or hue .72 and soft .012 when it is grey (artist.js:42-46, colours.js:91-104). Grey = the cast's strength is under .01, or the dots agree on it by less than .8 (colours.js:103).
- `shade` lowers the strength by x .94 until the colour is in sRGB (colours.js:34-44). In sRGB = each linear channel within -.002 to 1.002; the search for FULL starts at strength .4. The OKLab matrices to copy are at colours.js:14-31.
- `--tint` is set on `#now` too (dressed.js:296). I found no rule in the CSS inside Now playing that reads it.

---

## 7. Title, logo, artist and album (dressed.js:347-401)

- Title: song title, "No title", or "Nothing is playing" with no line under it (353-357). It is not a key.
- Dressed: `artistName(title, font, 24)` (artist.js:256-275). A title wider than 24 letters and with a space is set on **two lines**, broken where the wider half is narrowest. `letters` = the wider line, at least 4.
  - Width in letters, Agency FB: 1 for a character below U+0250, 2.3 for Chinese, Japanese and Korean, 1.6 for the rest (artist.js:249-251).
  - Width with a picked font: measured at 100 px (uppercase when it is set so) / 100 / .47 (picks.js:22-25, 68-71).
  - "Other script": no picked font, and a character above U+024F outside U+2000-206F (artist.js:271).
- Picked font: `artist_look`'s `font` is `{face}` (system font; weight and caps from the table, picks.js:12-19), or `{f}` (own file via `pick_bytes`, weight 400). `caps` true/false overrides. With neither: Agency FB 700, uppercase (picks.js:58-66). **`caps` alone, with no font, counts as picked too**: Agency FB with line 1.06 and tracking 0. A font file that can't be read falls back to Agency FB.
- By line: "Artist · Album" (" · "), each part a link, underlined on hover with offset 3 (player.css:30). Wraps. Disabled without an id. Artist goes to the artist, album to the album; both close Now playing (358-379).
- Logo, only when dressed, switched on and there is one: under the title, key to the artist, margin 2 0. Width = min(50cqw, 4.6vh x wide, 5.2vh x even), wide = w/h, even = sqrt(w/h) (dressed.css:29-31, artist.js:241-242). `white: true` paints it white (artist.css:62). The by line then has the album only, but keeps the artist when the song's artist is not exactly the logo's (a guest) (dressed.js:367-377). A logo that can't be decoded: the name stays. Focus on the logo: ring 1px ink, offset 4.
- Spacing: dressed, the block is a column with gaps clamp(8, 1.5vh, 16) (dressed.css:24).
- Artist: `artist {id, have:null}`, kept for 30 artists (dressed.js:407-420), then `artist_look`. If `artist` fails, the look is asked for with the song's own artist and album (dressed.js:416). Not there after 400 ms (artist.js:136, 144): the title is shown in the app's font first and changes when it comes (dressed.js:457-461).
- Change of words: new ones fade in over 320 ms ease-out, the old ones, held in place on top, fade out over 200 ms (default easing of the web animation: linear) (384-401). Nothing is redrawn when song, look and logo are as before (441-442).

---

## 8. Lyrics

### 8.1 Keys above them (32x32 round, sign 14x14: dressed.css:14, app.js:595-602)

On: border #ffffff4d, fill #ffffff14 (dressed.css:15). Hover: border line-strong. Focus: 1px ink, offset 2.

| Key | Sign | There when | Words |
|---|---|---|---|
| Follow | text | the words don't follow | "Follow" |
| `now-sound` | `sound` | the lyrics have `sound` | on "How it sounds is under each line. Press to leave it out", off "How it sounds, under each line" |
| "By a machine" | text | English on show and `english_by` is "machine" | |
| `now-english` | `english` | the lyrics have `english` | on "English is under each line. Press to leave it out", or "English is under each line, made by a machine. Press to leave it out"; off "English, under each line" |
| `now-look` | `look` | a song, on Now playing only | section 4 |
| `now-room` | `screen` | always | "Across the room: the whole screen (F)" |

Sources: lyrics.js:20-23, 137-147; room.js:419-420. Sign paths, on a 14x14 field: app.js:499-587. Both switches start on; kept as `now-sound`, `now-english` = "on"/"off". Settings has a group "Lyrics" with one row for the first: "How they sound", "Japanese, Chinese, Russian and others in our letters, under each line." (settings.js:35-38). There is none for the English. The whole-screen key does nothing without a song (room.js:42).

### 8.2 What `#now-said` says

- No song: "Play a song to see its lyrics here."
- Asked: "Looking for the lyrics."
- Failed: "The lyrics could not be asked for. <why>" in signal
- Otherwise the engine's `says`: "" / "These lyrics have no times, so they do not follow the song." / "Navidrome has no lyrics for this song."

(lyrics.js:96-114; engine/src/lyrics.rs:336-341)

### 8.3 Lyrics with no times (sung.css:9-10, 45, 49)

Plex Sans 500, 20/1.24, tracking 0, #c9cdd2 (dressed #ffffffe0), padding 5 0; not keys. Under-lines .8em, no margin, opacity .72. The box has 12 free at the right (sung.css:3). Starts at the top; scrolls normally.

### 8.4 Timed lyrics: the look

| Part | Value | Source |
|---|---|---|
| Line | Plex Sans 600, clamp(21, 2.15vw, 38), line 1.24, tracking -.012em, left, padding .42em 0 | sung.css:4 |
| Unlit | #9297a1; dressed #ffffff9e | sung.css:4-5 |
| Lit | #f0f1f3; dressed #ffffff | sung.css:4-5 |
| In the side panel | 22 (no times: 17); always the undressed colours | queue.css:111-113; `.is-dressed` is on `#now` only |
| How it sounds | .56em, line 1.32, 500, tracking 0, .3em above | sung.css:43 |
| English | .56em, line 1.32, 400 italic, tracking 0, .3em above, left to right | sung.css:47 |
| Backing voice | .62em, line 1.3, 500, tracking 0, .3em above | sung.css:54 |
| Second singer | right-aligned, 12% padding left | sung.css:55 |

Italic: no italic Plex file is loaded (fonts.css), so the web view slants the Regular.

Order in a row: words, how it sounds, English, backing voice (sung.js:64-90).

Box: 28 further left than the column; padding 18 right, 28 left (room for the glow); no scroll bar; empty 21vh before the first row and 48vh after the last; masked top to bottom: clear at 0, full from 13% to 76%, clear at 100% (sung.css:14-17).

Pointing: title "Jump to 1:23". Read out: `spoken`, or else the text, once (sung.js:68, 92). Focus: ring 1px ink, offset -1 (sung.css:7).

### 8.5 Softness by distance (sung.js:230-236, sung.css:21-22, 64)

    head = max(0, row to look at)
    far  = lit ? 0 : (row < head ? head-row+1 : row-head), at most 6
    opacity = 1 - .145*far;  blur = .55*far px

| far | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| opacity | .855 | .71 | .565 | .42 | .275 | .13 |
| blur | .55 | 1.1 | 1.65 | 2.2 | 2.75 | 3.3 |

The row just sung starts at 2, the next one at 1. Opacity and blur change over .45s ease-out, colour over .3s ease-out. All rows are clear while not following; the one pointed at is clear while the pointer moves; so is one with the keyboard's focus. Before the first row has begun, row 0 is clear but not lit.

### 8.6 Which rows are lit (sung.js:198-227)

- Row to look at = last with `from` <= ms.
- Lit = that one, and every earlier one with ms < `end`.
- A row with no `words` lights as a whole (sung.css:28), its under-lines too.
- In a row **with** `words`, only pieces get the lit colour. The English line, and a sound line with no `sounds`, keep the unlit colour (#9297a1, dressed #ffffff9e) and only become clear and sharp with the row. The comment at sung.css:46 says the English lights up with its line; no rule does that.

### 8.7 The light on a word (sung.js:42-62, 213-222; sung.css:30-40)

- Pieces form a word until one ends in a space, or in a script without spaces (regex at sung.js:37). A word is never broken across lines.
- `sung` = 0 before `at`, 1 from `end`, straight between.
- The lit colour is a second drawing, masked: **edge = sung x 125% of the piece's width; full up to edge - 25%, none from edge on**. Right to left (regex at sung.js:38): mirrored.
- The lit drawing comes and goes with the line over .5s ease-out.
- From the word's first `at`: it moves up .045em over .5s cubic-bezier(.2,.7,.2,1); only while its line is lit.
- A word with a piece of 1100 ms or more glows while a piece of it sounds (0 < sung < 1): shadow 0 0 .5em #ffffff80, over .7s ease-out. On the unlit drawing only, never on the lit one.

### 8.8 Dots, while nobody sings (sung.js:104-121; sung.css:58-61)

The engine adds a row `rest: true` for a gap of 5000 ms or more (lyrics.rs:28-30, 357).

- Three round dots .4em, .3em apart, white; row padding .72em, font size as a line. A row that is over is invisible but keeps its height.
- dot n (0-2): opacity = .28 + .72 x clamp01(done x 3 - n), done = (ms-at)/(end-at).
- breath = 1.05 - .07 cos(2pi (ms-at)/2800).
- Last 520 ms: goes = 1 - clamp01((end-ms)/520). Under .45: scale = breath + .4 goes. From .45: scale = (breath+.18)(1-(goes-.45)/.55), and opacity = 1-(goes-.45)/.55.
- Goes by the song's time, so it holds when paused. Calm: scale 1.

### 8.9 Gliding to a row (sung.js:239-281)

Place: scroll = round(row's top - .3 x box height), 0 before the first row.

1. The list is scrolled there **at once**; `by` = how far it moved (0: nothing else happens).
2. Rows within one box height above and two below the old place slide from where they stood: offset `by` + what was left of a glide under way.
3. wait = clamp(n - first + 1, 0, 6) x 34 ms, n = place among those rows, first = the row to look at. So rows above it start at once, that row after 34 ms, up to 204 ms.
4. The slide: 640 ms cubic-bezier(.25,.7,.2,1).
5. Further than one box height: no slide; the box fades from 0 to 1 over 320 ms ease-out. Calm: neither.

When the box changes size, the row is put in its place with no motion if it is off by 2 or more (sung.js:246-252, side.js:109).

### 8.10 The clock (sung.js:14-25, 142-193; docs/PLAYER.md:70-76)

The code and PLAYER.md agree.

    ms shown = at() * 1000 + 60                      // LIGHT_EARLY
    moving   = playing.moves and playing.sound == the song on show

    moving:
      guess = clock.at + min(.7, now - clock.when)
      read same as last time -> told = guess
      off  = read - guess
      jump = no last read, or off > .3, or off < -1.2
      clock.at = jump ? read : max(told, guess + off*.2);  clock.when = now;  told = clock.at
    not moving:
      lit = told - read
      at  = (there was a last read and 0 < lit < 1.2) ? told : read
      clock = {read, at, when: now, told: at}

- `read` = `player.at`, told about four times a second. A frame timer runs only while it moves (188-193).
- Words move only while there are timed rows on show and (`settles` or `sound` is this song) (176). The last song's words stand still until the next ones come.
- A jump makes the next answer count as a jump (146-148, app.js:777).

### 8.11 Pressing, scrolling, following

- Press on a line: follows again, jumps to `at`, and shows that moment at once, without the 60 ms (sung.js:95-99). When the song can't jump, the press still shows that moment, and the music does not move.
- Scrolling by hand stops the following: 12 or more of wheel travel, with less than 300 ms between moves (lyrics.js:229-237). Scrolling with a finger on a touch screen stops it at once (261). Follow then shows. A new song follows again (93).
- Follow: glides to the row (213-217).
- A pointed-at row is clear for 1200 ms after the pointer last moved, and until a glide (239-253, sung.js:257).
- Sounds/English switch (lyrics.js:151-171): off, they fade over 140 ms ease-in first; then the rows glide to their new places over 420 ms cubic-bezier(.25,.7,.2,1), and on, the new lines fade in over 420 ms ease-out. The row on show stays.

### 8.12 Asking

- `lyrics {id}` once for each song; the last 20 are kept; a failure is dropped after 5000 ms (174-196).
- Next song's: looked at every 8000 ms while the words are on show, music goes, there is a connection and this song's are here (199-204).
- New words: the box fades in over 320 ms ease-out (133).

---

## 9. The side panel

Width 340. Holds one of four: queue, lyrics, credits, you and this song (side.js:17-30). On Now playing it has no fill, so the colours show through. Frame: border 1 line, padding 14 16 0; it ends 14 above the bar (queue.css:2-5, app.css:17). Scrolls inside. Gaps between a panel's own parts: queue 10, lyrics 0, credits 6, you 6.

**Under the panel**, only when there is no connection, small red text: "Navidrome can't be reached. <why> Songs marked ↓ are available offline. Search and edits return when connected." (app.js:1129, index.html:239). Under that `#sign-in-note` (index.html:240).

### 9.1 Keys on the bar (side.js:32-106, index.html:348-354)

Lyrics, credits, you and this song, queue, mini player. Signs `lyrics`, `credits`, `yours`, `queue`, `pop`, 16x16. Lit: border #ffffff36, fill #ffffff0b (player.css:41).

| Key | Words |
|---|---|
| Lyrics, on Now playing | "Lyrics with nothing beside them"; when so: "Show the queue beside the lyrics" |
| Lyrics, elsewhere | "Lyrics"; on: "Back to the queue" |
| Credits | "Who made this song"; on: "Back to the queue" |
| You | "You and this song"; on: "Back to the queue" |
| Queue | "Queue" |

- **On Now playing, "lyrics" means: the panel is shut** and the lyrics have the room (36-38).
- Pressing one that is on puts back the queue, open or shut as it was before (`sideWasOpen`); lyrics on Now playing always open it again (86-91).
- Queue key: queue on show closes the panel; otherwise it opens with the queue (100-103).
- Closing Now playing with "lyrics" chosen shows them in the panel. Opening it while the lyrics are in the panel shuts the panel (36).

Motion: .36s cubic-bezier(.3,0,.1,1) for the column's width, the gap and the panel, which moves right by `edge` as it goes (player.css:8-14). What comes into an open panel fades in over 320 ms (side.js:79). The class that lets it slide goes after 500 ms (70-73). Now playing's columns follow the width on the way: the cover grows.

### 9.2 Queue: head (index.html:181-198, queue.css:7-20)

"Queue" Agency FB 700 28/28 .012em; count of **all** songs in the queue, also those before, mono 12/16 ink-muted; keys 32x32, 6 apart:

| Key | Sign | Words |
|---|---|---|
| Autoplay | `endless` | "Autoplay is on" / "Autoplay is off" |
| Mix | `mix` | on "Songs mix into each other. Bit-perfect up to the mix and after it", off "Mix songs into each other" |
| Fit | `fit` | "How closely songs fit" |
| Keep | `listAdd` | "Keep as playlist" (not offline) |
| Clear | `bin` | "Clear what comes after this song" (signal; border signal at 45%; hover filled, sign #0a0a0a) |

On: border #ffffff80, fill #ffffff1c. Keep is off when the queue is empty, Clear when nothing comes after the current song (queue.js:335-337); Clear switched off has the plain sign colour and border `line`.

Fit opens a part: "Fit", slider 0-100 in steps of 5, the number, and a sentence (app.js:452-471): "Songs that fit the last ones (<loose | fairly close | close | closest>, by tempo, genre and key) are lined up when the queue is about to run out." or, at 0, "Any songs from the library are lined up when ..."; autoplay off: "Autoplay is off. The music stops when the queue ends."; then "Shuffle keeps songs that fit together, and artists apart." or at 0 "Shuffle is by chance alone."; mix on and fit above 0: " Both look for songs that mix first." Words: 0 any, <35 loose, <70 fairly close, <100 close, 100 closest. Told when let go (app.js:1094-1095). Opens and closes over 240 ms cubic-bezier(.3,0,.1,1) (queue.js:347-362). The part: padding 10 0 4, gap 6, a 1px `line` on top. The slider's tooltip: "How closely songs follow each other, in autoplay and in shuffle". An answer that refuses something is shown in red in the queue's line of text (app.js:317).

Empty: "Nothing is lined up. Press a song in an album or in a search.", offline at the start "No saved queue for this account." (queue.js:338).

### 9.3 Queue: now card and rows (queue.css:52-86)

- "Now playing" label; at the right, when songs came before: sign `before` and their number, mono 12. "Show the 3 songs before this one" / "Hide ..."; they are listed under "Before this one" at opacity .62 (queue.js:234-247). The key: padding 5 7, hover border #ffffff36. Opening it scrolls so that the part from the current song on begins 70% down the list (queue.js:513-519).
- **Card**: columns 60 / 1fr / 27, gap 12, padding 10 8 12 10, border 1 #ffffff2e. Cover 60. Title Plex Sans 600 15/21 #fff; "artist · album" 12/16 #ffffffd1. Behind: the cover at 160%, blur 22, saturation 1.7, brightness .36. At the foot a 2px white line, width at/length, told once a second and moved over 1s linear (queue.js:379, 399; queue.css:101). A press on the name **opens or closes Now playing** (queue.js:165). A new card fades in over 320 ms.
- **Mix line**: olive dot 6 (lab), words mono 12/16 ink-muted, tempo in ink; while mixing the words are lab (queue.css:40-45). Gap 8, padding 2 2 0. Two equal tempos are one: "126 BPM". The words are the engine's (bar.rs:108-143): "Mixing", "Next on the album: no mix", "The web player does not mix songs", "Goes into the next near its end", "Mixes in on the beat" + "124 → 126 BPM", "Comes in as this rings out", "Starts right after this one", "No time left for a mix", "No mix suits the next one", and ", at 44.1 kHz to its end: not bit-perfect".
- **Row**: columns 26 / 40 / 1fr / 54, gap 10, padding 6 16 6 10, so 52 high. Number mono, right, ink-muted; title 14/20; "artist · album" 12/16; length mono at the right. Hover: fill #ffffff0f, and the length gives way over .12s to dots and cross (27x32 each). Saved songs have " ↓" after the title (app.css:263-267). Grip "Pull to move"; cross `Take "<song>" out of the queue`.
- **Press on a row**: plays it, `queue_jump {at}`. Without a connection a song that is not saved answers "This song needs a connection." (queue.js:95-101); its words are ink-faint and the pointer says not allowed (app.css:268-271). Without a connection the tooltips are "Available offline" and "Requires a connection", also on the card in place of "Now playing and lyrics" (app.js:253-258).
- **Covers in the rows, the card and the headings move too**, with the small video: when 15% is in sight, after 160 ms, at most 32 at once, also while the music is paused; not while the window is hidden, nor under the whole-screen picture or a music video. Which albums have one: `moving_albums`, asked every hour, and 60 s after a failure (moving.js:272-379). The blurred light in the card does not move.
- **Headings** (queue.js:43-89): "From" or "Shuffled, from" + name (600 16/1.3, link) + "2 of 5" + cover 40; a source seen before gets one line "From <name>"; "Added by you" + count; "Autoplay", "Songs that fit the last ones" or "Any songs from the library", + count; "Next"; with more than 6 parts one: "Next, all mixed". Names without one of their own: Daily mix, Favorites, Songs, History, Talk a vibe, How are these two connected? (31). With no name to give, "Next". The heading's cover opens the source, "Open <name>". Padding 14 16 8.
- End: "Then the queue starts over." / "This song repeats." / "Autoplay lines up songs that fit before this one ends." / "Nothing comes after this song."; "and 12 more songs" (268-271). 100 rows are drawn, 100 more when the end is within one box height (13, 537-543).
- Rows slide to new places over 300 ms cubic-bezier(.25,.7,.2,1); new ones fade in over 260; gone ones fade and move 14 right over 200 ease-in (297-323).
- **Pulling**: starts after 6 up or down, not on the keys or on earlier songs. Row fill #1b1d21, shadow 0 6 22 #000a; the others make room over .18s ease-out; within 36 of an end the list moves 7 a frame; Esc puts it back (412-505). On the number, Up and Down move the song (132-137).
- After clearing, for 12 s: "4 songs cleared." and [ Undo ] (17, 341-343).
- **Foot**, once a second (374-399): least height 32, padding 8 12 8 16, a 1px line on top; "1 h 5 min left" + "until 10:42 PM"; "Stops after this song" + time; "Stops in 30 min" + "about 10:42 PM"; "This song repeats"; "1 h 5 min, over and over". Moon key: "Sleep timer" / "The sleep timer is on". Its menu: "After this song", "In 15 minutes", "In 30 minutes", "In 45 minutes", "In an hour", and when set "Switch it off" (401-406). Signs: `songs` for the first, `moon` for the times, `out` for the last.

### 9.4 The three dots menu (queue.js:114-125, edit.js, edit.css:2-7)

On the card and on each row, also by right-click. Title "More · <song>". In this order:

| Words | Sign | When |
|---|---|---|
| Play next | playNext | the song comes after the next one (not for the next, the one that plays, or those before it) |
| Add to a playlist | listAdd | connected |
| Watch the video | video | it has one |
| Go to the album | albums | `album_id` |
| Go to the artist | artists | `artist_id` |
| Song radio | radio | connected |
| Take out of the queue | out | always, also for the one that plays |

- Least width 190, padding 6, surface-1, border 1 line-strong. Rows 40 high, padding 0 12, gap 12, Plex Sans 14, #f0f1f3; sign 16 in ink-muted; hover or focus: fill #ffffff14, sign ink.
- Stands at the key's left, 6 under it; 6 above it when it would come within 8 of the bar; at least 8 from the window's edges (edit.js:34-40). A right-click opens it at the pointer (since Dec 30, 2026), above it when there is no room under it.
- In: .16s ease-out from 4 higher and clear (edit.css:39-43). Out: at once.
- First row has the focus. Up, Down (round), Home, End, Space, Return; Esc and Tab close it. Closes on a press elsewhere, scrolling, resizing, or the same key again (17-19, 54-71).

### 9.5 Lyrics in the panel

The same view (section 8) with the sizes of 8.4, title "Lyrics" in Agency FB 28, no look key. Moving it puts the row in its place with no glide (side.js:46-51).

### 9.6 Credits (people.js:42-92, people.css:2-27)

"Credits" 28 + number of people; "title · artist" 12/16, one line. Then per part a label ("Performed by", "Written by", "Produced by", "Recorded and mixed by", credits.rs:40), padding 16 16 7, and rows: padding 7 16, gap 12, photo 40 square (crop at 50% 18%, in over .3s ease-out (people.css:68); else the sign) on #ffffff12, the sign at 46%, name 14/19, what they did 12/16 ink-muted, and "12 songs" mono at the right when more than 1. Hover #ffffff0f. A press opens the person's page. No name: "No name". The list fades in over 320 ms.

Texts: "Play a song to see who made it." / "Looking for who made this song." / "Nobody is named for this song yet: not in MusicBrainz, at Apple Music or in its file." / "Who made this song could not be asked for. <why>". Asked once a song, only while on show; 40 kept; empty or failed ones dropped after 5000 ms.

### 9.7 You and this song (yours.js, yours.css)

- "You and this song", "title · artist", then a box in the light of the cover: the facts. In each the **number is on top** and its label under it, 6 apart, and under the label the week's words where there are any, mono 12/16 (yours.css:17-22). Numbers Agency FB 700 58/.86 uppercase #f6f6f4, the first 46; labels ink-muted. Labels: "First played" or "Played once"; "times in all" or "times, all that day"; "most in one week" with the week, and a 7x7 white square before the label.
- Two columns, gaps 20 and 12, the first fact over both. In a box 560 or wider (the 900 window, where the panel is under the library) all stand side by side, 48 apart, numbers 50 (yours.css:29-35).
- Bars: 92 high (64 when the window is 760 high or less), at most 24 wide, least height 3, none for a stretch without a listen, colour `tint` (else #f6f6f4), a 1px #ffffff7a line under them. Full colour, **but at .66 when one of the bars holds the best week**; that bar is white at 1 (yours.css:44-47). The bar pointed at is white on #ffffff1f. 24 above; the chart is at most max(220, bars x 24) wide. Under them the first stretch and "Now"; pointed at, that stretch and "3 times" or "not once".
- "Often right after it": rows with cover 40, a press plays the song now, keys "Next · ..." and "Add to queue · ..."; signs `playNext`, `playLast`; answers "Plays next." / "At the end of the queue." for 4000 ms, or in red "This song needs a connection." / "Not in your library any more." A song that is not in the library has "Not in your library" and can't be pressed.
- Texts: "Play a song to see since when you know it, and how often you came back." / "Getting what you listened to." (after 250 ms) / "You have not played this before." / "You played this for the first time today." / "There is nothing yet. Atlas gets what you listen to from ListenBrainz." / "Counted up to ...".
- Change: old out over 200 ms, new in over 320, height over 400 cubic-bezier(.3,0,.1,1). Nothing in the rows can be pressed for 500 ms after new ones come.
- Asked again after 5 s while the song was never played (yours.js:42). Atlas is asked to look for new listens (`history_look`) when the panel comes on show, if the last look is over 60 s ago, and each 15 min while it stays (yours.js:13, 43; history.js:13, 569-585).

This panel is large enough for a spec of its own; `tools/pages/yours-steps.js` lists what it must do.

---

## 10. The readout

Not on Now playing itself: on the bar, `#signal-path` (index.html:333-339, player.css:48-57).

- Line 1 `signal.format` ("FLAC 24/96"), Plex Mono 11/1.45 uppercase. Line 2 `signal.mode`, also uppercase, so "BIT-PERFECT" is what is drawn (player.css:49), 10, .04em, #a5a9b1; `tone` "exact" is bitperfect #4fd6e8, "lab" is lab #a8b86e (but see 2.2 for dressed Now playing). 3 apart. Hover underlines line 1. Tooltip "Audio details".
- Pressed: a box 8 above, right-aligned, 270 wide + 16 padding, #101215, border 1 #ffffff30: "Signal path" and `signal.more` in #f0f1f3. Closes on a press elsewhere, or Esc (then Now playing stays, player.js:128-138).

| Who plays | format | mode | tone | more |
|---|---|---|---|---|
| Engine, exact | the readout before " → " | Bit-perfect | exact | the readout, "FLAC 24/96 → Scarlett Solo 96 kHz" |
| Engine, not exact | same | Not bit-perfect | | same |
| Engine, mixing | same | Mixing | lab | same |
| Second player | the song's `readout` or "Audio" | Web player | | "Playing through the web player." |
| Nobody | same | Source | | "Output details appear when playback starts." |

(bar.rs:48-61)

---

## 11. Opening and closing

- Opens and closes with the cover on the bar ("Now playing and lyrics") and the queue's card (lyrics.js:45-51, 257). The bar's cover has a 1px ink ring, offset 2, while open (app.css:224).
- Opening (45-62): closes the settings; keeps the library's scroll; hides the library; the left column fades in over 320 ms ease-out and the words over 320 ms when drawn; the colours over .7s the first time only (reopened, they are there at once: nothing takes `is-lit` off on closing, dressed.js:206, 291, 452 are the only places that do); the header slides away after 1400 ms. Nothing slides or grows from the bar.
- Closing (64-73): at once; the library is back where it was scrolled to. The lyrics go back to the panel.
- Going anywhere (tabs, artist, album, settings, a search) closes it first (`go` and `goTo` call `closeSettings`, which calls `closeNow`: library.js:663, 724, settings.js:363; opening the settings: 348). Back closes it and goes nowhere else (library.js:732-736). While open no tab is marked (924).
- After an update it opens again if it was open (updates.js:77, 103).

---

## 12. Keys (app.js:1207-1314)

Not while typing, and not while a question box is open. Command or Control.

| Key | Does | Held down |
|---|---|---|
| Esc | leaves a text field; else closes the settings; else closes Now playing | |
| Space | play or pause; a focused button lets go first | no |
| Cmd Right / Left | next / previous | no |
| Cmd Up / Down | volume +5 / -5 | repeats |
| Shift Right / Left | 5 s on / back | repeats |
| Cmd L | love | no |
| F | across the room, whole screen | no |
| / , Cmd F, Cmd K | search (the last two also while typing); the header comes back as it has the focus | no |
| Cmd , | settings (also while typing) | |
| Cmd [ , Option Left | Back, so closes Now playing | no |

An open menu, a pulled song and the signal path take Esc before Now playing does. There is no key that **opens** Now playing. Shift with an arrow sends `jump` with the new place (app.js:938); the pages never send `step`.

---

## 13. Engine commands

Answers that say "news" are `{player: {...}}`, with the queue's fields beside it when the queue changed (playing.rs:227-235). Numbers are lines in `app/src/main.rs`.

### 13.1 `player` (player.rs:841-898), also sent by itself as the event "player" (main.rs:443-446)

| Field | Used here for |
|---|---|
| `turn` | drop older news; the queue's turn is checked apart (app.js:326-349) |
| `song`, `serial` | cover, title. The bar's cover waits while `settles` |
| `goes` | Pause/Play, colours flow, covers move |
| `moves`, `sound`, `at`, `settles` | the lyrics' clock |
| `length`, `can_jump` | line pressing, times |
| `opening`, `by`, `play` | `play` tells a new play for "You and this song" |
| `signal {format, mode, tone, more}` | readout |
| `keys {play, previous, next, love, shuffle, repeat}`, each `{sign, words, can, on?}` | bar |
| `mix {words, tempo, on}` or null | the queue's mix line |
| `volume {percent, words}`, `says {number, words, wrong, stays}` | bar |
| `other {number, song, from, on, jumps, to}` or null | second player |
| `engine`, `upto` | settings, record |

A jump on its way: `at` from the news is left out unless `serial` changed (app.js:331-332).

Queue fields (queue.rs:415-428): `songs, serials, at, repeat ("off"/"all"/"one"), shuffle, then, from {kind,id,name,cover} or null, sleep (null, "song", unix seconds), mix (null or a word), cleared, serial?, position?`.

A song (browse.rs:135-161): `id, title, artist, album, album_id, artist_id, cover, seconds, readout, track, disc, loved, bpm, genres, facts`, and in the queue `auto` or `added` (queue.js:40).

### 13.2 Commands

| For | Command and arguments | Answer | Line |
|---|---|---|---|
| Everything at the start | `queue` | news with queue | 1002 |
| Keys, jump, volume | `player_press {what, to?}`: play, go, stand, next, previous, repeat, jump (s), step (s), volume (0-100) | news | 1067 |
| Shuffle | `player_shuffle {on: bool or null}` | news | 1085 |
| Heart | `love` | news | 1095 |
| Lyrics | `lyrics {id}` | 13.3 | 988 |
| Artist | `artist {id, have}` | `{mark, page: {id, name, loved, albums, groups}}` or `{same: true}` | 663 |
| Look | `artist_look {id, name, albums: [id]}` | `{video, still, logo {f,w,h,white,own?}, font {face} or {f}, caps, light, theirs, pick}` | 1155 |
| Picked font | `pick_bytes {file}` | bytes | 1239 |
| Colours | `cover_bytes {path}` | bytes | 1147 |
| Moving cover | `moving_cover {id}`, `moving_small {id}` | file name or null | 1313, 1306 |
| | `moving_anew {file}`, `moving_far` | name or null; `[here, all]` or null | 1320, 1327 |
| | `moving_albums` | list of album ids | 1299 |
| Credits | `who_made {id}` | `{people: n, parts: [{name, people: [{id, name, photo, songs, did}]}]}` | 1333 |
| You and it | `song_past {id, names: [title, artist, album], now, zone: [[from, minutes ahead]]}` | `{mark, times, first, week {times, told}, bars [{told, times, best}], next [song + times], lately, until}` | 1565 |
| | `history_songs {at: null, ids}`, `history_look` | songs; `{new, running, why}` | 1573, 1558 |
| Queue | `queue_jump {at}`, `queue_move {at, to}` (`to` counted with it taken out), `queue_remove {at}` | news with queue | 1049, 1019, 1125 |
| | `queue_add {songs, next}`, `queue_clear_rest`, `queue_undo_clear` | same | 1043, 1025, 1030 |
| | `queue_sleep {minutes: 0 = after this song, null = off}`, `queue_mix {on}` | same | 1037, 398 |
| Autoplay | `autoplay`, `autoplay_set {on, strength}` | `{on, strength}` | 362, 370 |
| Saved songs | `available {ids}` | ids that are here in full | 995 |
| Videos | `video_songs` | list of song ids (videos.rs:152-155) | 1252 |
| Window buttons | `window_row {away}` | whether they stand in the row | app/src/row.rs:12 |
| Connection | `line`, every 2 s (app.js:1141-1180) | `{up, why, seconds}` (browse.rs:56-59) | 974 |
| Second player, record | `player_other {said}`, `player_switch {engine}`, `player_lines {since}` | see player-bar.md | 1107, 1113, 1119 |
| A look's file, all of it | `look_bring {file}` | nothing, once it is here | 1245 |
| Mini player | `mini_toggle` | nothing | 2049 |

A failure is a sentence to show.

`artist_look` in full (picks.rs:186-227): `video`, `still` and `logo` are null or `{f, w, h, ..}`; one added by hand has `own: true` and comes from `/pick/`, else from `/look/`. `still` can also be `{cover, kind: "photo"}`; its `kind` is "wide" or "photo" for a picture of his own. `light` is null, `{cover}` or `{own}`. `theirs` is `{video, still, logo}`, all true or false: what Atlas has, whatever is picked. `pick` is the pick itself, `{}` when there is none.

`song_past`: `first`, `lately`, `until`, `week.told` and a bar's `told` are words for a day or a stretch, ready to show, not dates (history/song.rs:153-171, 243-257). `week`, `first`, `lately` and `until` can be null; `bars` is empty when all listens were on one day. `lately` is set only when this song has no listens.

Pictures by address, `media://localhost`: `/cover/<id>/400`, `/cover/<id>/whole`, `/look/<file>`, `/pick/<file>` (app.js:23), `/moving/<file>`, `/face/<photo>` (people.js:25). In Swift these need calls of their own: only covers and picks have a command that gives bytes.

### 13.3 `lyrics` (lyrics.rs:230-239, 323-383)

    { timing: "lines" | "plain" | "none", lang, says,
      sound?: true, english?: true, english_by?: "theirs" | "machine",
      no_sound?, no_english?,                      // reasons, for the record only
      lines: [ { from, at, end, text,              // ms; at and end are null when plain
                 words?:  [{at, end, text}],       // text ends with a space at a word's end
                 back?:   [{at, end, text}],
                 sound?, sounds?: [{at, end, text}], english?,
                 voice?, other?: true, spoken?, rest?: true } ] }

`from` = 220 ms before `at`, but not before the row before it is over (lyrics.rs:28, 375-380). `end` includes the backing voice. `other` is for even voices (364).

---

## 14. Reduced motion

No fades, glides or slides; the colours are drawn once and stand; a new cover's colours are there at once; covers don't move; dots light but don't breathe; words still fill with light, as that is not a transition (dressed.js:25-26, 272-275; sung.js:118-119, 268; moving.js:40-42; sung.css:63-67; player.css:11).

---

## 15. Not determined

1. Nothing was run or measured on a screen. All sizes in 3.3 are calculated.
2. How WebKit's blur (78, 22 and the .55 steps) compares with SwiftUI's `.blur(radius:)` was not tested. CSS gives the standard deviation; compare pictures before trusting the same number.
3. WebKit's line boxes for Agency FB at line heights .9 and 1, and the slant it gives the missing Plex Sans italic.
4. Whether the dressed colour of `#mode` (2.2) is meant. It follows from the CSS; I did not see it drawn.
5. All answer shapes, those of `artist_look` and `song_past` too, were read from the code that builds them, not from a real answer.
6. "Across the room" (room.js, room.css) and the music video (watch.js) are reached from here but are screens of their own, not specified.
7. Whether the flowing colours flash for a frame on reopening, when they come with no fade (section 11).
8. The moving light of the cover in the box of "You and this song" (`boxLight` in artist.js, yours.css:1-15) is named in 9.7 but not worked out in numbers.
