// On this day: what was played on today's date in other years, on Explore (explore.js). A row for each year that has
// listens: the year, who it was mostly, how much, a few covers. Pressed, it plays that day in the order it was heard. A
// date with nothing has no card at all.
//
// Every number is the Rust side's (engine/src/history/this_day.rs), out of the same listens as the History tab. Those may
// take a minute to come the first time, so Explore never waits for this. The card is asked for beside the page and belongs
// to the place it was asked for: an answer that comes late finds its own page, or one that nobody sees any more.
// Read after history.js and before library.js, whose functions it uses once something is on show.
"use strict";

// How many years stand there at first; one more is as well shown as folded away. How long after a press another one on
// the same row is still the same press, how long the row says what came of it, after what time it says that it is at it,
// how long after the library opened it is asked for ahead, how long yesterday's may still stand there while today's is asked
// for, and how often it is looked whether it is another day by now. All in ms.
const THIS_DAY_AHEAD = 2000, THIS_DAY_OLD = 1000, THIS_DAY_YEARS = 3, THIS_DAY_STILL = 500, THIS_DAY_SAID = 4000, THIS_DAY_WAITS = 300, THIS_DAY_LOOKS = 5000;

// The question that is on its way: there is never more than one. The last answer. And how often a day was pressed to be
// played.
let thisDayAsked = null, thisDayKnown = null, thisDayPlays = 0;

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
  setTimeout(() => byId("top").hidden || askThisDay().catch((why) => note(`on this day: ${why}`)), THIS_DAY_AHEAD);
}

// The card of a place on Explore, which keeps it for as long as it is the same place. It is asked for again each time, and
// `place.thisDay.comes` is there when the answer is: with nothing, or with why there is none.
function thisDayCard(place) {
  if (!place.thisDay) {
    const card = el("section", "this-day");
    card.setAttribute("aria-label", "On this day");
    card.hidden = true;
    place.thisDay = { card, drawn: "", all: false, comes: null };
    if (thisDayKnown && thisDayKnown.today === today()) drawThisDay(place, thisDayKnown);
  }
  place.thisDay.comes = fillThisDay(place);
  return place.thisDay.card;
}

async function fillThisDay(place) {
  const own = place.thisDay;
  // Yesterday's makes room for today's in one go, but does not wait long for it.
  const old = setTimeout(() => own.today !== today() && (own.card.hidden = true), THIS_DAY_OLD);
  try {
    let told = await askThisDay();
    // It may have been on its way since before midnight.
    if (told.today !== today()) told = await askThisDay();
    drawThisDay(place, told.today === today() ? told : { years: [] });
    if (told.behind) lookForListens();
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

// New listens came in (history.js).
function thisDayAgain() {
  if (here && here.thisDay && shown) here.thisDay.comes = fillThisDay(here);
}

// Only when it says something else than before is it drawn.
function drawThisDay(place, { today: its, years }) {
  const own = place.thisDay, what = JSON.stringify([its, years]);
  if (own.drawn === what) return;
  if (own.today !== its) own.all = false;
  Object.assign(own, { drawn: what, today: its });
  own.card.hidden = !years.length;
  const first = own.all || years.length <= THIS_DAY_YEARS + 1 ? years.length : THIS_DAY_YEARS;
  const parts = [el("h3", "ma-label", "On this day"), ...years.slice(0, first).map(thisDayRow)];
  if (first < years.length) {
    const more = press("ma-btn past-more", () => {
      const rest = years.slice(first).map(thisDayRow);
      own.all = true;
      more.replaceWith(...rest);
      rest.forEach((row) => comeIn(row));
      rest[0].querySelector("button").focus({ preventScroll: true });
    });
    more.textContent = `More · ${years.length - first}`;
    parts.push(more);
  }
  own.card.replaceChildren(...parts);
  if (own.card.isConnected) comeIn(own.card);
}

// ---- A year

// "Nirvana", "Mostly Nirvana", or "Nirvana, Deftones, Tricky and 12 more".
const thisDayWho = ({ who, mostly, others }) => (mostly ? `Mostly ${who[0]}` : `${who.join(", ")}${others ? ` and ${others} more` : ""}`);

function thisDayRow(one) {
  const row = el("div", "this-day-row"), words = el("div", "this-day-words"), covers = el("div", "this-day-covers"), keys = el("div", "this-day-keys");
  const who = el("p", "this-day-who", thisDayWho(one)), told = el("p", "ma-data this-day-did");
  who.title = who.textContent;
  // What can't be played is only spoken of where there is some of it.
  const much = el("p", "ma-data this-day-much");
  much.append(el("span", "", manyOf(one.listens, "listen", "listens")));
  if (one.here < one.listens) much.append(" ", el("span", "", `${one.here ? grouped(one.here) : "none"} in your library`));
  told.setAttribute("role", "status");
  words.append(who, much, told);
  const year = press("this-day-year", (event) => {
    event.stopPropagation();
    go({ kind: "history", words: one.date });
  });
  year.textContent = one.year;
  year.title = `Open ${one.name} in History`;
  year.setAttribute("aria-label", year.title);
  covers.append(...one.covers.map((id) => coverImage(id, 0, id)));
  row.append(year, words, covers, keys);
  row.setAttribute("role", "group");
  row.setAttribute("aria-label", one.name);
  if (!one.here) return row;

  let over = 0, still = 0;
  const say = (what, wrong = false) => {
    clearTimeout(over);
    if (told.textContent === what) return;
    told.textContent = what;
    told.title = what;
    told.classList.toggle("is-wrong", wrong);
    much.classList.toggle("is-away", Boolean(what));
    comeIn(what ? told : much, 200);
  };
  // Gets the songs and does something with them. A second press meanwhile is the same one.
  const withSongs = async (does, done) => {
    if (performance.now() < still) return;
    still = Infinity;
    clearTimeout(over);
    over = setTimeout(() => say("Getting the songs."), THIS_DAY_WAITS);
    const { said: what, wrong } = await thisDaySongs(one, does, done);
    say(what, wrong);
    if (what && !wrong) over = setTimeout(() => say(""), THIS_DAY_SAID);
    still = performance.now() + THIS_DAY_STILL;
  };
  const play = () => {
    // Of two days that are pressed one after the other, the last one plays, whichever is there first.
    const mine = (thisDayPlays += 1);
    return withSongs((songs) => (mine === thisDayPlays ? playSongs(songs, 0, { kind: "history", id: one.date, name: one.name, cover: songs[0].cover }) : null), "");
  };
  row.classList.add("is-here");
  row.addEventListener("click", play);
  for (const [sign, name, act] of [["play", "Play", play], ["playNext", "Play Next", () => withSongs((songs) => addSongs(songs, true), "Plays next.")], ["playLast", "Play Last", () => withSongs((songs) => addSongs(songs, false), "At the end of the queue.")]]) {
    const key = press(sign === "play" ? "ma-icon" : "mini", (event) => {
      event.stopPropagation();
      act();
    });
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

// ---- Another day

// The mix and this are a day's. Where Explore is on show as the day turns, it asks again. Where Back leads to it, what was
// yesterday's goes, and it asks again once it is on show.
function lookWhatDayItIs() {
  const isOld = (place) => place && place.askedOn && place.askedOn !== today();
  for (const { place } of trail) {
    if (!isOld(place)) continue;
    place.stale = true;
    place.thisDay.card.hidden = true;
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
  const waits = setTimeout(() => here === place && said("library-said", "Getting what you listened to.", false), 1000);
  const why = await place.thisDay.comes;
  clearTimeout(waits);
  if (here !== place) return;
  const { card } = place.thisDay, date = new Date().toLocaleDateString("en-US", { month: "long", day: "numeric" });
  said("library-said", why || (card.hidden ? `You played nothing on ${date} in other years. On a day that has something, it stands here.` : ""), Boolean(why));
  card.scrollIntoView({ block: "nearest", behavior: isCalm() ? "auto" : "smooth" });
}
