// You and this song: the day the song that plays was first heard, how often since, the week it was heard most, how much
// in each stretch of time from then until now, and what often comes right after it. At the right of the window, beside
// the lyrics and the credits (side.js).
//
// Every number is the Rust side's (engine/src/history/song.rs), out of the same listens as the History tab, and new ones
// come in the way they do there (history.js). It is all on this computer, so another song is asked for at once.
// Read after history.js and before library.js, whose functions it uses once something is on show.
"use strict";

// How often Atlas is asked for new listens while songs go by, how long the song before stays when the answer to the next
// one takes its time, and how long new rows can't be pressed: who presses twice, or presses just as the song changes,
// means the row that was there. All in ms.
const YOURS_LOOKS = 15 * 60 * 1000, YOURS_WAITS = 250, YOURS_STILL = 500;

// Which play it was last asked for, and which song is on show with what was said of it: the line in place of the numbers,
// the numbers, the songs after it, and the line under the numbers. `light` is the light of the cover `lit`. Nothing in
// the rows is pressed before `still`.
const yours = { asked: "", asking: false, waits: 0, song: "", line: "", numbers: "", next: "", until: "", light: null, lit: "", eases: null, still: 0 };

// Called whenever a song starts or the queue changes, and with `came` when this comes on show or the connection comes
// back. The same song that starts once more has another past.
async function drawYours(came = false) {
  if (!yoursOnShow()) return;
  // Pages that take the place of others have it open at once. The light it needs is read a little later (artist.js).
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => drawYours(true), { once: true });
    return;
  }
  const song = current(), play = song ? [song.id, queue.serials[queue.at], playing.play].join(" ") : "";
  if (play === yours.asked && !came) return;
  yours.asked = play;
  // What was there when somebody last looked is not what goes now.
  if (came && yours.song !== (song ? song.id : "")) emptyYours();
  clearTimeout(yours.waits);
  if (!song) {
    showYours(null, {}, "Play a song to see since when you know it, and how often you came back.");
    return;
  }
  yours.waits = setTimeout(waitForYours, YOURS_WAITS);
  const told = await askYours();
  // Whether it was played before today's listens came in is only known once this play has started, a moment from now.
  if (told && !told.times) setTimeout(askYours, 5000);
  if (yoursOnShow() && performance.now() - lookedAt > (came ? LOOK_EVERY : YOURS_LOOKS)) lookForListens();
}

// The answer takes its time. The song that plays by now is another one than the one on show, and not always the one that
// was asked for.
function waitForYours() {
  const song = current();
  if (song && yours.asking && yours.song !== song.id) showYours(song, {}, "Getting what you listened to.");
}

// Asks for the song that plays. One question at a time: whoever skips through ten songs asks for the last one.
async function askYours() {
  const song = current();
  if (!song || !yoursOnShow() || yours.asking) return;
  yours.asking = true;
  let told = {}, line = "", wrong = false;
  try {
    const names = [song.title, song.artist, song.album].map((name) => name || "");
    told = await tauri.core.invoke("song_past", { id: song.id, names, now: Math.floor(Date.now() / 1000), zone: clockAhead() });
    // With no listens at all, nothing is known of any song.
    if (!told.until) line = "There is nothing yet. Atlas gets what you listen to from ListenBrainz.";
  } catch (why) {
    line = String(why);
    wrong = lineUp;
    note(`you and this song: ${why}`);
  }
  yours.asking = false;
  const now = current();
  if (now && now.id !== song.id) return askYours();
  if (now) showYours(song, told, line, wrong);
  return told;
}

// ---- What it shows

// `line` stands there in place of the numbers: that it is looked for, or why there is nothing. Only what is not as it was
// is drawn again, however often it is asked for. A new listen of the song on show changes a number where it stands. For
// another song the old numbers go softly while the new ones come.
function showYours(song, told, line = "", wrong = false) {
  const id = song ? song.id : "", turns = yours.song !== id || yours.line !== line;
  const numbers = JSON.stringify([line, { ...told, mark: "", until: "", next: [] }]), next = JSON.stringify(told.next || []), until = line ? "" : yoursUntil(told);
  const box = byId("yours"), past = byId("yours-past"), high = past.offsetHeight, scrolled = box.scrollTop, held = box.contains(document.activeElement);
  byId("yours-song").textContent = byId("yours-song").title = song ? [song.title, song.artist].filter(Boolean).join(" · ") : "";
  if (turns && scrolled) box.scrollTo({ top: 0, behavior: isCalm() ? "auto" : "smooth" });
  if (numbers !== yours.numbers) {
    const was = [el("p", "body", byId("yours-said").textContent), ...byId("yours-numbers").childNodes, el("p", "small", yours.until)];
    said("yours-said", line, wrong);
    byId("yours-numbers").replaceChildren(...(line ? [] : yoursNumbers(told)));
    if (turns) {
      yoursGo(past, was);
      for (const one of ["yours-said", "yours-numbers"]) comeIn(byId(one));
    }
  }
  if (until !== yours.until) {
    byId("yours-until").textContent = until;
    comeIn(byId("yours-until"));
  }
  if (next !== yours.next) {
    const rows = byId("yours-rows"), was = [...rows.childNodes];
    rows.replaceChildren(...yoursNext(told.next || []));
    if (was.length) yours.still = performance.now() + YOURS_STILL;
    if (turns) {
      yoursGo(byId("yours-next"), was);
      comeIn(rows);
    }
    markFiles();
  }
  // What had the keyboard is gone. The next Tab goes on from here.
  if (held && !box.contains(document.activeElement)) byId("yours-box").focus({ preventScroll: true });
  yoursEase(past, high);
  // New numbers have no height for a moment, which would bring it back to its top.
  if (!turns && box.scrollTop !== scrolled) box.scrollTop = scrolled;
  lightYours(wrong || !song ? "" : song.cover || "");
  Object.assign(yours, { song: id, line, numbers, next, until });
}

function emptyYours() {
  for (const one of ["yours-said", "yours-numbers", "yours-until", "yours-rows"]) byId(one).replaceChildren();
  Object.assign(yours, { song: "", line: "", numbers: "", next: "", until: "" });
}

// What stood in a box goes, over what comes in its place.
function yoursGo(box, was) {
  if (isCalm() || !box.offsetHeight) return;
  const over = el("div", "yours-old");
  over.inert = true;
  over.style.setProperty("--tint", box.style.getPropertyValue("--tint") || "#f6f6f4");
  over.append(...was);
  box.append(over);
  over.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 200, fill: "forwards" }).finished.catch(() => {}).then(() => over.remove());
}

// A box that was so high gets its new height softly.
function yoursEase(box, high) {
  if (yours.eases) yours.eases.cancel();
  const now = box.offsetHeight;
  yours.eases = isCalm() || !yours.numbers || !high || high === now ? null : moveOnce(box, [{ height: `${high}px` }, { height: `${now}px` }], 400, "cubic-bezier(.3, 0, .1, 1)");
}

function yoursNumbers(told) {
  if (!told.times) return [el("p", "yours-never", told.lately ? `You played this for the first time ${yoursDay(told.lately)}.` : "You have not played this before.")];
  const facts = el("dl", "yours-facts"), fact = (much, what, more) => {
    const one = el("div");
    one.append(el("dt", "ma-label", what), el("dd", "", much));
    if (more) one.append(el("dd", "ma-data", more));
    facts.append(one);
    return one;
  };
  fact(told.first, told.times === 1 ? "Played once" : "First played");
  if (told.times > 1) fact(grouped(told.times), told.bars.length ? "times in all" : "times, all that day");
  // The bars that have this week in them are white, and so is its sign.
  if (told.week) fact(grouped(told.week.times), "most in one week", told.week.told).classList.add("is-best");
  return [facts, ...(told.bars.length ? [yoursBars(told.bars)] : [])];
}

// "today", "yesterday" or "on Mar 9, 2019", inside a sentence.
const yoursDay = (day) => (/^(Today|Yesterday)$/.test(day) ? day.toLowerCase() : `on ${day}`);

// With no connection the listens end where they were last fetched.
const yoursUntil = ({ until, times }) => (lineUp || !until || (until === "Today" && times) ? "" : `Counted up to ${yoursDay(until).replace("on ", "")}.`);

// A bar for each stretch of time. The line under them says from when until when they go, and of the one that is pointed
// at how much it is.
function yoursBars(bars) {
  const chart = el("figure", "yours-chart"), row = el("div", "yours-bars"), foot = el("figcaption", "ma-data"), most = bars.reduce((best, one) => (one.times > best.times ? one : best));
  const ends = () => foot.replaceChildren(el("span", "", bars[0].told), el("span", "", "Now"));
  row.setAttribute("role", "img");
  row.setAttribute("aria-label", `From ${bars[0].told} until now. Most: ${most.told}, ${manyOf(most.times, "time", "times")}`);
  chart.style.setProperty("--bars", bars.length);
  row.classList.toggle("has-best", bars.some((one) => one.best));
  row.append(...bars.map((one) => {
    const bar = el("i", one.best ? "is-best" : "");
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
function lightYours(cover) {
  const old = yours.light;
  if (old && yours.lit === cover) return;
  yours.lit = cover;
  byId("yours-past").style.removeProperty("--tint");
  yours.light = boxLight(byId("yours-past"), cover ? [cover] : []);
  if (!old) return;
  old.classList.remove("is-lit");
  setTimeout(() => old.remove(), 700);
}

// ---- What often comes right after it

const yoursNext = (songs) => (songs.length ? [el("h3", "ma-label", "Often right after it"), ...songs.map(yoursRow)] : []);

// One of them. Pressed, it plays now, and the queue goes on after it. Its two keys line it up. What came of a press
// stands in its second line for a moment, and stays when something is wrong.
function yoursRow(song) {
  const row = el("div", "yours-row"), title = el(song.id ? "button" : "span", "track-title"), name = el("span", "", song.title || "No title"), under = el("span", "small yours-under"), told = el("span", "small yours-did");
  // The key itself says whether the song is on this computer (`markFiles`), and its words the whole name.
  name.title = name.textContent;
  title.append(name);
  under.append(el("span", "yours-by", song.artist), el("span", "ma-data", manyOf(song.times, "time", "times")));
  told.setAttribute("role", "status");
  row.append(song.album_id ? coverImage(song.album_id, 0, song.album_id) : el("span", "cover past-none"), title, under, told);
  if (!song.id) {
    row.classList.add("is-outside");
    row.title = "Not in your library";
    return row;
  }
  let over = 0;
  const say = (words, wrong) => {
    clearTimeout(over);
    told.textContent = words;
    told.classList.toggle("is-wrong", wrong);
    row.classList.toggle("is-told", Boolean(words));
    comeIn(words ? told : under, 200);
    // In a low window the row may stand half under the edge.
    if (words) row.scrollIntoView({ block: "nearest" });
    if (words && !wrong) over = setTimeout(() => say("", false), 4000);
  };
  title.type = "button";
  row.dataset.song = song.id;
  row.addEventListener("click", async () => {
    if (performance.now() < yours.still) return;
    // Until it plays, a second press is the same one.
    yours.still = Infinity;
    playsAsked += 1;
    farBack();
    try {
      if (await yoursAdd(song, true, say) && !(await change(tauri.core.invoke("queue_jump", { at: (queue.at ?? -1) + 1 })))) say(byId("queue-said").textContent, true);
    } finally {
      yours.still = performance.now() + YOURS_STILL;
    }
  });
  isSong(row, song, { play: () => row.click(), past: true });
  for (const [sign, what, next, done] of [["playNext", "Next", true, "Plays next."], ["playLast", "Add to queue", false, "At the end of the queue."]]) {
    const key = press("mini", async (event) => {
      event.stopPropagation();
      if (performance.now() < yours.still) return;
      if (await yoursAdd(song, next, say)) say(done, false);
    });
    buttonIcon(key, sign, `${what} · ${song.title || "No title"}`);
    row.append(key);
  }
  return row;
}

// Puts one of them in the queue. When it can't be, its row says why.
async function yoursAdd(song, next, say) {
  try {
    if (!lineUp && !(await onDisk([song.id])).has(song.id)) {
      say("This song needs a connection.", false);
      return false;
    }
    const songs = await tauri.core.invoke("history_songs", { at: null, ids: [song.id] });
    if (!songs.length) {
      say("Not in your library any more.", false);
      return false;
    }
    if (await addSongs(songs, next)) return true;
    say(byId("queue-said").textContent, true);
  } catch (why) {
    say(String(why), true);
  }
  return false;
}
