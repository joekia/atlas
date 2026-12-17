# lean1: the cleanup pass (Dec 8, 2026)

Joey, after the wishlist changes (wish1): "do a full pass of the codebase. If you see bloat or over-complexity,
simplify! The goal is less bloat in this codebase for lightweightness. I know we keep stapling things on."

App 0.6.36. The server and Doctor are untouched.

## What went

| Gone | Why it was safe |
|---|---|
| The home page before this one (`app/js/home.js`, the address `#home-old`, the "previous home" link in the footer) | Nothing linked to it but that footer link. What it shared with other pages moved: the quick add, a wanted item's cover and the flying cover to `app/js/wish.js`; the calendar, its tips and the year's four facts to `app/js/stats.js`. Git keeps the old page (commit 68e0b19 and before). |
| The five old page colours (midnight, small hours, blue hour, sunrise, morning), the night-to-morning bar in the menu and above page titles, `A.hour()`, `HOURS` | Since wish1 every page wore one of two greys over them. A page's `theme` is now `'void'` or `'paper'` and the stylesheet has those two colour sets only. |
| The skin switch's plumbing (`data-skin` on `<html>`, the `:is([data-skin='mono'], [data-page='lab'])` prefix on about 330 lines of CSS) | The prefix became `:root`, which weighs the same, so every rule wins and loses exactly as before. |
| CSS for things that no longer exist: the old home's sky, wishlist shelf, drifting issues, people, dawn; the old Connections tree nodes (`.tn…`, `.tree__canvas…`); `.hour`, `.foot`, `.mega`, `.disp`, `.pf`, `.stile` | No script or page writes those classes. A dead class inside a `:not()` list only shortened the list, and only when the list's weight stayed the same. |
| ScrollTrigger (44 KB, loaded on every page) | It was down to one job: cards and rows rising in as they scroll into view on Library and People. `A.reveal` in `core.js` does that with an IntersectionObserver in 12 lines. |
| The moon in `app/js/sky.js` (the stars gathering into a dotted moon, its halo, the orbiting satellite) | Only the old home used it. `A.Sky` is Explore's sky now, 80 lines shorter. |
| `A.lenis()`, `A.current()`, `A.refresh()`, the `#lab-a/b/c` route | Nothing called them. The three draft addresses still open the home page, like any address nobody knows. |
| The `.ttf` copy of Agency FB on the NAS (50 KB) | Every browser that can run Atlas reads the `.woff2`. The `.ttf` stays in the repo for the claude.ai prototype build. |

One thing looks slightly different on purpose: in the menu, the tiles of black pages are one near-black now
(`#121212`). Before, Wishlist, People, Connections and Playlists were a shade lighter (`#1B1B1B`), a leftover of the
five colours.

## Numbers

| | Before (wish1) | After (lean1) |
|---|---|---|
| Scripts and styles the browser loads | 765 KB | 658 KB |
| The app on the NAS | 1,105 KB | 948 KB |
| Atlas's own JavaScript | 6,092 lines | 5,622 lines |
| The stylesheet | 149 KB, 1,434 lines | 121 KB, 1,226 lines |

## How it was checked

- `python3 tests/run.py` (all pass; `tests/test_lab.py` now holds "two page colours, no skin, no old home").
- Every page of the sample library, before and after, at 1440 and 390 wide: the computed style of every element
  compared (all properties, plus `::before` and `::after`). Identical on Explore, Library, an album, People, a
  person, Connections, Wishlist, Doctor, Stats, Inbox, Playlists and a playlist. The home page differs by the footer
  link only; the menu by the tile shade above. Not covered by that check: hover and focus looks.
- Explore's sky: the canvas draws about as many lit and coloured pixels as before (9,296 lit against 9,350; the
  background stars sit elsewhere), and redraws after a zoom, a drag,
  an arrow key and a layer change with no error. The headless browser can't photograph that canvas (before or
  after), so nobody has looked at it with eyes yet.
- Library and People with motion on: cards and rows are all there after the reveal.

## What is still stapled on (not touched; each needs a yes)

1. **The 0.5 app.** `server/atlas.py` still serves the Atlas before 0.6 at `/atlas/v5/` (`atlas/app` and
   `atlas/app.prev` on the NAS). For it the server keeps `/api/ego`, `/api/path`, `/api/preview`, and builds
   `graph.json` every night. And the 0.6 app's library (`build_lib`) is assembled from the files the nightly build
   writes for 0.5 (`home.json`, `index.json`, `map.json`, `album/*.json`, `wishlist.json`), so the build has two
   stages where one would do. Cutting the page and its three endpoints is small. Folding the two stages into one is
   a real piece of work on a 3,800-line file and wants its own release with the fake-NAS tests.
2. **The prototype mode** (`app/js/sample.js`, about 60 `A.live` branches, `tools/build.py artifact`). It never
   reaches the NAS, and it is what the tests' screenshots and the claude.ai prototype run on. Worth keeping unless
   the prototype is retired.
3. **The design layer in the stylesheet** (the last 7 KB) is still written as `:root …` overrides of older rules.
   Folding each into the rule it overrides would save a few KB and is fiddly; left alone.
4. `server/atlas.py` (3,800 lines) and `doctor/library_doctor.py` (3,500 lines) have no unused functions that a
   scan can find. They are long because they do a lot, not because of leftovers; splitting them into modules is a
   change to how releases ship one file each.

## Undo

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-lean1.sh
```

That puts wish1's app back. Nothing in the data changes either way.
