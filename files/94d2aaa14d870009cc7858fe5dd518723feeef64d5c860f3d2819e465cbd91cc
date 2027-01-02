// Talk a vibe: a few words, and the songs of the library that go with them. The page looks like a playlist's, and the
// words stand where a playlist has its name: other words there make another list. Atlas reads them and picks the
// songs (engine/src/vibe.rs asks it), and what it understood stands under them, to be left out with a press.
//
// Read after explore.js and edit.js, and before library.js, whose functions it uses once things are pressed.
"use strict";

const VIBE_TRIES = ["British, like Lovejoy and Panchiko. Sad, slow", "Driving at night", "90s, loud guitars, no rap", "An hour to fall asleep to", "Warm and happy, a woman sings"];
// The longest text Atlas reads.
const VIBE_LETTERS = 400;
// Atlas forgets how to read words after a quarter of an hour, and takes a second or two to learn it again.
const VIBE_WARM = 10 * 60 * 1000;
// What was typed on Explore and not asked for yet.
let vibeTyped = "";
let vibeWarm = -Infinity;
// What is asked for again when the connection is back: the page on show, while it has no answer.
let vibeWaits = null;

const oneLine = (words) => words.replace(/\s+/g, " ").trim();

// Has Atlas get ready while somebody types. Hands back why it can't, or nothing.
async function warmVibe() {
  if (!lineUp || performance.now() - vibeWarm < VIBE_WARM) return "";
  vibeWarm = performance.now();
  try {
    const { ready, why } = await tauri.core.invoke("vibe_ready");
    if (ready) return "";
    vibeWarm = -Infinity;
    return why;
  } catch (why) {
    vibeWarm = -Infinity;
    return String(why);
  }
}

// Where the words go, as large as a name, and the key that sends them. It grows with what is typed. Enter sends them too.
function vibeField(words, placeholder, send, typed) {
  const form = el("form", "vibe-ask"), grow = el("div", "vibe-grow"), field = el("textarea", "vibe-words"), key = press("ma-icon", () => give());
  field.rows = 1;
  field.maxLength = VIBE_LETTERS;
  field.placeholder = placeholder;
  field.spellcheck = false;
  field.setAttribute("autocorrect", "off");
  field.setAttribute("autocapitalize", "off");
  field.setAttribute("aria-label", "What you are in the mood for, in your own words");
  buttonIcon(key, "forth", "Find songs for it");
  const drawn = () => {
    grow.dataset.words = field.value || placeholder;
    typed(field.value);
  };
  const give = () => send(oneLine(field.value));
  field.value = words;
  field.addEventListener("input", drawn);
  field.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    give();
  });
  form.addEventListener("submit", (event) => event.preventDefault());
  grow.append(field);
  form.append(grow, key);
  drawn();
  return { form, field };
}

// The way in, on Explore.
function vibeBand() {
  const band = el("section", "vibe-band online-only");
  const { form, field } = vibeField(vibeTyped, "Sad, slow, like Panchiko", (words) => {
    vibeTyped = "";
    field.value = "";
    field.dispatchEvent(new Event("input"));
    go({ kind: "vibe", words });
  }, (value) => (vibeTyped = value));
  field.addEventListener("focus", () => warmVibe());
  band.append(el("p", "ma-label", "Talk a vibe"), form);
  return band;
}

async function vibePlace(place, have) {
  if (have) {
    // What was found stays. Only what could not be asked for is asked for now.
    if (vibeWaits && vibeWaits.place === place) vibeWaits.ask();
    return null;
  }
  const head = el("div", "album-head release vibe"), light = sleeveLight("vibe", head);
  return { title: "Talk a vibe", nodes: [light, head, ...vibePage(place, head, light)], empty: "", marks: ["vibe"] };
}

// A name for the playlist out of the words.
function vibeName(words) {
  const name = words.replace(/[\s.,;:!]+$/, "");
  return (name.charAt(0).toUpperCase() + name.slice(1)).slice(0, 100);
}

// Fills the head, and hands back what stands under it.
function vibePage(place, head, light) {
  const cover = el("div", "vibe-cover"), about = el("div", "about"), facts = el("p", "ma-data"), parts = el("div", "vibe-parts"), told = el("div", "vibe-told"), keys = el("div", "vibe-keys");
  const body = el("div", "vibe-body"), rows = el("div", "tracks"), foot = el("div", "line vibe-foot");
  // The songs on show, the ones that were before others came, how many more there are, and which parts each song goes with.
  let songs = [], before = [], left = 0, asked = 0;
  const fits = new Map();
  place.words = place.words || "";
  place.off = place.off || [];

  const tell = (lines, wrong) => {
    told.replaceChildren(...lines.map((line) => el("p", wrong ? "small is-wrong" : "small", line)));
  };
  const ids = () => songs.map((song) => song.id);
  const from = () => ({ kind: "vibe", id: place.words, name: vibeName(place.words), cover: songs[0].cover });

  // Asks for songs. With `more` they go under the ones there are, else they take their place.
  const ask = async (more) => {
    const mine = (asked += 1);
    vibeWaits = { place, ask: () => ask(more) };
    if (!lineUp) {
      tell(["Atlas picks the songs, and it can't be reached. They come once it can."], false);
      return;
    }
    head.classList.add("is-asking");
    body.classList.add("is-asking");
    if (!songs.length) tell(["Going through your songs…"], false);
    try {
      const got = await tauri.core.invoke("vibe", { words: place.words, off: place.off, seen: more ? [...before, ...ids()] : before });
      if (mine !== asked) return;
      vibeWaits = null;
      draw(got, more);
    } catch (why) {
      if (mine !== asked) return;
      tell([String(why)], true);
      note(`vibe: asking FAILED. ${why}`);
    } finally {
      if (mine === asked) {
        head.classList.remove("is-asking");
        body.classList.remove("is-asking");
      }
    }
  };

  const others = () => {
    // Once all of them were on show it starts from the first again.
    before = left ? [...before, ...ids()] : [];
    ask();
  };

  const keep = async () => {
    const name = await askName("Keep as playlist", vibeName(place.words), "Keep it");
    if (name === null) return;
    const made = await changeList("playlist_make", { name, songs: ids() });
    if (made) go({ kind: "playlist", id: made.id });
  };

  // What was understood. A press leaves a part out, or counts it again.
  const partKey = (part) => {
    const key = press(part.off ? "vibe-part is-out" : "vibe-part", () => {
      place.off = part.off ? place.off.filter((id) => id !== part.id) : [...place.off, part.id];
      before = [];
      ask();
    }, part.label);
    key.title = part.off ? "Count it again" : "Leave it out";
    key.setAttribute("aria-pressed", String(!part.off));
    return key;
  };

  const draw = (got, more) => {
    const held = parts.contains(document.activeElement) ? [...parts.children].indexOf(document.activeElement) : -1, had = songs.length, first = more ? had : 0;
    songs = more ? [...songs, ...got.songs] : got.songs;
    left = got.left;
    if (!more) {
      fits.clear();
      rows.replaceChildren();
      cover.replaceChildren(songs.length ? mixCovers(songs) : vibeSign());
      // Songs that take the place of others are there at once, and only grow bright again.
      if (!had) [cover, body].forEach((one) => comeIn(one, 400));
    }
    for (const [at, song] of got.songs.entries()) {
      const row = songOfAny(song, () => playSongs(songs, first + at, from()));
      fits.set(row, song.fits);
      rows.append(row);
    }
    facts.textContent = songs.length ? `${plural(songs.length, "song", "songs")}  //  ${longClock(songs.reduce((sum, song) => sum + (song.seconds || 0), 0))}` : "";
    parts.replaceChildren(...got.parts.map(partKey));
    if (held >= 0 && parts.children[held]) parts.children[held].focus();
    tell(got.said, false);
    keys.replaceChildren(...(songs.length ? [signKeys([
      ["play", "Play", () => playSongs(songs, 0, from())], ["playNext", "Play Next", () => addToQueue(songs, true)], ["playLast", "Play Last", () => addToQueue(songs, false)],
      ...(left || before.length ? [["again", "Get other songs", others, "online apart"]] : []), ["listAdd", "Keep as playlist", keep, "online"],
    ], { name: from().name, given: (plays) => plays(songs, from()) })] : []));
    foot.hidden = !left || !songs.length;
    rows.hidden = !songs.length;
    lightFrom(light, lightCovers(songs));
    markPlaying();
    markFiles();
  };

  // The parts that a song goes with light up while the pointer rests on it.
  const show = (row) => {
    const its = fits.get(row) || [];
    for (const key of parts.children) key.classList.toggle("is-fit", its.includes(key.textContent));
  };
  rows.addEventListener("pointerover", (event) => show(event.target.closest(".track")));
  rows.addEventListener("pointerleave", () => show(null));

  // Asks for other words than there are, or for the same ones from the start.
  const send = (words) => {
    if (!words) return;
    if (words !== place.words) Object.assign(place, { words, off: [] });
    before = [];
    tries.hidden = true;
    ask();
  };
  const { form, field } = vibeField(place.words, "Say what you are in the mood for", send, () => {});
  const tries = el("div", "vibe-tries");
  tries.append(el("p", "ma-label", "Such as"), ...VIBE_TRIES.map((words) => {
    const one = press("vibe-try", () => {
      field.value = words;
      field.dispatchEvent(new Event("input"));
      send(words);
    }, words);
    return one;
  }));

  const further = press("ma-btn online-only", () => ask(true), "More like it");
  foot.append(further);
  foot.hidden = rows.hidden = true;
  cover.append(vibeSign());
  about.append(form, facts, parts, told, keys);
  head.append(cover, about);
  body.append(rows, foot);
  if (place.words) {
    tries.hidden = true;
    ask();
  } else {
    warmVibe().then((why) => why && !place.words && tell([why], true));
    requestAnimationFrame(() => field.isConnected && field.focus({ preventScroll: true }));
  }
  return [tries, body];
}

// What stands in the place of the covers while there are none.
function vibeSign() {
  const box = el("div", "vibe-sign");
  box.innerHTML = `<svg viewBox="0 0 14 14" aria-hidden="true">${SIGNS.vibe}</svg>`;
  return box;
}
