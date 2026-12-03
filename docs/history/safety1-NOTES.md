# safety1: beets-flask as a quiet backup, daily snapshots (Dec 2, 2026, 23:47)

## Why
Joey asked whether to keep beets-flask (or just beets) as a backup. Call: beets stays regardless (the Inbox runs it). beets-flask stays too, as a quiet backup, not retired. As it was set up it worked against the Inbox:
- beets' import was `copy: true` / `move: false`, so every beets-flask import left a full copy in Review (why Review never emptied).
- beets-flask previewed every new Review folder (`autotag: "preview"`), doubling the Inbox's MusicBrainz lookups.
- Its Drop folder (`/music/inbox`, ZFS dataset Main/media/Music/inbox) was `autotag: "auto"`: anything dropped there was imported with no review, against the ground rules.
His check also showed periodic snapshots only for Main/apps/immich and Main/apps/vaultwarden; nothing for the music library or beets' data (only the before-lyrics snapshot from lyrics1).

## What it does
- beets config: `import.copy` false, `import.move` true (text edit, read back with yaml; everything else identical).
- beets-flask config (`/config/beets-flask/config.yaml`): Review `autotag: "off"` ("You do everything manually"), Drop `autotag: "preview"`. Rest of the file untouched. beets-flask restarted (it reads config only at start).
- Periodic snapshot tasks via `midclt call pool.snapshottask.create`: `Main/media/Music/library` and the dataset holding beets' config (found with df), non-recursive, daily 00:00, kept 14 days, naming `auto-%Y-%m-%d_%H-%M`. Skipped for any dataset an enabled task already covers. A failed task is reported with the UI path (Data Protection, Periodic Snapshot Tasks); the config changes stay.
- Backup: `backups/safety1/` (both configs, created task ids).

## Tests (fake NAS with Joey's exact beets-flask config, midclt and zfs shims): 13/13
Install (import move, beets-flask Review off / Drop preview with the rest identical, restart, two tasks with the right schedule and lifetime), reinstall refused, rollback (both configs byte-identical, tasks removed), a recursive task already covering the library is respected, a failed task creation is soft, refusals with nothing changed: import already move, no Review folder, beets-flask down, no dataset.

## Package
- `safety1.tgz`, sha256 `e2e21296946e8d1dc965aa3b2b1ccea2d39809f53f93c33044473e5a906728a3`.
- Install: `sudo mv /mnt/Main/media/safety1.tgz /tmp/ && echo "e2e21296946e8d1dc965aa3b2b1ccea2d39809f53f93c33044473e5a906728a3  /tmp/safety1.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/safety1 && sudo tar xzf /tmp/safety1.tgz -C /tmp && sudo bash /tmp/safety1/install.sh`
- Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-safety1.sh` (snapshots already taken stay until deleted in Storage, Snapshots).
- Note: snapshots keep the old version of any file that changes, so the before-lyrics snapshot grows as lyrics get written into files; delete it once happy with the lyrics.
