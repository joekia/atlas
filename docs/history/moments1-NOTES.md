# moments1: moments (Atlas 0.6.57)

A key in the desktop app keeps the second a song is at. Atlas has all of them, so they are the same on every computer and
outlive the app. Idea 6 of the desktop app's `docs/IDEAS.md`. Atlas's own pages don't show them.

- New: `server/atlas_moments.py`, `GET` and `POST /api/moments`, and the file `atlas/moments.json`.
- Each person has their own list, by the name they sign in to Navidrome with (`who`), in capitals or not. A review found
  that whoever signed in next saw Joey's moments and could take them away for good. The name keeps the lists apart and
  protects nothing: Atlas has no sign-in. Somebody who is renamed in Navidrome starts a new list.
- A moment is an id the app makes, the song, the second with one decimal and when it was kept. Sent twice, it is one.
- What was taken away is remembered by its id, so a computer that was offline can't bring it back with its old list. To
  bring one back (an Undo), the app gives it a new id.
- A request counts whole or not at all. When one moment in it can't be right, the answer names its id, so the app can
  leave that one out and send the rest.
- A computer's clock may be ahead, by hours or by years: such a moment is kept as of now. At first one more than a day
  ahead was refused, and such a moment never reached the other computers.
- A second is checked against the end of the song (and one second more) when it is kept, not later: a shorter file put in
  its place doesn't take the moment away. The answer says how long the song is now (`seconds`), so that the app hears of
  it: Navidrome mostly keeps the id.
- The song: Navidrome's id, and path, names and recording id, as the playlist memory keeps them. Atlas brings those up to
  date every hour and with each moment that is added. When a song is gone and another album has the same recording, that copy
  stands in; it isn't kept as the song. Found with a real Navidrome: a file that was taken out for good and put back gets a
  new id there, and without this rule the moment would have stayed on the copy.
- When Navidrome's database can't be read, asking and adding answer 503 with why. Taking away works without it.
- Room for 50,000 moments, the ones taken away counted too. With 49,000 in 15,000 songs the file weighs 8 MB, and keeping
  one more took a quarter of a second on the NAS.
- Playlist memory: how it reads Navidrome's database is in two functions now (`reading`, `songs_in`), so both use the
  same. What it does hasn't changed.
- What it did: `docker logs ix-navidrome-atlas-1 | grep "moments:"`.
- To undo: the rollback script. The file stays and does no harm.
