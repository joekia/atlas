// What each release brought, the newest first. The screen that opens after an update shows it (news-screen.js), and
// Settings has the list.
//
// The list under these lines is plain JSON, so that tools/publish.py can read it. For each release:
//   "release"  its number
//   "date"     null until the day it goes out, then "2026-12-25"
//   "name"     the new thing, in a few words
//   "line"     what it does, in a sentence or two
//   "where"    where to find it, in one sentence
//   "go"       where Show me goes: a name in NEWS_PLACES (news-screen.js)
//   "drawing"  the picture of it: a name in NEWS_DRAWINGS (news-drawings.js)
//   "fixed"    the small things put right since the release before, or []
// tools/check-pages.py refuses an entry that is not whole (tools/check-news.py checks that it does).
const NEWS = [
  {
    "release": 2,
    "date": "2026-12-29",
    "name": "On this day",
    "line": "What you played on today's date in other years, a row for each. Press one to hear that day again, in the order you played it.",
    "where": "On Explore, under the daily mix. On a date with nothing it is not there.",
    "go": "thisday",
    "drawing": "thisday",
    "fixed": []
  },
  {
    "release": 1,
    "date": "2026-12-25",
    "name": "You and this song",
    "line": "The day you first played it, how many times in all, the week you played it most, and what you often play right after it.",
    "where": "A key at the end of the player bar, beside Lyrics and Credits.",
    "go": "song",
    "drawing": "yours",
    "fixed": []
  }
];
