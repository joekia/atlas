// Your own picks: how an artist's page looks. A menu on the page sets the font of the name, the logo, and what lies
// behind it all. Every press shows at once on the page, and is kept.
//
// What Atlas found is under it, and comes back when a pick is taken out. Which goes over which is the Rust side's
// to say (`picks::dress`). Read after app.js and before library.js, whose functions it uses once things are pressed.
"use strict";

// ---- Fonts

// Fonts that come with a Mac (a few with Windows), and the app's own: the name, how bold, and whether a name is set
// in capitals. Only those that are here are offered.
const FACES = [
  ["IBM Plex Sans", 600, false], ["IBM Plex Mono", 400, false], ["Helvetica Neue", 700, false], ["Futura", 500, true], ["Avenir Next Condensed", 800, true],
  ["DIN Condensed", 700, true], ["Bahnschrift", 700, true], ["Impact", 400, true], ["Phosphate", 400, true], ["Rockwell", 700, false], ["Copperplate", 700, true],
  ["Didot", 700, false], ["Bodoni 72", 700, false], ["Baskerville", 600, false], ["Georgia", 700, false], ["Hoefler Text", 900, false], ["American Typewriter", 600, false],
  ["Courier New", 700, false], ["Optima", 700, false], ["Gill Sans", 700, false], ["Snell Roundhand", 700, false], ["SignPainter", 400, false], ["Brush Script MT", 400, false],
  ["Marker Felt", 400, false], ["Chalkduster", 400, false], ["Noteworthy", 700, false], ["Bradley Hand", 700, false], ["Trattatello", 400, false], ["Luminari", 400, false],
  ["Herculanum", 400, true], ["Papyrus", 400, false], ["Party LET", 400, false],
];

const ruler = document.createElement("canvas").getContext("2d");
const wideIn = (family, bold, words) => {
  ruler.font = `${bold} 100px ${family}`;
  return ruler.measureText(words).width / 100;
};

// Whether this computer has a font: letters come out as wide as in the one that would stand in for it, twice, only
// when it has not.
const hasFace = (face) => ["monospace", "serif"].some((other) => wideIn(`"${face}", ${other}`, 400, "Mamegi 0w1l") !== wideIn(other, 400, "Mamegi 0w1l"));
let facesHere = null;
const faces = () => (facesHere ||= FACES.filter(([face]) => hasFace(face)));

// The fonts that were added by hand, once each has been read. A page may not fetch a font by an address, so its
// bytes come from the Rust side.
const ownFaces = new Map();

function ownFace(file) {
  if (!ownFaces.has(file)) {
    const family = `pick-${file.split(".")[0]}`;
    ownFaces.set(file, tauri.core.invoke("pick_bytes", { file }).then((bytes) => readFace(family, bytes)).then(() => family).catch((why) => {
      ownFaces.delete(file);
      note(`picks: a font could not be read. ${why}`);
      return null;
    }));
  }
  return ownFaces.get(file);
}

async function readFace(family, bytes) {
  // It is one weight, whichever is asked for: a browser would thicken it by itself.
  const face = new FontFace(family, bytes, { weight: "1 1000" });
  await face.load();
  document.fonts.add(face);
}

// The font a name is written in: `{family, bold, caps, width}`, where `width` says how wide some words are, counted
// in letters of the display face, as the stylesheet wants it. Null for the app's own way.
async function fontOf(look) {
  const { font, caps } = look || {};
  if (!font && typeof caps !== "boolean") return null;
  const own = font && font.f ? await ownFace(font.f) : null;
  if (font && font.f && !own) return null;
  const known = font && font.face && FACES.find(([face]) => face === font.face);
  const [family, bold, usual] = own ? [`"${own}"`, 400, false] : font ? [`"${font.face}"`, known ? known[1] : 400, known ? known[2] : false] : ["var(--font-display)", 700, true];
  return fontWith(family, bold, typeof caps === "boolean" ? caps : usual);
}

function fontWith(family, bold, caps) {
  const spelled = family.startsWith("var(") ? '"Agency FB", sans-serif' : `${family}, sans-serif`;
  return { family, bold, caps, width: (words) => wideIn(spelled, bold, caps ? words.toUpperCase() : words) / 0.47 };
}

function writeIn(node, { family, bold, caps }) {
  node.classList.add("is-picked");
  Object.assign(node.style, { fontFamily: family.startsWith("var(") ? family : `${family}, var(--font-display)`, fontWeight: bold, textTransform: caps ? "uppercase" : "none" });
}

// ---- Files

let fileKey = null;

// Opens the computer's own window to choose a file. Nothing comes of it when it is closed.
function chooseFile(endings) {
  return new Promise((chosen) => {
    // Kept here: one that nothing holds on to may be gone before the window is closed.
    fileKey = el("input");
    fileKey.type = "file";
    fileKey.accept = endings;
    fileKey.addEventListener("change", () => fileKey.files[0] && chosen(fileKey.files[0]));
    fileKey.click();
  });
}

const sendFile = (part, name, bytes) => tauri.core.invoke("pick_file", new Uint8Array(bytes), { headers: { part, name: encodeURIComponent(name) } });

const addressOf = (file) => new Promise((done, failed) => {
  const reader = new FileReader();
  reader.addEventListener("load", () => done(reader.result));
  reader.addEventListener("error", () => failed("That file could not be read."));
  reader.readAsDataURL(file);
});

// The most a side of a picture measures: a logo, and what lies behind a page.
const LOGO_MOST = 1600;
const BACK_MOST = 2560;

// A picture as it is kept: no larger than it is shown, and a logo without the empty room around it. `dark` is true
// for a logo that would be lost on the page: dark letters with nothing behind them.
async function pictureOf(file, logo) {
  const image = new Image();
  image.src = await addressOf(file);
  await image.decode().catch(() => {
    throw "That picture can't be read. A PNG, a JPEG or an SVG works.";
  });
  const most = logo ? LOGO_MOST : BACK_MOST, side = Math.max(image.naturalWidth, image.naturalHeight);
  if (!side) throw "That picture doesn't say how large it is. Try a PNG.";
  // One that is drawn, not made of dots, is as sharp at any size.
  const by = file.type === "image/svg+xml" ? most / side : Math.min(1, most / side);
  let canvas = Object.assign(el("canvas"), { width: Math.max(1, Math.round(image.naturalWidth * by)), height: Math.max(1, Math.round(image.naturalHeight * by)) });
  const pen = canvas.getContext("2d");
  pen.imageSmoothingQuality = "high";
  pen.drawImage(image, 0, 0, canvas.width, canvas.height);
  let dark = false;
  if (logo) {
    const { width, height } = canvas, dots = pen.getImageData(0, 0, width, height).data;
    let [left, top, right, foot, solid, light] = [width, height, -1, -1, 0, 0];
    for (let at = 0; at < dots.length; at += 4) {
      if (dots[at + 3] < 16) continue;
      const x = (at / 4) % width, y = Math.floor(at / 4 / width);
      [left, right, top, foot] = [Math.min(left, x), Math.max(right, x), Math.min(top, y), Math.max(foot, y)];
      solid += 1;
      light += (0.2126 * dots[at] + 0.7152 * dots[at + 1] + 0.0722 * dots[at + 2]) / 255;
    }
    if (!solid) throw "That picture is empty.";
    dark = solid < 0.97 * width * height && light / solid < 0.35;
    const cut = Object.assign(el("canvas"), { width: right - left + 1, height: foot - top + 1 });
    cut.getContext("2d").drawImage(canvas, -left, -top);
    canvas = cut;
  }
  const blob = await new Promise((done) => canvas.toBlob(done, logo ? "image/png" : "image/jpeg", 0.9));
  if (!blob) throw "That picture is too large to be used here.";
  return { bytes: await blob.arrayBuffer(), w: canvas.width, h: canvas.height, dark };
}

// ---- The menu

// The artist's page the menu is open for (`worn` in artist.js), and the menu.
let picking = null;
const picksMenu = document.createElement("aside");
picksMenu.className = "picks";
picksMenu.hidden = true;
picksMenu.tabIndex = -1;
picksMenu.setAttribute("aria-label", "How this artist's page looks");
byId("library").append(picksMenu);

function picksKey(worn) {
  const key = press("ma-icon", () => (picking && !picksMenu.hidden ? closePicks() : openPicks(worn)));
  buttonIcon(key, "look", `Change the look · ${worn.artist.name || "No name"}`);
  worn.key = key;
  return key;
}

async function openPicks(worn) {
  picking = worn;
  picksMenu.hidden = false;
  picksMenu.scrollTop = 0;
  await drawPicks();
  picksMenu.focus({ preventScroll: true });
}

function closePicks() {
  if (picksMenu.hidden) return;
  picksMenu.hidden = true;
  const key = picking && picking.key;
  picking = null;
  if (key && key.isConnected && picksMenu.contains(document.activeElement)) key.focus();
}

// Another page is on show: the menu goes with the artist it was open for.
function keepPicks() {
  if (picking && !(here && here.kind === "artist" && here.id === picking.artist.id)) closePicks();
}

// The page of an artist was dressed. It may be drawn anew, in another order: the menu goes on with that one.
function picksWorn(worn) {
  if (picking && picking.artist.id === worn.artist.id) picking = worn;
}

document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || picksMenu.hidden || byId("library").hidden || byId("ask").open) return;
  event.stopImmediatePropagation();
  closePicks();
}, { capture: true });

function saidPicks(words) {
  const line = picksMenu.querySelector(".picks-said");
  if (line) line.textContent = words;
}

let pickTurn = 0;

// Keeps some changes to the pick, and shows them. What is null is taken out. Of presses that come fast, only the
// last one is shown.
async function repick(changes) {
  const worn = picking, before = worn.look, mine = ++pickTurn;
  const pick = Object.fromEntries(Object.entries({ ...(worn.look.pick || {}), ...changes }).filter(([, value]) => value !== null));
  // The next press goes on from this one, also when it comes before the answer.
  worn.look = { ...worn.look, pick };
  try {
    await tauri.core.invoke("artist_pick", { id: worn.artist.id, pick });
    const look = await artistLook(worn.artist);
    if (mine !== pickTurn) return;
    await wear(worn, look);
    for (const was of trail) {
      if (was.place.kind === "favorites") was.place.stale = true;
    }
    photosChanged();
    if (mine === pickTurn && picking) await drawPicks();
  } catch (why) {
    if (mine === pickTurn) worn.look = before;
    if (picking) saidPicks(String(why));
  }
}

// The name in letters: that is a pick only where there is a logo of theirs.
const inLetters = () => (((picking && picking.look.theirs) || {}).logo ? "letters" : null);

// Does what it takes to add a file, and says what went wrong.
const adding = (act) => async () => {
  saidPicks("");
  try {
    await act();
  } catch (why) {
    if (picking) saidPicks(typeof why === "string" ? why : `That file can't be used: ${why.message || why}.`);
  }
};

const addFont = adding(async () => {
  const file = await chooseFile(".ttf,.otf,.woff,.woff2");
  const bytes = await file.arrayBuffer();
  await readFace("pick-try", bytes.slice(0)).catch(() => {
    throw "That is not a font that can be read here. A .ttf or .otf file works.";
  });
  const kept = await sendFile("font", file.name, bytes);
  await repick({ font: { f: kept.f }, caps: null, logo: inLetters() });
});

const addLogo = adding(async () => {
  const file = await chooseFile(".png,.svg,.jpg,.jpeg,.webp");
  const { bytes, w, h, dark } = await pictureOf(file, true);
  const kept = await sendFile("picture", file.name, bytes);
  await repick({ logo: "own", own_logo: { f: kept.f, w, h, ...(dark ? { white: true } : {}) } });
});

const addBack = adding(async () => {
  const file = await chooseFile(".jpg,.jpeg,.png,.webp,.heic");
  const { bytes, w, h } = await pictureOf(file, false);
  const kept = await sendFile("picture", file.name, bytes);
  await repick({ back: "own", own_back: { f: kept.f, w, h } });
});

// Some keys side by side, of which one is on.
function picksOf(all) {
  const line = el("div", "line picks-line");
  for (const [words, on, changes] of all.filter(Boolean)) {
    const key = press("ma-btn", () => repick(changes));
    key.textContent = words;
    key.classList.toggle("is-on", Boolean(on));
    key.setAttribute("aria-pressed", String(Boolean(on)));
    line.append(key);
  }
  return line;
}

const picksAct = (words, act) => {
  const key = press("ma-btn", act);
  key.textContent = words;
  return key;
};

// The name in every font there is. The app's own is the first.
function fontRows(name, pick, own) {
  const list = el("div", "picks-fonts");
  const row = (label, font, changes, on) => {
    const one = press("picks-font", () => repick({ ...changes, caps: null, logo: inLetters() }));
    const words = el("span", "picks-word", name);
    writeIn(words, font);
    one.append(words, el("span", "ma-data", label));
    one.classList.toggle("is-on", on);
    one.setAttribute("aria-pressed", String(on));
    one.setAttribute("aria-label", label);
    return one;
  };
  list.append(row("Agency FB", fontWith("var(--font-display)", 700, true), { font: null }, !pick.font));
  for (const { f, name: called, family } of own) {
    const spot = el("div", "picks-own");
    const drop = press("queue-out", async () => {
      try {
        await tauri.core.invoke("pick_font_drop", { file: f });
        await repick(pick.font && pick.font.f === f ? { font: null, caps: null } : {});
      } catch (why) {
        saidPicks(String(why));
      }
    });
    drop.textContent = "x";
    drop.title = "Take this font off the list";
    drop.setAttribute("aria-label", `Take ${called} off the list`);
    spot.append(row(called, fontWith(`"${family}"`, 400, false), { font: { f } }, Boolean(pick.font && pick.font.f === f)), drop);
    list.append(spot);
  }
  for (const [face, bold, caps] of faces()) {
    list.append(row(face, fontWith(`"${face}"`, bold, caps), { font: { face } }, Boolean(pick.font && pick.font.face === face)));
  }
  return list;
}

async function drawPicks() {
  const worn = picking, { artist, look } = worn;
  const pick = look.pick || {}, theirs = look.theirs || {}, name = artist.name || "No name";
  const fonts = await tauri.core.invoke("pick_fonts").catch(() => []);
  const own = (await Promise.all(fonts.map(async (font) => ({ ...font, family: await ownFace(font.f) })))).filter((font) => font.family);
  const font = await fontOf(look);
  if (picking !== worn) return;

  const part = (label, ...nodes) => {
    const box = el("section", "picks-part");
    box.append(el("h3", "ma-label", label), ...nodes);
    return box;
  };
  const head = el("div", "line picks-head"), close = press("mini", closePicks);
  close.textContent = "Done";
  head.append(el("p", "picks-title", "The look"), close);

  const caps = font ? font.caps : true;
  const adds = el("div", "line picks-line");
  adds.append(picksAct("Add a font", addFont), ...picksOf([["Capitals", caps, { caps: !caps, logo: inLetters() }]]).children);
  const letters = part("Font", fontRows(name, pick, own), adds);

  const shows = pick.logo || (theirs.logo ? "" : "letters");
  const logos = part("Logo", picksOf([
    theirs.logo && ["Theirs", !shows, { logo: null }],
    pick.own_logo && ["Yours", shows === "own", { logo: "own" }],
    ["Letters", shows === "letters", { logo: inLetters() }],
  ]));
  const logoAdds = el("div", "line picks-line");
  logoAdds.append(picksAct("Add a logo", addLogo));
  if (shows === "own" && pick.own_logo) {
    const { white, ...plain } = pick.own_logo;
    logoAdds.append(...picksOf([["White", white, { own_logo: white ? plain : { ...plain, white: true } }]]).children);
  }
  logos.append(logoAdds);

  const usual = theirs.video ? "video" : theirs.still ? "photo" : "colours", back = pick.back || usual;
  const backs = part("Background", picksOf([
    theirs.video && ["Video", back === "video", { back: null }],
    theirs.still && ["Photo", back === "photo", { back: usual === "photo" ? null : "photo" }],
    pick.own_back && ["Yours", back === "own", { back: "own" }],
    ["Colours", back === "colours", { back: usual === "colours" ? null : "colours" }],
  ]));
  const backAdds = el("div", "line picks-line");
  backAdds.append(picksAct("Add a picture", addBack));
  backs.append(backAdds);
  const covers = new Map(artist.albums.filter((album) => album.cover).map((album) => [album.cover, album.name || "No name"]));
  if (covers.size) {
    const grid = el("div", "picks-covers");
    for (const [cover, album] of covers) {
      const one = press("picks-cover", () => repick({ back: "cover", cover }));
      const on = back === "cover" && pick.cover === cover;
      one.classList.toggle("is-on", on);
      one.setAttribute("aria-pressed", String(on));
      one.setAttribute("aria-label", `The cover of ${album}`);
      one.title = album;
      one.append(coverImage(cover));
      grid.append(one);
    }
    backs.append(el("p", "small", "Or one cover, with its colours"), grid);
  }

  const reset = picksAct("Put everything back", () => repick(Object.fromEntries(Object.keys(pick).map((key) => [key, null]))));
  reset.disabled = !Object.keys(pick).length;
  const said = el("p", "small picks-said");
  said.setAttribute("role", "status");
  const scrolled = [picksMenu.scrollTop, (picksMenu.querySelector(".picks-fonts") || {}).scrollTop || 0];
  picksMenu.replaceChildren(head, said, letters, logos, backs, reset);
  picksMenu.scrollTop = scrolled[0];
  picksMenu.querySelector(".picks-fonts").scrollTop = scrolled[1];
}
