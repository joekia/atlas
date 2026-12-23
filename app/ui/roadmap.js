// The Roadmap: the next things that are built for this app, in their order, each with a small drawing of
// what it could be, and what comes long after them. The words are kept here, in STEPS and LATER: a change to them reaches the app as pages do, without a
// new app.
//
// Nothing in the drawings works yet, and they don't pretend to. The covers and names in them are ones that are
// loved, when there are any. Read after app.js and before library.js.
"use strict";

const ROADMAP_FROM = "December 23, 2026";

// What the drawings are made with: covers of what is loved, and loved songs.
async function roadmapThings() {
  try {
    const { songs, albums } = (await tauri.core.invoke("favorites", { have: null })).page;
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

const STEPS = [
  {
    name: "Across the room",
    what: "Leave ATLAS alone for a few minutes and it becomes a picture for the whole screen: the cover that moves, or the artist's video, with the words large enough to read from the couch.",
    ideas: ["Move the mouse and you are back where you were", "Only while music plays, and nothing stands still long enough to burn into a TV", "Good on a TV, and you can switch it off"],
    // A television with a cover and what is sung on it, a line at a time.
    draw({ covers }) {
      const view = roadmapView("room", covers.slice(7, 8).length ? covers.slice(7, 8) : covers.slice(0, 1)), screen = el("div", "road-room"), words = el("div", "road-sung");
      words.append(...["Words as large", "as the room", "you are in"].map((line, at) => {
        const one = el("span", "", line);
        one.style.setProperty("--at", at);
        return one;
      }));
      screen.append(coverImage(covers[7] || covers[0]), words);
      view.append(screen);
      return view;
    },
  },
  {
    name: "New music from inside the app",
    what: "Search Soulseek and download from the app, and see what waits in the Inbox until it is in your library.",
    ideas: ["Which copy is lossless, before you take it", "How far each download is", "A small number on the app when the Inbox has albums waiting"],
    // A search, and downloads that are each a little further.
    draw({ covers }) {
      const view = roadmapView("finds", covers.slice(8, 9).length ? covers.slice(8, 9) : covers.slice(0, 1));
      const field = el("div", "road-field");
      field.innerHTML = `<svg viewBox="0 0 14 14">${SIGNS.search}</svg>`;
      field.append(el("span", "", "An album you want"));
      view.append(field);
      for (const [word, much] of [["FLAC 24/96", 1], ["FLAC 16/44.1", 0.62], ["FLAC 16/44.1", 0.24]]) {
        const row = el("div", "road-find"), bar = el("i");
        bar.style.setProperty("--much", much);
        row.append(el("span", "ma-data", word), bar);
        view.append(row);
      }
      return view;
    },
  },
  {
    name: "Talk a vibe",
    what: "Say what you are in the mood for in your own words, and get a playlist of your own songs that sound like it.",
    ideas: ["Bands you name count for how they sound", "Worked out on your NAS, nothing leaves home", "Keep it as a playlist, or ask for more like it"],
    // Some words of his own, and covers that could come of them.
    draw({ covers }) {
      const view = roadmapView("vibe", covers.slice(9, 10).length ? covers.slice(9, 10) : covers.slice(0, 1));
      const field = el("div", "road-field"), row = el("div", "road-covers");
      field.append(el("span", "", "Sad, slow, like Lovejoy and Panchiko"));
      row.append(...[9, 10, 11, 12].map((at) => coverImage(covers[at] || covers[at % 4] || covers[0])));
      view.append(field, row);
      return view;
    },
  },
  {
    name: "Songs that mix into each other",
    what: "The end of one song goes over into the start of the next, in time and in key, as a DJ would do it.",
    ideas: ["The tempo of one eases into the tempo of the next", "Only between songs whose keys go together", "Bit-perfect stays the way it plays until you turn this on"],
    // The end of one song and the start of the next, over each other.
    draw({ covers }) {
      const view = roadmapView("mixing", [covers[10] || covers[0], covers[11] || covers[1]].filter(Boolean));
      const web = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      web.setAttribute("viewBox", "0 0 320 190");
      for (let at = 0; at < 80; at += 1) {
        const x = 2 + at * 4, beat = 0.55 + 0.45 * Math.abs(Math.sin(at * 0.785)) * (0.7 + 0.3 * Math.sin(at * 2.1));
        for (const [y, much] of [[70, Math.min(1, Math.max(0, (52 - at) / 24))], [120, Math.min(1, Math.max(0, (at - 27) / 24))]]) {
          if (!much) continue;
          const high = 24 * beat * much, line = document.createElementNS("http://www.w3.org/2000/svg", "path");
          line.setAttribute("d", `M${x} ${(y - high).toFixed(1)}V${(y + high).toFixed(1)}`);
          line.setAttribute("pathLength", "1");
          line.style.setProperty("--at", at / 14);
          web.append(line);
        }
      }
      view.append(web);
      return view;
    },
  },
  {
    name: "How are these two connected?",
    what: "Pick two artists and see the shortest chain of people between them, out of who made every song you have.",
    ideas: ["Radiohead to Tyler, The Creator goes through Thom Yorke, MF DOOM and Prince Paul", "Each step names the song it goes through", "The whole chain plays as a short playlist"],
    // Two sleeves, and the people between them.
    draw({ covers }) {
      const view = roadmapView("chain", [covers[12] || covers[0], covers[13] || covers[1]].filter(Boolean)), row = el("div", "road-chain");
      row.append(coverImage(covers[12] || covers[0]));
      for (let at = 0; at < 3; at += 1) {
        const link = el("i");
        link.style.setProperty("--at", at);
        row.append(link);
      }
      row.append(coverImage(covers[13] || covers[1] || covers[0]));
      view.append(row);
      return view;
    },
  },
];

// A screen of some device with a cover and its lines on it.
function roadmapScreen(kind, cover) {
  const screen = el("div", `road-screen is-${kind}`), lines = el("div", "road-lines");
  lines.append(el("i"), el("i"), el("i"));
  screen.append(coverImage(cover), lines);
  return screen;
}

// What comes after all of that, in no order yet.
const LATER = [
  {
    name: "Rebuilt in Swift, for Mac, iPhone and iPad",
    what: "ATLAS made again with Apple's own tools: first on the Mac, then on the iPhone and the iPad. The part that plays the music stays the one you have.",
    ideas: ["The Mac's player bar first, beside the app you use now", "Your downloads and your queue on the phone", "The lock screen, widgets and AirPlay as Apple's own apps have them"],
    needs: "To keep an app of your own on an iPhone for longer than a week at a time, Apple wants its paid developer membership. To decide when we get there.",
    draw({ covers }) {
      const view = roadmapView("devices", covers.slice(2, 3));
      view.append(roadmapScreen("mac", covers[2]), roadmapScreen("tablet", covers[2]), roadmapScreen("phone", covers[2]));
      return view;
    },
  },
  {
    name: "Its own app for Windows",
    what: "The closest match on a PC: a separate app made with Windows' own tools, with the same music engine and the same look, that fits in there as the Swift one does on the Mac.",
    ideas: ["The media keys and the volume pop-up of Windows", "Straight to the Scarlett, as on the Mac", "The app as it is now can run there first, to see what is missing"],
    draw({ covers }) {
      const view = roadmapView("windows", covers.slice(4, 5));
      view.append(roadmapScreen("pc", covers[4] || covers[0]));
      return view;
    },
  },
];

function roadmapRow(step, mark, label, things) {
  const row = el("li", "road-step"), words = el("div", "road-words"), ideas = el("ul", "road-ideas");
  ideas.append(...step.ideas.map((idea) => el("li", "", idea)));
  words.append(el("p", "ma-label", label), el("h3", "", step.name), el("p", "body", step.what), el("p", "ma-label road-label", "Ideas"), ideas);
  if (step.needs) words.append(el("p", "ma-label road-label", "Needed from you"), el("p", "body", step.needs));
  row.append(el("span", "road-number", mark), words, step.draw(things));
  return row;
}

async function roadmapPlace(place, have) {
  // It only changes with the pages themselves.
  if (have && have[0]) return null;
  const things = await roadmapThings();
  const head = el("header", "road-head");
  head.append(el("h2", "road-top", "Roadmap"), el("p", "ma-data", `The next ${STEPS.length} things  //  as of ${ROADMAP_FROM}`));
  const list = el("ol", "road"), later = el("ul", "road is-later");
  list.append(...STEPS.map((step, at) => roadmapRow(step, at + 1, at ? `Step ${at + 1}` : "Next up", things)));
  later.append(...LATER.map((step) => roadmapRow(step, "+", "Later", things)));
  return { title: "Roadmap", nodes: [head, list, el("h2", "road-top road-later", "Down the road"), later, el("p", "small", "The drawings are ideas, not the finished thing. Want another order, or something else? Say so in Claude Code.")], empty: "", marks: ["roadmap"] };
}
