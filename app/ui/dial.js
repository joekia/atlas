// The covers of ATLAS's own playlists, the Daily mix and On this day: the app's icon, large. Dots on an arc, a pointer, and in
// the middle the album it is at. It rests on one, then clicks on to the next. The numbers are docs/DIAL.md's, which the Mac and
// the iPhone draw by too. What the dots are is the Rust side's (engine/src/daily.rs, engine/src/history/this_day.rs).
//
// Nothing here may stutter while something heavy loads (Joey, Dec 31, 2026). So only turning, size and see-through move, which
// the graphics chip does by itself, a cover is ready before the pointer goes to it, and between two clicks nothing is drawn.
// Read after app.js and before library.js, whose functions it uses once things are on show.
"use strict";

// On a drawing of 880 x 880: the middle of the arc, how wide it is, where it begins and ends in degrees (0 is right, with the
// clock), how large a dot is, how many times that the one under the pointer is, and how large one without a cover is.
const DIAL = { size: 880, x: 440, y: 413.6, arc: 280, from: -214, to: 34, dot: 56, near: 1.75, bare: 34 };
// How long it rests and how long it moves, in ms, and how long it takes from the last one back to the first.
const DIAL_WAYS = { mix: { rests: 1200, moves: 500 }, thisday: { rests: 1600, moves: 700 } }, DIAL_BACK = 900;
// When it asks again after not one cover could be had.
const DIAL_LATER = 20000;
// The icon's own dots: how large each is, against its arc, and where. The pointer is at the largest, and those after it are hollow.
const DIAL_MARK = [[-225, .085], [-202, .095], [-176, .105], [-148, .11], [-119, .115], [-90, .12], [-61, .125], [-33, .18], [-5, .085], [20, .085], [45, .085]];

const dialTurn = (at, count) => DIAL.from + ((DIAL.to - DIAL.from) * at) / Math.max(1, count - 1);
const dialSpot = (degrees, far, x = DIAL.x, y = DIAL.y) => [x + far * Math.cos((degrees * Math.PI) / 180), y + far * Math.sin((degrees * Math.PI) / 180)].map((one) => Math.round(one * 100) / 100);

// What of it never moves: the arc, the dots without a cover, the frame with its corners, and the icon at the top right.
function dialStill(dots) {
  const [from, to] = [DIAL.from, DIAL.to].map((degrees) => dialSpot(degrees, DIAL.arc).join(" "));
  const round = (kind, [x, y], r) => `<circle class="${kind}" cx="${x}" cy="${y}" r="${r}"/>`;
  const bare = dots.map((dot, at) => (dot.cover ? "" : round(dot.heard ? "is-full" : "is-hollow", dialSpot(dialTurn(at, dots.length), DIAL.arc), DIAL.bare / 2)));
  const mark = DIAL_MARK.map(([degrees, size], at) => round(at < 8 ? "is-full" : "is-line", dialSpot(degrees, 40, 776, 86), 40 * size));
  return `<svg viewBox="0 0 ${DIAL.size} ${DIAL.size}" aria-hidden="true"><path class="dial-arc" d="M${from}A${DIAL.arc} ${DIAL.arc} 0 1 1 ${to}"/>${bare.join("")}`
    + `<path class="dial-frame" d="M34 34H846V846H34Z"/><path class="dial-ticks" d="M12 34H34V12M846 12V34H868M868 846H846V868M34 868V846H12"/>`
    + `${mark.join("")}<circle class="is-line" cx="776" cy="86" r="22"/><path class="is-line" d="M776 86L${dialSpot(-37, 17.6, 776, 86).join(" ")}"/></svg>`;
}

// "31 Dec", for a day as "2026-12-31".
const dialDate = (day) => `${Number(day.slice(8))} ${MONTHS_SHORT[Number(day.slice(5, 7)) - 1]}`;

// Where each of the two is, so that it goes on from there on another page. It counts only for the same dots.
const dialStood = new Map();

// The cover of `kind` ("mix" or "thisday"), as large as what it is put in. `day` is like "2026-12-31".
function dialCover(kind, dots, name, day) {
  const box = el("span", "dial-cover"), stops = dots.flatMap((dot, at) => (dot.cover ? [at] : [])), key = JSON.stringify(dots), stood = dialStood.get(kind);
  const side = (100 * Math.min(DIAL.dot, dots.length > 1 ? (0.55 * DIAL.arc * (((DIAL.to - DIAL.from) / (dots.length - 1)) * Math.PI)) / 180 : DIAL.dot) * DIAL.near) / DIAL.size;
  const own = (box.dial = { kind, dots, stops, key, box, seen: false, timer: 0, turn: 0, spots: new Map() });
  // Whoever wants less motion sees the first album, and the newest year. The others begin there.
  own.nth = !isCalm() && stood?.key === key ? stood.nth : kind === "thisday" ? stops.length - 1 : 0;
  box.setAttribute("aria-hidden", "true");
  box.innerHTML = `<span class="dial-light"></span>${dialStill(dots)}`;
  box.style.setProperty("--near", `${side}%`);
  for (const at of stops) {
    const spot = el("span", "dial-spot"), [x, y] = dialSpot(dialTurn(at, dots.length), DIAL.arc);
    Object.assign(spot.style, { left: `${(100 * x) / DIAL.size}%`, top: `${(100 * y) / DIAL.size}%` });
    spot.append(coverImage(dots[at].cover));
    own.spots.set(at, spot);
  }
  [own.light, own.middle, own.hand, own.said] = [box.firstChild, el("span", "dial-middle"), el("span", "dial-hand"), el("span", "dial-said")];
  own.hand.append(el("i"));
  box.append(...own.spots.values(), own.middle, ...(stops.length ? [own.hand] : []), el("span", "dial-date", dialDate(day)), own.said, el("span", "dial-name", name));
  if (!stops.length) {
    own.middle.append(el("span", "dial-day", Number(day.slice(8))));
    return box;
  }
  const { cover } = dots[stops[own.nth]];
  dialAt(own, own.nth, { picture: coverImage(cover) }, 0);
  dialFirstLight(own, cover);
  pageRead.then(() => dialEye.observe(box));
  return box;
}

// The first page may be drawn while the scripts after library.js are still being read: the light's is one of them, and those that
// say whether something lies over a cover.
const pageRead = new Promise((done) => (document.readyState === "loading" ? document.addEventListener("DOMContentLoaded", done, { once: true }) : done()));

const dialFirstLight = (own, cover) => Promise.all([coverColours([cover]), pageRead]).then(([colours]) => own.light.firstChild || dialLights(own, dialLight(colours), 600));

const dialLight = (colours) => (colours.read ? glow(shadesOf(colours).shines[0]) : null);

// One light goes while the other comes.
function dialLights(own, light, time) {
  const old = own.light.lastElementChild;
  own.light.replaceChildren(...[old, light].filter(Boolean));
  if (!time || isCalm()) return old?.remove();
  if (light) comeIn(light, time);
  if (old) old.animate([{ opacity: 1 }, { opacity: 0 }], { duration: time, easing: "ease-in", fill: "forwards" }).finished.catch(() => {}).then(() => old.remove());
}

// The pointer goes to the so-many-th cover, in so many ms.
function dialAt(own, nth, { picture, light }, time) {
  const { stops, dots, middle } = own, at = stops[nth], old = middle.lastElementChild;
  own.nth = nth;
  dialStood.set(own.kind, { key: own.key, nth });
  own.box.style.setProperty("--moves", `${time}ms`);
  own.hand.style.transform = `rotate(${dialTurn(at, dots.length)}deg)`;
  for (const [which, spot] of own.spots) spot.classList.toggle("is-near", which === at);
  middle.replaceChildren(...[old, picture].filter(Boolean));
  const said = () => (own.said.textContent = own.kind === "thisday" ? dots[at].year : `${String(at + 1).padStart(2, "0")} / ${dots.length}`);
  if (!time) return said();
  setTimeout(said, time / 2);
  const comes = comeIn(picture, time);
  Promise.resolve(comes.finished).catch(() => {}).then(() => picture.previousElementSibling?.remove());
  dialLights(own, light, time);
}

// The next one that can be had, read and ready to be drawn, or null when there is none.
async function dialNext({ dots, stops, nth }) {
  for (let step = 1; step < stops.length; step += 1) {
    const next = (nth + step) % stops.length, { cover } = dots[stops[next]], picture = coverImage(cover);
    picture.loading = "eager";
    const [there, colours] = await Promise.all([picture.decode().then(() => true, () => false), coverColours([cover])]);
    if (there) return { nth: next, picture, light: dialLight(colours) };
  }
  return null;
}

// It rests for so long, and goes on once the next one is ready.
function dialRests(own, long = DIAL_WAYS[own.kind].rests) {
  clearTimeout(own.timer);
  const turn = (own.turn += 1);
  if (!own.seen || document.hidden || isCalm() || own.stops.length < 2) return;
  // Something else lies over it: until that is gone nothing is read either.
  const under = () => smallsRest() || nowIsOpen();
  const comes = under() ? null : dialNext(own);
  own.timer = setTimeout(async () => {
    if (!comes || under()) return dialRests(own);
    const next = await comes;
    if (turn !== own.turn) return;
    if (!next) return dialRests(own, DIAL_LATER);
    const time = next.nth < own.nth ? DIAL_BACK : DIAL_WAYS[own.kind].moves;
    dialAt(own, next.nth, next, time);
    dialRests(own, time + DIAL_WAYS[own.kind].rests);
  }, long);
}

// Pictures that did not come are asked for again, on the covers in `within`.
function dialAgain(within) {
  for (const { dial: own } of within.querySelectorAll(".dial-cover")) {
    const { cover } = own.dots[own.stops[own.nth]] || {};
    for (const [at, spot] of own.spots) if (spot.querySelector(".is-missing")) spot.replaceChildren(coverImage(own.dots[at].cover));
    if (!own.middle.querySelector(".is-missing")) continue;
    own.middle.replaceChildren();
    dialAt(own, own.nth, { picture: coverImage(cover) }, 0);
    dialFirstLight(own, cover);
  }
}

const dialsSeen = new Set();
const dialEye = new IntersectionObserver((all) => {
  for (const { target, isIntersecting } of all) {
    target.dial.seen = isIntersecting;
    dialsSeen[isIntersecting ? "add" : "delete"](target.dial);
    dialRests(target.dial);
  }
}, { threshold: 0.2 });
document.addEventListener("visibilitychange", () => dialsSeen.forEach((own) => dialRests(own)));

// The cover as a key that opens the list it is the cover of.
function dialKey(kind, dots, name, day) {
  const key = press("dial-key", () => go({ kind }));
  key.append(dialCover(kind, dots, name, day));
  key.title = `Open ${name}`;
  key.setAttribute("aria-label", key.title);
  return key;
}

// ---- First in Playlists: "Made for you"

// The last answer about the mix, for its card there (explore.js).
let mixKnown = null;

// The part of the page that the two stand in. It is the same one for as long as the place is, and says what is known at once: the
// Daily mix takes its room from the start, and On this day comes in beside it.
function madeForYou(place) {
  if (!place.made) place.made = { part: el("section", "made"), cards: new Map(), told: "" };
  place.askedOn = today();
  dialAgain(place.made.part);
  fillMade(place.made);
  return place.made.part;
}

async function fillMade(own) {
  drawMade(own);
  // What this computer has of today's mix will do.
  const mix = mixKnown?.day === today() ? null : atHand({ kind: "explore" }, { day: today(), again: false }, null).then(({ page }) => (mixKnown = page), (why) => note(`daily mix: ${why}`));
  await Promise.all([mix?.then(() => drawMade(own)), askThisDay().catch((why) => note(`on this day: ${why}`))]);
  drawMade(own);
}

function drawMade(own) {
  const on = today(), mix = mixKnown?.day === on ? mixKnown : null, days = thisDayKnown?.today === on && thisDayKnown.years.length ? thisDayKnown : null;
  const cards = [];
  // While it is asked for, its room is kept. A library with no songs has none.
  if (!mix || mix.mix.length) cards.push(["mix", "Daily mix", mix?.dots || [], mix ? plural(mix.mix.length, "song", "songs") : ""]);
  if (days) cards.push(["thisday", "On this day", days.dots, thisDayFacts(days.years).join(" · ")]);
  const told = JSON.stringify([on, cards]);
  if (own.told === told) return;
  own.told = told;
  const grid = el("div", "grid"), were = own.cards;
  own.cards = new Map(cards.map(([kind, name, dots, facts]) => {
    const what = JSON.stringify([on, dots, facts]), was = were.get(kind);
    if (was?.what === what) return [kind, was];
    const card = press("card", () => go({ kind }));
    card.append(dialCover(kind, dots, name, on), el("span", "card-title", name), el("span", "small", facts));
    if (own.part.isConnected) comeIn(card);
    return [kind, { what, card }];
  }));
  grid.append(...[...own.cards.values()].map(({ card }) => card));
  own.part.replaceChildren(...(cards.length ? [kindHead("Made for you", "new every day"), grid] : []));
}

// ---- Small: round the cover of the song that plays

// How far a list of so many songs is, as one of the icon's eleven dots.
const dialPlace = (place, songs) => (songs > 1 ? Math.round((10 * place) / (songs - 1)) : 0);

// Puts it round the picture in `box`, with the pointer at this dot, or takes it away again (null).
function smallDial(box, at) {
  box.classList.toggle("is-dial", at !== null);
  let drawing = box.querySelector(":scope > .dial-small");
  if (at === null) return drawing?.remove();
  if (!drawing) {
    drawing = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    drawing.setAttribute("class", "dial-small");
    drawing.setAttribute("viewBox", "0 0 100 100");
    drawing.setAttribute("aria-hidden", "true");
    const dots = Array.from({ length: 11 }, (unused, nth) => { const [x, y] = dialSpot(dialTurn(nth, 11), 43, 50, 52); return `<circle cx="${x}" cy="${y}" r="3.4"/>`; });
    drawing.innerHTML = `${dots.join("")}<circle class="dial-ring" cx="50" cy="52" r="32.5"/><path class="dial-small-hand" d="M82 52H89"/>`;
    box.append(drawing);
  }
  drawing.querySelectorAll("circle:not(.dial-ring)").forEach((dot, nth) => (dot.setAttribute("class", nth === at ? "is-at" : nth < at ? "is-past" : "")));
  drawing.lastElementChild.style.transform = `rotate(${dialTurn(at, 11)}deg)`;
}

// The songs of the queue that are from where it was played, and which of them plays, when that is one of the two and the song is
// one of them. Else null: a song that autoplay lined up shows its own cover.
function dialOfQueue() {
  const song = queue.songs[queue.at];
  if (!song || partOf(song) !== "from" || !DIAL_WAYS[queue.from?.kind]) return null;
  const theirs = queue.songs.filter((one) => partOf(one) === "from");
  return dialPlace(theirs.indexOf(song), theirs.length);
}

// The player bar's cover. What plays on another device has no queue here (connect.js).
function drawDialOnBar() {
  smallDial(byId("open-now"), farHeld() ? null : dialOfQueue());
}
