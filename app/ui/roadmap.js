// The Roadmap: the next five things that are built for this app, in their order, each with a small drawing of
// what it could be. The words are kept here, in STEPS: a change to them reaches the app as pages do, without a
// new app.
//
// Nothing in the drawings works yet, and they don't pretend to. The covers and names in them are ones that are
// loved, when there are any. Read after app.js and before library.js.
"use strict";

const ROADMAP_FROM = "December 22, 2026";

// What the drawings are made with: covers of loved songs, and names of loved artists.
async function roadmapThings() {
  try {
    const { songs, albums, artists } = (await tauri.core.invoke("favorites", { have: null })).page;
    const covers = [...new Set([...songs, ...albums].map((one) => one.cover).filter(Boolean))];
    return { covers, names: [...new Set([...artists.map((one) => one.name), ...songs.map((one) => one.artist)].filter(Boolean))], song: songs[0] };
  } catch (unused) {
    return { covers: [], names: [] };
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
    name: "Your own picks",
    what: "Choose how each artist looks. A menu on the artist's page sets the font, the logo and the background, and your choice is kept.",
    ideas: ["Add a font or a logo file of your own", "Background from their video, a photo, one cover, or only colours", "One press puts everything back"],
    needs: "Your first few artists, and any font or logo files you have for them.",
    // One name in three letterings, one after the other, and the menu that would change it.
    draw({ covers, names }) {
      const view = roadmapView("picks", covers.slice(0, 1));
      const name = names[0] || "Your artist";
      const looks = el("div", "road-looks");
      for (const look of ["one", "two", "three"]) {
        const words = el("span", `road-name is-${look}`, name);
        words.style.setProperty("--letters", Math.max(6, letters(name)));
        looks.append(words);
      }
      const menu = el("div", "road-menu");
      menu.append(...["Font", "Logo", "Background"].map((word) => el("span", "", word)));
      view.append(menu, looks);
      return view;
    },
  },
  {
    name: "Now playing, dressed",
    what: "The Now playing screen gets the look of the artist's page: their lettering, their logo, and the colours of the cover over the whole window.",
    ideas: ["The song's title in the artist's own font", "Their video behind it, if you want it", "It follows what you chose in Your own picks"],
    draw({ covers, names, song }) {
      const view = roadmapView("now", covers.slice(0, 1));
      const words = el("div", "road-now-words");
      const title = el("span", "road-title", (song && song.title) || "Your song");
      title.style.setProperty("--letters", Math.max(7, letters(title.textContent)));
      words.append(title, el("span", "ma-data", (song && song.artist) || names[0] || "Your artist"), el("span", "road-line"));
      view.append(coverImage(covers[0]), words);
      return view;
    },
  },
  {
    name: "Word-by-word lyrics",
    what: "Each word lights up as it's sung, when the lyrics have a time for every word. The others stay line by line, as now.",
    ideas: ["Press a word to jump to it", "Backing vocals smaller, beside the lead", "Large letters for singing along"],
    draw({ covers }) {
      const view = roadmapView("words", covers.slice(1, 2));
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
      const view = roadmapView("wish", covers.slice(3, 6));
      for (const [word, state] of [["Out Friday", "new"], ["Wanted", "want"], ["On its way", "way"]]) {
        const one = el("div", `road-sleeve is-${state}`);
        one.append(el("span", "road-blank"), el("span", "ma-data", word));
        view.append(one);
      }
      return view;
    },
  },
];

async function roadmapPlace(place, have) {
  // It only changes with the pages themselves.
  if (have && have[0]) return null;
  const things = await roadmapThings();
  const head = el("header", "road-head");
  head.append(el("h2", "road-top", "Roadmap"), el("p", "ma-data", `The next ${STEPS.length} things  //  as of ${ROADMAP_FROM}`));
  const list = el("ol", "road");
  STEPS.forEach((step, at) => {
    const row = el("li", "road-step");
    const words = el("div", "road-words");
    const ideas = el("ul", "road-ideas");
    ideas.append(...step.ideas.map((idea) => el("li", "", idea)));
    words.append(el("p", "ma-label", at ? `Step ${at + 1}` : "Next up"), el("h3", "", step.name), el("p", "body", step.what), el("p", "ma-label road-label", "Ideas"), ideas);
    if (step.needs) words.append(el("p", "ma-label road-label", "Needed from you"), el("p", "body", step.needs));
    row.append(el("span", "road-number", at + 1), words, step.draw(things));
    list.append(row);
  });
  return { title: "Roadmap", nodes: [head, list, el("p", "small", "The drawings are ideas, not the finished thing. Want another order, or something else? Say so in Claude Code.")], empty: "", marks: ["roadmap"] };
}
