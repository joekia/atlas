// The songs of an imported playlist that are not in the library yet: greyed, each where it belongs, with how it stands on
// the wishlist and a key that gets it. They are in no list that is played. What is missing, where it goes and what is said
// of it are told by the Rust side (engine/src/absent.rs).
//
// Read after playlists.js and wishes.js, and before library.js, whose functions it uses once things are pressed.
"use strict";

// How often it is looked how far they are, while one is on its way and on show, in ms.
const ABSENT_EVERY = 30 * 1000;
let absentTimer = 0;

// Hidden and shown in the menu under Show.
let absentShown = keptChoice("absent-songs") !== "hidden";

// One change to the wishlist, and then the playlist as it is now. A refusal is said, and nothing changes.
async function absentAsk(key, command, about) {
  key.disabled = true;
  try {
    const answer = await tauri.core.invoke(command, about);
    wishesChanged();
    await refresh(true);
    return answer || {};
  } catch (why) {
    said("library-said", String(why), true);
    return null;
  } finally {
    // When nothing came of it the row stands as it did, with this same key.
    key.disabled = false;
  }
}

function absentRow(one) {
  const row = el("div", "absent"), how = el("div", "absent-how"), line = el("span", "small absent-line");
  row.dataset.stands = one.stands;
  if (one.stands === "here") {
    const there = press("link", () => go({ kind: "inbox", tab: "waiting" }), one.line);
    line.append(there);
  } else {
    line.textContent = one.line;
  }
  line.title = one.more || one.line;
  how.append(line);
  if (one.retry) {
    const again = press("ma-icon online-only", async () => {
      const answer = await absentAsk(again, "want_again", { id: one.retry });
      if (answer && answer.said) said("library-said", answer.said, false);
    });
    buttonIcon(again, "again", `Have deepcrate look once more · ${one.title}`);
    how.append(again);
  }
  if (one.wanted) {
    const off = press("ma-icon online-only is-on", () => absentAsk(off, "want_remove", { id: one.wanted }));
    buttonIcon(off, "wanted", `Take it off your wishlist · ${one.title}`);
    off.setAttribute("aria-pressed", "true");
    how.append(off);
  } else if (!one.line) {
    const get = press("ma-btn online-only", () => absentAsk(get, "want_add", { what: one.again }), "Get it");
    get.setAttribute("aria-label", `Get it · ${one.title}`);
    get.title = "Put it on your wishlist, where deepcrate looks for it";
    how.append(get);
  }
  const title = el("span", "absent-title", one.title || "No title");
  title.title = title.textContent;
  const far = el("span", "absent-far");
  far.hidden = one.far === null;
  far.style.setProperty("--far", one.far || 0);
  row.append(el("span"), el("span", "cover past-none"), title, el("span", "small absent-artist", [one.artist, one.album].filter(Boolean).join(" · ")), how, far);
  return row;
}

// Puts the ones that are not here between the rows of the ones that are.
function putAbsent(rows, songs) {
  const behind = new Map([...rows.querySelectorAll(".track[data-at]")].map((row) => [Number(row.dataset.at), row]));
  for (const one of songs) {
    const row = absentRow(one), last = behind.get(one.after);
    if (last) last.after(row);
    else if (one.after) rows.append(row);
    else rows.prepend(row);
    // The next one behind the same song comes behind this one.
    behind.set(one.after, row);
  }
}

// What is said of them under the playlist's name, with a key that gets all that nobody looks for yet, and its Undo.
function absentTold(list, place) {
  const { id, songs } = list.absent, open = songs.filter((one) => !one.line).length;
  const part = el("div", "absent-told"), many = plural(songs.length, "song is", "songs are");
  part.append(el("p", "small", place.gotAll ? `${plural(place.gotAll.length, "song", "songs")} went on your wishlist.` : `${many} not here yet. Each goes in its place once it is in your library.`));
  if (place.gotAll) {
    const undo = press("ma-btn online-only", async () => {
      const ids = place.gotAll;
      place.gotAll = null;
      if (!(await absentAsk(undo, "want_none", { ids }))) place.gotAll = ids;
    }, "Undo");
    part.append(undo);
  } else if (open > 1) {
    const all = press("ma-btn online-only", async () => {
      all.disabled = true;
      try {
        place.gotAll = (await tauri.core.invoke("want_all", { list: id })).ids;
        wishesChanged();
        await refresh(true);
      } catch (why) {
        said("library-said", String(why), true);
      }
      all.disabled = false;
    }, open === songs.length ? `Get all ${open}` : `Get the other ${open}`);
    part.append(all);
  }
  return part;
}

// While one is on its way, or nobody knows yet which are missing, the playlist is asked for again now and then. Not while a
// song in it is held.
function lookForAbsent(place) {
  clearTimeout(absentTimer);
  if (!place.absentMoves) return;
  absentTimer = setTimeout(async () => {
    if (here === place && shown && !document.hidden && lineUp && !view.querySelector(".track.is-held")) await refresh(true);
    // Also after a time that nobody answered.
    if (here === place) lookForAbsent(place);
  }, ABSENT_EVERY);
}

const drawAbsent = () => byId("library").classList.toggle("hides-absent", !absentShown);
drawAbsent();

function setAbsent(on) {
  absentShown = on;
  drawAbsent();
  keepChoice("absent-songs", on ? "shown" : "hidden");
}
const absentSwitch = () => switchRow("Songs that are not here yet", absentShown, setAbsent);
