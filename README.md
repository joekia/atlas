# Atlas and Library Doctor

Atlas serves the music library at `/atlas/`. Library Doctor checks the library and handles the Inbox at
`/doctor/`. See [the code tour](docs/tour.md) and [the NAS layout](docs/nas.md).

## Local checks

Run these commands from the folder containing this README. In the combined GitHub checkout, that is
the `atlas/` subdirectory. Use Python 3.12 or newer, Node.js and Git for the full local suite.

```sh
python3 tests/run.py
```

The runner checks Python and JavaScript, exercises the web app and Doctor with local fixtures, builds
`dist-nas/` and tests deployment and rollback on a fake NAS. It compares the build against the recorded
fingerprint in `deploy/nas-state.json`. A difference can mean the app contains unreleased changes.
On the NAS, `bash tools/nas-check.sh` uses installed container images for additional checks.

The live cover tools also require `requests` and the NAS module `am_hls_fix` (see [TODO item 9](TODO.md)).
The local tests substitute a stand-in for that module. They do not verify live Apple Music downloads.

## Check the NAS before a release

Run `python3 deploy/fingerprint.py` to print the following read-only command for the TrueNAS shell.

```sh
sudo bash -c 'cd /mnt/Main/apps/beets/config/beets || exit 1; for f in scripts/atlas.py scripts/atlas_looks.py scripts/atlas_stories.py scripts/atlas_credits.py scripts/atlas_plays.py scripts/atlas_memory.py scripts/atlas_moments.py scripts/atlas_videos.py scripts/atlas_vibe.py scripts/atlas_way.py scripts/atlas_english.py scripts/atlas_repair.py scripts/atlas_connect.py scripts/atlas_backup.py scripts/atlas_copies.py scripts/atlas_mix.py scripts/atlas_words.py scripts/atlas_readings.py scripts/atlas_readings.dat scripts/library_doctor.py scripts/doctor_inbox.py scripts/doctor_intake.py scripts/doctor_lyrics.py scripts/doctor_playlists.py scripts/doctor_repair.py scripts/doctor_album.py scripts/album_beets.py scripts/doctor_plays.py scripts/atlas_beets.py plugins/genrecap.py plugins/engtitles.py scripts/lb_token.py scripts/animated_cover.py scripts/cover_upgrade.py scripts/fixcover.py; do if [ -f "$f" ]; then s=$(sha256sum "$f" | cut -c1-64); else s=none; fi; echo "$s  $f"; done; if [ -d atlas/app6 ]; then s=$(cd atlas/app6 && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c1-64); else s=none; fi; echo "$s  atlas/app6/"'
```

Run `python3 deploy/fingerprint.py --compare` locally and supply the output on standard input.
Resolve any discrepancy before packaging a release.

## Releases and recovery

Use the standalone Atlas repository on the NAS for releases. Follow [the release procedure](CLAUDE.md)
for version bumps, packaging, installation and recording the result. A pull request in the combined
GitHub repository does not deploy anything.

Every install saves a Git bundle in `/mnt/Main/apps/beets/config/beets/repo-backups/<release>.bundle`,
covered by daily snapshots. Restore a copy with `git clone <bundle> atlas`.

Use the rollback command printed by the installer for that release. It checks whether a later release
changed any of the same files. Record a successful rollback as described in [CLAUDE.md](CLAUDE.md).
