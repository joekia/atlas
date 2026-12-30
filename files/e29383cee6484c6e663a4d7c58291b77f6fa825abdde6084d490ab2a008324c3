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

const NEWS_DRAWINGS = {
  // A cover, its weeks from the first until now, and the covers that come after it. The cover is a song somebody loves,
  // so there is no number here: a made-up one would say something false of it.
  yours({ cover }) {
    const most = 21, much = (at) => Math.exp(-((at - most) ** 2) / 26) * 0.78 + Math.exp(-((at - 49) ** 2) / 60) * 0.5 + 0.12 * Math.abs(Math.sin(at * 1.9 + 1));
    const drawing = el("div", "drawn-yours"), weeks = el("div", "drawn-weeks"), after = el("div", "drawn-after");
    weeks.append(...Array.from({ length: 64 }, (unused, at) => {
      const week = el("i", at === most ? "is-most" : "");
      week.style.setProperty("--much", at === most ? 1 : much(at).toFixed(3));
      week.style.setProperty("--at", at);
      if (at === most) week.append(el("span", "ma-label", "The week you played it most"));
      return week;
    }));
    const ends = el("div", "drawn-ends");
    ends.append(el("span", "ma-label", "First played"), el("span", "ma-label", "Now"));
    after.append(el("p", "ma-label", "Often right after it"), cover(1), cover(2), cover(3));
    drawing.append(cover(0), weeks, ends, after);
    return drawing;
  },
  // The same leaf of a calendar over and over, today's, each with some covers and a sign to play them. No years: nobody
  // says that these covers were played in one of them.
  thisday({ cover }) {
    const now = new Date(), drawing = el("div", "drawn-days"), of = (how) => now.toLocaleDateString("en-US", how);
    let next = 0;
    drawing.append(el("p", "ma-label", `Every ${of({ month: "long", day: "numeric" })}`), ...[4, 2, 3, 1].map((many, at) => {
      const row = el("div", "drawn-day"), leaf = el("span", "drawn-leaf"), some = el("span", "drawn-some");
      row.style.setProperty("--at", at);
      leaf.append(el("i", "", of({ month: "short" })), el("b", "", now.getDate()));
      some.append(...Array.from({ length: many }, () => cover(next++)));
      row.append(leaf, some);
      row.insertAdjacentHTML("beforeend", `<svg viewBox="0 0 14 14" aria-hidden="true">${SIGNS.play}</svg>`);
      return row;
    }));
    return drawing;
  },
};
