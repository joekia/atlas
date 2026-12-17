# home1: the System home is the home page (Dec 7, 2026)

After lab3 and lab4 Joey was asked "Do you want the System home swapped in as the real home page now, or changes
first?" and said: "Yes, swap it in". So the page that was a draft at `#lab` is now Home for everyone. The grey
draft of the other pages is not part of that yes: it stays a switch.

## What changed (app 0.6.30)

- Addresses (`app/js/core.js`). One route, `[/^(?:home|lab(?:-[abc])?)?$/, 'lab']`: the plain address, `#home`,
  `#lab` and the three-draft links all open the new home, and so does an address nobody knows. The page is still
  called `lab` inside the app (`A.pages.lab`, `html[data-page='lab']`, the `.lab__*` styles); renaming it would
  touch a thousand lines for nothing he can see. The rule that made Home the new home only with the skin on is gone.
- The home before it (`app/js/home.js`, with `sky.js`'s planet) is page `home` at `#home-old`, titled "The previous
  home". The new home's footer links to it ("The previous home"), and its own footer links back ("The new home").
  Home in the menu is lit on the new home only.
- The wordmark's small line said "Draft / The new home"; it now says "/ Home", the same way the grey draft names
  every other page. The tab title is plain "Atlas". With the sample library it says "Sample library / Home".
- The loading splash (`app/index.html`). It was the old home's blue-black sky with the spaced wordmark and "Every
  dot is a song. Drag to turn them." It is now the new home's ground (`data-time="void"`, theme colour `#0A0A0A`)
  with the wordmark where the page will put it and the loading line in the small type beneath, so nothing jumps
  when the page arrives. The hooks are the same: `.boot`, `.sky__proto` (the line `tools/build.py` turns into
  "Loading your library…" with `.boot__msg`). Inner pages still get their own heading and colours.
- `core.js` does not fade the first page in over the splash when it is the new home (`fromBoot` used to ask for
  page `home`). The previous home, opened directly, fades in like any page without its own splash.
- `real.js` asks for the listening history straight away when the first address is `#lab` too (it did for the
  plain address and `#home` already).
- The switch bottom right. On Home it used to say "New design On/Off", which now reads as if it could turn the
  home back. There it says "Other tabs, new design On/Off", does not draw the home again (nothing on it changes),
  and a toast says what it did. On every other page it says "New design On/Off" as before.
- The new home's "No songs yet" state linked back to `#home`, which is now itself: it offers Doctor instead.

## How it was looked at

Sample library and the real one (through the read-only pass-through, removed afterwards), 1440 by 900 and 390 by
844: the plain address with the skin off and on, `#home-old`, Library with the skin off, the menu open on Home, the
splash for Home and for Library (the page with its scripts taken out), the footer's links read from the page.

## Not checked

- On a real phone, and the real first load on the NAS over a slow line (how long the splash stands before the
  constellation starts).
- The previous home in headless Chrome shows a black sky (the canvas is wiped at capture, as before), so its planet
  was not seen in a picture after the move; its code was not touched apart from the title and one footer link.

## Left for later (his call)

- Dropping the previous home: `home.js`'s sections (keep `A.historyTiles`, `A.quickAdd` and whatever else the new
  home and other pages use from it), `sky.js`'s home mode and planet, the `.sky__*` home styles, the `#home-old`
  route. Wait until he has lived with the new one.
- The link preview (`tools/build.py`: `img/og.png`, "the library as a planet of songs on a night sky") still shows
  the previous home.
- The other pages: as in lab3-NOTES.md.

## follow1, the same day: picking another song is a move (app 0.6.31)

Joey: "animate the change in pos when you click different songs, currently it jumps and is jarring". Two things
cut: the system holds the followed song up and to the right, so a click snapped the whole system round to the new
one; and the bracket and the tag jumped from the old dot to the new.

Now (`Cosmos` in `app/js/lab.js`, `setStar` and the bracket part of `draw`):

- The system keeps the angle it is at and turns the short way round to the new song, eased in and out, 0.7s for a
  small turn up to 1.4s for half a turn (`swing0`, `swapDur`). A click in the middle of a turn carries on from there.
- Where the map turns (the song is in the system), the bracket closes on the song where it was clicked and rides
  it round; the old bracket fades where it was. A bracket flying out to the dot and back with it was tried first:
  too much going on.
- Where the map stays (the constellation), the one bracket glides from the old song to the new in 0.55s.
- The tag fades out with the old words, changes them while it cannot be seen, and fades back in beside the new
  song, on the side it will end on, so it does not change sides on the way. Its leader fades with it.
- The old song's bigger, brighter dot hands over gradually, and its site label comes back gradually.
- With reduced motion it is the plain cut it was.

Checked in headless Chrome with motion on, clicking a real dot and writing down the tag's place and opacity every
16ms (constellation, system, phone size): no step at the click, the words change at opacity 0. One trap worth
knowing: `requestAnimationFrame` does not tick under `--virtual-time-budget`, so the test drives the clock itself
(`setTimeout` 16ms, then `gsap.ticker.tick()`). Not checked with a real pointer or on a real phone.

## dock1, Dec 8: the album's dots sit on their rows (app 0.6.32)

Joey sent a picture of the album chapter: every song's dot was a little below the socket at the start of its row.
The rows slide up 22px as the album opens (`paint`: `.lab__albody` gets `translateY((1 - alb) * 22px)`), and the
places the dots fly to were measured with `getBoundingClientRect` while that slide was still to come, so every dot
landed 22px low. It has been wrong since lab3. The pictures taken then did not show it: headless Chrome resizes the
window as it takes the picture, the canvas's resize handler measured again, by then with the album open.

- `atRest(el, fn)` in `app/js/lab.js` measures with the element's own slide taken off. The album's rows, the
  cover and the count's box (which was up to 50px out, for the labels the canvas keeps clear of it) all use it.
- The rows are measured again each time the album starts to open, in case a font or a cover came in since.
- Checked without that resize: motion on, scrolled to the open album, then the canvas's own pixels read at the
  middle of each socket (`dock_test.js` in the session's scratchpad, the same clock trick as follow1). Before:
  dots 20 to 23px below. After: within 2px, at 1440 by 900, 1024 by 768 and 390 by 844.

A lesson for the next look at this page: a picture taken by headless Chrome is taken after a resize, so anything
measured once and kept has to be checked some other way.

## term1, Dec 8: the log is scaled to a phone (app 0.6.33)

Joey sent a picture from his phone (393 wide, 654 of page showing): the log kept the desktop's 12px type and ran
the full width, so lines were cut ("Electric Light Orche…") and its last three lines ran through the dotted
wordmark as it formed. He asked whether detecting a phone would scale it. It is scaled by the screen, not by
detecting the device.

- On the narrow layout (`@media (max-width: 900px), (orientation: portrait)`) the log's type is
  `clamp(.5625rem, 2.4vw, .75rem)` and the service column is 9ch, so about sixty characters fit across at any
  phone width. 500px and wider is 12px again; the desktop is untouched.
- Upright, the log ends 18px above where the wordmark's letters begin. `Cosmos.wordTop()` gives that place
  (`setWord` measures the top of the letters), `measure()` hands it to the CSS as `--lab-word` on `.lab__term`,
  and the CSS falls back to `47svh - 12vw` until then. Never shorter than 88px.
- A phone held sideways is as it was: the screen is too short for the log to clear the wordmark there.
- Checked with the opening held at the wordmark (`intro_run.sh` in the session's scratchpad finds the opening's
  tween, pauses it at 0.4 and reads the log's box and the canvas's pixels). At 393 by 654, before: log 120 to
  316, wordmark from 251, four lines cut. After: log 120 to 233, none cut. Also 360 by 640, 320 by 568, 430 by
  932, 768 by 1024; 1440 by 900 unchanged.

Headless Chrome will not make a window narrower than 500px, so the "390 by 844" checks before this one were
really 500 wide. A true phone width needs the page in a frame of that size (`shot.html?fw=393&fh=654`). dock1's
dots were checked again that way: within 2px at 393 by 654.

Seen then, fixed in tag1 below: on a short phone the followed song's tag can sit on top of "Every dot is a song"
when that song is low in the constellation.

## tag1, Dec 8: the followed song's tag stays off the headline (app 0.6.34)

Joey: "fix it". The tag only knew about the screen's edges, so when the followed song was under the headline
(or the count) its title, artist and plays were printed over those words. Any screen could do it; a short phone
did it most, because the constellation fills the screen there.

- The page tells the canvas which words are showing (`tagRoom`: the headline's box while it is up, then the
  count's) and the tag's size. If the tag would touch that box, 12px clear, it goes above it or below it,
  whichever is nearer and still on the screen. The leader is drawn from the bracket to wherever the tag went.
- It slides there (about a quarter of a second); with motion off, or while the tag is unseen, it is simply there.
- The bracket stays on the song, so it can still sit on the headline. Only the tag moves.
- Going down, the tag stops short of the design switch in the corner (`tagFloor`), so in practice it goes up.
- The canvas asks the page for the boxes each frame (`heroOn`, `countOn`) instead of being handed one: a box
  handed over once was out of date after a resize until the next scroll. That was true of the count's box
  before this too.
- Checked with the opening finished and motion on (`tag_run.sh` in the session's scratchpad turns the map by
  dragging and reads the tag's box against the words). 393 by 654, 14 turns: before, on the headline 3 times,
  worst 41px. After: none in 60 turns at that size, none at 360 by 640, 430 by 932 and 1440 by 900.
  The count chapter was already clear at both sizes.
