// The notes at the bottom left, and the list behind the bell (app/ui/notices.js). Called at the end of steps.js. What is in the list and
// how it is worded is the engine's, and is tried in engine/tests/notices.rs.
"use strict";
module.exports = async ({ part, open, is: tells, shot }) => {
  if (!part("notices")) return;
  // What was there instead is said along with what is wrong.
  const is = (words, right, found) => tells(right || !found ? words : `${words}: ${found}`, right);
  const SLEEVE = "00000001-1111-4111-8111-000000000001";
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given, long = 5000) => page.waitForFunction(what, given, { timeout: long }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, what]) => what), name);
  // What the engine answers from now on. Its notes are told once.
  const tell = (told) => see((told) => {
    window.FAKE_NOTICES = (asked) => {
      window.NOTICES_ASKED = asked;
      const { notes = [] } = told;
      told.notes = [];
      return { ...told, notes };
    };
    noticesSoon();
  }, told);
  const titles = () => see(() => notesOpen.map(({ node }) => node.querySelector(".note-title").textContent).join(" | "));
  const stands = (words, long) => until((words) => notesOpen.map(({ node }) => node.querySelector(".note-title").textContent).join(" | ") === words, words, long);
  const box = (one) => page.locator(one).boundingBox();
  const arrival = (n, title, more) => ({ ids: [`in/h-${n}`], kind: "arrived", label: "Inbox · Just came in", title, more, covers: [`al-${n}`], album: `al-${n}`, sleeve: null, wants: null });
  const row = (ids, kind, title, more, when, isNew, which = {}) => ({ ids, kind, title, more, when, new: isNew, album: null, sleeve: null, ...which });
  const FULL = () => ({
    new: 3, waiting: 3,
    waits: [row(["update/79"], "update", "An update is available", "0.6.2 · Update 79", "", true)],
    days: [
      { name: "Today", rows: [
        row(["in/h-1"], "arrived", "In Rainbows came in", "Radiohead · 10 songs · FLAC 24/44.1", "2 min", true, { album: "al-1" }),
        row([`out/${SLEEVE}`], "release", "New from Tame Impala", "The Slow Rush · album · out today", "40 min", true, { sleeve: SLEEVE }),
        row(["waiting"], "waiting", "3 albums wait to be imported", "Inbox · Waiting", "1 h", false), row(["fixes"], "fixes", "2 fixes are suggested", "Inbox · Fixes", "9 h", false),
      ] },
      { name: "Yesterday", rows: [
        row(["updated/78"], "updated", "ATLAS was updated", "0.6.1 · Update 78 · What's new", "Wed", false), row(["in/h-2"], "arrived", "Modal Soul came in", "Nujabes · 14 songs · FLAC 16/44.1", "Wed", false, { album: "al-2" }),
        row(["in/h-3"], "arrived", "Bloom came in", "Beach House · 10 songs · In place of the copy you had", "Wed", false, { album: "al-3" }),
      ] },
    ],
  });

  page = await open({ width: 1280, height: 800 }, "");
  await page.click("#go-explore");
  await wait(600);

  // The bell, with nothing behind it.
  is("the bell stands between History and Settings, without a mark", await see(() => byId("go-notices").previousElementSibling.id === "go-history" && byId("go-notices").nextElementSibling.id === "go-settings" && !byId("go-notices").matches(".has-news, .is-on") && byId("hub").hidden));
  await page.click("#go-notices");
  is("with nothing in the list it says so", await see(() => !byId("hub").hidden && byId("hub-list").textContent === "No notifications" && byId("hub-clear").hidden && byId("go-notices").classList.contains("is-on")));
  await page.keyboard.press("Escape");
  is("Escape shuts it, and the bell has the keyboard", await see(() => byId("hub").hidden && document.activeElement === byId("go-notices") && here.kind === "explore"));
  await see(() => document.activeElement.blur());

  // An album came in.
  await tell({ new: 1, notes: [arrival(1, "In Rainbows", "Radiohead · 10 songs · FLAC 24/44.1")], waiting: 4 });
  is("an album that came in has a note", await stands("In Rainbows") && (await page.locator(".note.is-on").innerText()).replace(/\s+/g, " ").toLowerCase() === "inbox · just came in in rainbows radiohead · 10 songs · flac 24/44.1");
  is("what is kept is asked for first, and nobody is asked for it", (await asked("notices"))[0].kept === true && (await asked("notices")).slice(1).every((one) => one.kept === false));
  is("the page says what time it is here, and which notes stand", await see(() => Math.abs(window.NOTICES_ASKED.now - Date.now() / 1000) < 20 && window.NOTICES_ASKED.ahead === -new Date().getTimezoneOffset() && window.NOTICES_ASKED.open.length === 0));
  const many = () => see(() => byId("go-inbox").querySelector(".tab-count").textContent);
  is("how many wait is on the Inbox's tab", (await many()) === "4");
  await see(() => {
    const ask = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (name, what) => (name === "notices" ? new Promise((done) => (window.LATE = () => { window.__TAURI__.core.invoke = ask; done({ new: 1, waits: [], days: [], notes: [], waiting: 5 }); })) : ask(name, what));
    window.LATE = null;
    noticesSoon();
  });
  await until(() => window.LATE);
  await see(() => { drawTrayCount(3); window.LATE(); });
  await wait(100);
  is("one that was counted before the Inbox's page counted is not put there", (await many()) === "3");
  is("the bell has its mark", await see(() => byId("go-notices").classList.contains("has-news") && byId("go-notices").getAttribute("aria-label") === "Notifications. 1 new"));
  await until(() => document.querySelector(".note.is-tinted"));
  await wait(400);
  const [stood, bar] = [await box(".note.is-on"), await box("#bar")];
  is("it stands 8 above the bar's line at its left, 372 wide", stood.x === bar.x && stood.width === 372 && [7, 8].includes(bar.y - stood.y - stood.height) && stood.height === 74, JSON.stringify([stood, bar]));
  await shot(page, "notices-note");
  const left = () => see(() => new DOMMatrix(getComputedStyle(document.querySelector(".note-left")).transform).a);
  const [one, two] = [await left(), (await wait(500), await left())];
  is("the line at its foot runs out", one < 1 && two < one - 0.02, `${one} ${two}`);
  await page.hover(".note.is-on .note-title");
  await wait(400);
  const [still, later] = [await left(), (await wait(700), await left())];
  is("with the pointer on it the line stands still", still === later, `${still} ${later}`);
  const plays = (await asked("queue_play")).length;
  await page.click(".note .note-do");
  is("its round key plays the album from the start, and the note stays", await until((plays) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length === plays + 1, plays) && (await asked("queue_play")).at(-1).at === 0 && (await asked("queue_play")).at(-1).from.id === "al-1" && (await titles()) === "In Rainbows");
  await page.mouse.move(900, 300);
  is("after 8 seconds it has left by itself, and is still new", await stands("", 12000) && await see(() => byId("go-notices").classList.contains("has-news")) && (await asked("notices_tell")).length === 0);
  await wait(400);
  is("nothing of it is left behind", await see(() => document.querySelectorAll(".note").length === 2 && getComputedStyle(document.body).getPropertyValue("--notes-high") === "0px"));

  // Things of a kind are one note. The engine puts together what stands and what came.
  await tell({ new: 1, notes: [arrival(1, "In Rainbows", "Radiohead · 10 songs")] });
  await stands("In Rainbows");
  await tell({ new: 3, notes: [{ ids: ["in/h-3", "in/h-2", "in/h-1"], kind: "arrived", label: "Inbox · Just came in", title: "3 albums came in", more: "Bloom, Modal Soul, In Rainbows", covers: ["al-3", "al-2", "al-1"], album: null, sleeve: null, wants: null }] });
  is("more that came in takes the place of the note that stands", await stands("3 albums came in") && await see(() => window.NOTICES_ASKED.open.join() === "in/h-1"));
  is("with three covers, the newest on top", await see(() => [...document.querySelectorAll(".note.is-on .note-lead img")].map((one) => one.getAttribute("src").match(/al-\d/)[0]).join() === "al-1,al-2,al-3"));
  await wait(500);
  await shot(page, "notices-several");
  await page.locator(".note.is-on .ma-btn").click();
  is("Show opens the Inbox at what arrived, and it was seen", await until(() => here.kind === "inbox" && here.tab === "arrived") && await stands("") && (await asked("notices_tell")).at(-1).ids.join() === "in/h-3,in/h-2,in/h-1" && await see(() => byId("settings").hidden));

  // What pops up.
  const release = { ids: [`out/${SLEEVE}`], kind: "release", label: "Inbox · Releases", title: "New from Tame Impala", more: "The Slow Rush · album · out today", covers: [SLEEVE], album: null, sleeve: SLEEVE, wants: { id: SLEEVE, title: "The Slow Rush", artist: "Tame Impala" } };
  const waiting = { ids: ["waiting"], kind: "waiting", label: "Inbox · Waiting", title: "3 albums wait to be imported", more: "", covers: [], album: null, sleeve: null, wants: null };
  await page.click("#go-explore");
  await tell({ new: 2, notes: [release, waiting] });
  await until(() => window.NOTICES_ASKED && noticesTold.new === 2);
  await wait(300);
  is("of the others there is no note, only the mark", (await titles()) === "" && await see(() => byId("go-notices").classList.contains("has-news")));
  await page.click("#go-notices");
  await page.click("#hub-settings");
  is("the list leads to the setting for that", await until(() => { const at = byId("set-notices-pop").getBoundingClientRect(); return !byId("settings").hidden && byId("hub").hidden && at.top > 60 && at.bottom < byId("bar").getBoundingClientRect().top; }));
  const keys = () => see(() => [...byId("notices-pop").children].map((key) => `${key.textContent} ${key.getAttribute("aria-pressed")}`).join(", "));
  is("only what arrived is on", (await keys()) === "Arrived true, New releases false, Waiting false, Fixes false", await keys());
  await wait(500);
  await shot(page, "notices-setting");
  await page.click("#notices-pop [data-value=release]");
  await page.click("#notices-pop [data-value=waiting]");
  is("more of them can be", (await keys()) === "Arrived true, New releases true, Waiting true, Fixes false" && await see(() => localStorage.getItem("notices-pop") === "arrived,release,waiting"));
  await page.keyboard.press("Escape");
  await tell({ new: 2, notes: [release, waiting] });
  is("then they have notes too, what came in the lowest", await stands("3 albums wait to be imported | New from Tame Impala"));
  await wait(500);
  const [upper, lower] = [await box(".note.is-on >> nth=0"), await box(".note.is-on >> nth=1")];
  is("8 apart", upper.y + upper.height + 8 === lower.y && [7, 8].includes(bar.y - lower.y - lower.height), JSON.stringify([upper, lower]));
  await shot(page, "notices-two");
  await page.locator(".note.is-on").last().locator(".note-do").click();
  is("the round key of a release puts it on the wishlist", await until(() => window.FAKE_ASKED.some(([name]) => name === "want_add")) && (await asked("want_add")).at(-1).what.title === "The Slow Rush" && await until(() => document.querySelector(".note-do").dataset.sign === "wanted"));
  await page.locator(".note.is-on").last().locator("[data-sign=out]").click();
  is("the cross sends it away, and nothing opens", await stands("3 albums wait to be imported") && await see(() => here.kind === "explore"), `${await titles()} ${await see(() => here.kind)}`);
  await page.locator(".note.is-on .note-title").click();
  is("a press on a note opens where it is", await until(() => here.kind === "inbox" && here.tab === "waiting") && await stands(""));
  await see(() => { for (const kind of ["release", "waiting", "arrived"]) setNoticePop(kind, false); });
  await tell({ new: 1, notes: [arrival(1, "In Rainbows", "Radiohead")] });
  await until(() => noticesTold.new === 1);
  await wait(300);
  is("none at all can be chosen, and stays so", (await titles()) === "" && await see(() => localStorage.getItem("notices-pop") === "none"));
  await see(() => setNoticePop("arrived", true));

  // Three at most, and the update waits.
  await page.click("#go-explore");
  await see(() => {
    window.UNDONE = [];
    const how = { version: "0.6.1", state: "app", why: null, on_show: null, newest: null, canary: false, running: 78, ready: { number: 79, version: "0.6.2" } };
    window.FAKE_KEEP("update", how);
    window.FAKE_EMIT("update", how);
    window.SHORT = (name, about = name) => stackSays({ icon: "playNext", name, words: "plays next", about, undo: () => window.UNDONE.push(name) });
  });
  await stands("An update is available");
  await tell({ new: 1, notes: [arrival(1, "In Rainbows", "Radiohead · 10 songs · FLAC 24/44.1")] });
  is("the update that waits is told to the engine", await stands("An update is available | In Rainbows") && await see(() => window.NOTICES_ASKED.ready.number === 79 && window.NOTICES_ASKED.ready.words === "0.6.2 · Update 79" && window.NOTICES_ASKED.running.number === 78));
  await see(() => window.SHORT("Karma Police"));
  await wait(600);
  await shot(page, "notices-stack");
  is("a short note is one line, 46 high", (await box(".note.is-short.is-on")).height === 46);
  await see(() => window.SHORT("Lotus Flower"));
  is("when a fourth comes, the oldest that asks nothing leaves", await stands("An update is available | Karma Police plays next | Lotus Flower plays next"));
  await wait(120);
  await shot(page, "notices-fourth");
  await see(() => window.SHORT("Karma Police"));
  is("a second one about the same song takes the first one's place", await stands("An update is available | Lotus Flower plays next | Karma Police plays next"));
  await wait(400);
  is("each has its own way back", await see(() => { notesOpen[1].node.querySelector("button").click(); return window.UNDONE.join() === "Lotus Flower"; }) && await stands("An update is available | Karma Police plays next"));
  is("the short ones leave after 5 seconds, and the update stays", await stands("An update is available", 9000));
  await see(() => shutUpdateNote());
  is("an update that was sent away was seen", await stands("") && (await asked("notices_tell")).at(-1).ids.join() === "update/79");

  // The list.
  await tell(FULL());
  await until(() => noticesTold.new === 3);
  await page.click("#go-notices");
  const lines = () => see(() => [...document.querySelectorAll("#hub-list > *")].map((one) => (one.matches(".ma-label") ? one.textContent : `${one.matches(".is-new") ? "* " : ""}${one.querySelector(".note-title").textContent}`)).join(" / "));
  is("it has what waits, and then what came by its day, with a square before what is new", (await lines()) === "Waits for you / * An update is available / Today / * In Rainbows came in / * New from Tame Impala / 3 albums wait to be imported / 2 fixes are suggested / Yesterday / ATLAS was updated / Modal Soul came in / Bloom came in", await lines());
  is("its head says how many are new, and the mark is gone", (await page.locator("#hub-new").innerText()).toLowerCase() === "3 new" && await see(() => !byId("go-notices").classList.contains("has-news")));
  await wait(500);
  const [list, key, settings] = [await box("#hub"), await box("#go-notices"), await box("#go-settings")];
  is("it stands under the bell, 392 wide, in line with the last key", list.width === 392 && Math.abs(list.y - key.y - key.height - 10) < 1 && Math.abs(list.x + list.width - settings.x - settings.width) < 1, JSON.stringify([list, key, settings]));
  await shot(page, "notices-hub");
  await page.locator(".hub-row").nth(2).focus();
  await see(() => { noticesTold.days[0].rows[0].when = "3 min"; window.ROW = document.activeElement; });
  await tell({ ...FULL(), days: FULL().days.map((day) => ({ ...day, rows: day.rows.map((row) => ({ ...row, when: row.when && "5 min" })) })) });
  is("when it is drawn anew the keyboard stays on its row", await until(() => document.activeElement !== window.ROW && document.activeElement.innerText.includes("New from Tame Impala")));
  await page.mouse.click(300, 500);
  is("a press beside it shuts it, and then all of it was seen", await see(() => byId("hub").hidden) && (await asked("notices_tell")).at(-1).act === "seen" && (await asked("notices_tell")).at(-1).ids.join() === `update/79,in/h-1,out/${SLEEVE}`);
  await page.click("#go-notices");
  is("the next time nothing has a square", !(await lines()).includes("*") || await see(() => noticesTold.new > 0));
  for (const [nth, words, there] of [[1, "an album that came in leads to what arrived", () => here.kind === "inbox" && here.tab === "arrived"], [2, "a release to the releases", () => here.tab === "releases"], [3, "what waits to what waits", () => here.tab === "waiting"],
    [4, "the fixes to the fixes", () => here.tab === "fixes"], [5, "an update that went in to what is new", () => !byId("settings").hidden && byId("drops").checkVisibility()], [0, "and one that waits to its panel", () => byId("ask").open && document.querySelector(".ask-update")]]) {
    if (await see(() => byId("hub").hidden)) await page.click("#go-notices");
    await page.locator(".hub-row").nth(nth).click();
    is(words, await until(there) && await see(() => byId("hub").hidden));
    if (await see(() => byId("ask").open)) await page.keyboard.press("Escape");
  }
  await page.keyboard.press("Escape");
  await page.click("#go-notices");
  await page.click("#hub-clear");
  is("Clear empties it. What waits goes on waiting", await until(() => [...document.querySelectorAll("#hub-list > *")].length === 2) && (await asked("notices_tell")).at(-1).act === "clear" && await see(() => byId("hub-clear").hidden));
  await page.click("#go-notices");
  is("the bell shuts it too", await see(() => byId("hub").hidden));
  // A list that was under way when Clear was pressed is an old one. Its note is told once, so that one is shown.
  await see((told) => {
    const ask = window.__TAURI__.core.invoke;
    window.LATE = null;
    window.__TAURI__.core.invoke = (name, what) => (name === "notices" && !window.LATE ? new Promise((done) => (window.LATE = () => { window.__TAURI__.core.invoke = ask; window.FAKE_NOTICES = () => ({ new: 0, notes: [] }); done(told); })) : ask(name, what));
    noticesSoon();
  }, { ...FULL(), notes: [arrival(5, "Kid A", "Radiohead")] });
  await until(() => window.LATE);
  await see(() => clearHub().then(() => window.LATE()));
  is("a list asked for before Clear does not bring it all back, but its note comes", await stands("Kid A") && await see(() => !noticesTold.days.length && !byId("go-notices").classList.contains("has-news")));
  await see(() => stackGoes(notesOpen[0].node));

  // New pages come in while the window is away: what stood there to be read is there again.
  await tell({ new: 1, notes: [arrival(6, "Amnesiac", "Radiohead")] });
  await stands("Amnesiac");
  await see(() => { keepPlace(); location.reload(); });
  await wait(1000);
  is("a note that stood when the pages were changed stands again", await stands("Amnesiac", 9000));
  await see(() => stackGoes(notesOpen[0].node));
  await see(() => { window.SHORT = (name, about = name) => stackSays({ icon: "playNext", name, words: "plays next", about, undo: () => {} }); });

  // Every size of the window, with a list that is longer than it.
  const long = FULL();
  long.days.push({ name: "Earlier", rows: Array.from({ length: 30 }, (unused, n) => row([`in/h-${n + 10}`], "arrived", `Album ${n} came in`, "Somebody · 9 songs", "Dec 3", false, { album: `al-${n % 9}` })) });
  for (const [width, height] of [[900, 600], [1280, 720], [1920, 1080]]) {
    await page.setViewportSize({ width, height });
    await tell(long);
    await wait(1300);
    await see(() => { if (byId("hub").hidden) openHub(); });
    await see(() => { window.SHORT("Karma Police"); window.SHORT("Lotus Flower"); said("bar-said", "The player has something to say", false); });
    await wait(500);
    const outside = await see(() => {
      const bar = byId("bar").getBoundingClientRect(), all = [["hub", byId("hub")], ...notesOpen.map(({ node }) => [node.textContent, node]), ["said", byId("bar-said")]];
      return all.filter(([, one]) => { const at = one.getBoundingClientRect(); return at.left < 0 || at.top < 0 || at.right > innerWidth || at.bottom > bar.top; }).map(([name]) => name).join(", ") || (byId("hub-list").scrollHeight > byId("hub-list").clientHeight + 100 ? "" : "it does not scroll");
    });
    is(`at ${width} by ${height} the list and the notes are in the window, over the bar`, !outside, outside);
    await shot(page, `notices-${width}`);
    await see(() => { shutHub(); said("bar-said", "", false); for (const { node } of [...notesOpen]) stackGoes(node); });
  }

  // On the map they leave its keys free, and with less motion asked for nothing slides.
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.click("#go-orbits");
  await until(() => document.querySelector("atlas-orbits"));
  await wait(800);
  await see(() => { window.SHORT("Karma Police"); window.SHORT("Lotus Flower"); });
  const covered = await see(() => [...document.querySelectorAll(":is(.orbit-actions, .orbit-tools) > *")].filter((key) => {
    const at = key.getBoundingClientRect();
    return byId("notes").contains(document.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2));
  }).length);
  is("on the map its keys stay free", covered === 0);
  await shot(page, "notices-map");
  is("with less motion asked for they are in place at once, and their time still runs", await see(() => notesOpen.every(({ node, clock }) => node.getAnimations().length === 0 && clock.playState === "running")));
  is("and they are gone at once", await see(() => { for (const { node } of [...notesOpen]) stackGoes(node); return document.querySelectorAll(".note").length === 2; }));
  await page.close();
};
