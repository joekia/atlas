# mbid1 (Dec 8): a MusicBrainz ID in the quick add

Joey pasted a MusicBrainz ID into "Add an album" and got "No album came back": the search only looked for names.
He asked: "Give an option to use the ID to search musicbrainz and populate the data."

## What it does now

Server 0.6.19, app 0.6.38.

- The quick add (home page and Wishlist) takes a MusicBrainz ID or a musicbrainz.org link. Atlas asks MusicBrainz for
  that one thing and shows it as the only result, with its title, artist, year, type and cover, ready to add.
- Under Albums an ID can be an album's (release group) or one pressing's (release). A pressing's ID gives its album,
  which is what the wishlist keeps. The ID in Joey's screenshot was a pressing of AUGUST by Lewis Del Mar.
- If the ID is another kind of thing than the tab (a song's ID under Albums), the page switches to the right tab.
- An ID MusicBrainz doesn't have says so. There is no "add as typed" row for an ID.
- MusicBrainz being busy is still reported as busy, not as "no such ID". Answers are kept a week, like searches.

## Where

- `server/atlas.py`: `mb_id_in`, `mb_by_id`, `mb_id_rows`, and `rec_row` / `artist_row` (the rows a search and a
  lookup share). `api_mb_search` answers `{"results": [], "is": "song"}` when the tab should change.
- `app/js/wish.js`: `isId()`, `setMode()`. `app/js/api.js`: `search()` passes `is` along.
- Tests: `tests/test_wishlist.py` ("A MusicBrainz ID in the quick add"), one check in `tests/test_lab.py`.

## mbid2: the same ID still came back empty

Checking mbid1 live, the ID from Joey's screenshot still gave nothing. Atlas keeps search answers for a week, and the
"nothing" from when he first typed that ID (as a name search, before mbid1) was kept under the same key. mbid2
(server 0.6.20) gives ID lookups their own key, so a kept name search can never answer for an ID.

## Undo

    sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-mbid2.sh
    sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-mbid1.sh
