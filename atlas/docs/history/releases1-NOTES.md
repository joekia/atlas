# releases1: New releases on the home page (Dec 15, 2026)

Joey: "I want to build a release tracker into Atlas as well. Any artist I currently have in my library, pull recent
releases and store it on the front page, below wishlist above fixes. Draft and show me." He saw screenshots of a
draft run on a copy of his library, then said "Yes, install it".

Atlas server 0.6.28, app 0.6.51.

## Where the releases come from

MusicBrainz is where beets already gets the library's tags, and every artist in `lib.json` but five has a
MusicBrainz ID. A release-group search takes many artists at once:

    arid:(id1 OR id2 … OR id25) AND firstreleasedate:[<180 days ago> TO <two years ahead>]

That covers 25 artists in one request, 100 results to a page. Each request goes through `mb_gate`, the one-a-second
gap the nightly build and the quick add already share. The library's 317 artists are 13 searches, about two minutes.
Only the artist IDs and the dates go out.

- The draft's real run on Dec 15 found 321 release groups: 82 albums, 12 EPs and 227 singles. In the last 90 days
  that's 37 albums, 6 EPs and 121 singles by 100 of the artists, plus 3 albums announced for 2027. 18 of them are
  already in the library.
- An announced album has a date in MusicBrainz already, so the window runs two years ahead.
- "Any artist" includes artists who are only featured on a song in the library. Their releases are in too, and some
  rows are collaborations.
- Kept: Album, EP and Single. Live, remix, soundtrack and the like are kept and labelled.
- Left out: compilations, DJ mixes, interviews, audiobooks, audio drama, spoken word, field recordings, Broadcast and
  Other.
- MusicBrainz dates can be just a year or a month ("2026-08"). They're kept as they are and sort with full dates.
- Artists without a MusicBrainz ID can't be asked about by ID. On Dec 15 those were Frank Ocean, PIG1987, стёпа ч,
  Шумоток and 上山. The section names them instead of hiding them.

Ruled out:
- Following each artist's discography (`mb_discography_raw`) would be one request or more per artist, about 317
  requests a day.
- Apple's catalogue would need each artist matched by name.

## The pass

- `releases_loop` waits `ATLAS_RELEASES_WAIT` (120 s) after a start, then looks every 10 minutes whether a pass is
  due (`releases_due`): a day after the last one, an hour after a failed one, never during a build.
- A failed pass leaves the last `atlas/releases.json` as it was. Its reason ("MusicBrainz didn't answer" or "is
  busy") shows under the section until the next pass.
- `atlas/releases.json`: `{v, at, ts, from, to, checked, noid, cut, groups: [{mbid, title, artist, date, type,
  secondary, arids}]}`, newest first. `arids` are the library artists credited. `cut` is true when a search had more
  than 5 pages, which no search had on Dec 15.
- `GET /api/releases`: the file, with each group marked `owned` (its album key, from `match.json`'s release-group map
  or artist and title) and `wanted` (the want's id), plus `running` and `progress` while a pass runs.
- `POST /api/releases {"action":"check"}` is the Look again now button: 202, or 409 while a pass is running.

## The section

It's in `lab.js`, a new chapter called New (05 of 08), between Wanted and the albums that need a fix.
- **Header:** the big number is the count in the open tab. Under it: "[ MusicBrainz ] 317 artists checked today at
  1:47 PM".
- **Tabs:** Albums & EPs (the default), Singles, and Coming. The first two cover the last 90 days, newest first;
  Coming is soonest first.
- **Rows:** cover (`api/caa/<release group>`, through Atlas), title, artist credit, kind and date.
- **Row action:** In your library (a link to the album), On the wishlist, or Want it. Want it adds the album to the
  wishlist with its MusicBrainz ID, source `releases` (new in `WANT_SOURCES`), and an Undo.
- **Show all:** six rows at first (four on a phone), then Show all N.
- **Pointing at a row** lights up its artists' songs in the system behind the page (`cos.setSpot`), as People does.
- **Prototype:** in the claude.ai prototype a few releases are made up from the sample catalogue, and the line says
  so.

## Checked

- **`tests/test_releases.py`** (38 checks, fake MusicBrainz):
  - 25 artists to a search, only IDs and dates sent, a second page read, a 503 retried;
  - the filters;
  - a release by two artists appears once;
  - newest first;
  - a failed pass keeps the file;
  - when a pass is due;
  - the API, owned and wanted, Want it, and 202/409 for Look again now;
  - a POST from another site is refused.
  It found one bug before release: Various Artists was listed as an artist without an ID.
- **`tests/test_lab.py`:** 113 checks. The chapter list (now eight) and the section order were updated.
- **Full checks:** `tests/run.py` passed, and `tools/nas-check.sh` exited 0.
- **Draft run:** the real pass ran in Atlas's own container against a copy of the library. Screenshots came from a
  throwaway Atlas with no network, rendered by headless Chromium at 1440 px and 390 px. The screenshots led to two
  fixes: the open tab's count was white on white, and the tabs wrapped on a phone.

Undo: `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-releases1.sh`, then
`python3 deploy/mark_installed.py releases1 --rolled-back` and commit. `atlas/releases.json` can stay; nothing else
reads it.
