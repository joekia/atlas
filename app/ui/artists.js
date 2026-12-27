// The Artists tab: everyone with a photo, by letter, and a row of letters to go to one. Or the list of names, which is
// chosen under Show.
//
// What stands for an artist is told by the Rust side (engine/src/photos.rs): the picture that was picked by hand, the
// photo Atlas has, or the cover of their newest album. The names are there at once, and the photos come in as they are
// scrolled to. Read after app.js and before library.js, whose functions it uses once something is on show.
"use strict";

let photosShown = true;
try {
  photosShown = localStorage.getItem("artist-photos") !== "hidden";
} catch (unused) {
  // Nothing can be kept here: they are shown.
}

// Who has which photo, and how long that is good for, in ms.
const PHOTOS_GOOD = 10 * 60 * 1000;
const photosKnown = { all: null, at: 0, asking: false };

async function askPhotos() {
  if (photosKnown.asking || (photosKnown.all && performance.now() - photosKnown.at < PHOTOS_GOOD)) return;
  photosKnown.asking = true;
  try {
    const all = await tauri.core.invoke("artist_photos");
    Object.assign(photosKnown, { all, at: performance.now() });
    showPhotos();
  } catch (why) {
    note(`artists: the photos could not be asked for. ${why}`);
  } finally {
    photosKnown.asking = false;
  }
}

// Something was picked by hand for an artist: who has which photo is asked for again.
function photosChanged() {
  if (!photosKnown.all) return;
  photosKnown.at = -PHOTOS_GOOD;
  askPhotos();
}

// Puts the photos on the cards that are near what is on show, on every page that is kept for Back too.
function showPhotos() {
  if (!photosKnown.all) return;
  for (const node of [...view.childNodes, ...drawn().flatMap((was) => was.nodes || [])]) {
    for (const card of node.querySelectorAll(".artist-card.is-near")) putPhoto(card, photoOf(card));
  }
}

// Whose photo is not known may have an album's cover instead, which came with the card (`sleeve`).
const photoOf = (card) => photosKnown.all[card.dataset.artist] || (card.dataset.sleeve ? { cover: card.dataset.sleeve } : null);

// One card's photo. One that is there already stays. Another one comes over it.
function putPhoto(card, photo) {
  const what = JSON.stringify(photo || null), box = card.querySelector(".photo");
  if (card.dataset.photo === what) return;
  card.dataset.photo = what;
  const old = [...box.querySelectorAll(".photo-of")];
  const gone = () => old.forEach((one) => one.remove());
  const none = () => {
    if (card.dataset.photo !== what) return;
    gone();
    box.classList.add("is-none");
  };
  if (!photo) return none();
  const part = el("span", "photo-of"), picture = el("img");
  picture.alt = "";
  picture.draggable = false;
  picture.src = photo.cover ? mediaBase + coverAddress(photo.cover) : lookAddress(photo);
  part.append(picture);
  if (photo.cover) {
    // A cover is never cut: it stands in the middle, on itself out of focus.
    const behind = picture.cloneNode();
    behind.className = "photo-behind";
    part.classList.add("is-cover");
    part.prepend(behind);
  }
  picture.decode().then(() => {
    if (card.dataset.photo !== what) return;
    box.classList.remove("is-none");
    box.append(part);
    // Its first style has to be drawn for it to come in from.
    part.getBoundingClientRect();
    part.classList.add("is-lit");
    setTimeout(gone, 500);
  }, none);
}

// An artist without an id is not in the library: the card leads nowhere. With `act`, a press does that instead.
function artistCard(artist, letter, act) {
  const card = artist.id ? press("artist-card", act || (() => go({ kind: "artist", id: artist.id }))) : el("div", "artist-card is-outside");
  card.dataset.artist = artist.id || "";
  if (artist.sleeve) card.dataset.sleeve = artist.sleeve;
  const photo = el("span", "photo");
  photo.innerHTML = `<svg class="photo-none" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.artists}</svg>`;
  if (letter) {
    card.dataset.letter = letter;
    photo.append(el("span", "photo-letter", letter));
  }
  card.append(photo, el("span", "artist-card-name", artist.name || "No name"));
  if (artist.albums) card.append(el("span", "ma-data", plural(artist.albums, "release", "releases")));
  onceNear(card, () => {
    card.classList.add("is-near");
    if (photosKnown.all) putPhoto(card, photoOf(card));
  });
  return card;
}

// The letters there are, on one line that stays in sight. Pressed, the first artist of that letter comes up.
function letterRow(letters, grid) {
  const row = el("nav", "letters");
  row.setAttribute("aria-label", "Letters");
  row.append(...letters.map(({ letter }) => {
    const key = press("letter", () => {
      const first = [...grid.children].find((card) => card.dataset.letter === letter);
      first.scrollIntoView({ block: "start", behavior: isCalm() ? "auto" : "smooth" });
    });
    key.textContent = letter;
    key.setAttribute("aria-label", `Go to ${letter}`);
    return key;
  }));
  return row;
}

function artistNames(letters) {
  return letters.flatMap(({ letter, artists }) => {
    const names = el("div", "names");
    names.append(...artists.map((artist) => {
      const row = press("name", () => go({ kind: "artist", id: artist.id }));
      row.append(el("span", "name-text", artist.name || "No name"), el("span", "ma-data", artist.albums));
      return row;
    }));
    return [el("p", "ma-label", letter), names];
  });
}

async function artistsPlace(place, have) {
  const got = await tauri.core.invoke("artists", { have: have ? have[0] : null });
  if (photosShown) askPhotos();
  if (got.same) return null;
  const letters = got.page.filter(({ artists }) => artists.length);
  const count = letters.reduce((sum, { artists }) => sum + artists.length, 0);
  let nodes = [];
  if (count && photosShown) {
    const grid = el("div", "artist-cards");
    grid.append(...letters.flatMap(({ letter, artists }) => artists.map((artist, at) => artistCard(artist, at ? "" : letter))));
    nodes = [letterRow(letters, grid), grid];
  } else {
    nodes = artistNames(letters);
  }
  return { title: `Artists · ${count}`, nodes, empty: count ? "" : "Navidrome lists no artists.", marks: [got.mark] };
}
