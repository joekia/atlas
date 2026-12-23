// The tabs at the top: each with its sign, its name, or both, as chosen in Settings. While Now playing is open they
// slide out of sight, and come back when the top of the window is pointed at.
//
// Read after library.js.
"use strict";

const TABS = { orbits: "rings", explore: "explore", albums: "albums", songs: "songs", artists: "artists", playlists: "playlists", favorites: "love", history: "before", wishlist: "want", inbox: "tray", roadmap: "flag" };
const TAB_LOOKS = [["both", "Icons and names"], ["icons", "Icons"], ["names", "Names"]];

const keptChoice = (name, or) => {
  try {
    return localStorage.getItem(name) || or;
  } catch (unused) {
    return or;
  }
};
let tabLook = TAB_LOOKS.some(([look]) => look === keptChoice("tabs")) ? keptChoice("tabs") : "both";
let tabsLeave = keptChoice("tabs-now", "leave") === "leave";

for (const [part, sign] of Object.entries(TABS)) {
  const tab = byId(`go-${part}`), name = tab.textContent;
  tab.innerHTML = `<svg width="16" height="16" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[sign]}</svg>`;
  tab.append(el("span", "tab-name", name));
}

function drawTabs() {
  const nav = byId("top").querySelector("nav");
  for (const [look] of TAB_LOOKS) nav.classList.toggle(`shows-${look}`, look === tabLook);
  // Without its name, a tab says it when it is pointed at.
  for (const tab of nav.children) {
    if (tabLook === "icons") tab.title = tab.querySelector(".tab-name").textContent;
    else tab.removeAttribute("title");
  }
  for (const key of byId("tabs-look").children) {
    key.classList.toggle("is-on", key.dataset.look === tabLook);
    key.setAttribute("aria-pressed", String(key.dataset.look === tabLook));
  }
}

byId("tabs-look").append(...TAB_LOOKS.map(([look, words]) => {
  const key = press("ma-btn", () => {
    tabLook = look;
    keepChoice("tabs", look);
    drawTabs();
  });
  key.dataset.look = look;
  key.textContent = words;
  return key;
}));
byId("tabs-look").after(switchRow("Hide on Now playing", tabsLeave, (on) => {
  tabsLeave = on;
  keepChoice("tabs-now", on ? "leave" : "stay");
  topRests();
}, "Point at the top of the window to bring them back."));
drawTabs();

// ---- Out of sight on Now playing

// How long the row stays once nobody points at it, in ms.
const TOP_STAYS = 1400;
let topTimer = 0;
let topPointed = false;

// It stays for as long as it is used, and when it has something to say.
const topIsNeeded = () => topPointed || byId("top").contains(document.activeElement) || !byId("no-line").hidden;

// Called when Now playing opens or closes, and when the pointer comes to the row or leaves it.
function topRests() {
  clearTimeout(topTimer);
  const leaves = tabsLeave && nowIsOpen();
  if (!leaves || topIsNeeded()) byId("page").classList.remove("is-top-away");
  if (leaves) topTimer = setTimeout(() => topIsNeeded() || !nowIsOpen() || byId("page").classList.add("is-top-away"), TOP_STAYS);
}

function topPoint(on) {
  if (on === topPointed) return;
  topPointed = on;
  topRests();
}
window.addEventListener("pointermove", (event) => topPoint(event.clientY < byId("top").offsetHeight + 6));
document.documentElement.addEventListener("pointerleave", () => topPoint(false));
byId("top").addEventListener("focusin", topRests);
byId("top").addEventListener("focusout", () => setTimeout(topRests));
// Lost and found connections show on it.
new MutationObserver(topRests).observe(byId("no-line"), { attributes: true, attributeFilter: ["hidden"] });
new MutationObserver(topRests).observe(byId("now"), { attributes: true, attributeFilter: ["hidden"] });
