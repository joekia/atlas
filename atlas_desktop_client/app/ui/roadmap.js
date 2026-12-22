// The Roadmap: the next things that are built for this app, in their order, each with a small drawing of
// what it could be, and what comes long after them. The words are kept here, in STEPS and LATER: a change to them reaches the app as pages do, without a
// new app.
//
// Nothing in the drawings works yet, and they don't pretend to. The covers and names in them are ones that are
// loved, when there are any. Read after app.js and before library.js.
"use strict";

const ROADMAP_FROM = "December 22, 2026";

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
    name: "Word-by-word lyrics",
    what: "Each word lights up as it's sung, when the lyrics have a time for every word. The others stay line by line, as now.",
    ideas: ["Lines further off grow faint and soft, as in your recording", "Press a word to jump to it", "Backing vocals smaller, beside the lead"],
    draw({ covers }) {
      const view = roadmapView("words", covers.slice(3, 4));
      const lines = [["Every", "line", "waits"], ["until", "each", "word", "is", "sung"], ["then", "it", "lights", "up"]];
      lines.forEach((line, at) => {
        const row = el("p", "road-sung");
        line.forEach((word, n) => {
          const one = el("span", at === 1 ? "is-sung-now" : "", word);
          one.style.setProperty("--at", n);
          row.append(one, " ");
        });
        view.append(row);
      });
      return view;
    },
  },
  {
    name: "Covers that move",
    what: "Some of your albums have an animated cover, and Atlas on the web shows it already. Here it moves on Now playing and on the album's page.",
    ideas: ["One moves at a time, the others stay still", "It stands still while the music is paused", "The still cover is there first, so nothing waits for it"],
    draw({ covers }) {
      const view = roadmapView("moving", covers.slice(0, 1));
      for (const at of [1, 0, 2]) {
        const one = el("div", "road-frame");
        one.append(coverImage(covers[at]));
        view.append(one);
      }
      return view;
    },
  },
  {
    name: "Your months",
    what: "A playlist for every month. This month's stands open with its songs, and the older ones lie side by side under it, small, so the other playlists keep their room.",
    ideas: ["No playlist for this month yet? One press makes it", "Under its songs: what you played most this month, each with a plus to add it", "Every older month with its cover at the left and its name at the right"],
    draw({ covers, songs }) {
      const view = roadmapView("months", covers.slice(5, 6));
      const day = new Date();
      const month = (back) => new Date(day.getFullYear(), day.getMonth() - back, 1).toLocaleString("en", { month: "long" });
      const now = el("div", "road-month"), rows = el("div", "road-month-rows");
      now.append(coverImage(covers[4] || covers[0]), rows);
      rows.append(el("b", "", month(0)));
      for (const at of [0, 1]) rows.append(el("span", "", (songs[at] && songs[at].title) || "A song of yours"));
      const more = el("span", "road-more", (songs[2] && songs[2].title) || "Played a lot this month");
      more.append(el("i", "", "+"));
      rows.append(more);
      const older = el("div", "road-older");
      for (const back of [1, 2, 3]) {
        const one = el("div", "road-old");
        one.append(coverImage(covers[back]), el("span", "", month(back)));
        older.append(one);
      }
      view.append(now, older);
      return view;
    },
  },
  {
    name: "A new look for the queue",
    what: "The list on the right, drawn again: with covers, what comes next in large, and in the colours of the song that's playing.",
    ideas: ["The song that plays on its own at the top, the rest under it with their covers", "Where they come from and how far in you are: \"from Late night, 4 of 37\"", "How long is left, and the time it will be when it ends", "Drag a song to another place", "A sleep timer"],
    draw({ covers, songs }) {
      const view = roadmapView("queue", covers.slice(1, 2));
      const line = (song, cover, className) => {
        const row = el("div", className);
        const words = el("span", "road-row-words");
        words.append(el("b", "", (song && song.title) || "A song of yours"), el("span", "", (song && song.artist) || "Its artist"));
        row.append(coverImage((song && song.cover) || cover), words);
        return row;
      };
      const rows = el("div", "road-rows");
      rows.append(...[1, 2, 3, 4].map((at) => line(songs[at], covers[at], "road-row")));
      view.append(line(songs[0], covers[0], "road-next"), rows);
      return view;
    },
  },
  {
    name: "Photos of your artists",
    what: "The Artists tab with a photo of everyone on it, where it has a list of names now.",
    ideas: ["The photos their own pages have already", "A picture you picked yourself comes first", "Photos or the plain list, as you like"],
    draw({ covers, songs }) {
      const view = roadmapView("artists", covers.slice(6, 7).length ? covers.slice(6, 7) : covers.slice(0, 1));
      const names = [...new Set(songs.map((song) => song.artist).filter(Boolean))];
      for (const at of [0, 1, 2, 3, 4, 5]) {
        const one = el("div", "road-artist"), photo = el("span", "road-photo");
        photo.innerHTML = `<svg viewBox="0 0 14 14">${SIGNS.artists}</svg>`;
        one.append(photo, el("span", "", names[at] || "An artist of yours"));
        view.append(one);
      }
      return view;
    },
  },
  {
    name: "Who made this song",
    what: "The people behind the song that's playing: who wrote it, produced it and played on it, from Atlas on the web.",
    ideas: ["Press a name to see everything of theirs you have", "How two artists are connected", "Credits beside the lyrics"],
    draw({ covers }) {
      const view = roadmapView("people", covers.slice(2, 3));
      const web = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      web.setAttribute("viewBox", "0 0 320 190");
      const people = [["Writer", 58, 44], ["Producer", 256, 38], ["Drums", 276, 142], ["Guest vocals", 60, 150], ["Strings", 160, 20]];
      people.forEach(([, x, y], at) => {
        const line = document.createElementNS("http://www.w3.org/2000/svg", "path");
        line.setAttribute("d", `M160 95 ${x} ${y}`);
        line.setAttribute("pathLength", "1");
        line.style.setProperty("--at", at);
        web.append(line);
      });
      view.append(web);
      for (const [word, x, y] of people) {
        const one = el("span", "road-person", word);
        one.style.left = `${(x / 320) * 100}%`;
        one.style.top = `${(y / 190) * 100}%`;
        view.append(one);
      }
      view.append(coverImage(covers[2] || covers[0]));
      return view;
    },
  },
  {
    name: "Wishlist and new releases",
    what: "What your artists have coming out, and the albums you want, as on Atlas on the web.",
    ideas: ["New albums by your artists, with the day they come out", "Want an album from its artist's page", "See when something you wanted has arrived"],
    // Sleeves with nothing on them: which albums these will be is not known yet.
    draw({ covers }) {
      const view = roadmapView("wish", covers.slice(4, 7));
      for (const [word, state] of [["Out Friday", "new"], ["Wanted", "want"], ["On its way", "way"]]) {
        const one = el("div", `road-sleeve is-${state}`);
        one.append(el("span", "road-blank"), el("span", "ma-data", word));
        view.append(one);
      }
      return view;
    },
  },
  {
    name: "History and stats",
    what: "Everything you listened to, day by day, and what you play most, as on Atlas on the web.",
    ideas: ["A calendar with a square for every day", "Search by date and time, like \"last summer at night\"", "Top artists, albums and songs for any stretch of time"],
    // Half a year of days, each as bright as a made-up day of listening.
    draw({ covers }) {
      const view = roadmapView("days", covers.slice(7, 8));
      const days = el("div", "road-days");
      for (let at = 0; at < 26 * 7; at += 1) {
        const day = el("span");
        const much = (Math.sin(at * 1.7) + Math.sin(at * 0.37) + Math.sin(at * 5.3)) / 3;
        day.style.setProperty("--much", Math.max(0.1, 0.45 + 0.6 * much).toFixed(2));
        day.style.setProperty("--at", Math.floor(at / 7));
        days.append(day);
      }
      view.append(days);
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
