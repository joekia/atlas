# quickadd1: the quick add page and matches for what was added as is (Dec 18, 2026)

Joey: "For ATLAS Web, I want the ability to create a shortcut to easily save songs from tiktok. Right now, my workflow
is take a screenshot, then navigate to atlas to add it to wishlist." He asked for two things:

1. "A quick, easy to use separate quick add page that just gives a prompt to add a song and loads songs, like wishlist
   but entirely within it's own page ... This page will not be reachable in the tile menu, just via a specific URL."
2. "A auto adjustment script for when a quick add happens and it is "Add as is", where there is no musicbrainz ID
   attached. This script will then check for the most likely on matches, and if it matches, suggest it under the
   orginial "wishlist" tab in the main page and separate dedicated page, so one click will auto assign it to the
   proper musicbrainz metadata."

## The page

`https://music.tail37e969.ts.net/atlas/add` (`app/add.html`, `app/js/add.js`; the build copies both into app6 with the
version on the script and the stylesheet). One column: Songs / Albums, the search (MusicBrainz, through
`api/mb/search`, as the main quick add), "Add as is", and under it what was added here with Atlas's matches.

- `?q=` fills the search and runs it. A link in it is taken out and kept on what gets added (`link`, shown as
  "TikTok ↗" on the Wishlist page). "Leave it out" drops it. `?link=` is a link alone, `?kind=album` opens on Albums.
- Atlas never fetches the link. Reading the song off a TikTok page would mean scraping TikTok; not built.
- Everything added here has source `quickadd` ("From quick add").

## The matcher

`typed_loop` in `server/atlas.py`. An item is typed when it has no MusicBrainz ID and `typed: true` (or the note
"Added as typed" from before quickadd1). One MusicBrainz search per item, through `mb_gate`, with Atlas's own
User-Agent:

- two parts ("A - B", or "B by A"): `(recording:(B) AND artist:(A)) OR (recording:(A) AND artist:(B))`, 50 results,
  since TikTok writes "Song - Artist" and the hint says "Artist - Song";
- one part: `recording:(…)`, 100 results (with `OR artist:(…)` every artist called Espresso crowded the songs out).

A result fits when its title (without the "(remastered)" / "(feat. …)" dressing) is one part and its lead artist the
other (3), or both are somewhere in the text (2), or, with one part, its title is all of it (1). A remix, live take,
mix, sped-up or slowed one (in the title or in MusicBrainz's note) never fits unless that was typed.

What came first on musicbrainz.org on Dec 18, and why the order is what it is:

| typed | before | after |
|---|---|---|
| Espresso - Sabrina Carpenter | Espresso (espressooooo version) | Espresso, Sabrina Carpenter, 2024 (the explicit original, on 73 releases) |
| Good Luck Babe | three covers (Sondre Lerche, VSQ, Postmodern Jukebox) | Chappell Roan's single (34 releases), then covers |
| Espresso | Fresh Espresso, 2009 | Sabrina Carpenter, TWICE, Kidz Bop |

So: exact title before a version, an artist in the library first, then the recording on the most releases, then the
earliest. MusicBrainz's own score is the same for all of them. `pick_release` (the album shown for a song, shared with
the main quick add) now puts a compilation after the single and reads "2024" as the end of 2024: "Bravo: The Hits
2024" had come before Chappell Roan's single.

Kept on the item as `match`: `{"at", "options": [{mbid, title, artist, album, rg, year, type, score, known}]}`, or
`{"at", "none": true}` (asked again in a week), `{"at", "error": true}` (in ten minutes; MusicBrainz's search
answered 503 to about half the searches that day), `{"no": true}` once Joey says none of them.

## One press

`POST api/wants`: `match {id, mbid}` (only one of the options Atlas suggested): the item takes the option's ID, title,
artist, album and year, the note "Matched on MusicBrainz", and keeps what was typed in `was`. If the song is on the
list already, the typed item folds into it. deepcrate's entry under the typed name goes (with a download still working
on it) and the item is sent again under its new name on the next pass. `unmatch {id}` is the toast's Undo.
`nomatch {id}` is None of these.

Shown on the Wishlist page (under the item; on a phone above its buttons) and on /add. A typed item reads as typed
("Espresso - Sabrina Carpenter", "A song, as you typed it") until it is matched.

## The iOS Shortcut

Shortcuts → + → name it "Add to Atlas":

1. Tap ⓘ → turn on Show in Share Sheet. The first action reads "Receive URLs and Text from Share Sheet"; set "If
   there's no input" to Ask For Text (so it also works from the Home Screen or the Action button).
2. Add "URL Encode" (Encode Shortcut Input).
3. Add "Text": `https://music.tail37e969.ts.net/atlas/add?q=` then the URL Encoded Text variable.
4. Add "Open URLs" (the Text).

In TikTok: Share → More (…) → Add to Atlas. The page opens with the video's link kept; type the sound's name (shown at
the bottom of the video) and tap the match, or Add as is. Tailscale has to be on, as for Atlas itself.

## quickadd2 (server 0.6.32, the same day)

On the live page, in WebKit, "Espresso - Sabrina Carpenter" found no song: the search box's own search (`mb_two_fields`
for songs, `mb_query` for albums) read "A - B" only as Artist - Title, so TikTok's order asked MusicBrainz for a song
called "Sabrina Carpenter" by an artist called "Espresso". Only Add as is, and then the matcher, would have got there.
Both now ask both ways round, and the cache key starts with "2|" so the "nothing" kept for 7 days isn't used again.

The same run answered "MusicBrainz is busy" twice before the results came (real 503s from musicbrainz.org, after the
server's own retry). quickadd3 (app 0.6.54): the page asks again by itself, three times, four seconds apart, with "Add
as is" there meanwhile.

## Tests

`tests/test_quickadd.py` (fake MusicBrainz, 68 checks): what was typed, the score, the queries, the ranking, the
matcher's states and timing, an item renamed while MusicBrainz is asked, the API actions and deepcrate's hand-off,
`/atlas/add` and its redirect, the page loading nothing from the internet. Browser run in WebKit at iPhone size against
an offline copy of Atlas with a fake MusicBrainz: share link → search → Add as is → match in seconds → Use this, and
the Wishlist page's row; no page wider than the screen.
