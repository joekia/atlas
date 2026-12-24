// The people behind the music: who made the song that plays, at the right of the window beside the lyrics; a page for
// each of them with all their songs; and which artists are connected through them, on an artist's page.
//
// The words come from the Rust side (engine/src/credits.rs), which has them from Atlas. Read after app.js and before
// library.js, whose functions it uses once something is on show.
"use strict";

// What was learnt of the songs heard lately, by song id, and the song whose people are on show.
const peopleOf = new Map();
let peopleFor = "";

// ---- One person

// The photo of a person, or a sign for who has none.
function face(person) {
  const box = el("span", "face");
  box.innerHTML = `<svg viewBox="0 0 14 14" aria-hidden="true">${SIGNS.artists}</svg>`;
  if (person.photo) {
    const picture = el("img");
    picture.alt = "";
    picture.draggable = false;
    picture.loading = "lazy";
    picture.addEventListener("load", () => box.classList.add("is-seen"));
    picture.addEventListener("error", () => picture.remove());
    picture.src = `${mediaBase}/face/${person.photo}`;
    box.append(picture);
  }
  return box;
}

// Somebody in a list: the photo, the name, `line` under it, and `more` beside the name.
function personRow(person, line, more) {
  const row = press("person-row", () => go({ kind: "person", id: person.id }));
  const words = el("span", "person-words"), top = el("span", "person-top");
  top.append(el("span", "person-name", person.name || "No name"), el("span", "ma-data", more));
  words.append(top);
  if (line) words.append(el("span", "small", line));
  row.append(face(person), words);
  return row;
}

// ---- Beside the song

// Who made the song that plays. Called whenever another song plays, or this comes on show. Asked for once a song, and
// only while somebody looks.
function drawPeople() {
  if (!peopleOnShow()) return;
  const song = current(), box = byId("people"), id = song ? song.id : "";
  const told = song && peopleOf.get(id);
  if (peopleFor === id && box.childNodes.length) return;
  byId("people-song").textContent = song ? [song.title, song.artist].filter(Boolean).join(" · ") : "";
  if (!told) {
    peopleFor = "";
    byId("people-count").textContent = "";
    box.replaceChildren();
    said("people-said", song ? "Looking for who made this song." : "Play a song to see who made it.", false);
    if (song) askPeople(id);
    return;
  }
  byId("people-count").textContent = told.people || "";
  box.scrollTop = 0;
  if (told.failed || !told.people) {
    box.replaceChildren();
    said("people-said", told.failed ? `Who made this song could not be asked for. ${told.failed}` : "Nobody is named for this song yet: not in MusicBrainz, at Apple Music or in its file.", Boolean(told.failed));
    return;
  }
  peopleFor = id;
  said("people-said", "", false);
  box.replaceChildren(...told.parts.map((part) => {
    const one = el("section", "people-part");
    one.append(el("h3", "ma-label", part.name), ...part.people.map((person) => personRow(person, person.did, person.songs > 1 ? plural(person.songs, "song", "songs") : "")));
    return one;
  }));
  comeIn(box);
}

async function askPeople(id) {
  let told;
  try {
    told = await tauri.core.invoke("who_made", { id });
  } catch (why) {
    told = { failed: String(why) };
    note(`credits: could not be asked for. ${why}`);
  }
  peopleOf.set(id, told);
  // The last forty songs' are kept, and no more.
  if (peopleOf.size > 40) peopleOf.delete(peopleOf.keys().next().value);
  // A failure is not kept, nor that nobody is named: the next look asks again.
  if (!told.people) setTimeout(() => peopleOf.get(id) === told && peopleOf.delete(id), 5000);
  const song = current();
  if (song && song.id === id) drawPeople();
}

// ---- Everything of one person

async function personPlace(place, have) {
  const got = await tauri.core.invoke("person", { id: place.id, have: have ? have[0] : null });
  if (got.same) return null;
  const person = got.page;
  const page = el("div", "artist-page person-page"), hero = el("header", "artist-hero person-hero"), words = el("div", "person-about");
  const songs = person.albums.flatMap(songsOf), from = { kind: "person", id: person.id, name: person.name, cover: songs.length ? songs[0].cover : null };
  const facts = [plural(songs.length, "song", "songs"), plural(person.albums.length, "release", "releases")];
  words.append(artistName(person.name || "No name"), el("p", "body person-did", person.did), el("p", "ma-data", facts.join("  //  ")));
  const keys = el("div", "artist-keys");
  for (const [icon, label, act] of songs.length ? [
    ["play", "Play", () => playSongs(songs, 0, from)],
    ["shuffle", "Shuffle", async () => {
      await playSongs(songs, Math.floor(Math.random() * songs.length), from);
      setShuffle(true);
    }],
    ["playLast", "Play Last", () => addToQueue(songs, false)],
  ] : []) {
    const key = press("ma-icon", act);
    buttonIcon(key, icon, `${label} · ${person.name}`);
    key.classList.toggle("is-main", icon === "play");
    keys.append(key);
  }
  if (person.artist) {
    const theirs = press("ma-btn", () => go({ kind: "artist", id: person.artist }));
    theirs.textContent = "Artist page";
    keys.append(theirs);
  }
  words.append(keys);
  if (person.photo) hero.append(face(person));
  hero.append(words);
  page.append(hero);

  let at = 0;
  for (const album of person.albums) {
    const part = el("section", "person-album"), head = el("div", "person-album-head"), title = el("div", "person-album-words"), first = at;
    const name = press("link", () => go({ kind: "album", id: album.id }));
    name.textContent = album.name || "No name";
    title.append(name, el("p", "small", [album.artist, album.year].filter(Boolean).join(" · ")));
    head.append(coverImage(album.cover, 0, album.id), title, el("span", "ma-data", plural(album.tracks.length, "song", "songs")));
    const rows = el("div", "tracks album-songs person-songs");
    // Pressing a song lines up all of theirs and starts at that one.
    rows.append(...songsOf(album).map((song, nth) => songRow(song, song.track, song.did, () => playSongs(songs, first + nth, from))));
    at += album.tracks.length;
    part.append(head, rows);
    page.append(part);
  }
  if (person.with.length) {
    const part = el("section", "person-with"), all = el("div", "person-grid");
    all.append(...person.with.map((other) => personRow(other, `${plural(other.songs, "song", "songs")} together`)));
    part.append(peopleHead("Made songs with"), all);
    page.append(part);
  }
  const light = sleeveLight(place.id, page);
  lightFrom(light, lightCovers(person.albums));
  return { title: "Credits", nodes: [light, page], empty: songs.length ? "" : "None of their songs are in the library any more.", marks: [got.mark] };
}

function peopleHead(words) {
  const head = el("div", "artist-kind");
  head.append(el("h3", "", words));
  return head;
}

// ---- How artists are connected

// On how many songs of each of two artists somebody is. `here` or `there` is 0 for one of the two on the other's.
function connection({ here: ours, there: theirs }) {
  if (!theirs) return `On ${plural(ours, "song", "songs")} here`;
  if (!ours) return `On ${theirs} of their songs`;
  return `${plural(ours, "song", "songs")} here, ${theirs} there`;
}

// The artists who are connected with this one, at the end of the page. It comes in when it is there.
async function connectedPart(artist, page) {
  let found;
  try {
    found = await tauri.core.invoke("connected", { id: artist.id, name: artist.name || "", albums: artist.albums.map((album) => album.id) });
  } catch (why) {
    note(`Who an artist is connected with: ${why}`);
    return;
  }
  if (!found.length) return;
  const part = el("section", "connected"), cards = el("div", "connected-cards");
  cards.append(...found.map((other) => {
    const one = el("div", "connected-one");
    one.append(artistCard(other), ...other.through.map((person) => {
      const who = press("connected-by", () => go({ kind: "person", id: person.id }));
      who.append(el("span", "connected-name", person.name), el("span", "ma-data", connection(person)));
      return who;
    }));
    if (other.more) one.append(el("p", "ma-data", `and ${other.more} more`));
    return one;
  }));
  const head = peopleHead("Connected with");
  head.append(chainKey(artist));
  part.append(head, cards);
  page.append(part);
  if (photosShown) askPhotos();
  comeIn(part, 500);
}
