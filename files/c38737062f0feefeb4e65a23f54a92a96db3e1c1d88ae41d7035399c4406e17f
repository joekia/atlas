// ATLAS Connect: what each of your devices plays, and this PC as their remote control (Joey, Dec 27, 2026: "being able to see
// what device is playing what, then being able to control that device from another").
//
// The Rust side speaks with Atlas (engine/src/connect.rs) and tells the list here: "connect". Its key on the bar comes once
// Atlas has answered for the first time. The panel stands in the place at the right (side.js). A device that is pressed there is
// controlled from here: the bar then stands for it, and nothing else does. The queue, Now playing, the mini player and the
// keyboard's own music keys stay with this PC. Music that is put on here brings the bar back.
"use strict";

// `list` as it was told last, and when. `held` is the id of the device that the bar controls, `brings` of the one whose music is
// being brought here. `guesses` has how a device will stand once a press is done there: a press shows at once. `naming` is the
// device that is being given a name: {id, field, was, waits, wrong}.
const far = { list: null, told: 0, there: false, held: null, brings: null, said: "", hush: 0, guesses: new Map(), number: 0, naming: null };

const FAR_KINDS = {
  mac: { name: "Mac", on: "On the Mac", sign: "mac" }, windows: { name: "PC", on: "On the PC", sign: "pc" },
  iphone: { name: "iPhone", on: "On the iPhone", sign: "phone" }, ipad: { name: "iPad", on: "On the iPad", sign: "pad" },
};
const farKind = (device) => FAR_KINDS[device.kind] || { name: "A device", on: "Elsewhere", sign: "pc" };
const farName = (device) => device.name || farKind(device).name;
const farOthers = () => (far.list ? far.list.devices.filter((one) => one.device !== far.list.me) : []);
// The device that the bar controls, as it said last. Null: the bar is this PC's.
const farHeld = () => (far.held && farOthers().find((one) => one.device === far.held)) || null;
const farDoes = (device, what) => Boolean(device.here && device.song && device.takes?.includes(what));
const farGoes = (device) => Boolean(device.here && device.song && device.playing);
const farGives = (device) => Boolean(device.here && device.song && device.queue?.of > 0);
const farShown = (device) => far.guesses.get(device.device)?.device || device;

// Where its song is by now.
function farAt(device) {
  const guess = far.guesses.get(device.device), stands = guess?.device || device, since = guess ? guess.since : far.told;
  return Math.min((stands.at || 0) + (farGoes(stands) ? (performance.now() - since) / 1000 : 0), stands.song?.length || 0);
}

// For how long a device has been gone. The list says it once, so the time since then counts too.
function farAgo(device) {
  const minutes = Math.floor(((device.away || 0) + performance.now() - far.told) / 60000);
  return minutes < 1 ? "Just now" : minutes < 60 ? `${minutes} min ago` : minutes < 48 * 60 ? `${Math.floor(minutes / 60)} h ago` : `${Math.floor(minutes / 1440)} days ago`;
}

// ---- What the bar stands for

// The song, the signal and the keys that the bar shows: this PC's player's, or those of the device that is controlled.
function onBar() {
  const held = farHeld();
  if (!held) return { song: current(), serial: playing.serial, signal: playing.signal, keys: playing.keys };
  const device = farShown(held), name = farName(device), song = device.song || null, again = device.repeat || "off";
  const key = (sign, words, does, on) => ({ sign, words, can: farDoes(device, does), ...(on === undefined ? {} : { on }) });
  return {
    song: song && { ...song, album_id: song.albumId }, serial: `${device.device} ${device.queue?.index}`,
    signal: { format: device.sound || "Audio", mode: farKind(device).on, tone: "", more: `The sound comes out of ${name}. Its own ATLAS shows the signal path.` },
    keys: {
      play: farGoes(device) ? key("pause", `Pause on ${name}`, "pause") : key("play", `Play on ${name}`, "play"),
      previous: key("previous", `Previous on ${name}`, "previous"), next: key("next", `Next on ${name}`, "next"),
      love: { sign: "love", words: "Hearts are given on the device that plays", can: false, on: false },
      shuffle: key("shuffle", device.shuffle ? "Shuffle is on" : "Shuffle is off", "shuffle", Boolean(device.shuffle)),
      repeat: key(again === "one" ? "repeatOne" : "repeat", { all: "Repeat is on for the whole queue", one: "Repeat is on for this one song" }[again] || "Repeat is off", "repeat", again !== "off"),
    },
  };
}

function timeOnBar() {
  const held = farHeld();
  if (!held) return { length: songLength(), at: playingAt(), can: playing.can_jump };
  return { length: held.song?.length || 0, at: farAt(held), can: farDoes(held, "seek") };
}

// A press on the bar, or on the keyboard, for whichever player the bar stands for.
function pressBar(what) {
  if (farHeld()) return farSend(what);
  return { play: pressPlay, next: pressNext, previous: pressPrevious, shuffle: pressShuffle, repeat: pressRepeat }[what]();
}

function jumpOnBar(seconds) {
  const { length } = timeOnBar();
  return farHeld() ? farSend("seek", far.held, Math.min(Math.max(0, seconds), length)) : jumpTo(seconds);
}

// ---- Presses

// One press for one device. `play` plays or pauses, whichever is not so now.
async function farSend(key, id = far.held, at = 0) {
  const known = farOthers().find((one) => one.device === id);
  if (!known) return false;
  const device = { ...farShown(known), at: farAt(known) }, what = { to: id };
  let does = key, shows = true;
  if (key === "play") {
    does = farGoes(device) ? "pause" : "play";
    device.playing = does === "play";
  } else if (key === "seek") device.at = what.at = at;
  else if (key === "shuffle") device.shuffle = what.on = !device.shuffle;
  else if (key === "repeat") device.repeat = what.mode = { off: "all", all: "one" }[device.repeat || "off"] || "off";
  // Which song comes is the other one's to say.
  else shows = false;
  if (!farDoes(known, does)) return false;
  what.do = does;
  const mine = (far.number += 1), waits = () => far.guesses.get(id)?.number === mine;
  if (shows) {
    far.guesses.set(id, { number: mine, device, since: performance.now() });
    drawFar();
  }
  try {
    await tauri.core.invoke("connect_send", { what });
    if (shows && waits()) farSettle(id, device);
    return true;
  } catch (why) {
    farSay(String(why));
    return false;
  } finally {
    if (waits()) far.guesses.delete(id);
    drawFar();
  }
}

// What was done, until the list says so itself.
function farSettle(id, done) {
  const now = farOthers().map((one) => [one, farAt(one)]), time = performance.now();
  for (const [one, at] of now) Object.assign(one, { at, away: (one.away || 0) + time - far.told });
  far.told = time;
  const one = farOthers().find((other) => other.device === id);
  if (one && one.song?.id === done.song?.id) Object.assign(one, { playing: done.playing, shuffle: done.shuffle, repeat: done.repeat });
}

function farSay(words) {
  note(`devices: ${words}`);
  far.said = words;
  clearTimeout(far.hush);
  far.hush = setTimeout(() => {
    far.said = "";
    if (byId("bar-said").textContent === words) said("bar-said", "", false);
    drawDevices();
  }, 8000);
  if (!devicesOnShow()) said("bar-said", words, true);
  drawDevices();
}

function farControl(id) {
  const one = farOthers().find((other) => other.device === id);
  if (!one || !one.here || !one.song) return;
  Object.assign(far, { held: id, said: "" });
  note(`devices: the bar controls ${farName(one)}`);
  drawFar();
}

// Back to this PC. What plays on the other one goes on.
function farBack() {
  if (!far.held) return;
  far.held = null;
  note("devices: the bar is this PC's again");
  drawFar();
}

// Brings another device's queue here. The Rust side pauses that one once sound comes out here.
async function farBring(id) {
  if (far.brings) return;
  Object.assign(far, { brings: id, said: "" });
  drawDevices();
  try {
    await tauri.core.invoke("connect_here", { device: id });
    if (far.held === id) farBack();
  } catch (why) {
    farSay(String(why));
  }
  far.brings = null;
  drawDevices();
}

function tookFar(list) {
  const was = farHeld();
  Object.assign(far, { list, told: performance.now(), there: far.there || list.on === true });
  const held = farHeld();
  if (far.held && !held?.here) {
    farBack();
    saidForNow(`${farName(held || was || {})} can't be reached any more.`, 4000);
  }
  drawFar();
  thereChanged();
}

// The network came back, or is another one. A computer that slept is noticed by the engine itself.
addEventListener("online", () => tauri.core.invoke("connect_again").catch(() => {}));

async function askFar() {
  try {
    tookFar(await tauri.core.invoke("connect"));
  } catch (why) {
    note(`devices: ${why}`);
  }
}

// ---- A name of its own (Joey, Jan 2, 2027: "Both", to a name for a device and "Play there"). A device keeps its name itself. Another
// one is told it, so that one has to be there, and new enough to take it.

const canBeNamed = (id) => Boolean(far.list) && (id === far.list.me || farOthers().some((one) => one.device === id && one.here && one.takes?.includes("name")));

// Draws the cards with `draws`. The one of this device gets its new height by and by, and the others under it move with it.
function easesCard(id, draws) {
  const card = () => [...byId("devices").querySelectorAll(".device-field, .device-pen")].find((one) => one.matches(".device-field") || one.dataset.at === `pen ${id}`)?.closest(".device-card");
  const was = card(), from = was && getComputedStyle(was).height;
  draws();
  const now = card();
  if (!was || !now || isCalm()) return;
  const how = { duration: 200, easing: "cubic-bezier(.22, .8, .24, 1)" };
  now.animate([{ height: from }, { height: getComputedStyle(now).height }], how);
  for (const one of now.querySelectorAll(".device-help, .device-give")) one.animate([{ opacity: 0 }, { opacity: 1 }], how);
}

// The name becomes a field, where it stands.
function nameDevice(id, was) {
  if (far.naming?.waits) return;
  const field = el("input", "device-field");
  Object.assign(field, { type: "text", value: was, maxLength: 60, spellcheck: false, autocomplete: "off" });
  field.setAttribute("aria-label", `The name of ${was}`);
  field.dataset.at = "name";
  const names = { id, field, was, waits: false, wrong: "" };
  // Nothing is drawn anew under letters that are still being put together.
  for (const what of ["compositionstart", "compositionend"]) field.addEventListener(what, () => setTimeout(() => {
    if (far.naming?.field === field) far.naming.composes = what === "compositionstart";
    drawDevices();
  }));
  field.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.isComposing) return;
    // The pencil gets the keyboard back, and the same Enter would press it.
    event.preventDefault();
    giveName();
  });
  easesCard(id, () => {
    far.naming = names;
    drawDevices();
  });
  field.focus({ preventScroll: true });
  field.select();
}

function leaveName() {
  const { id } = far.naming;
  easesCard(id, () => {
    far.naming = null;
    drawDevices();
  });
  focusDevice(`pen ${id}`);
}

// Empty, it gives the device the name back that it came with.
async function giveName() {
  const it = far.naming, { id, field } = it, name = oneLine(field.value);
  if (it.waits) return;
  if (name === it.was) return leaveName();
  Object.assign(it, { waits: true, wrong: "" });
  field.readOnly = true;
  drawDevices();
  try {
    const list = await tauri.core.invoke("connect_name", { name, ...(id === far.list.me ? {} : { device: id }) });
    note("devices: one has another name");
    const held = byId("devices").contains(document.activeElement);
    easesCard(id, () => {
      far.naming = null;
      tookFar(list);
    });
    if (held) focusDevice(`pen ${id}`);
  } catch (why) {
    // It went away meanwhile, or the panel did.
    if (!devicesOnShow() || !canBeNamed(id)) {
      far.naming = null;
      return farSay(String(why));
    }
    Object.assign(it, { waits: false, wrong: String(why) });
    field.readOnly = false;
    drawDevices();
    focusDevice("name");
  }
}

// Before whatever else Esc is for.
addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || event.isComposing || !far.naming || event.target !== far.naming.field) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  if (!far.naming.waits) leaveName();
}, true);

function penKey(id, called) {
  const key = press("device-pen", () => nameDevice(id, called));
  key.innerHTML = `<svg width="12" height="12" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.edit}</svg>`;
  key.title = `Rename · ${called}`;
  key.setAttribute("aria-label", key.title);
  key.dataset.at = `pen ${id}`;
  return key;
}

// What stands under the field.
function nameKeys({ waits, wrong }) {
  const keys = el("div", "device-give"), save = press("ma-btn is-on", giveName, waits ? "One moment" : "Save"), leave = press("ma-btn", leaveName, "Cancel");
  save.disabled = leave.disabled = waits;
  [save.dataset.at, leave.dataset.at] = ["save name", "leave name"];
  keys.append(save, leave);
  const help = el("p", `small device-help${wrong ? " is-wrong" : ""}`, wrong || "Left empty, it has the name it came with.");
  if (wrong) help.setAttribute("role", "alert");
  return [help, keys];
}

// ---- The panel

const focusDevice = (at) => [...byId("devices").querySelectorAll("[data-at]")].find((one) => one.dataset.at === at)?.focus({ preventScroll: true });
const devicesOnShow = () => sideIsOpen() && inSide() === "devices";

function drawFar() {
  const held = farHeld();
  byId("device-held").textContent = held ? farName(held) : "";
  byId("volume").disabled = Boolean(held);
  byId("volume").closest(".bar-loud").classList.toggle("is-elsewhere", Boolean(held));
  const words = held && !nowIsOpen() ? "Devices" : "Now playing and lyrics";
  byId("open-now").title = words;
  byId("open-now").setAttribute("aria-label", words);
  drawDevicesKey();
  drawPlayer();
  drawWatchKeys();
  // Before the first word from the player its cover stays as the page before left it.
  if (held || !playing.settles) coverOnBar();
  drawTime();
  drawDevices();
}

function drawDevicesKey() {
  const held = farHeld(), on = devicesOnShow();
  byId("toggle-devices").parentElement.hidden = !far.there && !on;
  byId("toggle-devices").setAttribute("aria-pressed", String(on));
  sign("toggle-devices", "devices", on ? "Back to the queue" : held ? `Devices. You control ${farName(held)}` : "Devices");
}

const farSign = (name) => {
  const box = el("span", "device-sign");
  box.innerHTML = `<svg width="16" height="16" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[name]}</svg>`;
  return box;
};

function playsMark() {
  const mark = el("span", "plays-mark");
  mark.setAttribute("role", "img");
  mark.setAttribute("aria-label", "Plays now");
  mark.append(el("i"), el("i"), el("i"));
  return mark;
}

const farWho = (song) => [song.artist, song.album].filter(Boolean).join(" · ");

// "Play here", for a device that has something to bring.
function farHere(device) {
  const key = press("ma-btn device-key", () => farBring(device.device), far.brings === device.device ? "One moment" : "Play here");
  key.disabled = Boolean(far.brings);
  key.title = `Brings the music of ${farName(device)} to this PC`;
  key.dataset.at = `here ${device.device}`;
  return key;
}

// A device in the light of the cover of what it plays (Joey, Dec 29, 2026, of this card: "Show these by default instead of the
// condensed covers"). With `takes` a press on it anywhere but on its keys does that. `id` is there when it can be given a name, and
// `own` is this PC's card.
function deviceCard({ sign: name, id, own, called, song, goes, away, end, keys, takes, help, at }) {
  const card = el("div", "device-card"), top = el("div", "device-top"), what = el("div", "device-what"), words = el("div", "device-words"), title = el("p", "device-title");
  if (song?.cover) {
    const light = el("img", "device-light");
    light.alt = "";
    light.src = mediaBase + coverAddress(song.cover);
    card.append(light);
  }
  const naming = id && far.naming?.id === id ? far.naming : null, head = el("h3", "", called);
  head.title = called;
  top.append(farSign(name), ...(naming ? [naming.field] : [head, ...(id ? [penKey(id, called)] : []), ...(own ? [el("span", "device-own", "this PC")] : []), end]));
  if (goes) title.append(playsMark());
  title.append(el("span", "device-song", song ? song.title || "No title" : "Nothing is playing"));
  words.append(title);
  if (song) {
    words.append(el("p", "small", farWho(song)));
    what.append(coverImage(song.cover, null, song.album_id));
  }
  what.append(words);
  card.append(top, ...(naming ? nameKeys(naming) : []));
  if (!away) card.append(what);
  card.classList.toggle("is-away", Boolean(away));
  // (beside the field a press is not for the bar)
  if (takes && !naming) {
    const over = press("device-over", takes);
    over.title = help;
    over.setAttribute("aria-label", help);
    over.dataset.at = at;
    card.append(over);
  }
  if (keys) card.append(keys);
  return card;
}

// Where the sound goes.
function deviceRow({ sign: name, called, line, takes, help, end, at }) {
  const row = el("div", "device-row"), take = takes ? press("device-take", takes) : el("div", "device-take"), words = el("span", "device-words"), under = el("span", "small device-line");
  if (help) take.title = help;
  if (takes) take.dataset.at = at;
  words.append(el("span", "device-name", called));
  if (line) under.append(el("span", "", line)), words.append(under);
  take.append(farSign(name), words);
  row.append(take);
  if (end) row.append(end);
  return row;
}

function heldKeys(device) {
  const { keys } = onBar(), row = el("div", "device-keys");
  for (const what of ["previous", "play", "next"]) {
    const { sign: name, words, can } = keys[what], key = press(`ma-icon${what === "play" ? " is-main" : ""}`, () => farSend(what, device.device));
    buttonIcon(key, name, words);
    key.disabled = !can;
    key.dataset.at = `card ${what}`;
    row.append(key);
  }
  if (farGives(device)) row.append(farHere(device));
  return row;
}

const deviceKeys = (key, paused) => {
  const row = el("div", "device-keys");
  if (paused) row.append(el("span", "small", "Paused"));
  row.append(key);
  return row;
};

// What the panel was drawn from last, and the times on its cards, each with how it is asked for.
let devicesDrawn = "", devicesTop = null, deviceTimes = [];
function deviceTime(words) {
  const time = el("span", "ma-data");
  deviceTimes.push([time, words]);
  return time;
}
const ownTime = () => (current() ? `${clock(playingAt())} / ${clock(songLength())}` : "");
// The list can be a newer one by then, so the device is looked for anew.
function farTime(id) {
  const device = farOthers().find((one) => one.device === id);
  if (device && !device.here) return farAgo(device);
  return device?.song ? `${clock(farAt(device))} / ${clock(device.song.length || 0)}` : "";
}

function drawDevices() {
  if (document.readyState === "loading" || !devicesOnShow() || far.naming?.composes) return;
  // It went away, or is not new enough any more. What was sent to it still has its answer to come.
  if (far.naming && !far.naming.waits && !canBeNamed(far.naming.id)) far.naming = null;
  const held = farHeld(), own = current(), goes = playing.goes, others = farOthers().map(farShown);
  const now = JSON.stringify([others.map((one) => ({ ...one, at: 0, age: 0, away: 0 })), far.list?.on, far.list?.name, far.held, far.brings, far.said, far.naming && [far.naming.id, far.naming.waits, far.naming.wrong], own && [own.id, own.title, own.artist, own.album, own.cover], goes, { ...soundTold, speaker: Boolean(soundTold.speaker) }]);
  if (now === devicesDrawn) return;
  [devicesDrawn, deviceTimes] = [now, []];
  const box = byId("devices"), at = box.contains(document.activeElement) ? document.activeElement.dataset.at : null, scrolled = box.scrollTop, parts = [];
  const names = (id) => (canBeNamed(id) ? id : null), typed = far.naming && [far.naming.field.selectionStart, far.naming.field.selectionEnd];
  // This PC. Before the list is there its name is not known.
  const mine = { sign: "pc", id: names(far.list?.me), own: Boolean(far.list?.name), called: far.list?.name || "This PC", song: own, end: deviceTime(ownTime) };
  if (held) {
    const device = farShown(held);
    parts.push(deviceCard({ sign: farKind(device).sign, id: names(device.device), called: farName(device), song: onBar().song, goes: farGoes(device), end: el("span", "ma-data", "you control it"), keys: heldKeys(device) }));
  } else {
    parts.push(deviceCard({ ...mine, goes }));
  }
  if (far.said) parts.push(el("p", "small device-said is-wrong", far.said));
  parts.push(el("p", "ma-label device-part", "Your ATLAS"));
  if (held) {
    const back = press("ma-btn device-key", farBack, "Back");
    back.title = "The keys on the bar work here again";
    back.dataset.at = "back";
    parts.push(deviceCard({ ...mine, goes: own && goes, keys: deviceKeys(back, own && !goes) }));
  }
  for (const one of others) {
    if (held && one.device === held.device) continue;
    const can = one.here && one.song;
    parts.push(deviceCard({
      sign: farKind(one).sign, id: names(one.device), called: farName(one), song: one.here && one.song ? { ...one.song, album_id: one.song.albumId } : null, goes: farGoes(one), away: !one.here,
      end: deviceTime(() => farTime(one.device)), keys: farGives(one) ? deviceKeys(farHere(one), !farGoes(one)) : null,
      takes: can ? () => farControl(one.device) : null, help: `Control ${farName(one)} from here`, at: `take ${one.device}`,
    }));
  }
  if (!far.list?.on) parts.push(el("p", "small device-none", "Atlas can't be asked right now. Your devices come back by themselves."));
  else if (!others.length) parts.push(el("p", "small device-none", "ATLAS on your other devices shows here once it is open there."));
  parts.push(el("p", "ma-label device-part", "Sound of this PC"));
  const sounds = [{ name: "", called: "What the system plays through", sign: "speaker", chosen: !soundTold.devices.some((one) => one.chosen) }, ...soundTold.devices.map((one) => (one.name.endsWith(AIRPLAY) ? { ...one, called: one.name.slice(0, -AIRPLAY.length), line: "AirPlay", sign: "speaker" } : { ...one, called: one.name, sign: "box" }))];
  for (const one of sounds) {
    parts.push(deviceRow({ sign: one.sign, called: one.called, line: one.line, takes: one.chosen ? null : () => pickSound(one.name), help: one.chosen ? "" : "Play through this", end: one.chosen ? el("span", "ma-data device-used", "in use") : null, at: `sound ${one.name}` }));
  }
  if (soundTold.speaker) parts.push(speakerLoud());
  if (soundTold.said) parts.push(el("p", `small device-none${soundTold.wrong ? " is-wrong" : ""}`, soundTold.said));
  box.replaceChildren(...parts);
  // Another card is on top now: that is the one to look at.
  box.scrollTop = devicesTop === far.held ? scrolled : 0;
  devicesTop = far.held;
  if (at) focusDevice(at);
  if (at === "name" && far.naming) far.naming.field.setSelectionRange(...typed);
  drawDeviceTime();
}

// How loud the speaker is that is played to over AirPlay. The dial of the player bar stays what it is: this is the speaker's own.
const AIRPLAY = " (AirPlay)";
function speakerLoud() {
  const row = el("label", "device-loud"), slide = document.createElement("input");
  Object.assign(slide, { type: "range", className: "slide", min: 0, max: 100, step: 1, value: soundTold.speaker.volume });
  slide.dataset.at = "speaker loud";
  slide.addEventListener("input", () => {
    soundTold.speaker.volume = Number(slide.value);
    tauri.core.invoke("airplay_volume", { percent: soundTold.speaker.volume }).catch((why) => note(`airplay: ${why}`));
  });
  row.append(el("span", "small", "Speaker volume"), slide);
  return row;
}

function drawDeviceTime() {
  for (const [time, words] of deviceTimes) {
    const now = words();
    if (time.textContent !== now) time.textContent = now;
  }
}

// The panel came on show.
function devicesCame() {
  devicesDrawn = "";
  if (!far.naming?.waits) far.naming = null;
  drawDevices();
  askFar();
  openSound();
}

function connectDevices() {
  if (tauri.event) {
    tauri.event.listen("connect", async ({ payload }) => {
      await scriptsRead();
      tookFar(payload);
    });
  }
  scriptsRead().then(() => {
    askFar();
    // The other device tells where its song is only when that changes by more than the time does.
    setInterval(() => {
      const held = farHeld();
      if (held && farGoes(farShown(held))) drawTime();
      else if (devicesOnShow()) drawDeviceTime();
    }, 250);
  });
}
