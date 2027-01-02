// The grids of cards: albums, playlists, artists. A card is as wide with the queue open as with it shut, so nothing on
// a page gets another size when the queue comes or goes. With it shut the cards fill the row. Of the widths that do, the
// one that leaves the least room beside an open queue is taken.
//
// Read after app.js and before side.js.
"use strict";

// What an open queue takes of the width, with the gap beside it (app.css, player.css), and the gap between two cards.
const SIDE_TAKES = 364, CARD_GAP = 16;
const GRIDS = ".library:not([hidden]) :is(.grid, .artist-cards, .connected-cards, .wish-grid, .tray-cames-box, .pins)";
const GLIDE = { duration: 360, easing: "cubic-bezier(.3, 0, .1, 1)" };

// How wide a card is where there is this much room with the queue shut, and that much with it open. `least` is the
// narrowest one may be.
function cardWidth(shut, open, least) {
  let best = 0, left = Infinity;
  for (let many = Math.floor((shut + CARD_GAP) / (least + CARD_GAP)); many > 0; many -= 1) {
    const wide = (shut - (many - 1) * CARD_GAP) / many;
    if (best && wide > least * 1.4) break;
    const over = (open + CARD_GAP) % (wide + CARD_GAP);
    if (over < left - 1) [best, left] = [wide, over];
  }
  // A little less than would just fit, so that rounding never costs a card.
  return Math.floor((best || Math.min(shut, least)) * 32 - 1) / 32;
}

// What the library's scroll bar takes. Where it is always shown, a page that fits has none, but its cards are as wide.
let barTakes = 0;

function sizeCards() {
  const about = getComputedStyle(byId("page")), box = byId("library");
  if (!page.contains("is-in")) return;
  barTakes = Math.max(barTakes, box.offsetWidth - box.clientWidth);
  const shut = byId("page").clientWidth - parseFloat(about.paddingLeft) - parseFloat(about.paddingRight) - barTakes;
  const open = matchMedia("(max-width: 900px)").matches ? shut : shut - SIDE_TAKES;
  const between = (least, share, most) => Math.min(most, Math.max(least, shut * share));
  // Favorites has its albums in one of two columns, in a narrow place in one (favorites.css).
  const half = (room) => (room <= 680 ? room : (room - 36) / 2);
  for (const [name, wide] of [
    ["--card", cardWidth(shut, open, 150)],
    ["--card-small", cardWidth(shut, open, 112)],
    ["--card-artist", cardWidth(shut, open, between(140, 0.13, 185))],
    ["--card-half", cardWidth(half(shut), half(open), between(120, 0.14, 190))],
    ["--card-photo", cardWidth(shut, open, 206)],
    ["--card-wide", cardWidth(shut, open, 226)],
    ["--card-pin", cardWidth(shut, open, 330)],
  ]) byId("page").style.setProperty(name, `${wide}px`);
}
const roomForCards = new ResizeObserver(sizeCards);
roomForCards.observe(byId("page"));
roomForCards.observe(byId("library"));

// Does something that brings the queue in or takes it away. The cards beside it are at once in the rows they will be
// in, and glide there from where they were, while the queue slides. The card at the top of what is on show stays.
let gridsHeld = [];
function letGridsGo() {
  for (const grid of gridsHeld) {
    grid.style.gridTemplateColumns = "";
    for (const card of grid.children) for (const one of card.getAnimations()) if (one.id === "queue") one.cancel();
  }
  gridsHeld = [];
}

function glideCards(does) {
  const columns = (grid) => getComputedStyle(grid).gridTemplateColumns;
  const many = (template) => template.split(" ").length;
  // Pressed again while it slides, it turns round from where it is.
  const sliding = page.contains("queue-moves");
  letGridsGo();
  const grids = sliding || isCalm() || page.contains("on-map") ? [] : [...document.querySelectorAll(GRIDS)].filter((grid) => grid.offsetParent && grid.children.length);
  if (!grids.length) {
    page.add("queue-moves");
    does();
    return;
  }
  const cards = grids.flatMap((grid) => [...grid.children]), spot = (card) => card.getBoundingClientRect();
  const were = cards.map(spot), had = grids.map(columns), was = page.value, top = spot(scroller()).top;
  does();
  // Where everything ends up. Then back to how it was, with the cards in their new rows, and off it goes.
  const to = page.value, will = grids.map(columns);
  const fading = new Set();
  page.value = was;
  grids.forEach((grid, nth) => {
    const single = grid.classList.contains("one-row"), fewer = many(will[nth]) < many(had[nth]);
    // Of a single row, the cards there is no room for fade where they are while the queue comes over them. Those there is
    // room for now come in the same way.
    grid.style.gridTemplateColumns = single && fewer ? had[nth] : will[nth];
    if (single) {
      const [some, more] = [many(will[nth]), many(had[nth])].sort((one, other) => one - other);
      for (const card of [...grid.children].slice(some, more)) {
        fading.add(card);
        card.animate([{ opacity: fewer ? 1 : 0 }, { opacity: fewer ? 0 : 1 }], { ...GLIDE, fill: "forwards", id: "queue" });
      }
    }
  });
  gridsHeld = grids;
  const first = were.findIndex((rect) => rect.top >= top - 1);
  if (first >= 0 && scroller().scrollTop > 0) scroller().scrollTop += spot(cards[first]).top - were[first].top;
  page.value = to;
  page.add("queue-moves");
  const inSight = (rect) => rect.bottom > -200 && rect.top < innerHeight + 200;
  cards.map(spot).forEach((now, nth) => {
    const [x, y] = [were[nth].left - now.left, were[nth].top - now.top];
    if (!fading.has(cards[nth]) && (Math.abs(x) > 0.5 || Math.abs(y) > 0.5) && (inSight(were[nth]) || inSight(now))) cards[nth].animate([{ transform: `translate(${x}px, ${y}px)` }, { transform: "none" }], { ...GLIDE, id: "queue" });
  });
}

// Does something that gives the cards of a grid another size. Each goes to its new place from where it was, and as large as it was.
// Where the page gets too short for how far down it is, what stands around the grid glides with it.
function resizeCards(grid, does) {
  const box = scroller(), all = [...grid.children], spots = () => all.map((one) => one.getBoundingClientRect());
  for (let at = grid; at !== box; at = at.parentElement) all.push(...[...at.parentElement.children].filter((one) => one !== at));
  const were = spots();
  letGridsGo();
  for (const one of all) for (const move of one.getAnimations()) if (move.id === "size") move.cancel();
  does();
  box.scrollTop = Math.min(box.scrollTop, box.scrollHeight - box.clientHeight);
  if (isCalm()) return;
  const inSight = (rect) => rect.bottom > -200 && rect.top < innerHeight + 200;
  spots().forEach((now, nth) => {
    const was = were[nth], [x, y] = [was.left - now.left, was.top - now.top], larger = was.width / now.width;
    if (!now.width || !(inSight(was) || inSight(now)) || (Math.abs(x) < 0.5 && Math.abs(y) < 0.5 && Math.abs(larger - 1) < 0.001)) return;
    all[nth].animate([{ transform: `translate(${x}px, ${y}px) scale(${larger})`, transformOrigin: "0 0" }, { transform: "none", transformOrigin: "0 0" }], { ...GLIDE, id: "size" });
  });
}
