// An album's own settings: the pencil on its page, and the panel it opens where the queue stands (Joey, Jan 1, 2027: "All under a
// settings menu next to the album options"). By the drawing in hub/album-settings-draft: the cover, the name, and importing the album
// again, which has a page of its own (reimport.js).
//
// Library Doctor does all of it on the NAS, one job at a time. What can be picked, every rule and most of the words come from the
// engine (engine/src/album.rs). What was done comes as a note like the others (notices.js), also when nobody waits for it here.
//
// Read after app.js and before library.js, whose functions it uses once things are pressed.
"use strict";

// How often the NAS is asked while a job of ours waits or works, and while it looks for covers or releases, in ms.
const JOBS_EVERY = 2000, LOOKS_EVERY = 1000;
// How long after the last letter the engine is asked what the folder would be called, in ms.
const FOLDER_SOON = 200;

const setClock = () => ({ now: Math.floor(Date.now() / 1000), ahead: -new Date().getTimezoneOffset() });

// ---- The pencil and the panel

// The album's page the panel is open for: `{place, album, head, light, key}`. A page that is drawn anew is another one, of the same place.
let setPage = null;
// What is known of the album since the panel was opened: what it has (`told`), what was found, what is picked of it, the fields.
let albumSet = null;

const setPanel = document.createElement("aside");
setPanel.className = "picks album-set";
setPanel.hidden = true;
setPanel.tabIndex = -1;
setPanel.setAttribute("aria-label", "Album settings");
byId("library").append(setPanel);

function albumSetKey(page) {
  const key = press("ma-icon online-only", () => (setPage?.place === page.place ? closeAlbumSet() : openAlbumSet(page)));
  buttonIcon(key, "edit", "Album settings");
  key.setAttribute("aria-expanded", String(setPage?.place === page.place));
  page.key = key;
  return key;
}

// The page of an album was drawn. When the panel is open for it, it goes on with this one.
function albumSetOn(page) {
  if (setPage?.place !== page.place) return;
  setPage = page;
  wearFind();
}

function openAlbumSet(page) {
  closeAlbumSet();
  setPage = page;
  albumSet = { at: "all", told: null, why: "", wrong: "", covers: null, picked: null, moving: true, folder: null };
  page.key.setAttribute("aria-expanded", "true");
  setPanel.hidden = false;
  drawSet();
  setPanel.focus({ preventScroll: true });
  askSet();
}

function closeAlbumSet() {
  if (!setPage) return;
  const { key } = setPage, held = setPanel.contains(document.activeElement) || document.activeElement === document.body;
  setPanel.hidden = true;
  key.setAttribute("aria-expanded", "false");
  Object.assign(albumSet, { picked: null, made: null });
  wearFind();
  clearTimeout(albumSet.looks);
  setPage = albumSet = null;
  setPanel.replaceChildren();
  if (held && key.isConnected) key.focus({ preventScroll: true });
}

// Another page is on show: the panel goes with the album it was open for.
function keepAlbumSet() {
  if (setPage && here !== setPage.place) closeAlbumSet();
}

document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || setPanel.hidden || byId("library").hidden || byId("ask").open) return;
  event.stopImmediatePropagation();
  closeAlbumSet();
}, { capture: true });

// What the album has now. Asked when the panel is opened, and after a job.
async function askSet() {
  const mine = albumSet;
  let told, why = "";
  try {
    told = await tauri.core.invoke("album_set", { id: setPage.place.id, ...setClock() });
  } catch (failed) {
    why = String(failed);
  }
  if (albumSet !== mine) return;
  knowJob(told?.job);
  Object.assign(albumSet, { told: told || albumSet.told, why });
  if (told) setFields();
  drawSet();
}

// Something that changes the album. The answer is the job that does it. A refusal is said, and nothing changes.
async function setDoes(act, what) {
  const mine = albumSet;
  albumSet.wrong = "";
  try {
    const job = await tauri.core.invoke(act, what);
    knowJob(job);
    return albumSet === mine ? job : null;
  } catch (why) {
    if (albumSet === mine) {
      albumSet.wrong = String(why);
      drawSet();
    }
    return null;
  }
}

// ---- What is in it

const setMark = () => {
  const mark = el("span", "set-moves");
  mark.innerHTML = signOf("play", 8);
  mark.append("Moves");
  return mark;
};

// A picture of a cover that the album has or could have. The engine hands it out like any cover.
function setPicture(path, moves) {
  const box = el("span", "set-picture"), picture = el("img", "cover");
  picture.alt = "";
  picture.addEventListener("error", () => picture.classList.add("is-missing"));
  picture.src = mediaBase + path;
  box.append(picture, ...(moves ? [setMark()] : []));
  return box;
}

const setKey = (words, act, more = "") => press(`ma-btn ${more}`.trim(), act, words);

function setKeys(...keys) {
  const line = el("div", "set-keys");
  line.append(...keys.filter(Boolean));
  return line;
}

// Words of which some are bold: `["The folder becomes ", ["(1994) Weezer"], "."]`.
function setSays(words, more = "") {
  const line = el("p", `set-say ${more}`.trim());
  line.append(...words.map((one) => (Array.isArray(one) ? el("b", "", one[0]) : one)));
  return line;
}

function setPart(label, side, ...nodes) {
  const part = el("section", "set-part"), head = el("h3", "ma-label", label);
  if (side) head.append(el("span", "", side));
  part.append(head, ...nodes.filter(Boolean));
  return part;
}

function setHead(title, small) {
  const head = el("div", "set-head"), name = el("h2", "picks-title", title), shut = press("ma-icon", closeAlbumSet);
  buttonIcon(shut, "out", "Close");
  if (small !== undefined) {
    const back = press("ma-icon", backToSet);
    buttonIcon(back, "back", "Back to the album's settings");
    name.append(el("small", "", small));
    head.append(back);
  }
  head.append(name, shut);
  return head;
}

// The job of this kind that is at the album, when there is one.
const setJob = (kind) => [...albumJobs.values()].find((job) => job.kind === kind && job.before === setPage.place.id);

// Takes the last change of this kind back, for as long as that can be done.
function undoKey(kind) {
  const job = albumSet.told.undo[kind];
  if (!job || setJob(kind)) return null;
  const key = setKey("Undo", () => {
    key.disabled = true;
    setDoes("album_set_undo", { job: job.job }).then((done) => done && drawSet());
  });
  key.title = job.words;
  return key;
}

const setAtIt = (job) => job && el("p", "set-works", job.words);

// The fields, with what the album is called. What was typed since stays.
function setFields() {
  const { title, disambig } = albumSet.told;
  if (!albumSet.form) {
    const form = el("form", "set-part"), field = (label, more) => {
      const box = el("label", "set-field"), input = textField(label, { maxLength: 200, ...more });
      box.append(el("span", "", label), input);
      input.addEventListener("input", nameTyped);
      return [box, input];
    };
    const [titleBox, titleField] = field("Title"), [disambigBox, disambigField] = field("Disambiguation", { placeholder: "blue album, deluxe, 2011 remaster" });
    const save = el("button", "ma-btn", "Save");
    save.type = "submit";
    Object.assign(albumSet, { form, titleField, disambigField, save, folderLine: el("p", "set-say") });
    form.append(el("h3", "ma-label", "Name"), titleBox, disambigBox, albumSet.folderLine, el("div"));
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      saveName();
    });
    albumSet.was = {};
  }
  if (!albumSet.was.title || !nameChanged()) {
    albumSet.titleField.value = title;
    albumSet.disambigField.value = disambig || "";
  }
  albumSet.was = { title, disambig: disambig || "" };
}

const typedName = () => ({ title: albumSet.titleField.value.trim(), disambig: albumSet.disambigField.value.trim() });
const nameChanged = () => Object.entries(typedName()).some(([part, words]) => words !== albumSet.was[part]);

function nameTyped() {
  const mine = albumSet;
  clearTimeout(albumSet.soon);
  if (nameChanged() && typedName().title) {
    albumSet.soon = setTimeout(async () => {
      const typed = typedName(), folder = await tauri.core.invoke("album_set_folder", { id: setPage?.place.id, ...typed }).catch(() => null);
      if (albumSet !== mine || JSON.stringify(typed) !== JSON.stringify(typedName())) return;
      albumSet.folder = folder;
      drawName();
    }, FOLDER_SOON);
  } else {
    albumSet.folder = null;
  }
  drawName();
}

// Save lights up once something is changed, and the line over it says what becomes of the folder.
function drawName() {
  const changed = nameChanged(), { title } = typedName(), job = setJob("name"), { folder, folderLine, save } = albumSet;
  const says = !title ? ["An album needs a title."]
    : !changed || !folder ? ["Tells albums of the same name apart. It stands under the title and in the folder's name."]
      : folder.moves ? ["The folder becomes ", [folder.name], ". The songs keep playing."] : ["The folder stays ", [folder.name], "."];
  folderLine.replaceChildren(...setSays(says).childNodes);
  save.disabled = !changed || !title || Boolean(job);
  save.classList.toggle("is-on", !save.disabled);
  albumSet.form.lastElementChild.replaceWith(setAtIt(job) || setKeys(save, changed ? null : undoKey("name")));
}

async function saveName() {
  if (albumSet.save.disabled) return;
  albumSet.save.disabled = true;
  if (await setDoes("album_set_name", { id: setPage.place.id, ...typedName() })) drawSet();
  else if (albumSet?.form) drawName();
}

function coverPart() {
  const { cover } = albumSet.told, job = setJob("cover"), now = el("div", "set-now");
  for (const [name, one] of [["Moving", cover.moving], ["Still", cover.still]]) {
    if (!one) continue;
    const figure = el("figure"), words = el("figcaption");
    words.append(el("b", "", name), el("span", "ma-data", one.facts));
    figure.append(setPicture(one.picture, name === "Moving"), words);
    now.append(figure);
  }
  return setPart("Cover", "", now.childNodes.length ? now : setSays(["It has no cover."]), setAtIt(job), setKeys(setKey("Look for covers", openCovers), undoKey("cover")));
}

function importPart() {
  const { found } = albumSet.told, match = el("div", "set-match");
  match.append(el("b", "", found.name), el("span", "ma-data", found.from), el("span", "ma-data", found.when));
  return setPart("Import", "", match, setAtIt(setJob("release")), setKeys(setKey("Import again", () => go({ kind: "reimport", id: setPage.place.id })), undoKey("release")),
    setSays(["Looks the album up anew. You see what would change before anything does."]));
}

// Draws the panel anew. The keyboard stays where it was when that is still there, and otherwise in the panel.
function drawSet() {
  const on = document.activeElement, held = setPanel.contains(on) && on, nameOf = (key) => key.getAttribute("aria-label") || key.textContent;
  const name = held && nameOf(held), typed = held && held.tagName === "INPUT" && [held.selectionStart, held.selectionEnd];
  const body = el("div", "set-body"), was = setPanel.querySelector(".set-body"), scrolled = was?.dataset.at === albumSet.at ? was.scrollTop : 0;
  const wrong = el("p", "small picks-said", albumSet.wrong);
  wrong.setAttribute("role", "status");
  body.dataset.at = albumSet.at;
  if (albumSet.at === "cover") {
    const [finds, foot] = coverPage();
    body.append(...finds);
    setPanel.replaceChildren(setHead("Cover", [albumSet.told.title, albumSet.told.year].filter(Boolean).join(" · ")), wrong, body, foot);
  } else {
    if (albumSet.told) {
      drawName();
      body.append(coverPart(), albumSet.form, importPart());
    } else {
      body.append(albumSet.why ? setSays([albumSet.why], "is-plain") : el("p", "set-works", "Asking the NAS"));
    }
    setPanel.replaceChildren(setHead("Album settings"), wrong, body);
  }
  body.scrollTop = scrolled;
  if (!held || setPanel.contains(document.activeElement) || held === setPanel) return;
  const again = setPanel.contains(held) ? held : [...setPanel.querySelectorAll("button:enabled")].find((key) => nameOf(key) === name);
  (again || setPanel).focus({ preventScroll: true });
  if (typed && again === held) held.setSelectionRange(...typed);
}

// ---- The covers that were found

async function openCovers() {
  Object.assign(albumSet, { at: "cover", wrong: "" });
  drawSet();
  setPanel.focus({ preventScroll: true });
  await lookForCovers(false);
  // Nobody has looked yet, or not for a month.
  if (albumSet?.covers && !albumSet.covers.looking && !albumSet.covers.looked && !albumSet.covers.why) lookForCovers(true);
}

function backToSet() {
  Object.assign(albumSet, { at: "all", picked: null, wrong: "", made: null });
  wearFind();
  drawSet();
  [...setPanel.querySelectorAll("button")].find((key) => key.textContent === "Look for covers")?.focus({ preventScroll: true });
}

// Asks for what was found. With `again` the NAS looks anew. While it looks, they come in one after the other.
async function lookForCovers(again) {
  const mine = albumSet;
  clearTimeout(albumSet.looks);
  if (again) {
    albumSet.covers = { ...(albumSet.covers || {}), looking: true };
    drawSet();
  }
  try {
    const covers = await tauri.core.invoke("album_set_covers", { id: setPage.place.id, again, ...setClock() });
    if (albumSet !== mine) return;
    albumSet.covers = covers;
    if (covers.looking) albumSet.looks = setTimeout(() => albumSet === mine && lookForCovers(false), LOOKS_EVERY);
  } catch (why) {
    if (albumSet !== mine) return;
    Object.assign(albumSet, { wrong: String(why), covers: { ...(albumSet.covers || { finds: [] }), looking: false } });
  }
  if (!pickedFind()) albumSet.picked = null;
  if (albumSet.at === "cover") drawSet();
}

const pickedFind = () => albumSet.covers?.finds?.find((find) => find.key === albumSet.picked) || null;

function pickFind(key) {
  Object.assign(albumSet, { picked: key, moving: true, made: null, wrong: "" });
  wearFind();
  drawSet();
}

// One row: a cover the album could have, or the one it has.
function findRow({ still, moves, name, from, facts, now, key = null }) {
  const made = albumSet.made && albumSet.made.key === key && key, row = press("set-find", () => pickFind(key)), words = el("span", "set-find-words"), title = el("b"), data = el("span", "set-find-facts", made ? albumSet.made.says : facts);
  title.append(el("span", "", name), ...(now ? [el("span", "set-chip", "Now")] : []));
  data.classList.toggle("is-made", Boolean(made));
  words.append(title, el("span", "small", from), data);
  row.append(still ? setPicture(still, moves) : el("span", "set-picture"), words);
  lightKey(row, key && key === (made ? albumSet.made.key : albumSet.picked));
  row.disabled = Boolean(albumSet.made);
  return row;
}

// The page with the covers, and its foot.
function coverPage() {
  const { covers, told } = albumSet, { cover } = told, has = cover[cover.shown], finds = covers?.finds || [], find = pickedFind(), looking = !covers || covers.looking;
  const list = el("div", "set-finds"), head = [];
  if (has) list.append(findRow({ still: has.picture, moves: Boolean(cover.moving), name: "What it has", from: cover.where, facts: cover.facts, now: true }));
  list.append(...finds.map(findRow));
  if (looking) {
    const wait = el("div", "set-find is-wait"), lines = el("span");
    lines.append(el("i"), el("i"));
    wait.append(el("span", "set-picture"), lines);
    list.append(wait);
    head.push(el("p", "set-works", "Looking on Apple Music and MusicBrainz"));
  } else if (covers.says) {
    const line = el("p", "set-looked");
    line.append(el("span", "", covers.says), press("link", () => lookForCovers(true), "Look again"));
    head.push(line);
  }
  if (!looking && covers.why) head.push(setSays([covers.why]));
  const none = !looking && !finds.length;
  const nodes = [...head, setPart("Finds", covers?.found || "", none && !covers.why && setSays(["Nothing found on Apple Music or MusicBrainz."], "is-plain"), list)];

  const foot = el("div", "set-foot"), cancel = setKey("Cancel", backToSet), use = setKey("Use this one", useFind, find ? "is-on" : "");
  use.disabled = !find;
  if (albumSet.made) {
    foot.append(setSays([[albumSet.made.name], albumSet.made.moving ? " is being made on the NAS." : " is being put in its place."]), setSays([albumSet.made.moving ? "It can take a while. A note says when it is there." : "A note says when it is there."]), setKeys(setKey("Shut", closeAlbumSet)));
  } else if (find) {
    foot.append(setSays([[find.name], find.moves ? " · it moves" : ` · still${find.side ? `, ${find.side} px` : ""}`]));
    if (find.moves) {
      const two = el("div", "set-two");
      two.setAttribute("role", "group");
      two.setAttribute("aria-label", "How it is taken");
      for (const [words, moving] of [["Moving", true], ["Still", false]]) {
        const key = press("", () => {
          albumSet.moving = moving;
          wearFind();
          drawSet();
        }, words);
        lightKey(key, albumSet.moving === moving);
        two.append(key);
      }
      foot.append(two, setSays([albumSet.moving ? "Moving: the NAS makes it first." : `Still: its printed cover${find.side ? `, ${find.side} px` : ""}. There at once.`]));
    } else if (has) {
      foot.append(setSays([cover.moving ? "The moving one it has now is put away." : "The one it has now is put away."]));
    }
    foot.append(setKeys(use, cancel));
  } else if (looking) {
    foot.append(setSays(["The finds are kept on the NAS for 30 days."]), setKeys(use, cancel));
  } else if (none) {
    foot.append(setSays(["The cover it has stays."]), setKeys(setKey("Look again", () => lookForCovers(true)), setKey("Shut", closeAlbumSet)));
  } else {
    foot.append(setSays(["Press one to see it on the album's page."]), setKeys(use, cancel));
  }
  return [nodes, foot];
}

async function useFind() {
  const find = pickedFind(), moving = find.moves && albumSet.moving;
  const job = await setDoes("album_set_cover", { id: setPage.place.id, key: find.key, moving });
  if (!job) return;
  Object.assign(albumSet, { made: { job: job.job, key: find.key, name: find.name, still: find.still, moving, says: madeSays(job, moving) }, picked: null });
  wearFind();
  drawSet();
}

const madeSays = (job, moving) => (job.state === "works" ? (moving ? "Being made on the NAS" : "On its way") : job.words);

// The album's page wears the cover that is looked at, over its own, and its light. One that was taken still stays until the album has it;
// one that moves has to be made, so the page goes back to what the album has.
let lookTurn = 0;
async function wearFind() {
  const { head, light, album } = setPage, sleeve = head.querySelector(".release-cover"), mine = ++lookTurn, find = pickedFind(), { made, moving } = albumSet;
  const film = find?.moves && moving, path = find ? (film && find.film) || find.still : made && !made.moving ? made.still : null;
  lightFrom(light, path ? [path] : lightCovers([album]));
  const old = () => sleeve.querySelector(".set-look")?.remove();
  if (!path) return old();
  const over = el("div", "set-look"), picture = el("img", "cover");
  picture.alt = "";
  picture.src = mediaBase + path;
  const came = await picture.decode().then(() => true, () => false);
  if (mine !== lookTurn) return;
  old();
  if (!came) return;
  over.append(picture, ...(find ? [el("span", "set-tag", `Looking at it${find.moves ? (film ? " · moving" : " · still") : ""}`)] : []), ...(film ? [setMark()] : []));
  sleeve.append(over);
}

// ---- What the NAS is at

// The jobs that were pressed here, or that an album on show had already, as the NAS told of them last, and all that it is at.
const albumJobs = new Map();
let jobsNow = { now: null, next: [], done: [] }, jobsAsked = 0, jobsAsking = false;

// It is asked about at once: some are done in a moment.
function knowJob(job) {
  if (!job) return;
  albumJobs.set(job.job, job);
  jobsAsked = 0;
}

// One that is over says so in a note (notices.js). What is on show of the album is asked for again.
async function lookForJobs() {
  if (!albumJobs.size || jobsAsking || !lineUp || performance.now() - jobsAsked < JOBS_EVERY) return;
  jobsAsking = true;
  try {
    jobsNow = await tauri.core.invoke("album_set_jobs");
    const all = [jobsNow.now, ...jobsNow.next, ...jobsNow.done].filter(Boolean), over = [];
    for (const [number, was] of [...albumJobs]) {
      const job = all.find((one) => one.job === number) || { ...was, state: "gone" };
      if (["waits", "works"].includes(job.state)) {
        albumJobs.set(number, job);
      } else {
        albumJobs.delete(number);
        over.push(job);
      }
    }
    if (over.length) noticesSoon();
    setJobs(over);
    reimportJobs(over);
  } catch (why) {
    note(`album settings: the NAS did not say how far it is. ${why}`);
  }
  jobsAsked = performance.now();
  jobsAsking = false;
}
setInterval(lookForJobs, 500);

function setJobs(over) {
  if (!albumSet) return;
  const { made } = albumSet, mine = over.filter((job) => [job.before, job.album_id].includes(setPage.place.id));
  if (made) {
    const job = albumJobs.get(made.job), ended = over.find((one) => one.job === made.job);
    if (job) made.says = madeSays(job, made.moving);
    if (ended) {
      albumSet.made = null;
      if (ended.state === "failed") albumSet.wrong = ended.words;
      wearFind();
      lookForCovers(false);
    }
  }
  if (mine.length) askSet();
  else drawSet();
}

// An album has another number in Navidrome now, or another cover. The places that lead to it follow, and what shows it is asked for
// again. The engine has done the same with all that it keeps.
function albumMoved({ before, album_id: id }) {
  for (const place of [here, ...drawn().map((was) => was.place)]) if (place && ["album", "reimport"].includes(place.kind) && place.id === before) place.id = id;
  for (const { place } of drawn()) place.stale = true;
  movesAnew(before);
  if (here && shown) refresh(true);
}
if (tauri.event) tauri.event.listen("album", ({ payload }) => albumMoved(payload));
