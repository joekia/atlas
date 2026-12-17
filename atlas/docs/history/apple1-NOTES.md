# apple1: the Apple Music export, and Atlas's Playlists page (Dec 6, 2026)

## What Joey asked (Dec 6)

"Alright, I uploaded to /code my download from Apple Music. I want you to do the following.
* From your Apple Music export, what should come over to the NAS? (A dry run shows the matches first; nothing changes
  until you approve.)Playlists → Navidrome playlists, Loves → Navidrome favorites (Recommended), Missing loves →
  wishlist, Make a seperate tab in Atlas for showing all apple playlists and add"mass wishlist" songs that are in the
  playlist so i can do easy re-discovery
* If your Apple Music playlists come over to Navidrome, which ones?import all and see what i want in the seperate tab
Also, show me the 7 covers I want to see them."

The export is `/mnt/Main/documents/code/Apple Music Import/Apple Music Activity`. Only the library tracks and playlists
(.json folders) and `Apple Music - Favorites.csv` are read; never the identifier, social or play-activity files.

## The dry run (changes nothing)

```
cd /mnt/Main/documents/code/atlas && sudo python3 tools/apple_import.py "/mnt/Main/documents/code/Apple Music Import/Apple Music Activity" --out /tmp/apple-dry
```

Writes `apple-plan.json`, `apple-preview.html` and `playlists-apple.json`. Copies are next to the export:
`documents/code/Apple Music import dry run.html` and `Apple Music import plan.json`. Matching is spotify_import.py's
(Atlas's folding, then a loose pass reported separately) against a read-only copy of Navidrome's database.

| Apple Music | In the library | Proposed (waiting for Joey) |
|---|---|---|
| 1,531 loved songs | 433 (20 loose) | star them in Navidrome |
| 126 playlists with songs (29 skipped: 9 folders, 19 followed playlists with no songs in the export, Favorite Songs as the stars) | 73 have songs here | "import all": make the 73 in Navidrome; a name already taken gets " (Apple Music)" |
| 8,615 playlist songs | 2,629 | they fill in as songs arrive (rerun) |
| 4 liked albums, 35 liked artists | 3 albums, 16 artists | star them |
| 1,098 loved songs not in the library | | wishlist: 41 albums (3+ loved songs) and 935 single songs, or what Joey picks |

Near misses seen by hand: Blank Banshee's stylised titles, two Radiohead spellings, Joji's "Bitter F**k".

## Atlas's Playlists page (installed: playlists1 + playlists2)

- `atlas/playlists/apple.json` is the dry run's `playlists-apple.json` (126 playlists, 8,615 songs; owner apps, 660).
  Any `atlas/playlists/*.json` in that shape shows up.
- Atlas 0.6.11 works out each song's state on every look (library index first, then a loose title and "The"-less
  artist), so a playlist fills in as songs arrive: in the library, on the wishlist, missing.
  `GET /atlas/api/playlists`, `GET /atlas/api/playlists/<id>`, `POST /atlas/api/playlists`
  `{action: "wish", id}` (all missing songs onto the wishlist as songs, source "playlists", note "From your Apple Music
  playlist “…”"; deepcrate is kicked) and `{action: "unwish", ids}` (the Undo). The wishlist's 5,000 cap holds.
- App 0.6.16/0.6.17: `#playlists` (cards with covers, search, sort, Songs to find / All here) and `#playlist-<id>`
  (counts, "Wishlist N missing songs" with a confirm and Undo, a Wishlist button per song, filter by state). Menu tile
  after Wishlist.
- Live on Dec 6: 126 playlists, 2,614 songs in the library (the dry run's 2,629 matched against Navidrome's songs;
  Atlas matches against its own index), 5 on the wishlist, 5,996 missing; 11 playlists complete.
- playlists1 missed that `real.js` loads the scripts on the NAS from its own list, so the page would have failed
  there; playlists2 adds it, and `tools/build.py` now refuses a NAS build when that list differs from OWN_JS.
- Tests: `tests/test_playlists.py` (22 checks, in run.py and nas-check). Screenshots from headless Chrome over the
  debug protocol, inside the Tailscale container's network with the debug port on localhost only.
- Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-playlists2.sh`, then `…rollback-playlists1.sh`.

## Still to decide (Joey)

- Go-ahead for the stars (433 songs, 3 albums, 16 artists) and the 73 Navidrome playlists.
- Which missing loves go on the wishlist (all 41 albums + 935 songs, only the albums, or none, using the Playlists page
  instead: Favorite Songs there has 1,094 missing).
