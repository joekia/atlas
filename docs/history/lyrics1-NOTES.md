# lyrics1: lyrics + autobpm for the Inbox (Dec 2, 2026)

## What Joey asked
- "Song search via lyrics?" then "alright help me set it up for the lyrics" (22:26), and "How do I get autobpm setup so it carries over?" (22:47).

## Facts from his read-only check (22:47)
- beets config plugins (block list): musicbrainz, fromfilename, mbsync, duplicates, spotify, genrecap, fetchart, embedart, lastgenre, autobpm, inline, hook; next key `ignore:`. `autobpm:` block at line 75 (auto yes, force no, quiet yes). No lyrics config.
- `/config/beets-flask/requirements.txt` = librosa, resampy (beets-flask installs them at its own start; `/config/requirements.txt` doesn't exist).
- Doctor (`ix-navidrome-doctor-1`, image metasauce/beets-flask): bs4 no, librosa no, pip no, `/usr/bin/uv` yes. beets-flask container is `ix-navidrome-beets-1`.
- ZFS: Main/media/Music, Main/media/Music/inbox, Main/media/Music/library, Main/media/Music/review.

## What the package does
- Extras: `uv pip install --target /config/beets/library-doctor/pylib-<py> -c <Doctor's own freeze> librosa resampy beautifulsoup4`, run inside Doctor as its user. The helper appends that folder to sys.path (container packages win; shared ones pinned to the container's versions). Per Python version, so an image with a new Python just reports the plugins missing.
- beets config: `- lyrics` added after the last plugins item; block `lyrics: {auto: yes, sources: [lrclib], synced: yes}` appended. The edit is checked by reading it back with yaml (everything else identical).
- `beautifulsoup4` appended to beets-flask's requirements.txt; beets-flask restarted.
- ZFS snapshot `Main/media/Music/library@before-lyrics-<date>` before anything is written.
- `atlas_beets.py` `12a4893a7de8`: extras path, `backfill` command (BPM for `bpm:0`, then lyrics for empty lyrics, 3 s per song for LRCLIB's ~45/min, not-found tracks get `atlas_bpm_tried` / `atlas_lyrics_tried` and are retried after 30 days; lock + `library-doctor/backfill.json`), `check` reports extras and lyrics sources. `ATLAS_LRCLIB_URL` is a test-only redirect.
- `doctor_inbox.py` 2.8.1 `da2e09b6cd60`: runs the backfill 3 minutes after start if it never finished, then nightly at `DOCTOR_BACKFILL_AT` (05:15); log `library-doctor/backfill.log` (rotated at 5 MB); `/api/inbox` carries `backfill` status.
- Both plugins are beets import stages, so Inbox imports write BPM and lyrics into the files at import.

## Tests (fake NAS: Joey-style config, real uv + librosa, fake LRCLIB): 27/27
Install over atlas067b; extras import; plugins load; snapshot; config edit read-back; requirements; beets-flask restart; Doctor 2.8.1; first fill-in (2 of 3 lyrics found, synced kept, written to files); not-found remembered; second run asks LRCLIB nothing; API status; an Inbox import gets lyrics; reinstall refused; rollback (files byte-identical, extras moved to the backup); reinstall after rollback; refusals with nothing changed: no atlas067b, lyrics already configured, uv fails, snapshot fails, no dataset, beets-flask down, Doctor down, tampered package.

## Package
- `lyrics1.tgz`, sha256 `1ff53ee043d0f6eb097a0704ddb05c5fbe0ae4435adb91240bc0c20f293929d3`. Guards: Doctor 2.8 `c19f1d0d2cc4`, atlas067b's `doctor_inbox.py` `deb1fbfb3255` and `atlas_beets.py` `ea5ac9fe0394`.
- Install: `sudo mv /mnt/Main/media/lyrics1.tgz /tmp/ && echo "1ff53ee043d0f6eb097a0704ddb05c5fbe0ae4435adb91240bc0c20f293929d3  /tmp/lyrics1.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/lyrics1 && sudo tar xzf /tmp/lyrics1.tgz -C /tmp && sudo bash /tmp/lyrics1/install.sh`
- Progress: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/lyrics-check.sh`
- Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-lyrics1.sh` (config, requirements and both scripts back byte for byte; extras moved into the backup folder; lyrics and BPM already in files stay; the snapshot name is printed).
