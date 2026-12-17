# spotlink1: Spotify album links in the Inbox (Dec 14, 2026)

A normal release: Inbox 2.10.0 (`doctor/doctor_inbox.py`), `doctor/atlas_beets.py`, app 0.6.47 (`app/js/inbox.js`).
Joey asked "does atlas beets fork have spotify url lookup ?", then, given the choice between Spotify links and hiding
Spotify matches: "Add Spotify links".

## What was there before

- There is no Atlas fork of beets. Doctor (and beets-flask) run beets 2.14, and its Spotify plugin is on in
  `config.yaml`. beets takes a Spotify album's ID, its open.spotify.com link or its `spotify:` URI.
- The Inbox took only MusicBrainz:
  - The search box treated only a MusicBrainz ID as an ID, so a Spotify link was searched as words.
  - The helper refused anything else, both for a lookup and for an import.
  - Doctor refused a match that wasn't a MusicBrainz ID.
- Spotify matches came up anyway, because beets also searches Spotify from the tags. 15 saved lookups had one, and
  in 4 of them it was beets' pick. None of them could be imported: Import answered "pick a match (or as-is) for every
  album first", and "Import all ready" would have failed in the helper. Their "MB ↗" link went to a MusicBrainz page
  that doesn't exist.
- 9 albums in the library already came from Spotify matches, imported through beets-flask. Their `mb_albumid` holds
  the Spotify ID, and `data_source` is Spotify.

## What changed

- **Helper:** `release_id` reads a pasted link or ID. A MusicBrainz release is lowercased. A Spotify album can be:
  - the bare 22-letter ID;
  - an `open.spotify.com/album/` link (an `intl-xx/` part and `?si=` are fine);
  - a `spotify:album:` URI.

  A Spotify ID stays exactly as pasted, because Spotify's IDs are case-sensitive. The lookup and `--choice` both use
  `release_id`. If a chosen release doesn't come back, the message names where it was asked: "Spotify didn't return
  album …".
- **Doctor (Inbox 2.10.0):**
  - The search takes a Spotify album link.
  - A Spotify link to anything else (a song, a playlist, a short `spotify.link`) gets "That Spotify link isn't to an
    album. Paste the album's own link (open.spotify.com/album/…)."
  - An import takes a Spotify ID as the match (`CHOICE`).
  - Each folder's best match in the list now says where it came from (`source`).
- **App (0.6.47):**
  - A Spotify match carries a "Spotify" pill and a "Spotify ↗" link to its album page on Spotify. MusicBrainz
    matches keep "MB ↗".
  - When a Spotify match is picked, a line says what that means.
  - A list row says "Spotify" when beets' pick came from Spotify.
  - The search box says it takes either kind of link.

## What a Spotify match means (said on the page)

beets puts the match's ID in `mb_albumid` whatever the source, so an album from Spotify carries Spotify's ID there,
with `data_source: Spotify`. As a result:

- the Cover Art Archive has nothing for it, but fetchart's other sources (the folder, iTunes, Amazon, AlbumArt)
  still look;
- no English name comes from MusicBrainz (engtitles), though Apple's names still come, since they are found by name;
- Doctor can't name its missing songs from MusicBrainz.

beets' own retag (mbsync) still works, because it asks the album's own source.

## Checked

- `tests/beets/inbox_spotify.sh` (new) has 17 checks. It runs real beets in Doctor's image, with no network and a
  stand-in that answers like the Spotify plugin. It checks:
  - the link forms (with a country part and `?si=`, a URI, the bare ID, a plain link) and that the ID's case is kept;
  - that a song link is refused, and that a MusicBrainz link still works;
  - Doctor's search answers, for a Spotify album link, a song link, a short `spotify.link`, a playlist URI and
    anything else;
  - an import with a Spotify match (Spotify's ID, `data_source`, tracklist, history), an ID nobody knows, and a
    merge into an album that came from Spotify.

  Against the code from before, 14 of the 17 fail.
- `tests/run.py` had 35 passed. `tools/nas-check.sh` passed everything: 16 app scripts parse, Python 3.12 compiles,
  and every beets test passed, the new one included.
- The install ended with "Done: spotlink1". Inbox 2.10.0 started, the two scripts on the NAS are byte-identical to
  the repo, and app 0.6.47 is served with the new text.
- Live, read-only: the helper looked up "(2026) RGB" (the one folder in the Inbox whose pick is from Spotify) with
  `https://open.spotify.com/album/4f25E4EmQJ9TScV9lAAoJL?si=abc`. The real Spotify plugin answered: hue – RGB, 84%,
  9 of 9 tracks. Doctor's `api/inbox` gives that folder's best match as `source: Spotify`.
- Not checked: the page in a browser, and an import from a Spotify match on a real folder (that one is Joey's to
  press).

## Not done

- Doctor's own pages still read `mb_albumid` as a MusicBrainz ID. For an album that came from Spotify (9 so far),
  its album page asks MusicBrainz about the Spotify ID and then says it couldn't reach MusicBrainz, and the
  incomplete-albums list says "lookup failed". This comes from reading the code (`mb_release`, `caa_fetch`); I didn't
  open those pages, since that would send the request.

## Undo

`sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-spotlink1.sh`, then
`python3 deploy/mark_installed.py spotlink1 --rolled-back` and commit.
