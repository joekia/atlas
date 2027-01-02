// "Play there": what is picked here plays on another of your devices, and what plays here plays on (Joey, Jan 2, 2027: "Yes, build A").
//
// It is a row in the menu of a song, after "Add to queue", and of several that are picked. The menu turns into the list of the devices
// then (edit.js). An album, a playlist, the Daily mix and the other lists have a key for it, which opens the same list. Both are only
// there while ATLAS is open on another device. A note at the bottom left says what came of it, with "Control it" (notices.js).
//
// What is played is told as `{name, plays, given}`: what it is called, "play" for several songs, and `given`, which hands the songs and
// where they are from to what it is given, as the Play key of the same thing does.
//
// Read after connect.js. What it uses of the others it uses once something is pressed.
"use strict";

const thereDevices = (but) => (far.list?.on ? farOthers().filter((one) => one.here && one.device !== but && one.takes?.includes("load")) : []);
const thereSong = (song) => ({ name: song.title || "No title", given: (plays) => plays([song]) });

// ---- The list

const thereMenu = (what) => ({ head: "Play there", rows: () => thereDevices(what.but).map((device) => thereDevice(device, what)) });

// The row that leads to it, when there is a device to play on. `but` is one that is left out.
const thereRow = (what) => (thereDevices(what.but).length ? [["devices", "Play there", thereMenu(what), true]] : []);

function thereDevice(device, what) {
  const row = press("to-row", () => {
    closeEdit();
    playThere(device.device, farName(device), what);
  });
  row.setAttribute("role", "menuitem");
  row.dataset.device = device.device;
  fillDevice(row, device);
  return row;
}

// What it plays now is what goes when something else starts there. What says the same already is left alone, under a hand that presses.
function fillDevice(row, device) {
  const now = farShown(device), { song } = now, goes = farGoes(now), says = JSON.stringify([farName(device), song?.title, song?.artist, goes]);
  if (row.dataset.says === says) return;
  row.dataset.says = says;
  const words = el("span", "to-words"), line = el("span", "to-line");
  if (goes) line.append(playsMark());
  line.append(el("span", "to-song", song ? [song.title || "No title", goes && song.artist].filter(Boolean).join(" · ") : "Nothing is playing"));
  if (song && !goes) line.append(el("span", "to-rest", "· Paused"));
  words.append(el("span", "to-name", farName(device)), line);
  row.replaceChildren(farSign(farKind(device).sign), words);
}

// ---- The key

// Where the key of a list stands while there is a device to play on. It is empty otherwise.
function thereKey(what) {
  const place = el("span", "there-place");
  place.there = what;
  if (thereDevices().length) place.append(makeThereKey(what));
  return place;
}

function makeThereKey(what) {
  const key = press("ma-icon online-only there-key", () => openEdit(key, what.name, thereMenu(what)));
  buttonIcon(key, "devices", "Play there");
  key.setAttribute("aria-haspopup", "menu");
  key.setAttribute("aria-expanded", "false");
  return key;
}

// The list of the devices is another one now. The keys come and go with them, the others in the row making room.
function thereChanged() {
  const devices = thereDevices();
  for (const row of editMenu.querySelectorAll(".to-row")) {
    const device = devices.find((one) => one.device === row.dataset.device);
    row.disabled = !device;
    if (device) fillDevice(row, device);
  }
  // A list that a key has opened goes with the key.
  if (!devices.length && editMenu.querySelector(".to-row") && !editMenu.querySelector(".menu-back")) closeEdit();
  for (const place of everywhere(".there-place")) {
    const key = place.firstElementChild;
    if (devices.length && !key) {
      place.append(makeThereKey(place.there));
      thereEases(place.firstElementChild, [0, 1]);
    } else if (devices.length && key.leaves) {
      key.leaves.cancel();
      key.leaves = null;
    } else if (!devices.length && key && !key.leaves) {
      key.leaves = thereEases(key, [1, 0]);
      if (key.leaves) key.leaves.onfinish = () => key.remove();
      else key.remove();
    }
  }
  drawSeveral();
}

function thereEases(key, way) {
  if (isCalm() || !key.checkVisibility()) return null;
  const { width } = getComputedStyle(key), gap = getComputedStyle(key.parentElement.parentElement).columnGap;
  const ends = [{ width: "0px", marginRight: `-${gap}`, opacity: 0 }, { width, marginRight: "0px", opacity: 1 }];
  return key.animate(way.map((at) => ends[at]), { duration: 240, easing: "cubic-bezier(.22, .8, .24, 1)" });
}

// ---- What a press does

// The last press for each device. An earlier one that is still on its way says nothing any more.
const thereLast = new Map();

// Comes back with whether it plays there.
function playThere(id, called, { name, plays = "plays", given }) {
  return given(async (songs, from = null) => {
    const turn = {}, here = { icon: "devices", about: `there ${id}`, wide: true }, starts = shortNote({ ...here, before: "Starting on", name: called });
    thereLast.set(id, turn);
    stackComes(alone(starts));
    let why = "";
    try {
      await tauri.core.invoke("connect_play", { device: id, songs: songs.map((song) => song.id), at: 0, from });
    } catch (failed) {
      why = String(failed) || "It did not start.";
      note(`devices: nothing plays there. ${why}`);
    }
    if (thereLast.get(id) !== turn) return !why;
    // The bar may have that device in its hand already.
    const control = far.held !== id && { key: "Control it", act: () => controlThere(id, called) };
    stackTurns(starts, shortNote({ ...here, ...(why ? { wrong: why } : { name, words: `${plays} on ${called}`, ...control }) }), why ? NOTE_STAYS : NOTE_SHORT);
    return !why;
  });
}

function controlThere(id, called) {
  farControl(id);
  if (far.held !== id) farSay(`${called} can't be reached any more.`);
}
