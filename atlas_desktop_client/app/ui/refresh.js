// The design refresh (Joey, Dec 29, 2026: "Can I get a separate branch going that is an option to toggle? It acts as a new launch
// and will have the design refresh"). Off until it is switched on in ATLAS Canary's Settings. Then every page loads
// refresh/look.css after its own stylesheets. With it off nothing of it is loaded.
//
// Read last in the head of each page, so that nothing is ever on show in the wrong look.
"use strict";

// What was chosen on this computer and kept (keepChoice in library.js), or `or` where nothing is kept or nothing can be.
const keptChoice = (name, or = null) => {
  try {
    return localStorage.getItem(name) || or;
  } catch (unused) {
    return or;
  }
};

const REFRESH = "design-refresh";
const refreshOn = keptChoice(REFRESH) === "on";
if (refreshOn) {
  const sheet = document.createElement("link");
  sheet.rel = "stylesheet";
  // With the number of the update, as the scripts and stylesheets of the page have it: an older one is never taken for it.
  sheet.href = `refresh/look.css${new URL(document.currentScript.src).search}`;
  sheet.setAttribute("blocking", "render");
  document.head.append(sheet);
  document.documentElement.classList.add("is-refresh");
  // A page comes in once. A stylesheet would play it again each time that Now playing or the Settings shut over it.
  document.addEventListener("animationend", ({ animationName, target }) => {
    if (/-(enter|reveal|arrive)$/.test(animationName) && target.closest("#view")) target.classList.add("has-come");
  });
}

// Opens the window's page anew in the other look, as when ATLAS is started. The song plays on: the engine is on the Rust side.
function setRefresh(on) {
  try {
    localStorage.setItem(REFRESH, on ? "on" : "off");
    sessionStorage.removeItem(MAP_OPENED);
  } catch (why) {
    note(`refresh: the look could not be changed. ${why}`);
    return;
  }
  location.reload();
}
// The mini player, which has a page of its own.
window.addEventListener("storage", (event) => {
  if (event.key === REFRESH) location.reload();
});
