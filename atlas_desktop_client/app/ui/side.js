// The place at the right of the window. It has the queue or the lyrics in it, and the player bar has a key for each: one
// puts the lyrics where the queue is, and the same key puts it back. In Now playing the lyrics stand large in the
// middle already, so there the queue makes room for them.
//
// It is all in classes of the page: `side-words` for the lyrics, and whether it is open, which the map keeps apart from
// the rest of the library (`map-queue`, `queue-closed`). `side-shut` is what comes of them.
"use strict";

// Whether it was open before the lyrics came into it, and whether the lyrics were on show when it was last looked at.
let sideWasOpen = true;
let wordsWere = false;

const queueOnShow = () => sideIsOpen() && !page.contains("side-words");

function openSide(open) {
  if (page.contains("on-map")) page.toggle("map-queue", open);
  else page.toggle("queue-closed", !open);
}

// Puts the lyrics where they belong, and shows on the keys what is on show. Called whenever another part of the window
// comes on show.
function drawSide() {
  const words = byId("now-words"), to = nowIsOpen() ? byId("now") : byId("words-box");
  page.toggle("side-shut", !sideIsOpen() || (page.contains("side-words") && nowIsOpen()));
  const [lyrics, theQueue] = [nowIsOpen() ? !queueOnShow() : wordsInSide(), queueOnShow()];
  byId("toggle-words").setAttribute("aria-pressed", String(lyrics));
  sign("toggle-words", "lyrics", nowIsOpen() && lyrics ? "Show the queue beside the lyrics" : lyrics ? "Back to the queue" : nowIsOpen() ? "Lyrics without the queue" : "Lyrics");
  byId("toggle-queue").setAttribute("aria-expanded", String(theQueue));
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
}

// What a key does to it. It slides for its own keys. Another page, or these pages loaded again, find it where it is.
let sideMoves = 0;
function changeSide(does) {
  const opened = sideIsOpen();
  page.add("queue-moves");
  clearTimeout(sideMoves);
  sideMoves = setTimeout(() => page.remove("queue-moves"), 500);
  does();
  drawSide();
  if (opened && sideIsOpen() && !nowIsOpen()) comeIn(byId(page.contains("side-words") ? "words-box" : "queue-box"));
  if (!opened && sideIsOpen() && matchMedia("(max-width: 900px)").matches) byId("side").scrollIntoView({ block: "start" });
}

sign("toggle-queue", "queue", "Queue");
byId("toggle-queue").addEventListener("click", () => changeSide(() => {
  openSide(!queueOnShow());
  page.remove("side-words");
}));
byId("toggle-words").addEventListener("click", () => changeSide(() => {
  if (byId("toggle-words").getAttribute("aria-pressed") === "true") {
    openSide(nowIsOpen() || sideWasOpen);
    page.remove("side-words");
  } else {
    sideWasOpen = sideIsOpen();
    openSide(true);
    page.add("side-words");
  }
}));
drawSide();
// The words get another height when the window or their place does. The line being sung stays where it belongs.
new ResizeObserver(settleSung).observe(byId("words"));
