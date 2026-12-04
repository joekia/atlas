# spotify1: bring the Spotify export into the stack (Dec 4, 2026). PREVIEW ONLY so far

## What Joey asked (Dec 4, ~18:20 UTC)

"Check /documents. I have dropped spotify data. Please prepare for import and adjust accordingly with a preview prior
to import (Likes, playlists PREVIEW don't import until I give the all clear, and whatever else is applicable)"

The export is `/mnt/Main/documents/code/Spotify Account Data` (Spotify's basic account data: YourLibrary.json,
Playlist1.json, StreamingHistory_music_0.json, plus personal and ads files that are never read).

## The preview

`tools/spotify_import.py` reads the export, a read-only copy of Navidrome's database, `atlas/wants.json` and
`atlas/listens.json`, and writes `spotify-plan.json` and `spotify-preview.html`. It changes nothing. Copies are next
to the export: `documents/code/Spotify import preview.html` and `Spotify import plan.json`.

```
cd /mnt/Main/documents/code/atlas && sudo python3 tools/spotify_import.py "/mnt/Main/documents/code/Spotify Account Data" --out /tmp/spotify-preview
```

Matching is Atlas's (`fold`, `norm_title`), then a loose pass (no brackets, nothing after " - ", "+" as "and"),
reported separately. Checked by hand: of the 2,728 liked songs not matched, 2,639 are by artists not in the library at
all; among the rest, the only real miss was "Dollars and Cents" vs "Dollars + Cents", now matched. No artist is
spelled differently on the two sides.

What it found (Dec 4):

| Spotify | In the library | Proposed |
|---|---|---|
| 3,231 liked songs | 503 (27 loose) → 433 songs, 17 already starred | star the other 416 in Navidrome |
| 5 playlists | "[NYX] Communication Failure" 1 of 1; Breakcore 0/193, C.T.A.L.K.E.R 0/13, LIFS 0/6, to a future. 0/41 | make the one with songs now; the others once songs arrive (rerun) |
| 5 saved albums | "More Than We Ever Imagined" (as the Live In Mexico City copy) | star it; the other 4 to the wishlist |
| 1 followed artist (上山) | yes | star the artist |
| 8 blocked artists | none in the library | nothing (Navidrome can't hide an artist) |
| 6,762 plays (4,550 of 30 s or more), Dec 10 2025 to Nov 23 2026 | 4,467 already in ListenBrainz | skip: ListenBrainz collects Spotify plays itself; importing would double count |
| 2,834 songs not in the library (likes + playlists) | 2,386 albums | Joey's call: 90 albums with 3+ songs (358 songs), and 2,476 single songs |

## Still to decide (Joey)

- Go-ahead for the stars and the playlist.
- How much goes to the wishlist (the 90 albums, the singles, or none). All of it would be about 2,566 deepcrate
  requests.

## The import, once Joey gives the all clear (not built yet)

Reads `spotify-plan.json` so what's applied is what he saw. Stars and playlists go to Navidrome: either through its
API (no downtime) or straight into `navidrome.db` with Navidrome stopped and the database backed up, as
`nd_history.py` does (stopping a TrueNAS app: ask first). Never unstars anything, never touches existing playlists,
and can be rerun (adds songs that have arrived since; fills the playlists that were empty). Wishlist items go through
Atlas's own wishlist add, so they show on the Wishlist page and reach deepcrate like any other.
