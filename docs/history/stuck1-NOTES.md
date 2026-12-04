# stuck1: downloads stuck in slskd's complete folder (Dec 4, 2026)

Doctor 2.11 → 2.12, intake 2.4 → 2.5, Atlas server 0.6.8 → 0.6.9, app 0.6.12 → 0.6.13.

## What Joey asked

After the read-only look into stuck downloads (TODO #7): "no like just update it. youre entire job is to push
updates direct to nas when debugging". So this was built and installed by Claude Code without a separate go-ahead,
and CLAUDE.md now says that's how debugging fixes go.

## What was found (read-only, before this release)

- slskd runs `to-beets.sh` only on `DownloadDirectoryComplete`, which fires only when every file in the folder
  succeeded. One refused or failed file leaves the whole folder in `/music/slskd/complete`.
- deepcrate 0.1.29 (`deriveTransferStatus`) counts any slskd state containing "Completed" as success, and slskd writes
  failures as "Completed, Errored / Rejected / Cancelled". So the wishlist said "Downloaded" for albums that weren't.
- Stuck: BEAT TAPE 34 (22 of 34), The Big Come Up (5 of 13), a 1-file leftover of Depression Cherry. Nothing at all
  came through for Xylem Tube EP or Kid A's clean copy.
- `to-beets.sh` only nests numbered disc folders under their album, so "Starboy\Disc" arrived as "Disc".

## What changed

- Wishlist (`dc_follow`, `audio_count`, `in_intake` in `server/atlas.py`): 5 minutes after deepcrate finishes, if the
  folder is in `slskd/complete`, "Only n of m files came through" (partial) or "Downloaded, but slskd didn't pass it
  on to Doctor" (stuck), each with a link to Doctor and Get another copy. After 30 minutes with no files anywhere: "No
  files came through. The other user most likely refused them" (was "never reached Doctor's check"). A folder waiting
  in intake stays "Doctor is checking".
- Doctor (`stuck`, `stuck_action` in `doctor/doctor_intake.py`; `intake.stuck` in the state API): a "Stuck in slskd"
  list on the Downloads tab and on Doctor's own Intake page. Send on moves the folder into intake (Doctor checks it,
  then it goes to the Inbox with the missing songs missing); Move to trash puts it in Doctor's trash. Folders changed
  in the last 30 minutes show as still arriving, with no buttons, because slskd moves each file in as it finishes.
  Stuck folders count on the Downloads tab, in Everything to fix, and on the overview.
- Disc folders: Doctor's intake moves a folder named "Disc", "CD 1" and so on under its album's name (from the tags)
  before checking it, and Send on does the same. `to-beets.sh` is unchanged.

## Checks

- `tests/run.py`: all pass. New `tests/test_stuck.py` (25: the list, Send on, Trash, refusing paths outside slskd's
  folder, disc folders). `tests/test_wishlist.py` 26 → 34 (partial, stuck, waiting in intake, lost).
- `tools/nas-check.sh`: node 26 parses all 12 app scripts; Python 3.12 compiles every .py. pyflakes clean.
- Dry run of `stuck()` on the real `slskd/complete` (Doctor's image, Music mounted read-only, no network, real
  mutagen): The Big Come Up 5 of 13, Depression Cherry 1 of 9, BEAT TAPE 34 22 songs (its tags give no total).

## Package

`stuck1.tgz` sha256 `6c49dd08d3cd97fec6e856b9748fe83e100a09657b084cda9cc405f002faabad`, from commit 544b580. Changes
`scripts/atlas.py`, `library_doctor.py`, `doctor_intake.py` and `atlas/app6`.

Undo:

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-stuck1.sh
```

## Installed

Dec 4, 2026, by Claude Code. Output ended `Done: stuck1`; Atlas 0.6.9, Doctor 2.12, app 0.6.13 answered. Backup:
`backups/stuck1/`. Repo copy: `repo-backups/stuck1.bundle`.

Live right after: Doctor's state lists the three stuck folders (all settled). The wishlist shows Kid A's clean copy as
"No files came through"; Music for Menus, El Camino, Computer Controlled Acoustic Instruments Part 2, Whales and I Feel
It Coming are "In your Inbox". Nothing in Joey's music was moved: the stuck folders wait for his Send on or Trash.
