# vibe1: talk a vibe (Dec 23, 2026; Atlas 0.6.58)

Joey, Dec 22: "A huge feature that may require a local AI- if too unrealistic say so- Talk a vibe, build a playlist.
"British vibes, like Lovejoy and Panchiko. Sad, slow."" The desktop app asks, Atlas picks. No chat AI, nothing leaves the NAS.

- New: `server/atlas_vibe.py`, `GET` and `POST /api/vibe`, and the folder `atlas/vibe/`: `songs.npz` (written by each
  build: every song's facts and both of AudioMuse's fingerprints, about 7 MB) and `model/` (the word half of AudioMuse's CLAP
  model as plain numbers, 240 MB).
- Before it, the one-off `vibemodel1` (`docs/examples/vibemodel1-install.sh`): puts `model/` there, out of AudioMuse's own
  image, and gives `atlas_ro` SELECT on `clap_embedding`. Joey, asked "May I give Atlas read-only access to it in
  AudioMuse's database?", Dec 23: "Yes, read only". An AudioMuse update that rebuilds the table drops the grant: the log
  then says so at each build, songs that are known stay known, and new ones sound like the rest of their album.
- The model needs numpy only, which Atlas has. Tried against AudioMuse's copy of it on 16 odd phrases: the same tokens,
  and the same place on the map to the fifth decimal. Loaded in about a second when the app asks, 350 MB while it is, gone
  after 15 minutes. An answer takes 0.02 to 0.5 s.
- What was learnt on this library:
  - One description says little ("sad" alone gave rap with a sad title). Told against its opposite the model hears well:
    every mood in `SOUNDS` is a pair, for it and against it.
  - What people do ("gym", "study", "falling asleep") means nothing to it. Those are put into sounds in `MOODS`.
  - "Like a band" uses both fingerprints (CLAP and MusiCNN) with the average song taken off, the band as a whole and its
    five nearest songs, and the genre tags, the rare ones most.
  - A country, a decade, "never heard", "loved" and who sings are facts, not sounds: they leave songs out. A mood only
    moves them up or down. Every part is capped, so that one can't make up for another.
- To teach it a word: `MOODS` (what people write, and the sounds it asks for), `SOUNDS`, `LANDS`, `GENRES_TOO`.
- What it did: `docker logs ix-navidrome-atlas-1 | grep vibe`. The words somebody writes are never in the log.
- To undo: the rollback script of vibe1, then `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-vibemodel1.sh`.
