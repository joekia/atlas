// The Fixes tab of the Inbox (inbox-page.js): what Library Doctor found wrong with the music that is here. An album with a song that ends
// too early, songs that are missing, the same album twice, and whatever else it comes upon, each with what can be done.
//
// What is wrong, what can be done about it and what is asked first is told by the Rust side (engine/src/fixes.rs): a key
// comes with its words, and what is sent back when it is pressed. Whatever was dealt with stays where it was, faded, with
// the way back, for as long as the page is open. What Doctor refused stands there until the next press.
// Read after inbox.js.
"use strict";

// How many of the missing songs are named at first, and how many copies of a song. A press shows the rest.
const FIX_NAMES = 4, FIX_COPIES = 4;

// The key to hear a song of an album from a moment in it, or the new file (`file`) that may take its place.
function fixHear(words, album, song, from, wrong, file = null) {
  const hear = trayIcon("play", words, async () => {
    hear.disabled = true;
    wrong("");
    const mine = (playsAsked += 1);
    try {
      const found = await tauri.core.invoke("fixes_song", { song: { album, disc: song.disc, track: song.track, title: song.title, ...(file && { new: file }) } });
      // Not when something else was asked to play meanwhile.
      if (mine === playsAsked) {
        farBack();
        took(await tauri.core.invoke("queue_hear", { song: found, seconds: from }));
      }
    } catch (why) {
      wrong(String(why));
    }
    hear.disabled = false;
  });
  return hear;
}

// A song something is wrong with: where in it, on a line as long as the song, and a key to hear the spot.
function fixSong(album, song, wrong) {
  const row = el("div", "fix-song"), words = el("div", "fix-song-words"), line = el("p", "small", song.words);
  const hear = album && song.from !== null && fixHear(`Hear where it ${song.ends ? "ends" : "skips"} · ${song.title}`, album, song, song.from, wrong);
  words.append(el("p", "fix-song-title", song.title || "No title"), line);
  line.hidden = !song.words;
  row.append(el("span", "ma-data", song.track || ""), words, hear || el("span"));
  if (song.spot !== null) {
    const bar = el("span", "fix-bar");
    bar.classList.toggle("is-end", song.ends);
    // What is missing at the very end is still to be seen.
    bar.style.setProperty("--spot", Math.min(song.spot, 0.985));
    row.append(bar);
  }
  return row;
}

// What can be done about one song by itself, and how far that is: search, get, hear both, put it in (engine/src/repair.rs).
// It is drawn by itself: while a file comes, nothing else on the card does.
function fixRepair(album, song, keyFor, wrong) {
  const box = el("div", "fix-repair");
  let drawn = "", all = false;
  const copyRow = (copy) => {
    const row = el("div", "fix-found"), words = el("div", "fix-song-words");
    words.title = `${copy.title}\n${copy.words}`;
    words.append(el("p", "fix-song-title", copy.title), el("p", "ma-data", copy.words));
    row.append(el("span", "fix-time", copy.time), words, ...copy.keys.map((key) => keyFor(key, "", `${song.title}, ${copy.title}, ${copy.words}`)));
    return row;
  };
  const hearRow = (one, now) => {
    const row = el("div", "fix-both"), bar = el("span", "fix-bar is-end");
    bar.style.setProperty("--spot", one.far);
    row.append(el("span", "ma-data", one.name), bar, el("span", "ma-data", one.time));
    if (album) row.append(fixHear(`Hear ${one.new ? "the new one" : "yours"} from the same moment · ${song.title}`, album, now, one.from, wrong, one.new));
    return row;
  };
  const draw = (now) => {
    const { state, words, note, far, copies, hear, keys } = now.repair, parts = [], foot = el("div", "tray-keys");
    box.dataset.state = state;
    if (words) parts.push(el("p", "small", words));
    if (far !== null) {
      const bar = el("span", "fix-bar is-end is-have");
      bar.style.setProperty("--spot", far);
      parts.push(bar);
    }
    const first = all ? copies : copies.slice(0, FIX_COPIES);
    if (first.length) {
      const list = el("div", "fix-founds");
      list.append(...first.map(copyRow));
      parts.push(list);
    }
    if (first.length < copies.length) {
      const more = press("link", () => {
        all = true;
        draw(now);
      }, `and ${copies.length - first.length} more`);
      parts.push(more);
    }
    parts.push(...hear.map((one) => hearRow(one, now)));
    if (note) parts.push(el("p", "small", note));
    foot.append(...keys.map((key) => keyFor(key, "", song.title)));
    if (keys.length) parts.push(foot);
    box.replaceChildren(...parts);
  };
  box.tell = (now) => {
    const what = JSON.stringify(now.repair);
    if (what !== drawn) draw(now);
    drawn = what;
  };
  return box;
}

// The names of what is missing, the first few of them at first.
function fixNames(names) {
  const line = el("p", "small fix-names"), first = names.slice(0, names.length > FIX_NAMES + 1 ? FIX_NAMES : names.length);
  line.append(first.join(", "));
  if (first.length < names.length) {
    const more = press("link", () => line.replaceChildren(names.join(", ")), `and ${names.length - first.length} more`);
    line.append(" ", more);
  }
  return line;
}

// How much of an album is here: a square for each of its songs where it is known which ones, or else a line.
function fixHave(wrong) {
  if (!wrong.squares) {
    const bar = el("span", "fix-bar is-end is-have");
    bar.style.setProperty("--spot", wrong.far);
    return bar;
  }
  const all = el("div", "fix-squares");
  all.setAttribute("aria-hidden", "true");
  all.append(...wrong.squares.map((here, at) => {
    const one = el("i", here ? "is-here" : "");
    one.title = `${at + 1} is ${here ? "here" : "missing"}`;
    return one;
  }));
  return all;
}

// One thing that is wrong with an album. What repairs its songs goes into `repairs`, by the song.
function fixWrong(one, wrong, keyFor, said, repairs) {
  const part = el("section", "fix-wrong"), head = el("div", "fix-wrong-head"), keys = el("div", "tray-keys");
  part.dataset.kind = wrong.kind;
  head.append(el("p", "tray-state ma-label", wrong.words));
  if (wrong.fine) head.append(keyFor(wrong.fine, "link", `${wrong.words} on ${one.title}`));
  part.append(head);
  if (wrong.note) part.append(el("p", "small", wrong.note));
  if (wrong.quote) part.append(el("p", "fix-quote", wrong.quote));
  if (wrong.far !== undefined) part.append(fixHave(wrong));
  if (wrong.names && wrong.names.length) part.append(fixNames(wrong.names));
  if (wrong.songs && wrong.songs.length) {
    const songs = el("div", "fix-songs");
    for (const song of wrong.songs) {
      const row = fixSong(one.album, song, said);
      if (song.repair) {
        const steps = fixRepair(one.album, song, keyFor, said);
        row.append(steps);
        repairs.set(song.id, steps);
      }
      songs.append(row);
    }
    part.append(songs);
  }
  keys.append(...wrong.keys.map((key) => keyFor(key, "", one.title)));
  if (wrong.keys.length) part.append(keys);
  return part;
}

// Something on the page that can be dealt with. `draw` puts what is said of it in its box, and does so again only when
// that is another. What was done and can be undone stands under it, the last of it with Undo, and then what the last press
// came to where that is something else.
function fixItem(name, draw, presses) {
  const item = el("article", name), body = el("div", "fix-body"), foot = el("div", "fix-said"), words = el("p", "small"), under = el("div", "fix-said"), last = el("p", "small");
  const undo = trayKey("Undo", () => presses.undo(item.one.key, undo));
  foot.append(words, undo);
  under.append(last);
  item.append(body, foot, under);
  const say = (line, what, wrong) => {
    tellText(line, what);
    line.classList.toggle("is-wrong", wrong);
  };
  const keyFor = (key, look, title) => {
    const does = () => presses.key(item.one, key, made);
    let made;
    if (key.sign) made = trayIcon(key.sign, key.words, does, key.danger ? "is-danger" : "");
    else if (look === "link") made = press("link online-only", does);
    else made = trayKey(key.words, does, key.main ? "is-on" : "");
    if (look === "link" && !key.sign) made.textContent = key.words;
    nameKey(made, key.words, title);
    return made;
  };
  let drawn = "";
  item.repairs = new Map();
  item.tell = ({ went, gone, ...one }) => {
    const now = JSON.stringify(one, (name, value) => (name === "repair" ? Boolean(value) : value));
    item.one = one;
    if (drawn !== now) {
      drawn = now;
      item.repairs.clear();
      draw(item, body, one, keyFor, (why) => presses.wrong(item.one, why));
    }
    if (item.repairs.size) for (const song of one.wrongs.flatMap((wrong) => wrong.songs || [])) item.repairs.get(song.id)?.tell(song);
    item.classList.toggle("is-gone", Boolean(gone));
    body.inert = Boolean(gone);
    const { done, said, wrong } = went || { done: [], said: "", wrong: false }, back = done.at(-1);
    undo.hidden = !back;
    nameKey(undo, "Undo", one.title);
    say(words, back ? back.said : said, !back && wrong);
    say(last, back ? said : "", Boolean(back) && wrong);
    foot.hidden = words.hidden && undo.hidden;
    under.hidden = last.hidden;
  };
  return item;
}

// An album: lit by its cover, with each thing that is wrong with it.
function fixAlbum(item, body, one, keyFor, wrong) {
  const head = el("div", "fix-head"), words = el("div", "tray-words"), keys = el("div", "tray-keys"), look = () => go({ kind: "album", id: one.album });
  const cover = one.album ? press("tray-cover", look) : el("div", "tray-cover");
  cover.append(fixSleeve(one));
  if (one.album) {
    cover.tabIndex = -1;
    cover.setAttribute("aria-hidden", "true");
  }
  const title = one.album ? press("tray-title", look) : el("p", "tray-title");
  title.textContent = one.title;
  words.append(title, el("p", "tray-artist", one.artist), el("p", "ma-data", one.facts));
  if (one.wanted) words.append(el("p", "tray-state ma-label", "A clean copy is on your wishlist"));
  head.append(cover, words);
  keys.append(...one.keys.map((key) => keyFor(key, "", one.title)));
  body.replaceChildren(head, ...one.wrongs.map((each) => fixWrong(one, each, keyFor, wrong, item.repairs)), keys);
  item.classList.toggle("is-wanted", one.wanted);
  if (item.lit !== one.cover) {
    item.lit = one.cover;
    item.querySelector(":scope > .box-light")?.remove();
    if (one.cover) boxLight(item, [one.cover]);
  }
}

const fixSleeve = (one) => {
  const box = el("span", "wish-sleeve");
  box.append(one.cover ? coverImage(one.cover, 0, one.album) : el("span", "wish-bare", one.title));
  return box;
};

// An album that is here more than once: its copies beside each other.
function fixCopies(item, body, one, keyFor) {
  const head = el("div", "fix-wrong-head"), names = el("div", "tray-load-words"), box = el("div", "fix-copies-box");
  names.append(el("p", "tray-title", one.title), el("p", "tray-artist", one.artist));
  head.append(names, ...one.keys.map((key) => keyFor(key, "", one.title)));
  box.append(...one.copies.map((copy) => {
    const part = el("section", "fix-copy"), words = el("div", "tray-words"), keys = el("div", "tray-keys");
    const cover = el("div", "tray-cover");
    cover.append(fixSleeve({ ...copy, title: one.title }));
    if (copy.pick) words.append(el("p", "tray-state ma-label", "Doctor would keep this one"));
    words.append(el("p", "fix-song-title", copy.facts), el("p", "small", copy.note), el("p", "ma-data", copy.folder));
    keys.append(...copy.keys.map((key) => keyFor(key, "", copy.facts)));
    part.append(cover, words, keys);
    return part;
  }));
  body.replaceChildren(head, box);
}

// Anything else: a line, and under it one for each copy or file it is about.
function fixRow(item, body, one, keyFor) {
  const head = el("div", "fix-row-line"), words = el("div", "tray-load-words"), keys = el("div", "tray-keys");
  words.append(el("p", "tray-load-title", one.title), el("p", "ma-data", one.words));
  keys.append(...one.keys.map((key) => keyFor(key, "", one.title)));
  head.append(words, keys);
  const lines = one.lines.map((line) => {
    const row = el("div", "fix-row-line is-under"), its = el("div", "tray-keys");
    its.append(...line.keys.map((key) => keyFor(key, "", `${one.title}, ${line.words}`)));
    row.append(el("p", "small", line.words), its);
    return row;
  });
  body.replaceChildren(head, ...lines);
}

// All of it. `tell` gives it what is known now, and hands back what is said at the top of the page. `check` is the key that
// has Doctor look through everything now.
function fixesPanel() {
  const root = el("div", "tray-panel fixes"), nothing = el("p", "body tray-nothing", "Asking Library Doctor."), wrong = el("p", "small is-wrong"), box = el("div", "fix-albums");
  const albums = trayPart("fix-list", "Need a fix"), copies = trayPart("fix-twins", "Here twice"), others = el("div", "tray-panel"), out = trayPart("fix-outs", "Taken out of the library");
  const parts = new Map(), went = new Map(), orders = {};
  let page = null;
  const unfold = trayKey("Show", () => {
    out.box.hidden = !out.box.hidden;
    unfold.textContent = out.box.hidden ? "Show" : "Hide";
    unfold.setAttribute("aria-expanded", String(!out.box.hidden));
  });
  unfold.setAttribute("aria-expanded", "false");
  out.box.hidden = true;
  out.keys.append(unfold);
  albums.head.remove();
  albums.box.append(box);
  tellText(wrong, "");
  root.append(wrong, nothing, albums.part, copies.part, others, out.part);

  // What the presses on something came to, and how it was then (`one`): what can be undone (`done`), and what was said last.
  // With `dealt` something was done. Only then it stays, faded, once Doctor does not tell of it any more.
  const tells = (one, more) => {
    went.set(one.key, { done: [], said: "", wrong: false, ...went.get(one.key), one, back: false, ...more });
    draw();
  };
  const presses = {
    key: async (one, key, made) => {
      if (key.sure && !(await askSure(key.sure.question, key.sure.yes, key.sure.warning || undefined))) return;
      made.disabled = true;
      try {
        const { said, undo } = await fixTell(key.what), { done } = went.get(one.key) || { done: [] };
        tells(one, { dealt: true, wrong: false, ...(undo ? { done: [...done, { said, undo }], said: "" } : { said }) });
        traySoon();
      } catch (why) {
        tells(one, { said: String(why), wrong: true });
      }
      made.disabled = false;
    },
    // It is as it was, and shown as it was until Doctor tells of it again.
    undo: async (key, made) => {
      const { one, done } = went.get(key), last = done.at(-1);
      made.disabled = true;
      try {
        await fixTell(last.undo);
        tells(one, { done: went.get(key).done.filter((each) => each !== last), said: "", wrong: false, back: true });
        traySoon();
      } catch (why) {
        tells(one, { said: String(why), wrong: true });
      }
      made.disabled = false;
    },
    // What else went wrong on it, and nothing once it is tried again.
    wrong: (one, why) => {
      if (why || went.get(one.key)?.wrong) tells(one, { said: why, wrong: Boolean(why) });
    },
  };

  // The things of one list, in the order they had, with those that were dealt with where they were.
  const inOrder = (name, all) => {
    const here = new Map(all.map((one) => [one.key, one])), order = orders[name] || [];
    for (const [key, was] of went) if (was.dealt && order.includes(key) && !here.has(key)) here.set(key, { ...was.one, gone: !was.back });
    const place = (key) => (order.includes(key) ? order.indexOf(key) : order.length);
    const rows = [...here.values()].sort((a, b) => place(a.key) - place(b.key));
    orders[name] = rows.map((one) => one.key);
    return rows.map((one) => ({ ...one, went: went.get(one.key) }));
  };
  const fill = (name, part, where, all, look, how) => {
    const rows = inOrder(name, all);
    part.part.hidden = !rows.length;
    part.count.textContent = all.length || "";
    keepRows(where, rows, (one) => one.key, () => fixItem(look, how, presses));
  };
  const draw = () => {
    fill("albums", albums, box, page.albums, "fix-card", fixAlbum);
    fill("copies", copies, copies.box, page.copies, "fix-copies", fixCopies);
    const names = new Set([...parts.keys(), ...page.parts.map((one) => one.name)]);
    for (const name of names) {
      const now = page.parts.find((one) => one.name === name) || { rows: [], keys: [], count: 0 };
      if (!parts.has(name)) {
        const made = trayPart(`fix-${name}`, now.title);
        made.head.after(el("p", "small fix-about", now.about));
        made.said = el("p", "small");
        tellText(made.said, "");
        made.box.before(made.said);
        parts.set(name, made);
        others.append(made.part);
      }
      const part = parts.get(name);
      fill(name, part, part.box, now.rows, "fix-row", fixRow);
      if (now.count) part.count.textContent = now.count;
      // A key that is at work stays the one it is.
      const keys = JSON.stringify(now.keys);
      if (part.drawn === keys || part.keys.querySelector(":disabled")) continue;
      part.drawn = keys;
      part.keys.replaceChildren(...now.keys.map((key) => {
        const made = trayKey(key.words, async () => {
          if (!key.sure || (await askSure(key.sure.question, key.sure.yes, key.sure.warning || undefined))) trayDoes(made, part.said, () => fixTell(key.what));
        });
        return made;
      }));
    }
    others.hidden = [...parts.values()].every((part) => part.part.hidden);
    out.part.hidden = !page.out.length;
    out.count.textContent = page.out.length || "";
    keepRows(out.box, page.out, (one) => one.id, trayOut, true);
  };

  root.check = trayKey("Look now", async () => {
    root.check.disabled = true;
    try {
      await fixTell(page ? page.check.what : { act: "check" });
      tellText(wrong, "");
      traySoon();
    } catch (why) {
      tellText(wrong, String(why));
      root.check.disabled = false;
    }
  }, "fix-check");
  root.check.title = "Has Doctor look through the whole library now. It plays only what it has not played before.";
  root.tell = (now) => {
    page = now;
    for (const [key, was] of went) {
      if (was.back && !was.done.length) went.delete(key);
      was.back = false;
    }
    draw();
    root.check.disabled = Boolean(page.checking);
    tellText(wrong, page.wrong && !page.checking ? `The last look was not finished: ${page.wrong}` : "");
    const none = !page.albums.length && !page.copies.length && !page.parts.length && ![...went.values()].some((was) => was.dealt);
    tellText(nothing, none ? "Nothing needs a fix. Doctor plays every new song through at night, and what it finds stands here." : "");
    return page.checking ? page.checking : page.about.join("  //  ");
  };
  return root;
}
const fixTell = (what) => tauri.core.invoke("fixes_tell", { what });
