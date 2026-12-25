// Drawings for the made-up releases (made-up-news.json), in the place of app/ui/news-drawings.js. They stand in for real
// ones: covers, lines and words, as large as a drawing gets.
"use strict";

function put(node, looks, ...inside) {
  for (const [name, value] of Object.entries(looks)) node.style.setProperty(name, value);
  node.append(...inside);
  return node;
}

const NEWS_DRAWINGS = {
  weeks({ cover }) {
    const bars = Array.from({ length: 112 }, (unused, at) => put(el("i"), { flex: "1", background: at === 47 ? "#fff" : "#ffffff9c", height: `${at < 17 ? 0 : Math.round(100 * Math.min(1, Math.exp(-((at - 47) ** 2) / 34) + 0.5 * Math.exp(-((at - 88) ** 2) / 60) + 0.1 * Math.abs(Math.sin(at * 1.9))))}%` }));
    const facts = [["First played", "Mar 9, 2019"], ["Since then", "212 times"], ["Then usually", "Half Light"]].map(([label, fact]) => put(el("div"), { "border-top": "1px solid #ffffff5c", "padding-top": "10px" },
      el("p", "ma-label", label), put(el("b"), { font: "700 clamp(24px, 2.4vw, 38px)/1.3 var(--font-display)", "text-transform": "uppercase" }, fact)));
    return put(el("div"), {},
      put(el("div"), { display: "flex", gap: "20px", "align-items": "end" }, put(cover(0), { width: "clamp(84px, 9.5vw, 150px)" }), put(el("div"), {}, put(el("b"), { font: "600 clamp(20px, 1.9vw, 30px)/1.3 var(--font-sans)" }, "Undertow"), el("p", "body", "Tall Houses · Paper Lanterns"))),
      put(el("div"), { display: "flex", "align-items": "end", gap: "2px", height: "clamp(90px, 18vh, 190px)", "margin-top": "34px", "border-bottom": "1px solid #ffffff73" }, ...bars),
      put(el("div"), { display: "grid", "grid-template-columns": "repeat(3, 1fr)", gap: "18px", "margin-top": "24px" }, ...facts));
  },
  days({ cover }) {
    return put(el("div"), {}, el("p", "ma-label", "December 22, in other years"), ...[[2025, 3, 41], [2024, 2, 23], [2023, 4, 96], [2022, 3, 182]].map(([year, covers, songs], row) => put(el("div"), { display: "grid", "grid-template-columns": "clamp(64px, 7vw, 112px) minmax(0, 1fr) auto", gap: "16px", "align-items": "center", padding: "clamp(6px, 1.4vh, 16px) 0", "border-top": "1px solid #ffffff5c", "margin-top": row ? "0" : "14px" },
      put(el("b"), { font: "700 clamp(30px, 3.4vw, 54px)/.9 var(--font-display)" }, String(year)),
      put(el("span"), { display: "flex", gap: "6px" }, ...Array.from({ length: covers }, (unused, at) => put(cover(row * 4 + at), { width: "clamp(38px, 4.2vw, 66px)" }))),
      el("span", "ma-data", `${songs} songs`))));
  },
  lists({ cover }) {
    return put(el("div"), { display: "grid", "grid-template-columns": "repeat(3, 1fr)", gap: "clamp(14px, 1.6vw, 26px)" }, ...[["Today", 12, 3], ["Yesterday", 41, 9], ["Sunday", 39, 9]].map(([when, songs, has]) => put(el("div"), { "border-top": "1px solid #ffffff5c", "padding-top": "12px" },
      el("p", "ma-label", when), put(el("b"), { display: "block", font: "700 clamp(26px, 2.6vw, 40px)/1 var(--font-display)", "text-transform": "uppercase", margin: "6px 0 14px" }, `${songs} songs`),
      put(el("div"), { display: "grid", "grid-template-columns": "repeat(3, 1fr)", gap: "5px" }, ...Array.from({ length: 9 }, (unused, at) => (at < has ? cover(at) : put(el("i"), { "aspect-ratio": "1", border: "1px dashed #ffffff6b" })))))));
  },
};
