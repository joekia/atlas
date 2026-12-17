# hovers1, jury1 and jury2: fixes from the Dec 7 jury review (Dec 7, 2026)

## What Joey asked

After `/jury` on the live build (critic 6.9, jury estimate about 8.0; scorecard in `.jury/music.tail37e969.ts.net/`,
git-ignored): "fix the hovers", then "and the other issues".

## hovers1 (app 0.6.18)

One hover style in `app/css/atlas.css` (the "hover (fine pointers only)" block):

- **Buttons:** anything you can press rises 1px, and buttons swap ink and ground. A dark button turns into an outline instead of fading to the grey that read as disabled. Outlined buttons fill.
- **Toggles** (chips, segments, Doctor tabs): the edge turns ink, and the one already chosen gets a thin ring.
- **Text links** (`.link`) draw their underline in from the left, like `.ulink`.
- **Disabled buttons** don't react.

## jury1 (app 0.6.19, server 0.6.12)

| Review item | What changed | Where |
|---|---|---|
| 1. Phone deep links showed the home splash for ~4 s | Two parts. **Load:** `GET /api/lib` dropped the listening history (92% of its 1.8 MB gzipped). The history now comes from `GET /api/listens` with timestamps stored as gaps, and only Home and Stats wait for it (`needs: 'listens'`). Albums carry a last-played column. Both endpoints send ETag/304 and the app asks with `cache: 'no-cache'`. Static text files are gzipped, and scripts preload alongside the data. **Display:** an inline script in index.html draws the routed page's colours, heading and placeholders before anything loads. | server `api_lib`, `listens_packed`, `last_played`, `Handler.file`; `real.js`; `core.js` `go()`; `index.html` |
| 2. Hovers | hovers1 | atlas.css |
| 3. Raw JSON 404 | `app/404.html` ("No song at this spot"), served by `Handler.missing` with status 404 for page-like addresses. Files and the API keep JSON 404s. | server, app/404.html, build.py |
| 4. No nav on the home hero | Menu and Search show from the first frame. The wordmark moves beside Menu. | core.js `mount`, home.js, atlas.css |
| 5. Corner circles over content on phones | Below 600px they step aside while you scroll down and return on scroll up (`html.corner-away`) | core.js, atlas.css |
| 6. Accessibility | **Wishlist:** "Got lately" fades only the cover, and the add field has a name. **Album "Lyrics" trap:** not a trap. The review script names a stop by its visible text, so three "Lyrics" buttons in a row looked stuck, and each already has its own name. **Playlists under reduced motion:** still frames at 1.5 s and 4 s after the change. | pages.js, atlas.css |
| 7. Flat transition frame; Back loses place | The day/night wipe carries the page's name and dissolves into the page. Back/Forward restore scroll from `history.state.y`. Two pitfalls: `scrollRestoration` is per history entry, and lenis needs `resize()` before restoring. | core.js `go()`, `landScroll` |
| 8. Link previews | og:/twitter: tags, `img/og.png` (the planet frame) and a canonical link, NAS build only | build.py |
| 9. Display face 0 reads as a box | Small counts in chips and Doctor tabs use Plex with tabular figures | atlas.css |
| 10. Page palettes, no visible rule | Not changed: a design call for Joey | |
| 11. Stats card half empty | The hour chart fills its card | atlas.css |
| 12. "Show 73 more of 73" | "Show the last 73", or "Show 120 more · 300 left" | pages.js `paged` |
| 13. Two h1s on Doctor | "albums need a fix" is an h2 | doctor.js |

Checked before installing: a Playwright pass served dist-nas in place of the installed app and split the live library
the way the new server does (scratchpad `verify*.mjs`). `tests/test_serve.py` (18 checks) covers the server side, and
`tools/nas-check.sh` now runs it and `test_playlists.py` in Python 3.12.

Live after installing: `/api/lib` 196 KB gzipped (was 1.82 MB), `/api/listens` 1.35 MB, and every endpoint answers
304 to its ETag. atlas.css goes out at 20 KB instead of 102 KB.

Undo: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-jury1.sh` (then `rollback-hovers1.sh` for the hovers).

## jury2 (app 0.6.20)

Re-running the review's capture script after jury1 showed a new problem. Inner pages drew sooner, but on the throttled
phone their covers finished later, because the 1.3 MB of listens downloaded at the same time. Now only a link to Home
or Stats asks for the listens straight away. Any other page asks once the covers on screen are in (or after 8 s), and
`window.ATLAS_LISTENS` is a getter, so Home or Stats ask for them on first use.

Phone timings from the review's script (4x CPU, slow 4G, cold cache, so no 304s), in ms:

| Page | Dec 7: load / settled | jury2: load / LCP (element) / settled |
|---|---|---|
| Library | 2236 / 4189 | 1514 / 4656 (cover) / 5451 |
| Album | 2251 / 4205 | 1550 / 3928 (cover) / 4064 |
| Doctor | 2235 / 4197 | 1501 / 3016 (text) / 3427 |
| Stats | 2221 / 4181 | 1522 / 960 (h1) / 3428 |
| Playlists | 2243 / 4197 | 1544 / 972 (h1) / 6473 (126 cards of covers) |
| Wishlist | 2294 / 4256 | 1564 / 3484 (text) / 4421 |

Dec 7's "settled" was the moment the home splash stopped changing. At that point the phone still showed "Loading your
library…" (`.jury/…/phone-before-after.png`). Dec 7's LCP (1.8 s) was that loading text, not the page.

On every page measured: serious axe issues 0 (Wishlist had 1 rule with 62 nodes), colour-only hovers 0 (2 to 4 per
page), unreacting hovers 0, 404 page has a title and lang. The album "stuck" flag stays: three "Lyrics" buttons in a row,
which the script compares by visible text.

## dawn1 (app 0.6.21): night-to-dawn colours, Connections zoom-out reload

**Jury #10, page colours.** The five themes are now five points on the sky Home scrolls through, in order:
midnight (Home, Explore), small hours (Playlists, Wishlist), blue hour (People, Connections), sunrise (Library,
albums, Inbox), morning (Doctor, Stats). One gradient, `--dawn-stops` in atlas.css, draws Home's dawn, the menu's
bar and the small sky bar above each inner page's title (`A.hour()`, which reads the page's theme). The menu runs
in the same order, and the page transition names the hour and rises (towards morning) or falls (towards night).
Connections left the white gallery theme, so its canvas lines now take the page's `--ink` and `--accent`.
Theme names changed: night → midnight, paper → sunrise, sky and clinic → morning, gallery → blue, plus small.

**Connections "Everyone" map reloading when zoomed out (reported on the phone).** Each node was scaled as a whole
and its labels scaled back up inside it (up to 17.6x) to stay readable. A node is its own composited layer, so its
layer had to cover the blown-up labels. Measured with Playwright's WebKit at 390 × 844, 3x:

| Zoomed out | browser memory |
|---|---|
| before (0.6.20) | +5.1 GB (Chromium: +60 MB) |
| after (0.6.21) | +215 MB |

iPhone Safari kills a tab long before 5 GB and reloads it, which is the "restart". Now a node stops shrinking at
0.88 and only the face inside it keeps shrinking, with the labels moved up under it. Zoomed in, nothing changes.
Only the face and a shown name take taps, because the node box no longer shrinks. Safari's trackpad pinch
(gesture events) now zooms the map instead of the page; a ctrl+wheel during it is not counted twice.
Not reproduced on a real iPhone: the evidence is the WebKit memory curve above.

Undo: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-dawn1.sh`
