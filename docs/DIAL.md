# The covers of ATLAS's own playlists

Joey, Dec 31, 2026: "an implementation of ANIMATED (.gif) playlist covers, like Apple Music's in house playlists" and "a custom cover similar to Apple Music's
but staying true to the design language of ATLAS", for the Daily mix and On this day. Of three drafts: "C looks good."

The cover is the app's own icon, large: dots on an arc round a ring, with a pointer. ATLAS draws it itself, on Windows (`app/ui/dial.js`, `dial.css`), Mac,
iPhone and iPad alike. No GIF is made or sent. Both apps draw it from the same answers and by the numbers below: change them here and in both.

## What it is drawn from

- `explore` tells `dots`: `[{cover, album}]`, the first 11 albums of the mix in the order of its songs, each once (`engine/src/daily.rs`).
- `this_day` tells `dots`: `[{year, cover, heard}]`, a dot for every year from the first one with listens to last year, oldest first
  (`engine/src/history/this_day.rs`). `heard` false: nothing was played on that date, a hollow dot. `heard` true and no `cover`: nothing of it is in the
  library, a small filled dot. The pointer passes both. With no cover in any year the middle shows the day of the month.

## The drawing, on 880 x 880

| Part | Where |
| --- | --- |
| Arc | centre (440, 413.6), radius 280, from 214 to -34 degrees (0 is right, against the clock), 3 wide, ink at 27% |
| Dots | on the arc, evenly from its start to its end. 56 across, or 0.55 of the way between two when there are many. The one under the pointer 1.75 times that |
| Hollow dot, small filled dot | 34 across |
| Middle | a round picture, 336 across, in a ring of radius 184, 8 wide, ink |
| Pointer | from radius 184 to 232, 10 wide, and a ring round the dot it is at |
| Glow | behind it all, the colour that stands out on the cover in the middle: a soft light of sigma 142, at 55% |
| Under the ring | "01 / 11", or the year. IBM Plex Mono, 30, middle at x 440, top at y 613 |
| Name | Agency FB Bold, 132, capitals, in the middle, top at y 690 |
| Date | "31 DEC", IBM Plex Mono, 24, at (66, 62) |
| Icon | the small dial, radius 40, at (776, 86) |
| Frame | a hairline 34 from the edge, ink at 24%, with ticks of 22 outwards at each corner |

No letter is smaller than 9 px, whatever the cover's size.

## How it moves

It rests on a cover, then clicks on to the next, and from the last back to the first. The pointer turns, the cover in the middle and the light change over.

- Daily mix: rests 1.2 s, moves 0.5 s. On this day: rests 1.6 s, moves 0.7 s. Back to the first takes 0.9 s. No bounce.
- It never stutters while something heavy loads (Joey, the same day, about another light: "it becomes very choppy"): the next cover is read and ready before
  the pointer goes, else it rests on. Only turning, size and see-through are moved, which the graphics chip does by itself. Between two clicks nothing is drawn.
- Out of sight, or with the window hidden, it rests.
- Asked for less motion it stands still: the Daily mix on its first album, On this day on the newest year that has a cover.

## Small: the player bar, and "From" in the queue

No words, no frame, no covers as dots: at that size they would be three pixels. The dots are the icon's own eleven, filled up to where the pointer is and
hollow after it. The pointer says how far the list is, round(10 x place / (songs - 1)), and the middle is the cover of the song that plays. A song that
autoplay lined up or that was added by hand shows its own cover, as everywhere.

## Where it stands

On Explore, on its own page, in the player bar and in the queue. Not in Playlists (Joey, Jan 1, 2027: "Keep these two out of playlists and only in explore."). On this day is not there on a date with nothing.
