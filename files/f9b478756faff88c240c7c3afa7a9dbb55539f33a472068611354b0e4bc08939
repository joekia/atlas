// Playlists: the page with all of them, the page of one, and the boxes that ask for a name, a yes, or which
// playlist a song goes to. The playlists are Navidrome's own. Every change is made by the Rust side, which
// asks Navidrome first whether things are still as the page shows them.
//
// Read after app.js and before library.js, whose functions it uses once things are pressed.
"use strict";

// ---- The boxes
//
// One <dialog> for all of them. While it is open the app's keys rest (app.js looks for it).

const box = byId("ask");
// What to hand the answer to, while a question is open.
let answering = null;

// Opens the box with these things in it. Hands back what it was closed with: null when it was put away.
function askWith(nodes) {
  byId("ask-inside").replaceChildren(...nodes);
  box.showModal();
  return new Promise((answer) => {
    answering = answer;
  });
}

function answerWith(what) {
  const answer = answering;
  answering = null;
  if (box.open) {
    box.close();
  }
  if (answer) {
    answer(what);
  }
}
box.addEventListener("close", () => answerWith(null));
// A press outside the box puts it away. The box itself is all that is under the pointer then.
box.addEventListener("pointerdown", (event) => {
  if (event.target === box) {
    answerWith(null);
  }
});

function boxKey(words, onPress, type = "button") {
  const key = el("button", "ma-btn", words);
  key.type = type;
  if (onPress) {
    key.addEventListener("click", onPress);
  }
  return key;
}

// Asks for a name. null when the box was put away.
function askName(title, value, words) {
  const form = el("form", "ask-part");
  const field = textField(title, { maxLength: 200, value });
  const keys = el("div", "line");
  keys.append(boxKey(words, null, "submit"), boxKey("Cancel", () => answerWith(null)));
  form.append(el("p", "ma-label", title), field, keys);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (field.value.trim()) {
      answerWith(field.value);
    }
  });
  const answer = askWith([form]);
  field.focus();
  field.select();
  return answer;
}

// Asks before something that can't be taken back. True only for the key that does it. `warning` is what it is called
// when something is lost by it: then the box is red.
async function askSure(question, words, warning) {
  const part = el("div", "ask-part");
  const keys = el("div", "line");
  const no = boxKey("Cancel", () => answerWith(false));
  const yes = boxKey(words, () => answerWith(true));
  keys.append(yes, no);
  if (warning) {
    const head = el("p", "ask-warning ma-label");
    head.innerHTML = `<svg width="18" height="18" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.warning}</svg>`;
    head.append(el("span", "", warning));
    part.classList.add("is-danger");
    yes.classList.add("is-danger");
    part.append(head);
  }
  part.append(el("p", "body", question), keys);
  const answer = askWith([part]);
  no.focus();
  return (await answer) === true;
}

// ---- Changes

// The playlists, without the ones AudioMuse makes every week when they are switched off under Show.
const askPlaylists = () => tauri.core.invoke("playlists", { audiomuse: audiomuseShown, have: null, saved: false });

// What was kept for Back shows playlists as they were before a change. It is asked for again once it is back.
function playlistsChanged() {
  stales("playlists", "playlist");
}

// Asks the Rust side for a change and says what went wrong. Hands back its answer, or undefined.
async function changeList(command, about) {
  if (!lineUp) {
    saidHere("Reconnect to edit playlists.");
    return undefined;
  }
  try {
    const answer = await tauri.core.invoke(command, about);
    playlistsChanged();
    return answer;
  } catch (why) {
    saidHere(String(why), true);
    note(`playlists: ${command} FAILED. ${why}`);
    asItIsNow(String(why));
    return undefined;
  }
}

// What was not taken was most likely changed from another device meanwhile, or the line went in the middle of it: the page is
// asked for again, so that the next press goes by what is there. Why it was not taken stays said.
async function asItIsNow(why) {
  const place = here, atTop = byId("library-said").textContent === why;
  if (!shown || !["playlists", "playlist"].includes(place.kind)) return;
  await refreshUnasked();
  if (atTop && here === place && shown && several.said?.words !== why) said("library-said", why, true);
}

// Makes a playlist, in this folder or at the top, and goes to it. When it did not get into the folder, its page says so.
async function newPlaylist(folder) {
  const name = await askName("New playlist", "", "Make it");
  if (name === null) {
    return;
  }
  const made = await changeList("playlist_make", { name, songs: [], folder });
  if (made) {
    here.stale = true;
    go({ kind: "playlist", id: made.id, why: made.why });
  }
}

// The playlist last added to stands on top (Joey, Dec 29, 2026). Navidrome only says when a playlist was last changed, which
// is what `turn` is made of: a new name or cover counts too. AudioMuse's are made anew by themselves, so they come after all
// the others. The Mac, iPhone and iPad go by the same.
const lastAddedTo = (lists) => [...lists].sort((a, b) => Boolean(a.audiomuse) - Boolean(b.audiomuse) || (a.turn < b.turn) - (a.turn > b.turn));

// Asks which playlist these songs go to, and puts them in. True when that was done.
async function addToPlaylist(songs) {
  let lists;
  try {
    lists = lastAddedTo((await askPlaylists()).page.lists.filter((list) => !list.fixed));
  } catch (why) {
    said("library-said", String(why), true);
    return;
  }
  const ids = songs.map((song) => song.id);
  const part = el("div", "ask-part");
  const rows = el("div", "ask-list has-covers");
  // Each row is made once, so that no cover is loaded again while something is typed.
  const rowOf = new Map(lists.map((list) => {
    const row = press("name", () => answerWith({ id: list.id, name: list.name }));
    row.append(coverImage(list.cover, list.turn), el("span", "name-text", list.name || "No name"), el("span", "ma-data", list.songs));
    return [list, row];
  }));
  const draw = (words) => {
    const wanted = words.trim().toLowerCase();
    const found = lists.filter((list) => list.name.toLowerCase().includes(wanted));
    rows.replaceChildren(...found.map((list) => rowOf.get(list)));
    make.textContent = words.trim() ? `New: ${words.trim()}` : "New playlist";
    make.disabled = !words.trim();
  };
  const form = el("form", "line");
  const field = textField("Find one, or name a new one", { maxLength: 200, placeholder: "Find one, or name a new one" });
  field.addEventListener("input", () => draw(field.value));
  const make = boxKey("New playlist", () => answerWith({ make: field.value }));
  make.classList.add("ask-make");
  form.append(field);
  // Enter takes the only one found, or the one with just that name.
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const wanted = field.value.trim().toLowerCase();
    const found = wanted ? lists.filter((list) => list.name.toLowerCase().includes(wanted)) : [];
    const one = found.length === 1 ? found[0] : found.find((list) => list.name.toLowerCase() === wanted);
    if (one) {
      answerWith({ id: one.id, name: one.name });
    }
  });
  const keys = el("div", "line");
  keys.append(make, boxKey("Cancel", () => answerWith(null)));
  part.append(el("p", "ma-label", `Add ${plural(songs.length, "song", "songs")} to`), form, rows, keys);
  draw("");
  const asking = askWith([part]);
  field.focus();
  const answer = await asking;
  if (!answer) {
    return;
  }
  if (answer.make) {
    const made = await changeList("playlist_make", { name: answer.make, songs: ids });
    if (made) {
      saidHere(`${plural(ids.length, "song", "songs")} added to the new playlist ${made.name}.`);
    }
    return Boolean(made);
  }
  const done = await changeList("playlist_add", { id: answer.id, songs: ids });
  if (done) {
    const had = done.had ? `${plural(done.had, "was", "were")} in it already.` : "";
    const added = done.added ? `${plural(done.added, "song", "songs")} added to ${answer.name}.` : `Nothing new for ${answer.name}:`;
    saidHere([added, had].filter(Boolean).join(" "));
  }
  return Boolean(done);
}

// ---- A playlist's cover

// Makes a picture small enough to send: at most 1200 pixels on its longer side, as a JPEG.
async function smallPicture(file) {
  const picture = await createImageBitmap(file);
  const by = Math.min(1, 1200 / Math.max(picture.width, picture.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(picture.width * by));
  canvas.height = Math.max(1, Math.round(picture.height * by));
  const paint = canvas.getContext("2d");
  // A JPEG has no see-through parts. They become the app's black.
  paint.fillStyle = "#050505";
  paint.fillRect(0, 0, canvas.width, canvas.height);
  paint.drawImage(picture, 0, 0, canvas.width, canvas.height);
  const made = await new Promise((done) => canvas.toBlob(done, "image/jpeg", 0.9));
  return Array.from(new Uint8Array(await made.arrayBuffer()));
}

async function chooseCover(id) {
  const file = await chooseFile(PICTURES);
  let picture;
  try {
    picture = await smallPicture(file);
  } catch (why) {
    saidHere(notAPicture(file), true);
    note(`playlists: a cover could not be read. ${why}`);
    return;
  }
  said("library-said", "Sending the cover to Navidrome.", false);
  if ((await changeList("playlist_cover", { id, picture })) !== undefined) refresh();
}

// ---- Moving songs

// What changes the songs of a playlist goes by their places on the page. Until it shows what came of the last change they are
// old ones: another press is let go until then, and an arrow waits for it (makeGrip). None while nothing is asked.
let inTurn = null;
async function takeTurn(act) {
  if (inTurn) return;
  try {
    await (inTurn = act());
  } finally {
    inTurn = null;
  }
}

// These songs go to other places: `ways` are `{at, song, to}`. Then the playlist is asked for again, and drawn as it is now.
const moveSongs = (list, ways, title) => takeTurn(async () => {
  if ((await changeList("playlist_places", { id: list.id, songs: ways })) === undefined) {
    return;
  }
  const move = carryKept(["playlist_places", { id: list.id, songs: ways.map(({ at, song, to }) => ({ at: to, song, to: at })) }], list.id);
  severalSay(ways.length > 1 ? `${ways.length} songs moved` : `"${title || "No title"}" moved`, () => carryBack(move));
  await refresh();
  const grip = view.querySelector(`.track[data-at="${ways[0].to}"] .grip`);
  if (grip) {
    grip.focus({ preventScroll: true });
  }
});

// What becomes of these rows in front of the one that is `to` among the `others`, or at the end: `ways` for moveSongs. Navidrome
// counts songs whose file is away too, which are not among the rows.
function waysOf(pile, others, to) {
  const place = (row) => Number(row.dataset.at), before = to < others.length ? place(others[to]) : place(others[others.length - 1]) + 1;
  const first = before - pile.filter((row) => place(row) < before).length;
  return pile.map((row, nth) => ({ at: place(row), song: row.dataset.song, to: first + nth }));
}

// The number at the front of a row is its handle: held and pulled up or down it moves the song, and with it all that are
// picked when it is one of them (several.js). With the
// keyboard on it, the up and down arrows move the song by one.
function makeGrip(row, list, songs, at) {
  const song = songs[at];
  row.dataset.at = song.at;
  const grip = press("grip ma-data track-number", (event) => event.stopPropagation(), at + 1);
  grip.title = "Pull to move";
  grip.setAttribute("aria-label", `${song.title}, number ${at + 1}. Up and down arrows move it`);
  row.querySelector(".track-number").replaceWith(grip);
  grip.addEventListener("keydown", (event) => {
    if (!lineUp) return;
    const other = { ArrowUp: songs[at - 1], ArrowDown: songs[at + 1] }[event.key];
    if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      event.preventDefault();
      // The song is on its way still: it goes on from where it comes to stand, if the keyboard is on it then.
      if (inTurn && !event.repeat) inTurn.then(() => document.activeElement.matches(".grip") && document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key: event.key, cancelable: true })));
      else if (other && !event.repeat) {
        moveSongs(list, [{ at: song.at, song: song.id, to: other.at }], song.title);
      }
    }
  });
  grip.addEventListener("pointerdown", (event) => {
    if (!lineUp || inTurn) return;
    if (event.button !== 0) {
      return;
    }
    event.preventDefault();
    grip.setPointerCapture(event.pointerId);
    const rows = [...row.parentElement.querySelectorAll(".track")];
    const pile = several.rows.has(row) ? severalPicked() : [row], others = rows.filter((other) => !pile.includes(other));
    const hand = inHand(pile.length > 1 ? `${pile.length} songs` : song.title || "No title", row.querySelector(".cover:not(video)") || songCover(song));
    hand.follow(event);
    // Where they would go: in front of the first row whose middle is below the pointer. Their own rows do not count.
    let ways = [], last = null, frame = 0;
    const look = () => {
      if (!others.length) return;
      const after = others.findIndex((other) => {
        const where = other.getBoundingClientRect();
        return last.clientY < where.top + where.height / 2;
      });
      const to = after < 0 ? others.length : after;
      ways = waysOf(pile, others, to);
      rows.forEach((other) => other.classList.remove("is-before", "is-after"));
      if (ways.some((one) => one.at !== one.to)) {
        // The line where it would go in.
        if (to < others.length) {
          others[to].classList.add("is-before");
        } else {
          others[others.length - 1].classList.add("is-after");
        }
      }
    };
    // Near an end of the page it scrolls on, also while the hand is still.
    const step = () => {
      // The page was drawn anew under it.
      if (!grip.isConnected) return end(false);
      if (scrollsAtEdge(last.clientY)) look();
      frame = requestAnimationFrame(step);
    };
    const move = (pointer) => {
      hand.follow(pointer);
      last = pointer;
      look();
      if (!frame && Math.abs(pointer.clientY - event.clientY) >= CARRY_FROM) frame = requestAnimationFrame(step);
    };
    const end = (moved) => {
      cancelAnimationFrame(frame);
      grip.removeEventListener("pointermove", move);
      grip.removeEventListener("pointerup", up);
      grip.removeEventListener("pointercancel", off);
      unkey();
      hand.gone();
      if (last) several.spent = performance.now() + 60;
      rows.forEach((other) => other.classList.remove("is-held", "is-before", "is-after"));
      if (moved && ways.some((one) => one.at !== one.to)) {
        moveSongs(list, ways, pile[0].several.song.title);
      }
    };
    const up = () => end(true);
    const off = () => end(false);
    const unkey = voidsOnEscape(off);
    pile.forEach((one) => one.classList.add("is-held"));
    grip.addEventListener("pointermove", move);
    grip.addEventListener("pointerup", up);
    grip.addEventListener("pointercancel", off);
  });
}

// ---- The pages
//
// Folders are kept by Atlas, not by Navidrome. The Rust side puts the two together. When Atlas can't be asked,
// every playlist is at the top and the page says why.

function listFacts(list) {
  return [list.counted, list.seconds ? longClock(list.seconds) : ""].filter(Boolean).join("  //  ");
}

// "45 min", "3 h 12 min".
function longClock(seconds) {
  const minutes = Math.round(seconds / 60);
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

// A playlist as it is picked up (carry.js).
const listInHand = (list) => ({ id: list.id, name: list.name || "No name", was: list.folder });
const folderInHand = (folder) => ({ id: folder.id, name: folder.name, isFolder: true, was: folder.parent });

function listCard(list) {
  const card = press("card", () => go({ kind: "playlist", id: list.id }));
  card.append(coverImage(list.cover, list.turn), el("span", "card-title", list.name || "No name"), el("span", "small", list.counted));
  return card;
}

// Pins a playlist, or takes its pin out. Pins are this computer's: Navidrome has none.
function pinKey(list, pinned) {
  const key = press("mini online-only", () => changeAndShow("playlist_pin", { id: list.id, on: !pinned }));
  buttonIcon(key, pinned ? "pinned" : "pin", `${pinned ? "Unpin" : "Pin"} · ${list.name || "No name"}`);
  return key;
}

// A playlist in the grid, with the keys that pin it and change it on its cover.
function listSpot(card, list, pinned) {
  const spot = el("div", "list-spot");
  spot.append(card, editKey("mini", list.name || "No name", () => listEdits(list)), pinKey(list, pinned));
  return spot;
}

// What the pencil offers for a playlist.
function listEdits(list) {
  return [
    ...(list.rules ? [["sift", "Change the rules", () => go({ kind: "smart", id: list.id })]] : []),
    ["rename", "Rename", async () => {
      const name = await askName("Rename the playlist", list.name, "Rename");
      if (name !== null) changeAndShow("playlist_rename", { id: list.id, name });
    }],
    ["picture", "New cover", () => chooseCover(list.id)],
    ["noPicture", "Remove cover", async () => {
      if (await askSure(`Take the cover of ${list.name} off? Navidrome then makes one from its albums.`, "Take it off")) changeAndShow("playlist_cover", { id: list.id, picture: null });
    }],
    ["folder", "Move to folder", async () => {
      let page;
      try {
        page = (await askPlaylists()).page;
        if (page.why) {
          throw page.why;
        }
      } catch (why) {
        saidHere(String(why), true);
        return;
      }
      carry.folders = page.folders;
      const to = await askFolder(`Move ${list.name} to`, page.folders, null);
      if (to) carryInto(listInHand(page.lists.find((one) => one.id === list.id) || list), to.id);
    }],
  ];
}

// And for a folder. `folders` are all of them, each with its own right after it.
function folderEdits(folder, folders) {
  return [
    ["rename", "Rename", async () => {
      const name = await askName("Rename the folder", folder.name, "Rename");
      if (name !== null) changeAndShow("folder_rename", { id: folder.id, name });
    }],
    ["folder", "Move to folder", async () => {
      const to = await askFolder(`Move ${folder.name} to`, folders, folder.id);
      if (to) carryInto(folderInHand(folder), to.id);
    }],
  ];
}

// Where the songs of a playlist come from, for the queue to say.
const fromList = ({ id, name, cover }) => ({ kind: "playlist", id, name, cover });

// A pinned playlist: wide, in the light of its own cover, with a key that plays it.
function pinCard(list) {
  const card = el("div", "pin");
  const open = press("pin-open", () => go({ kind: "playlist", id: list.id }));
  const words = el("span", "pin-words");
  words.append(el("span", "pin-name", list.name || "No name"), el("span", "ma-data", list.counted));
  open.append(coverImage(list.cover, list.turn), words);
  const play = press("ma-icon is-main", () => does(play, async () => {
    const songs = (await tauri.core.invoke("playlist", { id: list.id, have: null })).page.tracks;
    if (songs.length) await playSongs(songs, 0, fromList(list));
  }).then(() => (play.disabled = !list.songs)));
  play.disabled = !list.songs;
  buttonIcon(play, "play", `Play · ${list.name || "No name"}`);
  card.append(open, editKey("mini", list.name || "No name", () => listEdits(list)), pinKey(list, true), play);
  boxLight(card, list.cover ? [list.cover] : [], list.turn);
  makeDraggable(open, listInHand(list));
  return card;
}

// The line above one kind of thing: its name, and how many there are.
function kindHead(words, count, ...more) {
  const head = el("div", "artist-kind");
  head.append(el("h3", "", words), el("span", "ma-data", count), ...more);
  return head;
}

// The folders and the playlists in the grid have small covers or large ones, as was chosen on this computer. Those that are pinned and
// the months stay as they are.
let smallLists = keptChoice("lists-small") === "on";
const wearListSize = () => byId("library").classList.toggle("small-lists", smallLists);
wearListSize();

// The key for it, at the end of the heading over them (Joey, Jan 2, 2027: "Yes, add it").
const drawListSize = (key) => buttonIcon(key, smallLists ? "large" : "small", smallLists ? "Show them larger" : "Show them smaller");
function listSizeKey() {
  const key = press("ma-icon list-size", () => {
    smallLists = !smallLists;
    keepChoice("lists-small", smallLists ? "on" : "off");
    resizeCards(view.querySelector(".lists-grid"), wearListSize);
    everywhere(".list-size").forEach(drawListSize);
  });
  drawListSize(key);
  return key;
}

// A folder: up to four covers of what is in it, its name, and how many playlists it holds.
function folderCard(folder, lists) {
  const card = press("card folder", () => go({ kind: "playlists", id: folder.id }));
  card.dataset.folder = folder.id;
  const inside = el("span", "folder-covers");
  for (const id of folder.holds) {
    const list = lists.find((one) => one.id === id);
    if (list) {
      inside.append(coverImage(list.cover, list.turn));
    }
  }
  card.append(inside, el("span", "card-title", folder.name), el("span", "small", folder.counted));
  return card;
}

// Asks for a folder out of all of them: hands back {id}, with no id for the top. `without` is a folder that
// is left out with all that is in it.
function askFolder(title, folders, without) {
  const part = el("div", "ask-part");
  const rows = el("div", "ask-list");
  const row = (words, depth, id) => {
    const one = press(`name depth-${depth}`, () => answerWith({ id }));
    one.append(el("span", "name-text", words));
    rows.append(one);
  };
  row("Not in a folder", 0, null);
  let under = null;
  for (const folder of folders) {
    // The rows come with each folder's own folders right after it.
    if (under !== null && folder.depth > under) {
      continue;
    }
    under = folder.id === without ? folder.depth : null;
    if (under === null) {
      row(folder.name, folder.depth, folder.id);
    }
  }
  const keys = el("div", "line");
  keys.append(boxKey("Cancel", () => answerWith(null)));
  part.append(el("p", "ma-label", title), rows, keys);
  return askWith([part]);
}

// Makes a change and, when it was made, asks for what is on show again.
async function changeAndShow(command, about) {
  const done = await changeList(command, about);
  if (done !== undefined) {
    refresh();
  }
  return done;
}

// The playlists, or what is in one folder of them (`place.id`).
async function playlistsPlace(place, have) {
  if (hasImports(place)) return importsPlace(place, have);
  if (have && !place.id && monthsOld(place)) have = [];
  const got = await atHand(place, { audiomuse: audiomuseShown }, have);
  if (got.same) {
    return null;
  }
  const { lists, folders, pinned, why, imports } = got.page;
  const inside = place.id || null;
  const folder = folders.find((one) => one.id === inside);
  if (inside && !folder) {
    throw why || "That folder isn't there any more.";
  }
  carry.folders = folders;
  const nodes = [];
  if (!inside) ownLists = lists.length;
  if (!inside && imports) nodes.push(listTabs("own", imports));
  if (folder) {
    // The way here: each folder above this one, to go to or to drop on.
    const way = [];
    for (let at = folder; at; at = folders.find((one) => one.id === at.parent)) {
      way.unshift(at);
    }
    const line = el("div", "line way");
    const step = (words, id) => {
      const one = press("link", () => go({ kind: "playlists", id: id || undefined }), words);
      one.dataset.folder = id || "";
      return one;
    };
    line.append(step("Playlists", null));
    for (const above of way.slice(0, -1)) {
      line.append(el("span", "small", "/"), step(above.name, above.id));
    }
    nodes.push(line, el("h2", "display-m", folder.name));
  }
  const keys = [["listAdd", "New playlist", () => newPlaylist(inside), "online"]];
  keys.push(["sift", "New smart playlist", () => go({ kind: "smart", folder: inside }), "online"]);
  if (!why) {
    keys.push(["folderAdd", "New folder", async () => {
      const name = await askName("New folder", "", "Make it");
      if (name !== null) {
        changeAndShow("folder_make", { name, parent: inside });
      }
    }, "online"]);
  }
  if (!folder) keys.push(["vibe", "Talk a vibe", () => go({ kind: "vibe", words: "" }), "online"]);
  if (folder) {
    const edit = editKey("ma-icon", folder.name, () => folderEdits(folder, folders));
    edit.classList.add("is-apart");
    keys.push(edit, ["bin", `Delete · ${folder.name}`, async () => {
      if ((await askSure(`Delete the folder ${folder.name}? The playlists in it stay. They move up one.`, "Delete it", "Delete this folder")) && (await changeList("folder_delete", { id: folder.id })) !== undefined) {
        leave({ kind: "playlists", id: folder.parent || undefined }, place);
      }
    }, "danger"]);
  }
  nodes.push(signKeys(keys));
  if (why) {
    nodes.push(el("p", "small is-wrong", why));
  }
  // The months stand on top of it all, wherever they are kept. In their folder they are as they were.
  const months = folder ? { nodes: [], theirs: [] } : await monthsPlace(place, lists, got.saved);
  nodes.push(...months.nodes);
  // Then the pinned ones, in the same way.
  const pins = folder ? [] : pinned.map((id) => lists.find((list) => list.id === id)).filter(Boolean);
  const apart = [...new Set([...pins, ...months.theirs])];
  if (pins.length) {
    const row = el("div", "pins");
    row.append(...pins.map(pinCard));
    nodes.push(kindHead("Pinned", pins.length), row);
  }
  // With none apart from them they need no heading, unless they are small: its key is the way back.
  if (!folder && (apart.length || smallLists) && (lists.length > apart.length || folders.length)) nodes.push(kindHead("All playlists", lists.length - apart.length, listSizeKey()));
  const grid = el("div", "grid lists-grid");
  for (const one of folders.filter((other) => (other.parent || null) === inside)) {
    const card = folderCard(one, lists);
    makeDraggable(card, folderInHand(one));
    const spot = el("div", "list-spot has-edit-only");
    spot.append(card, editKey("mini", one.name, () => folderEdits(one, folders)));
    grid.append(spot);
  }
  for (const list of lists.filter((one) => one.folder === inside && !apart.includes(one))) {
    const card = listCard(list);
    makeDraggable(card, listInHand(list));
    grid.append(listSpot(card, list, pinned.includes(list.id)));
  }
  nodes.push(grid);
  const empty = grid.children.length || apart.length ? "" : folder ? "Nothing in this folder yet. Drag a playlist onto it, or make one here." : "There is no playlist yet.";
  return { title: folder ? "Folder" : `Playlists · ${lists.length}`, nodes, empty, marks: [got.mark], saved: got.saved };
}

async function playlistPlace(place, have) {
  const got = await tauri.core.invoke("playlist", { id: place.id, have: have ? have[0] : null });
  if (got.same) {
    lookForAbsent(place);
    return null;
  }
  const list = got.page;
  // It is the copy that was kept. The Rust side knew before this one that there is no connection, which is said at once: once it is
  // back the page is asked for again (checkLine).
  if (list.offline && lineUp) drawLine({ up: false, seconds: 0 });
  const songs = list.tracks;
  const absent = list.absent ? list.absent.songs : [];
  place.absentMoves = Boolean(list.absent_why) || absent.some((one) => one.stands === "moving" || (one.line && !one.stands && one.wanted));
  lookForAbsent(place);
  const about = el("div", "about");
  about.append(el("h2", "display-m", list.name || "No name"), el("p", "ma-data", [listFacts(list), absent.length && `${absent.length} not here yet`].filter(Boolean).join("  //  ")));
  const name = list.name || "No name", edits = () => listEdits(list);
  const keys = songs.length ? [["play", `Play · ${name}`, () => playSongs(songs, 0, fromList(list))], ["playNext", "Play Next", () => addToQueue(songs, true)], ["playLast", "Play Last", () => addToQueue(songs, false)]] : [];
  keys.push(
    [list.pinned ? "pinned" : "pin", `${list.pinned ? "Unpin" : "Pin"} · ${name}`, () => changeAndShow("playlist_pin", { id: list.id, on: !list.pinned }), `online${songs.length ? " apart" : ""}${list.pinned ? " on" : ""}`],
    editKey("ma-icon", name, edits),
    ["bin", `Delete · ${name}`, async () => {
      if ((await askSure(`Delete the playlist ${name}${songs.length ? ` with its ${plural(songs.length, "song", "songs")}` : ""}? It goes from Navidrome and every player, and can't be brought back. The songs stay in your library.`, "Delete it", "Delete this playlist")) && (await changeList("playlist_delete", { id: list.id })) !== undefined) {
        leave(null, place);
      }
    }, "danger"],
  );
  about.append(signKeys(keys, { name, given: (plays) => plays(songs, fromList(list)) }));
  if (absent.length) about.append(absentTold(list, place));
  else if (list.absent_why) about.append(el("p", "small", list.absent_why));
  if (list.rules) {
    about.append(smartTold(list));
  } else if (list.fixed) {
    about.append(el("p", "small", "Navidrome fills this one by itself. Its songs can't be changed here."));
    if (list.rules_why) about.append(el("p", "small is-wrong", list.rules_why));
  }
  const head = el("div", "album-head");
  head.append(editCover(largeCover(list.cover, list.turn), name, edits), about);
  const rows = el("div", "tracks");
  songs.forEach((song, at) => {
    const row = numberedSong(song, at + 1, [song.artist, song.album].filter(Boolean).join(" · "), () => playSongs(songs, at, fromList(list)));
    if (!list.fixed) {
      makeGrip(row, list, songs, at);
      isSong(row, song, { list });
      const out = press("mini", (event) => {
        event.stopPropagation();
        severalOut([row]);
      });
      out.classList.add("online-only");
      out.textContent = "x";
      out.title = "Take out of the playlist";
      out.setAttribute("aria-label", out.title);
      ownKey(row, out);
    }
    rows.append(row);
  });
  putAbsent(rows, absent);
  const nodes = [head, rows], why = have ? "" : place.why;
  if (list.month === monthNow() && !list.fixed) nodes.push(monthEnd(list, songs));
  return { title: "Playlist", nodes, empty: why || (songs.length || absent.length ? "" : list.rules ? "No song fits its rules right now." : "Nothing in it yet. Songs and albums have a key that adds them here."), marks: [got.mark] };
}
