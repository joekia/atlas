# history1: the History page (Dec 10, 2026)

Atlas app 0.6.45 → 0.6.46. The server, Doctor and the Inbox are unchanged.

## What Joey asked

"Build a "History" tab that shows history of songs listened to, times listened to, and group them in listening
sessions. Make it like Spotify's history. Search bar can search via dates, times, names of songs, albums, and
artist"

## What was built

- A page at `#history`, in the menu among the black pages (after Lyrics), with the number of listens on its tile.
  The home page's listening chapter links to it ("See every listen"), and it links to Stats.
- Every listen, newest first. Each row: the time, the cover, the song, its artist and album, and how many times
  that song was played in all ("times listened to" could mean the time of each listen or the count, so both are
  there). A song in the library opens its album; one that isn't says so.
- Sessions: a new one starts after half an hour of silence, counted from the end of one song to the start of the
  next (so a long song doesn't end one). Each has its times, how many songs and how long it ran. A session sits under
  the day it began, also when it runs past midnight. One longer than 15 songs shows its last 10 and a button for
  the rest. On Dec 10: 181,756 listens in 11,670 sessions.
- 30 sessions are drawn at a time; more arrive as the end of the list comes into view (and a button does the same).
- One search box for names, dates and times, all of which have to match:
  - names: words found in the song, artist or album, English names included; "in quotes" keeps words together;
  - dates: `dec 9 2024`, `9 dec 2024`, `2024-12-09`, `12/9/2024`, `dec 2024`, `2024`, `today`, `yesterday`,
    `last friday`, `this week`, `last month`, `last year`; without a year (`dec 9`, `december`, `friday`) it means
    every year or every week; `since june 2024`, `before 2020`, `dec 1 to dec 9`;
  - times: `9pm` (that hour), `9:30pm` (ten minutes either side), `21:30`, `9pm to 11pm`, `9-11pm`, `after 9pm`.
- What it read as a date or a time shows as a chip under the box. Pressing a chip puts those words in quotes, so
  "may" the word and May the month can both be searched. A bare number is a year only if there are listens in it
  (so "1979" is a song), and short names alone (`dec`, `sun`) are words.
- A search shows the sessions the found listens were in, with "3 of 27 songs"; "Show the whole session" opens the
  rest, dimmed, around what was found.
- Nothing new on the server: it is all worked out in the browser from `GET api/listens`, which the app already
  loads. Times are in the time zone of the browser.

## Files

`app/js/history.js` (new), `app/css/atlas.css` (a History block at the end), `app/js/core.js` (the address, the
menu tile), `app/index.html` (the script, the heading while loading), `app/js/real.js` (loads it, and asks for the
listens straight away on a link to it), `app/js/lab.js` (the link), `tools/build.py` (the list, 0.6.46).

## Checked before installing

- `tests/history_search.js` (new, 41 checks: what is read as a name, a date or a time, and where sessions end),
  run with node in three time zones (Los Angeles, UTC, Tokyo). `tools/nas-check.sh` runs it from now on.
- `tests/test_lab.py` 95 passed (2 new: the page is registered everywhere a page has to be, and asks the NAS for
  nothing), `tests/run.py`, `test_lyrics.py`, `tools/nas-check.sh` (0 FAIL), both builds.
- In a headless browser against the live library, through the read-only preview: the page at 1440 and 390 px, ten
  searches (a name, `yesterday`, a day and an hour, `may`, `friday 9pm to 11pm`, a name and a year, nonsense,
  `last week`, `since december 1`, Chinese), a chip turned into words, an example pressed, a session opened whole,
  a long session's rest, and more sessions arriving at the end of the list.

## Good to know

- The headless browser runs in UTC, so its pictures show UTC times. A real browser shows local time.
- Not checked: the page in a real browser on a phone, and how the search feels while typing there.

## Checked after installing (Dec 10)

- Installed with the release path (`Done: history1`): Atlas app 0.6.46, server 0.6.25 and Doctor 2.19.2 answer.
- The page Atlas serves loads `real.js?v=0.6.46` and has History's heading for the loading screen; `js/history.js`,
  `js/core.js`, `js/real.js` and `css/atlas.css` as served are byte for byte the build's (sha256 compared).
- `GET api/listens` has 181,756 listens, 38,552 songs outside the library. Through the read-only preview the page
  draws them, and "radiohead last month after 9pm" finds 16 listens in 3 sessions on 3 days.
- Nothing in Atlas's log.
