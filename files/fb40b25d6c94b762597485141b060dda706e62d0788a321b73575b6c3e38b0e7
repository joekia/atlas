// Updates: new pages while the app runs, and a new app for the next time it opens.
//
// The Rust side looks on GitHub, checks what it finds and fetches it. This page says how that stands in the
// settings, and picks the moment to change: not while something is typed, dragged or asked, and not in the
// middle of a press. The song plays on, because the engine is on the Rust side.
//
// Stylesheets are changed under what is on show. Anything more has the page load itself again: it first
// writes down where the person was, and the new page goes straight back there.
//
// This script is read first, in the page's head, so that it hears of an error in any of the others.
"use strict";

// True once something on this page failed before it had said that it works. Then it never says so, and the
// Rust side brings the pages before it back.
let pageBroke = false;
window.addEventListener("error", (event) => {
  // The web view calls it an error when a box changes size twice in one go. It is not one.
  if (!event.message.startsWith("ResizeObserver")) pageBroke = true;
});

// Where the person was, from the page before this one. Only a change of pages leaves it there.
const PLACE = "atlas-place";
const cameFrom = (() => {
  try {
    const kept = JSON.parse(sessionStorage.getItem(PLACE));
    sessionStorage.removeItem(PLACE);
    return kept;
  } catch (unused) {
    return null;
  }
})();
// The first box ("Starting") is not shown for the moment a change takes.
document.documentElement.classList.toggle("is-changing", Boolean(cameFrom));

// How updates stood when the Rust side last said.
let updates = null;
// When something was last pressed, typed, scrolled or dragged, and whether a button is held down now.
let touchedAt = -Infinity;
let pressed = false;
let changing = false;

for (const happening of ["pointerdown", "pointermove", "keydown", "wheel", "input"]) {
  window.addEventListener(happening, (event) => {
    // A pointer that only moves over the page is not doing anything.
    if (event.type !== "pointermove" || event.buttons) touchedAt = performance.now();
    // Nor is a button held down: it was let go where the page did not hear of it.
    else pressed = false;
    if (event.type === "pointerdown") pressed = true;
  }, { capture: true, passive: true });
}
for (const happening of ["pointerup", "pointercancel", "blur"]) {
  window.addEventListener(happening, () => (pressed = false), true);
}

// True when nobody would notice the page being changed. The screen after an update is counted as seen once it is on
// show (news-screen.js): it is left there until it is closed.
function isQuiet() {
  return byId("news").hidden && (document.hidden || (
    !pressed && performance.now() - touchedAt > 1500 && !isTyping(document.activeElement) && !byId("ask").open && !hubIsOpen() && !several.rows.size && !(barOnShow() && notesOpen.some((one) => one.clock || one.node.matches(".is-short")))
  ));
}

// True when the sound would not survive it: the web view's own player has the song, or one is being opened.
function soundIsOurs() {
  return playing.opening || (playing.by === "other" && playing.goes);
}

// What a place in the library needs to be gone to again: what it is, for the map where it was looked at from, and for a smart
// playlist its rules as they are on the page (smart.js).
const bare = ({ kind, id, tab, order, words, off, camera, draft, name, was, offered, folder }) => ({ kind, id, tab, order, words, off, camera, draft, name, was, offered, folder });

function keepPlace() {
  const root = byId("page").classList;
  const settings = !byId("settings").hidden;
  sessionStorage.setItem(PLACE, JSON.stringify({
    here: here && bare(here),
    // The box on show is the one that knows how far it is scrolled. The library under it is as it was left.
    scroll: settings ? scrolledTo : nowIsOpen() ? nowScrolledTo : scroller().scrollTop,
    trail: trail.map((was) => ({ place: bare(was.place), title: was.title, scroll: was.scroll })),
    settings: settings && settingsTab, now: nowIsOpen(), search: searchBox.value,
    looks: ["map-only", "map-queue", "queue-closed", "side-words", "side-people", "side-yours", "side-devices"].filter((look) => root.contains(look)),
    lines: linesSeen, noted: noted.slice(-200), news: newsKept(), notes: notesOpen.flatMap(({ node }) => node.notice || []),
  }));
}

// Called once someone is signed in. Goes back to where the page before this one was. False when there was
// no such page: the app has just been opened.
async function backToPlace() {
  // The Wishlist had a tab of its own before it moved into the Inbox, and the Roadmap before it moved into the Settings.
  for (const place of cameFrom ? [cameFrom.here, ...cameFrom.trail.map((one) => one.place)] : []) {
    if (place && place.kind === "wishlist") Object.assign(place, { kind: "inbox", tab: "wanted" });
    if (!place || place.kind !== "roadmap") continue;
    if (place === cameFrom.here && !cameFrom.settings) Object.assign(cameFrom, { settings: "Roadmap", scroll: 0 });
    place.kind = "library";
  }
  if (!cameFrom || !cameFrom.here || !places[cameFrom.here.kind]) {
    document.documentElement.classList.remove("is-changing");
    return false;
  }
  const was = cameFrom;
  trail.push(...was.trail.filter((one) => places[one.place.kind]).map((one) => ({ ...one, nodes: null })));
  byId("page").classList.add(...was.looks);
  const going = go(was.here, false);
  searchBox.value = was.search;
  if (was.settings) await openSettings(SETTINGS_TABS.includes(was.settings) ? was.settings : "Settings");
  if (was.now) openNow();
  document.documentElement.classList.remove("is-changing");
  await going;
  if (was.settings) scrolledTo = was.scroll;
  else if (was.now) nowScrolledTo = was.scroll;
  else scroller().scrollTop = was.scroll;
  // What was on show came from this computer's disk. Navidrome may know better by now.
  setTimeout(() => {
    if (here && samePlace(here, was.here)) refresh(true);
  }, 1500);
  return true;
}

// Puts new stylesheets in the place of the old ones. The old one goes when the new one has been read, so
// nothing is ever on show without its looks.
function changeSheets(names) {
  for (const name of names) {
    for (const old of document.querySelectorAll('link[rel="stylesheet"]')) {
      if (old.getAttribute("href").split("?")[0] !== name) continue;
      const fresh = old.cloneNode();
      fresh.href = `${name}?${Date.now()}`;
      fresh.addEventListener("load", () => {
        old.remove();
        // The map takes its colours and its room from the stylesheets.
        document.querySelector("atlas-orbits")?.measure();
        drawTime();
      });
      fresh.addEventListener("error", () => fresh.remove());
      old.after(fresh);
    }
  }
}

// Changes to the new pages, now.
async function takeUpdate() {
  changing = true;
  const what = updates?.newest?.title || "";
  try {
    const shown = await tauri.core.invoke("update_show");
    if (shown?.reload) {
      // The Rust side serves the new pages from here on, so this page has to go whatever happens.
      try {
        keepPlace();
      } catch (why) {
        note(`update: where you were could not be kept. ${why}`);
      }
      location.reload();
      return;
    }
    if (shown) {
      changeSheets(shown.sheets);
      saidUpdated(what);
    }
    drawUpdates(await tauri.core.invoke("update"));
  } catch (why) {
    note(`update: the new pages could not be shown. ${why}`);
  }
  changing = false;
}

setInterval(() => {
  if (updates?.state === "pages" && !changing && isQuiet() && !soundIsOurs() && !roomIsNear() && !watchIsOpen()) takeUpdate();
}, 500);

// Says on the bar that something has changed, for a few seconds.
function saidUpdated(what) {
  const words = what ? `Updated: ${what}` : "Updated";
  note(`update: ${words}`);
  if (byId("bar-said").textContent) return;
  said("bar-said", words, false);
  setTimeout(() => {
    if (byId("bar-said").textContent === words) said("bar-said", "", false);
  }, 6000);
}

function drawUpdates(told) {
  updates = told;
  const words = {
    source: "This copy runs from the source code. Its updates come with git pull.",
    key: "ATLAS gets no updates yet. It needs a GitHub key that can read joekia/atlas and nothing else.",
    fetching: "An update is coming in.",
    pages: "An update is here. It goes in when you pause for a moment.",
    building: "There is a new version of ATLAS. It comes in by itself once it is built.",
    app: "A new version is ready. It takes this one's place when you close ATLAS.",
    trouble: told.why,
    current: "Up to date.",
  };
  said("update-said", words[told.state] || "", told.state === "trouble");
  byId("update-last").textContent = told.last_time || "";
  byId("update-form").hidden = told.state !== "key" && !byId("update-form").dataset.open;
  byId("update-restart").hidden = told.state !== "app";
  byId("update-check").hidden = ["source", "key"].includes(told.state);
  drawUpdateNote();
  drawSettings();
}

function openKeyForm(open) {
  const form = byId("update-form");
  if (open) form.dataset.open = "yes";
  else delete form.dataset.open;
  byId("update-key").value = "";
  if (updates) drawUpdates(updates);
}

async function askUpdates() {
  try {
    drawUpdates(await tauri.core.invoke("update"));
  } catch (why) {
    said("update-said", String(why), true);
  }
}

// Called when every script has been read and the page is started.
function startUpdates() {
  byId("update-check").addEventListener("click", () => {
    // Every press is answered with the news of how updates stand. What is coming in already is not asked for again.
    if (updates?.state !== "fetching") said("update-said", "Asking GitHub.", false);
    tauri.core.invoke("update_check");
  });
  byId("update-restart").addEventListener("click", () => tauri.core.invoke("update_restart").catch((why) => said("update-said", String(why), true)));
  byId("update-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const key = byId("update-key").value;
    try {
      const told = await tauri.core.invoke("update_key", { key });
      openKeyForm(false);
      drawUpdates(told);
      setTimeout(askUpdates, 1500);
    } catch (why) {
      said("update-said", String(why), true);
    }
  });
  tauri.event.listen("update", (event) => drawUpdates(event.payload));
  askUpdates().then(() => {
    // A release has a screen of its own, or its own line on the bar.
    if (cameFrom && !newsCameIn) saidUpdated(updates?.on_show?.title);
  });
  // A moment for something to go wrong. Whatever does after this is a fault like any other.
  setTimeout(() => {
    if (!pageBroke) tauri.core.invoke("update_alive");
  }, 2000);
}
