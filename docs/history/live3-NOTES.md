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

## Not done, not checked

- The album page on a phone asks for the album's own file (its cover there is up to 360 px wide): 15 MB on
  average, and 76 MB for the largest one.
- A page that repaints (Doctor's state changing on the album page, typing in search) draws its covers again, so an
  animated cover starts over from its first frame.
- The 3D pages (the map, the sky) draw no covers, so nothing moves there.
- A rollback leaves `atlas/live/` (the small copies) and `atlas/live.json` behind; nothing reads them then.

## Undo

`sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-live3.sh`
