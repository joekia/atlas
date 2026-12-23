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
const NEWS = [];
