// The Settings: the changelog at the top, then every setting, each built the same way: its name, a line that says what it
// does, and what it is set with at the right. A field at the top right finds any of them. What happened is on a tab of its
// own, the Log, and the Roadmap (roadmap.js) on another.
//
// They take the library's place in the window. The library stays as it was under them, and Back, Esc or a second press on
// the key goes back to it. Going anywhere in the library closes them.
//
// theSettings is the list of them. What a setting does is in the script it belongs to: here it is only read and set. Read
// before library.js, and made once every script has been read.
"use strict";

// One of these says what a setting is set with:
//   on, set     a switch, and whether it is on
//   now, among  a few words to choose from, side by side: [[value, words], ...]
//   now, from   the same in a list that opens, for many or long ones
//   slide       a slider: { now, set, said }
//   some        any of these at once: { has, set, among }
//   press       a key: { words, press }
// `name`, `what` and the words of a key may be functions: then they say how it stands. A part may have a `note` under it.
// `words` are other words that find it, `off` is whether it can't be set now, and `more` is what stands under it. With `only`
// it is there only while that is true.
const theSettings = () => [
  { name: "Playing", rows: [
    { id: "keep-playing", name: "Keep playing", what: "When the queue runs out, songs that fit the last ones follow by themselves.", words: "autoplay endless radio continuous smart",
      on: () => autoplay.on, set: (on) => setAutoplay(on, autoplay.strength) },
    { id: "fit", name: "How close they fit", what: "By tempo, genre and key. It counts for shuffle too. At 0 it is chance alone.", words: "autoplay shuffle smart similar random bpm",
      slide: { now: () => autoplay.strength, set: (strength) => setAutoplay(autoplay.on, strength), said: (strength) => fitInWords(strength) } },
    { id: "mix-songs", name: "Mix songs into each other", what: "The end of a song and the start of the next are blended, on the beat where they can be. One with another sample rate is converted for it, so it is not bit-perfect. Albums that run on stay as they are.", words: "crossfade gapless dj blend transition tempo khz",
      on: () => Boolean(queue.mix), set: (on) => change(tauri.core.invoke("queue_mix", { on })) },
  ] },
  { name: "Sound", rows: [
    { id: "sound-out", name: "Plays through", what: () => soundTold.said, wrong: () => soundTold.wrong, words: "output device speakers headphones dac scarlett airpods audio",
      now: () => soundTold.devices.find((device) => device.chosen)?.name || "", from: () => [["", "What the system plays through"], ...soundTold.devices.map(({ name }) => [name, name])], set: (name) => pickSound(name || null) },
    { id: "headphones", name: "Headphone correction", what: () => corrected?.said || "", words: "eq equalizer equaliser airpods max beyerdynamic dt 770 pro x autoeq sound",
      now: () => corrected?.on || "", from: () => [["", "Off"], ...(corrected?.can || []).map(({ id, name }) => [id, name])], set: (id) => correctFor(id || null), off: () => !corrected?.output },
    // The Mac needs none: there the device follows the song's rate while others are heard too.
    ...(ON_WINDOWS ? [{ id: "sound-alone", name: "Exclusive mode", what: "ATLAS has the device to itself while it plays, so each file gets there bit-perfect. Other programs are silent until you pause. Without it Windows mixes and resamples.", words: "bit-perfect wasapi shared lossless",
      on: () => soundTold.alone !== false, set: (on) => setAlone(on) }] : []),
    { id: "sound-by", name: "Player", what: () => (playing.engine ? "ATLAS's own engine plays each file as it is. A song it can't play goes to the web player." : "The web player plays the sound. It is there for when something is wrong with the engine."), words: "engine web view bit-perfect lossless",
      now: () => (playing.engine ? "engine" : "web"), among: [["engine", "Engine"], ["web", "Web"]], set: (by) => (by === "engine") !== playing.engine && pressSoundBy() },
  ] },
  { name: "Lyrics", rows: [
    { id: "lyric-sounds", name: "How they sound", what: "Japanese, Chinese, Russian and others in our letters, under each line.", words: "romaji romanized pinyin pronunciation reading karaoke",
      on: () => UNDER.sound.on, set: (on) => on !== UNDER.sound.on && switchUnder("sound") },
    { id: "lyric-english", name: "In English", what: "What foreign lyrics mean, under each line. A translator on your NAS makes it, so it can be wrong.", words: "translation translate meaning language machine",
      on: () => UNDER.english.on, set: (on) => on !== UNDER.english.on && switchUnder("english") },
  ] },
  { name: "Now playing", rows: [
    { id: "now-dressed", name: "The artist's look", what: "Their lettering, and the album's colours moving behind it.", words: "background colors colours font plain theme",
      on: () => !nowPlain, set: (on) => setNowPlain(!on) },
    { id: "now-logo", name: "The artist's logo", what: "In the place of their name, under the song. An artist who has none keeps the name.", words: "name picture",
      on: () => nowLogo, set: (on) => setNowLogo(on) },
    { id: "tabs-now", name: "Hide the tabs", what: "They slide away while Now playing is open. Point at the top of the window to bring them back.", words: "top bar row auto immersive",
      on: () => tabsLeave, set: (on) => setTabsLeave(on) },
  ] },
  { name: ON_WINDOWS ? "Tabs and taskbar" : "Tabs and Dock", rows: [
    { id: "tabs-look", name: "Tabs show", what: "At the top of the window.", words: "icons names text top bar",
      now: () => tabLook, among: TAB_LOOKS, set: (look) => setTabLook(look) },
    { id: "inbox-badge", name: "Inbox number on the icon", what: `How many albums wait to be imported, ${ON_WINDOWS ? "on the taskbar" : "in the Dock"}.`, words: "badge count app notification",
      on: () => trayBadge, set: (on) => setTrayBadge(on) },
  ] },
  { name: "Notifications", rows: [
    { id: "notices-pop", name: "What pops up", what: "At the bottom left. Everything is in the list behind the bell.", words: "notes popup inbox albums imports updates stack bell",
      some: { has: (kind) => noticePops.has(kind), set: setNoticePop, among: NOTICE_POPS } },
  ] },
  { name: "Orbits", rows: [
    { id: "map-opening", name: "The opening", what: "ATLAS in letters, before the map.", words: "intro sequence animation start launch orbits map splash logo",
      now: () => mapOpening.when, among: MAP_OPENS, set: (when) => setMapOpening(when) },
    { id: "map-whole", name: "Over the whole window", what: "Without the frame and its scales.", words: "orbits map rings genres full screen border edge years",
      on: () => mapWhole, set: (on) => setMapWhole(on) },
  ] },
  { name: "Lists", rows: [
    { id: "song-shows", name: "Songs show", what: "Under the name of each song, wherever songs are listed.", words: "columns display details genres bpm key sample rate bitrate plays loved size year",
      some: { has: (name) => shows.has(name), set: (name, on) => setShow(name, on), among: SHOWS[0][1] } },
    { id: "album-shows", name: "Albums show", what: "Under the name of each album.", words: "columns display details genres plays songs loved",
      some: { has: (name) => shows.has(name), set: (name, on) => setShow(name, on), among: SHOWS[1][1] } },
    { id: "artist-photos", name: "Photos of artists", what: "In the list of artists. Without them it is names only.", words: "pictures faces images",
      on: () => photosShown, set: (on) => setPhotos(on) },
    { id: "absent-songs", name: "Songs that are not here yet", what: "Playlists, albums and On this day show the songs that are missing in their place, in grey.", words: "missing wanted absent playlists albums release on this day",
      on: () => absentShown, set: (on) => setAbsent(on) },
    { id: "months", name: "Your months", what: "A playlist for each month, above your other playlists.", words: "monthly playlists",
      on: () => monthsShown, set: (on) => setMonths(on) },
    { id: "audiomuse", name: "AudioMuse playlists", what: "The ones AudioMuse makes by itself, among your playlists.", words: "hide automatic generated",
      on: () => audiomuseShown, set: (on) => setAudiomuse(on) },
  ] },
  { name: "Across the room", rows: [
    { id: "room-comes", name: "Comes by itself", what: "Leave ATLAS alone while music plays, and the whole screen becomes the cover or the artist, with words you can read from the couch. It stays away while the sleep timer runs.", words: "screensaver full screen idle picture couch tv",
      on: () => Boolean(roomOn.set?.on), set: (on) => setRoom({ on }) },
    { id: "room-minutes", name: "After", what: "How long ATLAS is left alone first.", words: "across the room minutes time idle",
      now: () => String(roomOn.set?.minutes), from: () => (roomOn.set?.choices || []).map((minutes) => [String(minutes), `${minutes} minutes`]), set: (minutes) => setRoom({ minutes: Number(minutes) }), off: () => !roomOn.set?.on },
    { id: "room-shows", name: "It shows", what: "A song without a video gets the cover. Music videos play without their sound.", words: "across the room covers artists music videos background",
      now: () => roomOn.set?.shows, from: () => ROOM_SHOWS, set: (shows) => setRoom({ shows }) },
    { id: "room-now", name: "Show it now", what: "Move the mouse and you are back. F does the same on Now playing.", words: "across the room full screen", press: { words: "Show", press: () => wantRoom(true, true) } },
  ] },
  backupSettings(),
  { name: "Canary", rows: [
    { id: "design-refresh", name: "The new look", what: "The tabs, the player bar, the covers and every page in the new design. It is still being drawn. ATLAS opens anew in it, and the song plays on.", words: "design refresh rounded corners round theme style beta",
      on: () => refreshOn, set: (on) => setRefresh(on), only: () => Boolean(updates?.canary) },
  ] },
  { name: "Updates", rows: [
    { id: "update-change", name: "GitHub key", what: `ATLAS fetches its updates with it. It is kept in ${KEPT_IN} and nowhere else.`, words: "token password github_pat keychain",
      press: { words: "Change", press: () => openKeyForm(byId("update-form").hidden) }, off: () => !updates || ["source", "key"].includes(updates.state), more: () => byId("update-form") },
  ] },
];

const SETTINGS_TABS = ["Settings", "Log", "Roadmap"];
// The parts of them, with their settings, once they are made.
let settingsParts = [];
let settingsTabs = [];
let settingsTab = "Settings";
// How far the library was scrolled when the settings opened: a box that is not on show forgets it.
let scrolledTo = 0;
// Every setting as it is on the page: its row, where its words go, and how to draw it anew.
const settingsMade = [];

// ---- How a setting looks

// The words in a row, with what is searched for lit up in them.
function litWords(node, words, wanted) {
  if (node.dataset.words === words && node.dataset.wanted === wanted.join(" ")) return;
  Object.assign(node.dataset, { words, wanted: wanted.join(" ") });
  node.replaceChildren();
  const found = wanted.length ? words.matchAll(new RegExp(wanted.map((one) => one.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|"), "gi")) : [];
  let at = 0;
  for (const { 0: lit, index } of found) {
    node.append(words.slice(at, index), el("mark", "", lit));
    at = index + lit.length;
  }
  node.append(words.slice(at));
}

const saysOf = (words) => (typeof words === "function" ? words() : words);

// What a setting is set with, and a function that draws how it stands.
function settingKeys(row) {
  if (row.on) {
    const box = el("input", "switch");
    box.type = "checkbox";
    box.setAttribute("role", "switch");
    box.addEventListener("change", () => row.set(box.checked));
    // Space plays and pauses, wherever the keyboard is. Enter works the switch.
    box.addEventListener("keydown", (event) => event.key === "Enter" && box.click());
    return [box, () => (box.checked = row.on()), box];
  }
  if (row.slide) {
    const box = el("div", "set-slide"), slide = el("input", "slide"), told = el("span", "ma-data");
    Object.assign(slide, { type: "range", min: 0, max: 100, step: 5 });
    const say = () => {
      told.textContent = row.slide.said(Number(slide.value));
      slide.setAttribute("aria-valuetext", told.textContent);
    };
    slide.addEventListener("input", say);
    slide.addEventListener("change", () => row.slide.set(Number(slide.value)));
    box.append(told, slide);
    return [box, () => {
      if (!slide.matches(":active")) slide.value = String(row.slide.now());
      say();
    }, slide];
  }
  if (row.from) {
    const list = el("select", "set-list");
    list.addEventListener("change", () => row.set(list.value));
    return [list, () => {
      const all = row.from();
      if (JSON.stringify(all) !== list.dataset.all) {
        list.dataset.all = JSON.stringify(all);
        list.replaceChildren(...all.map(([value, words]) => Object.assign(el("option", "", words), { value })));
      }
      list.value = row.now() ?? "";
    }, list];
  }
  if (row.press) {
    const key = press("ma-btn", row.press.press);
    return [key, () => (key.textContent = saysOf(row.press.words)), key];
  }
  // Keys side by side: one of them is on, or any of them.
  const box = el("div", row.some ? "set-some" : "set-among"), among = row.some ? row.some.among : row.among;
  box.setAttribute("role", "group");
  const isOn = row.some ? row.some.has : (value) => row.now() === value;
  box.append(...among.map(([value, words]) => {
    const key = press("set-key", () => (row.some ? row.some.set(value, !isOn(value)) : row.set(value)), words);
    key.dataset.value = value;
    return key;
  }));
  return [box, () => {
    for (const key of box.children) {
      lightKey(key, isOn(key.dataset.value));
    }
  }, box];
}

function makeSetting(row, group) {
  const node = el(row.on ? "label" : "div", "set-row"), words = el("div", "set-words"), name = el("p", "set-name"), what = el("p", "small set-what");
  node.id = `set-${row.id}`;
  name.id = `${node.id}-name`;
  what.id = `${node.id}-what`;
  const [keys, draw, named] = settingKeys(row);
  named.id = row.id;
  named.setAttribute("aria-labelledby", name.id);
  named.setAttribute("aria-describedby", what.id);
  words.append(name, what);
  node.append(words, keys);
  const more = row.more && row.more();
  if (more) node.append(more);
  const made = {
    node, group, only: row.only || (() => true),
    // Everything it can be found by.
    text: () => [saysOf(row.name), saysOf(row.what), group.name, row.words, ...(row.some ? row.some.among : row.among || []).map(([, one]) => one)].join(" ").toLowerCase(),
    draw(wanted = []) {
      draw();
      litWords(name, saysOf(row.name), wanted);
      litWords(what, saysOf(row.what), wanted);
      what.classList.toggle("is-wrong", Boolean(row.wrong && row.wrong()));
      const off = Boolean(row.off && row.off());
      node.classList.toggle("is-off", off);
      for (const key of [named, ...named.querySelectorAll("button, input")]) if ("disabled" in key) key.disabled = off;
    },
  };
  settingsMade.push(made);
  return node;
}

function makeSettings() {
  settingsParts = theSettings();
  for (const group of settingsParts) {
    const part = el("section", "set-group"), name = el("h2", "set-title", group.name);
    part.setAttribute("aria-label", group.name);
    part.append(name, ...group.rows.map((row) => makeSetting(row, group)));
    if (group.note) part.append(el("p", "small set-note", group.note));
    group.part = part;
    const key = press("set-jump", () => part.scrollIntoView({ behavior: isCalm() ? "auto" : "smooth", block: "start" }), group.name);
    group.key = key;
    byId("settings-index").append(key);
    byId("settings-groups").append(part);
  }
}

// ---- Finding one

const wantedSettings = () => byId("settings-search").value.toLowerCase().split(/\s+/).filter(Boolean);

// Called whenever something that a setting shows has changed. Nothing is drawn while they are not on show.
function drawSettings() {
  if (byId("settings").hidden) return;
  const wanted = wantedSettings();
  let found = 0;
  for (const made of settingsMade) {
    const text = wanted.length ? made.text() : "";
    const fits = made.only() && wanted.every((one) => text.includes(one));
    made.node.hidden = !fits;
    found += fits;
    if (fits) made.draw(wanted);
  }
  for (const { part, key } of settingsParts) {
    part.hidden = !part.querySelector(".set-row:not([hidden])");
    key.disabled = part.hidden;
    // Not found is grey. What this ATLAS does not have is not in the list at all.
    key.hidden = !settingsMade.some((made) => made.group.part === part && made.only());
  }
  // Only settings are found here, so the changelog steps aside.
  byId("drops").hidden = wanted.length > 0;
  byId("settings-none").hidden = found > 0;
  byId("settings-none").textContent = "No setting says that. The field at the top of the window searches your music.";
  byId("settings").classList.toggle("is-searched", wanted.length > 0);
}

// Which part is on show, in the list at the left.
function markSettingsPart() {
  if (byId("settings").hidden || settingsTab !== "Settings") return;
  const box = scroller(), top = box.getBoundingClientRect().top + 120, atEnd = box.scrollTop > 0 && box.scrollTop + box.clientHeight >= box.scrollHeight - 2;
  const shown = settingsParts.filter(({ part }) => !part.hidden);
  const on = atEnd ? shown.at(-1) : shown.findLast(({ part }) => part.getBoundingClientRect().top <= top) || shown[0];
  for (const group of settingsParts) group.key.classList.toggle("is-on", group === on);
}

// ---- The changelog

const dropDay = (date) => (date ? new Date(`${date}T12:00`).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" }) : "Not out yet");
// How many of the earlier ones are there before the key for all of them is pressed.
const DROPS_SHOWN = 4;

// The lines of an update, and the key to its own screen when it has one (news-screen.js).
function dropLines(drop) {
  const box = el("div", "drop-lines");
  for (const [name, lines] of [["New", drop.new], ["Better", drop.better]]) {
    if (!lines.length) continue;
    const list = el("ul");
    list.append(...lines.map((line) => el("li", "", line)));
    box.append(el("p", "ma-label", name), list);
  }
  const news = drop.release && NEWS.find((one) => one.release === drop.release);
  if (news) {
    const key = press("ma-btn", () => openNews(newsFor(news)), "See it");
    key.dataset.release = drop.release;
    box.append(key);
  }
  return box;
}

// It is one line until it is pressed (Joey, Dec 25, 2026): the settings start right under it.
function openDrops(open) {
  byId("drops-whole").hidden = !open;
  byId("drop-open").setAttribute("aria-expanded", String(open));
  byId("drop-open").title = open ? "" : "What changed, and the updates before";
  if (open && !isCalm()) comeIn(byId("drops-whole"));
}

function makeDrops() {
  const [now, ...before] = CHANGES, number = el("span", "drop-number");
  number.append(el("span", "ma-label", "Update"), el("span", "drop-figure", String(now.update)), el("span", "ma-data", `Version ${now.version}`));
  byId("drop-open").append(number, el("span", "drop-title", now.name), el("span", "drop-sign"));
  byId("drop-open").addEventListener("click", () => openDrops(byId("drops-whole").hidden));
  byId("drop-words").prepend(dropLines(now), el("p", "ma-data", dropDay(now.date)));
  byId("drops-before").append(...before.map((drop, at) => {
    const row = el("details", "drop-before"), top = el("summary");
    top.append(el("span", "ma-data drop-which", String(drop.update)), el("span", "drop-name", drop.name), el("span", "ma-data drop-version", drop.version), el("span", "ma-data", dropDay(drop.date)));
    row.append(top, dropLines(drop));
    row.hidden = at >= DROPS_SHOWN;
    return row;
  }));
  const all = byId("drops-all");
  all.hidden = before.length <= DROPS_SHOWN;
  all.textContent = `All ${CHANGES.length} updates`;
  all.addEventListener("click", () => {
    for (const row of byId("drops-before").children) row.hidden = false;
    all.hidden = true;
  });
}

// ---- The log

async function copyLog() {
  const key = byId("log-copy"), words = byId("log").textContent;
  let done = true;
  try {
    await navigator.clipboard.writeText(words);
  } catch (unused) {
    // The web view keeps the clipboard to itself: the lines are marked and copied as by hand.
    const marked = getSelection();
    marked.selectAllChildren(byId("log"));
    done = document.execCommand("copy");
    marked.removeAllRanges();
  }
  key.textContent = done ? "Copied" : "Could not be copied";
  setTimeout(() => (key.textContent = "Copy it all"), 2000);
}

// ---- Opening and closing

function showSettings(name) {
  settingsTab = name;
  for (const tab of settingsTabs) {
    lightKey(tab, tab.textContent === name);
  }
  byId("settings-all").hidden = name !== "Settings";
  byId("settings-log").hidden = name !== "Log";
  byId("settings-roadmap").hidden = name !== "Roadmap";
  if (name === "Roadmap") drawRoadmap(byId("settings-roadmap"));
  if (name === "Log") byId("log").scrollTop = byId("log").scrollHeight;
  if (name !== "Settings") byId("settings-search").value = "";
  drawSettings();
  markSettingsPart();
}

async function openSettings(tab = "Settings") {
  // A page that was loaded anew goes back to them at once, before the last scripts have been read.
  await scriptsRead();
  if (byId("top").hidden || !byId("settings").hidden) return;
  // A search that still waits would close them again.
  clearTimeout(typing);
  closeNow();
  scrolledTo = scroller().scrollTop;
  byId("library").hidden = true;
  byId("settings").hidden = false;
  byId("settings-search").value = "";
  openDrops(false);
  // What a backup refused the last time is over.
  backupWrong = "";
  showSettings(tab);
  byId("go-settings").classList.add("is-on");
  drawBack();
  openSound();
  askUpdates();
  backupDoes();
}

// Called before anything else is put on show, so it closes the Now playing view too.
function closeSettings() {
  closeNow();
  if (byId("settings").hidden) return;
  byId("settings").hidden = true;
  byId("library").hidden = false;
  byId("go-settings").classList.remove("is-on");
  scroller().scrollTop = scrolledTo;
  drawBack();
}

document.addEventListener("DOMContentLoaded", () => {
  makeSettings();
  makeDrops();
  settingsTabs = SETTINGS_TABS.map((name) => {
    const tab = press("past-view", () => showSettings(name), name);
    return tab;
  });
  byId("settings-tabs").prepend(...settingsTabs);
  byId("log-copy").addEventListener("click", copyLog);
  byId("settings-search").addEventListener("input", () => {
    // From the Log or the Roadmap it leads back to where the settings are.
    if (settingsTab !== "Settings") {
      const words = byId("settings-search").value;
      showSettings("Settings");
      byId("settings-search").value = words;
    }
    drawSettings();
    markSettingsPart();
  });
  byId("settings-search").addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !event.target.value) return;
    // Only the words go. The next press leaves the settings, as ever.
    event.stopPropagation();
    event.target.value = "";
    drawSettings();
  });
  byId("settings").addEventListener("scroll", markSettingsPart, { passive: true });
  byId("rest").addEventListener("scroll", markSettingsPart, { passive: true });
  byId("go-settings").addEventListener("click", () => (byId("settings").hidden ? openSettings() : closeSettings()));
});
