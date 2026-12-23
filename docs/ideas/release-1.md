# Release 1: You and this song

Idea 1 of [IDEAS.md](../IDEAS.md), on the branch `ideas/01-you-and-this-song`. Started Dec 23, 2026.

A fourth key on the player bar. At the right of the window, for the song that plays: the day it was first played, how often since, the week it was played most, a bar for each stretch of time, and what often comes right after it.

## Steps

- [x] The facts of one song, out of the listens (`engine/src/history/song.rs`), with tests against History's own page
- [x] Fast enough with 180,000 listens, measured: 0.1 ms for a song once they are read, 1.5 ms for one that is not there, 33 ms to read them all the first time (a release build on the NAS, a made-up list)
- [x] The command (`song_past` in `app/src/main.rs`)
- [x] The place at the right learns a fourth thing, and the key gets a sign (`side.js`)
- [x] The page and its looks (`yours.js`, `yours.css`)
- [x] The release on the update screen: its words, its drawing, Show me
- [x] Checks for all of it on the pages, and the pictures looked at in four sizes
- [x] Every check of the repo passes
- [x] Three reviewers looked at it (the numbers, how it behaves, how it looks). What they found is put right, each with a check that fails on the version before:
  - [x] A song whose id is not in Atlas's list is found by its names, and copies of one song count as one
  - [x] The light, the name and the numbers are always those of the song that plays, also when a cover or an answer is slow
  - [x] A double click plays the song that was pressed, and the keyboard keeps its place
  - [x] What came of a press stands in the row that was pressed, in every window size
  - [x] With no listens at all it says so, and not that every song is new
  - [x] Nothing blinks when nothing changed, and the change to another song is soft
  - [x] The bar with the best week in it is white, as in the drawing
  - [x] Every check of the repo passes again

## What was decided, and why

**The count is History's.** It goes by the same song in the same list, so the two can never say different numbers. A song whose Navidrome id is not in the list is found by its artist and its title: the one on the same album, or else the one heard most. That is so for the second copy of a song, because Atlas gives all its listens to one copy, and for a file that got a new id. Words like "2011 Remaster" are left out of the title, as Atlas does it. Two different songs of one artist with the same title can't be told apart there, in Atlas neither. The number has the first time in it, so it says "times in all".

**The bars.** The shortest stretch that needs no more than 52 bars: days, weeks, months, quarters, years. More than that and a bar is thinner than its gap. Days are not in the idea. They are here because a song found last week would have one bar for all of it. The bar with the best week in it is white, and so is the small square beside that week. A week that lies in two bars makes both white. A bar is never wider than 24 pixels, or two of them would be the heaviest thing there.

**The week** is a calendar week, Sunday first, as History draws them. It is left out when the song was only ever heard in one week, or never twice in one: then it says nothing new. Of two weeks with as many, the later one.

**What often comes next.** The next listen of the same session, as History cuts them. It has to have come at least 3 times, and at least 1 in 10 of the times that something came after. So an evening on shuffle says nothing, and an album that is played in its order does. Up to three songs. The song itself played again does not count, nor another copy of it. Copies of a song that comes next are one song too. Songs outside the library only stand there when none in it comes often enough.

**The play that goes on now is not counted.** It is not in the listens yet, so nothing is said about it. A song with no listens says "You have not played this before." If ATLAS itself played it earlier and the listens have not come round yet, it says when that was, also when there was no connection. When Atlas has no listens at all, it says that and nothing of the song.

**New listens** come the way History gets them. Atlas is asked when the key is pressed, at most once a minute as on History, and after that every 15 minutes while songs go by. Not for each song.

**With no connection** it works from what is kept, and one small line says up to which day that goes. The window says already that there is no connection.

**A press.** For half a second after the rows changed they can't be pressed, so the second click of a double click does not play a song nobody chose. What came of a press stands in that row's second line for four seconds.

**From song to song** the old numbers go while the new ones come, and the coloured box changes its height in 0.4 seconds. For the same song only what changed is drawn again. Lines like "Getting what you listened to." stand in the same box.

**The looks.** The numbers stand in the light of the cover, as the numbers in History do, and the bars have the cover's colour. No other colour. The rows under it are History's too, but their two keys are always in sight.

**In a narrow window** it stands under the library, as the queue and the credits do. There the three numbers go beside each other, and pressing the key brings it into sight. The player bar closes up a little in windows up to 960 wide, or a fourth key would take the room of the wave.

**The drawing** on the update screen has no numbers and no title. Its covers are songs Joey loves, and a made-up number under one of them would say something false of it.

**Show me** opens it whatever plays. With nothing playing it says to play a song.
