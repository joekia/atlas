// The light of covers behind a page, for an artist and for an album. And an artist's page: the colours of the
// artist's covers over the whole window, a video or a photo of the artist at the top of it, the artist's logo or else the name as large as it fits, and the releases under it.
//
// Read after library.js, whose functions it uses once something is pressed.
"use strict";

// The order an artist's releases are in: "newest" or "oldest" by year, or "name". It is kept from one artist
// to the next.
let artistOrder = "newest";

// ---- The light

// How many covers the colours are taken from.
const LIGHT_COVERS = 8;

// Covers from all over the artist's years: the first and the last, and some in between.
function lightCovers(albums) {
  const all = [...new Set(albums.map((album) => album.cover).filter(Boolean))];
  const count = Math.min(LIGHT_COVERS, all.length);
  return Array.from({ length: count }, (unused, at) => all[count === 1 ? 0 : Math.round((at * (all.length - 1)) / (count - 1))]);
}

// One soft light: a small round picture that fades to nothing, which the stylesheet makes as large as it wants.
function glow(colour) {
  const canvas = el("canvas");
  canvas.width = canvas.height = 128;
  const pen = canvas.getContext("2d");
  const [red, green, blue] = colour.match(/\d+/g);
  const round = pen.createRadialGradient(64, 64, 0, 64, 64, 64);
  for (let at = 0; at <= 1; at += 0.125) {
    round.addColorStop(at, `rgba(${red}, ${green}, ${blue}, ${((1 + Math.cos(Math.PI * at)) / 2).toFixed(3)})`);
  }
  pen.fillStyle = round;
  pen.fillRect(0, 0, 128, 128);
  return canvas;
}

// What shines for the colours of some covers: `{ground, lights, tint}`. `tint` is for keys, and empty when the covers
// have no colour.
function shineOf({ found, cast, light: bright }) {
  // Where no colour stands out, the soft one that lies over it all. Sleeves in black and white shine a cool white.
  const colours = found.length ? found : [cast || { hue: 0.72, strength: 0 }];
  const plain = !found.length, soft = cast ? Math.min(0.075, Math.max(0.035, cast.strength * 3.2)) : 0.012;
  // Dark sleeves make a darker page than light ones.
  const mood = Math.min(0.03, Math.max(-0.1, (bright - 0.5) * 0.4));
  const shine = (one, lighter) => (plain ? shade(0.42 + mood + lighter, soft, one.hue) : shining(one, mood + lighter));
  return {
    ground: plain ? shade(0.2, soft * 0.8, colours[0].hue) : shade(0.33 + mood, 0.085, colours[0].hue),
    // With fewer colours than lights they come round again, a shade lighter or darker.
    lights: [0, 1, 2, 3, 0].map((which, at) => glow(shine(colours[which % colours.length], [0, 0, -0.03, 0, 0.05][at]))),
    tint: !plain || cast ? keyColour(colours[0]) : "",
  };
}

// The same light inside a box of a page, behind what stands in it: a pinned playlist, the songs that are loved.
function boxLight(box, covers, turn) {
  const light = el("div", "box-light");
  box.classList.add("is-boxed");
  box.prepend(light);
  if (covers.length) {
    coverColours(covers, turn).then((colours) => {
      if (!colours.read) return;
      const { ground, lights, tint } = shineOf(colours);
      light.style.backgroundColor = ground;
      light.append(...lights.slice(0, 4));
      if (tint) box.style.setProperty("--tint", tint);
      light.classList.add("is-lit");
    });
  }
  return light;
}

// The light behind an artist's page or an album's: the colours that stand out on the covers, five lights that
// drift past each other. It stands on the page with the rest, so it goes and comes back with it. `page` gets the
// colour for its keys. When the page of the same one (`id`) is drawn again it keeps its light, and with it a video
// that plays.
function sleeveLight(id, albums, page) {
  const old = byId("view").querySelector(".sleeve-light");
  if (old && old.dataset.of === id) {
    old.page = page;
    page.style.setProperty("--tint", old.dataset.tint || "");
    return old;
  }
  const light = el("div", "sleeve-light");
  light.dataset.of = id;
  light.page = page;
  const covers = lightCovers(albums);
  if (covers.length) {
    coverColours(covers).then((colours) => {
      if (!colours.read) return;
      const { ground, lights, tint } = shineOf(colours);
      light.style.backgroundColor = ground;
      light.append(...lights);
      if (tint) light.page.style.setProperty("--tint", (light.dataset.tint = tint));
      light.classList.add("is-lit");
    });
  }
  return light;
}

// ---- The video or the photo, and the logo
//
// Atlas finds them (they are what Apple Music's own artist page shows, or Wikimedia's) and the Rust side keeps
// them. An artist who has none keeps the colours and the name in letters.

// How long the page waits for them before it is shown without. They are put in when they come.
const LOOK_WAIT = 400;

const lookAddress = (part) => `${mediaBase}/look/${part.f}`;
const inTime = (wanted) => Promise.race([wanted, new Promise((done) => setTimeout(done, LOOK_WAIT))]);

// The picture at the top of the page, fading into the colours below. It moves off with the page. A wide one
// fills the window from side to side, a square one stands on the right.
function artistStage(look, light) {
  if (!look.still && !look.video) return Promise.resolve();
  const stage = el("div", "artist-stage");
  stage.classList.toggle("is-photo", !look.video && look.still.kind === "photo");
  light.append(stage);
  if (look.video && !matchMedia("(prefers-reduced-motion: reduce)").matches) artistFilm(stage, look.video);
  if (!look.still) return Promise.resolve();
  const picture = el("img");
  picture.alt = "";
  picture.src = lookAddress(look.still);
  stage.prepend(picture);
  return picture.decode().then(() => stage.classList.add("is-lit"), () => {
    picture.remove();
    if (!look.video) stage.remove();
  });
}

// The video plays over the photo, with no sound, round and round, once all of it is here. It stands still
// while nobody can see it: another page is on show, this one is scrolled down, or the window is hidden.
async function artistFilm(stage, film) {
  try {
    await tauri.core.invoke("look_bring", { file: film.f });
  } catch (why) {
    note(`An artist's video could not be fetched: ${why}`);
    return;
  }
  const video = el("video");
  Object.assign(video, { muted: true, defaultMuted: true, loop: true, playsInline: true, disablePictureInPicture: true, disableRemotePlayback: true, preload: "auto" });
  video.addEventListener("playing", () => {
    video.classList.add("is-lit");
    stage.classList.add("is-lit");
  }, { once: true });
  video.addEventListener("error", () => {
    note(`An artist's video can't be played: ${video.error ? `${video.error.code} ${video.error.message}` : "no reason given"}`);
    video.remove();
  });
  video.src = lookAddress(film);
  stage.append(video);
  let seen = false;
  const turn = () => (seen && !document.hidden ? video.play().catch(() => {}) : video.pause());
  new IntersectionObserver((all) => {
    seen = all.at(-1).isIntersecting;
    turn();
  }).observe(stage);
  document.addEventListener("visibilitychange", () => stage.isConnected && turn());
}

document.addEventListener("scroll", (event) => {
  const stage = event.target === scroller() && document.querySelector(".artist-stage");
  if (stage) stage.style.setProperty("--up", `${-Math.max(0, event.target.scrollTop)}px`);
}, { capture: true, passive: true });

// The logo in place of the name. Logos come in every shape: each gets about as much room as the others,
// however wide or high it is.
async function artistLogo(head, name, logo) {
  const mark = el("img");
  mark.alt = name;
  mark.src = lookAddress(logo);
  try {
    await mark.decode();
  } catch {
    return;
  }
  head.replaceChildren(mark);
  head.classList.add("has-logo");
  head.style.setProperty("--wide", (logo.w / logo.h).toFixed(3));
  head.style.setProperty("--even", Math.sqrt(logo.w / logo.h).toFixed(3));
}

// ---- The name

// How wide a name is, in letters of the display face. It has none but Latin ones. The others come from a wider
// face, and those of Chinese, Japanese and Korean are as wide as they are high.
function letters(words) {
  return [...words].reduce((sum, letter) => sum + (letter < "\u0250" ? 1 : /[\u1100-\u11ff\u2e80-\ud7af\uf900-\ufaff\uff00-\uff60]/.test(letter) ? 2.3 : 1.6), 0);
}

// The name of an artist. A long one is set on two lines, broken where they come out most alike. The
// stylesheet makes it as large as the longest line leaves room for.
function artistName(name) {
  const words = name.split(" ");
  let lines = [name];
  if (letters(name) > 13 && words.length > 1) {
    const breaks = words.slice(1).map((unused, at) => [words.slice(0, at + 1).join(" "), words.slice(at + 1).join(" ")]);
    const widest = (pair) => Math.max(...pair.map(letters));
    lines = breaks.reduce((best, pair) => (widest(pair) < widest(best) ? pair : best));
  }
  const head = el("h2", "artist-name");
  lines.forEach((line, at) => {
    if (at) head.append(" ");
    head.append(el("span", "", line));
  });
  head.classList.toggle("is-foreign", [...name].some((letter) => letter > "\u024f" && !/[\u2000-\u206f]/.test(letter)));
  head.style.setProperty("--letters", Math.max(4, ...lines.map(letters)));
  head.style.setProperty("--lines", lines.length);
  return head;
}

// ---- The songs

// The songs of an album as the queue takes them: one with no cover or album of its own has the album's.
function songsOf(album) {
  return album.tracks.map((track) => ({ ...track, cover: track.cover || album.cover, album: track.album || album.name }));
}

// All the songs of these albums, album by album, a few albums asked for at a time.
async function songsOfAll(albums) {
  const songs = [];
  for (let at = 0; at < albums.length; at += 6) {
    const some = await Promise.all(albums.slice(at, at + 6).map((album) => tauri.core.invoke("album", { id: album.id, have: null })));
    songs.push(...some.flatMap((got) => songsOf(got.page)));
  }
  return songs;
}

// ---- The page

async function artistPlace(place, have) {
  const got = await tauri.core.invoke("artist", { id: place.id, have: have ? have[0] : null });
  if (got.same) {
    return null;
  }
  const artist = got.page;
  const looked = tauri.core.invoke("artist_look", { name: artist.name || "", albums: artist.albums.map((album) => album.id) }).catch((why) => {
    note(`The look of an artist's page: ${why}`);
    return null;
  });
  const told = tauri.core.invoke("artist_story", { name: artist.name || "", albums: artist.albums.map((album) => album.id) });
  const order = place.order || artistOrder;
  artistOrder = order;
  // The Rust side sorts the albums by kind of release (album, EP, single and the rest), from what the files
  // say, and each kind by year both ways. With no word on any album they are one group with no name.
  const groups = (artist.groups || []).map((set) => ({ label: set.label, albums: (set[order] || set.at).map((at) => artist.albums[at]).filter(Boolean) }));
  const inOrder = groups.flatMap((set) => set.albums);

  const hero = el("header", "artist-hero");
  const songs = artist.albums.reduce((sum, album) => sum + (album.songs || 0), 0);
  const seconds = artist.albums.reduce((sum, album) => sum + (album.seconds || 0), 0);
  const years = artist.albums.map((album) => album.year).filter(Boolean);
  const [first, last] = [Math.min(...years), Math.max(...years)];
  const facts = [plural(artist.albums.length, "release", "releases"), songs && plural(songs, "song", "songs"), seconds && longClock(seconds),
    years.length && (first === last ? first : `${first}–${last}`)];
  const head = artistName(artist.name || "No name");
  hero.append(head, el("p", "ma-data", facts.filter(Boolean).join("  //  ")));
  if (inOrder.length) {
    const keys = el("div", "artist-keys");
    // The songs are asked for once a key is pressed: an artist can have a thousand.
    const withSongs = (act) => async () => {
      keys.querySelectorAll("button").forEach((key) => (key.disabled = true));
      said("library-said", `Getting the songs of ${artist.name}.`, false);
      try {
        const all = await songsOfAll(inOrder);
        said("library-said", "", false);
        if (all.length) await act(all);
      } catch (why) {
        said("library-said", String(why), true);
      } finally {
        keys.querySelectorAll("button").forEach((key) => (key.disabled = false));
      }
    };
    for (const [icon, label, act] of [
      ["play", "Play", (all) => playSongs(all, 0)],
      ["shuffle", "Shuffle", async (all) => {
        await playSongs(all, Math.floor(Math.random() * all.length));
        setShuffle(true);
      }],
      ["playLast", "Play Last", (all) => addToQueue(all, false)],
    ]) {
      const key = press("ma-icon", withSongs(act));
      buttonIcon(key, icon, `${label} · ${artist.name}`);
      key.classList.toggle("is-main", icon === "play");
      keys.append(key);
    }
    keys.append(loveKey("artist", artist));
    hero.append(keys);
  }

  const page = el("div", "artist-page");
  const story = el("div", "story-place"), known = el("p", "ma-data artist-facts");
  page.append(hero, story);
  const read = Promise.all([storyPlace(told, artist.name, story), told.then((all) => {
    known.textContent = storyFacts(all);
    if (known.textContent) hero.querySelector(".ma-data").after(known);
  }, () => {})]);
  groups.forEach((set, at) => {
    const head = el("div", "artist-kind");
    if (set.label) {
      head.append(el("h3", "", set.label), el("span", "ma-data", set.albums.length));
    }
    if (at === 0 && artist.albums.length > 1) {
      const orders = el("div", "line");
      for (const [one, label] of [["newest", "Newest first"], ["oldest", "Oldest first"], ["name", "A to Z"]]) {
        // Another order takes this one's place. Back does not walk through orders.
        const pick = press("ma-btn", () => go({ kind: "artist", id: place.id, order: one }, false));
        pick.textContent = label;
        pick.classList.toggle("is-on", one === order);
        orders.append(pick);
      }
      head.append(orders);
    }
    const grid = el("div", "grid");
    grid.append(...set.albums.map((album) => albumCard(album, false)));
    page.append(...(head.childNodes.length ? [head] : []), grid);
  });
  const light = sleeveLight(place.id, artist.albums, page);
  const dressed = looked.then((look) => look && Promise.all([!light.querySelector(".artist-stage") && artistStage(look, light), look.logo && artistLogo(head, artist.name, look.logo)]));
  await inTime(Promise.all([dressed, read]));
  return { title: "Artist", nodes: [light, page], empty: artist.albums.length ? "" : "Navidrome lists no albums for this artist.", marks: [got.mark] };
}
