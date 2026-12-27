// The editor of smart playlists: rules in place of songs. Navidrome keeps the rules and fills the playlist by itself, in
// every player. What a rule can be about, what it means and which songs fit it is the Rust side's to say
// (engine/src/rules.rs). The page looks like a playlist's: its name is typed where a playlist has it, and the songs that
// fit stand under the rules and change with them.
//
// Read after edit.js and vibe.js, and before library.js, whose functions it uses once things are pressed.
"use strict";

// To start from, while there is no rule yet: the words, the rules as [field, way, ...values], the order, how many songs.
const SMART_TRIES = [
  ["Loved, from the 90s, not played in a year", [["loved", "yes"], ["year", "intherange", "1990", "1999"], ["lastplayed", "notinthelast", "1", "years"]], "random", ""],
  ["Added in the last month", [["dateadded", "inthelast", "1", "months"]], "-dateadded", ""],
  ["Never played", [["playcount", "is", "0"]], "random", "100"],
  ["The fifty I play most", [["playcount", "gt", "0"]], "-playcount", "50"],
  ["Fast ones, for running", [["bpm", "intherange", "160", "190"]], "random", "75"],
];
const SMART_UNITS = { bpm: "BPM", duration: "min", playcount: "plays" };
const SMART_SUCH = { year: ["1990", "1999"], bpm: ["120", "150"], duration: ["3:30", "5"], playcount: ["10", "50"] };
// What is asked for again when the connection is back: the page on show, while it has no answer.
let smartWaits = null;

async function smartPlace(place, have) {
  if (have) {
    // The rules stay as they are. Only what could not be asked for is asked for now.
    if (smartWaits && smartWaits.place === place) smartWaits.ask();
    return null;
  }
  if (!place.draft) {
    const { name, draft, was, offered } = await tauri.core.invoke("rules_open", { id: place.id || null });
    Object.assign(place, { name, draft, was, offered });
  }
  const head = el("div", "album-head release vibe smart"), light = sleeveLight("smart", head);
  return { title: "Smart playlist", nodes: [light, head, ...smartPage(place, head, light)], empty: "", marks: ["smart"] };
}

function smartSign() {
  const box = el("div", "vibe-sign");
  box.innerHTML = `<svg viewBox="0 0 14 14" aria-hidden="true">${SIGNS.sift}</svg>`;
  return box;
}

// A list to choose one thing from: [id, words].
function smartPick(label, options, value, act) {
  const pick = el("select", "smart-pick");
  pick.setAttribute("aria-label", label);
  pick.append(...options.map(([id, words]) => new Option(words, id)));
  pick.value = value;
  pick.addEventListener("change", () => act(pick.value));
  return pick;
}

function smartField(label, value, such, act) {
  const field = el("input", "field smart-number");
  field.type = "text";
  field.autocomplete = "off";
  field.spellcheck = false;
  field.placeholder = such;
  field.value = value;
  field.setAttribute("aria-label", label);
  field.addEventListener("input", () => act(field.value.trim()));
  return field;
}

// Fills the head, and hands back what stands under it.
function smartPage(place, head, light) {
  const { draft, offered } = place, fields = new Map(offered.groups.flatMap((group) => group.fields).map((field) => [field.id, field]));
  const cover = el("div", "vibe-cover"), about = el("div", "about"), facts = el("p", "ma-data"), told = el("div", "vibe-told");
  const rules = el("section", "smart-rules"), rows = el("div", "smart-list"), body = el("div", "vibe-body"), count = el("p", "ma-label"), tracks = el("div", "tracks");
  let songs = [], asked = 0, timer = 0, called = "";

  const tell = (words, wrong) => told.replaceChildren(...(words ? [el("p", wrong ? "small is-wrong" : "small", words)] : []));
  const from = () => (place.id ? { kind: "playlist", id: place.id, name: place.name, cover: songs[0].cover } : null);

  // Asks which songs fit now.
  const ask = async () => {
    const mine = (asked += 1);
    smartWaits = { place, ask };
    if (!lineUp) {
      tell("Navidrome can't be reached. The songs come once it can.", false);
      return;
    }
    body.classList.add("is-asking");
    if (!songs.length) tell("Going through your songs…", false);
    try {
      const got = await tauri.core.invoke("rules_try", { draft });
      if (mine !== asked) return;
      smartWaits = null;
      draw(got);
    } catch (why) {
      if (mine !== asked) return;
      tell(String(why), true);
      note(`rules: trying them FAILED. ${why}`);
    } finally {
      if (mine === asked) body.classList.remove("is-asking");
    }
  };
  const changed = () => {
    said("library-said", "", false);
    clearTimeout(timer);
    timer = setTimeout(ask, 180);
    tries.hidden = draft.rules.length > 0;
    which.hidden = draft.rules.length < 2;
    order.hidden = !draft.rules.length;
  };

  const draw = (got) => {
    const had = songs.length;
    songs = got.songs;
    called = got.name;
    nameDrawn();
    for (const [at, row] of [...rows.children].entries()) {
      const wrong = got.wrong.find((one) => one.at === at);
      row.classList.toggle("is-open", got.open.includes(at));
      row.querySelector(".smart-wrong").textContent = wrong ? wrong.why : "";
    }
    const most = got.wrong.find((one) => one.at === null);
    tell(most ? most.why : got.why || (got.count === 0 ? "No song fits right now. It fills once one does." : ""), Boolean(most));
    facts.textContent = got.count ? `${plural(got.count, "song", "songs")}  //  ${longClock(got.seconds)}` : got.count === 0 ? "0 songs" : "";
    cover.replaceChildren(songs.length ? mixCovers(songs) : smartSign());
    count.textContent = got.count > songs.length ? `The first ${songs.length} of ${plural(got.count, "song", "songs")} that fit now` : songs.length ? "The songs that fit now" : "";
    tracks.replaceChildren(...songs.map((song, at) => songOfAny(song, () => playSongs(songs, at, from()))));
    tracks.hidden = listen.hidden = !songs.length;
    if (!had && songs.length) [cover, body].forEach((one) => comeIn(one, 400));
    lightFrom(light, lightCovers(songs));
    markPlaying();
    markFiles();
  };

  // ---- Its name

  const grow = el("div", "vibe-grow"), name = el("textarea", "vibe-words");
  name.rows = 1;
  name.maxLength = 100;
  name.spellcheck = false;
  name.value = place.name || "";
  name.setAttribute("aria-label", "The name of the playlist");
  // Until somebody types one, it is called after its rules.
  const nameDrawn = () => {
    name.placeholder = called || "Name it";
    grow.dataset.words = name.value || name.placeholder;
  };
  name.addEventListener("input", () => {
    place.name = name.value;
    nameDrawn();
  });
  name.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    name.blur();
  });
  grow.append(name);
  nameDrawn();

  // ---- Saving

  const save = async () => {
    // What is typed and not taken yet counts too.
    if (document.activeElement) document.activeElement.blur();
    rules.classList.add("is-told");
    make.disabled = true;
    const made = await changeList("rules_save", { id: place.id || null, name: oneLine(name.value) || called, draft, was: place.was, folder: place.folder || null });
    make.disabled = false;
    if (!made) return;
    for (const old of drawn()) old.place.stale = true;
    // To its page, unless somebody went elsewhere meanwhile.
    if (here === place) leave({ kind: "playlist", id: made.id });
  };
  const make = press("ma-btn is-on online-only", save), listen = signKeys([
    ["play", "Play", () => playSongs(songs, 0, from())], ["playNext", "Play Next", () => addToQueue(songs, true)], ["playLast", "Play Last", () => addToQueue(songs, false)],
  ]), keys = el("div", "smart-keys");
  make.textContent = place.id ? "Save the changes" : "Make the playlist";
  keys.append(make, listen);

  // ---- The rules

  const ruleRow = (rule) => {
    const row = el("div", "smart-rule"), out = press("ma-icon", () => {
      const at = draft.rules.indexOf(rule);
      draft.rules.splice(at, 1);
      row.remove();
      changed();
      (rows.children[Math.min(at, rows.children.length - 1)] || add).querySelector?.(".ma-icon, .ma-btn")?.focus();
    });
    buttonIcon(out, "out", "Take this rule out");
    const values = el("div", "smart-values"), wrong = el("p", "small is-wrong smart-wrong");
    if (rule.kept) {
      row.classList.add("is-kept");
      values.append(el("span", "smart-kept", rule.words), el("span", "small", "Made elsewhere. It stays as it is."));
      row.append(el("span", "smart-about", "Rule"), values, out, wrong);
      return row;
    }
    const field = fields.get(rule.field), takes = () => field.ways.find((way) => way.id === rule.way).takes;
    const fill = () => values.replaceChildren(...smartValues(rule, field, takes(), place.id, changed));
    const how = smartPick(`${field.words}: how`, field.ways.map((way) => [way.id, way.words]), rule.way, (way) => {
      const before = takes();
      rule.way = way;
      if (takes() !== before) {
        // A number stays when it can.
        const number = /one|two/.test(before) && /one|two/.test(takes()) ? [rule.values[0] || ""] : [];
        Object.assign(rule, { values: number, words: [] });
      }
      fill();
      changed();
    });
    fill();
    row.append(el("span", "smart-about", field.words), how, values, out, wrong);
    return row;
  };
  const addRule = (field) => {
    const rule = { field: field.id, way: field.ways[0].id, values: [], words: [] }, row = ruleRow(rule);
    draft.rules.push(rule);
    rows.append(row);
    rules.classList.remove("is-told");
    changed();
    (row.querySelector("input") || row.querySelector("select")).focus({ preventScroll: true });
    setTimeout(() => row.scrollIntoView({ block: "nearest", behavior: isCalm() ? "auto" : "smooth" }), 80);
  };

  const which = el("div", "line smart-which"), ways = [[false, "All"], [true, "Any"]].map(([any, words]) => {
    const key = press("ma-btn", () => {
      draft.any = any;
      drawWays();
      changed();
    });
    key.textContent = words;
    key.title = any ? "One rule that fits is enough" : "Every rule has to fit";
    return [any, key];
  });
  const drawWays = () => ways.forEach(([any, key]) => {
    key.classList.toggle("is-on", draft.any === any);
    key.setAttribute("aria-pressed", String(draft.any === any));
  });
  which.append(el("span", "body", "Songs that fit"), ...ways.map(([, key]) => key), el("span", "body", "of these rules"));

  const add = el("div", "smart-add"), more = press("ma-btn", () => smartMenu(add, more, "smart-fields", offered.groups.map((group) => {
    const part = el("div", "menu-part");
    part.append(el("p", "ma-label", group.words), ...group.fields.map((field) => {
      const one = press("chain-name", () => {
        shutSmart();
        addRule(field);
      });
      one.append(el("span", "chain-name-words", field.words));
      return one;
    }));
    return part;
  })));
  more.textContent = "Add a rule";
  more.setAttribute("aria-haspopup", "true");
  more.setAttribute("aria-expanded", "false");
  add.append(more);

  const order = el("div", "line smart-order"), again = el("span", "small", "Shuffled anew whenever it fills.");
  const sorted = smartPick("The order", offered.orders.map(({ id, words }) => [id, words]), draft.sort, (sort) => {
    draft.sort = sort;
    again.hidden = sort !== "random";
    changed();
  });
  again.hidden = draft.sort !== "random";
  order.append(el("span", "body", "Order"), sorted, el("span", "body smart-most", "At most"), smartField("How many songs at most", draft.limit, "all", (most) => {
    draft.limit = most;
    changed();
  }), el("span", "body", draft.percent ? "% of them" : "songs"), again);

  const tries = el("div", "vibe-tries");
  tries.append(el("p", "ma-label", "Or start from one of these"), ...SMART_TRIES.map(([words, some, sort, limit]) => {
    const one = press("vibe-try", () => {
      Object.assign(draft, { any: false, sort, limit });
      draft.rules.splice(0, draft.rules.length, ...some.map(([field, way, ...values]) => ({ field, way, values, words: [] })));
      rows.replaceChildren(...draft.rules.map(ruleRow));
      sorted.value = sort;
      again.hidden = sort !== "random";
      order.querySelector("input").value = limit;
      drawWays();
      changed();
    });
    one.textContent = words;
    return one;
  }));

  rows.append(...draft.rules.map(ruleRow));
  drawWays();
  rules.append(which, rows, add, order, tries);
  cover.append(smartSign());
  about.append(grow, facts, el("p", "small", "It keeps itself up to date by these rules, in every player."), told, keys);
  head.append(cover, about);
  body.append(count, tracks);
  tracks.hidden = listen.hidden = true;
  changed();
  if (!draft.rules.length) clearTimeout(timer);
  return [rules, body];
}

// What stands behind a rule: things picked or typed, numbers, a stretch of time, a day, or nothing.
function smartValues(rule, field, takes, but, changed) {
  const set = (at) => (value) => {
    rule.values[at] = value;
    changed();
  };
  const such = SMART_SUCH[field.id] || ["1", "9"], unit = SMART_UNITS[field.id] ? [el("span", "body", SMART_UNITS[field.id])] : [];
  if (takes === "one") return [smartField(field.words, rule.values[0] || "", such[0], set(0)), ...unit];
  if (takes === "two") {
    return [smartField(`${field.words}, from`, rule.values[0] || "", such[0], set(0)), el("span", "body", "to"), smartField(`${field.words}, to`, rule.values[1] || "", such[1], set(1)), ...unit];
  }
  if (takes === "ago") {
    if (!rule.values[1]) rule.values = [rule.values[0] || "", "months"];
    return [smartField(`${field.words}: how many`, rule.values[0], "6", set(0)), smartPick(`${field.words}: days, weeks, months or years`, ["days", "weeks", "months", "years"].map((one) => [one, one]), rule.values[1], set(1))];
  }
  if (takes === "day") {
    const day = smartField(`${field.words}: the day`, rule.values[0] || "", "2025-06-24 or 2025", set(0));
    day.classList.add("is-day");
    return [day];
  }
  return takes === "some" ? smartSome(rule, field, but, changed) : [];
}

// Any number of things for one rule, each to be taken out again with a press. For what the library has a list of, that
// list opens under the field, and what is typed leaves only what has it.
function smartSome(rule, field, but, changed) {
  const chips = el("span", "smart-chips"), box = el("div", "smart-add"), typed = el("input", "field smart-type"), listed = field.from_list && !/contains/.test(rule.way);
  const drawn = () => {
    chips.replaceChildren(...rule.values.flatMap((value, at) => {
      const chip = press("vibe-part smart-chip", () => {
        rule.values.splice(at, 1);
        rule.words.splice(at, 1);
        drawn();
        changed();
        typed.focus();
      });
      chip.innerHTML = `<svg width="9" height="9" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.out}</svg>`;
      chip.prepend(el("span", "", rule.words[at] || value));
      chip.title = "Take it out";
      return at ? [el("span", "small", "or"), chip] : [chip];
    }));
    typed.placeholder = listed ? (rule.values.length ? "Or another one" : `Pick ${field.id === "playlist" ? "a playlist" : "from your library"}`) : rule.values.length ? "Or other words" : "Type, then Enter";
  };
  const take = (value, words) => {
    if (value && !rule.values.includes(value)) {
      rule.values.push(value);
      rule.words.push(words);
      drawn();
      changed();
    }
    typed.value = "";
  };
  typed.type = "text";
  typed.autocomplete = "off";
  typed.spellcheck = false;
  typed.setAttribute("aria-label", field.words);
  box.append(typed);
  drawn();
  if (!listed) {
    typed.addEventListener("keydown", (event) => event.key === "Enter" && !event.isComposing && take(oneLine(typed.value), oneLine(typed.value)));
    typed.addEventListener("blur", () => take(oneLine(typed.value), oneLine(typed.value)));
    return [chips, box];
  }
  const list = el("div", "chain-list");
  let asked = 0;
  const offer = async () => {
    const mine = (asked += 1);
    if (!list.children.length) list.append(el("p", "small", "Going through your songs…"));
    try {
      const all = await tauri.core.invoke("rules_offer", { about: field.id, typed: typed.value, but: but || null });
      if (mine !== asked) return;
      const left = all.filter((one) => !rule.values.includes(one.value));
      list.replaceChildren(...left.map((one) => {
        const row = press("chain-name", () => {
          take(one.value, one.words);
          typed.focus({ preventScroll: true });
          offer();
        });
        row.append(el("span", "chain-name-words", one.words), el("span", "ma-data", plural(one.count, "song", "songs")));
        return row;
      }), ...(left.length ? [] : [el("p", "small", typed.value ? "Nothing like that in your library." : "Nothing left to pick.")]));
      list.scrollTop = 0;
    } catch (why) {
      if (mine !== asked) return;
      list.replaceChildren(el("p", "small is-wrong", String(why)));
      note(`rules: nothing to pick from. ${why}`);
    }
  };
  const open = () => {
    if (box.querySelector(".menu")) return;
    list.replaceChildren();
    smartMenu(box, typed, "smart-offers", [list], () => (typed.value = ""));
    offer();
  };
  typed.addEventListener("focus", open);
  typed.addEventListener("click", open);
  typed.addEventListener("input", () => {
    open();
    offer();
  });
  return [chips, box];
}

// ---- A list that opens under something

let shutSmart = () => {};

// Opens `nodes` as a menu under `key`, or closes it when it is open. The arrows walk through what can be pressed in it, Enter
// in a field takes the first, Esc closes it, and so does anything pressed elsewhere.
function smartMenu(box, key, kind, nodes, closed) {
  const was = box.querySelector(".menu");
  shutSmart();
  if (was) return;
  const menu = el("div", `menu smart-menu ${kind}`), rows = () => [...menu.querySelectorAll(".chain-name")];
  const outside = (event) => box.contains(event.target) || shut();
  const keyed = (event) => {
    const all = rows(), at = all.indexOf(document.activeElement);
    if (event.key === "Escape") {
      event.stopPropagation();
      shut();
      key.focus();
      // A field opens its list again when it gets the cursor.
      shutSmart();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = at + (event.key === "ArrowDown" ? 1 : -1);
      (next < 0 ? key : all[Math.min(next, all.length - 1)] || key).focus();
    } else if (event.key === "Enter" && document.activeElement === key && key.matches("input") && all.length) {
      event.preventDefault();
      all[0].click();
    } else if (event.key === "Tab") shut();
  };
  const shut = () => {
    menu.remove();
    if (key.hasAttribute("aria-expanded")) key.setAttribute("aria-expanded", "false");
    document.removeEventListener("pointerdown", outside);
    box.removeEventListener("keydown", keyed);
    shutSmart = () => {};
    if (closed) closed();
  };
  shutSmart = shut;
  menu.append(...nodes);
  // The field keeps the cursor while something in its list is pressed.
  menu.addEventListener("mousedown", (event) => event.preventDefault());
  box.append(menu);
  if (key.hasAttribute("aria-expanded")) key.setAttribute("aria-expanded", "true");
  document.addEventListener("pointerdown", outside);
  box.addEventListener("keydown", keyed);
  setTimeout(() => menu.scrollIntoView({ block: "nearest", behavior: isCalm() ? "auto" : "smooth" }), 80);
}

// ---- On its page

// The rules of a smart playlist in short words, and the key that changes them.
function smartTold(list) {
  const box = el("div", "smart-told"), parts = el("div", "vibe-parts"), { any, parts: all, order } = list.rules;
  parts.append(...all.flatMap((words, at) => [...(at ? [el("span", "small", any ? "or" : "and")] : []), el("span", "smart-part", words)]));
  const change = press("ma-btn online-only", () => go({ kind: "smart", id: list.id }));
  change.textContent = "Change the rules";
  box.append(el("p", "ma-label", "Fills itself with"), parts, el("p", "small", order), change);
  return box;
}
