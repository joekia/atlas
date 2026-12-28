// What a search finds in the lyrics: songs with the line that has these words in it, marked. A press plays the song from a
// moment before that line, and what was lined up stays. Songs that mean it in another language stand under those, each with
// its line and the English of it. Which songs those are, and what is marked, is told by the Rust side (engine/src/lines.rs).
// Read before library.js, which has the rest of a search.
"use strict";

// How long a search waits for the lyrics, in ms. When they take longer they come in behind the rest.
const LINES_WAIT = 400;

function markedLine(look, pieces) {
  const line = el("span", look);
  line.append(...pieces.map(([text, hit]) => (hit ? el("mark", "", text) : text)));
  return line;
}

function foundLine({ song, line, sound, english, from }) {
  const row = songOfAny(song, () => (farBack(), change(tauri.core.invoke("queue_hear", { song, seconds: from || 0 })))), said = el("div", "found-line");
  if (from !== null) said.append(el("span", "ma-data found-at", clock(Math.round(from))));
  said.append(markedLine("found-words", line));
  if (sound || english) said.append(markedLine("found-words found-under", sound || english));
  row.classList.add("has-line");
  row.append(said);
  return row;
}

// One of the two lists, `which` of LINE_LISTS, in a part of its own. More fetches the rest of it alone.
const LINE_LISTS = { sung: "Lyrics", english: "In other languages" };

function drawList(part, which, words, found) {
  const rows = el("div", "tracks"), more = press("ma-btn", async () => {
    more.disabled = true;
    try {
      const all = (await tauri.core.invoke("search_lines", { words, all: which }))[which];
      if (all.songs.length) drawList(part, which, words, all);
      markPlaying();
    } catch (why) {
      said("library-said", String(why), true);
    }
    more.disabled = false;
  });
  more.textContent = "More";
  rows.append(...found.songs.map(foundLine));
  part.replaceChildren(foundLabel(LINE_LISTS[which], found.songs.length, found.total > found.songs.length), rows, ...(found.more ? [more] : []));
}

// Fills `box` with what was found. Hands back how many songs it is.
function drawLines(box, found) {
  if (found.why) note(`lyrics: ${found.why}`);
  const lists = Object.keys(LINE_LISTS).filter((which) => found[which]?.songs.length);
  box.replaceChildren(...(found.why ? [el("p", "small", `The lyrics were not looked through. ${found.why}`)] : lists.map((which) => {
    const part = el("div", "found-list");
    drawList(part, which, found.words, found[which]);
    return part;
  })));
  return lists.reduce((sum, which) => sum + found[which].total, 0);
}

// The lyrics for a search: a box for them and a key that goes there from the top. What is found later than the rest can
// wait for is put in the box then, and `late` is called with how many songs it is.
async function foundLines(words, late) {
  const box = el("section", "found-lines"), jump = press("link", () => box.scrollIntoView({ block: "start", behavior: isCalm() ? "auto" : "smooth" }));
  box.setAttribute("aria-label", "Lyrics");
  const tell = (count) => {
    jump.textContent = `${plural(count, "song has", "songs have")} it in the lyrics`;
    jump.hidden = !count;
    return count;
  };
  tell(0);
  if (!words) return { box, jump };
  let waits = true;
  const asked = tauri.core.invoke("search_lines", { words, all: null }).catch((why) => ({ why: String(why) })).then((found) => {
    const count = tell(drawLines(box, found));
    if (!waits) late(count);
  });
  await Promise.race([asked, new Promise((done) => setTimeout(done, LINES_WAIT))]);
  waits = false;
  return { box, jump };
}
