# songkey1: every song gets its musical key (Dec 16, 2026)

Joey: "Look into audiomuse, but we also should fix this in main atlas so that all songs get imported with a key", then
"What would be best for longevity and redundancy, do."

**What it does.** AudioMuse works out a key for each song. Atlas keeps its own copy (`atlas/songkeys.json`, `GET
api/songkeys`). Doctor's nightly fill-in writes it into each song file's own key tag and into beets, where there is no
key yet. So the key lives in AudioMuse, Atlas, beets and the file. All four are on the NAS: this protects against an
app going away, not against losing the NAS.

**How good the keys are.** AudioMuse agreed with the tag on 67 of the 135 songs that had one already. It is a guess,
marked as one everywhere, and never goes over or beside a key that is there.

**Order.** Install (writes no key: the step waits for its switch). Ask Atlas for a build, check `api/songkeys`. One
song by hand (`backfill --no-bpm --no-lyrics --key-limit 1`, as Doctor's own user), look at the file, beets and
Navidrome. Then `songkeys-on`; the next 05:15 run writes the rest, about 4,180 files.

**After the first full night.** Doctor plays every written file through once more (about 25 to 45 minutes from 04:30).
"It's fine" marks follow the files. "Date modified" moves for those songs in Navidrome; "date added" does not.

**Taking it back.** `atlas_beets.py songkeys-undo` first (takes out the keys it wrote, keeps those corrected by hand,
switches the step off), then `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-songkey1.sh` and
`python3 deploy/mark_installed.py songkey1 --rolled-back`.

**What the review caught before release** (five reviewers, real beets in throwaway containers): the undo would have
deleted a key corrected by hand; a store tried again after "database is locked" saved nothing, or hung; a run cut off
at the wrong moment left an unmarked key; the undo lasted one night; the first night would have written every file
before anyone had looked at one.
