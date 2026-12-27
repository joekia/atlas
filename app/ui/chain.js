// How are these two connected: two artists of the library, and the shortest chain of people between them, with a song
// for every step. Which way it goes is the Rust side's to say (engine/src/credits/chain.rs), out of who made every song.
//
// A press on one of the two opens a list to pick another one from. Read after people.js, artists.js and vibe.js, and
// before library.js, whose functions it uses once something is on show.
"use strict";

const CHAIN_NAME = "How are these two connected?";
// What is asked for again when the connection is back: the page on show, while it has no answer.
let chainWaits = null;
// The list of artists that is open: how to close it.
let shutEnds = null;

// A place names its two artists in its id, "ar-1 ar-2". One that is left out is drawn.
const chainEnds = (place) => {
  const [from, to] = String(place.id || "").split(" ");
  return { from: from || null, to: to || null };
};
const chainId = ({ from, to }) => `${from || ""} ${to || ""}`;
const peopleBetween = (count) => (count ? `${count === 1 ? "1 person" : `${count} people`} between` : "Directly");

async function chainPlace(place, have) {
  if (have) {
    if (chainWaits && chainWaits.place === place) chainWaits.ask();
    return null;
  }
  const page = el("div", "chain-page"), light = sleeveLight("chain", page);
  chainPage(place, page, light);
  return { title: CHAIN_NAME, nodes: [light, page], empty: "", marks: ["chain"] };
}

// The picture and the name of somebody: an artist of the library as the Artists tab has them, anyone else as the
// credits do. It leads to their page, or does `act`.
function chainCard(person, act) {
  if (person.artist) return artistCard({ id: person.artist, name: person.name }, "", act);
  const card = person.id ? press("artist-card", () => go({ kind: "person", id: person.id })) : el("div", "artist-card is-outside");
  card.append(face(person), el("span", "artist-card-name", person.name || "No name"));
  return card;
}

function chainPage(place, page, light) {
  const slots = { from: el("div", "chain-end is-from"), to: el("div", "chain-end is-to") };
  const way = el("div", "chain-way"), row = el("div", "chain-ends"), told = el("div", "chain-told"), facts = el("p", "ma-data"), keys = el("div", "chain-keys"), steps = el("div", "chain-steps");
  let asked = 0, found = null;
  place.seen = place.seen || [];

  const tell = (words, wrong) => told.replaceChildren(...(words ? [el("p", wrong ? "small is-wrong" : "small", words)] : []));

  // Asks for the chain. With `luck`, two others are drawn for it.
  const ask = async (luck = "") => {
    const mine = (asked += 1);
    chainWaits = { place, ask };
    page.classList.add("is-asking");
    if (!found) tell("Going through who made your songs…");
    try {
      const got = await tauri.core.invoke("chain", { ...chainEnds(place), seen: place.seen, luck: luck || today(), whole: true });
      if (mine !== asked) return;
      chainWaits = null;
      draw(got);
    } catch (why) {
      if (mine !== asked) return;
      tell(String(why), true);
      note(`chain: asking FAILED. ${why}`);
    } finally {
      if (mine === asked) page.classList.remove("is-asking");
    }
  };

  // Puts another artist at one end. The one at the other end, picked here, changes places with this one.
  const pick = (side, id) => {
    const ends = chainEnds(place), other = side === "from" ? "to" : "from";
    if (ends[other] === id) ends[other] = ends[side];
    ends[side] = id;
    Object.assign(place, { id: chainId(ends), seen: [] });
    ask();
  };

  const twoOthers = () => {
    Object.assign(place, { id: "", seen: [] });
    ask(String(Math.random()));
  };

  const draw = (got) => {
    const again = place.seen.some((through) => through.join() === got.through.join());
    // Every way was on show: it starts from the first.
    if (again) place.seen = [];
    place.id = chainId({ from: got.from.id, to: got.to.id });
    found = got;
    for (const side of ["from", "to"]) {
      const { id, name } = got[side], card = artistCard({ id, name }, "", () => openEnds(slots[side], side, got, pick));
      card.classList.add("chain-pick");
      card.append(el("span", "chain-change", "Pick another"));
      card.setAttribute("aria-label", `${got[side].name}. Pick another artist`);
      card.setAttribute("aria-haspopup", "true");
      slots[side].replaceChildren(card);
    }
    const linked = got.between !== null, middle = got.people.slice(1, -1), line = el("div", "chain-line");
    way.classList.toggle("is-broken", !linked);
    line.append(...middle.map((person) => {
      const card = chainCard(person);
      card.title = person.name;
      return card;
    }));
    way.replaceChildren(line, el("p", "ma-label", linked ? peopleBetween(got.between) : "Not yet"));
    tell(!linked ? `Nobody links ${got.from.name} and ${got.to.name} yet: no song of the one names anyone who leads to the other.`
      : got.links.some((link) => link.desk) ? "Nobody who made the music leads all the way, so this goes by way of who recorded, mixed or mastered it too." : "");
    const songs = got.links.map((link) => link.song).filter(Boolean), name = `${got.from.name} to ${got.to.name}`;
    const from = songs.length ? { kind: "chain", id: place.id, name, cover: songs[0].cover } : null;
    facts.textContent = songs.length ? `${plural(songs.length, "song", "songs")}  //  ${longClock(songs.reduce((sum, song) => sum + (song.seconds || 0), 0))}` : "";
    keys.replaceChildren(signKeys([
      ...(songs.length ? [["play", "Play the chain", () => playSongs(songs, 0, from)], ["playNext", "Play Next", () => addToQueue(songs, true)], ["playLast", "Play Last", () => addToQueue(songs, false)]] : []),
      ...(got.more || place.seen.length ? [["again", "Another way", () => {
        place.seen = [...place.seen, got.through];
        ask();
      }, "apart"]] : []),
      ["shuffle", "Two other artists", twoOthers, songs.length && !got.more && !place.seen.length ? "apart" : ""],
      ...(songs.length ? [["listAdd", "Keep as playlist", async () => {
        const called = await askName("Keep as playlist", name.slice(0, 100), "Keep it");
        const made = called !== null && (await changeList("playlist_make", { name: called, songs: songs.map((song) => song.id) }));
        if (made) go({ kind: "playlist", id: made.id });
      }, "online"]] : []),
    ]));
    let nth = 0;
    steps.replaceChildren(...got.people.flatMap((person, at) => {
      const who = el("div", "chain-who"), link = got.links[at], card = chainCard(person);
      who.append(card);
      if (!link) return [who];
      const step = el("div", "chain-step"), by = link.who === null ? null : got.people[at + link.who], first = nth;
      const words = by ? `${by.name} · ${link.did}` : link.did;
      if (link.song) {
        const one = songRow(link.song, "", words, () => playSongs(songs, first, from));
        one.classList.add("has-cover");
        one.firstElementChild.replaceWith(songCover(link.song));
        // What they did can be longer than there is room for.
        one.querySelector(".track-artist").title = words;
        step.append(one);
        nth += 1;
      } else step.append(el("p", "small", `${words}. The song can't be fetched right now.`));
      return [who, step];
    }));
    comeIn(row, 300);
    comeIn(steps, 400);
    askPhotos();
    if (songs.length) lightFrom(light, lightCovers(songs));
    markPlaying();
    markFiles();
    if (place.pick) {
      delete place.pick;
      openEnds(slots.to, "to", got, pick);
    }
  };

  row.append(slots.from, way, slots.to);
  page.append(row, told, facts, keys, steps);
  ask();
}

// ---- Picking an artist

// A name with only what is typed for it: small letters, without their accents.
const plainName = (name) => name.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

// The list over the picture of one of the two: everyone who can be there, with how many people that would put between,
// and then whom nothing links with the other one yet. What is typed leaves only the names that have it.
async function openEnds(slot, side, { from, to }, pick) {
  const was = slot.querySelector(".chain-menu");
  if (shutEnds) shutEnds();
  if (was) return;
  const other = side === "from" ? to : from, own = side === "from" ? from : to;
  const menu = el("div", "menu chain-menu"), field = el("input", "field"), list = el("div", "chain-list");
  field.type = "text";
  field.placeholder = "Type a name";
  field.autocomplete = "off";
  field.spellcheck = false;
  field.setAttribute("aria-label", "Type a name");
  menu.append(field, list);
  slot.append(menu);
  const key = slot.querySelector(".chain-pick");
  const outside = (event) => menu.contains(event.target) || key.contains(event.target) || shut();
  const shut = () => {
    menu.remove();
    key.setAttribute("aria-expanded", "false");
    document.removeEventListener("pointerdown", outside);
    shutEnds = null;
  };
  shutEnds = shut;
  key.setAttribute("aria-expanded", "true");
  document.addEventListener("pointerdown", outside);
  field.focus({ preventScroll: true });
  // Its top can be out of sight, on a page that was scrolled. WebKit looks at the field itself for a moment after it was
  // given the cursor, which would stop this halfway. On a busy computer that moment is longer: then it goes there once more.
  const isAbove = () => menu.isConnected && field.getBoundingClientRect().top < scroller().getBoundingClientRect().top;
  const goes = () => menu.scrollIntoView({ block: "nearest", behavior: isCalm() ? "auto" : "smooth" });
  setTimeout(goes, 80);
  setTimeout(() => isAbove() && goes(), 900);
  menu.addEventListener("keydown", (event) => {
    const names = [...list.querySelectorAll(".chain-name:not([hidden], :disabled)")], at = names.indexOf(document.activeElement);
    if (event.key === "Escape") {
      event.stopPropagation();
      shut();
      key.focus();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = at + (event.key === "ArrowDown" ? 1 : -1);
      (next < 0 ? field : names[Math.min(next, names.length - 1)] || field).focus();
    } else if (event.key === "Enter" && at < 0 && names.length) {
      event.preventDefault();
      names[0].click();
    }
  });
  list.append(el("p", "small", "Looking who is linked…"));
  let all;
  try {
    all = await tauri.core.invoke("chain_ends", { other: other.id });
  } catch (why) {
    list.replaceChildren(el("p", "small is-wrong", String(why)));
    note(`chain: the artists could not be listed. ${why}`);
    return;
  }
  const rows = (some, linked) => some.map((one) => {
    const name = press("chain-name", () => {
      shut();
      pick(side, one.id);
    });
    name.append(el("span", "chain-name-words", one.name || "No name"), ...(linked ? [el("span", "ma-data", one.between ? `${one.between} between` : "Directly")] : []));
    name.dataset.plain = plainName(one.name || "");
    name.classList.toggle("is-on", one.id === own.id);
    name.disabled = !linked;
    return name;
  });
  const linked = all.filter((one) => one.between !== null), others = all.filter((one) => one.between === null && one.id !== other.id);
  const label = el("p", "ma-label", `Nobody links these with ${other.name} yet`), none = el("p", "small", "No artist by that name.");
  list.replaceChildren(...rows(linked, true), ...(others.length ? [label] : []), ...rows(others, false), none);
  const sift = () => {
    const typed = plainName(field.value.trim()), names = [...list.querySelectorAll(".chain-name")];
    for (const name of names) name.hidden = !name.dataset.plain.includes(typed);
    label.hidden = !names.some((name) => name.disabled && !name.hidden);
    none.hidden = names.some((name) => !name.hidden);
    list.scrollTop = 0;
  };
  field.addEventListener("input", sift);
  sift();
}

// ---- The ways in

// The two of the day, on Explore: who they are, and how many are between them. Who that is, is on the page.
function chainBand() {
  const band = el("section", "chain-band");
  band.hidden = true;
  tauri.core.invoke("chain", { from: null, to: null, seen: [], luck: today(), whole: false }).then(({ from, to, between }) => {
    const key = press("chain-tease", () => go({ kind: "chain", id: chainId({ from: from.id, to: to.id }) })), line = el("span", "chain-dots");
    line.append(...Array.from({ length: between }, () => el("i")));
    key.append(el("span", "chain-tease-name", from.name), line, el("span", "chain-tease-name", to.name));
    key.setAttribute("aria-label", `How are ${from.name} and ${to.name} connected? ${peopleBetween(between)}`);
    band.append(el("p", "ma-label", CHAIN_NAME), key);
    band.hidden = false;
    comeIn(band, 300);
  }, (why) => note(`chain: no two for today. ${why}`));
  return band;
}

// On an artist's page, beside whom they are connected with: with whom else?
function chainKey(artist) {
  const line = el("div", "line"), key = press("ma-btn", () => go({ kind: "chain", id: chainId({ from: artist.id }), pick: true }));
  key.textContent = "With anyone else";
  line.append(key);
  return line;
}
