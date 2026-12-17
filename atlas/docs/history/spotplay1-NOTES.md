# spotplay1: Spotify playlists from a link (Dec 14, 2026)

A normal release: Atlas server 0.6.27, Doctor 2.20.0 (new `doctor/doctor_playlists.py`), app 0.6.49.

## What Joey asked

"I want to be able to send over a spotify playlist and have it import the songs." Asked how Atlas should read the
link: "If i send over a public playlist, ATLAS gathers as much as it can and shoots back the amount it can gather
and what it can't." Asked what Import should do: "Navidrome playlist + get the rest".

## How Atlas reads a playlist

Spotify's Web API was ruled out. Since February 2026 a Development Mode app needs its owner on Premium, and returns a
playlist's songs only for playlists the signed-in user owns or collaborates on. Atlas reads Spotify's two public pages
for the playlist instead, with no account and no key:

- the embed player, `open.spotify.com/embed/playlist/ID`: a `__NEXT_DATA__` script with the first 100 entries
  (title, artists joined by a comma and a no-break space, length, URI, entity type);
- the playlist's own page, `open.spotify.com/playlist/ID`. Served to a program (not to a browser's User-Agent), it has
  a base64 `initialState` with the name, owner, description, `totalCount` and the first 30 entries with their albums,
  plus `<meta name="music:song_count">`.

What Atlas does with them:

- It takes the embed's list and adds the albums from the page.
- It reports what it read against the real length. Past 100 nothing can be read without a token, and Atlas doesn't
  use one.
- A podcast episode, or an entry with no artist, is left out and listed with the reason. A local file is kept: it has
  a name and an artist.
- When the page gives no length and the embed has 100 entries, it says there may be more.

Only the playlist's ID goes to Spotify, with `SP_UA`, which never has the contact address that MusicBrainz gets.
Redirects are followed only to Spotify's hosts. A `spotify.link` short link is followed the same way, but that hasn't
been tried on a real short link.

Reading these pages isn't allowed by Spotify's terms. Joey chose this knowing that (it was in the option he was
offered), and it can break when Spotify changes its pages; the code then falls back to the page's 30.

## What changed

- **Atlas server (0.6.27)**:
  - `spotify_playlist_id` reads any link form: `?si=`, `intl-xx/`, `embed/`, `/user/x/playlist/`, a `spotify:` URI,
    the bare ID, or a link inside share text. A link to an album says to use the Inbox instead.
  - `spotify_read` and `spotify_save` keep the playlist in `atlas/playlists/spotify.json`, the Playlists page's
    format, so the page shows it like the Apple ones.
  - `POST api/playlists` takes four new actions:
    - `spotify {url}` reads (one at a time; 409 otherwise);
    - `import {id}` puts the missing songs on the wishlist and turns on the Navidrome playlist;
    - `ndoff {id}` stops it;
    - `forget {id}` takes a Spotify playlist off the page, and leaves Navidrome and the wishlist alone.
  - The build now remembers each track's Navidrome id (`match.json` `nd`).
  - `ndpl_write` keeps `atlas/nd-playlists.json` up to date: for each imported playlist, the Navidrome ids of its
    songs in the library, in order. It runs on Import and at the end of every build, and writes only when something
    changed.
- **Doctor (2.20.0)**: `doctor_playlists.py` runs a pass whenever Atlas's file changes, every 15 minutes anyway, and
  5 minutes after a failure. It uses Doctor's Navidrome login through `subsonic_form` (a POST form, so long lists of
  song ids fit). For each playlist it:
  - makes it once, adding " (Spotify)" or a number if the name is taken, and sets Atlas's note as its comment;
  - rewrites it to Atlas's list while nobody has changed it in Navidrome;
  - after it has been changed by hand, only adds songs it never put in, at the end;
  - leaves it deleted if it was deleted in Navidrome, until Atlas imports it again;
  - never deletes a playlist, and never touches one it didn't make.

  Its record is `library-doctor/nd-playlists.json`, which Atlas shows. With no Navidrome login it writes `off` and
  asks nothing.
- **App (0.6.49)**:
  - Playlists has a paste box. After reading, it shows "Read 100 of 150 songs from …", what couldn't be read and why,
    how many are in the library, and an Import button with a confirmation that says what will happen.
  - A Spotify playlist's own page has:
    - when it was read, and what's missing from it;
    - the Navidrome state ("In Navidrome as …", waiting, no login, deleted, changed by hand), with a link to open it
      in Navidrome;
    - buttons: Import, Read again from Spotify, Spotify ↗, Stop updating Navidrome, Remove from Atlas.
  - A playlist link pasted in the Inbox's search goes to the Playlists page and is read there.

## Checked

- `tests/test_spotify_playlists.py` (new, 73 checks) runs against a fake Spotify with the December 2026 page shapes. It
  covers:
  - every link form, the errors, and the redirect guard;
  - 150 songs giving 100 read and 50 unread, with an episode left out and a local file kept;
  - albums for the first 30, and a comma inside an artist's name;
  - a private playlist, a page with no length, and an embed page that changed;
  - the User-Agent never carrying the contact address, and no cookie;
  - saving, re-reading, the API, Import, the hand-over in order, songs arriving later, Doctor's states, stopping,
    removing, and another site being refused.
- `tests/test_doctor_playlists.py` (new, 25 checks) runs against a fake Navidrome. It covers making, a taken name, the
  comment, rewriting, a playlist changed by hand, deleted, stopped and imported again, failures, and the worker.
- `tests/navidrome/playlists.sh` (new, 10 checks, also in `tools/nas-check.sh`) runs a throwaway Navidrome 0.65.0 (the
  NAS's image) on an internal Docker network, with four silent test songs. It checks that:
  - createPlaylist answers with the id;
  - createPlaylist with a playlistId replaces the songs;
  - a hand change is respected;
  - 240 ids go through as a form;
  - a deleted playlist is error 70, and Doctor leaves it deleted.

  The container, its network and its folder are removed at the end.
- `tests/run.py`: all checks passed. `tools/nas-check.sh` exit 0: Python 3.12, all app scripts parse, every beets
  test passed (they load `library_doctor.py` with its new import), and the Navidrome test passed.
- Before the release, the new reader ran in Atlas's own image against real Spotify, reading only:
  - "All Out 80s": 100 of 150 songs read, 50 unread, albums for 30;
  - "Today's Top Hits": all 50 songs;
  - a made-up ID: 404, with the "make it public" message.
- The install printed "Atlas: 0.6.27, Doctor: 2.20.0, Atlas app: 0.6.49, Done: spotplay1". After a rebuild:
  - all 4,345 tracks in `match.json` have a Navidrome id;
  - the build wrote an empty `atlas/nd-playlists.json`, and Doctor wrote an empty record (no Navidrome calls with
    nothing to keep);
  - each side can read the other's file;
  - `api/playlists` still lists the 126 Apple playlists;
  - the new `playlists.js` and `inbox.js` are served.

## Not checked

- The page in a browser.
- A real read saved to Joey's page, and a real Import. Both are Joey's to press: Import makes a Navidrome playlist and
  puts songs on the wishlist for deepcrate.
- A real `spotify.link` short link.

## Undo

`sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-spotplay1.sh`, then
`python3 deploy/mark_installed.py spotplay1 --rolled-back` and commit.

Playlists Doctor already made stay in Navidrome (delete them there if wanted). Songs already on the wishlist stay
there. `atlas/playlists/spotify.json` and the two `nd-playlists.json` files stay too, and the older code ignores them.

## plimport1: Import on Apple Music playlists too (Dec 14, 2026)

Asked "Should Apple Music playlists get the same Import button?", Joey said "Yes, add it". It's an app-only release
(app 0.6.50). The server's `import` action already took any playlist.

- Every playlist on the Playlists page has Import until it's in Navidrome. It's the main button. "Wishlist N missing
  songs" stays beside it, for putting the missing songs on the wishlist without making a Navidrome playlist.
- Stop updating Navidrome works for any imported playlist. Read again from Spotify, the Spotify ↗ link and Remove
  from Atlas stay on Spotify playlists only.
- A card on the list says "· in Navidrome" once a playlist is imported.
- Doctor names an Apple playlist "Name (Apple Music)" when Navidrome already has one by its name. Its Navidrome note
  is "From the Apple Music playlist. Atlas adds each song once it's in the library."
- There is no "Import all": each playlist is imported on its own press. The confirmation says how many songs go on
  the wishlist. The largest Apple playlist has 1,522 songs, 495 of them in the library.

Checked:
- `tests/test_spotify_playlists.py` has 6 new checks (79 in all): an Apple playlist's Import puts its missing song on
  the wishlist, joins the hand-over with source "Apple Music" and a note without a link, and can be stopped.
- `tests/test_lab.py`: 104 checks.
- `tests/run.py`: all checks passed. `tools/nas-check.sh` exit 0.
- The install printed "Atlas app: 0.6.50, Done: plimport1". Atlas serves the new `playlists.js`, and the Apple
  playlists answer with `nd: {on: false}`.
- Not checked: the page in a browser, and a real Import (Joey's to press).

Undo: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-plimport1.sh`, then
`python3 deploy/mark_installed.py plimport1 --rolled-back` and commit.
