/* The page around the map in the Swift app. The map itself is today's, file for file (orbit-*.js, orbits.js and orbits.css
   from app/ui; a test compares them). Those files ask a few things of the page they stand in, by the names that they have
   there. Here they are asked of the app: `tell` reaches Map/MapModel.swift, and what the app says comes in by `mapHost`. */
"use strict";

const tell = async (what, more = null) => {
  let answer;
  try {
    answer = await webkit.messageHandlers.atlas.postMessage([what, JSON.stringify(more)]);
  } catch (why) {
    // (a refusal comes as an error, and the pages show it as words)
    throw why?.message ?? String(why);
  }
  return typeof answer === "string" ? JSON.parse(answer) : answer;
};
// (a cover's bytes come the way its picture does)
async function bytesOf(path) {
  const got = await fetch(mediaBase + path.replace(mediaBase, ""));
  if (!got.ok) throw await got.text();
  return got.arrayBuffer();
}
const tauri = { core: { invoke: (what, more) => what === "cover_bytes" ? bytesOf(more.path) : tell(what, more) } };

const byId = (id) => document.getElementById(id);
const mediaBase = "atlas://localhost";
const coverAddress = (id) => `/cover/${encodeURIComponent(id)}/400`;
const cameFrom = null;

function el(tag, className, text) {
  const made = document.createElement(tag);
  if (className) made.className = className;
  if (text !== undefined && text !== null) made.textContent = String(text);
  return made;
}
function press(className, onPress) {
  const made = el("button", className);
  made.type = "button";
  made.addEventListener("click", onPress);
  return made;
}
const plural = (count, one, many) => `${count} ${count === 1 ? one : many}`;
const clock = (seconds) => Number.isFinite(seconds) ? `${Math.floor(seconds / 60)}:${String(Math.floor(seconds) % 60).padStart(2, "0")}` : "unknown";
const isCalm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const isTyping = () => false;
function said(id, text, wrong) {
  byId(id).textContent = text;
  byId(id).classList.toggle("is-wrong", wrong);
}
const note = (text) => { tell("note", text).catch(() => {}); };

const SIGN_LINE = 'fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"';
const SIGNS = {
  playNext: `<path d="M1 5.5h5M1 9h12M1 12.5h12" ${SIGN_LINE}/><path d="M8 0v7l6-3.5z" fill="currentColor"/>`,
  playLast: `<path d="M1 1.5h12M1 5h12M1 8.5h5" ${SIGN_LINE}/><path d="M8 7v7l6-3.5z" fill="currentColor"/>`,
  rings: `<circle cx="7" cy="7" r="5.6" ${SIGN_LINE}/><circle cx="7" cy="7" r="2" ${SIGN_LINE}/><path d="M9.4 1.2h3.2v3.2H9.4z" fill="currentColor"/>`,
  genres: `<path d="M3 3.5 7 7l4.5-3M7 7l-2.5 4.5M7 7l4 3.5" fill="none" stroke="currentColor"/><path d="M1.7 2.2h2.6v2.6H1.7zM5.4 5.4h3.2v3.2H5.4zM10.4 2.9h2.2v2.2h-2.2zM3.4 10.4h2.2v2.2H3.4zM9.8 9.3h2.4v2.4H9.8z" fill="currentColor"/>`,
  years: `<path d="M1.5 3h11v9.5h-11zM1.5 6h11M4.5 1.2V3M9.5 1.2V3" ${SIGN_LINE}/>`,
  less: `<path d="M3 7h8" ${SIGN_LINE}/>`,
  more: `<path d="M3 7h8M7 3v8" ${SIGN_LINE}/>`,
  centre: `<path d="M7 1.5v2.2M7 10.3v2.2M1.5 7h2.2M10.3 7h2.2" ${SIGN_LINE}/><path d="M5.7 5.7h2.6v2.6H5.7z" fill="currentColor"/>`,
  hide: `<path d="M1 7c1.8-2.7 3.8-4 6-4s4.2 1.3 6 4c-1.8 2.7-3.8 4-6 4S2.8 9.7 1 7zM2.5 12.5l9-11" ${SIGN_LINE}/>`,
};
function buttonIcon(key, name, words) {
  key.dataset.sign = name;
  key.innerHTML = `<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[name]}</svg>`;
  key.setAttribute("aria-label", words);
  key.title = words;
}

// What goes wrong here is in the record, as in today's app.
addEventListener("error", (event) => note(`error: ${event.message} (${String(event.filename).split("/").pop()}:${event.lineno})`));
addEventListener("unhandledrejection", (event) => note(`error: ${event.reason}`));

// ---- What the app says

// The song that is on and whether it plays, whether Navidrome can be reached, and whether the map is on show.
let onSong = null, onGoes = false, lineUp = true, onShow = false;
const current = () => onSong && { id: onSong };
const isGoing = () => onGoes;
// Something lies over the whole window: a music video, or the picture for across the room.
let onCovered = false;
const roomIsOpen = () => false, watchIsOpen = () => onCovered;
// (whatever lies over the map: the app takes the whole page away then)
const newsIsOpen = () => !onShow;

const mapOf = () => document.querySelector("atlas-orbits");
let slides = 0;
const mapHost = {
  hears(song, goes, up) {
    [onSong, onGoes, lineUp] = [song, goes, up];
    mapHears();
  },
  covered(on) {
    onCovered = on;
    byId("watch").hidden = !on;
  },
  shows(on) {
    if (on === onShow) return;
    onShow = on;
    if (!on) mapOnly(false);
    mapOf()?.measure();
    if (!on) return;
    if (!shown) openMap();
    else if (here.stale) { here.stale = false; refresh(); }
    else if (here.saved && lineUp) refresh(true);
  },
  // `anew`: everything is to be drawn again, also when nothing changed.
  refresh(anew) {
    if (anew) here.marks = [];
    if (onShow) refresh(); else here.stale = true;
  },
  side(open, moves) {
    const page = byId("page").classList;
    if (moves) {
      clearTimeout(slides);
      page.add("queue-moves");
      slides = setTimeout(() => page.remove("queue-moves"), 500);
    }
    page.toggle("map-queue", open);
  },
  says(words, wrong) { said("library-said", words, wrong); },
  // A key that was pressed while something else had the keyboard, or a press beside the page, which runs the opening out.
  key(key) { document.dispatchEvent(new KeyboardEvent("keydown", { key, cancelable: true, bubbles: true })); },
};

// ---- What the map says

const go = (place) => { tell("go", place).catch(() => {}); };
const playSongs = (songs, at) => tell("play", { songs, at }).catch(() => false);
async function addToQueue(songs, next) {
  if (!await tell("add", { songs, next }).catch(() => false)) return false;
  said("library-said", `${plural(songs.length, "song", "songs")} added to the queue${next ? ", to play next" : ""}.`, false);
  return true;
}

/* How far the header and the bar are in sight. The opening writes it on the two that stand in for them (`usher`), and the
   body's class keeps them out of sight before it. The app's own do the same. */
let chromeWas = "";
function chrome() {
  const waits = document.body.classList.contains("map-opens"), top = byId("top").style;
  const far = waits ? 0 : top.opacity === "" ? 1 : Number(top.opacity), soft = !waits && top.opacity === "";
  const now = `${far} ${soft} ${waits}`;
  if (now === chromeWas) return;
  chromeWas = now;
  tell("chrome", { far, soft, waits }).catch(() => {});
}
new MutationObserver(chrome).observe(byId("top"), { attributes: true, attributeFilter: ["style"] });
new MutationObserver(chrome).observe(document.body, { attributes: true, attributeFilter: ["class"] });

let aloneWas = false;
new MutationObserver(() => {
  const alone = byId("page").classList.contains("map-only");
  if (alone !== aloneWas) tell("alone", aloneWas = alone).catch(() => {});
}).observe(byId("page"), { attributes: true, attributeFilter: ["class"] });
// The Mac's three buttons come back while the pointer is where the row would be.
let rowPointed = false;
const points = (on) => { if (on !== rowPointed) tell("pointed", rowPointed = on).catch(() => {}); };
addEventListener("pointermove", (event) => points(event.clientY < 64));
document.documentElement.addEventListener("pointerleave", () => points(false));
document.addEventListener("contextmenu", (event) => event.preventDefault());

// ---- The page: one place that is never left, only put out of sight. As `go` and `refresh` in library.js.

const here = { kind: "orbits", marks: [], empty: "", saved: false, stale: false }, trail = [], view = byId("view");
let shown = false, asks = false;
const waits = () => lineUp ? "Loading your library…" : "Opening saved copy.";

function put(made) {
  view.replaceChildren(...made.nodes);
  [here.marks, here.empty] = [made.marks, made.empty];
  said("library-said", made.empty, false);
}

async function openMap() {
  if (asks) return;
  asks = true;
  said("library-said", waits(), false);
  try {
    const made = await orbitPlace(here);
    here.saved = Boolean(made.saved);
    put(made);
    shown = true;
  } catch (why) {
    said("library-said", String(why), true);
    note(`page: go to orbits, and it failed: ${why}`);
    tell("failed").catch(() => {});
  } finally {
    asks = false;
  }
  if (shown && here.saved && lineUp) refresh(true);
}

async function refresh(quiet = false) {
  if (!shown) return openMap();
  if (asks) return;
  asks = true;
  if (!quiet) said("library-said", waits(), false);
  try {
    const made = await orbitPlace(here, [...here.marks]);
    here.saved = false;
    if (made) put(made); else said("library-said", here.empty, false);
  } catch (why) {
    // Nobody asked for what was asked behind a saved map: it stays, and the record has why.
    if (!(quiet && here.saved)) said("library-said", String(why), true);
    note(`page: asked again for orbits, and it failed: ${why}`);
    if (here.saved) setTimeout(() => here.saved && lineUp && onShow && refresh(true), 30000);
  } finally {
    asks = false;
  }
}

addEventListener("load", () => tell("ready").catch(() => {}));
