# contact1: contact email in the User-Agent, current plugin note (Dec 3, 2026)

## Why
- Joey said yes to a throwaway email as the contact Atlas and Doctor send to MusicBrainz (open since Dec 1). MusicBrainz asks every client to identify itself as `Application/<version> ( contact-email )`; blank or generic user agents count as anonymous and get throttled and declined with 503s.
- The Inbox still said autobpm didn't load after lyrics1. It was an old answer: the banner read the plugin list saved with each folder's cached lookup, and those lookups ran before lyrics1. autobpm does load (lyrics1's install output).

## Changes
- `atlas.py` 0.6.6 → 0.6.7 (`patch_atlas_0_6_7.py`, sha `dea48d8be2ef`): `UA` = `AtlasMusicCompanion/0.6.7 ( <contact> )` when `contact` is set in `atlas/settings.json`, else the old string. Refreshed at start and whenever settings are saved; logged at start.
- `library_doctor.py` 2.8 → 2.9 (`patch_doctor_2_9.py`, sha `0bd88bdb3bc5`): `mb_ua()` reads the same `contact` (re-read at most once a minute) for MusicBrainz tracklists and the Cover Art Archive.
- `doctor_inbox.py` Inbox 2.8.2 (sha `1a6b84e9b40f`): the plugin list comes only from the newest helper answer (a `check` 5 s after start, then every lookup and import); no more answers from cached lookups.
- App 0.6.9: the banner says "imports from the Inbox run without them" (no beets-flask sentence; beets-flask is quiet now).
- `scripts/set-contact.sh you@example.com` (or `--clear`): writes `contact` into Atlas's settings.json, restarts Atlas; Doctor picks it up within a minute.

## Tests (fake NAS over atlas067b + lyrics1 + atlas068, fake MusicBrainz logging User-Agents): 17/17
Install with an email (Doctor 2.9, Atlas 0.6.7, app 0.6.9, plugin note current, Atlas logs its User-Agent, settings.json has the contact), what MusicBrainz sees from Atlas, Doctor's mb_ua(), bad email refused, --clear, changing the email, reinstall refused, rollback; refusals with nothing changed: bad email argument, wrong atlas.py, Doctor down; install without an email. Inbox API suite 41/41.

## Package
- `contact1.tgz`, sha256 `612e200c8e6c6aaf0d6e40947492dc86c3d53dcf2dcf7787bed89a378c5d8f8c`. Guards: atlas.py `621eeff7fe8b`, library_doctor.py `c19f1d0d2cc4`, doctor_inbox.py `da2e09b6cd60`.
- Install: `sudo mv /mnt/Main/media/contact1.tgz /tmp/ && echo "612e200c8e6c6aaf0d6e40947492dc86c3d53dcf2dcf7787bed89a378c5d8f8c  /tmp/contact1.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/contact1 && sudo tar xzf /tmp/contact1.tgz -C /tmp && sudo bash /tmp/contact1/install.sh you@example.com` (the email is optional).
- Later: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/set-contact.sh you@example.com`
- Rollback: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-contact1.sh`
