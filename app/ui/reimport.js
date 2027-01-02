// Importing an album again that is in the library already: which release it is, what would change, and then the import. The same page as
// "Which release is it?" in the Inbox (inbox.js), by the drawing in hub/album-settings-draft. The pencil on an album's page leads here
// (album.js). Nothing is touched before the last press.
//
// Read after app.js and before library.js, whose functions it uses once the page is asked for.
"use strict";

// What the page that is seen is told of the jobs on the NAS, or nothing when it is not on show.
const reimportOn = () => (here?.kind === "reimport" && shown ? view.querySelector(".again") : null);
const reimportJobs = (over) => reimportOn()?.jobs(over);

async function reimportPlace(place, have) {
  // Asked for again: it stands as it is, and asks for what it lacks by itself.
  if (have) {
    reimportOn()?.look(false);
    return null;
  }
  const told = await tauri.core.invoke("album_set", { id: place.id, ...setClock() });
  knowJob(told.job);
  const root = el("div", "tray tray-review again"), cover = told.cover.still || told.cover.moving, light = sleeveLight(`again ${place.id}`, root);
  // `picked` is the release that would be taken. None is the album as it is.
  const page = { releases: null, picked: null, changes: null, why: "", wrong: "", job: told.job?.kind === "release" ? told.job.job : null, soon: 0 };

  const head = el("header", "tray-review-head"), sleeve = el("div", "tray-review-cover"), about = el("div", "tray-words");
  sleeve.append(cover ? setPicture(cover.picture, false) : coverImage(null));
  about.append(el("p", "tray-state ma-label", told.found.state), el("h2", "tray-name", told.title), el("p", "tray-artist", told.artist), el("p", "ma-data", told.facts), el("p", "ma-data", `Folder: ${told.folder.split("/").join(" / ")}`));
  head.append(sleeve, about);
  boxLight(head, cover ? [cover.picture] : []);
  if (cover) lightFrom(light, [cover.picture]);

  const field = el("form", "past-ask online-only"), lookUp = el("button", "ma-icon");
  const words = textField("Look it up by a MusicBrainz link, or by artist and album", { maxLength: 300, placeholder: "MusicBrainz link, or Artist - Album" });
  lookUp.type = "submit";
  buttonIcon(lookUp, "search", "Look it up");
  field.append(words, lookUp);
  field.addEventListener("submit", (event) => {
    event.preventDefault();
    look(true);
  });

  const isOn = () => here === place && shown;
  // Asks for the releases. With `again` the NAS looks, by what was typed when something was. That takes up to half a minute.
  async function look(again) {
    clearTimeout(page.soon);
    if (page.looks) return;
    page.looks = true;
    if (again) {
      Object.assign(page, { picked: null, changes: null, wrong: "", releases: { ...(page.releases || {}), looking: true, finds: [] } });
      draw();
    }
    try {
      const typed = words.value.trim();
      page.releases = await tauri.core.invoke("album_set_releases", { id: place.id, again, ...(again && typed ? { words: typed } : {}) });
      if (!words.value && page.releases.words && document.activeElement !== words) words.value = page.releases.words;
    } catch (why) {
      Object.assign(page, { wrong: String(why), releases: { finds: [], ...(page.releases || {}), looking: false, looked: 1 } });
    }
    page.looks = false;
    const { looking, looked, why } = page.releases;
    if (looking) page.soon = setTimeout(() => isOn() && look(false), LOOKS_EVERY);
    // Nobody has looked yet.
    else if (!looked && !why && !again && !page.job) look(true);
    draw();
  }

  async function pick(key) {
    Object.assign(page, { picked: key, changes: null, wrong: "" });
    draw();
    if (!key) return;
    const came = await tauri.core.invoke("album_set_changes", { id: place.id, key }).then((changes) => ({ changes }), (why) => ({ wrong: String(why) }));
    if (page.picked !== key) return;
    Object.assign(page, came);
    draw();
    // The list of changes stands under the releases: they go up as far as it takes to see all of it, with its keys.
    root.querySelector(".again-what")?.scrollIntoView({ block: "nearest", behavior: isCalm() ? "auto" : "smooth" });
  }

  async function take(key) {
    key.disabled = true;
    try {
      const job = await tauri.core.invoke("album_set_release", { id: place.id, key: page.picked });
      knowJob(job);
      Object.assign(page, { job: job.job, wrong: "" });
      scroller().scrollTop = 0;
    } catch (why) {
      page.wrong = String(why);
    }
    draw();
  }

  function row(key, percent, name, facts, notes, no = false) {
    const one = press("tray-option", () => pick(key)), about = el("span", "tray-option-words"), marks = el("span", "tray-notes");
    about.append(el("span", "tray-option-name", name), el("span", "ma-data", facts));
    marks.append(...notes.filter(Boolean));
    one.append(el("span", "tray-percent", percent), about, marks);
    lightKey(one, page.picked === key && !no);
    one.disabled = no;
    return one;
  }

  // The releases, and under them the album as it is.
  function which() {
    const { releases } = page, looking = !releases || releases.looking, finds = releases?.finds || [], part = el("section", "tray-part again-which"), asks = el("div", "artist-kind tray-which"), box = el("div", "tray-options");
    const nowMark = () => el("span", "tray-note is-now", "Now"), isKnown = finds.some((find) => find.now);
    asks.append(el("h3", "", "Which release is it?"), ...(releases?.found ? [el("span", "ma-data", releases.found)] : []), field);
    box.setAttribute("role", "group");
    box.setAttribute("aria-label", "Which release it is");
    box.append(...finds.map((find) => row(find.key, find.percent === null ? "" : `${find.percent}%`, find.name, find.facts, [find.says && el("span", "tray-note", find.says), find.now && nowMark()], Boolean(find.no))));
    box.append(row(null, "", "As it is", told.release ? told.release.words : "Keep what the files say of themselves", [!isKnown && nowMark()]));
    part.append(asks);
    if (looking) part.append(el("p", "set-works", "Looking on MusicBrainz. This can take half a minute."));
    else if (releases.why) part.append(el("p", "small is-wrong", releases.why));
    part.append(box);
    return part;
  }

  function what() {
    const { changes } = page, part = el("section", "tray-part again-what"), head = el("div", "artist-kind"), rows = el("div", "again-changes"), stays = el("ul", "again-stays");
    head.append(el("h3", "", "What would change"), ...(changes ? [el("span", "ma-data", changes.found)] : []));
    part.append(head);
    if (!changes) {
      part.append(el("p", "set-works", "Comparing the release with the album"));
      return part;
    }
    rows.append(...changes.changes.map((one) => {
      const line = el("div", "again-change"), was = el("span", "again-was", one.old || "nothing");
      was.classList.toggle("is-none", !one.old);
      line.append(el("span", "ma-label", one.what), was, el("span", "again-to", "→"), el("span", "again-is", one.new || "nothing"));
      return line;
    }));
    stays.append(...changes.stays.map((one) => el("li", "", one)));
    const some = changes.changes.length > 0, go = press("ma-btn is-on", () => take(go), "Import again");
    go.disabled = !some;
    go.classList.toggle("is-on", some);
    const line = setKeys(go, press("ma-btn", () => pick(null), "Cancel"));
    line.append(el("p", "small", some ? "Nothing has changed yet." : "This is the release it has already."));
    part.append(...(some ? [rows] : []), ...(changes.small ? [el("p", "small again-small", changes.small)] : []), el("p", "ma-label again-kept", "What stays"), stays, line);
    return part;
  }

  // While the import runs, or waits until the NAS is done with something else.
  function working() {
    const job = albumJobs.get(page.job), box = el("section", "again-work"), waits = job?.state === "waits", { now, next } = jobsNow;
    const before = next.findIndex((one) => one.job === page.job);
    const says = { cover: (moving) => ["The cover of ", [now?.title], moving ? " is being made" : " is being changed"], name: () => ["The name of ", [now?.title], " is being changed"], release: () => [[now?.title], " is being imported again"] };
    box.append(el("p", "set-works", waits ? "Waits for another job on the NAS" : "Importing again"), setSays(waits
      ? ["The NAS does one such job at a time. ", ...(now ? [...says[now.kind](now.moving), before > 0 ? `, and ${plural(before, "more comes", "more come")} before this import.` : "; this import starts right after it."] : ["This import starts right after it."])]
      : ["The names are written and Navidrome reads the album twice. This takes a while. You can leave this page: a note says when it is done."]), setKeys(press("ma-btn", () => backToAlbum(), "Back to the album")));
    return box;
  }

  function draw() {
    const on = document.activeElement, spot = on === words && [words.selectionStart, words.selectionEnd], nameOf = (key) => key.getAttribute("aria-label") || key.textContent, held = !spot && root.contains(on) && nameOf(on);
    root.replaceChildren(head, ...(page.wrong ? [el("p", "small is-wrong", page.wrong)] : []), ...(page.job ? [working()] : [which(), ...(page.picked ? [what()] : [])]));
    if (spot && words.isConnected) {
      words.focus({ preventScroll: true });
      words.setSelectionRange(...spot);
    } else if (held || spot) {
      const again = held && [...root.querySelectorAll("button:enabled, input")].find((key) => nameOf(key) === held);
      if (again) again.focus({ preventScroll: true });
      else focusOn(view);
    }
  }

  root.look = (again) => {
    if (!page.job && !page.releases?.looked) look(again);
  };
  // It is done: back to the album, which may have another number by now. When it failed, the page says why and is as it was before.
  root.jobs = (over) => {
    if (!page.job) return;
    const job = over.find((one) => one.job === page.job);
    if (!job) return draw();
    page.job = null;
    if (job.state === "failed") {
      page.wrong = job.words;
      if (!page.releases) look(false);
      return draw();
    }
    place.id = job.album_id || place.id;
    backToAlbum();
  };
  draw();
  if (!page.job) look(false);
  return { title: "Album · Import again", nodes: [light, root], empty: "", marks: [] };
}

// Back to the album the page is about.
const backToAlbum = () => here?.kind === "reimport" && leave({ kind: "album", id: here.id });
byId("to-album").addEventListener("click", backToAlbum);
