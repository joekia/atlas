// The place at the right of the window. It has the queue, the lyrics, the credits, your past with the song or your devices
// in it, and the player bar has a key for each: one puts its own there, and pressed again puts back what was there before.
// In Now playing the lyrics stand large in the middle already, so there the queue makes room for them, and the others can
// stand beside them.
//
// It is all in classes of the page: `side-words` for the lyrics, `side-people` for the credits, `side-yours` for you and
// the song, `side-devices` for your devices (connect.js), none of them for the queue, and whether it is open, which the map
// keeps apart from the rest of the library (`map-queue`, `queue-closed`).
// `side-shut` is what comes of them.
"use strict";

// Whether it was open before something else came into it, and whether the lyrics, you and the song, and the devices were on
// show when it was last looked at.
let sideWasOpen = true;
let wordsWere = false;
let yoursWas = false;
let devicesWere = false;

// What it has in it: one of these, or "" for the queue.
const SIDES = ["words", "people", "yours", "devices"];
const inSide = () => SIDES.find((what) => page.contains(`side-${what}`)) || "";
const peopleOnShow = () => sideIsOpen() && inSide() === "people";
const yoursOnShow = () => sideIsOpen() && inSide() === "yours";
const queueOnShow = () => sideIsOpen() && !inSide();

function openSide(open) {
  if (page.contains("on-map")) page.toggle("map-queue", open);
  else page.toggle("queue-closed", !open);
}

function fillSide(what) {
  for (const one of SIDES) page.toggle(`side-${one}`, one === what);
}

// Puts the lyrics where they belong, and shows on the keys what is on show. Called whenever another part of the window
// comes on show.
function drawSide() {
  const words = byId("now-words"), to = byId(roomIsOpen() ? "room-words" : nowIsOpen() ? "now" : "words-box");
  const shut = !sideIsOpen() || (page.contains("side-words") && nowIsOpen());
  page.toggle("side-shut", shut);
  const lyrics = nowIsOpen() ? shut : wordsInSide();
  byId("toggle-words").setAttribute("aria-pressed", String(lyrics));
  sign("toggle-words", "lyrics", nowIsOpen() && lyrics ? "Show the queue beside the lyrics" : lyrics ? "Back to the queue" : nowIsOpen() ? "Lyrics with nothing beside them" : "Lyrics");
  // On Now playing the credits are in the menu with the three dots (dressed.js).
  byId("toggle-people").hidden = nowIsOpen();
  byId("toggle-people").setAttribute("aria-pressed", String(peopleOnShow()));
  sign("toggle-people", "credits", peopleOnShow() ? "Back to the queue" : "Who made this song");
  byId("toggle-yours").setAttribute("aria-pressed", String(yoursOnShow()));
  sign("toggle-yours", "yours", yoursOnShow() ? "Back to the queue" : "You and this song");
  byId("toggle-queue").setAttribute("aria-expanded", String(queueOnShow()));
  if (words.parentElement !== to) {
    // A box that is moved is scrolled back to its start.
    to.append(words);
    if (sungRows.length) followOn(true);
    settleSung();
  }
  // They were not followed while nobody saw them. Now playing draws them itself.
  const [were, are] = [wordsWere, wordsOnShow()];
  wordsWere = are;
  if (are && !were && !nowIsOpen()) {
    nowFor = current();
    drawNow();
  }
  if (peopleOnShow()) drawPeople();
  const came = yoursOnShow() && !yoursWas;
  yoursWas = yoursOnShow();
  if (yoursWas) drawYours(came);
  drawDevicesKey();
  const devicesAre = devicesOnShow(), cameToo = devicesAre && !devicesWere;
  devicesWere = devicesAre;
  if (cameToo) devicesCame();
}

// What a key does to it. It slides for its own keys. Another page, or these pages loaded again, find it where it is.
let sideMoves = 0;
function changeSide(does) {
  const opened = sideIsOpen() && !page.contains("side-shut");
  clearTimeout(sideMoves);
  sideMoves = setTimeout(() => {
    page.remove("queue-moves");
    letGridsGo();
  }, 500);
  glideCards(() => {
    does();
    drawSide();
  });
  if (page.contains("side-shut")) return;
  if (opened) comeIn(byId(`${inSide() || "queue"}-box`));
  // In a narrow window it is under the library.
  if (matchMedia("(max-width: 900px)").matches) byId("side").scrollIntoView({ block: "start", behavior: isCalm() ? "auto" : "smooth" });
}

// The key of the lyrics, of the credits, of you and the song, or of the devices.
function sideKey(key, what) {
  byId(key).addEventListener("click", () => changeSide(() => {
    if (byId(key).getAttribute("aria-pressed") === "true") {
      openSide((nowIsOpen() && what === "words") || sideWasOpen);
      fillSide("");
      return;
    }
    // From one to the other, what is put back stays the queue as it was.
    if (!inSide()) sideWasOpen = sideIsOpen();
    openSide(true);
    fillSide(what);
  }));
}

sign("toggle-queue", "queue", "Queue");
byId("toggle-queue").addEventListener("click", () => changeSide(() => {
  openSide(!queueOnShow());
  fillSide("");
}));
sideKey("toggle-words", "words");
sideKey("toggle-people", "people");
sideKey("toggle-yours", "yours");
sideKey("toggle-devices", "devices");
drawSide();
// The words get another height when the window or their place does. The line being sung stays where it belongs.
new ResizeObserver(settleSung).observe(byId("words"));
