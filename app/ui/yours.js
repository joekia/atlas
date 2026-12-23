// You and this song: the day the song that plays was first heard, how often since, the week it was heard most, how much
// in each stretch of time from then until now, and what often comes right after it. At the right of the window, beside
// the lyrics and the credits (side.js).
//
// Every number is the Rust side's (engine/src/history/song.rs), out of the same listens as the History tab, and new ones
// come in the way they do there (history.js). It is all on this computer, so another song is asked for at once.
// Read after history.js and before library.js, whose functions it uses once something is on show.
"use strict";

// How often Atlas is asked for new listens while songs go by, and how long the song before stays when the answer to the
// next one takes its time, in ms.
const YOURS_LOOKS = 15 * 60 * 1000, YOURS_WAITS = 250;

// Which play it was last asked for, and which song is on show with what was said of it. `light` is the light of the
// cover `lit`.
const yours = { asked: "", song: "", told: "", asking: false, light: null, lit: "" };

// Called whenever a song starts or the queue changes, and with `came` when this comes on show or the connection comes
// back. The same song that starts once more has another past.
async function drawYours(came = false) {
  if (!yoursOnShow()) return;
  // Pages that take the place of others have it open at once. The light it needs is read a little later (artist.js).
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => drawYours(true), { once: true });
    return;
  }
  const song = current(), play = song ? [song.id, queue.serials[queue.at], enginePlay, plays].join(" ") : "";
  if (play === yours.asked && !came) return;
  yours.asked = play;
  if (!song) {
    showYours(null, {}, "Play a song to see since when you know it, and how often you came back.");
    return;
  }
  const told = await askYours();
  // Whether it was played before today's listens came in is only known once this play has started, a moment from now.
  if (told && !told.times) setTimeout(askYours, 5000);
  if (yoursOnShow() && performance.now() - lookedAt > (came ? LOOK_EVERY : YOURS_LOOKS)) lookForListens();
}

// Asks for the song that plays. One question at a time: whoever skips through ten songs asks for the last one.
async function askYours() {
  const song = current();
  if (!song || !yoursOnShow() || yours.asking) return;
  yours.asking = true;
  const waits = setTimeout(() => yours.song !== song.id && showYours(song, {}, "Getting what you listened to."), YOURS_WAITS);
  let told = {}, failed = "";
  try {
    const names = [song.title, song.artist, song.album].map((name) => name || "");
    told = await tauri.core.invoke("song_past", { id: song.id, names, now: Math.floor(Date.now() / 1000), zone: clockAhead() });
  } catch (why) {
    failed = String(why);
    note(`you and this song: ${why}`);
  }
  clearTimeout(waits);
  yours.asking = false;
  const now = current();
  if (now && now.id !== song.id) return askYours();
  if (now) showYours(song, told, failed, Boolean(failed) && lineUp);
  return told;
}

// ---- What it shows

// `line` stands there in place of the numbers: that it is looked for, or why there is nothing.
function showYours(song, told, line = "", wrong = false) {
  // What is on show already stays as it is, however often it is asked for. A new listen elsewhere changes no number here.
  const what = JSON.stringify([line, lineUp, { ...told, mark: "" }]);
  if (yours.song === (song ? song.id : "") && yours.told === what) return;
  Object.assign(yours, { song: song ? song.id : "", told: what });
  const names = byId("yours-song"), numbers = byId("yours-numbers"), next = byId("yours-next");
  names.textContent = names.title = song ? [song.title, song.artist].filter(Boolean).join(" · ") : "";
  said("yours-said", line, wrong);
  byId("yours").hidden = Boolean(line);
  if (line) return;
  numbers.replaceChildren(...yoursNumbers(told));
  next.replaceChildren(...yoursNext(told.next));
  lightYours(song);
  byId("yours").scrollTop = 0;
  comeIn(numbers);
  comeIn(next);
  markFiles();
}

function yoursNumbers(told) {
  if (!told.times) return [el("p", "yours-never", told.lately ? `You played this for the first time ${yoursDay(told.lately)}.` : "You have not played this before."), ...yoursUntil(told)];
  const facts = el("dl", "yours-facts"), fact = (much, what, more) => {
    const one = el("div");
    one.append(el("dt", "ma-label", what), el("dd", "", much));
    if (more) one.append(el("dd", "ma-data", more));
    facts.append(one);
  };
  fact(told.first, told.times === 1 ? "Played once" : "First played");
  if (told.times > 1) fact(grouped(told.times), told.bars.length ? "times since" : "times, all that day");
  if (told.week) fact(grouped(told.week.times), "most in one week", told.week.told);
  return [facts, ...(told.bars.length ? [yoursBars(told.bars)] : []), ...yoursUntil(told)];
}

// "today", "yesterday" or "on Mar 9, 2019", inside a sentence.
const yoursDay = (day) => (/^(Today|Yesterday)$/.test(day) ? day.toLowerCase() : `on ${day}`);

// With no connection the listens end where they were last fetched.
const yoursUntil = ({ until }) => (lineUp || !until || until === "Today" ? [] : [el("p", "small", `Counted up to ${yoursDay(until).replace("on ", "")}. There is no connection.`)]);

// A bar for each stretch of time. The line under them says from when until when they go, and of the one that is pointed
// at how much it is.
function yoursBars(bars) {
  const chart = el("figure", "yours-chart"), row = el("div", "yours-bars"), foot = el("figcaption", "ma-data"), most = bars.reduce((best, one) => (one.times > best.times ? one : best));
  const ends = () => foot.replaceChildren(el("span", "", bars[0].told), el("span", "", "Now"));
  row.setAttribute("role", "img");
  row.setAttribute("aria-label", `From ${bars[0].told} until now. Most: ${most.told}, ${manyOf(most.times, "time", "times")}`);
  row.append(...bars.map((one) => {
    const bar = el("i");
    bar.classList.toggle("is-none", !one.times);
    bar.style.setProperty("--much", (one.times / most.times).toFixed(4));
    bar.addEventListener("pointerenter", () => foot.replaceChildren(el("span", "", one.told), el("span", "", one.times ? manyOf(one.times, "time", "times") : "not once")));
    return bar;
  }));
  row.addEventListener("pointerleave", ends);
  ends();
  chart.append(row, foot);
  return chart;
}

// In the light of the cover. Another light comes up under the old one, which goes.
function lightYours(song) {
  const cover = song.cover || "", old = yours.light;
  if (old && yours.lit === cover) return;
  yours.lit = cover;
  byId("yours-past").style.removeProperty("--tint");
  yours.light = boxLight(byId("yours-past"), cover ? [cover] : []);
  if (!old) return;
  old.classList.remove("is-lit");
  setTimeout(() => old.remove(), 700);
}

// ---- What often comes right after it

function yoursNext(songs) {
  if (!songs.length) return [];
  const told = el("p", "small yours-did");
  told.setAttribute("role", "status");
  return [el("h3", "ma-label", "Often right after it"), ...songs.map((song) => yoursRow(song, (words, wrong) => {
    told.textContent = words;
    told.classList.toggle("is-wrong", wrong);
  })), told];
}

// One of them. Pressed, it plays now, and the queue goes on after it. Its two keys line it up.
function yoursRow(song, say) {
  const row = el("div", "yours-row"), title = el(song.id ? "button" : "span", "track-title", song.title || "No title"), under = el("span", "small");
  under.append(el("span", "yours-by", song.artist), el("span", "ma-data", manyOf(song.times, "time", "times")));
  row.append(song.album_id ? coverImage(song.album_id, 0, song.album_id) : el("span", "cover past-none"), title, under);
  if (!song.id) {
    row.classList.add("is-outside");
    row.title = "Not in your library";
    return row;
  }
  title.type = "button";
  row.dataset.song = song.id;
  row.addEventListener("click", async () => (await yoursAdd(song, true, say)) && change(tauri.core.invoke("queue_jump", { at: (queue.at ?? -1) + 1 })));
  for (const [sign, what, next, done] of [["playNext", "Next", true, "plays next"], ["playLast", "Add to queue", false, "is at the end of the queue"]]) {
    const key = press("mini", async (event) => {
      event.stopPropagation();
      if (await yoursAdd(song, next, say)) say(`${song.title || "It"} ${done}.`, false);
    });
    buttonIcon(key, sign, `${what} · ${song.title || "No title"}`);
    row.append(key);
  }
  return row;
}

// Puts one of them in the queue. When it can't be, it says why where the key was pressed.
async function yoursAdd(song, next, say) {
  try {
    if (!lineUp && !(await onDisk([song.id])).has(song.id)) {
      say("This song needs a connection.", false);
      return false;
    }
    const songs = await tauri.core.invoke("history_songs", { at: null, ids: [song.id] });
    if (!songs.length) {
      say("It is not in your library any more.", false);
      return false;
    }
    if (await addSongs(songs, next)) return true;
    say(byId("queue-said").textContent, true);
  } catch (why) {
    say(String(why), true);
  }
  return false;
}
