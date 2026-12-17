# fine1: It's fine sticks, the wishlist follows each download, Doctor's duplicate pick, a tidy (Dec 4, 2026)

Doctor 2.9 → 2.11, Atlas server 0.6.7 → 0.6.8, app 0.6.10 → 0.6.12, intake 2.3 → 2.4, inbox 2.8.2 → 2.8.3.
Replaces `dupes2`, which was built Dec 3 but never installed (its package was deleted from the media share).

## What Joey asked (Dec 3, 23:03)

- "When trying to remove something by clicking it's fine it just reappears … when it was sent to deepcrate, the it's
  fine doesn't communicate it doesn't want it anymore." (Kid A, Whales)
- Three wishlist albums (Music for Menus, Bloom, El Camino) said "Downloaded. Doctor checks it, then it's in Review"
  with nothing in Review. His workaround: Get another copy, then Send again. "There should be more communication."
- Sweep the scripts and tidy the code, then a recap of what changed, where files live, and how to look himself.

## What was found (read-only)

1. **It's fine never closed your report.** Kid A had only report #10 and Whales report #7 (backlog.json).
   `album_fine` covered health findings, missing tracks and duplicates, not reports, so the album came straight back.
   Their clean-copy wishlist items stayed, and deepcrate kept them.
2. **deepcrate reuses one task per "Artist - Title".** `findOrCreateTask` (deepcrate 0.1.29,
   `jobs/slskdDownloader.js`) finds the old task by name, so a clean copy of an album it fetched before was tied to
   the old finished download and never searched. Atlas matched tasks by name too, so the wishlist showed the old
   download. Live example: the Aphex Twin "Computer Controlled Acoustic Instruments, Part 2" clean copy was asked for
   at 04:02 UTC Dec 4 and showed "Downloaded" from a task that finished at 07:04 UTC Dec 3.
3. **Deleting a deepcrate task deletes its wishlist entry** (`DownloadService.delete`). Get another copy deleted the
   task, then asked deepcrate to requeue an entry that was gone, so the item showed "Not in deepcrate any more".
4. **The wishlist stopped at deepcrate.** The Music for Menus clean copy did come in (downloaded 02:06, imported 08:47
   as album 280, the duplicate settled at 11:43) and the wishlist still said "in Review".

## What changed

- It's fine (Atlas and Doctor's own pages) closes the album's report ("marked fine" in the fixed list) and takes its
  clean copy off the wishlist. Atlas deletes deepcrate's entry and stops a download still working on it. Undo puts
  back the report and the clean copy.
- Atlas ignores a deepcrate task that finished before the item was sent, deletes it so deepcrate searches, and sends
  the item again. Get another copy sends the item again instead of requeueing.
- After deepcrate, the wishlist reads Doctor's `intake.json`, `/music/review` and `inbox/history.json`: checking, held
  (n of m damaged, with a link to Doctor), in your Inbox (with a link), imported, taken out of the Inbox, or never
  reached Doctor's check (30 minutes after deepcrate finished). A clean copy counts as got once it's imported.
- Doctor's album cards say where a clean copy is ("Clean copy: Searching Soulseek"), linking to the wishlist.
- Duplicates (from dupes2): Doctor keeps the copy that has the other's songs and leaves different editions alone.
- Tidy: unused code out (pyflakes clean), "Inbox" in every message, `tools/nas-check.sh`, `docs/tour.md`.

## Checks

- `tests/run.py`: all pass. New: `tests/test_fine.py` (12), `tests/test_wishlist.py` (26, a fake deepcrate that
  reuses tasks and drops entries like the real one). `tests/test_dupes.py` 18, `tests/test_deploy.py` 35.
- `tools/nas-check.sh`: node 26 parses all 12 app scripts; Python 3.12 compiles every .py.
- Dry run of the new wishlist code on the live data (throwaway container, everything mounted read-only, deepcrate
  writes blocked): only the Aphex Twin clean copy would be cleared and sent again; every other item showed its real
  state. The 12 most recent real downloads, replayed: 9 imported; Drukqs and Get Lucky taken out of the Inbox (Get
  Lucky is in the Inbox trash); "BEAT TAPE 34." never reached the check, which is true: it's still in
  `slskd/complete` with "Depression Cherry (2015)" and "The Big Come Up (2002)" (TODO #7).

## What Joey should see after installing

- It's fine on Kid A or Whales: the toast says the clean copy came off the wishlist, and the album stays gone.
- The wishlist: the Aphex Twin clean copy goes back to waiting for deepcrate within a few minutes. No item claims
  "Downloaded … Review" unless deepcrate downloaded it for this request.

## Package

`fine1.tgz` sha256 `4468a71ca924dc26908f59a97ba07890f5b7a7c3f78df206466393e5449ccdfe`, from commit d66131b. Changes
`scripts/atlas.py`, `library_doctor.py`, `doctor_inbox.py`, `doctor_intake.py`, `atlas_beets.py` and `atlas/app6`.

Install:

```
sudo mv /mnt/Main/media/fine1.tgz /tmp/ && echo "4468a71ca924dc26908f59a97ba07890f5b7a7c3f78df206466393e5449ccdfe  /tmp/fine1.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/fine1 && sudo tar xzf /tmp/fine1.tgz -C /tmp && sudo bash /tmp/fine1/install.sh
```

Undo:

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-fine1.sh
```

## Installed

Dec 4, 2026, by Claude Code on Joey's go-ahead ("Yes, install it"). Output ended `Done: fine1`; Atlas 0.6.8, Doctor 2.11,
app 0.6.12 answered. Backup: `backups/fine1/`. Repo copy: `repo-backups/fine1.bundle`.
