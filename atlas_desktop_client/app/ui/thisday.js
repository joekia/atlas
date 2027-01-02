// On this day: what was played on today's date in other years. It is one of ATLAS's own playlists, with a cover (dial.js), a
// page of its own (at the end), and a card on Explore (explore.js). There it has a row for each year that has listens: the
// year, who it was mostly, how much, a few covers. Pressed, it plays that day in the order it was heard. A date with nothing
// has no card at all.
//
// Every number is the Rust side's (engine/src/history/this_day.rs), out of the same listens as the History tab. Those may
// take a minute to come the first time, so Explore never waits for this. The card is asked for beside the page and belongs
// to the place it was asked for: an answer that comes late finds its own page, or one that nobody sees any more.
// Read after history.js and before library.js, whose functions it uses once something is on show.
"use strict";

// How many years stand there at first; one more is as well shown as folded away. How long after a press another one of
// the same key is still the same press, and rows that just came are not pressed, how long the row says what came of it, after what time it says that it is at it,
// how long after the library opened it is asked for ahead, how long yesterday's may still stand there while today's is asked
// for, and how often it is looked whether it is another day by now. All in ms.
const THIS_DAY_AHEAD = 2000, THIS_DAY_OLD = 1000, THIS_DAY_YEARS = 3, THIS_DAY_STILL = 500, THIS_DAY_SAID = 4000, THIS_DAY_WAITS = 300, THIS_DAY_LOOKS = 5000;

// The question that is on its way: there is never more than one. The last answer. And how often somebody signed in.
let thisDayAsked = null, thisDayKnown = null, thisDayFor = 0;

function askThisDay() {
  if (!thisDayAsked) {
    const mine = (thisDayAsked = tauri.core.invoke("this_day", { now: Math.floor(Date.now() / 1000), zone: clockAhead() }));
    const over = (told) => {
      if (thisDayAsked !== mine) return;
      thisDayAsked = null;
      thisDayKnown = told || thisDayKnown;
    };
    mine.then(over, () => over());
  }
  return thisDayAsked;
}

// Called when the library opens. What is known or still on its way may be of somebody else, who signed out. A moment later
// it is asked for ahead, so that it is known when Explore is drawn.
function openThisDay() {
  thisDayAsked = thisDayKnown = null;
  thisDayFor += 1;
  [lookedAt, looking] = [-Infinity, Promise.resolve(false)];
  setTimeout(() => byId("top").hidden || askThisDay().catch((why) => note(`on this day: ${why}`)), THIS_DAY_AHEAD);
}

// The card of a place on Explore, which keeps it for as long as it is the same place. It is asked for again each time, and
// `place.thisDay.comes` is there when the answer is: with nothing, or with why there is none.
function thisDayCard(place) {
  if (!place.thisDay) {
    const card = el("section", "this-day"), inside = el("div", "this-day-in"), head = el("h2", "display-m this-day-name");
    head.append(press("open-name", () => go({ kind: "thisday" }), "On this day"));
    card.append(inside);
    const own = (place.thisDay = { card, inside, cover: null, head, more: press("ma-btn past-more", () => allThisDay(own)), years: [], rows: new Map(), drawn: "", all: false, comes: null, eases: null, still: 0, none: "" });
    card.setAttribute("aria-label", "On this day");
    card.hidden = true;
    // A second press where something else stood a moment ago was not meant for what stands there now.
    card.addEventListener("click", (event) => performance.now() < own.still && event.stopPropagation(), true);
    if (thisDayKnown && thisDayKnown.today === today()) drawThisDay(place, thisDayKnown);
  }
  // The card stays when the page is drawn anew. Covers that did not come are asked for again, as the others on it are.
  for (const cover of place.thisDay.card.querySelectorAll(".this-day-covers .is-missing")) cover.replaceWith(thisDayCover(cover.dataset.cover));
  dialAgain(place.thisDay.card);
  place.thisDay.comes = fillThisDay(place);
  return place.thisDay.card;
}

async function fillThisDay(place) {
  const own = place.thisDay;
  // Yesterday's makes room for today's in one go, but does not wait long for it.
  const old = setTimeout(() => {
    if (own.today === today()) return;
    own.hadKeys = thisDayAt(own);
    own.card.classList.add("is-old");
  }, THIS_DAY_OLD);
  try {
    let told = await askThisDay();
    // It may have been on its way since before midnight.
    if (told.today !== today()) told = await askThisDay();
    own.behind = told.behind;
    drawThisDay(place, told.today === today() ? told : { years: [] });
    // What is kept may be older than what Atlas knows, as on History.
    lookForListens();
    return "";
  } catch (why) {
    note(`on this day: ${why}`);
    // What stands there was right before, but only on its own day.
    if (own.today !== today()) drawThisDay(place, { years: [] });
    return String(why);
  } finally {
    clearTimeout(old);
  }
}

// New listens came in (history.js). An answer from before they did is none any more. An Explore that is drawn and out of
// sight, behind Back or behind its tab (`drawn` in library.js), is put right as well.
function thisDayAgain() {
  thisDayAsked = null;
  for (const place of new Set([here, ...drawn().map((was) => was.place)])) if (place && place.thisDay) place.thisDay.comes = fillThisDay(place);
  stales("thisday");
  if (here?.kind === "thisday" && shown) refresh(true);
}

// Explore is put back as it was left (`stood` in library.js). A card that came late stands at its end, and goes to its own
// place under the mix now, while nobody sees the page.
function thisDayUp(was) {
  const { place } = was;
  if (!place.thisDayLast || place.thisDay.card.hidden) return;
  place.thisDayLast = false;
  const others = was.nodes.filter((one) => one !== place.thisDay.card);
  was.nodes = [...others.slice(0, 2), place.thisDay.card, ...others.slice(2)];
}

// Whether the keyboard is in the card, and in which of its rows.
function thisDayAt(own) {
  const on = document.activeElement;
  return { held: own.card.contains(on), nth: [...own.rows.values()].findIndex(({ row }) => row.contains(on)) };
}

// Only when it says something else than before is it drawn, and only what is not as it was. Another day comes in while the
// one before goes, and the card gets its new height softly.
function drawThisDay(place, { today: its, years, dots }) {
  const own = place.thisDay, { card } = own, what = JSON.stringify([its, years]), wasOld = card.classList.contains("is-old");
  card.classList.remove("is-old");
  if (own.drawn === what) return;
  if (own.eases) own.eases.cancel();
  const turns = own.today !== its, was = [...own.rows.values()].map(({ row }) => row), high = card.offsetHeight, top = was.length ? was[0].offsetTop : 0;
  // Out of sight, the card has lost the keyboard already.
  const { held, nth } = (wasOld && document.activeElement === document.body && own.hadKeys) || thisDayAt(own);
  if (turns) own.all = false;
  if (years.length) own.cover = dialKey("thisday", dots, "On this day", its);
  Object.assign(own, { drawn: what, today: its, years });
  if (years.length) card.hidden = false;
  const came = layThisDay(own), rows = [...own.rows.values()].map(({ row }) => row);
  if (years.length && own.none) {
    if (byId("library-said").textContent === own.none) said("library-said", "", false);
    own.none = "";
  }
  // What had the keyboard is gone. The next Tab goes on from here.
  if (held && !card.contains(document.activeElement)) focusOn(rows[Math.min(Math.max(nth, 0), rows.length - 1)] || view);
  if (!card.isConnected || !high) {
    card.hidden = !years.length;
    if (card.isConnected && came.length) comeIn(card);
  } else {
    came.forEach((row) => comeIn(row));
    if (turns && !wasOld) thisDayGoes(own, was, top);
    easeThisDay(own, high);
  }
  if (card.isConnected && (turns || rows.length !== was.length)) own.still = performance.now() + THIS_DAY_STILL;
}

// Puts the rows into the card, as many as are to be there, and hands back those of days that were not there before. A row
// that says what it said is the same one, and is not touched.
function layThisDay(own) {
  const { inside, years, rows: had } = own, first = own.all || years.length <= THIS_DAY_YEARS + 1 ? years.length : THIS_DAY_YEARS;
  own.rows = new Map(years.slice(0, first).map((one) => {
    const what = JSON.stringify(one), was = had.get(one.day);
    return [one.day, was && was.what === what ? was : { what, row: thisDayRow(one) }];
  }));
  const parts = years.length ? [own.cover, own.head, ...[...own.rows.values()].map(({ row }) => row)] : [];
  own.more.textContent = `More · ${years.length - first}`;
  if (first < years.length) parts.push(own.more);
  for (const one of [...inside.childNodes]) if (!parts.includes(one)) one.remove();
  parts.forEach((one, at) => inside.childNodes[at] !== one && inside.insertBefore(one, inside.childNodes[at] || null));
  return [...own.rows].filter(([day]) => !had.has(day)).map(([, { row }]) => row);
}

// More was pressed. The keyboard goes to the first row that came, and not to a key in it: pressed twice, More would lead
// away.
function allThisDay(own) {
  own.all = true;
  own.still = performance.now() + THIS_DAY_STILL;
  const came = layThisDay(own);
  came.forEach((row) => comeIn(row));
  focusOn(came[0]);
}

// The rows of the day before go, over those that come in their place. The cover and the heading go with them when none come.
function thisDayGoes(own, was, top) {
  const { card } = own;
  if (isCalm() || !was.length) return;
  const over = el("div", "this-day-gone this-day-in");
  over.inert = true;
  over.style.setProperty("--top", `${card.contains(own.head) ? top : 0}px`);
  over.append(...(card.contains(own.head) ? was : [own.cover, own.head, ...was]));
  card.prepend(over);
  over.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 200, fill: "forwards" }).finished.catch(() => {}).then(() => over.remove());
}

// A card that was so high gets its new height softly. With nothing in it any more it is gone after that.
function easeThisDay(own, high) {
  const { card, years } = own, now = years.length ? card.offsetHeight : 0;
  if (now === high) return;
  const gone = () => (card.hidden = !years.length);
  if (isCalm()) return gone();
  const to = now ? { height: `${now}px` } : { height: 0, marginTop: `-${getComputedStyle(view).rowGap}` };
  card.classList.add("is-easing");
  const eases = (own.eases = moveOnce(card, [{ height: `${high}px` }, to], 400, "cubic-bezier(.3, 0, .1, 1)"));
  eases.finished.then(gone, () => {}).then(() => own.eases === eases && card.classList.remove("is-easing"));
}

// ---- A year

// "Nirvana", "Mostly Nirvana", or "Nirvana, Deftones, Tricky and 12 more". Where there is no room for all the names, it still says that there were more.
function thisDayWho({ who, mostly, others }) {
  const line = el("p", "this-day-who");
  line.append(el("span", "", mostly ? `Mostly ${who[0]}` : who.join(", ")));
  if (!mostly && others) line.append(el("span", "", ` and ${others} more`));
  line.title = line.textContent;
  return line;
}

// It knows its id, so that it can be asked for again.
function thisDayCover(id) {
  const cover = coverImage(id, 0, id);
  cover.dataset.cover = id;
  return cover;
}

function thisDayRow(one) {
  const row = el("div", "this-day-row"), words = el("div", "this-day-words"), covers = el("div", "this-day-covers"), keys = el("div", "this-day-keys");
  const told = el("p", "ma-data this-day-did");
  // What can't be played is only spoken of where there is some of it.
  const much = el("p", "ma-data this-day-much");
  much.append(el("span", "", manyOf(one.listens, "listen", "listens")));
  if (one.here < one.listens) much.append(" ", el("span", "", `${one.here ? grouped(one.here) : "none"} in your library`));
  told.setAttribute("role", "status");
  words.append(thisDayWho(one), much, told);
  const year = press("this-day-year", (event) => {
    event.stopPropagation();
    go({ kind: "history", words: one.date });
  }, one.year);
  year.title = `Open ${one.name} in History`;
  year.setAttribute("aria-label", year.title);
  covers.append(...one.covers.map(thisDayCover));
  row.append(year, words, covers, keys);
  row.setAttribute("role", "group");
  row.setAttribute("aria-label", one.name);
  if (!one.here) return row;

  let over = 0, still = 0, last = "", turn = 0;
  const say = (what, wrong = false) => {
    clearTimeout(over);
    if (told.textContent === what) return;
    told.textContent = what;
    told.title = what;
    told.classList.toggle("is-wrong", wrong);
    much.classList.toggle("is-away", Boolean(what));
    comeIn(what ? told : much, 200);
  };
  // Gets the songs and does something with them. The same key once more meanwhile is the same press. Another key is another
  // wish: then only that one counts. For somebody who signed in meanwhile nothing is done.
  const withSongs = async (sign, does, done) => {
    if (sign === last && performance.now() < still) return;
    const mine = (turn += 1), whose = thisDayFor;
    [last, still] = [sign, Infinity];
    clearTimeout(over);
    over = setTimeout(() => say("Getting the songs."), THIS_DAY_WAITS);
    const { said: what, wrong } = await thisDaySongs(one, (songs) => (mine === turn && whose === thisDayFor ? does(songs) : null), done);
    if (mine !== turn) return;
    say(what, wrong);
    if (what && !wrong) over = setTimeout(() => say(""), THIS_DAY_SAID);
    still = performance.now() + THIS_DAY_STILL;
  };
  const play = () => {
    if (last === "play" && performance.now() < still) return;
    // Whatever was asked to play last plays, whichever is there first.
    const mine = (playsAsked += 1);
    withSongs("play", (songs) => (mine === playsAsked ? playSongs(songs, 0, { kind: "history", id: one.date, name: one.name, cover: songs[0].cover }) : null), "");
  };
  const add = (sign, next, done) => withSongs(sign, (songs) => addSongs(songs, next), done);
  row.classList.add("is-here");
  row.addEventListener("click", play);
  // Beside a key is not in the row: who misses Play Next does not want the day in place of the queue.
  keys.addEventListener("click", (event) => event.stopPropagation());
  for (const [sign, name, act] of [["play", "Play", play], ["playNext", "Play Next", () => add("playNext", true, "Plays next.")], ["playLast", "Play Last", () => add("playLast", false, "At the end of the queue.")]]) {
    const key = press(sign === "play" ? "ma-icon" : "mini", act);
    buttonIcon(key, sign, `${name} · ${one.name}`);
    keys.append(key);
  }
  return row;
}

// Does something with the songs of a day, and says what came of it: `done`, or how many of them it was, or why it was none.
async function thisDaySongs(one, does, done) {
  try {
    let songs = await tauri.core.invoke("this_day_songs", { day: one.day, zone: clockAhead() });
    if (!lineUp) {
      const saved = await onDisk(songs.map((song) => song.id));
      songs = songs.filter((song) => saved.has(song.id));
    }
    if (!songs.length) return { said: lineUp ? "Not in your library any more." : "These songs need a connection.", wrong: false };
    const went = await does(songs);
    if (went === false) return { said: byId("queue-said").textContent, wrong: true };
    const some = went && songs.length < one.here;
    return { said: some ? `${grouped(songs.length)} of ${grouped(one.here)} songs ${lineUp ? "were found" : "are on this computer"}.` : went ? done : "", wrong: false };
  } catch (why) {
    return { said: lineUp ? String(why) : "These songs need a connection.", wrong: lineUp };
  }
}

// ---- Its own page

const thisDayFacts = (years) => [plural(years.reduce((sum, one) => sum + one.songs, 0), "song", "songs"), plural(years.length, "year", "years")];
const fromThisDay = (songs) => ({ kind: "thisday", name: "On this day", cover: songs[0].cover });

// The names beside a song's title.
const thisDayNames = (song) => [song.artist, song.album].filter(Boolean).join(" · ");

// Its songs year by year, the newest first, each year's in the order they were heard and each of them once. The page is there
// at once, with the years. The songs come from their albums, and take their places as they do. The ones that are not in the library
// stand among them in grey, with History's bookmark (Joey, Jan 2, 2027). They have no number, and nothing that plays or counts
// songs knows of them: `part.songs` has the others only.
async function thisDayPlace(place, have) {
  const on = today();
  let told = await askThisDay();
  if (told.today !== on) told = await askThisDay();
  place.askedOn = on;
  const mark = JSON.stringify([told.today, told.years]);
  if (have && have[0] === mark) return null;
  const { years } = told, about = el("div", "about"), head = el("div", "album-head"), nodes = [head];
  const parts = years.map((one) => ({ one, rows: el("div", "tracks"), songs: [], drawn: 0, asks: null })), many = years.reduce((sum, one) => sum + one.songs, 0);
  let wrong = "";
  // Gets a year's songs. When not all of them could be had they are asked for again at the next press, and until then the year
  // has what came, or says why nothing did.
  const songsOf = (part) => (part.asks ||= (async () => {
    const { one, rows } = part;
    try {
      const its = one.here || one.missing ? await tauri.core.invoke("this_day_songs", { day: one.day, zone: clockAhead(), once: true, missing: true }) : [];
      if (its.length !== part.drawn || !its.length) {
        part.drawn = its.length;
        part.songs = its.filter((song) => song.id);
        rows.replaceChildren(...its.map((song) => (song.id
          ? numberedSong(song, part.songs.indexOf(song) + 1, thisDayNames(song), () => withAll((all) => {
            const before = parts.slice(0, parts.indexOf(part)).reduce((sum, other) => sum + other.songs.length, 0);
            return playSongs(all, before + part.songs.findIndex((other) => other.id === song.id), fromThisDay(all));
          }))
          : missingSong({ title: song.title, of: thisDayNames(song) }, "", song.artist && song.title ? pastWish(song) : null))));
        markPlaying();
      }
    } catch (why) {
      wrong = String(why);
      if (!part.drawn) rows.replaceChildren(el("p", "small", wrong));
    }
    rows.style.removeProperty("--songs");
    if (part.songs.length < one.songs) part.asks = null;
  })());
  // A part of them is not passed off as all.
  const withAll = async (does) => {
    wrong = "";
    said("library-said", "", false);
    await Promise.all(parts.map(songsOf));
    const all = parts.flatMap((part) => part.songs);
    if (!all.length) return said("library-said", wrong || "None of it is in your library any more.", Boolean(wrong));
    const went = await does(all);
    if (went && lineUp && all.length < many) said("library-said", `${grouped(all.length)} of ${grouped(many)} songs were found.`, false);
  };
  const day = new Date(`${told.today}T12:00:00`).toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" });
  about.append(el("p", "ma-label", day), el("h2", "display-m", "On this day"));
  if (years.length) {
    about.append(el("p", "ma-data", thisDayFacts(years).join("  //  ")), signKeys([
      ["play", "Play · On this day", () => withAll((all) => playSongs(all, 0, fromThisDay(all)))], ["playNext", "Play Next", () => withAll((all) => addToQueue(all, true))], ["playLast", "Play Last", () => withAll((all) => addToQueue(all, false))],
      ["listAdd", "Keep as playlist", () => withAll(addToPlaylist), "online apart"],
    ], { name: "On this day", given: (plays) => withAll((all) => plays(all, fromThisDay(all))) }));
  }
  head.append(dialCover("thisday", told.dots, "On this day", told.today), about);
  for (const part of parts) {
    const { one, rows } = part, year = el("section", "this-day-year-part");
    year.append(thisDayRow(one));
    if (one.here || one.missing) year.append(rows);
    rows.style.setProperty("--songs", one.songs + (absentShown ? one.missing : 0));
    songsOf(part);
    nodes.push(year);
  }
  lookForListens();
  return { title: "On this day", nodes, empty: years.length ? "" : "Nothing was played on this date in other years.", marks: [mark] };
}

// ---- Another day

// The mix and this are a day's. Where Explore is on show as the day turns, it asks again. Where it is out of sight,
// what was yesterday's goes, and it asks again once it is on show. (The one on show may be among those that were left.)
function lookWhatDayItIs() {
  const isOld = (place) => place && place.askedOn && place.askedOn !== today();
  for (const { place } of drawn()) {
    if (place === here || !isOld(place)) continue;
    place.stale = true;
    place.thisDay?.card.classList.add("is-old");
  }
  if (isOld(here) && shown && !pressed) refresh(true);
}
setInterval(lookWhatDayItIs, THIS_DAY_LOOKS);
document.addEventListener("visibilitychange", () => document.hidden || lookWhatDayItIs());

// ---- Show me, on the screen after the update

async function showThisDay() {
  await go({ kind: "explore" });
  const place = here;
  if (!place || !place.thisDay || !shown) return;
  const own = place.thisDay, { card } = own, date = new Date().toLocaleDateString("en-US", { month: "long", day: "numeric" });
  // Whoever wants to be shown it waits for it, so it may push the albums down: it comes where the release says it is.
  if (card.hidden && place.thisDayLast) {
    place.thisDayLast = false;
    // Where it stands when it is there in time: after Talk a vibe.
    view.querySelector(".vibe-band").after(card);
  }
  const waits = setTimeout(() => here === place && said("library-said", "Getting what you listened to.", false), 1000);
  let why = await own.comes, all = true;
  // The list ends too early to say that there was nothing. Atlas is being asked for the rest.
  if (!why && !own.years.length && own.behind) {
    all = await lookForListens();
    why = await own.comes;
  }
  clearTimeout(waits);
  if (here !== place) return;
  own.none = why || own.years.length ? "" : all || !own.behind
    ? `You played nothing on ${date} in other years. On a day that has something, it stands here.`
    : `Not all you listened to is here yet. Once it is, what you played on ${date} in other years stands here.`;
  said("library-said", why || own.none, Boolean(why));
  card.scrollIntoView({ block: "nearest", behavior: isCalm() ? "auto" : "smooth" });
}
