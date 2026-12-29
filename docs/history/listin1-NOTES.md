# listin1: a whole list onto the wishlist (Dec 28, 2026)

Joey, for the run of Dec 28: a record-shop list, "Artist - Album" lines pasted or from a file, looked through before anything is
searched for, and albums that are here already skipped.

- Wishlist page, under the search: **Add a whole list**. Paste it or choose a file, press Look through it, untick what isn't wanted, Add.
- `list_read` in `server/atlas.py` reads one album to a line. It takes off a number or a bullet in front, and a year, a price or
  "(LP)" behind. A table with a line of names on top (a Discogs export: Artist, Title, Released) is read by its columns. The first 500 count.
- An "LP" without brackets stays in the title ("The Marshall Mathers LP" is one). MusicBrainz's suggestions sort that out.
- What is in the library or on the wishlist is greyed and never added. Lines without an artist and an album are named under the list.
- `POST api/wants` has two new actions. `read` {text} only answers: nothing is kept, nobody is asked. `list` {items, hold} adds them as
  typed, so Atlas looks for each on MusicBrainz and offers matches, as for "Add as is".
- With deepcrate on there are two keys: "deepcrate looks" and "I look myself" (`hold`). The toast has Undo for all of them.
- `typed_loop` now goes on until every typed item was looked up. It used to take 20 every ten minutes.
- Tests: "A whole list" in `tests/test_quickadd.py`.
