// The drawings on the screen that opens after an update (news-screen.js): one for each release, in white lines and
// covers that are loved. news.js names them. The drawing for a release is added with that release, and its looks at the
// end of news.css.
//
// Each is a function that hands back one element. It is given `covers` (the ids of covers that are loved, another few
// first for each release; there may be none), `cover(at)` (one of them as a picture, or an empty square) and `songs`
// (loved songs). What is written into a drawing may not have a style= in it: the window's rules block that. Use
// `style.setProperty`. What moves as it comes in moves only under `.is-on`, and not where less motion is asked for.
//
// tools/check-pages.py reads the names: each stands at the start of its line, two spaces in.
"use strict";

const NEWS_DRAWINGS = {};
