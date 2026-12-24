// The place at the right of the window. It has the queue, the lyrics or the credits in it, and the player bar has a key
// for each: one puts its own there, and pressed again puts back what was there before. In Now playing the lyrics stand
// large in the middle already, so there the queue makes room for them, and the credits can stand beside them.
//
// It is all in classes of the page: `side-words` for the lyrics, `side-people` for the credits, neither for the queue,
// and whether it is open, which the map keeps apart from the rest of the library (`map-queue`, `queue-closed`).
// `side-shut` is what comes of them.
"use strict";

// Whether it was open before something else came into it, and whether the lyrics were on show when it was last looked at.
let sideWasOpen = true;
let wordsWere = false;

const peopleOnShow = () => sideIsOpen() && page.contains("side-people");
const queueOnShow = () => sideIsOpen() && !page.contains("side-words") && !page.contains("side-people");

function openSide(open) {
  if (page.contains("on-map")) page.toggle("map-queue", open);
  else page.toggle("queue-closed", !open);
}

// What it has in it: "words", "people", or "" for the queue.
function fillSide(what) {
  page.toggle("side-words", what === "words");
  page.toggle("side-people", what === "people");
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
  byId("toggle-people").setAttribute("aria-pressed", String(peopleOnShow()));
  sign("toggle-people", "credits", peopleOnShow() ? "Back to the queue" : "Who made this song");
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
  if (opened) comeIn(byId(page.contains("side-words") ? "words-box" : page.contains("side-people") ? "people-box" : "queue-box"));
  else if (matchMedia("(max-width: 900px)").matches) byId("side").scrollIntoView({ block: "start" });
}

// The key of the lyrics, or of the credits.
function sideKey(key, what) {
  byId(key).addEventListener("click", () => changeSide(() => {
    if (byId(key).getAttribute("aria-pressed") === "true") {
      openSide((nowIsOpen() && what === "words") || sideWasOpen);
      fillSide("");
      return;
    }
    // From one to the other, what is put back stays the queue as it was.
    if (!page.contains("side-words") && !page.contains("side-people")) sideWasOpen = sideIsOpen();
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
drawSide();
// The words get another height when the window or their place does. The line being sung stays where it belongs.
new ResizeObserver(settleSung).observe(byId("words"));
