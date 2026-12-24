// The Inbox tab: new music, from a search on Soulseek to its place in the library. What waits to be imported, what is on
// its way, what just came in, and a page for a search and for a folder that needs a look. Its second tab is what Doctor
// found wrong with the music that is here already (fixes.js).
//
// Atlas asks on Soulseek and Library Doctor has the Inbox. What everything means and what is best is told by the Rust side
// (engine/src/inbox.rs). A search, a download and an import only ever follow a press. While something moves, the pages ask
// again by themselves and change in place, so that nothing jumps under the pointer.
// Read after library.js and tabs.js.
"use strict";

// How often a page asks again while something moves and while nothing does, and how often the tab's number is, in ms.
const TRAY_SOON = 2000, TRAY_LATER = 15000, TRAY_COUNT = 3 * 60 * 1000;
// How many of the copies a search found are there at first. More shows the rest.
const SEEK_ROWS = 20;
const SEEK_SORTS = [["best", "Best first"], ["quality", "Quality"], ["size", "Size"], ["speed", "Speed"]];
let seekSort = "best";
// What may be done with a copy that is in the library already: what the key says, and what happens.
const TRAY_COPIES = {
  replace: ["Replace it", "Import and replace", (days) => `What you have goes to the trash for ${days} days. Undo brings it back.`],
  merge: ["Add what is missing", "Add what is missing", (days) => `Only the songs your album lacks are added to it. The others go to the trash for ${days} days. This has no Undo.`],
  keep: ["Keep both", "Import beside it", () => "Both stay in your library."],
};

const trayClock = () => ({ now: Math.floor(Date.now() / 1000), ahead: -new Date().getTimezoneOffset() });
const trayKey = (words, onPress, more = "") => {
  const key = press(`ma-btn online-only ${more}`.trim(), onPress);
  key.textContent = words;
  return key;
};
const trayIcon = (sign, words, onPress, more = "") => {
  const key = press(`ma-icon online-only ${more}`.trim(), onPress);
  buttonIcon(key, sign, words);
  return key;
};

// Rows that stay the ones they are while what they say changes: `name` says which is which, `make` makes one, and its own
// `tell` says what is on it. With `steady`, they also keep their order for as long as the pointer is among them, with new
// ones after them: a key must not become another row's under the pointer.
function keepRows(box, all, name, make, steady = false) {
  const times = new Map();
  let rows = all.map((one) => {
    const id = name(one), nth = times.get(id) || 0;
    times.set(id, nth + 1);
    return [nth ? `${id} ${nth}` : id, one];
  });
  const stay = new Set(rows.map(([id]) => id));
  for (const row of [...box.children]) if (!stay.has(row.dataset.row)) row.remove();
  const were = new Map([...box.children].map((row, at) => [row.dataset.row, { row, at }]));
  if (steady && box.matches(":hover")) {
    const place = ([id]) => (were.has(id) ? were.get(id).at : were.size);
    rows = rows.sort((a, b) => place(a) - place(b));
  }
  let last = null;
  for (const [id, one] of rows) {
    const row = were.has(id) ? were.get(id).row : make(one);
    row.dataset.row = id;
    row.tell(one);
    const next = last ? last.nextSibling : box.firstChild;
    if (next !== row) box.insertBefore(row, next);
    last = row;
  }
}

const tellText = (node, words) => {
  if (node.textContent !== words) node.textContent = words;
  node.hidden = !words;
};

// Says what Doctor could not do, once: it is told of for some minutes, and must not take the place of an answer that came
// after it.
function trayWent(line, failed) {
  if ((line.dataset.failed || "") === failed) return;
  line.dataset.failed = failed;
  tellText(line, failed);
  line.classList.toggle("is-wrong", Boolean(failed));
}

// What a key does, and with what: rows have the same keys, and a screen reader has to tell them apart.
const nameKey = (key, words, title) => key.setAttribute("aria-label", `${words} · ${title}`);

// Does something a key asked for, and says in `line` what became of it. The key rests meanwhile. What is on show is asked
// for again right after.
async function trayDoes(key, line, act) {
  key.disabled = true;
  try {
    const answer = await act();
    tellText(line, (answer && answer.said) || "");
    line.classList.remove("is-wrong");
    traySoon();
    return true;
  } catch (why) {
    tellText(line, String(why));
    line.classList.add("is-wrong");
    return false;
  } finally {
    key.disabled = false;
  }
}
const trayTell = (what) => tauri.core.invoke("inbox_tell", { what });

// ---- Search

let seeking = false;

// Searches Soulseek for what was typed (`{words}`), or for something by somebody (`{artist, title}`), and shows what is
// found as it comes.
async function soulseekFor(what) {
  if (seeking) {
    said("library-said", "Soulseek is still being asked for the search before this one. Try again in a moment.", true);
    return;
  }
  seeking = true;
  const from = asked;
  said("library-said", "Asking Soulseek.", false);
  let found = null;
  try {
    found = await tauri.core.invoke("soulseek_search", { what });
  } catch (why) {
    said("library-said", String(why), true);
  }
  seeking = false;
  if (!found) return;
  // It can take a while. Whoever went on to something else stays there.
  if (from === asked && byId("settings").hidden && !nowIsOpen()) {
    go({ kind: "soulseek", id: found.id, words: found.words });
  } else {
    traySoon();
    said("library-said", `The search for "${found.words}" is in the Inbox.`, false);
  }
}

// The key on something that is not in the library.
function findKey(one) {
  return trayIcon("search", `Find it on Soulseek · ${one.title}`, () => soulseekFor({ artist: one.artist || "", title: one.title }), "find-key");
}

function seekField(words) {
  const form = el("form", "past-ask online-only"), field = el("input", "field"), key = el("button", "ma-icon");
  Object.assign(field, { type: "text", maxLength: 200, value: words, placeholder: "Search Soulseek", autocomplete: "off", spellcheck: false });
  field.setAttribute("autocapitalize", "off");
  field.setAttribute("autocorrect", "off");
  field.setAttribute("aria-label", "Search Soulseek");
  key.type = "submit";
  buttonIcon(key, "search", "Search Soulseek");
  form.append(field, key);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (field.value.trim()) soulseekFor({ words: field.value });
  });
  return form;
}

// ---- The Inbox

// An album that waits: lit by its cover, with how it stands and what can be done.
function trayCard(first) {
  const card = el("article", "tray-card"), words = el("div", "tray-words"), state = el("p", "tray-state ma-label"), title = press("tray-title", () => look());
  const artist = el("p", "tray-artist"), facts = el("p", "ma-data"), line = el("p", "small"), keys = el("div", "tray-keys");
  let one = first;
  const look = () => go({ kind: "review", id: one.key });
  const cover = press("tray-cover", look);
  cover.tabIndex = -1;
  cover.setAttribute("aria-hidden", "true");
  const take = trayKey("Import", () => trayDoes(take, line, () => trayTell({ act: "ready", keys: [one.key] })), "is-on");
  const see = trayKey("Look at it", look);
  const out = trayIcon("bin", "Throw it out", async () => {
    if (await throwOut(one.title)) trayDoes(out, line, () => trayTell({ act: "out", keys: [one.key] }));
  }, "is-danger");
  keys.append(take, see, out);
  words.append(state, title, artist, facts, line);
  card.append(cover, words, keys);
  let lit;
  card.tell = (now) => {
    one = now;
    if (lit !== one.sleeve) {
      lit = one.sleeve;
      cover.replaceChildren(sleeveImage({ id: one.sleeve, title: one.title }, 500));
      card.querySelector(".box-light")?.remove();
      if (lit) boxLight(card, [`sleeve:${lit}`]);
    }
    state.textContent = one.doing || [one.words, one.percent !== null && `${one.percent}%`].filter(Boolean).join(" · ");
    card.classList.toggle("is-ready", one.state === "ready");
    card.classList.toggle("is-doing", Boolean(one.doing) || one.state === "waiting");
    title.textContent = one.title;
    title.title = one.folder;
    tellText(artist, one.artist || "");
    // A line ends between two of them, not within one.
    facts.textContent = one.facts.split(" · ").map((fact) => fact.replaceAll(" ", "\u00a0")).join(" · ");
    if (one.doing) tellText(line, "");
    trayWent(line, one.failed);
    nameKey(take, "Import", one.title);
    nameKey(see, "Look at it", one.title);
    nameKey(out, "Throw it out", one.title);
    take.hidden = one.state !== "ready" || Boolean(one.doing);
    see.hidden = Boolean(one.doing) || one.state === "empty";
    out.hidden = Boolean(one.doing);
  };
  tellText(line, "");
  return card;
}

let trayDays = 14;
const throwOut = (title) => askSure(`${title} goes to the trash and stays there for ${trayDays} days. Until then it can be put back.`, "Throw it out", "Throw it out?");

// Something on its way: how far it is, and under it every file of it once it is opened.
function trayLoad(first) {
  const row = el("article", "tray-load"), head = el("div", "tray-load-head"), words = el("div", "tray-load-words"), files = el("div", "tray-files"), keys = el("div", "tray-keys");
  const line = el("p", "tray-load-line"), facts = el("p", "ma-data"), wrong = el("p", "small"), bar = el("span", "tray-bar");
  let one = first, open = false;
  const title = press("tray-load-title", () => {
    open = !open;
    title.setAttribute("aria-expanded", String(open));
    row.classList.toggle("is-open", open);
    drawFiles();
  });
  title.setAttribute("aria-expanded", "false");
  const does = (act, sign, says) => {
    const key = trayIcon(sign, says, () => trayDoes(key, wrong, () => tauri.core.invoke("soulseek_change", { act, user: one.user, dir: one.dir })));
    return key;
  };
  const stop = does("stop", "out", "Stop it"), again = does("again", "again", "Ask again for what did not come"), off = does("off", "out", "Take it off the list. No file is touched.");
  keys.append(again, stop, off);
  words.append(title, facts);
  head.append(words, line, keys);
  row.append(head, wrong, files, bar);
  const drawFiles = () => {
    files.hidden = !open;
    if (!open) return;
    keepRows(files, one.files, (file) => file.name, () => {
      const file = el("p", "tray-file"), name = el("span", "tray-file-name"), size = el("span", "ma-data"), how = el("span", "ma-data");
      file.append(name, size, how);
      file.tell = (now) => {
        name.textContent = now.name;
        size.textContent = now.size;
        how.textContent = now.words;
        file.dataset.state = now.state;
      };
      return file;
    });
  };
  row.tell = (now) => {
    one = now;
    const moves = one.state === "active" || one.state === "queued";
    title.textContent = one.title;
    line.textContent = one.words;
    facts.textContent = one.facts;
    row.dataset.state = one.state;
    row.style.setProperty("--far", one.percent / 100);
    nameKey(stop, "Stop it", one.title);
    nameKey(again, "Ask again for what did not come", one.title);
    nameKey(off, "Take it off the list", one.title);
    stop.hidden = !moves;
    again.hidden = moves || one.state === "done";
    off.hidden = moves;
    drawFiles();
  };
  tellText(wrong, "");
  return row;
}

// Something that came into the library. It opens the album once Navidrome has it.
function trayCame(first) {
  const card = el("article", "tray-came"), title = el("p", "card-title"), artist = el("p", "small"), day = el("p", "ma-data"), more = el("p", "small tray-how"), wrong = el("p", "small"), top = el("div", "wish-top");
  let one = first, album;
  const undo = trayIcon("again", "Undo this import", async () => {
    if (await askSure(`${one.title} goes back to the Inbox, out of your library.`, "Undo it")) trayDoes(undo, wrong, () => trayTell({ act: "undo", id: one.id }));
  });
  const keys = el("div", "wish-keys");
  keys.append(undo);
  card.append(top, title, artist, day, more, wrong);
  card.tell = (now) => {
    one = now;
    if (album !== one.album) {
      album = one.album;
      top.replaceChildren(wishCover({ id: null, album, title: one.title }, 500), keys);
    }
    title.textContent = one.title;
    title.title = one.title;
    artist.textContent = one.artist;
    day.textContent = one.doing || one.day;
    tellText(more, one.words);
    if (one.doing) tellText(wrong, "");
    trayWent(wrong, one.failed);
    nameKey(undo, "Undo this import", one.title);
    undo.hidden = !one.undo;
  };
  tellText(wrong, "");
  return card;
}

function trayOut(first) {
  const row = el("div", "tray-out"), words = el("div", "tray-load-words"), title = el("p", "tray-load-title"), facts = el("p", "ma-data"), wrong = el("p", "small");
  let one = first;
  const back = trayKey("Put it back", () => trayDoes(back, wrong, () => trayTell({ act: "restore", id: one.id })));
  words.append(title, facts, wrong);
  row.append(words, back);
  row.tell = (now) => {
    one = now;
    title.textContent = one.title;
    facts.textContent = one.doing || one.words;
    if (one.doing) tellText(wrong, "");
    trayWent(wrong, one.failed);
    nameKey(back, "Put it back", one.title);
    back.hidden = Boolean(one.doing);
  };
  tellText(wrong, "");
  return row;
}

function seekChip(first) {
  const chip = el("div", "tray-chip"), open = press("tray-chip-open", () => go({ kind: "soulseek", id: one.id, words: one.words })), line = el("span", "ma-data"), name = el("span", "tray-chip-name");
  let one = first;
  const off = trayIcon("out", "Forget this search", async () => {
    off.disabled = true;
    try {
      await tauri.core.invoke("soulseek_clear", { what: one.id });
      chip.remove();
    } catch (why) {
      said("library-said", String(why), true);
    }
    off.disabled = false;
  });
  open.append(name, line);
  chip.append(open, off);
  chip.tell = (now) => {
    one = now;
    name.textContent = one.words;
    line.textContent = one.line;
    nameKey(off, "Forget this search", one.words);
    chip.classList.toggle("is-running", one.running);
  };
  return chip;
}

// A part of the page with its heading: out of sight while there is nothing in it.
function trayPart(name, title) {
  const part = el("section", `tray-part ${name}`), head = el("div", "artist-kind"), count = el("span", "ma-data"), keys = el("div", "line"), box = el("div", `${name}-box`);
  head.append(el("h3", "", title), count, keys);
  part.append(head, box);
  part.hidden = true;
  return { part, count, keys, box, head };
}

function drawTrayPage(place) {
  const root = el("div", "tray"), head = el("header", "tray-head"), about = el("div", "tray-about"), told = el("p", "ma-data"), nothing = el("p", "body tray-nothing"), wrong = el("p", "small is-wrong");
  about.append(el("h2", "tray-name", "Inbox"), told);
  head.append(about, seekField(""));
  const searches = trayPart("tray-searches", "Searches"), waiting = trayPart("tray-waiting", "Waiting"), moving = trayPart("tray-moving", "On its way"), came = trayPart("tray-cames", "Just came in"), out = trayPart("tray-outs", "In the trash");
  const line = el("p", "small");
  tellText(line, "");
  let keys = [];
  const all = trayKey("Import", () => trayDoes(all, line, () => trayTell({ act: "ready", keys })));
  waiting.keys.append(all);
  waiting.head.after(line);
  const clearing = el("p", "small"), clear = trayKey("Clear the finished", () => trayDoes(clear, clearing, () => tauri.core.invoke("soulseek_clear", { what: "done" })));
  tellText(clearing, "");
  clear.title = "Takes them off this list. No file is touched.";
  moving.keys.append(clear);
  moving.head.after(clearing);
  const forgetting = el("p", "small"), forget = trayKey("Clear all", () => trayDoes(forget, forgetting, () => tauri.core.invoke("soulseek_clear", { what: "searches" })));
  tellText(forgetting, "");
  searches.keys.append(forget);
  searches.head.after(forgetting);
  // The trash is folded until it is asked for.
  const unfold = press("ma-btn", () => {
    out.box.hidden = !out.box.hidden;
    unfold.textContent = out.box.hidden ? "Show" : "Hide";
    unfold.setAttribute("aria-expanded", String(!out.box.hidden));
  });
  unfold.textContent = "Show";
  unfold.setAttribute("aria-expanded", "false");
  out.box.hidden = true;
  out.keys.append(unfold);
  const news = el("div", "tray-panel"), fixes = fixesPanel(), tabs = el("div", "past-views wish-tabs"), says = { news: "", fixes: "" };
  news.append(wrong, nothing, waiting.part, moving.part, searches.part, came.part, out.part);
  root.append(head, tabs, news, fixes);

  // Two tabs. Only the one that is open is asked for, the other keeps what it had.
  const panels = { news: { name: "New music", panel: news }, fixes: { name: "Fixes", panel: fixes } };
  for (const [name, tab] of Object.entries(panels)) {
    tab.key = press("past-view", () => {
      if (place.tab === name) return;
      place.tab = name;
      show();
      comeIn(tab.panel, 220);
      traySoon();
      trayLooks();
    });
    tab.count = el("span", "ma-data");
    tab.key.dataset.tab = name;
    tab.key.append(el("span", "", tab.name), tab.count);
    tabs.append(tab.key);
  }
  tabs.append(fixes.check);
  const show = () => {
    for (const [name, tab] of Object.entries(panels)) {
      const on = name === place.tab;
      tab.key.classList.toggle("is-on", on);
      tab.key.setAttribute("aria-pressed", String(on));
      tab.panel.hidden = !on;
    }
    fixes.check.hidden = place.tab !== "fixes";
    told.textContent = says[place.tab];
  };
  place.tab ||= "news";
  show();
  let counted = 0;
  const countFixes = async () => {
    if (counted && performance.now() - counted < TRAY_COUNT) return;
    counted = performance.now();
    try {
      panels.fixes.count.textContent = (await tauri.core.invoke("fixes_count")).count || "";
    } catch (why) {
      note(`fixes: how many albums need one is not known. ${why}`);
    }
  };

  root.tell = (page) => {
    if (page.fixes) {
      says.fixes = fixes.tell(page);
      counted = performance.now();
      panels.fixes.count.textContent = page.count || "";
      show();
      return;
    }
    countFixes();
    // When one of the two does not answer, what it said last stays. That nothing is known is not that there is nothing.
    const doctor = !page.inbox_why, atlas = !page.soulseek.gone;
    if (doctor) {
      trayDays = page.days;
      drawTrayCount(page.count.waiting);
    }
    const look = page.waiting.length, on = page.moving.filter((one) => one.state === "active" || one.state === "queued").length;
    if (doctor) panels.news.count.textContent = page.count.waiting || "";
    says.news = [doctor && (look ? `${look} waiting` : "Nothing waits"), on && `${on} on ${on === 1 ? "its" : "their"} way`, page.soulseek.words].filter(Boolean).join("  //  ");
    show();
    tellText(wrong, page.inbox_why || "");
    keys = page.ready;
    all.hidden = keys.length < 2 || !doctor;
    all.textContent = `Import the ${keys.length} that are ready`;
    clear.hidden = !page.finished || !atlas;
    clear.textContent = `Clear the ${page.finished} finished`;
    if (page.searches) forget.hidden = page.searches.length < 2;
    tellText(nothing, look || on || !doctor || !atlas ? "" : "Search Soulseek for an album. What you get is checked by Doctor, and stands here until you import it.");
    for (const [part, list, name, make] of [
      [waiting, doctor && page.waiting, (one) => one.key, trayCard], [moving, atlas && page.moving, (one) => `${one.user}/${one.dir}`, trayLoad], [searches, page.searches, (one) => one.id, seekChip],
      [came, doctor && page.came, (one) => one.id, trayCame], [out, doctor && page.out, (one) => one.id, trayOut],
    ]) {
      if (!list) continue;
      part.part.hidden = !list.length;
      part.count.textContent = part === came ? "" : list.length;
      keepRows(part.box, list, name, make, true);
    }
  };
  return { title: "Inbox", root };
}

// ---- What a search found

// A copy that somebody has: what it is worth first, then whose and how soon.
function seekRow(first, search) {
  const row = el("article", "seek-row"), kind = el("p", "seek-kind"), words = el("div", "tray-load-words"), who = el("div", "seek-who"), keys = el("div", "tray-keys"), files = el("div", "tray-files"), wrong = el("p", "small");
  const facts = el("p", "ma-data"), free = el("p", "seek-free"), user = el("p", "ma-data"), state = el("p", "tray-state ma-label");
  const [name, ...numbers] = first.quality.split(" ");
  let one = first, open = false, all = null, asked = "";
  kind.append(el("b", "", numbers.join(" ") || name), el("span", "", numbers.length ? name : ""));
  row.classList.toggle("is-lossy", !first.lossless);
  const title = press("tray-load-title", () => {
    open = !open;
    title.setAttribute("aria-expanded", String(open));
    row.classList.toggle("is-open", open);
    drawFiles();
  });
  title.setAttribute("aria-expanded", "false");
  title.append(el("span", "seek-parent", first.parent ? `${first.parent} / ` : ""), first.title || "A folder without a name");
  const get = trayKey("Get", async () => {
    const whole = Boolean(all);
    if (await trayDoes(get, wrong, () => tauri.core.invoke("soulseek_take", { user: one.user, dir: one.dir, search, whole }))) {
      asked = "queued";
      draw();
    }
  }, "seek-get");
  const more = trayKey("See all of the folder", async () => {
    if (await trayDoes(more, wrong, async () => ((all = await tauri.core.invoke("soulseek_folder", { user: one.user, dir: one.dir })), null))) draw();
  });
  const drawFiles = () => {
    files.hidden = !open;
    if (!open) return;
    files.replaceChildren(...[...(all ? all.list : one.list), ...(all ? all.others : [])].map((file) => {
      const line = el("p", "tray-file");
      line.append(el("span", "tray-file-name", file.name), el("span", "ma-data", file.size), el("span", "ma-data", file.time));
      return line;
    }));
    if (!all) files.append(more);
  };
  const draw = () => {
    const now = asked || one.state;
    facts.textContent = all ? `${all.facts} · the whole folder` : one.facts;
    tellText(state, { active: "On its way", queued: "Asked for", done: "Here", partial: "Some of it came", failed: "It did not come" }[now] || "");
    get.hidden = ["active", "queued", "done"].includes(now);
    nameKey(get, "Get", `${one.title} · ${one.quality} · ${one.user}`);
    get.title = all ? `Get all ${all.files} files of the folder` : `Get the ${plural(one.files, "file", "files")} the search found in it`;
    drawFiles();
  };
  free.append(el("span"));
  who.append(free, user);
  keys.append(state, get);
  words.append(title, facts);
  const head = el("div", "seek-head");
  head.append(kind, words, who, keys);
  row.append(head, wrong, files);
  row.tell = (now) => {
    one = now;
    if (one.state) asked = "";
    free.firstChild.textContent = one.line;
    free.classList.toggle("is-free", one.free);
    user.textContent = one.user;
    draw();
  };
  tellText(wrong, "");
  return row;
}

function drawSeekPage(place) {
  const root = el("div", "tray"), head = el("header", "tray-head"), about = el("div", "tray-about"), told = el("p", "ma-data"), lists = el("div", "seek-lists"), sorts = el("div", "line seek-sorts"), nothing = el("p", "body tray-nothing");
  about.append(el("h2", "tray-name is-words", place.words), told);
  head.append(about, seekField(place.words));
  const lossless = trayPart("seek-lossless", "Lossless"), lossy = trayPart("seek-lossy", "MP3 and the like");
  let page = null, later = null, unfolded = null;
  // Rows stay where they are while the pointer is among them. What came meanwhile takes its place once it has left, or
  // when it is asked for.
  const newer = press("ma-btn", () => drawLists());
  const many = { lossless: SEEK_ROWS, lossy: SEEK_ROWS };
  const mores = {};
  for (const [name, part] of [["lossless", lossless], ["lossy", lossy]]) {
    mores[name] = press("ma-btn", () => {
      many[name] += SEEK_ROWS * 2;
      drawLists();
    });
    part.part.append(mores[name]);
  }
  const unfold = press("ma-btn", () => {
    unfolded = lossy.box.hidden;
    drawLists();
  });
  lossy.keys.append(unfold);
  sorts.append(el("span", "ma-label", "Sort"), ...SEEK_SORTS.map(([sort, words]) => {
    const key = press("ma-btn", () => {
      seekSort = sort;
      drawLists();
    });
    key.textContent = words;
    key.dataset.sort = sort;
    return key;
  }));
  newer.hidden = true;
  sorts.append(newer);
  lists.append(sorts, lossless.part, lossy.part);
  root.append(head, nothing, lists);

  const drawLists = () => {
    if (later) page = later;
    later = null;
    newer.hidden = true;
    for (const key of sorts.querySelectorAll("[data-sort]")) {
      key.classList.toggle("is-on", key.dataset.sort === seekSort);
      key.setAttribute("aria-pressed", String(key.dataset.sort === seekSort));
    }
    // Copies with a loss are folded as long as there is one without.
    const open = unfolded === null ? !page.lossless.length : unfolded;
    unfold.textContent = open ? "Hide" : "Show";
    unfold.setAttribute("aria-expanded", String(open));
    unfold.hidden = !page.lossless.length;
    sorts.hidden = page.lossless.length + page.lossy.length < 2;
    for (const [name, part] of [["lossless", lossless], ["lossy", lossy]]) {
      const all = seekSort === "best" ? page[name] : [...page[name]].sort((a, b) => a.order[seekSort] - b.order[seekSort]);
      const shows = name === "lossless" || open;
      part.part.hidden = !all.length;
      part.count.textContent = all.length;
      part.box.hidden = !shows;
      keepRows(part.box, shows ? all.slice(0, many[name]) : [], (one) => `${one.user}/${one.dir}`, (one) => seekRow({ ...one, lossless: name === "lossless" }, place.id));
      mores[name].hidden = !shows || all.length <= many[name];
      mores[name].textContent = `More · ${all.length - many[name]}`;
    }
    const none = !page.lossless.length && !page.lossy.length;
    tellText(nothing, !none ? "" : page.running ? "Asking around. The first answers take a few seconds." : "Nobody who is on Soulseek just now has it. Fewer words find more, and it may be there tomorrow.");
  };
  lists.addEventListener("pointerleave", () => {
    if (later) drawLists();
  });
  root.tell = (now) => {
    told.textContent = [now.line, now.running && "still searching"].filter(Boolean).join("  //  ");
    root.classList.toggle("is-running", now.running);
    if (page && lists.matches(":hover")) {
      const more = now.lossless.length + now.lossy.length - page.lossless.length - page.lossy.length;
      later = now;
      newer.hidden = more < 1;
      newer.textContent = `Show ${more} more`;
      sorts.hidden = false;
      return;
    }
    later = now;
    drawLists();
  };
  return { title: "Inbox · Soulseek", root };
}

// ---- A folder that needs a look

function drawReviewPage(place) {
  const root = el("div", "tray tray-review");
  let page = null, at = 0;
  // What was picked: the release for each album in the folder, and what becomes of the copy that is here.
  const picked = {};
  let copies = null, had = "", files = false, lit = null;
  // While something that was pressed is on its way to Doctor, nothing else can be: a page drawn anew must not bring the
  // key back.
  let atIt = false;
  const head = el("header", "tray-review-head"), cover = el("div", "tray-review-cover"), about = el("div", "tray-words");
  head.append(cover, about);
  const wrong = el("p", "small"), field = el("form", "past-ask online-only");
  tellText(wrong, "");
  const words = el("input", "field"), lookUp = el("button", "ma-icon");
  Object.assign(words, { type: "text", maxLength: 300, placeholder: "MusicBrainz link, or Artist - Album", autocomplete: "off", spellcheck: false });
  words.setAttribute("aria-label", "Look it up by a MusicBrainz or Spotify link, or by artist and album");
  lookUp.type = "submit";
  buttonIcon(lookUp, "search", "Look it up");
  field.append(words, lookUp);
  const does = async (key, what) => {
    if (atIt) return false;
    atIt = true;
    const went = await trayDoes(key, wrong, () => trayTell({ key: page.key, ...what }));
    atIt = false;
    draw();
    return went;
  };
  field.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!(await does(lookUp, { act: "look", words: words.value }))) return;
    for (const n of Object.keys(picked)) delete picked[n];
  });

  const optionOf = (album) => album.options.find((one) => one.id === (picked[album.n] ?? album.first)) || album.options[0];
  // Every copy that is here of what is picked, each once.
  const haveOf = () => [...new Map(page.albums.flatMap((album) => optionOf(album).have).map((one) => [one.id, one])).values()];
  // Doctor adds songs to an album only when there is one copy of it.
  const canMerge = () => page.albums.every((album) => optionOf(album).have.length < 2);
  // What is best for each of them. When that is not the same for all, nothing is thrown out unless it is picked.
  const dupOf = () => {
    const best = [...new Set(page.albums.map((album) => optionOf(album).dup).filter((dup) => dup !== "skip"))];
    return copies || (best.length > 1 ? "keep" : best[0] || "skip");
  };

  async function importIt(key) {
    const have = haveOf(), dup = have.length ? dupOf() : "skip";
    const goes = dup === "replace" ? have : [];
    if (goes.length > 1) {
      const names = goes.map((one) => `${one.artist} · ${one.title} (${one.facts})`).join("\n");
      if (!(await askSure(`${plural(goes.length, "album", "albums")} you have go to the trash for ${trayDays} days:\n${names}`, "Replace them all", "Replace all of these?"))) return;
    }
    const picks = Object.fromEntries(page.albums.map((album) => [album.n, optionOf(album).id]));
    does(key, { act: "import", picks, dup, replace: goes.map((one) => String(one.id)) });
  }

  function options(album) {
    const box = el("div", "tray-options"), chosen = optionOf(album);
    box.setAttribute("role", "group");
    box.setAttribute("aria-label", "Which release it is");
    box.append(...album.options.map((one) => {
      const key = press("tray-option", () => {
        picked[album.n] = one.id;
        draw();
      });
      key.classList.toggle("is-on", one === chosen);
      key.setAttribute("aria-pressed", String(one === chosen));
      const about = el("span", "tray-option-words"), notes = el("span", "tray-notes");
      about.append(el("span", "tray-option-name", one.id === "asis" ? "As it is" : [one.artist, one.title].filter(Boolean).join(" · ")), el("span", "ma-data", one.id === "asis" ? [one.facts, [one.artist, one.title].filter(Boolean).join(" · ")].filter(Boolean).join(": ") : one.facts));
      notes.append(...[one.spotify && "From Spotify", ...one.notes].filter(Boolean).map((note) => el("span", "tray-note", note)));
      key.append(el("span", "tray-percent", one.percent === null ? "" : `${one.percent}%`), about, notes);
      return key;
    }));
    return box;
  }

  function copiesPart() {
    const have = haveOf(), part = el("section", "tray-part tray-copies"), head = el("div", "artist-kind"), box = el("div", "tray-ways");
    if (!have.length) return null;
    head.append(el("h3", "", "You have this already"));
    const dup = dupOf(), less = dup === "replace" && have.some((one) => one.more);
    const say = el("p", less ? "small is-wrong" : "small", `${less ? "What you have has more songs than what comes in. " : ""}${TRAY_COPIES[dup][2](trayDays)}`);
    box.setAttribute("role", "group");
    box.append(...Object.entries(TRAY_COPIES).filter(([way]) => way !== "merge" || canMerge()).map(([way, [name]]) => {
      const key = press("ma-btn", () => {
        copies = way;
        draw();
      });
      key.textContent = way === "replace" && have.length > 1 ? `Replace all ${have.length}` : name;
      key.classList.toggle("is-on", way === dup);
      key.setAttribute("aria-pressed", String(way === dup));
      return key;
    }));
    part.append(head, ...have.map((one) => {
      const line = el("p", "tray-have");
      line.append(el("span", "tray-option-name", `${one.artist} · ${one.title}`), el("span", "ma-data", one.facts));
      return line;
    }), box, say);
    return part;
  }

  function tracks(album) {
    const one = optionOf(album), part = el("section", "tray-part"), head = el("div", "artist-kind"), list = el("div", "tray-tracks");
    head.append(el("h3", "", one.id === "asis" ? "The files" : "Track by track"));
    const outKey = (file, name) => {
      const key = trayIcon("bin", `Throw this file out · ${name}`, async () => {
        if (await throwOut(name)) does(key, { act: "out-file", file });
      }, "is-danger tray-file-out");
      return key;
    };
    const row = (at, title, time, file, id, notes, gone) => {
      const line = el("div", "tray-track"), name = el("span", "tray-track-file", gone ? "In the trash" : file || "Missing");
      line.classList.toggle("is-missing", !file || gone);
      line.classList.toggle("is-odd", notes.length > 0 && Boolean(file) && !gone);
      const song = el("span", "tray-track-title", title);
      song.append(...(gone ? [] : notes).map((note) => el("span", "tray-note", note)));
      line.append(el("span", "ma-data tray-track-at", at), song, el("span", "ma-data", time), name);
      if (id && !gone && !page.waits && !atIt) line.append(outKey(id, file));
      return line;
    };
    list.append(...one.tracks.map((track) => row(track.at, track.title || track.file, track.time, track.file, track.id, [track.astray, track.off].filter(Boolean), track.gone)),
      ...one.others.map((file) => row("·", "Not on this release", file.time, file.file, file.id, [], file.gone)));
    part.append(head, list);
    return part;
  }

  function draw() {
    if (page.gone) {
      const back = press("ma-btn", () => leave({ kind: "inbox" }));
      back.textContent = "The Inbox";
      root.replaceChildren(el("p", "body", "This folder is not in the Inbox any more."), back);
      return;
    }
    at = Math.min(at, Math.max(0, page.albums.length - 1));
    // What was picked for the copies was for these ones.
    const copiesNow = haveOf().map((one) => one.id).join();
    if (copiesNow !== had || (copies === "merge" && !canMerge())) copies = null;
    had = copiesNow;
    const album = page.albums[at], one = album ? optionOf(album) : null, have = album ? haveOf() : [];
    const keys = el("div", "tray-keys"), title = (one && one.title) || page.folder, sleeve = one && one.sleeve;
    // What the keyboard is at, or what is being typed, is so again once the page is drawn anew.
    const was = document.activeElement, spot = was === words && [words.selectionStart, words.selectionEnd];
    const nameOf = (key) => key.getAttribute("aria-label") || key.textContent, held = !spot && root.contains(was) && nameOf(was);
    const take = trayKey(have.length ? TRAY_COPIES[dupOf()][1] : "Import", () => importIt(take), "is-on");
    take.disabled = page.waits || !album || atIt;
    const out = trayIcon("bin", "Throw the folder out", async () => {
      if (await throwOut(page.folder)) does(out, { act: "out", keys: [page.key] });
    }, "is-danger");
    out.disabled = (page.waits && !page.why) || atIt;
    keys.append(take, out);
    // Songs of one album that came one by one, put together by Doctor.
    let together = null;
    if (page.together) {
      const apart = press("link online-only", () => does(apart, { act: "apart" }));
      apart.textContent = "Take apart";
      apart.title = "Each song goes back to the folder it came in";
      apart.disabled = page.waits || atIt;
      together = el("p", "small tray-together", `Put together from ${page.together} downloads of this album. `);
      together.append(apart);
    }
    const state = el("p", "tray-state ma-label", page.doing || (one && one.percent !== null ? `${one.percent}% alike` : ""));
    about.replaceChildren(state, el("h2", "tray-name is-words", title), el("p", "tray-artist", (one && one.artist) || ""), el("p", "ma-data", page.facts), el("p", "ma-data", `Folder: ${page.folder}`), ...(together ? [together] : []), keys, wrong);
    head.classList.toggle("is-doing", Boolean(page.doing));
    if (lit !== (sleeve || title)) {
      lit = sleeve || title;
      cover.replaceChildren(sleeveImage({ id: sleeve, title }, 1200));
      head.querySelector(".box-light")?.remove();
      if (sleeve) boxLight(head, [`sleeve:${sleeve}`]);
    }
    trayWent(wrong, page.failed);
    const parts = [head];
    if (page.albums.length > 1) {
      const tabs = el("div", "line");
      tabs.append(...page.albums.map((each, n) => {
        const key = press("ma-btn", () => {
          at = n;
          draw();
        });
        key.textContent = each.name || `Album ${n + 1}`;
        key.classList.toggle("is-on", n === at);
        key.setAttribute("aria-pressed", String(n === at));
        return key;
      }));
      parts.push(tabs);
    }
    const which = el("section", "tray-part"), asks = el("div", "artist-kind tray-which");
    asks.append(el("h3", "", "Which release is it?"), field);
    which.append(asks);
    if (page.why) which.append(el("p", "small is-wrong", page.why));
    if (album) which.append(options(album));
    parts.push(which);
    if (album) parts.push(copiesPart(), tracks(album));
    if (page.files.length) {
      const all = el("section", "tray-part"), box = el("div", "tray-files"), top = el("div", "artist-kind"), line = el("div", "line"), key = press("ma-btn", () => {
        files = !files;
        draw();
      });
      key.textContent = files ? "Hide" : "Show";
      key.setAttribute("aria-expanded", String(files));
      line.append(key);
      top.append(el("h3", "", "All files"), el("span", "ma-data", page.files.length), line);
      box.hidden = !files;
      box.append(...page.files.map((file) => {
        const row = el("p", "tray-file");
        row.append(el("span", "tray-file-name", file.name), el("span", "ma-data", file.size), el("span"));
        return row;
      }));
      all.append(top, box);
      parts.push(all);
    }
    root.replaceChildren(...parts.filter(Boolean));
    if (spot) {
      words.focus();
      words.setSelectionRange(...spot);
    } else if (held) {
      [...root.querySelectorAll("button, input")].find((key) => nameOf(key) === held)?.focus({ preventScroll: true });
    }
  }

  root.tell = (now) => {
    // It was imported or thrown out while it was on show: back to the Inbox, where it says what became of it.
    if (now.gone && page && !page.gone) {
      leave({ kind: "inbox" });
      return;
    }
    if (!page && now.searched) words.value = now.searched;
    // What a press was answered with is over once Doctor is done with it.
    if (page && page.waits && !now.waits) tellText(wrong, "");
    page = now;
    draw();
  };
  return { title: "Inbox", root };
}

// ---- The pages, and asking again

// What waits is counted on while the tab beside it is open.
async function countTray() {
  if (trayCounted && performance.now() - trayCounted < TRAY_COUNT) return;
  trayCounted = performance.now();
  try {
    drawTrayCount((await tauri.core.invoke("inbox_count")).waiting);
  } catch (why) {
    note(`inbox: how many wait is not known. ${why}`);
  }
}

function askTray(place, have) {
  if (place.tab === "fixes") countTray();
  return tauri.core.invoke(place.tab === "fixes" ? "fixes" : "inbox", { ...trayClock(), have });
}

const TRAYS = {
  inbox: { ask: askTray, draw: drawTrayPage, busy: (page) => page.busy },
  soulseek: { ask: (place, have) => tauri.core.invoke("soulseek_found", { id: place.id, have }), draw: drawSeekPage, busy: (page) => page.running },
  review: { ask: (place, have) => tauri.core.invoke("inbox_review", { key: place.id, have }), draw: drawReviewPage, busy: (page) => page.waits },
};
let trayAsked = 0, trayCounted = 0, trayAsking = false, trayWrong = false, trayOn = null, trayTurn = 0;
// Something was pressed: it is asked for again at once, and an answer that is on its way since before counts for nothing.
function traySoon() {
  trayAsked = 0;
  trayTurn += 1;
}

// Each of the pages. When it is asked for again it changes in place.
async function trayPlace(place, have) {
  const kind = TRAYS[place.kind], turn = trayTurn, got = await kind.ask(place, (have && have[0]) || null);
  if (have && turn !== trayTurn) return null;
  trayAsked = performance.now();
  trayOn = place;
  if (got.same) return null;
  place.busy = kind.busy(got.page);
  if (have) {
    const root = here === place && view.querySelector(".tray");
    if (root) {
      place.marks = [got.mark];
      root.tell(got.page);
    }
    return null;
  }
  const made = kind.draw(place);
  made.root.tell(got.page);
  return { title: made.title, nodes: [made.root], empty: "", marks: [got.mark] };
}

// The number on the tab, and on the app's own icon. Asked for now and then, wherever the app is.
let trayBadge = keptChoice("inbox-badge", "on") === "on", trayTold = -1;

function drawTrayCount(count) {
  const tab = byId("go-inbox");
  let number = tab.querySelector(".tab-count");
  if (count && !number) tab.append((number = el("span", "tab-count")));
  if (!count && number) number.remove();
  if (count) {
    number.textContent = count > 99 ? "99+" : count;
    tab.setAttribute("aria-label", `Inbox. ${plural(count, "album waits", "albums wait")}`);
  } else {
    tab.removeAttribute("aria-label");
  }
  trayCounted = performance.now();
  tellBadge(count);
}

function tellBadge(count) {
  const shown = trayBadge ? count : 0;
  if (shown === trayTold) return;
  trayTold = shown;
  tauri.core.invoke("badge", { count: shown }).catch((why) => note(`inbox: no number on the app's icon. ${why}`));
}

async function trayLooks() {
  if (trayAsking || !lineUp || byId("top").hidden || !byId("starting").hidden) return;
  const now = performance.now(), place = here;
  // The number is asked for behind other windows too: that is when the app's icon is all there is to see.
  const on = place && shown && !document.hidden && TRAYS[place.kind] && byId("settings").hidden && !nowIsOpen();
  // One that was gone back to is as it was when it was left.
  if (on && trayOn !== place) trayAsked = 0;
  if (on ? trayAsked && now - trayAsked < (place.busy ? TRAY_SOON : TRAY_LATER) : trayCounted && now - trayCounted < TRAY_COUNT) return;
  trayAsking = true;
  try {
    if (on) {
      await trayPlace(place, place.marks);
      if (here === place && trayWrong) said("library-said", "", false);
      trayWrong = false;
    } else {
      trayCounted = now;
      drawTrayCount((await tauri.core.invoke("inbox_count")).waiting);
    }
  } catch (why) {
    trayAsked = performance.now();
    trayOn = place;
    if (on && here === place) {
      trayWrong = true;
      said("library-said", String(why), true);
    } else note(`inbox: how many wait is not known. ${why}`);
  }
  trayAsking = false;
}
setInterval(trayLooks, 500);

byId("tabs-look").parentElement.append(switchRow("Inbox number on the app's icon", trayBadge, (on) => {
  trayBadge = on;
  keepChoice("inbox-badge", on ? "on" : "off");
  trayCounted = 0;
}, "How many albums wait to be imported, in the Dock."));
