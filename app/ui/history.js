// The History tab: everything that was listened to, day by day in the sessions it was heard in, and what was played most,
// for any stretch of time.
//
// One field says what is on show: names, dates and times in any order ("radiohead last summer at night"). Every key on the
// page and every day of the calendar writes into it. What it means and every count are the Rust side's
// (engine/src/history.rs, engine/src/when.rs), which has all of it on this computer, so an answer is there at once.
// Read after artists.js and before library.js, whose functions it uses once something is on show.
"use strict";

// How many of each are there at first. More shows the rest.
const PAST_ARTISTS = 12, PAST_ALBUMS = 12, PAST_SONGS = 20, PAST_NEW = 8, PAST_ROWS = 8;
// How long after a letter it is asked, how often Atlas is asked for new listens, and when again while it is at it, in ms.
const PAST_TYPING = 140, LOOK_EVERY = 60 * 1000, LOOK_AGAIN = 8000;
const PAST_VIEWS = [["most", "Most played"], ["days", "Day by day"]];
const MONTHS_SHORT = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const WEEK = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

const grouped = (count) => Number(count).toLocaleString("en");
const manyOf = (count, one, many) => `${grouped(count)} ${count === 1 ? one : many}`;

// From when on this computer's clock is how many minutes ahead of UTC, since before there was any scrobbling. Worked out once a
// day, and again when the computer is in another zone.
const pastZone = { when: "", from: null };
function clockAhead() {
  const when = `${new Date().toDateString()} ${Intl.DateTimeFormat().resolvedOptions().timeZone}`;
  if (pastZone.when === when) return pastZone.from;
  const ahead = (time) => -new Date(time).getTimezoneOffset(), day = 86400000;
  const start = Date.UTC(2002, 0, 1), end = Date.now() + 400 * day, from = [[Math.floor(start / 1000), ahead(start)]];
  for (let time = start; time < end; time += day) {
    if (ahead(time) === ahead(time + day)) continue;
    let [before, after] = [time, time + day];
    while (after - before > 1000) {
      const middle = Math.floor((before + after) / 2000) * 1000;
      if (ahead(middle) === ahead(time)) before = middle;
      else after = middle;
    }
    from.push([Math.floor(after / 1000), ahead(after)]);
  }
  Object.assign(pastZone, { when, from });
  return from;
}

const pastAsk = (place) => ({ typed: place.words, now: Math.floor(Date.now() / 1000), zone: clockAhead() });

// ---- What is typed

// The words without what is of this kind in them, and with this instead: "date", "weekday" or "time".
function wordsWith(words, read, kind, stretch) {
  let rest = "", at = 0;
  for (const one of read.filter((some) => some.kind === kind)) {
    rest += words.slice(at, one.lead);
    at = one.to;
  }
  return `${rest}${words.slice(at)} ${stretch}`.replace(/\s+/g, " ").trim();
}

// What is on show, in words: "Radiohead, last summer, at night", and the days of it for the line under it.
function pastName(words, answer) {
  let rest = "", at = 0;
  for (const one of answer.read) {
    rest += words.slice(at, one.lead);
    at = one.to;
  }
  rest = `${rest}${words.slice(at)}`.replaceAll("\"", " ").replace(/\s+/g, " ").trim();
  const [names, days] = [0, 1].map((part) => answer.read.map((one) => one.label.split(" · ")[part]).filter(Boolean));
  if (!answer.read.some((one) => one.kind === "date") && answer.since) days.push(`Since ${answer.since}`);
  return { name: [rest, ...names].filter(Boolean).join(", ") || "All time", days: days.join("  //  ") };
}

const dayTyped = (year, at) => {
  const day = new Date(year, 0, 1 + at);
  return `${MONTHS_SHORT[day.getMonth()].toLowerCase()} ${day.getDate()} ${year}`;
};

// ---- The numbers and the year

function pastNumbers(answer) {
  const row = el("dl", "past-numbers");
  const long = answer.seconds < 36000 ? longClock(answer.seconds) : `${grouped(Math.round(answer.seconds / 3600))} h`;
  for (const [much, what] of [
    [grouped(answer.listens), answer.listens === 1 ? "listen" : "listens"], [long, "of music"],
    [grouped(answer.days), answer.days === 1 ? "day" : "days"], [grouped(answer.artists), answer.artists === 1 ? "artist" : "artists"],
    [grouped(answer.songs), answer.songs === 1 ? "song" : "songs"],
  ]) {
    const one = el("div");
    one.append(el("dt", "ma-label", what), el("dd", "", much));
    row.append(one);
  }
  if (answer.before !== null) row.firstChild.append(el("dd", "ma-data", `${grouped(answer.before)} in the same time before`));
  return row;
}

// A square for every day of a year, a column for each week. A day pressed is what is asked for, and several are when they
// are drawn over. The arrows go to other years and leave what is asked for as it is.
function pastYear(calendar, write, turnTo) {
  const { year, years, first, days, shades } = calendar, box = el("div", "past-year"), head = el("div", "past-year-head"), grid = el("div", "past-days");
  const about = `${manyOf(calendar.listens, "listen", "listens")} on ${manyOf(calendar.on, "day", "days")}`, told = el("p", "ma-data past-told", about);
  const turn = (by, words) => {
    const key = press("ma-icon", () => turnTo(year + by));
    buttonIcon(key, by < 0 ? "back" : "forth", `${words} · ${year + by}`);
    key.disabled = by < 0 ? year <= years[0] : year >= years[1];
    return key;
  };
  const name = press("past-year-name", () => write(String(year)), year);
  name.title = `All of ${year}`;
  const scale = el("p", "past-scale");
  scale.append(el("span", "small", "Less"), ...[0, 1, 2, 3, 4].map((shade) => {
    const one = el("i");
    one.dataset.shade = shade;
    return one;
  }), el("span", "small", "More"));
  head.append(turn(-1, "The year before"), name, turn(1, "The year after"), told, scale);

  const spot = (at) => [Math.floor((at + first) / 7) + 1, ((at + first) % 7) + 2];
  for (let month = 0; month < 12; month += 1) {
    const at = Math.round((Date.UTC(year, month, 1) - Date.UTC(year, 0, 1)) / 86400000), key = press("past-month", () => write(`${MONTHS_SHORT[month].toLowerCase()} ${year}`), MONTHS_SHORT[month]);
    // Under it the first week that is all this month's.
    key.style.gridArea = `1 / ${spot(at + 6)[0]} / auto / span 4`;
    key.tabIndex = -1;
    if (calendar.today !== null && at > calendar.today) key.disabled = true;
    grid.append(key);
  }
  const squares = days.map((many, at) => {
    const square = el("button", "past-square"), [column, row] = spot(at);
    square.type = "button";
    // The days are reached by typing one too, so the keyboard need not go through all of them.
    square.tabIndex = -1;
    square.dataset.shade = many ? 1 + shades.filter((shade) => many > shade).length : 0;
    square.style.gridArea = `${row} / ${column}`;
    square.classList.toggle("is-apart", at < calendar.from || at >= calendar.to);
    square.classList.toggle("is-today", at === calendar.today);
    square.disabled = calendar.today !== null ? at > calendar.today : false;
    square.setAttribute("aria-label", `${dayTyped(year, at)}: ${manyOf(many, "listen", "listens")}`);
    return square;
  });
  grid.append(...squares);

  const at = (event) => squares.indexOf(event.target.closest && event.target.closest(".past-square:enabled"));
  const tell = (from, to) => {
    const many = days.slice(from, to + 1).reduce((all, one) => all + one, 0), day = new Date(year, 0, 1 + from), last = new Date(year, 0, 1 + to);
    const said = (one) => `${MONTHS_SHORT[one.getMonth()]} ${one.getDate()}`;
    told.textContent = `${from === to ? `${WEEK[day.getDay()]}, ${said(day)}` : `${said(day)} – ${said(last)}`}  //  ${many ? manyOf(many, "listen", "listens") : "nothing"}`;
  };
  // Where a line of days that is being drawn began, and where it is now.
  let began = -1, now = -1;
  const ends = ["pointerup", "pointercancel"];
  const range = () => [Math.min(began, now), Math.max(began, now)];
  const draw = () => squares.forEach((square, one) => square.classList.toggle("is-drawn", began >= 0 && one >= range()[0] && one <= range()[1]));
  grid.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || at(event) < 0) return;
    began = now = at(event);
    // Otherwise the square that is pressed keeps the pointer on a touch screen.
    if (event.target.hasPointerCapture(event.pointerId)) event.target.releasePointerCapture(event.pointerId);
    // It may end outside of the calendar. Only until then, so that a calendar that is left behind is let go.
    for (const kind of ends) window.addEventListener(kind, done);
    draw();
  });
  grid.addEventListener("pointerover", (event) => {
    const over = at(event);
    if (over < 0) return;
    if (began < 0) return tell(over, over);
    now = over;
    draw();
    tell(...range());
  });
  grid.addEventListener("pointerleave", () => began < 0 && (told.textContent = about));
  const done = (event) => {
    for (const kind of ends) window.removeEventListener(kind, done);
    const [from, to] = range();
    began = -1;
    draw();
    if (event.type !== "pointerup") return;
    // The day that is on show, pressed again, goes back to all of them.
    if (from === to && calendar.from === from && calendar.to === from + 1) write("");
    else write(from === to ? dayTyped(year, from) : `${dayTyped(year, from)} to ${dayTyped(year, to)}`);
  };
  box.append(head, grid);
  return box;
}

// ---- What was played most

// Puts these in a box, in this order. What stands there already is not taken out on the way, so no cover goes out for a moment.
function lay(box, nodes) {
  const stay = new Set(nodes);
  for (const one of [...box.childNodes]) stay.has(one) || one.remove();
  nodes.forEach((one, at) => box.childNodes[at] !== one && box.insertBefore(one, box.childNodes[at] || null));
}

// Some things in a box, so many at first, and a key that shows the rest. `draw` makes one, and `tell` writes on it what changes
// as more is heard. Told anew, what is there already stays the one it is.
function someAtFirst(box, first, draw, tell) {
  const made = new Map(), more = press("ma-btn past-more", () => {
    first = Infinity;
    show();
    markPlaying();
  });
  let all = [];
  const show = () => {
    const same = new Map();
    lay(box, all.slice(0, first).map((one, at) => {
      // Two that are not in the library can have the same names.
      const names = JSON.stringify({ ...one, times: 0 }), nth = same.get(names) || 0, name = `${names} ${nth}`;
      same.set(names, nth + 1);
      if (!made.has(name)) made.set(name, draw(one));
      tell(made.get(name), one, at);
      return made.get(name);
    }));
    more.hidden = all.length <= first;
    more.textContent = `More · ${all.length - first}`;
  };
  return { box, more, tell: (now) => {
    all = now;
    show();
  } };
}

function pastArtist(one) {
  const card = artistCard({ id: one.id, name: one.name, sleeve: one.cover });
  card.append(el("span", "ma-data"));
  return card;
}

function pastAlbum(one) {
  let card;
  if (one.id) {
    card = albumCard({ id: one.id, cover: one.id, name: one.title, artist: one.artist, year: one.year }, true);
  } else {
    // It is not in the library, so there is no cover of it.
    card = el("div", "card is-outside");
    card.append(sleeveImage({ title: one.title }), el("span", "card-title", one.title), el("span", "small", one.artist));
    card.title = "Not in your library";
  }
  card.append(el("span", "ma-data"));
  return card;
}

// The whole songs with these ids, or of a session, as the queue takes them. Nothing when it could not be had: it says why.
async function pastSongs(what) {
  try {
    const songs = await tauri.core.invoke("history_songs", { at: null, ids: null, ...what });
    if (!songs.length) said("library-said", "None of these are in your library any more.", false);
    return songs;
  } catch (why) {
    said("library-said", String(why), true);
    return [];
  }
}

// The bookmark of a song that is not in the library, which puts it on the wishlist (Joey, Dec 30, 2026: "Give an option to add the
// song (Bookmark glyph)"). Whether it is there already is asked once for all that were just drawn.
let pastWishes = [];
function pastWish({ artist, title, album }) {
  const key = wantKey({ kind: "song", artist, title, album, wanted: null }, "stats");
  if (pastWishes.push([key, { artist, title }]) === 1) setTimeout(askPastWishes);
  return key;
}

async function askPastWishes() {
  const all = pastWishes;
  pastWishes = [];
  if (!lineUp) return;
  try {
    const places = await tauri.core.invoke("wanted_songs", { songs: all.map(([, song]) => song) });
    all.forEach(([key], nth) => places[nth] && key.drawWanted(places[nth]));
  } catch (why) {
    note(`history: what of it is on the wishlist is not known. ${why}`);
  }
}

// A song in a list of the past: `mark` in front, its cover, its names, `more` behind it. Pressed, it does `play`. One that
// is not in the library can't be, and says so.
function pastRow(song, mark, more, play) {
  const row = el("div", "track past-row"), words = el("span", "past-words"), title = el(song.id ? "button" : "span", "track-title", song.title || "No title");
  const cover = song.album_id ? coverImage(song.album_id, 0, song.album_id) : el("span", "cover past-none");
  words.append(title, el("span", "small", song.artist));
  row.append(el("span", "ma-data past-mark", mark), cover, words, el("span", "ma-data past-much", more));
  if (!song.id) {
    row.classList.add("is-outside");
    row.title = "Not in your library";
    if (song.artist && song.title) row.append(pastWish(song));
    return row;
  }
  title.type = "button";
  row.dataset.song = song.id;
  pressPlays(row, song, play, { past: true });
  for (const [sign, what, next] of [["playNext", "Next", true], ["playLast", "Add to queue", false]]) {
    const key = press("mini", async (event) => {
      event.stopPropagation();
      const songs = await pastSongs({ ids: [song.id] });
      if (songs.length) addToQueue(songs, next);
    });
    buttonIcon(key, sign, `${what} · ${song.title || "No title"}`);
    row.append(key);
  }
  return row;
}

// How many there were in each of these, as columns. A column pressed is asked for too.
function pastColumns(label, all, write) {
  const box = el("figure", "past-chart"), told = el("p", "ma-data"), columns = el("div", "past-columns"), most = Math.max(1, ...all.map((one) => one.many));
  const total = Math.max(1, all.reduce((sum, one) => sum + one.many, 0)), top = all.reduce((best, one) => (one.many > best.many ? one : best));
  const rest = top.many ? `Most ${top.said}` : "";
  told.textContent = rest;
  for (const one of all) {
    const key = press("past-column", () => write(one.typed)), bar = el("i"), part = `${Math.round((one.many / total) * 100)}%`;
    bar.style.setProperty("--much", (one.many / most).toFixed(4));
    key.append(bar, el("span", "ma-data", one.mark));
    key.setAttribute("aria-label", `${one.name}: ${manyOf(one.many, "listen", "listens")}, ${part}`);
    key.addEventListener("pointerenter", () => (told.textContent = `${one.name}  //  ${grouped(one.many)}  //  ${part}`));
    key.addEventListener("pointerleave", () => (told.textContent = rest));
    columns.append(key);
  }
  const head = el("figcaption", "past-chart-head");
  head.append(el("h3", "", label), told);
  box.append(head, columns);
  return box;
}

const hourName = (hour) => `${hour % 12 || 12} ${hour % 24 < 12 ? "AM" : "PM"}`;

// What it sounds like: how much of it was of each kind, beside how much of the library is.
function pastKinds(families) {
  const heard = Math.max(1, families.reduce((sum, one) => sum + one.listens, 0));
  const all = families.map((one) => ({ ...one, part: one.listens / heard })).filter((one) => one.part >= 0.005 || one.own >= 0.005).sort((one, other) => other.part - one.part);
  const most = Math.max(...all.map((one) => Math.max(one.part, one.own)), 0.01), percent = (part) => (part > 0 && part < 0.005 ? "<1%" : `${Math.round(part * 100)}%`);
  const box = el("figure", "past-chart"), head = el("figcaption", "past-chart-head"), key = el("p", "past-key small"), list = el("div", "past-kinds");
  key.append(el("i", "is-bar"), "of what you played", el("i", "is-line"), "of what you own");
  head.append(el("h3", "", "What it sounds like"), key);
  for (const one of all) {
    const row = el("div", "past-kind"), bar = el("span", "past-bar");
    bar.style.setProperty("--much", (one.part / most).toFixed(4));
    bar.style.setProperty("--own", (one.own / most).toFixed(4));
    row.append(el("span", "small", one.name), bar, el("span", "ma-data", percent(one.part)), el("span", "ma-data is-own", percent(one.own)));
    row.title = `${one.name}: ${percent(one.part)} of what you played, ${percent(one.own)} of what you own`;
    list.append(row);
  }
  box.append(head, list);
  return box;
}

// What was played most. `tell` takes an answer, and the next one when more was heard.
function mostPlayed(box, place, write) {
  const of = (many, all) => (all > many ? `the first ${many} of ${grouped(all)}` : grouped(all));
  const heard = (card, one) => void (card.lastChild.textContent = manyOf(one.times, "listen", "listens"));
  const section = (some) => {
    const part = el("section", "past-part");
    return { part, tell: (head, all) => {
      some.tell(all);
      lay(part, [head, some.box, some.more]);
    } };
  };
  let songs = [], from = {};
  const playFrom = async (id) => {
    const all = await pastSongs({ ids: songs.filter((song) => song.id).map((song) => song.id) });
    if (all.length) playSongs(all, Math.max(0, all.findIndex((song) => song.id === id)), from);
  };
  const artists = section(someAtFirst(el("div", "artist-cards"), PAST_ARTISTS, pastArtist, heard)), albums = section(someAtFirst(el("div", "grid"), PAST_ALBUMS, pastAlbum, heard));
  const list = section(someAtFirst(el("div", "past-songs"), PAST_SONGS, (song) => pastRow(song, "", "", () => playFrom(song.id)), (row, song, at) => {
    row.querySelector(".past-mark").textContent = at + 1;
    row.querySelector(".past-much").textContent = grouped(song.times);
    row.style.setProperty("--much", (song.times / songs[0].times).toFixed(4));
  }));
  const fresh = section(someAtFirst(el("div", "artist-cards"), PAST_NEW, pastArtist, (card, one) => void (card.lastChild.textContent = `${manyOf(one.times, "listen", "listens")} since ${one.first}`)));
  const play = press("ma-icon", () => playFrom(songs.find((song) => song.id).id)), charts = el("section", "past-charts");
  buttonIcon(play, "play", "Play these · the most played songs");

  return { tell: (answer) => {
    const { top } = answer, name = pastName(place.words, answer).name.replace(/^All time$/, "all time");
    songs = top.songs;
    from = { kind: "history", id: place.words, name: `Most played, ${name}` };
    artists.tell(kindHead("Artists", of(top.artists.length, answer.artists)), top.artists);
    albums.tell(kindHead("Albums", ""), top.albums);
    list.tell(kindHead("Songs", of(songs.length, answer.songs), ...(songs.some((song) => song.id) ? [play] : [])), songs);
    fresh.tell(kindHead("New to you", `${manyOf(answer.new.count, "artist", "artists")} heard for the first time`), answer.new.some);
    charts.replaceChildren(
      pastColumns("By the hour", answer.hours.map((many, hour) => ({ many, typed: `${hourName(hour).replace(" ", "").toLowerCase()}`, name: `${hourName(hour)} – ${hourName(hour + 1)}`, said: `from ${hourName(hour)} to ${hourName(hour + 1)}`, mark: hour % 6 ? "" : hourName(hour) })), (typed) => write(typed, "time")),
      pastColumns("By the day", answer.week.map((many, day) => ({ many, typed: WEEK[day].toLowerCase(), name: `${WEEK[day]}s`, said: `on ${WEEK[day]}s`, mark: WEEK[day].slice(0, 3) })), (typed) => write(typed, "weekday")),
      ...(answer.families.some((one) => one.listens) ? [pastKinds(answer.families)] : []),
    );
    lay(box, [artists.part, ...(top.albums.length ? [albums.part] : []), list.part, ...(answer.new.count ? [fresh.part] : []), charts]);
    askPhotos();
  } };
}

// ---- Day by day

// One session: when it was, a key that plays it again, and its songs in the order they were heard. `tell` takes it anew when
// more was heard in it.
function pastSession(one) {
  const part = el("article", "past-session"), head = el("div", "past-when"), words = el("div"), list = el("div", "past-list"), key = press("ma-icon", () => play(0));
  const play = async (nth) => {
    const songs = await pastSongs({ at: one.at }), at = songs.findIndex((song) => song.nth >= nth);
    if (songs.length) playSongs(songs, Math.max(0, at), { kind: "history", id: one.date, name: one.name, cover: songs[Math.max(0, at)].cover });
  };
  buttonIcon(key, "play", `Play this session · ${one.name}`);
  head.append(words, key);
  // Unfolded or told anew, the rows that are there stay the ones they are: a new one has its cover and its bookmark only after
  // a moment.
  const made = new Map();
  const row = ({ song, nth }) => {
    if (!made.has(nth)) {
      made.set(nth, pastRow(song, song.time, "", () => play(nth)));
      made.get(nth).classList.toggle("is-around", !song.hit);
    }
    return made.get(nth);
  };
  let whole = false;
  const show = () => {
    const some = one.found < one.listens;
    words.replaceChildren(el("p", "past-time", one.time), el("p", "ma-data", some ? `${grouped(one.found)} of ${manyOf(one.listens, "song", "songs")}` : `${manyOf(one.listens, "song", "songs")}  //  ${longClock(one.seconds)}`));
    key.hidden = !one.songs.some((song) => song.id);
    const rows = one.songs.map((song, nth) => ({ song, nth })), found = some ? rows.filter(({ song }) => song.hit) : rows;
    // One or two more are as well shown as folded away.
    const first = whole || (rows.length <= found.length + 2 && rows.length <= PAST_ROWS + 2) ? rows : found.length > PAST_ROWS + 2 ? found.slice(0, PAST_ROWS) : found;
    const all = first.length < rows.length ? [press("ma-btn past-more", () => {
      whole = true;
      show();
      markPlaying();
    }, `All ${rows.length} songs`)] : [];
    lay(list, [...first.map(row), ...all]);
  };
  part.tell = (now) => {
    for (const nth of [...made.keys()]) if (JSON.stringify(one.songs[nth]) !== JSON.stringify(now.songs[nth])) made.delete(nth);
    one = now;
    show();
  };
  show();
  part.append(head, list);
  return part;
}

// Every session, newest first, under its day. More are asked for as the end comes near. `tell` takes an answer, and the next one
// when more was heard: the sessions that came with the scrolling stay under it.
function dayByDay(box, place) {
  const sessions = el("div", "past-sessions"), days = new Map(), typed = place.words;
  let all = [], count = 0, end = null, missed = false;
  const toDraw = (some) => {
    const were = new Map(all.map((was) => [was.one.at, was]));
    return some.map((one) => {
      const was = were.get(one.at);
      if (!was) return { one, part: pastSession(one) };
      if (JSON.stringify(was.one) !== JSON.stringify(one)) was.part.tell(one);
      return Object.assign(was, { one });
    });
  };
  const show = () => {
    if (all.length >= count) end = null;
    else if (!end) goOn();
    const nodes = all.flatMap(({ one, part }, at) => {
      if (one.day === all[at - 1]?.one.day) return [part];
      if (!days.has(one.day)) days.set(one.day, el("h3", "past-day", one.day));
      return [days.get(one.day), part];
    });
    lay(sessions, end ? [...nodes, end] : nodes);
  };
  const goOn = () => {
    const mine = (end = el("p", "small past-end", "More of it comes as you go down."));
    missed = false;
    onceNear(mine, async () => {
      try {
        // By when the last one began, and not by how many there are: more may have come on top meanwhile.
        const more = await tauri.core.invoke("history_more", { ...pastAsk(place), typed, before: all.at(-1).one.at });
        if (mine !== end) return;
        all.push(...toDraw(more.some));
        count = more.some.length ? more.count : all.length;
        end = null;
        show();
        markPlaying();
      } catch (why) {
        if (mine !== end) return;
        missed = true;
        mine.replaceChildren(String(why), " ", press("ma-btn", anew, "Try again"));
      }
    });
  };
  // The part that did not come is asked for once more: from its key, and with the page (the line is back by then).
  const anew = () => {
    if (!missed) return;
    end = null;
    show();
  };
  box.replaceChildren(sessions);
  return { tell: ({ sittings: { count: many, some } }) => {
    // So much was heard meanwhile that there is a gap: it starts from its top again.
    const meets = some.some((one) => all.some((was) => was.one.at === one.at));
    all = [...toDraw(some), ...(meets ? all.filter((was) => was.one.at < some.at(-1).at) : [])];
    if (!meets) end = null;
    count = many;
    show();
  }, anew };
}

// ---- The page

// What was pressed last, Most played or Day by day. It stays for every stretch of time, and for the next time the app is
// opened. Until one was pressed, a single day is shown session by session and anything longer by what was played most.
let pastView = PAST_VIEWS.map(([kind]) => kind).find((kind) => kind === keptChoice("past-view")) || "";

// Draws what is in this box anew. The keyboard stays on the key it was on, or on the next one that can be pressed when that one
// can't be any more. What it does not go through (the days) counts for nothing.
function pastAnew(box, draw) {
  const keys = () => [...box.querySelectorAll("button:not([tabindex])")], at = keys().indexOf(document.activeElement);
  draw();
  if (at >= 0) keys().slice(at).find((key) => !key.disabled)?.focus({ preventScroll: true });
}

function pastPage(place, first) {
  const page = el("div", "past"), head = el("div", "past-head"), spans = el("div", "past-spans"), side = el("form", "past-ask"), clear = press("ma-icon", () => empty());
  const field = textField("What to look for in your history: names, dates and times", { maxLength: 120, placeholder: "Radiohead last summer at night" });
  const read = el("div", "past-read"), band = el("section", "past-band"), inside = el("div", "past-in"), views = el("div", "past-views"), body = el("div", "past-body"), foot = el("p", "small past-foot");
  let answer = first, asked = 0, waits = 0, light = null, lit = "", drawn = "", told = "", part = null;
  buttonIcon(clear, "out", "Clear");
  side.append(field, clear);
  side.addEventListener("submit", (event) => {
    event.preventDefault();
    ask();
  });
  head.append(spans, side);
  band.append(inside);

  const again = async () => {
    clearTimeout(waits);
    // What was typed a moment ago counts, also when Enter is quicker than the wait for the next letter.
    const words = field.value.trim();
    if (words !== place.words) Object.assign(place, { words, year: null, byHand: true });
    const mine = (asked += 1), on = today();
    try {
      const got = await tauri.core.invoke("history", { ...pastAsk(place), year: place.year || null });
      if (mine !== asked) return;
      answer = got;
      Object.assign(place, { askedOn: on, stale: false });
      draw();
      part?.anew?.();
      return true;
    } catch (why) {
      if (mine === asked) throw why;
    }
  };
  const ask = () => again().then((isNew) => isNew && said("library-said", "", false), (why) => said("library-said", String(why), true));
  // Puts a date, a day of the week or a time in place of the one there is. The same once more takes it out.
  const write = (stretch, kind = "date") => {
    const was = answer.read.some((one) => one.kind === kind && place.words.slice(one.from, one.to).toLowerCase() === stretch);
    place.words = wordsWith(place.words, answer.read, kind, was && kind !== "date" ? "" : stretch);
    Object.assign(place, { year: null, byHand: false });
    field.value = place.words;
    ask();
  };
  const empty = () => {
    Object.assign(place, { words: "", year: null, byHand: false });
    field.value = "";
    ask();
  };
  field.addEventListener("input", () => {
    clearTimeout(waits);
    waits = setTimeout(ask, PAST_TYPING);
  });

  const drawHead = () => {
    const years = answer.calendar.years, dates = answer.read.filter((one) => one.kind === "date");
    const typed = dates.length === 1 ? place.words.slice(dates[0].from, dates[0].to).toLowerCase() : dates.length ? null : "";
    const keys = [["", "All time"], ["this year", "This year"], ["this month", "This month"], ["last 7 days", "Last 7 days"]];
    for (let year = years[1] - 1; year >= years[0]; year -= 1) keys.push([String(year), String(year)]);
    pastAnew(spans, () => spans.replaceChildren(...keys.map(([stretch, words]) => {
      const key = press("past-span", () => write(stretch), words);
      lightKey(key, typed === stretch);
      return key;
    })));
    clear.hidden = !place.words;
    // What was typed by hand may have meant something else.
    read.replaceChildren(...(place.byHand && answer.read.length ? [el("span", "small", "Read as"), ...answer.read.map((one) => {
      const words = place.words.slice(one.from, one.to), chip = press("past-chip", () => {
        place.words = `${place.words.slice(0, one.from)}"${words.replaceAll("\"", "")}"${place.words.slice(one.to)}`;
        field.value = place.words;
        ask();
        field.focus();
      }, one.label);
      chip.title = `Look for the words "${words}" instead`;
      return chip;
    }), el("span", "small past-hint", "Press one to look for its words instead.")] : []));
    read.hidden = !read.childNodes.length;
  };

  const drawBand = () => {
    const { name, days } = pastName(place.words, answer), title = el("h2", "past-name", name);
    title.style.setProperty("--letters", Math.max(8, name.length));
    pastAnew(inside, () => inside.replaceChildren(title, el("p", "ma-data", days), pastNumbers(answer), pastYear(answer.calendar, (stretch) => write(stretch), (year) => {
      place.year = year;
      ask();
    })));
    // In the light of the album that was played most. Another light comes up under the old one, which goes.
    const cover = (answer.top.albums.find((album) => album.id) || { id: "" }).id;
    if (light && lit === cover) return;
    const old = light;
    lit = cover;
    light = boxLight(band, cover ? [cover] : []);
    if (old) {
      old.classList.remove("is-lit");
      setTimeout(() => old.remove(), 700);
    }
  };

  const drawBody = () => {
    const one = answer.calendar.to - answer.calendar.from === 1, view = pastView || (one ? "days" : "most"), now = JSON.stringify([view, answer.mark, place.words, today()]);
    // Another year of the calendar changes nothing here.
    if (now === told) return;
    told = now;
    views.hidden = !answer.listens;
    pastAnew(views, () => views.replaceChildren(...PAST_VIEWS.map(([kind, words]) => {
      const key = press("past-view", () => {
        pastView = kind;
        keepChoice("past-view", kind);
        drawBody();
      });
      key.append(words);
      if (kind === "days") key.append(el("span", "ma-data", manyOf(answer.sittings.count, "session", "sessions")));
      lightKey(key, kind === view);
      return key;
    })));
    // The same as before, with more in it: that is written into what is there. The names of the days go by today's.
    const what = JSON.stringify([view, place.words, today(), Boolean(answer.listens)]), isSame = what === drawn;
    drawn = what;
    if (!answer.listens) body.replaceChildren(el("p", "body", answer.all ? "You listened to nothing like that. Try fewer words, or a longer time." : "There is nothing yet. Atlas gets what you listen to from ListenBrainz."));
    else {
      if (!isSame) {
        body.replaceChildren();
        part = (view === "days" ? dayByDay : mostPlayed)(body, place, write);
      }
      part.tell(answer);
    }
    markPlaying();
    markFiles();
    if (!isSame) comeIn(body, 240);
  };

  const draw = () => {
    drawHead();
    drawBand();
    drawBody();
    foot.textContent = answer.all ? `${manyOf(answer.all, "listen", "listens")} in all, since ${answer.since}. They come from ListenBrainz, through Atlas.` : "";
  };
  field.value = place.words;
  draw();
  place.again = again;
  page.append(head, read, band, views, body, foot);
  return page;
}

// Has Atlas look for what was listened to since, and draws it when there is something. What is on show is there already,
// so nobody waits for it. Whoever does all the same gets the last look: true when all there is is here.
let lookedAt = -Infinity, looks = 0, looking = Promise.resolve(false);
function lookForListens() {
  if (lineUp && performance.now() - lookedAt >= LOOK_EVERY) looking = askForListens();
  return looking;
}

// A song went by, or the window is looked at again: what was heard since comes into the History that is on show.
function pastGoesOn() {
  if (document.readyState !== "loading" && !document.hidden && here?.kind === "history") lookForListens();
}
document.addEventListener("visibilitychange", pastGoesOn);

async function askForListens() {
  lookedAt = performance.now();
  try {
    const { new: more, running, why } = await tauri.core.invoke("history_look");
    if (why) note(`history: Atlas could not look for new listens. ${why}`);
    if (more) {
      stales("history");
      if (here?.kind === "history" && shown) here.again().catch((why) => note(`history: ${why}`));
      askYours();
      thisDayAgain();
    }
    // Atlas is still at it: once more in a moment, a few times at most.
    looks = running ? looks + 1 : 0;
    if (running && looks < 5) {
      setTimeout(() => {
        lookedAt = -Infinity;
        if ((here && ["history", "explore", "thisday"].includes(here.kind)) || yoursOnShow()) lookForListens();
      }, LOOK_AGAIN);
    }
    return !running && !why;
  } catch (why) {
    note(`history: new listens could not be asked for. ${why}`);
    return false;
  }
}

async function historyPlace(place, have) {
  place.words ||= "";
  setTimeout(lookForListens);
  // What is on show takes what is new, and stays the page it is.
  if (have) {
    await place.again();
    return null;
  }
  const on = today(), answer = await tauri.core.invoke("history", { ...pastAsk(place), year: place.year || null });
  place.askedOn = on;
  return { title: "History", nodes: [pastPage(place, answer)], empty: "", marks: [] };
}
