// The screen after an update: what the release brought, over everything but the player bar. The words are in news.js,
// the drawings in news-drawings.js.
//
// It opens by itself once for each release: when ATLAS is opened, or when a release goes in, and only while nothing
// plays, is typed, dragged or asked. While a song plays the bar says that the release is in, and a square stays on the
// Settings key. Both wait while the window or its player bar is out of sight. It is counted as seen the moment it opens.
// The sound is never touched. It and the picture for the whole screen (room.js) are never there together: whichever is
// on show keeps the other away.
//
// Read after app.js and before library.js, which starts it.
"use strict";

// Where Show me can go.
const NEWS_PLACES = {
  orbits: () => go({ kind: "orbits" }),
  explore: () => go({ kind: "explore" }),
  thisday: () => showThisDay(),
  albums: () => go({ kind: "albums", order: "newest" }),
  songs: () => go({ kind: "songs", order: "title" }),
  artists: () => go({ kind: "artists" }),
  playlists: () => go({ kind: "playlists" }),
  favorites: () => go({ kind: "favorites" }),
  history: () => go({ kind: "history", words: "" }),
  library: () => go({ kind: "library" }),
  wishlist: () => go({ kind: "inbox", tab: "wanted" }),
  inbox: () => go({ kind: "inbox" }),
  now: () => nowIsOpen() || openNow(),
  song: () => yoursOnShow() || byId("toggle-yours").click(),
  settings: () => openSettings(),
};

const newsScreen = byId("news");
const newestNews = NEWS.length ? NEWS[0].release : 0;
// How long the screen takes to fade away, in ms, and a little more (news.css).
const NEWS_FADES = 500;
// How long the bar says that a release is in.
const NEWS_SAID = 8000;
// How long what is loved, and then its covers and their light, are waited for: longer where nobody pressed for it.
const NEWS_READY = { pressed: 1500, byItself: 6000 };

// The highest release that was shown, or null when none ever was. A page that takes this one's place is told it too
// (updates.js), so where nothing can be kept the screen still does not come back in the same run.
let newsSeen = (() => {
  let kept = null;
  try {
    kept = localStorage.getItem("news-seen");
  } catch (unused) {
    // Nothing can be kept here.
  }
  const known = [kept, cameFrom?.news?.seen].filter((one) => one !== null && one !== undefined && Number.isFinite(Number(one)));
  return known.length ? Math.max(...known.map(Number)) : null;
})();
// What is on show, the newest first, and which of them.
let newsOn = [];
let newsAt = 0;
// The last time it was asked for, while its covers are being fetched. A press takes the place of what was coming.
let newsComing = null;
// Set while it waits for the moment to open by itself.
let newsWait = 0;
let newsLeaves = 0;
let newsSaid = 0;
// What had the keyboard before it opened.
let newsFrom = null;

const newsIsOpen = () => newsScreen.classList.contains("is-open");
const newsUnseen = () => NEWS.filter((one) => one.release > (newsSeen ?? newestNews - 1));
// What a press on one of them in the list shows. Behind one that is new come the older ones that were missed too, for
// what is seen is kept as one number.
const newsFor = (one) => (newsUnseen().includes(one) ? newsUnseen().filter((other) => other.release <= one.release) : [one]);
// The map alone (H) has no player bar, and the picture for the whole screen lies over it.
const barOnShow = () => !byId("bar").hidden && !byId("page").classList.contains("map-only") && !roomIsOver();

function sawNews(release) {
  if (newsSeen !== null && release <= newsSeen) return;
  newsSeen = release;
  keepChoice("news-seen", String(release));
}

// What the page that takes this one's place has to know. `newest` is the newest release that this page has done
// with: shown, or said on the bar.
const newsKept = () => ({ seen: newsSeen, newest: newsWait || newsComing ? 0 : newestNews });

// True when this page brought a release that the page before it did not have.
const newsCameIn = newsUnseen().length > 0 && cameFrom?.news?.newest !== newestNews;

// ---- What it shows

const newsDay = (date) => new Date(`${date}T12:00`).toLocaleDateString("en-US", { year: "numeric", month: "short", day: "numeric" });

// Loved covers and songs for one release. Each starts at other covers, so that no two are lit alike.
function newsThings({ covers, songs }, release) {
  const from = covers.length ? (release * 5) % covers.length : 0;
  const mine = [...covers.slice(from), ...covers.slice(0, from)];
  const cover = (at) => {
    const picture = coverImage(mine[at % mine.length]);
    picture.loading = "eager";
    return picture;
  };
  return { covers: mine, songs, cover };
}

async function lightNews(light, covers) {
  const colours = await coverColours(covers);
  if (!colours.read) return;
  const { ground, lights } = shineOf(colours);
  light.style.backgroundColor = ground;
  light.append(...lights.slice(0, 3));
  light.classList.add("is-lit");
}

function newsThing(one, things) {
  const thing = el("article", "news-thing"), words = el("div", "news-words"), where = el("div", "news-where"), show = press("ma-btn", () => {
    shutNews();
    NEWS_PLACES[one.go]();
  });
  show.textContent = "Show me";
  where.append(el("p", "ma-label", "Where it is"), el("p", "body", one.where));
  // A long name is set smaller, and so is one with a long word in it: no word is broken (news.css).
  const name = el("h2", one.name.length > 26 ? "is-long" : "", one.name), face = getComputedStyle(document.documentElement).getPropertyValue("--font-display");
  name.style.setProperty("--widest", Math.max(...one.name.toUpperCase().split(/\s+/).map((word) => wideIn(face, 700, word))));
  words.append(name, el("p", "news-line", one.line), where, show);
  const drawing = el("div", "news-drawing");
  drawing.setAttribute("aria-hidden", "true");
  try {
    drawing.append(NEWS_DRAWINGS[one.drawing](things));
  } catch (why) {
    note(`news: the drawing for release ${one.release} failed. ${why}`);
  }
  thing.append(words, drawing);
  return thing;
}

// Along the bottom: what else went in, or the names when there is more than one. Then the keys.
function drawNewsFoot() {
  const several = newsOn.length > 1, fixed = newsOn[0].fixed, foot = [];
  if (several) {
    const names = el("div", "news-names");
    names.append(...newsOn.map((one, at) => {
      const name = press("news-name", () => turnNews(at));
      name.append(el("span", "ma-data", one.release), el("span", "", one.name));
      return name;
    }));
    foot.push(names);
  } else if (fixed.length) {
    const also = el("div", "news-also");
    also.append(el("p", "ma-label", "Also in it"), ...fixed.map((small) => el("p", "body", small)));
    foot.push(also);
  }
  const keys = el("div", "news-keys"), next = press("ma-btn is-on", nextNews);
  if (several) {
    const before = press("ma-btn", () => turnNews(newsAt - 1));
    before.textContent = "Back";
    keys.append(before);
  }
  keys.append(next);
  byId("news-foot").replaceChildren(...foot, keys);
  fadeNewsFoot();
}

// More names or small things than fit: they fade out at the end, and can be scrolled.
function fadeNewsFoot() {
  const row = newsScreen.querySelector(".news-names, .news-also");
  if (!row) return;
  row.classList.remove("is-more");
  const more = row.scrollWidth > row.clientWidth || row.scrollHeight > row.clientHeight;
  row.classList.toggle("is-more", more);
  // The names are keys, which Tab gets to. The small things are only words.
  if (more && row.matches(".news-also")) row.tabIndex = 0;
  else row.removeAttribute("tabindex");
}

function turnNews(to) {
  newsAt = Math.max(0, Math.min(newsOn.length - 1, to));
  const { release, date } = newsOn[newsAt], names = [...newsScreen.querySelectorAll(".news-name")];
  for (const kind of [".news-thing", ".news-light"]) {
    newsScreen.querySelectorAll(kind).forEach((one, at) => one.classList.toggle("is-on", at === newsAt));
  }
  names.forEach((name, at) => {
    name.classList.toggle("is-on", at === newsAt);
    if (at === newsAt) name.setAttribute("aria-current", "true");
    else name.removeAttribute("aria-current");
  });
  if (names.length) {
    const row = names[0].parentElement;
    // With one more to be seen on either side.
    const to = names[newsAt].offsetLeft - (row.clientWidth - names[newsAt].offsetWidth) / 2;
    row.classList.toggle("is-past", to > 0);
    row.scrollLeft = to;
  }
  byId("news-which").textContent = ["What's new", `Release ${release}`, ...(date ? [newsDay(date)] : [])].join("  //  ");
  const [before, next] = newsScreen.querySelectorAll(".news-keys > .ma-btn:not(:only-child)");
  newsScreen.querySelector(".news-keys > .is-on").textContent = newsAt === newsOn.length - 1 ? "Done" : "Next";
  if (!before) return;
  // A key that can't be pressed any more lets go of the keyboard. The one beside it takes it.
  if (!newsAt && document.activeElement === before) next.focus();
  before.disabled = !newsAt;
}

const nextNews = () => (newsAt === newsOn.length - 1 ? shutNews() : turnNews(newsAt + 1));

// ---- Open and shut

// What it would open over.
const newsUnder = () => [here, byId("settings").hidden, nowIsOpen()];

// Opens it with these releases. It is on show only once its covers and its light are there, so it looks again then, and
// hands back false when it would be in the way by now. One that was pressed for is dropped when the person has gone on
// to something else meanwhile.
async function openNews(list, byItself) {
  if (newsIsOpen()) return true;
  // Whoever presses for it is done with what they typed.
  if (!byItself && isTyping(document.activeElement)) document.activeElement.blur();
  const under = newsUnder();
  const mine = newsComing = {};
  const soon = (what, or) => Promise.race([what, new Promise((late) => setTimeout(late, NEWS_READY[byItself ? "byItself" : "pressed"], or))]);
  try {
    const loved = await soon(roadmapThings(), { covers: [], songs: [] }), lights = [], ready = [];
    const made = list.map((one) => {
      const things = newsThings(loved, one.release), light = el("div", "news-light"), thing = newsThing(one, things);
      lights.push(light);
      ready.push(lightNews(light, things.covers.slice(0, 4)), ...[...thing.querySelectorAll("img[src]")].map((picture) => picture.decode()));
      return thing;
    });
    await soon(Promise.allSettled(ready));
    if (newsComing !== mine) return true;
    if (byItself && !newsMayOpen()) return false;
    if (!byItself && (newsInTheWay() || newsUnder().some((one, at) => one !== under[at]))) {
      if (newsUnseen().length && !newsWait) markNews(true);
      return false;
    }
    byId("news-lights").replaceChildren(...lights);
    byId("news-things").replaceChildren(...made);
    showNews(list);
    return true;
  } finally {
    if (newsComing === mine) newsComing = null;
  }
}

function showNews(list) {
  newsOn = list;
  sawNews(list[0].release);
  // An older one from the list leaves the square for the newest.
  if (!newsUnseen().length) markNews(false);
  hideSaidNews();
  note(`news: shown, release ${list.map((one) => one.release).join(", ")}`);
  clearTimeout(newsLeaves);
  newsFrom = document.activeElement;
  // Nothing under it can be pressed or reached with Tab.
  byId("page").inert = true;
  newsScreen.inert = false;
  newsScreen.hidden = false;
  drawNewsFoot();
  turnNews(0);
  // Only what was once drawn without it fades in.
  newsScreen.getBoundingClientRect();
  newsScreen.classList.add("is-open");
  newsScreen.focus({ preventScroll: true });
  newsLeaves = setTimeout(restMap, NEWS_FADES + 200);
}

// The map rests once the screen is all over it, and goes on when it leaves (orbits.js).
const restMap = () => document.querySelector("atlas-orbits")?.measure();

function shutNews() {
  if (!newsIsOpen()) return;
  const held = document.activeElement;
  newsScreen.classList.remove("is-open");
  // It is still there while it fades. From here on it is in nobody's way.
  byId("page").inert = false;
  newsScreen.inert = true;
  // The keyboard goes back, unless it is on the player bar by now.
  if (held === document.body || newsScreen.contains(held)) {
    held.blur();
    if (newsFrom?.isConnected) newsFrom.focus({ preventScroll: true });
  }
  newsFrom = null;
  restMap();
  clearTimeout(newsLeaves);
  newsLeaves = setTimeout(() => {
    newsScreen.hidden = true;
    for (const part of ["news-lights", "news-things", "news-foot"]) byId(part).replaceChildren();
  }, NEWS_FADES);
}

// ---- The keys, while it is open
//
// Space and the keys with Command, Ctrl or Shift that steer the song go on to the player. The rest are for this screen,
// or for nothing: what is under it does not hear them.
window.addEventListener("keydown", (event) => {
  // A question over it has the keys to itself.
  if (!newsIsOpen() || byId("ask").open) return;
  const { key, target } = event, command = event.metaKey || event.ctrlKey, bare = !command && !event.altKey && !event.shiftKey;
  const slides = target.tagName === "INPUT", inBar = byId("bar").contains(target);
  const take = (act) => {
    event.preventDefault();
    event.stopPropagation();
    if (act && !event.repeat) act();
  };
  if (event.code === "Space" && bare) {
    // The key that has the keyboard is not pressed by it.
    if (newsScreen.contains(target)) newsScreen.focus({ preventScroll: true });
    return;
  }
  if (key === "Tab" || (inBar && key === "Escape" && byId("signal-path").open)) return;
  // Search and Settings are under it: it makes way for them.
  if ((command && ["f", "k", ","].includes(key.toLowerCase())) || (bare && key === "/")) return shutNews();
  if ((bare && key === "Escape") || (command && key === "[") || (event.altKey && key === "ArrowLeft")) return take(shutNews);
  if (command || (event.shiftKey && ["ArrowLeft", "ArrowRight"].includes(key))) return;
  if (bare && !slides && key === "ArrowRight") return take(() => turnNews(newsAt + 1));
  if (bare && !slides && key === "ArrowLeft") return take(() => turnNews(newsAt - 1));
  if (bare && key === "Enter" && (target === newsScreen || target === document.body)) return take(nextNews);
  event.stopPropagation();
}, true);

byId("news-shut").innerHTML = `<svg width="16" height="16" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.out}</svg>`;
byId("news-shut").addEventListener("click", shutNews);
window.addEventListener("resize", () => {
  if (!newsIsOpen()) return;
  fadeNewsFoot();
  turnNews(newsAt);
});

// What these keys of the bar bring up is under it, so it makes way. Where that is there already the key has done its
// work: it would put it away again.
const BAR_BRINGS = { "open-now": () => nowIsOpen(), "toggle-words": () => wordsOnShow(), "toggle-people": () => peopleOnShow(), "toggle-yours": () => yoursOnShow(), "toggle-queue": () => queueOnShow() };
byId("bar").addEventListener("click", (event) => {
  const key = event.target.closest("#open-now, .bar-link, .bar-side button");
  if (!key || !newsIsOpen()) return;
  shutNews();
  if (BAR_BRINGS[key.id]?.()) event.stopPropagation();
}, true);

// ---- While a song plays: a line on the bar, and a square on the Settings key

function markNews(on) {
  byId("go-settings").classList.toggle("has-news", on);
  sign("go-settings", "settings", on ? "Settings. There is something new" : "Settings");
}

function hideSaidNews() {
  clearInterval(newsSaid);
  byId("bar-news").classList.remove("is-on");
}

function sayNews() {
  const { release, name } = NEWS[0], line = byId("bar-news");
  markNews(true);
  byId("bar-news-said").textContent = `Release ${release} is in: ${name}`;
  note(`news: release ${release} is in. A song plays, so only the bar says so`);
  line.classList.add("is-on");
  // Only the time in which it can be read counts, and it stays while one of its keys is pointed at.
  let left = NEWS_SAID / 1000;
  clearInterval(newsSaid);
  newsSaid = setInterval(() => {
    if (!barOnShow() || watchIsOpen() || document.hidden || byId("bar-said").textContent || line.querySelector("button:is(:hover, :focus-visible)")) return;
    left -= 1;
    if (!left) hideSaidNews();
  }, 1000);
}

byId("bar-news-open").addEventListener("click", () => openNews(newsUnseen()));
buttonIcon(byId("bar-news-shut"), "out", "Close");
byId("bar-news-shut").addEventListener("click", hideSaidNews);

// ---- In Settings: open it again, or any release since the first

function drawNewsList() {
  byId("news-kept").hidden = !NEWS.length;
  byId("news-list").replaceChildren(...NEWS.map((one) => {
    const row = press("news-row", () => openNews(newsFor(one)));
    row.append(el("span", "ma-data", `Release ${one.release}`), el("span", "", one.name), el("span", "ma-data", one.date ? newsDay(one.date) : ""));
    return row;
  }));
}

byId("news-again").addEventListener("click", () => openNews(newsUnseen().length ? newsUnseen() : NEWS.slice(0, 1)));

// ---- The moment to open by itself

// Something is typed, asked or chosen, or the map or the picture for the whole screen has the window to itself.
const newsInTheWay = () => watchIsOpen() || byId("ask").open || isTyping(document.activeElement) || !barOnShow() || Boolean(document.querySelector("#page :is(.menu, .edit-menu, .picks):not([hidden])"));

// True when it would be seen, and in nobody's way: the library is on show, no song plays, and nothing is typed,
// dragged, asked or being changed. Whoever has just come back from the picture for the whole screen finds the page as
// it was first.
function newsMayOpen() {
  return !document.hidden && !byId("top").hidden && shown && playing.turn > 0 && !isGoing() && !newsInTheWay() && !changing && isQuiet() && !roomIsNear();
}

function waitForNews() {
  // The library is there first, for a moment.
  let calm = 0;
  newsWait = setInterval(async () => {
    // Some of what it looks at is in scripts that are read after this one.
    if (document.readyState === "loading") return;
    calm = newsMayOpen() ? calm + 1 : 0;
    const plays = !byId("top").hidden && playing.turn > 0 && isGoing();
    if (plays ? !barOnShow() : calm < 3) return;
    clearInterval(newsWait);
    newsWait = 0;
    if (!newsUnseen().length || newsIsOpen()) return;
    if (plays) sayNews();
    else if (!(await openNews(newsUnseen(), true))) waitForNews();
  }, 300);
}

// Called when every script has been read and the page is started.
function startNews() {
  drawNewsList();
  tauri.event.listen("open-settings", shutNews);
  if (!newsUnseen().length) return;
  // The first time only the newest is new. From here on none is left out.
  sawNews(newsUnseen().at(-1).release - 1);
  if (newsCameIn) waitForNews();
  // Only something small went in. The release was said before, and is still not seen.
  else markNews(true);
}
