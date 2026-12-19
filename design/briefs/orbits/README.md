# Brief: Orbits must be the original

For Astra. Written Dec 19, 2026 by Claude Code, at Joey's request.

Joey: "Astra can't get the original concept of how you set it up right for the orbits/constellation."

## The task

Make the playground's Orbits screen (`design/playground/map.js`, both views) look and move like the drawing on
Atlas's home page. The original is the **source of truth**: copy its numbers, add the playground's extras on top.
This screen's look is settled, so this is a port.

You may lift the original's code as it is. It is Joey's own, and this repo's rule is "Copy front end code you reuse
into this repo."

## The original

- **Code:** `atlas/app/js/lab.js`, the function `Cosmos` (lines 23 to 539). Read all of it before changing `map.js`.
  Line numbers below are for that file at commit `45fdb3d`.
- **Running:** open `atlas/app/index.html` straight from disk in a browser. It needs no server and no network: it
  loads `js/sample.js`, a made-up library of 883 songs. Leave "reduce motion" off, or nothing moves. Watch it for
  ten seconds, then scroll slowly to the end. Scrolling drives the whole sequence.
- **Pictures** (1440 by 900, sample library):

| | What it shows |
|---|---|
| ![](1-letting-go.png) | 1. The wordmark has let go and the dots are gathering. Dust everywhere. |
| ![](2-constellation.png) | 2. The constellation. Songs where the sound map puts them, in genre colours. One song is followed. |
| ![](3-system.png) | 3. The system. The same dots on orbits by decade. It is bigger than the window. |
| ![](4-wishlist-orbit.png) | 4. The wishlist's dashed orbit outside the newest decade, with hollow squares. |
| ![](5-ordered.png) | 5. Ordered. Every year is its own orbit, with axes and a tick scale round the rim. |

## What `map.js` has right

Keep these. The ring rules already follow the original: one band per decade with the oldest in the middle, a wider
band for a busy decade, and songs placed round a band by their direction on the sound map's two widest axes.

Keep the playground's own additions too: the whole library drawn, zoom, pan, the palette choice, "Open ATLAS
library", song labels and picking.

## What to carry over

Each of these is in the original and missing from `map.js` at `b6ea02d`.

1. **The system is bigger than the window.** Its radius is `max(0.52 × width, 0.74 × height)` and its centre sits at
   58% of the width, 50% of the height (lines 151 to 155; a tall window has its own numbers there). So the disc leaves
   the window on the right and at the bottom, and you look across it from inside. The canvas is the backdrop of the whole screen and
   the words sit on top of it. `map.js` fits the whole disc inside a frame. Make the original's framing the view at
   zoom 1; zooming out may show the whole disc.
2. **Its tilt and depth.** `pSys` (lines 172 to 181): the squash is 0.4 while loose and 0.68 once ordered, the
   focal length is 2.6 radii, a near dot is drawn larger, and a far dot is dimmer.
3. **Dust.** 5,600 extra grey points on a wide window, 2,600 on a small one (lines 28, 52 to 61, 100). In the
   constellation the first 2,400 (1,300 small) draw two spiral arms and a halo. In the system every one of them sits
   on one of 84 fixed radii, which is what draws the thin dotted orbits between the songs. Grey `205,205,205`, size
   0.6 to 1.3, alpha 0.2 to 0.5. `map.js` says "No dust".
4. **Plays set size and brightness.** `heat = log1p(plays) / log1p(most plays)`, `q = heat ^ 1.6`, size
   `1.3 + 2.4 q`, alpha `0.66 + 0.34 q` (lines 41 to 51). Dots are drawn with `lighter` blending, so a crowd glows
   (line 348). `map.js` draws every song the same size and brightness.
5. **It moves untouched.** The constellation turns at 0.045 radians a second (line 219). In the system every dot
   travels its orbit at `0.012 × min(9, r ^ -1.5)` radians a second, so inner orbits run faster (lines 101, 173).
   A drag turns it and it coasts to a stop (`rotV *= 0.94`, lines 220, 459). With reduced motion it holds still.
6. **One body, two shapes.** Rings and Genres are the same dots. The original moves each dot from its place in the
   constellation to its orbit: the centre goes first (`delay`, line 62), each on a curved path (lines 321 to 327).
   Make the Rings / Genres switch run that move over time. Today it cuts between two pictures.
7. **The constellation's camera.** `pGal` (lines 166 to 171): height squashed to 0.8, tilt 0.5 radians, focal
   length 3.4 radii, far dots dimmer.
8. **An empty middle.** The innermost band starts at 16% of the radius (`R0`, line 82), with a small cross at the
   centre (line 286). `map.js` starts at 0 and puts the oldest song on the centre point.
9. **A year's place is the year.** Within a band a song's radius is its year within the decade, inside to outside:
   loose at first (`ar`), then exactly on its year's orbit (`ar2`, `yearR`, lines 89 to 99). `map.js` ranks the years
   that happen to be present.
10. **The drawn structure** (lines 255 to 302): the band edges; once ordered, ten faint year orbits in each band, two
    axes, and 72 ticks round the rim with every sixth longer; the decade names down the spoke nearest the viewer,
    right-aligned in capitals with a short tick; the wishlist as a dashed orbit at 1.2 radii with up to 40 hollow
    7-pixel squares.
11. **The followed song is held up and to the right.** The system turns so that song sits at about -0.97 radians
    (line 244). Picking another turns the system the short way round to bring it there (`setStar`, lines 508 to
    521). Bracket, leader and tag: lines 366 to 410. In `map.js` the bracket stays where the dot happens to be.
12. **Sites.** The seven most played songs are named on the map, each with a small ring and a leader (lines 104,
    412 to 429).
13. **Colours.** Ground `#0A0A0A`, ink `237,237,237`, a genre's colour from the library's own family list
    (`db.families`, line 39). Keep the playground's other palettes as choices; the Atlas one is the default.
14. **A few fixed stars.** 130 faint points that stay put and twinkle (lines 105, 246 to 253).

Drawing 10,000 points a frame stays fast because the original sorts the dots into buckets by colour and alpha and
fills each bucket in one go (lines 107 to 116, 305 to 357). Bring that along with the dust.

Left out on purpose: the wordmark opening (picture 1), the album rows, the issue marks and the listening calendar.
Those belong to Atlas's home page.

## Done when

All of these hold, each checked in the playground at 1440 by 900 with the sample library:

- Rings at zoom 1: the disc crosses the right and bottom edges of the screen area, as in picture 3.
- Thin dotted orbits of dust show between the songs, and the dots differ in size and brightness.
- The middle is empty with a cross, and the decade names run down the near spoke.
- Two pictures taken five seconds apart with nothing touched differ. With reduced motion on, they are the same.
- A picture taken half way through the Rings / Genres switch shows dots between their two places.
- Picking a song turns the system until that song sits up and to the right.
- `node check.mjs` passes, and the page makes no network request.
- One redraw of the sample library takes under 8 ms in headless WebKit. The Genres view took about 3.0 ms on the
  NAS before the dust.
- The pull request shows your Rings picture beside picture 3 and your Genres picture beside picture 2.

Send it as an update to pull request 2.
