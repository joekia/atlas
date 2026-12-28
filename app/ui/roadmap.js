// The Roadmap, a tab of Settings: what is worked on now, what comes next (the Friday ideas first), and what comes later.
// The words are kept here, in NOW, STEPS, NEXT and LATER: a change to them reaches the app as pages do, without a new app.
// The order is the one of hub/DIRECTION.md. What is done leaves this tab: the changelog has it.
//
// Nothing in the drawings works yet, and they don't pretend to. The covers and names in them are ones that are
// loved, when there are any. Read after app.js and before library.js.
"use strict";

// What the drawings are made with: covers of what is loved, and loved songs.
async function roadmapThings() {
  try {
    const { songs, albums } = (await tauri.core.invoke("favorites", { have: null, saved: false })).page;
    const covers = [...new Set([...songs, ...albums].map((one) => one.cover).filter(Boolean))];
    return { covers, songs };
  } catch (unused) {
    return { covers: [], songs: [] };
  }
}

// A box for a drawing, lit by some covers.
function roadmapView(kind, covers) {
  const view = el("div", `road-view is-${kind}`);
  view.setAttribute("aria-hidden", "true");
  boxLight(view, covers);
  return view;
}

// The ideas, each under the number of the release that brings it (docs/IDEAS-PLAN.md). One that is in the app leaves the
// list by itself: its release stands in news.js then. The ones after FRIDAYS waited for the new Mac app and have no day yet.
const FRIDAYS = 11;
const STEPS = [
  { release: 1, name: "You and this song", what: "When you first played it, how often since, the week you played it most, and what you often play right after it." },
  { release: 2, name: "On this day", what: "What you played on today's date in other years, ready to hear again." },
  { release: 3, name: "Playlists with a memory", what: "A playlist that was changed or deleted by mistake can be brought back as it was." },
  { release: 4, name: "One field for everything", what: "Type what you want into the search field, and it happens: play this, line up that, stop in half an hour." },
  { release: 5, name: "Keep tonight", what: "A good run of songs becomes a playlist with one press." },
  { release: 6, name: "Front to back", what: "An album, whole and in its order, with a pause where the record would be turned over." },
  { release: 7, name: "The booklet", what: "An album opens like the booklet of a CD, and turns its pages as the songs go by." },
  { release: 8, name: "Moments", what: "Keep the second in a song that gets you, and play all of them one after the other." },
  { release: 9, name: "The unheard half", what: "A mix of the songs you have and never heard, the ones closest to what you love first." },
  { release: 10, name: "From here to there", what: "Pick a first song and a last one, and ATLAS finds the way between them." },
  { release: 11, name: "Is it really hi-res?", what: "The road the sound takes, and a picture of what is in the file, whatever its label says." },
  { release: 12, name: "Can you hear it?", what: "Two versions of one song, equally loud, switched at the same second. Then a blind round of ten, and your score." },
  { release: 13, name: "A poster of your month", what: "Your month as one picture: its covers, each as large as you played it." },
  { release: 14, name: "Your year, whenever you want it", what: "A look back at any of your years, over the whole window and with the music playing." },
  { release: 15, name: "The shape of a night", what: "Draw how a night should go, calm, then a peak, then down, and the songs sort themselves to fit." },
  { release: 16, name: "Links into ATLAS", what: "A link that opens the app at an album, or starts a playlist." },
  { release: 17, name: "The family tree", what: "Who has been in a band, when, and what else they play in, with the ones you have lit up." },
];

// A screen of some device with a cover and its lines on it.
function roadmapScreen(kind, cover) {
  const screen = el("div", `road-screen is-${kind}`), lines = el("div", "road-lines");
  lines.append(el("i"), el("i"), el("i"));
  screen.append(coverImage(cover), lines);
  return screen;
}

// What is being made now.
const NOW = {
  name: "ATLAS on the iPhone and iPad",
  what: "Rebuilt with Apple's own tools, as on the Mac. It is ready to be put on them, and has not been tried on one yet. The artist's page, with the songs an artist is best known for, is being built.",
  list: "In it already",
  ideas: ["Songs you download, made small for the phone", "The lock screen, swipes, and a Now playing you can drag away", "Favorites, playlists, and Orbits over the whole screen"],
  draw({ covers }) {
    const view = roadmapView("hand", covers.slice(2, 3));
    view.append(roadmapScreen("tablet", covers[2]), roadmapScreen("phone", covers[2]));
    return view;
  },
};

// What comes after that, beside the Friday ideas.
const NEXT = [
  {
    name: "Your iPhone and iPad join your devices",
    what: "The PC and the Mac show each other what plays, and one controls the other. The iPhone and iPad come next. After that AirPlay, on Apple's devices first and on Windows last.",
    draw({ covers }) {
      const view = roadmapView("devices", covers.slice(4, 5));
      view.append(roadmapScreen("mac", covers[4] || covers[0]), roadmapScreen("tablet", covers[4] || covers[0]), roadmapScreen("phone", covers[4] || covers[0]));
      return view;
    },
  },
  { name: "No crackle between two songs", what: "It can be heard when the next song has another sample rate, on the Mac and on the PC." },
  { name: "The Mac app updates itself", what: "As ATLAS on Windows does already." },
];

const LATER = [
  { name: "The iPhone and iPad app without a cable", what: "Through Apple's TestFlight, which also brings its updates.", needs: "Apple asks 99 dollars a year for it. To decide when we get there." },
];

// The next `count` Fridays that bring an idea, from the day `from`: a month's last one has none from January 29, 2027 on, it is
// for cleaning up. A Friday's own idea is out by ten in the morning.
function ideaFridays(count, from = new Date()) {
  const days = [], day = new Date(from.getFullYear(), from.getMonth(), from.getDate() + ((12 - from.getDay()) % 7 || (from.getHours() < 11 ? 0 : 7)));
  for (; days.length < count; day.setDate(day.getDate() + 7)) {
    const isLast = new Date(day.getFullYear(), day.getMonth(), day.getDate() + 7).getMonth() !== day.getMonth();
    if (!isLast || day < new Date(2027, 0, 29)) days.push(day.toLocaleDateString("en-US", { month: "long", day: "numeric" }));
  }
  return days;
}

function roadmapRow(step, things) {
  const row = el("li", step.draw ? "road-step" : "road-step is-short"), words = el("div", "road-words");
  words.append(el("h3", "", step.name), el("p", "body", step.what));
  if (step.ideas) {
    const ideas = el("ul", "road-ideas");
    ideas.append(...step.ideas.map((idea) => el("li", "", idea)));
    words.append(el("p", "ma-label road-label", step.list), ideas);
  }
  if (step.needs) words.append(el("p", "ma-label road-label", "Needed from you"), el("p", "body", step.needs));
  row.append(el("span", "road-number", "+"), words, ...(step.draw ? [step.draw(things)] : []));
  return row;
}

// An idea that is still to come. It is drawn when it is in, on the screen after the update.
function roadmapIdea(step, day) {
  const row = el("li", "road-step"), words = el("div", "road-words");
  if (day) words.append(el("p", "ma-label", day));
  words.append(el("h3", "", step.name), el("p", "body", step.what));
  row.append(el("span", "road-number", step.release), words);
  return row;
}

function roadmapList(kind, rows) {
  const list = el(kind.includes("is-ideas") ? "ol" : "ul", `road ${kind}`);
  list.append(...rows);
  return list;
}

// Draws it into `box`, once: it only changes with the pages themselves.
async function drawRoadmap(box) {
  if (box.dataset.drawn) return;
  box.dataset.drawn = "yes";
  await scriptsRead();
  const things = await roadmapThings(), ideas = STEPS.filter((step) => !NEWS.some((one) => one.release === step.release));
  const soon = ideas.filter((step) => step.release <= FRIDAYS), waiting = ideas.filter((step) => step.release > FRIDAYS), days = ideaFridays(soon.length);
  const head = el("header", "road-head"), top = (words) => el("h2", "road-top road-later", words);
  head.append(el("p", "body road-done", "What ATLAS is getting, in the order it comes. What is in already stands in the changelog, under Settings."));
  const all = [head, el("h2", "road-top", "Now"), roadmapList("is-later", [roadmapRow(NOW, things)]), top("Next")];
  if (soon.length) all.push(el("p", "body road-done", "An idea every Friday, but not on a month's last one. ATLAS says what is new when one is in."), roadmapList("is-ideas is-soon", soon.map((step, at) => roadmapIdea(step, days[at]))));
  all.push(roadmapList("is-later", NEXT.map((step) => roadmapRow(step, things))), top("Later"), roadmapList("is-later", LATER.map((step) => roadmapRow(step, things))));
  if (waiting.length) all.push(el("p", "body road-done", "And the ideas that waited for the new Mac app, with no day yet."), roadmapList("is-ideas", waiting.map((step) => roadmapIdea(step))));
  all.push(el("p", "small", "The drawings are ideas, not the finished thing. Want another order, or something else? Say so in Claude Code."));
  box.replaceChildren(...all);
}
