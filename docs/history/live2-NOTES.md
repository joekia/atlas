# live2 (Dec 9): animated covers on the Lyrics page

Joey, after trying live1: "It follows, also intergrate live album covers."

"It follows" was his answer about Narjo: with the Lyrics page open and a song playing in Narjo, the page followed
it. While checking this release Narjo was playing: Doctor's `api/playing` showed it with `reported: true` and the
page said "Following Narjo, word by word." So both players send reportPlayback.

## What was looked at first (read-only)

- 59 albums have an animated `cover.webp` (made by `scripts/animated_cover.py` at import), all 59 really animated.
  Sizes: 1.5 MB the smallest, 15 MB the middle one, 76 MB the largest, 868 MB together.
- Atlas never showed them: its covers are 720 px stills cut from the album's still cover (`find_cover`, `thumb`).

## What it does

- Server 0.6.21. The build notes which albums have an animated cover (`live_cover`: the folder's `cover.webp` whose
  WebP header has the animation flag set). The album's row in `GET api/lib` gets a column 17 (1 or 0), its
  `data/album/<key>.json` a `live` field, and `atlas/live.json` lists {album key: path}. That list sits beside
  `data/`, not in it, because `data/` is served and the list holds file paths.
- `GET live/<album key>.webp` sends that album's animated cover. It is read from the music folder as it is asked
  for and passed on in pieces (a 76 MB file is never held in memory), with an ETag so a second look costs a 304.
  It sends nothing but a file that is in the list, is named `cover.webp` and is under the music folder.
- App 0.6.42. On the Lyrics page the still cover shows at once; when the album has an animated cover it is fetched
  behind it and takes its place once it has all arrived. Songs from the same album leave it running; a song from
  another album drops a download still under way.
- Not asked for: with reduced motion, when the browser says to save data, on a phone (the cover there is 64 px, not
  worth 15 MB), or in the sample copy.

## Where

`server/atlas.py` (`LIVE_FILE`, `live_cover`, `live_covers`, `Handler.live`, the covers step of the build,
`build_lib`), `app/js/real.js` (column 17), `app/js/lyrics.js` (`paintCover`), `tests/test_serve.py` (10 checks),
`tests/test_lab.py` (3 checks).

## Checked after the install (Dec 9)

- A rebuild (17.6 s) marked 56 albums; `api/lib` rows are 18 long and the marked keys equal live.json's.
  The other 3 of the 59 files are not albums: two sit in Doctor's trash, one is a leftover folder with no songs
  (`twenty one pilots/(2015) Blurryface`; the album itself is in `(2015) Blurryface [7567-86692-2]`).
- `GET live/<key>.webp` for the smallest (1.5 MB), the middle (15 MB) and the largest (75.6 MB): the same bytes as
  the file, then a 304 with the ETag. An unknown album, `..` in the name, `data/live.json` and `live.json`: 404.
- The page, headless, while Narjo played: at 1440 px the cover's source became `live/a23.webp`; at 390 px it stayed
  the still `covers/a23-720.webp` and nothing was asked of `live/`.

## Not done, not checked

- Only the Lyrics page shows them. The album page and the grids keep the still cover: loading 15 MB for every album
  opened is a different trade, and it's Joey's call.
- The animation doesn't stop when the player pauses (a WebP in an `<img>` can't be paused).
- Seen in the headless browser only, as still frames.
- A rollback leaves `atlas/live.json` behind; nothing reads it then.

## Undo

`sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-live2.sh`
