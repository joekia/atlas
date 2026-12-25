// The Fixes tab of the Inbox (inbox-page.js): what Library Doctor found wrong with the music that is here. An album with a song that ends
// too early, songs that are missing, the same album twice, and whatever else it comes upon, each with what can be done.
//
// What is wrong, what can be done about it and what is asked first is told by the Rust side (engine/src/fixes.rs): a key
// comes with its words, and what is sent back when it is pressed. Whatever was dealt with stays where it was, faded, with
// the way back, for as long as the page is open.
// Read after inbox.js.
"use strict";

// How many of the missing songs are named at first. A press shows the rest.
const FIX_NAMES = 4;

// Plays a song from somewhere in it. It goes into the queue as the next one and is gone to, so what was lined up stays.
async function playFrom(song, seconds) {
  if (current() && current().id === song.id) {
    if (isGoing()) return jumpTo(seconds);
    resumeAt = seconds;
    playSong(current());
    return drawBar();
  }
  if (current()) took(await tauri.core.invoke("queue_add", { songs: [song], next: true }));
  const answer = await (current() ? tauri.core.invoke("queue_jump", { at: queue.at + 1 }) : tauri.core.invoke("queue_play", { songs: [song], at: 0, from: null }));
  // The queue moves to it, and the player is told here where to start.
  took({ ...answer, then: "stay" });
  resumeAt = seconds;
  playSong(current());
  drawBar();
}

// A song something is wrong with: where in it, on a line as long as the song, and a key to hear the spot.
function fixSong(album, song, wrong) {
  const row = el("div", "fix-song"), words = el("div", "fix-song-words"), line = el("p", "small", song.words);
  const hear = album && song.from !== null && trayIcon("play", `Hear where it ${song.ends ? "ends" : "skips"} · ${song.title}`, async () => {
    hear.disabled = true;
    try {
      await playFrom(await tauri.core.invoke("fixes_song", { song: { album, disc: song.disc, track: song.track, title: song.title } }), song.from);
    } catch (why) {
      wrong(String(why));
    }
    hear.disabled = false;
  });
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

// The names of what is missing, the first few of them at first.
function fixNames(names) {
  const line = el("p", "small fix-names"), first = names.slice(0, names.length > FIX_NAMES + 1 ? FIX_NAMES : names.length);
  line.append(first.join(", "));
  if (first.length < names.length) {
    const more = press("link", () => line.replaceChildren(names.join(", ")));
    more.textContent = `and ${names.length - first.length} more`;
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

// One thing that is wrong with an album.
function fixWrong(one, wrong, keyFor, said) {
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
    songs.append(...wrong.songs.map((song) => fixSong(one.album, song, said)));
    part.append(songs);
  }
  keys.append(...wrong.keys.map((key) => keyFor(key, "", one.title)));
  if (wrong.keys.length) part.append(keys);
  return part;
}

// Something on the page that can be dealt with. `draw` puts what is said of it in its box, and does so again only when
// that is another. What a press came to stands under it, with Undo where there is one.
function fixItem(name, draw, presses) {
  const item = el("article", name), body = el("div", "fix-body"), foot = el("div", "fix-said"), words = el("p", "small");
  const undo = trayKey("Undo", () => presses.undo(item.one.key, undo));
  foot.append(words, undo);
  item.append(body, foot);
  const say = (what, wrong) => {
    tellText(words, what);
    words.classList.toggle("is-wrong", Boolean(wrong));
    foot.hidden = words.hidden && undo.hidden;
  };
  const keyFor = (key, look, title) => {
    const does = () => presses.key(item.one, key, made, say);
    let made;
    if (key.sign) made = trayIcon(key.sign, key.words, does, key.danger ? "is-danger" : "");
    else if (look === "link") made = press("link online-only", does);
    else made = trayKey(key.words, does, key.main ? "is-on" : "");
    if (look === "link" && !key.sign) made.textContent = key.words;
    nameKey(made, key.words, title);
    return made;
  };
  let drawn = "";
  item.tell = ({ went, gone, ...one }) => {
    const now = JSON.stringify(one);
    item.one = one;
    if (drawn !== now) {
      drawn = now;
      draw(item, body, one, keyFor, say);
    }
    item.classList.toggle("is-gone", Boolean(gone));
    body.inert = Boolean(gone);
    undo.hidden = !(went && went.undo);
    nameKey(undo, "Undo", one.title);
    say((went && went.said) || "", went && went.wrong);
  };
  return item;
}

// An album: lit by its cover, with each thing that is wrong with it.
function fixAlbum(item, body, one, keyFor, say) {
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
  body.replaceChildren(head, ...one.wrongs.map((wrong) => fixWrong(one, wrong, keyFor, (why) => say(why, true))), keys);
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

  const presses = {
    key: async (one, key, made, say) => {
      if (key.sure && !(await askSure(key.sure.question, key.sure.yes, key.sure.warning || undefined))) return;
      made.disabled = true;
      try {
        const answer = await fixTell(key.what);
        went.set(one.key, { ...answer, one });
        traySoon();
        draw();
      } catch (why) {
        say(String(why), true);
      }
      made.disabled = false;
    },
    // It is as it was, and shown as it was until Doctor tells of it again.
    undo: async (key, made) => {
      const was = went.get(key);
      made.disabled = true;
      try {
        await fixTell(was.undo);
        went.set(key, { one: was.one, back: true });
        traySoon();
      } catch (why) {
        went.set(key, { ...was, said: String(why), wrong: true });
      }
      made.disabled = false;
      draw();
    },
  };

  // The things of one list, in the order they had, with those that were dealt with where they were.
  const inOrder = (name, all) => {
    const here = new Map(all.map((one) => [one.key, one])), order = orders[name] || [];
    for (const [key, was] of went) if (order.includes(key) && !here.has(key)) here.set(key, { ...was.one, gone: !was.back });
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
    for (const [key, was] of went) if (was.back) went.delete(key);
    draw();
    root.check.disabled = Boolean(page.checking);
    tellText(wrong, page.wrong && !page.checking ? `The last look was not finished: ${page.wrong}` : "");
    const none = !page.albums.length && !page.copies.length && !page.parts.length && !went.size;
    tellText(nothing, none ? "Nothing needs a fix. Doctor plays every new song through at night, and what it finds stands here." : "");
    return page.checking ? page.checking : page.about.join("  //  ");
  };
  return root;
}
const fixTell = (what) => tauri.core.invoke("fixes_tell", { what });
