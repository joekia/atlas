# onefile1: a build writes one file, not the 0.5 app's two thousand (Dec 9, 2026)

Atlas server 0.6.23 → 0.6.24. The app, Doctor and the Inbox are unchanged.

## What Joey asked

"what else do we need to do", then, to "Should I clear out the old 0.5 app's leftovers next?": "Yes, clean up".
The leftovers were two things: the 0.5 app's folders on the NAS (see v5gone1-NOTES.md) and the build still writing
the files that app read.

## What was found (read-only)

- A build wrote 2,050 files into `atlas/data/` (14 MB): one per album (309), per artist (271) and per person
  (1,460), plus `index.json`, `home.json`, `map.json`, `cloud.json`, `wishlist.json`, `stats.json`. `stats.json`
  (every listen) was written again every 30 minutes.
- The 0.6 app fetches only `api/…`. Nothing read the artist files, the person files, `cloud.json` or `stats.json`.
  `build_lib` read the rest back to make `GET api/lib`, and the artist page's "albums you have" read `index.json`.
- Work done only for those files: each artist's discography from MusicBrainz release groups (128 cached lookups),
  the 24 nearest sounds of every song, per-person credits by album, year and collaborator, the sound map's ghost
  points, a thumbnail for every missing song's cover, tempo, energy, key and features from AudioMuse.
- `/atlas/data/…` was still served as plain files.

## What changed (server/atlas.py, 3,869 → 3,360 lines)

- `lib_rows(albums, tracks, artists, people, wish, points)` turns the build's own tables into the rows the app
  loads; the build writes them to `atlas/lib.json` in one atomic step. `build_lib` reads that file and adds what
  changes between builds: the listens and each album's last play. `library_artists` reads it too.
- Gone: `write_stats` and its half-hourly rewrite, `discography`, `mb_release_groups`, `neighbours`, `ymd`,
  `write_json`, the `/data/` address, the data folder's lock and swap, and the fields nothing uses any more
  (`read_audiomuse` asks AudioMuse for moods and the sound fingerprint only; `read_wishlist` keeps name, picture and
  songs).
- `top_family`: an artist's colour is the family most of their songs are in, and a tie now goes to the lower family.
  It used to go to whichever song a Python set happened to give first, so three artists (Boyscott, Beck, Ghostface
  Killah on Dec 9) could change colour from one build to the next. This is the one visible change.
- The first start after installing finds no `lib.json` and builds straight away; until that build ends (seconds)
  the app says the library isn't ready. Going back to 0.6.23 is the same in reverse: it rebuilds `data/` if missing.

## Checks

- `tests/test_serve.py` (67): the library is made through `lib_rows` from made-up build tables: row order, each
  column, credits, people, missing songs, counts, the sound map's positions, the tie rule; old addresses 404.
- Old code against new code on the real library: two scratch copies of Atlas's folder, frozen copies of beets' and
  Navidrome's databases, no network, both builds at once. With Python's set order pinned, `GET api/lib` came out
  identical in every part (317 albums, 4,116 songs, 274 artists, 1,471 people, the listens). Unpinned, the only
  difference was the three tied artists above. The new build left `data/` untouched and wrote `lib.json`.
- That run had no AudioMuse (no network), so the sound map's positions were compared after installing instead.
- `python3 tests/run.py`, `tests/test_lab.py`, `bash tools/nas-check.sh`.

## Undo

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-onefile1.sh
```

## Checked after installing (Dec 9)

- Installed as Atlas 0.6.24; the first start found no `lib.json`, built in 14 s and wrote it (832 KB). No errors in
  the log.
- `GET api/lib` saved just before installing against the same call just after: albums (318), people (1,476), the
  counts, the missing songs and the number of listens identical. Four tied artists changed family (Boyscott, Beck,
  Lil Yachty, MF DOOM), as expected from `top_family`, and stayed the same across two more builds.
- Every song on the sound map (3,406) had a slightly different position. That is not this release: the positions
  served equal the old formula applied to the points the build saved, and two builds of the new code minutes apart
  differ by about as much (0.06 to 0.09 of the map's radius on average). The map is fitted again on every build,
  starting from the last one, and has always drifted a little each time. Left as it was; worth its own look.
- `/atlas/data/index.json`, `/atlas/data/home.json` and `/atlas/lib.json` answer 404; the app, `api/lib`,
  `api/listens` answer 200. The home page drew 4,128 of 4,128 songs and loaded the listens (headless screenshot).
- Not checked: the Explore page's 3D map in a real browser. The headless browser here has never been able to draw
  it (it was black on Dec 8 too); only its data was checked.
