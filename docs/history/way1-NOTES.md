# way1: from here to there (Atlas 0.6.64)

Idea 7 of the desktop app's `docs/IDEAS.md`: "Choose a first song and a last one, and ATLAS finds the way between them: each
step sounds a little more like the end." The app asks, Atlas answers, out of what AudioMuse heard.

- New: `server/atlas_way.py`, `GET` and `POST /api/way` (the shapes and the rules of the list are at the top of the file),
  and `tools/way_numbers.py`, which measures the rule. No new file on the NAS and no new right: it reads the `songs.npz` of
  Talk a vibe.
- Changed in `server/atlas_vibe.py`, and none of its answers: the songs can be read in without the model (`Vibe.sounds`), so the
  way needs no 350 MB; `Songs.known` says which songs AudioMuse has told all of; what makes two songs the same one is a
  function (`once`). A fingerprint in `songs.npz` that isn't a number counts as none. Before, one such song spoiled the
  average, and with it every answer.
- In memory: the one copy Talk a vibe has, about 115 MB for 20,000 songs, gone after 15 minutes of quiet. The way's own notes
  about them (`Ground`) are under 1 MB of numbers and hold no fingerprints.

## The rule

How far along a song is: where it falls on the line from the first to the last, 0 to 1. Songs come in that order only, so none
can come twice. That is not yet "a little more like the end": how far along is the likeness to the last less the likeness to the
first, and a song can rise in it by moving away from both. So there is a second rule: each song sounds more like the last one
than the song before it does (`Search.toward`). A way that was turned round went the other way, and there it is less like the
first. Of all ways like that the cheapest is found exactly (`road`), among 800 songs: first the ones nearest the line and as
many from all over, then twice the ones nearest to the middle of each step of the way so far. A step costs:

- its size to the eighth power, once it is larger than 1.1 times one to a neighbor (another artist's nearest song, as is usual
  here);
- how far along it goes at once, squared, so that nobody hears half the way in one step;
- a little for a song that is near to more songs than most are.

"step" in the answer is 0 for two songs as alike as neighbors usually are here, 1 for two that are no more alike than any two
picked at random. Over a half is a "jump". Neighbors count as .6 alike at least: in a library of five, any two would be neighbors.

## What was tried, with numbers

**On made-up libraries only.** Nothing in vibe1's notes or tools shows a way to read the real `songs.npz` from outside Atlas (only
the folders `py` and `vibe/model` are lent to tests), so it was not touched. Whether .5 is the right place for a jump, and how
often the same songs come, has to be looked at on the real one.

100 pairs by different artists, 15 songs a way. "Different" is how many different songs came for each place filled. "Steps
back" are the ones to a song that sounds less like the last one than the song before it does.

| 5,000 songs in 40 genres | largest step | ways with a jump | spread of the steps | most along in one step | steps back | the busiest song | different |
|---|---|---|---|---|---|---|---|
| at random | 1.00 | 100% | .14 | .63 | 46% | 3% of ways | .89 |
| straight line, nearest song to each point | .52 | 55% | .23 | .49 | 39% | 10% | .69 |
| shortest way over ten neighbors each | .25 | 4% | .18 | .34 | 9% | 10% | .68, but 3 to 10 songs |
| **Atlas** | **.24** | **6%** | **.11** | **.23** | **0** | **9%** | **.61** |

| largest step, ways with a jump | straight line | neighbors | Atlas |
|---|---|---|---|
| 20,000 songs in 40 genres | .45, 41% | .21, 1% (4 to 13 songs) | .19, 2% (one had only 10) |
| 5,000 songs in 40 genres, 30 a way | .56, 64% | as with 15 | .33, 18% (22 to 30 songs) |
| 400 songs in 40 genres | .88, 94% | .74, 81% (2 to 6 songs) | .80, 92% (3 to 15 songs) |
| around a ring | .25, 18% | .03, 0% (3 to 20 songs) | .05, 0% |
| two crowds, a thin chain between | .53, 51% | .32, 50% | .27, 5% |
| two crowds, nothing between | .54, 51% | no way for 51 of 100 | .55, 51%: the pairs in two crowds |

- **The first rule went only by how far along a song is.** By that measure no step went back, which it could not: the songs were
  sorted by it. Measured by likeness to the last song, 17 to 43% of its steps went back, in nearly every way. The second rule
  put that right. What it costs, with the same pairs: with 15 songs next to nothing in a library of 4,000 or more (largest step
  .24 instead of .21; one of 60 ways too short, or none), and fewer songs come again and again. With 30 songs, or in a library
  under 1,000, some ways have fewer songs than were asked for: of 60 pairs in one of 883, 4 with 15 songs and 23 with 30. "word"
  says so. A larger pool finds no more: there are none.
- **Also less like the first with each step** would hold in both directions. It made two to four times as many ways too short.
- **The straight line** goes through empty places. The song nearest to a point of it is nearest to nothing in particular, so a
  quarter to two fifths of its steps lead back.
- **The shortest way over neighbors** has small steps and as many songs as it likes. Nobody can ask it for 30, or for an hour.
- (The next four were measured before the second rule.) **Smaller is always better** (no "1.1 times a neighbor's"): the few
  songs with little of their own came in every way. The busiest in 15% of ways instead of 11%, .50 different instead of .57;
  around the ring 13% and .57 instead of 7% and .69.
- **No price on songs near to everything**: around the ring one was in 22% of the ways. A higher price than .3 made fewer different
  songs, not more: then the next few took their place.
- **The price of a step to the power 4** let one large step pass (13 to 15% of ways with a jump), 6 did in 8%, 8 in 3%.
- **An even way counted by the number of songs** (each one 1/14 or 1/59 along): the more songs were asked for, the larger the
  largest step got. Now going .07 along at once has one price, however many there are.
- What it does not do better than the straight line: the same songs still come a little more often. The good ways between two
  genres lead over the few songs that lie between them. In the library of 400 one song was in 42% of all ways, and over a thin
  chain between two crowds one in 46%.

## What was decided

- The two ends count for the rules: the second song is never by the artist of the first. Two of an album, the ends counted.
  When both ends are by one artist, the ones between are by others.
- Few by one artist: two, or a tenth of the way. That is a wish: twice as many, and then any number, before a way gets shorter.
- A jump says that a step is large, and no more. Not that nothing lies between its two songs: one may that isn't wanted, or that a
  rule keeps out, or that is left out because so many songs were asked for.
- After a song was taken out, the app sends what is left as "keep" and hears how large the step over its place is.
- Only when nothing at all is left between the two do the rules give way (a library by one artist), and "word" and "loose" say so.
- Over 15 minutes is a whole set, under 50 seconds is a scrap (Talk a vibe's numbers). The ends may be either: they were picked.
- A song AudioMuse hasn't listened to is refused as an end, by its name, and never used in between. Talk a vibe lets such a song
  sound like its album; here that would be a claim.
- With one step to change ("keep") the others stay as they are, also when the library was built again since.
- Tempo, key and loudness are not counted: they are not in `songs.npz`, and the fingerprints hear pace and weight.

On the NAS with two threads, 20,000 songs, while other things ran: an answer in 0.09 s, the longest 0.44 s (60 songs, or 90 minutes,
which looks up to four times). The first one after a quiet time has the songs to read in: 0.75 s and 0.45 s more. `GET api/way`
does that ahead.

To measure the real library, in Atlas's image as nas-check does it, with the folder `atlas/vibe` lent read-only as /vibe:
`python3 /src/tools/way_numbers.py /vibe/songs.npz 15 100`. It prints numbers and no names, and writes nothing.

Measured on the real library on Dec 24, 2026, before it was installed (4,776 songs, 60 pairs, 15 songs; the straight line in brackets):
largest step .14 (.37), a jump in none (27%), steps back none (36%), one song in 12% of the ways (10%), .72 different (.87), 0.08 s. With 30
songs, 40 pairs: .22 (.42), a jump in 8% (32%), 0.13 s. Of 120 pairs, 116 had all 15 songs and 109 all 30. The short ones lie between two
songs that sound nearly the same already. Five ways were read through by their names, and none had a song that stood out. Nobody has listened to one yet.

To undo: the rollback script of way1.
