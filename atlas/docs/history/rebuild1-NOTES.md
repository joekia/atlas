# rebuild1: Atlas builds again after the library changes (Dec 4, 2026)

Atlas server 0.6.9 → 0.6.10, app 0.6.13 → 0.6.14. TODO #4.

## Why

Albums imported from the Inbox only reached Atlas's Library at the 10:10 UTC nightly build, so they looked missing
for up to a day. Joey picked this as the next thing ("Yes, do #4").

## What changed

- `rebuild_watcher` in `server/atlas.py`: every 30 seconds Atlas looks at when beets' `library.db` (or its `-wal`)
  last changed. If that's after the last build started, nothing has changed for 2 minutes (`ATLAS_REBUILD_QUIET`), and
  the last automatic build was 10 minutes ago (`ATLAS_REBUILD_GAP`), it builds. A burst of imports makes one build.
  A failed build isn't retried until beets changes again. Atlas now also remembers when the last build started across
  restarts.
- Wording: the wishlist says "Imported (date). The Library lists it a few minutes later"; the album page and the
  Inbox's "In your library" pill no longer say "after the nightly build" / "after tonight's update".

A build reads beets and Navidrome and only looks up new albums and artists online (MusicBrainz answers are cached for
120 days), so an extra build is about 72 seconds of work.

## Found on the way

Doctor's BPM and lyrics fill-in runs nightly at 05:15 EST (10:15 UTC), five minutes after Atlas's 10:10 UTC build, and
writes to beets until about 10:28 UTC. So the Library had been a day behind on each night's BPM and lyrics. With the
watcher, Atlas builds once more after it, about 10:30 UTC.

## Checks

- `tests/run.py`: all pass. New `tests/test_rebuild.py` (12: the library file's time, when a build is due, the
  watcher building once per burst and never during a build).
- `tools/nas-check.sh`: node parses all 12 app scripts; Python 3.12 compiles every .py. pyflakes clean.

## Package

`rebuild1.tgz` sha256 `955b21af64a4af52cfdcee2aaa6b25fe60fc35017cee5212e2d42d0aa283e284`, from commit 608a2eb. Changes
`scripts/atlas.py` and `atlas/app6`.

Undo:

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-rebuild1.sh
```

## Installed

Dec 4, 2026 at 16:06 UTC, by Claude Code. Output ended `Done: rebuild1`; Atlas 0.6.10, Doctor 2.12, app 0.6.14
answered. Backup: `backups/rebuild1/`. Repo copy: `repo-backups/rebuild1.bundle`.

Live right after: at 16:07 UTC Atlas logged "beets' library changed, building again" (beets last changed at 10:28 UTC,
from the BPM and lyrics fill-in, after the 10:10 build) and finished in 72.4 s with no error.
