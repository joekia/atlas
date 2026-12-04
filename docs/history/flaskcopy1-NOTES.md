# flaskcopy1: let beets-flask start again (Dec 3, 2026)

## Why
Since safety1 set beets' `import.copy: no` / `import.move: yes`, beets-flask refuses its config. Its log (pulled
Dec 3) showed `MultiConfigurationError: Input should be False in section 'import.move' / Input should be True in
section 'import.copy'` 7 times in 24 hours, last at 15:07 UTC, each time it loaded its Inbox folders.

## What it does
- beets `config.yaml`: `import.copy` true, `import.move` false. A text edit of exactly those two lines, checked with
  Doctor's Python and yaml: everything else reads back identical, and the diff must be exactly two lines.
- Refuses (nothing changed) unless the file is as safety1 left it (copy false, move true), there is exactly one copy and
  one move line, and link/hardlink/reflink are off. Also needs Doctor running and a beets-flask container.
- Restarts beets-flask, waits 25 s, prints its log since the restart and counts config errors (a warning, not a stop).
- Keeps safety1's other changes (Review autotag off, Drop preview, snapshot tasks).
- Backup: `backups/flaskcopy1/config.yaml`.

## What changes for Joey
- The Atlas Inbox is unaffected: `atlas_beets.py import` forces move itself.
- An import made in beets-flask itself (or with the `beet` command) copies again, leaving the folder in Review.
- Doctor's `check` reports beets' mode as "copy"; nothing in Doctor or Atlas acts on that.

## Tests (fake NAS with a copy of the live config.yaml, docker stand-in): 20/20
Install (exactly two lines, yaml otherwise identical, backup byte-identical, rollback script, restart, no errors),
reinstall refused, rollback byte-identical and backup kept as rolled-back, second rollback refused, errors in the log
give a warning; refusals with nothing changed: already copy, no move line, link on, Doctor down, no beets-flask,
rollback.sh missing, no sudo.

## Package
- `flaskcopy1.tgz` (in the media share), sha256 `d98869e5da6f01b60f9e510f9c675f6c13fa3ad524101622b6cf18a49801b4dd`.
- Install: `sudo mv /mnt/Main/media/flaskcopy1.tgz /tmp/ && echo "d98869e5da6f01b60f9e510f9c675f6c13fa3ad524101622b6cf18a49801b4dd  /tmp/flaskcopy1.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/flaskcopy1 && sudo tar xzf /tmp/flaskcopy1.tgz -C /tmp && sudo bash /tmp/flaskcopy1/install.sh`
- Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-flaskcopy1.sh`

## Installed
Dec 3, 2026, 20:21 EST (01:21 UTC), run by Claude Code on the NAS at Joey's request. Output ended `Done: flaskcopy1`,
"No config errors since the restart"; uvicorn started 31 s after the restart, no MultiConfigurationError since.
