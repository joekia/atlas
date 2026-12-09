# live3 (Dec 9): animated covers wherever a cover is shown

Joey, after live2 put them on the Lyrics page: "Album page too", then "And whenever the cover is shown."

## What was measured first (read-only, in Atlas's container)

- Pillow 13 there reads and writes animated WebP. The 56 covers are 360 to 2048 px, 57 to 720 frames, 2.4 to 30 s.
- A small copy at 400 px, every other frame, quality 60: 1.0 to 1.5 MB for a 15 to 18 MB cover, made in 4 to 5 s.
  (320 px: 0.5 to 1 MB; 480 px: 1.5 to 1.8 MB.) Peak memory while making three sizes of three covers: 249 MB.
- The grids draw covers up to 216 px wide, so 400 px is close to sharp on a 2x screen.

## What it does

- Server 0.6.22. `live_small` makes the small copy; `make_live_small` runs in the background when Atlas starts and
  after each build, one album at a time: it makes the copies that are missing or older than their cover (a copy
  carries its cover's mtime) and removes those whose album no longer has one. They live in `atlas/live/`.
  `GET live/<key>.webp?s=1` sends the small copy, or 404 while it isn't made; it never sends the big file instead.
- App 0.6.43. `A.coverImg` (and so `A.art`) marks the cover of an album that has an animated one with `data-live`.
  `liveWatch` in `core.js` watches the page for such covers and, for each one on screen, fetches the animated file
  behind the still cover and swaps when it has all arrived; off screen the cover goes back to the still one, and a
  download still under way is dropped. The album's own file is used only for the big cover on the album page and
  the Lyrics page (200 px wide or more); everywhere else it is the small copy.
- The five covers the pages draw by hand (the playlist builder's rows, the two in the Lab drafts, the two in the
  wishlist's search) are marked with `A.liveAttr`.
- The Lyrics page lost its own loading code: it paints the cover when the album changes and `core.js` does the rest.
  So on a phone the small cover there now moves too (the small copy).
- Not with reduced motion, not when the browser asks to save data, not in the sample copy.

## Where

`server/atlas.py` (`LIVE_DIR`, `live_small`, `make_live_small`, `Handler.live`), `app/js/core.js` (`A.liveAttr`,
`liveWatch`), `app/js/lyrics.js`, `app/js/pages.js`, `app/js/lab.js`, `app/js/wish.js`, `tests/live_cover.js`
(17 checks, run by `tools/nas-check.sh`), `tests/test_serve.py` (9 more checks; the one that makes a real small
copy needs Pillow, which is in Atlas's volume, not its image), `tests/test_lab.py`.

## live4, the same day: a cap on the small copies

live3's copies were made in 282 s, but grainy covers compress badly: 22 of the 56 came out over 2 MB and the largest
at 11.4 MB (300 frames at 39 KB each), too much for a grid. Server 0.6.23: `live_small` now tries a list of recipes
(`LIVE_SMALL`: 400 px q60, 400 q45, 320 q45, 320 q40 with every other frame, 256 q35, 256 q30 with every third)
and stops at the first that is under 2 MB (`LIVE_SMALL_MAX`). The seven heaviest came out at 1.2 to 1.7 MB; the
worst one ends at 256 px. The copies' names now carry a recipe version (`<key>.v2.webp`), so live3's were made
again and removed.

## Checked after live4 was installed (Dec 9)

- Atlas remade the 56 small copies in 359 s: 0.2 to 1.99 MB, 1.37 MB the middle one, 71 MB together, none over
  2 MB, and live3's files were gone from `atlas/live/`.
- The pages, headless, against the installed Atlas: the library at 1440 px had 30 marked covers, the 5 on screen all
  on the small copy (drawn 234 px wide) and none of the off-screen ones; at 390 px, the 2 on screen. The album page
  used the album's own file for its big cover (440 px wide on a desktop, 360 px on a phone). The Lyrics page on a
  phone used the small copy for its 64 px cover.

## Not done, not checked

- The album page on a phone asks for the album's own file (its cover there is up to 360 px wide): 15 MB on
  average, and 76 MB for the largest one.
- A page that repaints (Doctor's state changing on the album page, typing in search) draws its covers again, so an
  animated cover starts over from its first frame.
- The 3D pages (the map, the sky) draw no covers, so nothing moves there.
- A rollback leaves `atlas/live/` (the small copies) and `atlas/live.json` behind; nothing reads them then.

## Undo

`sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-live3.sh`
