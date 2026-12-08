# engartists1: artists' English names (Dec 7, 2026)

Joey: "Can we also do artist titles?" then "go ahead, as long as it won't break anything".

## What was there already

- Navidrome 0.65 has no bracket setting for artists (only AppendAlbumVersion and AppendSubtitle).
- MusicBrainz gives most non-Latin artists an English or romanized sort name. beets writes it (ARTISTSORT,
  ALBUMARTISTSORT, ARTISTS_SORT, ALBUMARTISTS_SORT) and Navidrome searches it, so clients already found
  草東沒有派對 by "No Party", Молчат Дома by "Molchat", 万能青年旅店 by "Omnipotent".
- Gap: 上山 (matched from Spotify) has no sort name. 18 of досвидошь's songs had none either.
- People are sorted "Last, First" ("Kitadani, Mitsuhiro").

## Decisions

- The English name is the sort name. Never the artist tag: beets would move folders ($albumartist is in the path),
  Navidrome would make a new artist and its stars would start over, and ListenBrainz scrobbles would stop matching.
- No sort field is in beets' path format, and Navidrome's artist ID doesn't use it, so nothing moves or re-IDs.
- Navidrome's PreferSortTags stays off (a TrueNAS app setting, outside releases).
- Atlas shows "Last, First" as "First Last". It shows an English name only for names that aren't in Latin letters.
- A credit with a MusicBrainz id matches by id, whatever spelling it uses; one without matches by name, the way
  Atlas groups artists. A joined single credit ("A feat. B") is never given A's sort name.
- On import, engtitles copies the library's English name to a new album by the same artist where it has none. It
  never guesses when two artists share a name (counted by MusicBrainz id).
- A MusicBrainz retag (Doctor's Preview retag) puts MusicBrainz's spelling back on that album. The sheet says so.

## What shipped

- plugins/engtitles.py: credits, artist_matches, set_artist_sort, known_sorts, fill_artist_sorts. The import
  stage now does both parts, each unable to stop an import. As-is imports write the sort tags too.
- doctor/atlas_beets.py: `artist NAME [--mbid] --english`. engtitles_mod loads the plugin module.
- doctor/library_doctor.py 2.17.0: artist_english, op artist_english (API answers with `artist`). A request with
  no English name is refused rather than read as "take it off".
- server/atlas.py 0.6.16: artist_english_names, english_name. Artist JSON has `en`, and artist rows have it as
  column 7 of `GET /api/lib`.
- App 0.6.25: English name under the artist's name, an English name button (non-Latin names, or ones that already
  have one), a sheet with Undo, search and the People, Library and Songs filters match it.

## Checks

- tests/beets/artist_english.sh (28 checks, real beets in Doctor's image), tests/test_serve.py (33),
  tests/test_english_api.py (12), tests/run.py, tools/nas-check.sh: all pass.
- My first nas-check run caught an edit that had deleted the plugin's MusicBrainz functions. They were restored
  from git before the release.
- Live after install: Atlas 0.6.16, Doctor 2.17.0, app 0.6.25. After a rebuild, 19 artists have an English name in
  `/api/lib`. A dry run (nothing stored) matched 上山 on 2 albums and 6 songs, 草東沒有派對 on 3 albums and 24 songs.
  Through Doctor's API, saving 草東沒有派對's current name answered "Nothing to change."; a request with no name and
  an unknown artist were refused. Nothing in the library was changed.
- The app's English-name logic matches the server's on 13 cases (node, deepcrate's image).
- Not checked: the page in a browser (the browser extension wasn't reachable), and Narjo or Feishin.
