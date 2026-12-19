# ATLAS desktop · v6 handoff

**Design review for macOS and Windows** · [Open the study](../index.html) · [All 16 screens](screens/) · [Measured layout](screens/measurements.json) · [Review guide](../README.md)

Start with [the Orbits brief](../../briefs/orbits/README.md) and this file. The brief defines the drawing. The expanded playground defines the desktop composition, type, controls and interaction. [The implementation plan](../../../docs/REDESIGN.md) describes how to move an approved view into the app. Its earlier font and numbered Daily Mix proposals have been superseded.

![Default library with the player and the full 4,348-song study](screens/library.png)

## Implementation boundary

- Port one approved desktop screen at a time. Keep the existing Rust commands, navigation history, keyboard handling and playback state. Keep changes to the desktop client separate from the ATLAS website, NAS settings and music library.
- Use the app’s `ma-` components and semantic tokens. Scope new values to the approved view. The older [tokens](../../tokens.json) are the current client baseline. The values below and in [measurements.json](screens/measurements.json) describe this proposal.
- The studio toolbar, reference browser, sample selector, Adjust panel, divider and saved designs stay in the playground. The app gets the content inside `.scene`. Give the player and queue one shared owner across all views.
- Never ship the review clock, audio status simulation, fixture records, example lyrics or sample management responses. Resolve real media by stable ID. Use verified artwork, owner-supplied lettering and licensed fonts. No generated imagery or ATLAS planet mark.
- Treat the 4,348 count as a test case. Display the active library’s total. Search, loves, mix membership, queue order and the selected dot must refer to the same recording, including when names repeat.

## Type and layout

The standard capture is **1440 × 900 CSS px**, device scale 1, expanded preview. Rectangles in [the measured file](screens/measurements.json) are `[x, y, width, height]` from the top left. Dimensions in `cqw` and `cqh` follow the available scene, including after resizing. Use the responsive rules below and the linked CSS at other sizes.

| Role | Face and treatment | Standard measurement |
| --- | --- | --- |
| ATLAS | Agency FB Bold 700, capitals, tracking .045em | 33.84 px, line height 1 |
| Display | Agency FB Bold 700, capitals, tracking .012em | Songs 86.4 px, album 76.5 px, history 82.8 px |
| Orbits count | Agency FB Bold 700, tracking −.01em, line height .78 | 254.4 px. Add .157em below a count that includes a comma |
| Orbits subtitle and followed song | Agency FB Bold 700 | Subtitle 72.64 px with .9 line height. Song 28 px with .95 line height |
| Navigation and titles | IBM Plex Sans 400, 500 or 600 | Navigation 16.56 px, Songs title 16.85 px, artist 15.12 px |
| Facts | IBM Plex Mono, tabular numbers | Orbit labels 10.5 px, telemetry 11 px with .08em tracking, times 11–14 px |
| Artist identity | Approved artwork or lettering, then a supplied artist font, then the ATLAS display face | Preserve the artist’s own aspect ratio, case and spacing |

Load [the local font sheet](../../../app/ui/fonts.css) before the first capture. Preserve Agency FB for ATLAS, counts, screen titles and song callouts. Plex Mono is for data. The two optional artist examples are Doto and Bodoni Moda. Agency FB is proprietary. Check distribution rights before shipping.

| Surface | Values |
| --- | --- |
| Base | `#060709` ground, `#F0F1F3` ink, `#A5A9B1` secondary |
| Orbits | `#0A0A0A` ground, `#EDEDED` ink, `#A0A0A0` secondary |
| Rules and hover | 1 px `#FFFFFF23` lines, `#FFFFFF0B` row hover, `#DAE6F0` focus outline at 2 px |
| Cover light | 17% initial opacity for Albums. Blur `clamp(46px, 7.4cqw, 142px)` and darken toward the list. Keep the sleeve sharp |
| Controls | Square covers and list geometry, 3 px tool corners, round transport and dials, pill-shaped primary listening controls |
| Rhythm | Outer gutter `clamp(20px, 3.1cqw, 66px)`, content inset `clamp(26px, 5.2cqw, 100px)`. At reference size these are 44.64 and 74.88 px |

**Shell.** Use one 81.9 px top row with menu and ATLAS at left, six centered destinations and search at right. A 4 px mark identifies the current tab. Keep Orbits, Albums, Songs, Artists, Playlists and History in that order. The centre cross sits on the hairline. Command-K or Control-K focuses search. Escape closes the nearest layer.

**Player.** Reserve the bottom 95.4 px for the persistent player. Left to right, place a 55.8 px sleeve, two-line title, Loved, previous/play/next, elapsed time, seek scale, duration, audio status, volume and queue. The play disc is 39 px. The scale is 32 px tall. Use a 2 px `#FFCA85` playhead. Tick heights denote time, with 15-second and minute marks for normal tracks. Clicking the small cover toggles Now playing.

## Orbits

Use **Adjust → Home · 883** and switch **Show player** off before expanding for the two comparisons below. The initial desktop view above retains the player. The camera still uses the entire scene. The original sample follows Frank Ocean’s *Fertilizer*. The two views keep a single selection.

| Original home | Desktop v6 |
| --- | --- |
| ![Original Rings](../../briefs/orbits/3-system.png) | ![Desktop Rings](screens/rings.png) |
| ![Original Genres](../../briefs/orbits/2-constellation.png) | ![Desktop Genres](screens/genres.png) |

| Halfway through Genres → Rings | Wishlist | Ordered years |
| --- | --- | --- |
| ![Curved paths](screens/transition.png) | ![Wishlist](screens/wishlist.png) | ![Year grid](screens/ordered.png) |

Use [map.js](../map.js) for geometry, [navigation.js](../navigation.js) for input and animation lifetime, [orbits.css](../orbits.css) for overlays and [library.js](../library.js) for the offline adapter. The reference implementation is [Cosmos](../../../../atlas/app/js/lab.js#L23-L539).

| Rule | Exact behaviour |
| --- | --- |
| Scale | At zoom 1, `R = max(.52W, .74H)`, centre `(.58W, .50H)`, focal length `2.6R`. The disc crosses the right and bottom edges. Keep its cross at the centre and start the oldest band at `.16R` |
| Bands | Each decade gets weight `max(√n, .3 × max(√n))`. Use band edges from .16 to 1. For local year digit `y`, the ordered fraction is `.08 + .84 × (y + .5) / 10`. In the loose view replace .5 with the seeded draw. Undated songs occupy the outer band |
| Direction | Use the two widest XYZ axes with 55% rank and 45% position. Order each band by angle. Preserve the seeded sequence in `orbitLayout`. No track numbers on the rim |
| Perspective | Loose squash .40, ordered .68. Ordered radius .90R. Near points enlarge and far points dim. In portrait (`H > 1.15W`), use centre `(.50W, .44H)`, radius `max(1.2W, .62H)`, ordered scale .72 and selected angle −1.34 |
| Genres | Centre `(.5W, .5H)`. Radius `min(.42W, .62H) / .9`, with .56W in portrait. Multiply Y by .8, tilt .5 rad (.95 portrait), focal length 3.4 radii. Start yaw at .6 rad |
| Track | `q = (log1p(plays) / log1p(max(1, mostPlays))) ^ 1.6`. Base square side `1.3 + 2.4q` px, alpha `.66 + .34q`. Colour comes from the library family. Graphite and Glacier remain alternatives |
| Structure | 5,600 grey particles on 84 dotted radii. Genres uses 2,400 of them in the spiral arms and halo. Below a 600 px short window edge use 2,600 and 1,300. Dust RGB 205/205/205, size .6–1.3 px. Add 130 fixed stars. Only tracks participate in picking or counts |
| Drawing | Use ten alpha buckets per colour, reusable typed buffers and `lighter` compositing on wide windows. Small screens use `source-over`. Cap device scale at 2, or 1.75 small. Keep all tracks and clip only the drawing to the viewport |
| Year grid | Ten faint paths per band, two axes and 72 rim ticks with every sixth longer. Label decades on the near spoke with a 7 px tick. Wishlist uses a dashed path at 1.2 radii and up to 40 hollow 7 px squares. Never add wishlist entries to the track count |
| Motion | Genres advances .045 rad/s. Each ring point advances `.012 × min(9, r^-1.5)` rad/s relative to the followed point. Drag adds .006 rad per horizontal px, half applied to Rings. Release multiplies velocity by .94 each frame |
| Transition | 1.4 s between shapes, centre first. Apply `easeIO(clamp((morph − .42 × delay) / .58))` per point and a perpendicular offset of `.2 × sin(πt)` times the path length. Ordered grid takes .85 s, wishlist .42 s. Reversing a transition reuses its current progress |
| Selection | A pick takes the short turn to −.97 rad, .7–1.4 s by angular distance. The 11 px bracket closes over .55 s and the words swap at 30% of that interval. Protect the count and transport from the tag. Show the seven highest-played sites where labels fit |
| Input | Drag or arrows turn and tilt. Shift-drag, right-drag or Shift-arrows pan. Wheel, pinch and ± zoom between .45× and 12×. Home, zero or target resets. Enter or Space plays the selection. Pause motion independently of audio. OS reduced motion holds the map still and applies state changes immediately |

The home drawing needs the library’s recording IDs, release years, family names and colours, play counts, three sound coordinates and outstanding wishlist count. Reconcile local playback and history counts once per track. The sample generator already stores the larger of the two. Map unanalysed tracks near measured siblings, then near the family. Keep the 24-song mix separate from the full library. Never render a sampled subset as the full collection.

## Albums and Songs

| Albums · Nude highlighted | Songs · full library | Show menu |
| --- | --- | --- |
| ![Album hover controls](screens/albums.png) | ![Songs](screens/songs.png) | ![Visible columns](screens/show.png) |

**Albums.** At 1440 px the shelf begins at x 74.9 and occupies 523.2 px. Four covers fit per row. The list begins at x 691.6 and occupies 673.5 px. Switch releases in place, keep the chosen sleeve marked and preserve the alternate strip view. Keep the three release-wide icons on the summary line, in order Play, Play Next and Play Last.

The 45.6 px song row includes a 1 px rule. On hover or focus within the row, allocate 202 px from the title, keep duration and heart still, and reveal **Next** and **Add to queue** 94 px from the right. Use 28 px high buttons, 12 px medium Plex Sans, a 4 px gap and a 1 px outline. At a list width of 495 px or less, reserve 80 px for two 32 px icon controls. On touch, keep those controls visible. Keep song-specific accessible names. Separate the row’s play control from the action buttons so a queue press never bubbles into playback.

| Gesture | Result | Desktop binding |
| --- | --- | --- |
| Select title | Start the selected recording in release order | `playSongs(songs, at)` → `queue_play` |
| Next | Insert that one recording immediately after the current track | `addToQueue([song], true)` → `queue_add` |
| Add to queue | Append that one recording after the existing tail | `addToQueue([song], false)` → `queue_add` |
| Loved | Toggle only that recording | Preserve the client’s love action and visual state |

The current track, seek position, playing or paused state, queue order and row scroll position must survive either insertion. Keep the client’s existing add-to-playlist action available through its secondary actions. [Existing song rows](../../../app/ui/library.js#L113-L165) · [Rust queue functions](../../../app/src/main.rs#L414-L425) · [Prototype actions](../player.js).

**Songs.** Open the whole active library regardless of the selected Orbits genre. Search title, artist and album before sorting or paging. Each result retains its recording identity. Page size is 100 in this study. Page 44 ends on 4,348 in the default fixture. Selecting a row starts there and continues through that page. Use the target icon to find it on the map. The two views share Loved status.

- Put search, sort and Show on the same line as the title. Use a sticky 35 px header, 51.4 px rows, 10 px grid gaps and a 54 px page footer. Default fields are number, title, artist, album, plays, year, time, locate and Loved. Missing optional facts use an em dash.
- **Show** switches genre, BPM/key, format/bitrate, plays, year and Loved. Keep the real client’s download-size field where available. Only order and visible columns belong in exported designs. Query text, records and scroll state are local.
- [The existing Songs page](../../../app/ui/library.js#L425-L470) calls `songs({order, from, have})`. Native orders are `title`, `artist`, `newest` and `plays`. Added last requires timestamps. Album and release year are prototype sorts. Before implementing them, provide a full-library ordering source. Sorting only the fetched page would give the wrong results. Use `song_keys` for available musical keys.
- At 880 px and below hide the album column. At 710 px and below stack artist and album beneath the title, put search on a separate line and use the compact player. At 455 px and below bring metadata under the title too. Keep scrolling inside the results.

[Table behaviour](../songs.js) · [Table sizing](../songs.css) · [Saved setting validation](../saved.js) · [Existing Show preferences](../../../app/ui/library.js#L167-L193)

## Playback and dials

| Now playing | Audio controls |
| --- | --- |
| ![Integrated timed lyrics](screens/now-playing.png) | ![Warm EQ example](screens/audio.png) |

Use the bottom cover to enter and leave Now playing. Keep the prior view and queue intact. The large sleeve is 477 px at the reference size, with the track title below. The 613.4 px right column contains timed words and the signal path. The large sleeve links to Albums where available. Keep lyrics inside Now playing. Seeking a line uses its start time. Manual scrolling suspends following until the listener presses Follow. Use real timed text, the device clock and `engine_jump` in the client. Preserve an honest empty state if no lyrics exist.

The volume control is 52.2 px in the player and 174 px in the rack. The five band dials are 92 px. The grip, socket and face stay fixed. Rotate only the needle about the centre, from −135° to +135°. The transparent native range handles keyboard and accessibility. Capture the pointer and integrate horizontal distance only. Full travel takes 240 CSS px, or 1,200 with Shift. Ignore vertical and secondary-pointer movement. Release on cancel, lost capture or blur. Double-click resets. Respect direct dragging without animation.

| Control | Limits | Step | Default |
| --- | --- | --- | --- |
| Master | −60 to 0 dB | .5 dB | 0 dB |
| 60, 250, 1k, 4k and 12k Hz | −12 to +12 dB | .5 dB | Flat |
| Tilt | 6° to 90° for Rings, −90° to 90° for Genres | 1° | Loose 24°, ordered 43°, Genres 29° in landscape |
| Heading and row height | 70–135% and 80–140% | 5% | Per study |

The example uses a simulated five-band curve. Preserve the engine’s real bit-perfect constraints. Let the engine confirm the mode and format before displaying them. [Dial math](../dials.js) · [Dial construction](../dials.css) · [Timed lines](../now-playing.js)

## Remaining desktop views

| Artists | Playlists |
| --- | --- |
| ![Artist profile](screens/artists.png) | ![December playlist](screens/playlist.png) |
| **History** | **Credits** |
| ![History](screens/history.png) | ![Credits](screens/credits.png) |

- **Artists** uses independent portrait, backdrop and wordmark assets. Default banner height is 454.5 px at the reference size. Keep the artist’s accent on its actions and lettering. The heart beside Play is **Loved**. Organise releases beneath the banner. Preserve custom lettering separately from the house face. [Profile logic](../posters.js) and [artwork credits](../artwork/README.md).
- **Playlists** uses one 270 px sleeve and an 83.23 px heading. Give Play, Play Next and Play Last separate icons. Group Rename, New cover, Cover off and Move to folder under Edit. Keep Delete separate. Show plays, audio facts and the filled or hollow heart at the right. Confirm actual recovery semantics before offering production undo.
- **History** uses one bar per play, with duration encoded by height. Let the listener choose a day, select a session, search and replay. A ranked release leads back to Albums. Replace the example week with real activity and dates. [Timeline and stats](../listening.js).
- **Credits** keeps the cover and a route back to the artist. Open a person to see their role and related work. Bind real people and recording IDs before enabling live connections.

[Browse and search](screens/menu.png) groups Listen, Library and Manage. The menu links to the study’s queue and the Wishlist, Soulseek, Inbox and Doctor examples. Management actions are illustrative. Keep the existing app’s sign-in, output settings, diagnostics and failure handling available. Separate designs remain for sign-in, settings, expanded search and queue states, network and playback errors, the mini player and Explore album rows.

## Reproduce and verify

Open [index.html](../index.html) directly. Run these optional checks in `atlas_desktop_client/design/playground`. The last two commands use Python Playwright with its WebKit browser installed. The playground itself needs neither.

```sh
node check.mjs
python3 handoff/verify.py
python3 handoff/capture.py /tmp/atlas-handoff
```

The capture script uses the live renderer and a fixed clock. It writes the screens and computed measurements to the specified directory. Both Python scripts accept `--entry PATH` for the portable HTML file. Keep private captures outside Git. The repository images use only the checkout’s supplied sleeves and credited picture.

1. At zoom 1 check the cross, full-screen perspective, visible decade ticks, dust and edge cropping. Check the 883-song and 4,348-song libraries independently. The Node checks also exercise 4,000 and 12,000 songs.
2. Compare two frames five seconds apart. Ordinary motion changes pixels. Reduced motion must produce identical frames. Reverse a transition halfway. Pick a track at left and confirm a short turn to the upper right.
3. Use Tab on an album title, then both queue actions. Verify queue head, tail, unchanged current song and clock. In Songs, jump to the final page, search, sort, toggle columns and locate a track in Genres.
4. Check the small dial and all six rack dials at the rim and centre. Vertical movement must have no effect. Open Now playing from the cover, seek a line and return.
5. Check a long title, duplicate names, a missing year, missing XYZ, no lyrics, a very narrow window and a device scale above 1. Keep functional controls reachable by keyboard and touch.

**Performance.** Headless WebKit on the review machine, 1440 × 900, scale 1. Each run discards 10 warmup frames and measures 90 synchronous advance-and-draw calls. The reference mean target is under 8 ms. These are renderer times, excluding display presentation. Native GPU, audio, thermal load and display scale require a device run.

| Checkout | Rings mean / p95 | Genres mean / p95 | Ordered mean / p95 |
| --- | ---: | ---: | ---: |
| Home · 883 | 3.33 / 5 ms | 1.52 / 3 ms | 3.31 / 6 ms |
| Desktop · 4,348 | 6.19 / 11 ms | 3.37 / 6 ms | 6.60 / 9 ms |

**Next implementation step.** Once Joey approves a screen, start from the existing [client page](../../../app/ui/library.js). Transfer the typography and shell using scoped tokens, wire the album actions to the existing queue, and preserve the Songs route. Verify server-side ordering and stable IDs before connecting the map. Validate the result on WKWebView and WebView2 with real data, native audio and OS reduced motion. Include the selected screen, before and after captures, checks and outstanding decisions in the next handoff.
