// The queue, in the column at the right: the song that plays on a card of its own, then what comes after it, under
// the name of where it comes from. A song is pulled to another place, or taken out. At the foot is how long is left,
// when that is over, and the sleep timer.
//
// The order is the Rust side's (`queue_...`). Every song in the queue has a number there (`serials`) for as long as it
// is in it, so its row is kept from one change to the next, and slides to its new place.
//
// Read before library.js, whose functions it uses once there is a queue. app.js calls `drawQueue` whenever the queue
// is told anew.
"use strict";

// How many songs are drawn at first, and how many more each time the end of the list comes near.
const ROWS = 100;
// With more parts than this the songs are all mixed up, and one heading stands for all.
const MOST_PARTS = 6;
// How long the way back from clearing the queue is offered.
const REGRET = 12000;

const queueBox = byId("queue");
// The rows by their songs' numbers, and the card with the number of the song it is for.
let queueRows = new Map();
let queueCard = { serial: null };
let queueShown = ROWS;
let beforeOpen = false;
let clearedAt = -Infinity;
// Lets go of the row that is being pulled, when one is: the queue has changed under it.
let letRowGo = null;

// ---- Where the songs come from

const FROM_NAMES = { mix: "Daily mix", favorites: "Favorites", songs: "Songs", history: "History", thisday: "On this day", vibe: "Talk a vibe", chain: "How are these two connected?" };

// The place in the library that `from` names, or null.
function fromPlace({ kind, id }) {
  if (["album", "artist", "person", "playlist"].includes(kind)) return id ? { kind, id } : null;
  return { month: { kind: "playlists" }, mix: { kind: "mix" }, favorites: { kind: "favorites" }, songs: { kind: "songs", order: id || "title" }, search: { kind: "search", words: id || "" }, history: { kind: "history", words: id || "" }, thisday: { kind: "thisday" }, vibe: { kind: "vibe", words: id || "" }, chain: { kind: "chain", id: id || "" } }[kind] || null;
}

// Which part of the queue a song belongs to: added by hand, lined up by autoplay, or from where it was played.
const partOf = (song) => (song.auto ? "auto" : song.added ? "added" : "from");

// `again` is true for a source that has its heading further up already: it gets a line.
function partHead(part, songs, again) {
  const head = el("div", `queue-part is-${part}`);
  const words = el("div", "queue-part-words");
  if (part === "mixed") {
    head.append(el("p", "ma-label", "Next, all mixed"), el("span", "ma-data", songs));
    return head;
  }
  if (part === "from") {
    const from = queue.from || {};
    const name = from.name || FROM_NAMES[from.kind];
    const place = fromPlace(from);
    if (again) {
      const line = el("p", "ma-label", name && place ? "From " : name ? `From ${name}` : "Next");
      if (name && place) {
        const back = press("queue-back", () => goTo(place), name);
        line.append(back);
      }
      head.append(line);
      return head;
    }
    // How far the queue is in the album or the playlist, whatever was lined up in between.
    const theirs = queue.songs.map((song, at) => [song, at]).filter(([song]) => partOf(song) === "from");
    const done = theirs.filter(([, at]) => at <= queue.at).length;
    words.append(el("p", "ma-label", name ? (queue.shuffle ? "Shuffled, from" : "From") : "Next"));
    if (name) {
      const line = el("p", "queue-part-name");
      const title = place ? press("link", () => goTo(place)) : el("span");
      title.textContent = title.title = name;
      line.append(title, el("span", "ma-data", `${done} of ${theirs.length}`));
      words.append(line);
    }
    head.append(words);
    if (from.cover) {
      const cover = place ? press("queue-part-cover", () => goTo(place)) : el("span", "queue-part-cover");
      if (place) cover.title = `Open ${name || "it"}`;
      if (place) cover.setAttribute("aria-label", cover.title);
      if (DIAL_WAYS[from.kind]) {
        // The song that plays, or the last one of them that did (dial.js).
        const at = Math.max(0, done - 1);
        cover.append(songCover(theirs[at][0]));
        smallDial(cover, dialPlace(at, theirs.length));
      } else {
        cover.append(coverImage(from.cover, 0, from.kind === "album" ? from.id : ""));
      }
      head.append(cover);
    }
    return head;
  }
  words.append(el("p", "ma-label", part === "auto" ? "Autoplay" : "Added by you"));
  if (part === "auto") words.append(el("p", "small", autoplay.strength ? "Songs that fit the last ones" : "Any songs from the library"));
  head.append(words, el("span", "ma-data", songs));
  return head;
}

// ---- One song

const songAt = (row) => Number(row.dataset.at);
// The place after the song that plays, as it is now: the next song may have come while a menu was open.
const nextPlace = () => (queue.at ?? -1) + 1;

function playFromQueue(row, song) {
  if (!lineUp && !savedIds.has(song.id)) {
    queueRefuses("This song needs a connection.", false);
    return;
  }
  playsAsked += 1;
  farBack();
  change(tauri.core.invoke("queue_jump", { at: songAt(row) }));
}

function takeOut(row) {
  change(tauri.core.invoke("queue_remove", { at: songAt(row) }));
}

// Moves the song of a row to another place among the ones to come. True when it went.
function moveInQueue(row, to) {
  const at = songAt(row);
  if (to === at || Math.min(at, to) < nextPlace() || to >= queue.songs.length) return;
  return change(tauri.core.invoke("queue_move", { at, to }));
}

// What else can be done with a song: from its key with three dots, or a press with the other button.
function songMenu(from, row, song, at) {
  const all = [];
  if (songAt(row) > nextPlace()) all.push(["playNext", "Play next", () => moveInQueue(row, nextPlace())]);
  if (lineUp) all.push(...thereRow(thereSong(song)), ["listAdd", "Add to playlist", () => addToPlaylist([song])]);
  all.push(...songLeads(song, row.querySelector(".cover")), ["out", "Take out of the queue", () => takeOut(row)]);
  openEdit(from, `"${song.title || "No title"}"`, all, at);
}

// The song on the player bar has the same menu, on its name, its cover and the line under them (Joey, Dec 31, 2026: "make it so a right
// click on the song name will give the same submenu"). A finger that is held there does it too.
document.querySelector(".bar-song").addEventListener("contextmenu", (event) => {
  const { song } = onBar(), row = event.currentTarget, from = byId("title");
  if (!song || event.target.closest(".ma-icon")) return;
  event.preventDefault();
  const box = from.getBoundingClientRect(), at = event.clientX || event.clientY ? { x: event.clientX, y: event.clientY } : { x: box.left, y: box.top };
  if (!farHeld()) {
    row.dataset.at = queue.at;
    return songMenu(from, row, song, at);
  }
  // The queue of another device, and its radio, are not this one's to change.
  const leads = songLeads(song).filter(([sign]) => ["albums", "artists"].includes(sign));
  if (lineUp) leads.unshift(...thereRow({ ...thereSong(song), but: far.held }), ["listAdd", "Add to playlist", () => addToPlaylist([song])]);
  if (leads.length) openEdit(from, `"${song.title || "No title"}"`, leads, at);
});

function queueRow(song) {
  const row = el("div", "queue-row");
  row.dataset.song = song.id;
  const grip = press("queue-grip ma-data", (event) => event.stopPropagation());
  grip.title = "Pull to move";
  grip.addEventListener("keydown", async (event) => {
    const by = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    if (!event.repeat && (await moveInQueue(row, songAt(row) + by))) grip.focus({ preventScroll: true });
  });
  const name = press("queue-song", () => playFromQueue(row, song));
  name.append(el("span", "queue-title", song.title || "No title"), el("span", "small", [song.artist, song.album].filter(Boolean).join(" · ")));
  const more = press("queue-more", () => songMenu(more, row, song));
  buttonIcon(more, "dots", `More · ${song.title || "No title"}`);
  more.setAttribute("aria-haspopup", "menu");
  const out = press("queue-out", () => takeOut(row));
  buttonIcon(out, "out", `Take "${song.title || "No title"}" out of the queue`);
  const end = el("div", "queue-end");
  end.append(el("span", "ma-data", song.seconds ? clock(song.seconds) : ""), more, out);
  const cover = songCover(song);
  cover.draggable = false;
  row.append(grip, cover, name, end);
  row.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    songMenu(more, row, song, { x: event.clientX, y: event.clientY });
  });
  row.addEventListener("pointerdown", (event) => pullRow(row, event));
  return row;
}

// The song that plays: larger, in the light of its cover, with how far it is.
function nowCard(song) {
  const card = el("div", "queue-row queue-now is-current");
  card.dataset.song = song.id;
  const light = coverImage(song.cover);
  light.className = "queue-light";
  const cover = songCover(song);
  const name = press("queue-song", () => openNow());
  name.title = "Now playing and lyrics";
  name.append(el("span", "queue-title", song.title || "No title"), el("span", "small", [song.artist, song.album].filter(Boolean).join(" · ")));
  const more = press("queue-more", () => songMenu(more, card, song));
  buttonIcon(more, "dots", `More · ${song.title || "No title"}`);
  more.setAttribute("aria-haspopup", "menu");
  card.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    songMenu(more, card, song, { x: event.clientX, y: event.clientY });
  });
  const far = el("i", "queue-far");
  card.append(light, cover, name, more, far);
  return card;
}

// ---- How it goes over into the next song

// What there is to say of it is the Rust side's (`mixes` in engine/src/bar.rs).
function drawMix() {
  const on = Boolean(queue.mix), key = byId("queue-mix"), line = byId("queue-mixes"), says = playing.mix;
  sign("queue-mix", "mix", on ? "Songs mix into each other. Bit-perfect up to the mix and after it" : "Mix songs into each other");
  if ((key.getAttribute("aria-pressed") === "true") !== on) {
    lightKey(key, on);
    // What it says of shuffle and autoplay has to do with it.
    drawAutoplay();
  }
  line.hidden = !says;
  line.classList.toggle("is-mixing", Boolean(says) && says.on);
  if (says) [byId("queue-mixes-said").textContent, byId("queue-mixes-tempo").textContent] = [says.words, says.tempo];
}

// ---- All of it

// Draws the queue as it was last told. Rows that were there are kept, and slide to where they are now.
function drawQueue() {
  if (letRowGo) letRowGo();
  const { songs, serials, at } = queue;
  const first = at === null ? 0 : at + 1;
  const were = new Map();
  for (const [serial, row] of queueRows) if (row.isConnected) were.set(serial, row.getBoundingClientRect().top);
  const scrolled = queueBox.scrollTop;
  const kept = new Map();
  const rowFor = (nth) => {
    const row = queueRows.get(serials[nth]) || queueRow(songs[nth]);
    kept.set(serials[nth], row);
    row.dataset.at = nth;
    row.style.transform = "";
    row.classList.remove("is-held");
    row.classList.toggle("is-auto", Boolean(songs[nth].auto));
    row.classList.toggle("is-before-now", nth < first);
    const grip = row.firstElementChild;
    grip.textContent = nth + 1;
    grip.disabled = nth < first;
    grip.setAttribute("aria-label", `${songs[nth].title || "No title"}, number ${nth + 1}. Up and down arrows move it`);
    return row;
  };
  // The song that plays has a card, which stays while the list under it is scrolled.
  const song = current();
  const anew = (song ? serials[at] : null) !== queueCard.serial;
  if (anew) {
    queueCard = song ? { serial: serials[at], card: nowCard(song) } : { serial: null };
    byId("queue-now").replaceChildren(...(song ? [queueCard.card] : []));
    if (song) comeIn(queueCard.card);
  }
  if (song) queueCard.card.dataset.at = at;
  byId("queue-now-part").hidden = !song;
  drawMix();
  const all = [];
  // The songs before this one are out of the way until they are asked for.
  const before = at || 0;
  if (before === 0) beforeOpen = false;
  const key = byId("queue-before");
  key.hidden = before === 0;
  key.setAttribute("aria-expanded", String(beforeOpen));
  key.title = `${beforeOpen ? "Hide" : "Show"} the ${plural(before, "song", "songs")} before this one`;
  byId("queue-before-count").textContent = before;
  if (beforeOpen) {
    const head = el("div", "queue-part is-before");
    head.append(el("p", "ma-label", "Before this one"));
    all.push(head);
    for (let nth = Math.max(0, before - queueShown); nth < before; nth += 1) all.push(rowFor(nth));
  }
  // A heading wherever the songs come from somewhere else than the one before. When they are all mixed up there is one
  // for all of them.
  let runs = [];
  for (let nth = first; nth < songs.length; nth += 1) {
    const part = partOf(songs[nth]);
    if (!runs.length || runs[runs.length - 1].part !== part) runs.push({ part, at: nth, count: 0 });
    runs[runs.length - 1].count += 1;
  }
  if (runs.length > MOST_PARTS) runs = [{ part: "mixed", at: first, count: songs.length - first }];
  const last = Math.min(songs.length, first + queueShown);
  const seen = new Set();
  for (let nth = first; nth < last; nth += 1) {
    if (runs.length && runs[0].at === nth) {
      const { part, count } = runs.shift();
      all.push(partHead(part, count, seen.has(part)));
      seen.add(part);
    }
    all.push(rowFor(nth));
  }
  if (song && first >= songs.length) {
    const next = queue.repeat === "all" ? "Then the queue starts over." : queue.repeat === "one" ? "This song repeats." : autoplay.on ? "Autoplay lines up songs that fit before this one ends." : "Nothing comes after this song.";
    all.push(el("p", "small queue-rest", next));
  }
  if (last < songs.length) all.push(el("p", "small queue-rest", `and ${plural(songs.length - last, "more song", "more songs")}`));
  const gone = [...queueRows].filter(([serial, row]) => !kept.has(serial) && row.isConnected).map(([, row]) => [row, row.offsetTop]);
  const held = queueBox.contains(document.activeElement) ? document.activeElement : null;
  queueRows = kept;
  queueBox.replaceChildren(...all);
  queueBox.scrollTop = scrolled;
  if (anew && scrolled > 0) {
    // Songs went from above. What was in sight stays where it was. After a jump far down there is none of it left.
    const edge = queueBox.getBoundingClientRect().top;
    const still = [...were].find(([serial, top]) => top >= edge && kept.has(serial));
    queueBox.scrollTop = still ? scrolled + kept.get(still[0]).getBoundingClientRect().top - still[1] : 0;
    if (!still) queueShown = ROWS;
  }
  // The keyboard stays with the song it was on, or with the one in its place.
  if (held) {
    const other = held.isConnected ? held : [...queueBox.querySelectorAll(".queue-row .queue-out")].find((out) => songAt(out.closest(".queue-row")) >= songAt(held.closest(".queue-row") || queueBox));
    if (other) other.focus({ preventScroll: true });
  }
  settleRows(were);
  fadeRows(gone, scrolled);
  markFiles();
  drawQueueKeys();
  drawQueueTime();
}

// Every row slides from where it stood to where it stands. One that is new comes up in its place.
function settleRows(were) {
  if (isCalm() || !queueBox.offsetParent) return;
  const box = queueBox.getBoundingClientRect();
  for (const [serial, row] of queueRows) {
    const now = row.getBoundingClientRect();
    const was = were.get(serial);
    if (now.top > box.bottom && !(was < box.bottom)) break;
    if (was === undefined) {
      if (were.size) comeIn(row, 260);
    } else if (Math.abs(was - now.top) > 1) {
      row.animate([{ transform: `translateY(${was - now.top}px)` }, { transform: "none" }], { duration: 300, easing: "cubic-bezier(.25, .7, .2, 1)" });
    }
  }
}

// Rows that are gone from the list fade where they stood.
function fadeRows(gone, scrolled) {
  if (isCalm() || !queueBox.offsetParent) return;
  for (const [row, top] of gone) {
    if (top + 60 < scrolled || top > scrolled + queueBox.clientHeight) continue;
    row.classList.add("is-gone");
    row.setAttribute("aria-hidden", "true");
    row.style.top = `${top + queueBox.scrollTop - scrolled}px`;
    queueBox.append(row);
    row.animate([{ opacity: 1 }, { opacity: 0, transform: "translateX(14px)" }], { duration: 200, easing: "ease-in" }).finished.then(() => row.remove(), () => row.remove());
  }
}

// Draws every row anew: covers that could not be read while there was no connection are asked for again.
function drawQueueAnew() {
  queueRows = new Map();
  queueCard = { serial: null };
  drawQueue();
}

function drawQueueKeys() {
  const { songs, at } = queue;
  const rest = songs.length - (at === null ? 0 : at + 1);
  byId("queue-count").textContent = songs.length ? songs.length : "";
  byId("queue-clear").disabled = rest === 0;
  byId("queue-keep").disabled = songs.length === 0;
  const empty = offlineStart ? "No saved queue for this account." : "Nothing is lined up. Press a song in an album or in a search.";
  said("queue-said", songs.length ? "" : empty, false);
  byId("queue-foot").hidden = songs.length === 0;
  const regret = queue.cleared > 0 && performance.now() - clearedAt < REGRET;
  unfold(byId("queue-cleared"), regret);
  if (regret) byId("queue-cleared-said").textContent = `${plural(queue.cleared, "song", "songs")} cleared.`;
}

// Opens or closes a part of the panel: it grows, and what is under it gives way.
function unfold(part, open) {
  if (Boolean(part.unfolded) === open) return;
  part.unfolded = open;
  part.hidden = false;
  if (isCalm() || !part.offsetParent) {
    part.hidden = !open;
    return;
  }
  const way = [{ height: "0px", paddingBlock: "0px", marginBottom: "-10px", opacity: 0 }, { height: `${part.clientHeight}px`, opacity: 1 }];
  part.classList.add("is-unfolding");
  part.animate(open ? way : way.reverse(), { duration: 240, easing: "cubic-bezier(.3, 0, .1, 1)" }).finished.then(() => {
    if (part.unfolded !== open) return;
    part.hidden = !open;
    part.classList.remove("is-unfolding");
  });
}

// ---- How long is left

const hours = (seconds) => {
  const minutes = Math.max(1, Math.round(seconds / 60));
  const whole = Math.floor(minutes / 60);
  return [whole && `${whole} h`, minutes % 60 && `${minutes % 60} min`].filter(Boolean).join(" ");
};
const dayTime = (seconds) => new Date(seconds * 1000).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });

// The line under the card, four times a second, as often as the player says where the song is (`drawTime`): by less than
// half a dot of the screen each time. It slid from second to second, and for that the web view put the whole window
// together anew at every frame of the screen. It still slides after a jump.
const FAR_SLIDES = 1000;
function drawQueueFar(length, at) {
  const line = queueCard.card && queueCard.card.lastElementChild, now = performance.now(), far = length ? Math.min(1, at / length) : 0;
  if (!line || now < line.slides) return;
  const jumps = Math.abs(far - (line.far || 0)) * length > 3;
  if (jumps) line.slides = now + FAR_SLIDES;
  line.far = far;
  line.classList.toggle("is-sliding", jumps);
  line.style.transform = `scaleX(${far.toFixed(4)})`;
}

// The foot: once every second, and whenever the queue is drawn.
function drawQueueTime() {
  const song = current();
  if (!queueBox.offsetParent || !queue.songs.length) return;
  const length = songLength();
  const at = playingAt();
  drawQueueFar(length, at);
  const first = queue.at === null ? 0 : queue.at + 1;
  // Added up once for each time the queue is told.
  queue.toCome ??= queue.songs.slice(first).reduce((sum, one) => sum + (one.seconds || 0), 0);
  queue.whole ??= queue.songs.reduce((sum, one) => sum + (one.seconds || 0), 0);
  const left = Math.max(0, length - at);
  const now = Date.now() / 1000;
  const { sleep, repeat } = queue;
  // What is left, and the time it will be then.
  let words;
  if (sleep === "song") words = ["Stops after this song", dayTime(now + left)];
  else if (sleep) words = [`Stops in ${hours(sleep - now)}`, `about ${dayTime(sleep)}`];
  else if (repeat !== "off") words = [repeat === "one" ? "This song repeats" : `${hours(queue.whole)}, over and over`, ""];
  else words = [`${hours(left + queue.toCome)} left`, `until ${dayTime(now + left + queue.toCome)}`];
  if (byId("queue-left").textContent !== words[0]) byId("queue-left").textContent = words[0];
  if (byId("queue-until").textContent !== words[1]) byId("queue-until").textContent = words[1];
  byId("queue-until").hidden = !words[1];
  byId("queue-sleep").classList.toggle("is-on", Boolean(sleep));
  sign("queue-sleep", "moon", sleep ? "The sleep timer is on" : "Sleep timer");
}
setInterval(drawQueueTime, 1000);

function openSleep() {
  const set = (minutes) => () => change(tauri.core.invoke("queue_sleep", { minutes }));
  const rows = [["songs", "After this song", set(0)], ...[15, 30, 45, 60].map((minutes) => ["moon", minutes === 60 ? "In an hour" : `In ${minutes} minutes`, set(minutes)])];
  if (queue.sleep) rows.push(["out", "Switch it off", set(null)]);
  openEdit(byId("queue-sleep"), "the sleep timer", rows);
}

// ---- Pulling a song to another place

// A press on a row that moves up or down by more than a few points holds the row: it goes with the pointer, and the
// others make room. Let go, it stays there.
function pullRow(row, down) {
  const buttons = down.target.closest(".queue-end");
  if (down.button !== 0 || buttons || row.classList.contains("is-before-now")) return;
  const rows = [...queueBox.querySelectorAll(".queue-row:not(.is-before-now, .is-gone)")];
  const mine = rows.indexOf(row);
  if (mine < 0) return;
  const first = queue.at === null ? 0 : queue.at + 1;
  const scrolledFrom = queueBox.scrollTop;
  const places = rows.map((one) => one.offsetTop);
  // The headings between the rows make room too.
  const heads = [...queueBox.querySelectorAll(".queue-part")].map((head) => [head, head.offsetTop]);
  const high = row.offsetHeight;
  const from = queue.songs;
  let held = false;
  let to = mine;
  let pointer = down.clientY;
  let rolling = 0;
  const follow = () => {
    const by = pointer - down.clientY + queueBox.scrollTop - scrolledFrom;
    const top = places[mine] + by;
    // It goes to the place it is nearest to.
    to = mine;
    while (to + 1 < rows.length && top > (places[to] + places[to + 1]) / 2) to += 1;
    while (to > 0 && top < (places[to] + places[to - 1]) / 2) to -= 1;
    row.style.transform = `translateY(${by}px)`;
    rows.forEach((one, nth) => {
      if (one === row) return;
      const room = nth > mine && nth <= to ? -high : nth < mine && nth >= to ? high : 0;
      one.style.transform = room ? `translateY(${room}px)` : "";
    });
    for (const [head, top] of heads) {
      const room = top > places[mine] && top < places[to] ? -high : top < places[mine] && top > places[to] ? high : 0;
      head.style.transform = room ? `translateY(${room}px)` : "";
    }
  };
  // Near an end of the list the list moves on, for as long as the row is held there.
  const roll = () => {
    rolling = 0;
    const box = queueBox.getBoundingClientRect();
    const by = pointer < box.top + 36 ? -7 : pointer > box.bottom - 36 ? 7 : 0;
    if (!held || !by) return;
    queueBox.scrollTop += by;
    follow();
    rolling = requestAnimationFrame(roll);
  };
  const move = (event) => {
    pointer = event.clientY;
    if (!held) {
      if (Math.abs(pointer - down.clientY) < 6) return;
      held = true;
      letRowGo = () => end();
      closeEdit();
      row.setPointerCapture(down.pointerId);
      row.classList.add("is-held");
      queueBox.classList.add("is-pulled");
    }
    event.preventDefault();
    follow();
    if (!rolling) rolling = requestAnimationFrame(roll);
  };
  const end = async (event) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", end);
    window.removeEventListener("keydown", stop, true);
    cancelAnimationFrame(rolling);
    letRowGo = null;
    if (!held) return;
    held = false;
    queueBox.classList.remove("is-pulled");
    // The press that ends here is not a press on the song.
    window.addEventListener("click", swallow, true);
    setTimeout(() => window.removeEventListener("click", swallow, true), 0);
    // The rows stay where they were pulled to until the queue is drawn as it is then.
    if (event && event.type === "pointerup" && to !== mine && queue.songs === from && (await moveInQueue(row, first + to))) return;
    const were = new Map([...queueRows].map(([serial, one]) => [serial, one.getBoundingClientRect().top]));
    for (const one of [...rows, ...heads.map(([head]) => head)]) one.style.transform = "";
    row.classList.remove("is-held");
    settleRows(were);
  };
  const swallow = (event) => {
    event.stopPropagation();
    event.preventDefault();
  };
  const stop = (event) => {
    if (event.key !== "Escape" || !held) return;
    event.stopImmediatePropagation();
    end(event);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", end);
  window.addEventListener("keydown", stop, true);
}

// ---- Its keys

sign("queue-fit", "fit", "How closely songs fit");
sign("queue-keep", "listAdd", "Keep as playlist");
sign("queue-clear", "bin", "Clear what comes after this song");
byId("queue-before-sign").innerHTML = `<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.before}</svg>`;
byId("queue-before").addEventListener("click", () => {
  beforeOpen = !beforeOpen;
  drawQueue();
  // The last of them are the ones to look at.
  const now = queueBox.querySelector(".queue-part:not(.is-before)");
  if (beforeOpen) queueBox.scrollTop = now ? Math.max(0, now.offsetTop - queueBox.clientHeight * 0.7) : queueBox.scrollHeight;
});
byId("queue-fit").addEventListener("click", () => {
  const open = byId("queue-fit").getAttribute("aria-expanded") !== "true";
  unfold(byId("queue-fit-part"), open);
  byId("queue-fit").setAttribute("aria-expanded", String(open));
  byId("queue-fit").classList.toggle("is-on", open);
});
byId("queue-mix").addEventListener("click", () => change(tauri.core.invoke("queue_mix", { on: !queue.mix })));
byId("queue-keep").addEventListener("click", () => addToPlaylist(queue.songs));
byId("queue-clear").addEventListener("click", async () => {
  clearedAt = performance.now();
  if (await change(tauri.core.invoke("queue_clear_rest"))) setTimeout(drawQueueKeys, REGRET + 50);
});
byId("queue-undo").addEventListener("click", () => {
  clearedAt = -Infinity;
  change(tauri.core.invoke("queue_undo_clear"));
});
byId("queue-sleep").addEventListener("click", openSleep);
queueBox.addEventListener("scroll", () => {
  const first = queue.at === null ? 0 : queue.at + 1;
  if (first + queueShown < queue.songs.length && queueBox.scrollTop + queueBox.clientHeight * 2 > queueBox.scrollHeight) {
    queueShown += ROWS;
    drawQueue();
  }
}, { passive: true });
