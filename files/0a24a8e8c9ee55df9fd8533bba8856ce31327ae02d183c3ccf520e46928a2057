// What there is to read about an album or an artist, on their page: three lines of it, and all of it on Read more.
//
// Atlas finds the texts (Apple Music's notes, and Wikipedia) and the Rust side keeps them. They come as plain
// words in blocks, and are only ever put on the page as words. Read after library.js, whose functions it uses
// once something is pressed.
"use strict";

// How long a page waits for its story before it is shown without. One that comes later slides open.
const STORY_WAIT = 400;

const slides = () => !matchMedia("(prefers-reduced-motion: reduce)").matches;

// One paragraph or row of a story. Words in italics are the names of records, mostly.
function storyLine(kind, runs) {
  const line = el(kind);
  for (const run of runs) {
    line.append(typeof run === "string" ? run : el("i", "", run.i));
  }
  return line;
}

// The blocks of a text as elements. Each part under a large heading is closed until it is pressed.
function storyBlocks(text) {
  const nodes = [];
  let into = nodes, list = null;
  for (const block of text) {
    if (!block.li) list = null;
    if (block.h2) {
      const part = el("details", "story-part"), head = el("summary");
      head.append(el("span", "", block.h2));
      part.append(head);
      nodes.push(part);
      into = { push: (node) => part.append(node) };
    } else if (block.h3) {
      into.push(el("h4", "", block.h3));
    } else if (block.li) {
      if (!list) into.push((list = el("ul")));
      list.append(storyLine("li", block.li));
    } else if (block.p) {
      into.push(storyLine("p", block.p));
    }
  }
  return nodes;
}

// Where a text is from. Wikipedia's may be shown by anyone who says so.
function storySource(part) {
  const wiki = part.by === "Wikipedia";
  return el("p", "ma-data story-by", wiki ? `From Wikipedia, “${part.page}”  //  CC BY-SA 4.0` : `From ${part.by}`);
}

// Changes what an element holds, and lets its height follow instead of jump.
function slide(box, change) {
  const from = box.offsetHeight;
  change();
  const to = box.offsetHeight;
  if (!slides() || from === to) return;
  box.classList.add("is-sliding");
  // A long text does not take longer to open than a short one.
  const moved = box.animate([{ height: `${from}px` }, { height: `${to}px` }], { duration: 260, easing: "cubic-bezier(.2, .7, .2, 1)" });
  moved.finished.catch(() => {}).then(() => box.classList.remove("is-sliding"));
}

// A story as a page shows it, or null when there is nothing to read.
function storyBox(story, what) {
  const parts = ((story && story.parts) || []).filter((part) => part.text && part.text.length);
  if (!parts.length) return null;
  const box = el("section", "story");
  box.setAttribute("aria-label", `About ${what}`);
  const words = el("div", "story-words");
  for (const part of parts) {
    const one = el("div", "story-from");
    one.append(...storyBlocks(part.text), storySource(part));
    words.append(one);
  }
  const more = press("ma-btn story-more", () => {
    const open = !box.classList.contains("is-open");
    // Closed from far down, the page goes back to where the text began.
    const top = box.getBoundingClientRect().top - scroller().getBoundingClientRect().top;
    slide(box, () => {
      box.classList.toggle("is-open", open);
      label();
    });
    if (!open && top < 0) scroller().scrollTop += top - 16;
  });
  const label = () => {
    const open = box.classList.contains("is-open");
    more.textContent = open ? "Read less" : "Read more";
    more.setAttribute("aria-expanded", open);
  };
  label();
  box.append(words);
  // A line or two is there whole, with nothing to press.
  const [text] = parts.map((part) => part.text);
  if (parts.length === 1 && text.length === 1 && storyLine("p", text[0].p || text[0].li || []).textContent.length < 200) {
    box.classList.add("is-open");
  } else {
    box.append(more);
  }
  return box;
}

// Puts a story on a page, in the place kept for it: at once when it is here in time, else sliding open.
async function storyPlace(asked, what, place) {
  let late = false;
  const put = asked.then((story) => {
    const box = storyBox(story, what);
    if (!box) return;
    place.replaceChildren(box);
    if (late && place.isConnected && slides()) {
      const height = place.offsetHeight;
      place.classList.add("is-sliding");
      const moved = place.animate([{ height: "0px", opacity: 0 }, { height: `${height}px`, opacity: 1 }], { duration: 320, easing: "cubic-bezier(.2, .7, .2, 1)" });
      moved.finished.catch(() => {}).then(() => place.classList.remove("is-sliding"));
    }
  }, (why) => note(`What there is to read about ${what}: ${why}`));
  await Promise.race([put, new Promise((done) => setTimeout(done, STORY_WAIT))]);
  late = true;
}

// The facts of an artist: since when, and from where.
function storyFacts(story) {
  const { since, group, from } = (story && story.facts) || {};
  return [since && `${group ? "Formed" : "Born"} ${since}`, from].filter(Boolean).join("  //  ");
}
