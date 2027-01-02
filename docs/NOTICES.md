# Notifications

Dec 31, 2026 · Joey: "I want to design stackable notifications that appear in the bottom left. We already have update notifications, but I also want to
have notifications when something lands in my inbox. ... And maybe a notification hub in the top right next to history?" Drawn first, in
`hub/notifications-draft/`, and then: "Yes, build it".

On Windows it is `app/ui/notices.js` and `notices.css`. What is in the list, what is new and every word of it is `engine/src/notices.rs`, the same for
the Mac, the iPhone and the iPad. They show it by this page. Notes are inside the app only: nothing is pushed to a device.

## What the engine does

`notices {now, ahead, ready, running, open, kept}` answers `{new, waits, days, notes, waiting}`.

- Asked with the time in seconds, how far the clock here is ahead of UTC in minutes, the update that is ready (`{number, words}` or null), the one that
  runs, and the `ids` of the notes that stand. Every 30 seconds, and at once when an update is ready or the list is opened.
- With `kept: true` it answers at once with what is kept on this device, and asks nobody. That is the first question after a start, and the next one follows
  right behind it. Without it the list would be empty until Doctor, Atlas and Navidrome have answered, or for good without a connection.
- `new`: how many rows are new. `waits`: what waits for a press, now only the update. `days`: `[{name, rows}]`, the newest first.
- `notes`: what came since the last time, **told once**. The page shows those of the kinds that are chosen, the last one first, so that what came in is the
  lowest and the last to go. What stands open when a page is drawn anew is put back.
- `waiting`: the number for the Inbox's tab, or null when Doctor did not say. Nothing else needs to ask for it. When the Inbox's page counted after
  the question was sent, its number is the newer one.
- A row is `{ids, kind, title, more, when, new, album, sleeve}`, a note `{ids, kind, label, title, more, covers, album, sleeve, wants}`. `album` and the
  covers of `arrived` are albums in Navidrome; `sleeve` and the covers of `release` are MusicBrainz ids for `/sleeve/<id>`. `wants` is `{id, title, artist, wanted}` for a single release: what
  `want_add` takes, and its place on the wishlist or null.

`notices_tell {act, ids}`: `seen` with the ids, or `clear`. A list that was asked for before that answer came is an old one: show its notes, drop the
rest, and ask again.

| Kind | In the list | Where a press goes | Without a cover |
|---|---|---|---|
| `arrived` | "In Rainbows came in" | Inbox, Arrived | the sign for albums |
| `release` | "New from Tame Impala" | Inbox, Releases | the sign for albums |
| `waiting` | "3 albums wait to be imported" | Inbox, Waiting | the tray |
| `fixes` | "2 fixes are suggested" | Inbox, Fixes | a flag |
| `update` | "An update is available" | the update's panel | ATLAS's own sign |
| `updated` | "ATLAS was updated" | Settings, at the top | ATLAS's own sign |
| `album` | "Weezer has a new cover" | the album | the sign for albums |

- The first time, everything that is there already is known, and nothing of it is new.
- Kept for 30 days. More than three of a kind within 10 minutes of each other are one row.
- An album that came in waits for its place in Navidrome, and for the others that came in with it, 10 minutes at most. So what comes together is one note.
- Releases are told of only while it is known whose music is in the library. Else everybody who is a guest on a song would count.
- One that is more than a day old when it is first heard of is in the list, without a note. One that was undone leaves the list.
- `album` is what was done to an album from its settings (Jan 1, 2027; `engine/src/album.rs`). It has a note where it was pressed, one for each, whatever is
  chosen in Settings. On the other devices it is in the list, and not new. Its row and its note have `cover` too, the number of the cover it has now. The
  note has its line in parts, `says: {sign, before, name, after}`, and `undo`: the job `album_set_undo` takes back, or null.

## The notes

- At the bottom left, 24 from the edge and 8 above the player bar, 372 wide, 8 apart. The newest is the lowest, and what the player itself has to say
  is under them all. On the map they stand above its keys.
- **Three at most.** When a fourth comes, the oldest that leaves by itself goes at once. One of a kind that stands gets the new ones in it.
- The update waits until it is opened or sent away. One that tells of something stays 8 seconds, a short one 5. The line at its foot (2 px, full
  at first) runs out to the left. It stands still while the pointer or the keyboard is on any of them, and while nobody can see them: behind
  another window, under a video, with the map alone.
- The note that a release with a screen of its own is in ("New in ATLAS", its name, See it) is one of the 8-second ones.
- They come in with a fade (260 ms) from 14 px below, and the others move up in 320 ms, cubic-bezier(.22, .8, .24, 1). One that goes slides 56 px to the
  left and fades, 260 ms. With less motion asked for they are there and gone at once, and their time still runs.
- One that left by itself is still new in the list. One that was pressed or sent away was seen.
- Songs that are picked have their bar above the notes.

**A note:** at least 68 high. The cover 44 by 44; the label (Plex Mono 10, grey), the name (Plex Sans 600, 14/20) and a line of facts (12/16, grey); one
key of its own; a cross. Several things have the newest three covers, 30 px each and 7 px apart, the newest on top. Behind it lies the colour of the cover, 26%,
gone at 62% of the way. Its key: Play for one album that came in (the whole album, and the note stays), the bookmark for one release (on the wishlist and
off it), See it for the update, and Show for the rest. A press anywhere else on it goes where the thing is.

**A short one:** one line, 46 high: a sign, the song's name in 600, what was done, and Undo. This is the note of the swipes (`docs/SWIPES.md`). A second one
about the same song takes the first one's place. What was done to an album is told in one too: the sign, the album's name in 600, what was done, and
Undo (which the album's settings have for 14 days). Without an Undo (a moving cover that is ready, something that did not work) its key is Show, and it stays 8 seconds.

**One that waits, and then says what came of it** (Jan 2, 2027, "Play there"; `playThere` in `app/ui/there.js`): "Starting on **Kitchen**" has no line and no key,
and stays until the answer is there. Then the same note says "**Modal Soul** plays on Kitchen", with Control it, for 5 seconds, or in red why not, in as many lines
as it takes, for 8. The words change with a fade and the width with them (260 ms); the note does not leave and come again. It is as wide as its words, 372 at least and
half the window or 580 at most. When there is too little room the device's name is cut first, and the song's from 62% of the line. A second one for the same device takes the
first one's place, and what came of the first is not told any more.

## The list

- A bell between History and Settings. A white square at its corner (9 px) says that something in it is new. It goes when the list is opened.
- It opens 10 under the bell, in line with the last key, 392 wide and as high as it needs, down to 12 above the player bar. On the iPhone it is a sheet.
- "Notifications", how many are new, Clear. Then "Waits for you", and then the days: Today, Yesterday, The last 7 days, Earlier. Under it: "Kept for 30 days.
  What may send a note is chosen in Settings." Empty it says "No notifications".
- What was new when it was opened keeps its square until it is shut. Then `seen` is told.
- It is drawn anew only when something in it changed, and the keyboard stays on its row.
- A press beside it, Escape or the bell shuts it. Clear empties the days; what waits for a press goes on waiting.

## Settings

"Notifications", "What pops up": "At the bottom left. Everything is in the list behind the bell." Any of **Arrived**, **New releases**, **Waiting** and **Fixes**; as it comes
only Arrived, by Joey's word. Kept as `notices-pop`: the kinds with commas between them, or `none`. The update and the short notes are always shown.

## Not as in the drawing

- No pile of "more wait" behind three: only the update waits, so there are never more.
- No note for a lost connection: the top of the window says it already.
