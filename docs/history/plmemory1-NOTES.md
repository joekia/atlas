# plmemory1: playlists with a memory (Dec 23, 2026; Atlas 0.6.56)

Atlas keeps earlier versions of every Navidrome playlist, so one that was changed or deleted by mistake, in ATLAS or in
Narjo, can come back. Idea 19 of the desktop app's `docs/IDEAS.md`. The app shows the versions and brings one back; Atlas
only looks and keeps.

- New: `server/atlas_memory.py`, `GET` and `POST /api/playlist-memory`, and the file `atlas/playlist-memory.db`.
- Kept with a playlist, for when it is deleted: the app's folder it was in and whether it had a cover of its own
  (Navidrome deletes the picture with the playlist). `"action": "back"` tells Atlas that the app made a deleted one again
  under a new id: its versions go on under that one, and it is no longer among the deleted ones.
- A look half a minute after a start and then every hour, ten minutes after one that failed. A look reads Navidrome's
  database (never its API) and writes nothing there.
- Kept: everything of the last 14 days, one version a day to 90 days, one a week to a year, one every 30 days after that.
  Of the days also every version that stood for six hours or longer: a day is UTC's here (the container has no time zone),
  so what was finished in the evening and spoiled the next morning is one day, and the good one has to stay. A deleted
  playlist's last version stays.
- A song whose file is away for now keeps its own id, also when there is another copy of the recording: that one may be in
  the same playlist, which would then have it twice. Only a file at the very same path under another id is the same song.
- The kept file is made beside its place and renamed when it is whole, so a full disk or a stop during the very first look
  leaves no half file that Atlas could never read.
- Size, measured on made-up data: 300 playlists, 30 of them of 5,000 songs and the rest of 200, all changed twice a day
  for five years, weigh 175 to 178 MB (269 versions of each, 40,000 songs). The limit is 200 MB; above it the versions
  replaced longest ago go first.
- What it did: `docker logs ix-navidrome-atlas-1 | grep "playlist memory"`. A line only when something was kept, or when
  a look failed for a new reason.
- To undo: the rollback script. The file stays and does no harm.
