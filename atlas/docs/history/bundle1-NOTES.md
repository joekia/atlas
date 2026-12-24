# bundle1: deleted downloads are his to find, and songs of one album are one import (Atlas 0.6.65, Inbox 2.15.0)

Joey, Dec 24: "clean it up so when a downloaded album that is on the wishlist gets deleted instead of imported, it moves it to
"Do it myself" instead of having deepcrate re-search. And can we bundle multiple song downloads that are under the same album as
one album import after some parsing?"

## Deleted instead of imported

What happened that morning: deepcrate had been switched off and was switched on again. Balu Brigada's "Sessions" and others had
come in once and had been deleted in the Inbox. Nothing on the wishlist item said so, their old downloads counted as "from
before", and Atlas had them searched for again. Joey deleted them a second time and took them off the wishlist by hand.

- `dc_sync` now writes it on the item: `hold` (his list) and `dropped` {task, at, mine}. It goes by the Inbox's trash, so it
  is there at the next look (every two minutes while something waits in the Inbox).
- One song deleted out of a folder counts for that song.
- Restore puts the item back with deepcrate. "Send to deepcrate" has another copy looked for.
- Found on the way: a song that came in a folder called "Disc 3" was called lost ("No files came through") while it sat in the
  Inbox. deepcrate gives the innermost folder, Doctor keeps it under the album's. `came_as` knows both.

## Songs of one album

Ten songs off "Drukqs" came from eight people, so they were eight folders with names like " drukQs (2001)", and one of them
held three folders that beets took for three albums. Now folders that hold a part of the same album, going by the tags, become
one folder "Artist - Album" before beets looks at them.

- A part: fewer songs than the tags say the album has, or up to six when they don't say.
- The same album: artist and album alike, with capitals, "(Disc 3)" and editions aside. "(Live)" and "(Instrumental)" are others.
- Never two copies of a song in one folder. The second copy stays a folder of its own.
- Take apart, on the folder's page, puts every song back where it came in, and Doctor leaves those folders alone from then on.
- A merge into an album he has takes the songs that are on that release and leaves the others in the Inbox. It used to refuse
  the whole folder for one odd song.

Undo the release: `rollback-bundle1.sh`. Folders that were put together stay together; items on his list stay there.
