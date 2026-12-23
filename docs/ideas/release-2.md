# Release 2: On this day

Idea 2 of [IDEAS.md](../IDEAS.md), on the branch `ideas/02-on-this-day`, which starts from release 1. Started Dec 23, 2026.

A card on Explore: what was played on today's date in other years. A row for each year, with who it was mostly, how much it was and a few covers. A press plays that day in the order it was heard.

## Steps

- [x] The day in other years, out of the listens (`engine/src/history/this_day.rs`), with tests against History's own page
- [x] Fast enough with 180,000 listens, measured: under 0.1 ms for a day once they are read, 33 ms to read them all the first time (a release build on the NAS, a made-up list)
- [x] The commands (`this_day` and `this_day_songs` in `app/src/main.rs`)
- [x] The card and its looks (`thisday.js`, `thisday.css`)
- [x] Another day by itself after midnight
- [x] The release on the update screen: its words, its drawing, Show me
- [x] Checks for all of it on the pages (`tools/pages/thisday-steps.js`), and the pictures looked at in four sizes
- [x] By the way: the engine's test of a song that is written while somebody signs out waits for the writing itself, not for 150 ms
- [x] Every check of the repo passes
- [x] Three reviewers looked at it (the numbers, how it behaves, how it looks). What they found is put right, each with a check that fails on the version before:
  - [x] "Mostly" only when it was more than half, and where two artists are level both are named
  - [x] Show me never says that there was nothing while Atlas is still asked for the rest
  - [x] New listens come in on Explore as on History, and where Back leads to it too
  - [x] A second press on More leads nowhere, another key in a row counts, a miss beside a key does nothing, and a day never takes the queue from what was started after it
  - [x] A new day that could not be had is asked for again, and the day turns softly, with the keyboard where it was
  - [x] Only the row that changed is drawn again, and covers that did not come are asked for again
  - [x] A row stays together in a very wide window, "and 6 more" is never cut, and the month on the drawing can be read in a small one
  - [x] A date without a midnight begins when the clocks go forward, for History too
  - [x] When Atlas is slow and then fails, History does not ask it all over again after the card did
  - [x] The engine's test of a song that is written while somebody signs out holds on a very busy NAS
  - [x] Every check of the repo passes again

## What was decided, and why

**Where it stands.** Under the daily mix, before the albums: both are of today. The page must not jump when the card comes, and Explore must not wait for it. So it is asked for two seconds after the library opened, before anybody goes to Explore, and what was known last is there at once. When it is not there by the time Explore is drawn, because the listens still have to come from Atlas, it goes to the end of the page instead, where it pushes nothing away. It stays there for as long as that page does. The next time it is under the mix. Whoever pressed Show me waits for it, so then it comes under the mix also when it is late.

**How many years.** Three, newest first, and a key for the rest. Three rows leave the first albums close by in a usual window. A fourth year is shown as well, because the key would take almost as much room as the row.

**A day** is the calendar day in the person's own zone as it was on that date, the same one History shows when the date is typed there. Days when the clocks change have 23 or 25 hours. Where they go forward at midnight, the day begins when they do. That was an hour too early east of Greenwich, in History as well, and is put right for both. It never was in New York, so the release says nothing of it. This year is not in it. On February 29 only years that had one are there, and nothing is borrowed for February 28 or March 1.

**A sitting that runs over midnight** is cut at midnight. What was heard at 11:50 PM belongs to that day, what was heard at 12:10 AM to the next. Only so do the numbers agree with History, and a press plays what the row counts.

**"41 listens", not "41 songs".** A song heard three times counts three times, as in History, and it is played three times, where it was heard. "Songs" would be another number than History's.

**Who it was.** One name with "Mostly" when more than half of the listens were that artist's. At exactly half another artist may have as many, and would not be named. Otherwise up to three names, most heard first, and how many more there were. Where there is no room the names are cut, and not how many more.

**Songs that are not in the library** count, as in History. Where there are some, the row says "140 in your library". A day with none of them here says so, has no play keys and can't be pressed.

**A press** anywhere in the row plays the day. Play Next and Play Last are always in sight, and the room around the keys does nothing: a near miss should not cost the queue. A press on the year opens History at that day. The queue says it is from that date in History, and leads back there. With shuffle on, a day is shuffled like everything else that is played.

**What came of a press** stands in that row for four seconds, where the numbers are, so the row keeps its height. The same key pressed again while the songs are being fetched is the same press. Another key in that row is another wish, and only that one counts. Whatever was started last plays: a day whose songs take a moment does not take the queue from the mix, an album or a song in the queue that was pressed after it. Next and Pause do not count as that. Rows that just came can't be pressed for half a second, and after More the keyboard is on the first new row, not on a key in it.

**With no connection** it comes out of what is kept, and only what is on this computer plays: "3 of 41 songs are on this computer." With nothing kept there is no card, and nothing is said about it. The reason is in the app's record.

**After midnight.** Every five seconds, and when the window comes back in sight, the page looks whether it is another day. If so, Explore asks again, the mix too. A page that Back leads to does not show yesterday's first. An answer that was asked for before midnight is asked for again. If today's takes longer than a second, yesterday's goes before it is there, and its room stays until then. The rows of one day go while those of the next come, and the card gets its new height in 0.4 seconds. A day that could not be had is asked for again every five seconds. Until the mix has answered, it may be a moment behind the card or ahead of it, because neither waits for the other. The keyboard stays in the card.

**New listens.** Atlas is asked for them when Explore is opened, at most once a minute as on History. An album that was added since would otherwise be "none in your library" until somebody opens History. While Atlas is still at it, it is asked again after eight seconds, a few times. Only the row that says something else is drawn again.

**In a wide window** the card is 1100 pixels wide at most. Wider, the year at the left and the covers at the right are no longer one row.

**The drawing** on the update screen is today's leaf of a calendar four times, with covers Joey loves. No years and no numbers: they would say something of real records that nobody checked.

**Show me** goes to Explore and to the card. On a date with nothing it says that, because otherwise it would lead to nothing. When the list that is kept ends before last year's day does, it waits for Atlas first. If Atlas is not done by then, it says that not all is here yet, and that goes when the card comes.
