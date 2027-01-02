// The Inbox tab: all that is new, on one page with five names. What waits to be imported, what is wrong with the music that
// is here, what you want and what of it is on its way, what your artists put out, and what came in.
//
// It comes from three places, each told by the Rust side: the Inbox with what is on its way (engine/src/inbox.rs), what
// Doctor found (fixes.rs), and the wishlist with the releases (wishes.rs). Only what the open tab shows is asked for, now
// and then for as long as it is on show, and it changes in place. The cards and rows are those of inbox.js, wishes.js and
// fixes.js. Read after them.
"use strict";

// The tabs, and what each one shows. The first of those is waited for when the page opens.
const BOX_TABS = { waiting: "Waiting", fixes: "Fixes", wanted: "Wanted", releases: "Releases", arrived: "Arrived" };
const BOX_FROM = { waiting: ["inbox"], fixes: ["fixes"], wanted: ["wishes", "inbox"], releases: ["wishes"], arrived: ["wishes", "inbox"] };
const BOX_ASKS = {
  inbox: (have) => tauri.core.invoke("inbox", { ...trayClock(), have }),
  fixes: (have) => tauri.core.invoke("fixes", { ...trayClock(), have }),
  wishes: askWishes,
};

// The tab that was open last is open the next time, also after the app was shut. When something waits, that comes first.
let boxTab = keptChoice("inbox-tab", "waiting");
// The pages that are open, by their places, and the one that was asked for last.
const boxes = new WeakMap();
let boxOn = null;

// ---- The tabs

// The line at the top of a tab: what there is, in short words, and a key at the right.
function slimLine(...keys) {
  const line = el("div", "box-slim"), told = el("p", "ma-data"), right = el("div", "line");
  right.append(...keys);
  line.append(told, right);
  return { line, told };
}

// What is on a tab, drawn anew when it is another than before. With `quiet` it stays as it is, with what was pressed on it
// and the way back, for as long as the tab is open: once it was left (`settle`), it is drawn.
function drawsOnce() {
  let drawn = {};
  const late = new Set();
  const draw = (name, what, how, quiet) => {
    const now = JSON.stringify(what);
    if (drawn[name] === now) return;
    drawn[name] = now;
    if (quiet) {
      late.add(name);
    } else {
      late.delete(name);
      how();
    }
  };
  const settle = () => {
    for (const name of late) delete drawn[name];
    late.clear();
  };
  return { draw, settle, forget: () => (drawn = {}) };
}

// What waits to be imported, with the last searches under it. `toWanted` opens the tab with what is on its way.
function waitingTab(toWanted) {
  const panel = el("div", "tray-panel is-waiting"), nothing = el("p", "body tray-nothing"), soulseek = el("p", "small"), line = el("p", "small"), bundles = el("div", "tray-bundles-box"), box = el("div", "tray-waiting-box");
  const searches = trayPart("tray-searches", "Searches"), forgetting = el("p", "small");
  let ready = [];
  const all = trayKey("Import", () => trayDoes(all, line, () => trayTell({ act: "ready", keys: ready }))), slim = slimLine(all);
  const on = press("link", toWanted), words = el("span");
  let about = "";
  slim.told.append(words, on);
  const forget = trayKey("Clear all", () => trayDoes(forget, forgetting, () => tauri.core.invoke("soulseek_clear", { what: "searches" })));
  searches.keys.append(forget);
  searches.head.after(forgetting);
  for (const said of [line, forgetting]) tellText(said, "");
  panel.append(slim.line, line, nothing, bundles, box, searches.part, soulseek);
  const tell = ({ inbox: { page } }) => {
    if (!page) return;
    // When one of the two does not answer, what it said last stays. That nothing is known is not that there is nothing.
    const doctor = !page.inbox_why, atlas = !page.soulseek.gone, moves = page.moving.filter((one) => one.state === "active" || one.state === "queued").length;
    if (doctor) {
      ready = page.ready;
      about = page.about.join("  //  ");
      all.hidden = ready.length < 2;
      all.textContent = `Import the ${ready.length} that are ready`;
      // What a playlist asked for stands together, and not once more by itself.
      const alone = page.waiting.filter((one) => !one.bundle);
      keepRows(bundles, (page.bundles || []).map((one) => ({ ...one, songs: page.waiting.filter((song) => song.bundle === one.id).map((song) => ({ ...song, goes: one.keys.includes(song.key) })) })), (one) => one.id, trayBundle, true);
      keepRows(box, alone, (one) => one.key, trayCard, true);
      [bundles.hidden, box.hidden] = [!bundles.children.length, !alone.length];
    }
    if (atlas) {
      on.hidden = !moves;
      on.textContent = `${moves} on ${moves === 1 ? "its" : "their"} way`;
    }
    words.textContent = about && !on.hidden ? `${about}  //  ` : about;
    slim.line.hidden = !about && on.hidden;
    tellText(nothing, box.children.length || bundles.children.length || !doctor || !atlas ? "" : moves ? "Nothing waits." : "Nothing waits. What you get on Soulseek is checked by Doctor, and stands here until you import it.");
    tellText(soulseek, page.soulseek.on && atlas ? "" : page.soulseek.words);
    if (!page.searches) return;
    forget.hidden = page.searches.length < 2;
    searches.part.hidden = !page.searches.length;
    searches.count.textContent = page.searches.length;
    keepRows(searches.box, page.searches, (one) => one.id, seekChip, true);
  };
  return { panel, tell, why: ({ inbox: { page } }) => page && page.inbox_why };
}

function fixesTab() {
  const panel = fixesPanel(), slim = slimLine(panel.check);
  panel.prepend(slim.line);
  const tell = ({ fixes: { page } }) => {
    if (page) slim.told.textContent = panel.tell(page);
  };
  return { panel, tell };
}

// What is wanted: what of it is on its way first, with every other download.
function wantedTab() {
  const panel = el("div", "tray-panel is-wanted"), moving = trayPart("tray-moving", "On its way"), clearing = el("p", "small"), soulseek = el("p", "small"), wants = wantsPart();
  const clear = trayKey("Clear finished", () => trayDoes(clear, clearing, () => tauri.core.invoke("soulseek_clear", { what: "done" })));
  clear.title = "Takes them off this list. No file is touched.";
  moving.keys.append(clear);
  moving.head.after(clearing);
  tellText(clearing, "");
  panel.append(moving.part, wants.part, soulseek);
  const { draw, settle, forget } = drawsOnce();
  const tell = ({ inbox: { page: tray }, wishes: { page } }, quiet) => {
    if (tray && !tray.soulseek.gone) {
      moving.part.hidden = !tray.moving.length;
      moving.count.textContent = tray.moving.length;
      clear.hidden = !tray.moving.some((one) => one.state === "done");
      keepRows(moving.box, tray.moving, (one) => `${one.user}/${one.dir}`, trayLoad, true);
      // One that is on its way stands there, and not on its list as well.
      wants.moving(new Set(tray.moving.map((one) => one.want).filter(Boolean)));
    }
    if (tray) tellText(soulseek, tray.soulseek.on && !tray.soulseek.gone ? "" : tray.soulseek.words);
    if (!page) return;
    draw("wants", [page.wants, page.hunting], () => wants.tell(page), quiet);
  };
  const all = () => {
    forget();
    wants.forget();
  };
  return { panel, tell, settle, forget: all, moves: () => wants.moves() || moving.box.querySelector('[data-state="active"], [data-state="queued"]') !== null };
}

// What your artists have coming out, and what they put out in the last three months.
function releasesTab() {
  const panel = el("div", "tray-panel is-releases"), coming = el("div"), fresh = el("div"), foot = el("div");
  panel.append(coming, fresh, foot);
  const { draw, settle, forget } = drawsOnce();
  const tell = ({ wishes: { page } }, quiet) => {
    if (!page) return;
    draw("coming", page.coming, () => coming.replaceChildren(...comingPart(page)), quiet);
    draw("fresh", [page.fresh, page.guests, page.singles, page.ignored], () => fresh.replaceChildren(newPart(page)), quiet);
    draw("foot", [page.looked, page.looking], () => foot.replaceChildren(lookedLine(page)));
  };
  return { panel, tell, settle, forget };
}

// What came in: the last imports, which can be taken back, then everything that was wanted, by when it came, and the trash.
function arrivedTab() {
  const panel = el("div", "tray-panel is-arrived"), came = trayPart("tray-cames", "Just came in"), groups = el("div", "tray-panel"), nothing = el("p", "body tray-nothing"), out = trayPart("tray-outs", "In the trash");
  // The trash is folded until it is asked for.
  const unfold = press("ma-btn", () => {
    out.box.hidden = !out.box.hidden;
    unfold.textContent = out.box.hidden ? "Show" : "Hide";
    unfold.setAttribute("aria-expanded", String(!out.box.hidden));
  }, "Show");
  unfold.setAttribute("aria-expanded", "false");
  out.box.hidden = true;
  out.keys.append(unfold);
  panel.append(nothing, came.part, groups, out.part);
  const { draw, settle, forget } = drawsOnce();
  const tell = ({ inbox: { page: tray }, wishes: { page } }, quiet) => {
    const doctor = tray && !tray.inbox_why, wanted = page ? page.arrived : [], news = new Set(wanted.filter((one) => wishNews.has(one.id)).map((one) => one.album));
    if (doctor) {
      came.part.hidden = !tray.came.length;
      keepRows(came.box, tray.came.map((one) => ({ ...one, news: news.has(one.album) })), (one) => one.id, trayCame, true);
      out.part.hidden = !tray.out.length;
      out.count.textContent = tray.out.length;
      keepRows(out.box, tray.out, (one) => one.id, trayOut, true);
    }
    // One that just came in is not shown twice.
    const above = new Set(tray ? tray.came.map((one) => one.album).filter(Boolean) : []), rest = wanted.filter((one) => !above.has(one.album));
    draw("rest", rest, () => groups.replaceChildren(...arrivedParts(rest)), quiet);
    tellText(nothing, page && !wanted.length && !(tray && tray.came.length) ? "Nothing yet. What you import, and what you wanted, stands here once it is in your library." : "");
  };
  return { panel, tell, settle, forget, why: ({ inbox: { page } }) => page && page.inbox_why };
}

// ---- The page

// Draws the page of `place`, with nothing on it yet. `tell` draws the open tab anew out of what is known. With `quiet`, what
// the press that asked has told already stays as it is.
function drawBox(place) {
  const root = el("div", "tray"), head = el("header", "box-head"), names = el("div", "past-views wish-tabs");
  const from = Object.fromEntries(Object.keys(BOX_ASKS).map((name) => [name, { page: null, mark: null, wrong: "", asked: 0, asking: 0, nth: 0 }]));
  const tabs = { waiting: waitingTab(() => box.open("wanted")), fixes: fixesTab(), wanted: wantedTab(), releases: releasesTab(), arrived: arrivedTab() };
  head.append(names, seekField(""));
  root.append(head, backupDue());
  for (const [name, tab] of Object.entries(tabs)) {
    tab.key = press("past-view", () => box.open(name));
    tab.count = el("span", "ma-data");
    tab.wrong = el("p", "small is-wrong");
    tab.key.dataset.tab = name;
    tab.key.append(el("span", "", BOX_TABS[name]), tab.count);
    tab.panel.prepend(tab.wrong);
    names.append(tab.key);
    root.append(tab.panel);
  }
  const show = () => {
    for (const [name, tab] of Object.entries(tabs)) {
      const on = name === place.tab;
      lightKey(tab.key, on);
      tab.panel.hidden = !on;
    }
  };
  const box = { root, from };
  box.count = (name, count) => (tabs[name].count.textContent = count || "");
  box.news = (on) => tabs.arrived.key.classList.toggle("has-news", on);
  box.tell = (quiet = false) => {
    const { inbox: { page: tray }, fixes: { page: ill }, wishes: { page } } = from, tab = tabs[place.tab];
    if (ill) box.count("fixes", ill.count);
    if (page) {
      // What is on its way counts too when it was never on the wishlist.
      box.count("wanted", page.count.wanted + (tray ? tray.moving.filter((one) => !one.want && one.state !== "done").length : 0));
      box.count("releases", page.count.releases);
      box.count("arrived", page.count.arrived);
    }
    tellText(tab.wrong, [...new Set([...BOX_FROM[place.tab].map((name) => from[name].wrong), tab.why && tab.why(from)])].filter(Boolean).join(" "));
    tab.tell(from, quiet);
  };
  box.open = (name) => {
    if (place.tab === name) return;
    place.tab = boxTab = name;
    keepChoice("inbox-tab", name);
    show();
    if (name === "arrived" && from.wishes.page) drawNews(from.wishes.page.arrived, true);
    box.settle();
    box.tell();
    comeIn(tabs[name].panel, 220);
    for (const one of BOX_FROM[name]) if (!from[one].asked || performance.now() - from[one].asked > TRAY_LATER) askBox(place, one);
  };
  // What the open tab left as it was is drawn with what it is told next.
  box.settle = () => {
    const { settle } = tabs[place.tab];
    if (settle) settle();
  };
  // Everything is drawn once more, whether it is another or not: there may be covers now that could not be fetched before.
  box.forget = () => {
    for (const tab of Object.values(tabs)) if (tab.forget) tab.forget();
    for (const one of Object.values(from)) one.mark = null;
  };
  // For how long the last answer is good, in ms.
  box.hold = (name) => {
    const { page, wrong } = from[name];
    if (!page || (name === "wishes" && wrong)) return TRAY_LATER;
    if (name !== "wishes") return page.busy ? TRAY_SOON : TRAY_LATER;
    if (page.looking && place.tab === "releases") return LOOKING_EVERY;
    return place.tab === "wanted" && tabs.wanted.moves() && !tabs.wanted.panel.querySelector(".want-row.is-off") ? MOVING_EVERY : NEWS_EVERY;
  };
  show();
  return box;
}

// ---- Asking

// Asks one of the three for the page of `place`, and tells the page. What it could not answer is said on the tab. An answer
// that was asked for before another one, or before a press, counts for nothing.
async function askBox(place, name, quiet = false) {
  const box = boxes.get(place), one = box.from[name], mine = (one.nth += 1);
  one.asking = mine;
  try {
    const got = await BOX_ASKS[name](one.mark);
    if (mine !== one.nth) return;
    if (!got.same) [one.page, one.mark] = [got.page, got.mark];
    one.wrong = "";
    if (name === "wishes" && !got.same) drawNews(got.page.arrived, place.tab === "arrived");
    if (name === "inbox" && !one.page.inbox_why) {
      trayDays = one.page.days;
      drawTrayCount(one.page.count.waiting);
    }
    if (name === "fixes") fixesCounted = performance.now();
  } catch (why) {
    if (mine !== one.nth) return;
    one.wrong = String(why);
    note(`inbox: ${name} did not answer. ${why}`);
  }
  one.asking = 0;
  one.asked = performance.now();
  box.tell(quiet);
}

// What is due on the page that is on show.
function boxLooks(place) {
  const box = boxes.get(place), theirs = BOX_FROM[place.tab];
  // One that was gone back to is as it was when it was left.
  if (boxOn !== place) for (const one of Object.values(box.from)) one.asked = 0;
  boxOn = place;
  for (const name of new Set([...theirs, "wishes"])) {
    const { asking, asked } = box.from[name];
    if (!asking && (!asked || performance.now() - asked > box.hold(name))) askBox(place, name);
  }
  if (!theirs.includes("fixes")) countFixes(box);
}

// Something was pressed: both are asked for again at once.
function boxSoon() {
  const box = here && boxes.get(here);
  for (const name of box ? ["inbox", "fixes"] : []) Object.assign(box.from[name], { asked: 0, asking: 0, nth: box.from[name].nth + 1 });
}

// Asks for the wishlist again after a press on it. With `rows` false the rows of what is wanted stay as they are.
async function wishesAgain(rows = true) {
  const box = here && shown && boxes.get(here);
  if (box) await askBox(here, "wishes", here.tab !== "wanted" || !rows);
}

// How many albums need a fix is counted on while another tab is open.
let fixesCounted = 0;
async function countFixes(box) {
  if (fixesCounted && performance.now() - fixesCounted < TRAY_COUNT) return;
  fixesCounted = performance.now();
  try {
    box.count("fixes", (await tauri.core.invoke("fixes_count")).count);
  } catch (why) {
    note(`fixes: how many albums need one is not known. ${why}`);
  }
}

async function inboxPlace(place, have) {
  if (have) {
    if (!have.length) boxes.get(place).forget();
    await Promise.all(BOX_FROM[place.tab].map((name) => askBox(place, name)));
    place.marks = ["inbox"];
    return null;
  }
  if (!Object.hasOwn(BOX_TABS, place.tab || "")) place.tab = trayWaits > 0 || !Object.hasOwn(BOX_TABS, boxTab) ? "waiting" : boxTab;
  const box = drawBox(place), [first, ...more] = BOX_FROM[place.tab];
  boxes.set(place, box);
  boxOn = place;
  fixesCounted = 0;
  if (trayWaits > 0) box.count("waiting", trayWaits);
  for (const name of more) askBox(place, name);
  // The page and its tabs stand there at once. What is on the open one comes when it is answered.
  const made = { title: "", nodes: [box.root], empty: waitingFor(place), marks: ["inbox"] }, done = asking();
  box.root.classList.add("is-unasked");
  askBox(place, first).then(() => {
    done();
    box.root.classList.remove("is-unasked");
    box.news(newsWaits > 0);
    made.empty = place.empty = "";
    if (here === place && shown) said("library-said", "", false);
  });
  return made;
}
