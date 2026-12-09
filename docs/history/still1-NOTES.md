# still1: the sound map holds still between builds (Dec 9, 2026)

Atlas server 0.6.24 → 0.6.25. The app, Doctor and the Inbox are unchanged.

## What Joey asked

After onefile1 I reported that the sound map shifts a little on every build and asked whether to make it hold
still. Joey: "Stay still."

## What was found (read-only)

- Every build ran the layout (UMAP) again, started from the last build's `layout.json`. Starting from the last
  layout keeps the shape, but the layout still works on it each time, so every song moved on every build with
  nothing changed. On a frozen copy of the library, one build of 0.6.24 moved all 3,406 placed songs, 0.22 on
  average and 0.45 at most, on a map whose radius is 0.85.
- `lib_rows` then centred and scaled the layout again, so adding one song shifted all the others a hair too.
- beets' `items.id` is `INTEGER PRIMARY KEY` without `AUTOINCREMENT`: remove the newest songs, import others, and
  the new ones get the old ones' numbers. A song's key (`t<id>`) can therefore be another song later.

## What changed (server/atlas.py)

- `sound_map(last, tracks, ids, vecs)`: the map after a build. A song still in the library keeps the place the last
  build gave it (read from `lib.json`'s song rows), also on a night AudioMuse can't be reached. Its place is tied to
  the fingerprint it was made from, kept as a crc32 under `prints` in `lib.json` (not sent to the app): when a key's
  fingerprint is another one, the song is placed again.
- `sound_layout(ids, vecs, placed)`: a song with a place keeps it. A new one goes to the middle of the five placed
  songs that sound most like it, with a small nudge so two that share neighbours don't sit on each other. With
  fewer than five placed songs to compare with, the new ones wait for a later build. Only when the new songs
  outnumber the placed ones (a new library, AudioMuse's first runs through it) is the whole map laid out, and
  that layout is centred and scaled there, once.
- `lib_rows` sends the places as they are. `layout.json` is no longer read or written; a build removes the one
  0.6.24 left. `import math` went with the centring.
- A build that places nothing new doesn't load numpy or UMAP.

## Checked before installing

On a frozen copy of the library (beets' and Navidrome's databases, Atlas's folder, AudioMuse's 3,598 fingerprints),
in throwaway containers with no network:

| Case | Result |
|---|---|
| Nothing changed, new code | 4,128 of 4,128 songs in the same place; build 1.3 s (0.6.24: 29.8 s in the same container) |
| Old code against new, same data | albums, artists, people, counts, missing songs and the songs' rows (place aside) identical |
| A second build | nothing moved |
| 40 songs made new (28 scattered, one album of 12) | the other 4,088 didn't move; the 40 landed a median 0.04 (largest 0.08) from where the full layout had them |
| 3 keys given another fingerprint | those 3 placed again, 4,125 didn't move |
| AudioMuse unreachable, then back | nothing moved either time; the fingerprints were kept |
| No `lib.json` (a fresh map) | 3,406 placed, centred, 95 in 100 within 0.85; the build after it moved nothing |

Tests: `tests/test_serve.py` 75 passed in the Atlas image (8 new: the map), 66 without numpy; `tests/run.py`,
`test_lab.py` (93), `test_lyrics.py` (31), `tools/nas-check.sh` (0 FAIL).

## Good to know

- A fresh map on purpose: delete `atlas/lib.json` and rebuild (the app has no library for the seconds that takes).
- Rolling back to 0.6.24 lays the map out afresh once, because its `layout.json` is gone.
- New songs are placed from their neighbours and never by a full layout, so a map that grows a lot from a small
  start is less finely arranged than one laid out whole. That is the price of holding still.

## Checked after installing (Dec 9)

- Installed with the release path (`Done: still1`); Atlas answers as 0.6.25, Doctor 2.19.2.
- Two rebuilds on the NAS, compared with `GET api/lib` taken just before installing: 4,128 of 4,128 songs in the
  same place both times (3,406 of them on the map). The only columns that differ are play counts and last played,
  from listening in between. `lib.json` holds 3,406 fingerprints; `layout.json` is gone.
- The builds took 6.2 s and 3.4 s (8 to 14 s before). Nothing in Atlas's log but the two "build done" lines.
- Not checked: the Explore page's 3D map in a real browser (the headless rig can't draw it). The places the app
  gets are the same numbers as before.
