// On this day (app/ui/thisday.js): what was played on today's date in other years, on Explore, in every state it can be
// in. Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  const WIDE = { width: 1280, height: 720 };
  const SIZES = [[1440, 900], [1280, 720], [960, 640], [800, 700]];
  const YEAR = new Date().getFullYear();
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const wait = (long) => page.waitForTimeout(long);
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const asked = (what) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), what);
  const row = (nth) => page.locator(".this-day-row").nth(nth);
  const key = (nth, name) => row(nth).getByRole("button", { name: new RegExp(`^${name} · `) });
  // Opens the pages and goes to Explore, with these set before anything is asked. On a slow machine it may have been asked
  // for ahead by then: that is forgotten.
  const explore = async (given = {}, size = WIDE, hash = "", more = {}) => {
    page = await open(size, hash, true, more);
    await see((given) => { Object.assign(window, given); thisDayAsked = thisDayKnown = null; }, given);
    await page.click("#go-explore");
    await until(() => shown && here.kind === "explore");
  };
  const rows = () => see(() => [...document.querySelectorAll(".this-day-row")].map((one) => [".this-day-year", ".this-day-who", ".this-day-much"].map((part) => one.querySelector(part).textContent.replace(/\s+/g, " ")).join(" | ")).join("\n"));
  // Where the card stands among the parts of the page, and what stands on both sides of it.
  const stands = () => see(() => {
    const card = document.querySelector("#view > .this-day"), said = (one) => (one ? one.querySelector("h2")?.textContent || one.textContent : "nothing");
    return !card ? "not there" : card.checkVisibility() ? `${said(card.previousElementSibling)}, ${said(card.nextElementSibling)}` : "hidden";
  });
  const UNDER = "Talk a vibe, Picked for today";
  // Whether the so-many-th row says this for a moment, whole.
  const did = (nth, words) => until(([nth, words]) => {
    const told = document.querySelectorAll(".this-day-row")[nth].querySelector(".this-day-did");
    return told.textContent === words && told.getBoundingClientRect().height > 0 && told.scrollWidth <= told.clientWidth;
  }, [nth, words]);
  // Everything that stands outside of the card, over something else in its row, or is cut though it may not be.
  const outside = () => see(() => {
    const card = document.querySelector(".this-day"), box = card.getBoundingClientRect(), found = [];
    for (const row of card.querySelectorAll(".this-day-row")) {
      const parts = [...row.children].map((one) => one.getBoundingClientRect()).filter((one) => one.width);
      if (parts.some((one, at) => at && one.left < parts[at - 1].right)) found.push(`${row.innerText} has parts on each other`);
      for (const one of row.querySelectorAll("*")) {
        const at = one.getBoundingClientRect(), its = row.getBoundingClientRect();
        if (at.width && (at.right > box.right + 1 || at.left < box.left - 1 || at.top < its.top - 1 || at.bottom > its.bottom + 1)) found.push(`${one.tagName}.${one.className}`);
      }
      for (const one of row.querySelectorAll(".this-day-year, .this-day-much, .this-day-much span, .this-day-did")) if (one.scrollWidth > one.clientWidth + 1 && getComputedStyle(one).display !== "inline") found.push(`"${one.textContent}" is cut`);
    }
    if (byId("library").scrollWidth > byId("library").clientWidth) found.push("the page can be scrolled sideways");
    return found.slice(0, 5).join("; ");
  });
  // A clock that can be put forward (`SHIFT`, in ms). It starts at this time where the page is.
  const clock = (time) => `{
    const Real = Date, begun = Real.now();
    window.SHIFT = new Real("${time}").getTime() - begun;
    window.Date = class extends Real {
      constructor(...given) { given.length ? super(...given) : super(Real.now() + window.SHIFT); }
      static now() { return Real.now() + window.SHIFT; }
    };
  }`;
  // Where each part of the page is in every frame, for so long: what moved, and when the card came.
  const frames = (long) => see(async (long) => {
    const tops = () => new Map([...document.querySelectorAll("#view > *:not(.this-day), #view > .grid > .card")].map((one) => [one, one.getBoundingClientRect().top]));
    const were = tops(), began = performance.now();
    let moved = 0, came = 0;
    while (performance.now() - began < long) {
      await new Promise(requestAnimationFrame);
      const card = document.querySelector("#view > .this-day");
      if (!came && card && card.checkVisibility()) came = Math.round(performance.now() - began);
      for (const [one, top] of tops()) if (Math.abs((were.get(one) ?? 1e6) - top) > 0.5) moved += 1;
    }
    return { moved, came };
  }, long);

  if (part("thisday")) {
  await explore();
  is("the card stands under the mix", await stands() === UNDER);
  const said = await rows();
  is(`each year says who it was, how much, and how much of it is here\n${said}`, said === [
    `${YEAR - 1} | Tall Houses, Mira Vale, Oskar Lind and 6 more | 41 listens`, `${YEAR - 2} | Mostly The Quiet Hours | 182 listens 140 in your library`,
    `${YEAR - 4} | Ines Duarte | 9 listens`, `${YEAR - 7} | Outsider, Stranger 4 | 23 listens none in your library`].join("\n"));
  is("with its covers", (await see(() => [...document.querySelectorAll(".this-day-covers")].map((one) => one.querySelectorAll(".cover[src]").length).join())) === "4,4,1,0");
  is("a day with nothing to play has no keys, and is not pressed", await row(3).locator("button").count() === 1 && await see(() => getComputedStyle(document.querySelectorAll(".this-day-row")[3]).cursor !== "pointer"));
  await row(3).locator(".this-day-words").click();
  is("the time and the zones of the clock go with what is asked", await see(() => {
    const [, { now, zone }] = window.FAKE_ASKED.find(([name]) => name === "this_day");
    return Math.abs(now - Date.now() / 1000) < 20 && zone.length > 0 && zone.every((one) => one.length === 2);
  }));
  // On a busy NAS the one that is asked for ahead can come after both. (What this computer has of Explore is no question to Navidrome.)
  is("it is asked for before Explore is, and not after it", /this_day,explore(,this_day)?$/.test(await see(() => window.FAKE_ASKED.filter(([name, given]) => /^(this_day|explore)$/.test(name) && !given.saved).map(([name]) => name).join())));
  is("each of its keys says for whom reads it aloud what it does, and for which day", await see(() => [...document.querySelectorAll(".this-day-row")[1].querySelectorAll("button")].map((one) => one.getAttribute("aria-label")).join(" | ")).then((all) => new RegExp(`^Open (\\w{3} \\d+, ${YEAR - 2}) in History \\| Play · \\1 \\| Play Next · \\1 \\| Play Last · \\1$`).test(all)));

  // Playing it.
  await key(1, "Play").click();
  is("Play plays that day, from its first song", await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play")) && await see((year) => {
    const [, { day }] = window.FAKE_ASKED.find(([name]) => name === "this_day_songs"), [, { songs, at, from }] = window.FAKE_ASKED.find(([name]) => name === "queue_play");
    return day === (year - 2) * 1000 + 1 && songs.length === 140 && at === 0 && from.kind === "history" && new RegExp(`^\\w{3} \\d+ ${year - 2}$`).test(from.id) && new RegExp(`^\\w{3} \\d+, ${year - 2}$`).test(from.name) && from.cover === "c-0";
  }, YEAR));
  is("what is heard more than once stands in it as often", await see(() => { const [, { songs }] = window.FAKE_ASKED.find(([name]) => name === "queue_play"); return songs.filter((song) => song.id === "s-3").length === 4; }));
  await wait(700);
  await row(0).locator(".this-day-words").click();
  await until(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length === 2);
  is("a press anywhere in the row plays it as well", (await asked("queue_play")).at(-1).songs.length === 41);

  // Twice is once.
  for (const apart of [0, 60, 150, 300]) {
    await wait(700);
    const before = (await asked("queue_play")).length, at = await key(2, "Play").boundingBox();
    await page.mouse.click(at.x + 10, at.y + 10);
    await wait(apart);
    await page.mouse.click(at.x + 10, at.y + 10);
    await wait(300);
    is(`two presses ${apart} ms apart play it once`, (await asked("queue_play")).length === before + 1);
  }
  await wait(600);
  await see(() => { window.FAKE_SLOW_SONGS = (day) => (day % 1000 === 1 ? 1300 : 700); });
  const before = (await asked("queue_play")).length;
  await key(1, "Play").click();
  is("a day that takes its time says so in its row", await did(1, "Getting the songs."));
  await key(1, "Play").click();
  await key(0, "Play").click();
  await wait(1600);
  is("of two days pressed one after the other the last one plays, whichever comes first", (await asked("queue_play")).slice(before).map((one) => one.songs.length).join() === "41");
  is("and both rows are as they were", (await rows()) === said && await see(() => [...document.querySelectorAll(".this-day-did")].every((one) => one.textContent === "")));
  await see(() => { delete window.FAKE_SLOW_SONGS; });

  // Into the queue.
  await wait(600);
  await key(0, "Play Next").click();
  is("Play Next says in the row that it plays next", await did(0, "Plays next.") && await see(() => { const { songs, next } = window.FAKE_ASKED.find(([name]) => name === "queue_add")[1]; return songs.length === 41 && next === true; }));
  await wait(600);
  await key(0, "Play Last").click();
  is("Play Last puts it at the end", await did(0, "At the end of the queue.") && (await asked("queue_add")).at(-1).next === false);
  is("a moment later the row is as it was", await until(() => !document.querySelector(".this-day-did").textContent && !document.querySelector(".this-day-much").matches(".is-away"), null, 7000));
  await see(() => { const { core } = window.__TAURI__, real = core.invoke; core.invoke = (name, ...given) => (/^queue_(add|play)$/.test(name) ? Promise.reject("The queue is full. It holds 10,000 songs.") : real(name, ...given)); core.real = real; });
  await key(2, "Play Next").click();
  is("a queue that is full says so there", await did(2, "The queue is full. It holds 10,000 songs.") && await see(() => document.querySelectorAll(".this-day-did")[2].classList.contains("is-wrong")));
  await see(() => { window.__TAURI__.core.invoke = window.__TAURI__.core.real; window.FAKE_SOME_SONGS = 0; });
  await wait(600);
  await key(2, "Play").click();
  is("a day whose songs are gone says so", await did(2, "Not in your library any more."));
  await see(() => { window.FAKE_SOME_SONGS = 100; });
  await key(1, "Play").click();
  is("and one that lost some says how many there were", await did(1, "100 of 140 songs were found."));
  await see(() => { delete window.FAKE_SOME_SONGS; });

  // The year.
  await row(1).locator(".this-day-year").click();
  is("a press on the year opens History at that day", await until((year) => document.querySelector(".past-ask .field") && new RegExp(`^\\w{3} \\d+ ${year}$`).test(document.querySelector(".past-ask .field").value) && document.querySelector(".past-view.is-on").textContent.startsWith("Day by day"), YEAR - 2));
  await page.click("#back");
  is("and Back is where it was", await stands() === UNDER && (await rows()) === said);
  // What the Rust side answers to a day that was played: its songs, and where they are from.
  await see((year) => {
    const { songs, from } = window.FAKE_ASKED.filter(([name]) => name === "queue_play").at(-1)[1];
    window.FAKE_PLAYER({}, { songs, serials: songs.map((unused, at) => at + 1), at: 0, from: { ...from, id: from.id.replace(/\d+$/, year), name: from.name.replace(/\d+$/, year) } });
  }, YEAR - 1);
  is("the queue says from which day it is", await until((year) => new RegExp(`^\\w{3} \\d+, ${year}$`).test(document.querySelector(".queue-part.is-from .link")?.textContent), YEAR - 1));
  await page.click(".queue-part.is-from .link");
  is("and leads to that day in History", await until((year) => document.querySelector(".past-ask .field") && new RegExp(`^\\w{3} \\d+ ${year}$`).test(document.querySelector(".past-ask .field").value), YEAR - 1));
  await page.click("#back");
  await until(() => shown && here.kind === "explore");

  // The keyboard.
  await row(0).locator(".this-day-year").focus();
  const tab = process.platform === "darwin" ? "Alt+Tab" : "Tab", names = [];
  for (let n = 0; n < 5; n += 1) {
    names.push(await see(() => (document.activeElement.getAttribute("aria-label") || "").split(/ · | \w{3} \d/)[0]));
    await page.keyboard.press(tab);
  }
  is(`Tab goes through a row and on to the next (${names})`, names.join() === "Open,Play,Play Next,Play Last,Open");
  await wait(600);
  const plays = (await asked("queue_play")).length;
  await key(2, "Play").focus();
  await page.keyboard.press("Enter");
  is("Enter plays it once", await until((plays) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length === plays + 1, plays));
  await page.close();
  }

  // The page drawn again, more years than fit, and none.
  if (part("thisday-again")) {
  await explore({ FAKE_YEARS: Array.from({ length: 10 }, (unused, n) => [YEAR - 1 - n, 20 + n, 20 + n, ["Mira Vale"], 3]) });
  const years = () => page.locator(".this-day-row").count();
  is("of ten years the first three are there, and a key for the rest", await years() === 3 && (await page.locator(".this-day .past-more").innerText()).replace(/[[\]\s]+/g, " ").trim().toLowerCase() === "more · 7");
  await shot(page, "thisday-ten");
  await page.locator(".this-day .past-more").focus();
  await page.keyboard.press("Enter");
  is("it brings them, and the keyboard goes on with them", await years() === 10 && !(await page.locator(".this-day .past-more").count()) && await see(() => document.activeElement === document.querySelectorAll(".this-day-row")[3]));
  await wait(500);
  await shot(page, "thisday-ten-all");
  await see(() => { document.querySelector(".this-day").kept = true; document.querySelector(".this-day-row").kept = true; });
  await see(() => refresh());
  await wait(300);
  is("asked for again with nothing new, nothing is drawn", await years() === 10 && await see(() => document.querySelector(".this-day-row").kept === true));
  await page.getByRole("button", { name: "Get a new one" }).click();
  await until(() => here.marks[0].endsWith(" m1"));
  is("with another mix the card is the same one, where it was", await stands() === UNDER && await years() === 10 && await see(() => document.querySelector(".this-day-row").kept === true && getComputedStyle(document.querySelector(".this-day")).opacity === "1"));
  await see(() => { window.FAKE_YEARS[0][1] = 99; window.FAKE_YEARS[0][2] = 99; return refresh(); });
  is("what changed is drawn", await until(() => document.querySelector(".this-day-much").textContent === "99 listens") && await years() === 10);
  // Each number of years: one more than three is shown as well.
  for (const [many, first, more] of [[1, 1, 0], [3, 3, 0], [4, 4, 0], [5, 3, 1]]) {
    await see((many) => { window.FAKE_YEARS = window.FAKE_YEARS.slice(0, 1).concat(Array.from({ length: many - 1 }, (unused, n) => [2020 - n, 3, 3, ["Mira Vale"], 1])); }, many);
    await page.click("#go-library");
    // (an Explore of its own: on the one that was left, More was pressed, and it stays so)
    await see(() => stood.clear());
    await page.click("#go-explore");
    is(`with ${many} there ${first === 1 ? "is" : "are"} ${first}`, await until(([first, more]) => document.querySelectorAll(".this-day-row").length === first && document.querySelectorAll(".this-day .past-more").length === more, [first, more]));
    if (many === 1) await shot(page, "thisday-one");
  }
  // Somebody else signs in while an answer is still on its way.
  await see(() => { window.FAKE_SLOW_DAY = 600; window.FAKE_YEARS = [[2020, 5, 5, ["Of Somebody Else"], 1]]; });
  await see(() => { askThisDay(); window.FAKE_SLOW_DAY = 0; window.FAKE_YEARS = [[2021, 6, 6, ["Mira Vale"], 1]]; openThisDay(); });
  await page.click("#go-library");
  await page.click("#go-explore");
  await wait(900);
  is("an answer for whoever signed out meanwhile is not shown", (await rows()) === "2021 | Mira Vale | 6 listens" && await see(() => thisDayKnown.years[0].year) === 2021);
  // None.
  await see(() => { window.FAKE_YEARS = []; });
  await page.click("#go-library");
  await page.click("#go-explore");
  await until(() => document.querySelector("#view > .this-day").hidden);
  is("a date with nothing has no card, no heading and no room for one", await stands() === "hidden" && await see(() => {
    const [head, next] = [document.querySelector("#view .album-head"), document.querySelector("#view > p.ma-label")], card = document.querySelector(".this-day");
    const gap = () => next.getBoundingClientRect().top - head.getBoundingClientRect().bottom, was = gap();
    const after = card.nextSibling;
    card.remove();
    const now = gap();
    view.insertBefore(card, after);
    return was === now;
  }));
  await shot(page, "thisday-none");
  await see(() => { delete window.FAKE_YEARS; window.FAKE_NO_DAY = "Atlas can't be reached."; });
  await page.click("#go-library");
  await page.click("#go-explore");
  await wait(300);
  is("when it can't be had there was a card for today already, and it stays", await stands() === "hidden" || await stands() === UNDER);
  await page.close();

  await explore({ FAKE_NO_DAY: "Atlas can't be reached." });
  await wait(300);
  is("when it can't be had Explore is there without it, and says nothing of it", await stands() === "hidden" && await see(() => byId("library-said").textContent === "" && document.querySelectorAll("#view .card").length > 8 && /on this day: Atlas can't be reached/.test(byId("log").textContent)));
  await see(() => { delete window.FAKE_NO_DAY; });
  await page.click("#go-library");
  await page.click("#go-explore");
  is("and the next time it is asked for again", await until(() => document.querySelectorAll(".this-day-row").length === 4));
  await page.click("#go-library");
  await page.click("#go-explore");
  is("from then on it is under the mix, once", await stands() === UNDER && await see(() => document.querySelectorAll(".this-day").length === 1));

  await page.close();
  }

  // The bar is the remote control of another device (connect.js): a day that is played here brings it back to this PC.
  if (part("thisday-devices")) {
  await explore();
  const holds = async () => {
    await see(() => {
      const song = { id: "s-31", title: "Lanterns", artist: "Tall Houses", album: "Low Rooms", albumId: "al-31", cover: "al-31", length: 200 };
      const mac = { device: "mac", here: true, name: "MacBook Pro", kind: "mac", takes: ["play", "pause"], playing: true, at: 4, repeat: "off", shuffle: false, song, sound: "FLAC 24/96", queue: { stamp: "a", index: 2, of: 12 } };
      window.FAKE_FAR_LIST = { me: "pc", name: "This PC", on: true, devices: [{ device: "pc", here: true, name: "This PC", kind: "windows" }, mac] };
      FAKE_EMIT("connect", window.FAKE_FAR_LIST);
    });
    await until(() => farOthers().length === 1);
    return see(() => { far.held = "mac"; drawFar(); return Boolean(farHeld()); });
  };
  is("the bar stands for the Mac", await holds());
  await key(0, "Play Next").click();
  is("Play Next leaves it there", await did(0, "Plays next.") && await see(() => far.held === "mac"));
  await key(0, "Play").click();
  is("Play brings it back to this PC", await until(() => far.held === null) && (await asked("queue_play")).length === 1);
  is("it is pressed again", await holds());
  await see(() => hearSong({ id: "s-1", title: "One" }, 12));
  is("and so does a song that is heard from a line in it", await see(() => far.held === null) && (await asked("queue_hear")).length === 1);
  await page.close();
  }

  // Presses that come where or when they were not meant.
  if (part("thisday-presses")) {
  const ten = Array.from({ length: 10 }, (unused, n) => [YEAR - 1 - n, 20 + n, 20 + n, ["Mira Vale"], 3]);
  for (const [width, height] of [[1440, 900], [1280, 720], [800, 700]]) {
    await explore({ FAKE_YEARS: ten }, { width, height });
    const more = page.locator(".this-day .past-more");
    await more.scrollIntoViewIfNeeded();
    const at = await more.boundingBox();
    await page.mouse.click(at.x + 20, at.y + at.height / 2);
    await wait(160);
    await page.mouse.click(at.x + 20, at.y + at.height / 2);
    await wait(300);
    is(`More pressed twice shows the years and leads nowhere, at ${width} by ${height}`, await page.locator(".this-day-row").count() === 10 && await see(() => here.kind === "explore") && (await asked("queue_play")).length === 0);
    await wait(400);
    await row(4).locator(".this-day-year").click();
    is("a moment later its years are pressed as always", await until(() => here.kind === "history"));
    await page.close();
  }
  await explore({ FAKE_YEARS: ten });
  await page.locator(".this-day .past-more").focus();
  await page.keyboard.press("Enter");
  await wait(150);
  await page.keyboard.press("Enter");
  await wait(700);
  await page.keyboard.press("Enter");
  await wait(200);
  is("nor does Enter, twice or later", await page.locator(".this-day-row").count() === 10 && await see(() => here.kind === "explore") && (await asked("queue_play")).length === 0);
  await page.keyboard.press("Tab");
  is("and Tab goes on to the first year that came", await see(() => document.activeElement === document.querySelectorAll(".this-day-year")[3]));
  await page.close();

  // Beside a key.
  await explore();
  const next = await key(0, "Play Next").boundingBox(), last = await key(0, "Play Last").boundingBox(), its = await row(0).boundingBox();
  await page.mouse.click((next.x + next.width + last.x) / 2, next.y + next.height / 2);
  await page.mouse.click(next.x + next.width / 2, its.y + 12);
  await wait(200);
  is("a press between the keys, or just over one, does nothing", last.x > next.x + next.width && (await asked("this_day_songs")).length === 0);

  // Another key is another wish.
  await see(() => { window.FAKE_SLOW_SONGS = () => 900; });
  await key(0, "Play Last").click();
  await wait(400);
  await key(0, "Play").click();
  await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play"));
  await wait(400);
  is("Play after Play Last plays the day, and does not add it as well", (await asked("queue_play")).length === 1 && (await asked("queue_add")).length === 0 && await see(() => document.querySelector(".this-day-did").textContent === ""));
  await see(() => { delete window.FAKE_SLOW_SONGS; });
  await wait(600);
  await key(0, "Play Next").click();
  await wait(250);
  await key(0, "Play").click();
  is("so it does when the first was done at once", await until(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length === 2) && (await asked("queue_add")).length === 1);

  // Something else is played while the songs of a day are fetched.
  await wait(600);
  await see(() => { window.FAKE_SLOW_SONGS = () => 900; });
  const from = async (does) => {
    const before = (await asked("queue_play")).length;
    await key(0, "Play").click();
    await wait(300);
    await does();
    await wait(1200);
    return (await asked("queue_play")).slice(before).map((one) => one.from?.name).join();
  };
  const mix = await from(() => page.getByRole("button", { name: "Play · Daily mix" }).click());
  is(`the mix pressed after a day plays on (${mix})`, mix === "Daily mix" && await see(() => document.querySelector(".this-day-did").textContent === ""));
  const song = await from(() => see(() => playFromQueue({ dataset: { at: "1" } }, { id: "s-1" })));
  is(`and so does a song of the queue (${song})`, song === "" && (await asked("queue_jump")).length === 1);
  const adds = (await asked("queue_add")).length;
  const other = await from(async () => {
    await key(1, "Play Next").click();
    await see(async () => showSession(await window.__TAURI__.core.invoke("session")));
  });
  is(`for somebody who signed in meanwhile nothing is played and nothing added (${other})`, other === "" && (await asked("queue_add")).length === adds);
  await page.close();
  }

  // New listens, and a list that ends too early.
  if (part("thisday-listens")) {
  const OLD = [[2024, 5, 0, ["Outsider"], 0], [2022, 9, 9, ["Ines Duarte"], 1]], FULL = [[2024, 6, 6, ["Outsider"], 1], [2022, 9, 9, ["Ines Duarte"], 1]];
  await explore({ FAKE_YEARS: OLD, FAKE_SLOW_LOOK: 300, FAKE_NEW_LISTENS: true, FAKE_BROUGHT: { FAKE_YEARS: FULL } });
  await until(() => document.querySelectorAll(".this-day-row").length === 2);
  await see(() => {
    document.querySelectorAll(".this-day-row")[1].kept = true;
    window.FAINT = 0;
    const look = () => { const card = document.querySelector(".this-day"); if (card && Number(getComputedStyle(card).opacity) < 1) window.FAINT += 1; requestAnimationFrame(look); };
    setTimeout(look, 0);
  });
  is("Atlas is asked for new listens from Explore too, once", await until(() => document.querySelector(".this-day-much").textContent === "6 listens") && (await asked("history_look")).length === 1);
  await wait(400);
  is("only the row that changed is drawn, and the card does not blink", await see(() => document.querySelectorAll(".this-day-row")[1].kept === true && window.FAINT === 0 && document.querySelectorAll(".this-day-row")[0].querySelectorAll("button").length === 4));

  // They come while another page is on show.
  await page.click("#go-history");
  await until(() => shown && here.kind === "history");
  await see(async () => { window.FAKE_BROUGHT = { FAKE_YEARS: [[2024, 7, 7, ["Outsider"], 1]] }; lookedAt = -Infinity; await lookForListens(); });
  await page.click("#back");
  is("what History brought is there when Back leads to Explore", await until(() => document.querySelector(".this-day-much")?.textContent === "7 listens" && document.querySelectorAll(".this-day-row").length === 1));
  // And where no Back leads to it any more: Explore stands behind its tab as it was left.
  await page.click("#go-history");
  await until(() => shown && here.kind === "history");
  await see(async () => { trail.length = 0; window.FAKE_BROUGHT = { FAKE_YEARS: [[2024, 8, 8, ["Outsider"], 1]] }; lookedAt = -Infinity; await lookForListens(); });
  is("and when its tab is pressed, at once and only one of it", await until(() => stood.get("explore").place.thisDay.card.textContent.includes("8 listens")) && await see(() => { byId("go-explore").click(); return shown && here.kind === "explore" && document.querySelectorAll(".this-day").length === 1 && document.querySelector(".this-day-much").textContent === "8 listens"; }));
  await page.close();

  // This computer has a copy of Explore from earlier today: it stands there at once, and the card comes with it.
  await explore({ FAKE_AT_HAND: true, FAKE_FAR: 500 });
  is("on an Explore that this computer has a copy of it is there too", await until(() => here.saved === false && document.querySelectorAll(".this-day").length === 1 && document.querySelectorAll(".this-day-row").length === 4));
  await page.close();

  // Atlas is still at it: it is looked again, on Explore as on History.
  await explore({ FAKE_YEARS: [], FAKE_LOOKS_ON: true, FAKE_BEHIND: true });
  await until(() => window.FAKE_ASKED.some(([name]) => name === "history_look"));
  await see(() => { Object.assign(window, { FAKE_LOOKS_ON: false, FAKE_NEW_LISTENS: true, FAKE_BROUGHT: { FAKE_YEARS: [[2024, 7, 7, ["Outsider"], 1]], FAKE_BEHIND: false } }); });
  is("when Atlas is still getting them, the card comes once it is done", await until(() => document.querySelectorAll(".this-day-row").length === 1, null, 11000) && (await asked("history_look")).length === 2);
  await page.close();

  // Show me, while the list is too short to say that there was nothing.
  const shows = async (given) => {
    page = await open(WIDE, "", true);
    await see((given) => { Object.assign(window, given); thisDayAsked = thisDayKnown = null; }, given);
    await see(() => { window.SAID = new Set(); new MutationObserver(() => window.SAID.add(byId("library-said").textContent)).observe(byId("library-said"), { childList: true }); showThisDay(); });
  };
  const line = () => see(() => byId("library-said").textContent);
  await shows({ FAKE_YEARS: [], FAKE_BEHIND: true, FAKE_SLOW_LOOK: 1500, FAKE_NEW_LISTENS: true, FAKE_BROUGHT: { FAKE_YEARS: FULL, FAKE_BEHIND: false } });
  is("Show me waits for listens that are being asked for", await until(() => byId("library-said").textContent === "Getting what you listened to."));
  is("and never says that there was nothing", await until(() => document.querySelectorAll(".this-day-row").length === 2) && (await wait(300), await line()) === "" && await see(() => ![...window.SAID].some((one) => one.startsWith("You played nothing"))));
  is("the card is under the mix then, where the release says it is", await stands() === UNDER);
  await page.close();
  await shows({ FAKE_YEARS: [], FAKE_BEHIND: true, FAKE_LOOKS_ON: true });
  is("when Atlas is not done, it says so", await until(() => /^Not all you listened to is here yet\. Once it is, what you played on \w+ \d+ in other years stands here\.$/.test(byId("library-said").textContent)));
  await see((years) => { Object.assign(window, { FAKE_LOOKS_ON: false, FAKE_NEW_LISTENS: true, FAKE_BROUGHT: { FAKE_YEARS: years, FAKE_BEHIND: false } }); }, FULL);
  is("and that goes when the card comes", await until(() => document.querySelectorAll(".this-day-row").length === 2, null, 11000) && await line() === "");
  await page.close();
  await shows({ FAKE_YEARS: [], FAKE_BEHIND: true });
  is("when Atlas has nothing more, there was nothing", await until(() => byId("library-said").textContent.startsWith("You played nothing")));
  await page.close();
  await shows({ FAKE_SLOW_DAY: 900 });
  is("a card that comes late comes under the mix for whoever asked to be shown it", await until(() => document.querySelectorAll(".this-day-row").length === 4) && await stands() === UNDER);
  await page.close();

  // Covers that did not come.
  page = await open({ width: 1440, height: 900 }, "", true);
  let gone = true;
  await page.route("**/cover/**", (route) => (gone ? route.fulfill({ status: 404, body: "" }) : route.fallback()));
  await page.click("#go-explore");
  // All of them: one that is still being asked for would fail after the page asked again.
  is("covers that do not come are marked", await until(() => document.querySelectorAll(".this-day-covers .is-missing").length === 9));
  gone = false;
  await see(() => refreshLibrary());
  is("covers that did not come are asked for again with the page's others", await until(() => document.querySelectorAll(".this-day-covers .cover").length === 9 && [...document.querySelectorAll(".this-day-covers .cover")].every((one) => one.complete && one.naturalWidth && !one.matches(".is-missing"))));
  await page.close();
  }

  // The first time the listens may take a minute.
  if (part("thisday-late")) {
  await explore({ FAKE_DAY_HELD: true });
  const [cards, waited] = await see(() => [document.querySelectorAll("#view .card").length, byId("library-said").textContent]);
  is("Explore does not wait for it", cards > 8 && waited === "" && await stands() === "hidden");
  await see(() => setTimeout(() => Object.assign(window, { FAKE_DAY_HELD: false, FAKE_SLOW_DAY: 900 }), 500));
  const first = await frames(1500);
  is(`when it comes nothing on the page moves (it came after ${first.came} ms, ${first.moved} moved)`, first.came > 200 && first.moved === 0);
  is("it stands at the end then", (await stands()) === `${await see(() => document.querySelector(".this-day").previousElementSibling.textContent)}, nothing`);
  await page.locator(".this-day").scrollIntoViewIfNeeded();
  await wait(400);
  await shot(page, "thisday-late");
  await page.getByRole("button", { name: "Get a new one" }).evaluate((one) => one.click());
  await until(() => here.marks[0].endsWith(" m1"));
  is("and stays there while the page does", (await stands()).endsWith(", nothing"));
  await page.click("#go-library");
  await page.click("#go-explore");
  await until(() => shown && here.kind === "explore");
  is("the next time it is under the mix at once, though the answer takes as long", await stands() === UNDER);
  const second = await frames(1300);
  is("and nothing moves when that comes", second.moved === 0 && second.came < 100);

  // Whoever leaves before it comes.
  await see(() => { window.FAKE_YEARS = [[2020, 7, 7, ["Mira Vale"], 1]]; });
  await page.click("#go-library");
  await page.click("#go-explore");
  await until(() => shown && here.kind === "explore");
  await page.click("#go-library");
  await until(() => shown && here.kind === "library");
  // What it says, and not its whole markup: a cover of its own may still come.
  const albums = await see(() => view.textContent);
  await wait(1200);
  const now = await see(() => view.textContent);
  is(`an answer that comes late lands on no other page${now === albums ? "" : `: it said "${albums.slice(0, 300)}", and then "${now.slice(0, 300)}"`}`, await see(() => here.kind === "library" && !document.querySelector(".this-day")) && now === albums);
  await page.click("#back");
  await until(() => here.kind !== "library");
  is("but Back has it", (await rows()).startsWith("2020 | Mira Vale"));
  await page.close();

  // Explore may be there before it, as it is without a connection.
  await explore({ FAKE_FAST_EXPLORE: true, FAKE_SLOW_DAY: 40 });
  const near = await frames(600);
  is("nothing moves either when Explore is only a moment earlier", near.moved === 0 && await until(() => document.querySelector(".this-day-row")));
  await page.close();
  page = await open(WIDE, "", true);
  is("a moment after the library opened it is known, before anybody goes to Explore", await until(() => thisDayKnown) && (await asked("this_day")).length === 1);
  await see(() => { window.FAKE_FAST_EXPLORE = true; window.FAKE_SLOW_DAY = 500; });
  await page.click("#go-explore");
  is("so it is under the mix the first time too", await until(() => shown && here.kind === "explore") && await stands() === UNDER);
  await page.close();
  }

  // Its own page, when the songs of a year can't be had.
  if (part("thisday-some")) {
  page = await open(WIDE);
  await see((year) => {
    const { core } = window.__TAURI__, real = core.invoke;
    window.NO_YEAR = year;
    core.invoke = (name, ...given) => (name === "this_day_songs" && Math.floor(given[0].day / 1000) === window.NO_YEAR ? Promise.reject("Navidrome can't be reached right now.") : real(name, ...given));
    go({ kind: "thisday" });
  }, YEAR - 1);
  const many = () => see(() => [...document.querySelectorAll(".this-day-year-part")].map((one) => one.querySelectorAll(".track").length).join());
  const says = (words) => until((words) => byId("library-said").textContent === words, words);
  is("the other years are there, and the one that is not says why", await until(() => shown && here.kind === "thisday" && document.querySelectorAll("#view .track").length === 49) && (await many()) === "0,40,9,0" && await see(() => document.querySelector(".this-day-year-part .tracks").textContent === "Navidrome can't be reached right now."));
  await shot(page, "thisday-some");
  await page.locator("#view .about").getByRole("button", { name: "Play · On this day" }).click();
  is("Play plays what came, and says how much of it that is", await says("49 of 89 songs were found.") && (await asked("queue_play")).at(-1).songs.length === 49);
  await page.locator(".this-day-year-part").nth(2).locator(".track-title").nth(4).click();
  await until(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length === 2);
  is("a song that is pressed is the one that plays", (await asked("queue_play")).at(-1).at === 44);
  await see(() => { window.NO_YEAR = 0; });
  await page.locator("#view .about").getByRole("button", { name: "Play · On this day" }).click();
  await until(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length === 3);
  is("the next press asks for it again, and plays all of it", (await asked("queue_play")).at(-1).songs.length === 89 && await says("") && (await many()) === "40,40,9,0");
  const songs = (await asked("this_day_songs")).length;
  await page.locator("#view .about").getByRole("button", { name: "Play Next" }).click();
  is("what is there is not asked for again", await says("89 songs added to the queue, to play next.") && (await asked("this_day_songs")).length === songs);
  await page.close();
  }

  // Joey, Jan 2, 2027, to the bookmark of History for the songs of a day that are not in the library: "Yes".
  if (part("thisday-missing")) {
  const years = [[YEAR - 1, 16, 9, ["Ines Duarte"], 2, { missing: 4 }], [YEAR - 2, 5, 0, ["Outsider"], 0, { missing: 4 }], [YEAR - 4, 6, 6, ["Mira Vale"], 1]];
  // Opens the page. The songs take so long.
  const start = async (size, hash, long = 0) => {
    page = await open(size, hash);
    await see(([years, long, one]) => {
      Object.assign(window, { FAKE_YEARS: years, FAKE_SLOW_SONGS: () => long });
      window.FAKE_WANTED[`Missing 2 of ${one}`] = "w-2";
      thisDayAsked = thisDayKnown = null;
      go({ kind: "thisday" });
    }, [years, long, YEAR - 1]);
    await until(() => shown && here.kind === "thisday" && document.querySelectorAll(".this-day-year-part").length === 3);
  };
  const there = () => until(() => document.querySelectorAll("#view .track").length === 15 && document.querySelectorAll("#view .absent").length === 8);
  // Each year's rows: a song by its number, one that is missing by "-".
  const drawn = () => see(() => [...document.querySelectorAll(".this-day-year-part")].map((year) => [...year.querySelectorAll(".track, .absent")].map((row) => (row.matches(".track") ? row.querySelector(".track-number").textContent : `-${row.querySelector(".track-number").textContent}`)).join(" ")));
  const grey = (nth) => page.locator("#view .absent").nth(nth);
  // Of each grey row: what it says, and its bookmark.
  const marks = () => see(() => [...document.querySelectorAll("#view .absent")].map((row) => { const key = row.querySelector(".want-key"); return `${row.querySelector(".absent-line").textContent}${key ? (key.classList.contains("is-on") ? " *" : " o") : ""}`; }));
  const NOT = "Not in your library", ON = "On your wishlist";
  await start(WIDE, "", 900);
  const tops = () => see(() => [...document.querySelectorAll(".this-day-year-part")].map((one) => Math.round(one.getBoundingClientRect().top)).join());
  const empty = await tops(), waits = await see(() => document.querySelectorAll("#view .absent").length === 0);
  is("the songs that are not in the library stand among the others, in the order they were heard, and have no number", await there() && JSON.stringify(await drawn()) === JSON.stringify(["1 2 3 - 4 5 6 - 7 8 9 - -", "- - - -", "1 2 3 4 5 6"]));
  await wait(400);
  is(`their room is there before they are (${empty} and ${await tops()})`, waits && (await tops()) === empty);
  await see(() => { delete window.FAKE_SLOW_SONGS; });
  is("each year is asked for them, also one with nothing else", await see(() => { const all = window.FAKE_ASKED.filter(([name]) => name === "this_day_songs").map(([, given]) => given); return all.length === 3 && all.every((one) => one.once && one.missing === true); }));
  is("the numbers are those of the songs that are here", (await page.locator("#view .about .ma-data").first().innerText()).toLowerCase().replace(/\s+/g, " ") === "15 songs // 3 years");
  is("each says what it is and has the bookmark, lit where it is wanted already, and none where nobody knows whose it is", await until(() => document.querySelector("#view .absent .want-key.is-on")) && JSON.stringify(await marks()) === JSON.stringify([`${NOT} o`, `${ON} *`, NOT, `${NOT} o`, `${NOT} o`, `${NOT} o`, NOT, `${NOT} o`]));
  // The pictures have the grey rows in them.
  const pictured = async (name) => {
    await see(() => document.querySelectorAll("#view .absent")[3].scrollIntoView({ block: "center" }));
    await wait(200);
    await shot(page, name);
  };
  await pictured("thisday-missing");
  await grey(0).locator(".want-key").click();
  is("a press puts it on the wishlist, as in History", await until(() => document.querySelector("#view .absent .want-key").matches(".is-on")) && (await marks())[0] === `${ON} *` && await see((year) => { const [{ what }] = window.FAKE_ASKED.filter(([name]) => name === "want_add").map(([, given]) => given); return what.kind === "song" && what.title === `Missing 1 of ${year}` && what.artist === "Outsider" && what.album === "Elsewhere" && what.source === "stats"; }, YEAR - 1));
  await grey(0).locator(".want-key").click();
  is("and another takes it off again", await until(() => !document.querySelector("#view .absent .want-key").matches(".is-on")) && (await marks())[0] === `${NOT} o` && (await asked("want_remove")).length === 1);
  // (scrolled to first: a page that moves under the menu takes it away)
  await grey(3).scrollIntoViewIfNeeded();
  await wait(300);
  await grey(3).click({ button: "right" });
  is("the right button has the bookmark, and no more", await until(() => document.querySelector(".edit-row")?.checkVisibility()) && (await page.locator(".edit-row").allInnerTexts()).map((one) => one.trim()).join() === "Want it");
  await page.keyboard.press("Escape");
  await grey(3).locator(".absent-title").dblclick();
  await wait(300);
  is("the row itself plays nothing", (await asked("queue_play")).length === 0);

  // What is played, lined up and picked is what is here.
  const ours = (given) => given.songs.length === 15 && given.songs.every((song) => /^s-/.test(song.id));
  await page.locator("#view .about").getByRole("button", { name: "Play · On this day" }).click();
  await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play"));
  is("Play plays the others, and does not say that some were not found", ours((await asked("queue_play"))[0]) && await see(() => byId("library-said").textContent === ""));
  await page.locator("#view .about").getByRole("button", { name: "Play Next" }).click();
  await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_add"));
  is("so does Play Next", ours((await asked("queue_add"))[0]));
  for (const [year, nth, at] of [[0, 3, 3], [0, 8, 8], [2, 2, 11]]) {
    const before = (await asked("queue_play")).length, song = page.locator(".this-day-year-part").nth(year).locator(".track").nth(nth), title = await song.locator(".track-title").innerText();
    await wait(600);
    await song.locator(".track-title").click();
    await until((before) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length > before, before);
    const given = (await asked("queue_play")).at(-1);
    is(`a song behind missing ones plays the list from itself (${at + 1} of 15)`, ours(given) && given.at === at && given.songs[at].title === title);
  }
  await page.locator("#view .track").first().hover();
  await page.keyboard.press("Control+a");
  is("all that can be picked are the others", await see(() => document.querySelectorAll("#view .is-picked").length === 15 && !document.querySelector("#view .absent.is-picked")) && /^15 /.test(await page.locator(".several-said").innerText()));
  await page.keyboard.press("Escape");

  // Hidden and shown, where playlists do it.
  await page.click("#shows");
  is("the switch for them is under Show", /years show/i.test(await page.locator("#shows-menu").innerText()));
  await wait(400);
  await shot(page, "thisday-missing-menu");
  const gone = page.locator("#shows-menu").getByText("Songs that are not here yet");
  await gone.click();
  is("they can be hidden there", await see(() => [...document.querySelectorAll("#view .absent")].every((row) => !row.checkVisibility()) && localStorage.getItem("absent-songs") === "hidden"));
  await wait(200);
  await shot(page, "thisday-missing-hidden");
  await see(() => { window.FAKE_SLOW_SONGS = () => 900; thisDayKnown = null; here.marks = [""]; refresh(); });
  await until(() => !document.querySelector("#view .track"));
  const bare = await tops();
  await there();
  await wait(400);
  is("and then no room is kept for them", (await tops()) === bare);
  await see(() => { delete window.FAKE_SLOW_SONGS; });
  await gone.click();
  is("and shown again", await see(() => [...document.querySelectorAll("#view .absent")].every((row) => row.checkVisibility())));
  await page.keyboard.press("Escape");

  // In less room, and with the queue open.
  for (const [width, height] of SIZES.slice(2)) {
    await page.setViewportSize({ width, height });
    await wait(500);
    is(`nothing is cut off at ${width} by ${height}`, await see(() => { const box = byId("library").getBoundingClientRect(); return byId("library").scrollWidth <= byId("library").clientWidth && [...document.querySelectorAll("#view .absent")].every((row) => { const its = row.getBoundingClientRect(); return [...row.querySelectorAll("*")].every((one) => { const at = one.getBoundingClientRect(); return !at.width || (at.right <= Math.min(box.right, its.right) + 1 && at.bottom <= its.bottom + 1 && at.top >= its.top - 1); }); }); }));
    await pictured(`thisday-missing-${width}`);
  }
  await page.close();
  // Away from the NAS they are told and can't be wanted. Back again, the bookmarks are there and say how things stand.
  await start(WIDE, "#offline");
  is("without a connection the rows are there and the bookmarks are not", await there() && await see(() => [...document.querySelectorAll("#view .absent")].every((row) => row.checkVisibility() && !row.querySelector(".want-key")?.checkVisibility())) && (await asked("wanted_songs")).length === 0);
  await pictured("thisday-missing-offline");
  await see(() => { location.hash = "#connected"; });
  is("they come back with the connection, and the one that is wanted is lit", await until(() => [...document.querySelectorAll("#view .absent .want-key")].filter((key) => key.checkVisibility()).map((key) => Number(key.classList.contains("is-on"))).join("") === "010000", null, 12000));
  await page.close();
  }

  if (part("thisday-midnight")) {
  const dates = () => see(() => [document.querySelector("#view .about > .ma-label").textContent, ...[...document.querySelectorAll("#view .this-day-row")].map((one) => one.getAttribute("aria-label"))].join(" | "));
  const LAST = "Thursday, December 31 | Dec 31, 2025 | Dec 31, 2024 | Dec 31, 2022 | Dec 31, 2019", NEW = "Friday, January 1 | Jan 1, 2026 | Jan 1, 2025 | Jan 1, 2023 | Jan 1, 2020";
  const later = (minutes) => see((minutes) => { window.SHIFT += minutes * 60000; }, minutes);
  await explore({}, WIDE, "", { before: clock("2026-12-31T23:58:00") });
  is("before midnight it is that day's", (await dates()) === LAST);
  await later(3);
  is("a page that is left open over midnight becomes the new day's by itself", await until((wanted) => [document.querySelector("#view .about > .ma-label").textContent, ...[...document.querySelectorAll("#view .this-day-row")].map((one) => one.getAttribute("aria-label"))].join(" | ") === wanted, NEW, 8000) && await stands() === UNDER);
  const quiet = (await asked("explore")).length;
  await wait(5500);
  is("and is left alone from there on", (await asked("explore")).length === quiet);
  await page.close();

  // Explore lies under another page as the day turns.
  await explore({}, WIDE, "", { before: clock("2026-12-31T23:58:00") });
  await page.click("#go-library");
  await until(() => shown && here.kind === "library");
  await later(3);
  await wait(5400);
  await see(() => { window.FAKE_SLOW_DAY = 300; });
  const back = await see(async () => {
    const seen = new Set(), began = performance.now();
    byId("back").click();
    while (performance.now() - began < 1200) {
      const card = document.querySelector("#view .this-day-row");
      if (card && card.checkVisibility({ visibilityProperty: true })) seen.add(card.getAttribute("aria-label"));
      await new Promise(requestAnimationFrame);
    }
    return [...seen].join();
  });
  is(`Back does not show yesterday's for a moment (${back})`, back === "Jan 1, 2026" && (await dates()) === NEW);
  await page.close();

  // Explore is opened anew before the page notices the new day: what lies under it is yesterday's all the same. And the
  // new day's listens take long.
  await explore({}, WIDE, "", { before: clock("2026-12-31T23:58:00") });
  await page.click("#go-library");
  await until(() => shown && here.kind === "library");
  await later(3);
  await page.click("#go-explore");
  await until(() => shown && here.kind === "explore");
  await wait(5400);
  is("a tab that is pressed again after midnight has the new day", (await dates()) === NEW && await see(() => document.querySelectorAll(".this-day").length === 1 && !document.querySelector(".this-day").matches(".is-old")));
  await page.click("#back");
  await until(() => shown && here.kind === "library");
  await page.click("#back");
  is("and so has every Explore on the way back", await until(() => shown && here.kind === "explore") && (await dates()) === NEW);
  // The day turns while Explore stands behind its tab, and no Back leads to it.
  await page.click("#go-library");
  await until(() => shown && here.kind === "library");
  await see(() => { trail.length = 0; });
  await later(24 * 60);
  is("what stands behind its tab is asked for anew, too", await until(() => { const { place } = stood.get("explore"); return place.stale && place.thisDay.card.matches(".is-old"); }, null, 7500));
  await page.click("#go-explore");
  is("and has the next day when it is pressed", await until(() => document.querySelector("#view .about > .ma-label").textContent === "Saturday, January 2" && document.querySelector("#view .this-day-row")?.getAttribute("aria-label") === "Jan 2, 2026"));
  await see(() => { window.FAKE_SLOW_DAY = 4000; });
  await later(24 * 60);
  is("yesterday's goes though today's takes long", await until(() => !document.querySelector(".this-day").checkVisibility({ visibilityProperty: true }), null, 7500));
  is("and today's comes", await until(() => document.querySelector(".this-day").checkVisibility({ visibilityProperty: true }) && document.querySelector(".this-day-row").getAttribute("aria-label") === "Jan 3, 2026", null, 6000));
  await page.close();

  // It was asked for before midnight and comes after it.
  page = await open(WIDE, "", true, { before: clock("2026-12-31T23:59:30") });
  await see(() => { window.FAKE_SLOW_DAY = 700; });
  await page.click("#go-explore");
  await until(() => shown && here.kind === "explore");
  await later(1);
  const seen = await see(async () => {
    const seen = new Set(), began = performance.now();
    while (performance.now() - began < 2500) {
      const card = document.querySelector("#view .this-day-row");
      if (card && card.checkVisibility()) seen.add(card.getAttribute("aria-label"));
      await new Promise(requestAnimationFrame);
    }
    return [...seen].join();
  });
  is(`an answer from before midnight is not shown after it (${seen})`, seen === "Jan 1, 2026");
  await page.close();

  // The one question of the new day fails.
  await explore({}, WIDE, "", { before: clock("2026-12-31T23:58:00") });
  await see(() => { window.FAKE_NO_EXPLORE = "Navidrome does not answer."; });
  await later(3);
  is("a new day that can't be had says why", await until(() => byId("library-said").textContent === "Navidrome does not answer.", null, 8000));
  await see(() => { delete window.FAKE_NO_EXPLORE; });
  is("and is asked for again by itself", await until((wanted) => [document.querySelector("#view .about > .ma-label").textContent, ...[...document.querySelectorAll("#view .this-day-row")].map((one) => one.getAttribute("aria-label"))].join(" | ") === wanted, NEW, 8000) && await see(() => byId("library-said").textContent === ""));
  await page.close();

  // The keyboard is in a row as the day turns, and the new day has fewer years.
  await explore({}, WIDE, "", { before: clock("2026-12-31T23:58:00") });
  await key(1, "Play Next").focus();
  await see(() => { window.FAKE_YEARS = [[2024, 5, 5, ["Mira Vale"], 1], [2023, 5, 5, ["Mira Vale"], 1]]; });
  await see(() => { window.SEEN = []; const look = () => { const card = document.querySelector("#view > .this-day"); if (card) window.SEEN.push([Math.round(card.getBoundingClientRect().height), card.checkVisibility({ visibilityProperty: true })]); requestAnimationFrame(look); }; look(); });
  await later(3);
  await until(() => document.querySelector(".this-day-row").getAttribute("aria-label") === "Jan 1, 2024", null, 8000);
  is("the keyboard stays in the card as the day turns", await see(() => document.activeElement === document.querySelectorAll("#view > .this-day .this-day-in:not(.this-day-gone) > .this-day-row")[1]));
  await wait(700);
  const highs = (await see(() => window.SEEN.map(([high]) => high))).filter((high, at, all) => high !== all[at - 1]);
  is(`and the card gets its new height step by step (${highs.length} heights, ${highs[0]} to ${highs.at(-1)})`, highs.length > 6 && highs.every((high, at) => !at || high <= highs[at - 1]) && await see(() => window.SEEN.every(([, seen]) => seen)) && await see(() => !document.querySelector(".this-day-gone, .this-day.is-easing")));
  await page.getByRole("button", { name: "Get a new one" }).focus();
  await later(24 * 60);
  is("and stays in the page when what had it is another one's now", await until(() => document.querySelector("#view .about > .ma-label").textContent === "Saturday, January 2", null, 8000) && await see(() => document.activeElement === view));
  await page.close();

  // A new day with nothing.
  await explore({}, WIDE, "", { before: clock("2026-12-31T23:58:00") });
  await see(() => { window.FAKE_YEARS = []; });
  await later(3);
  is("a new day with nothing takes the card away", await until(() => document.querySelector(".this-day").hidden && document.querySelector("#view .about > .ma-label").textContent === "Friday, January 1", null, 8000));
  await page.close();
  }

  if (part("thisday-offline")) {
  await explore({}, WIDE, "#offline");
  is("without a connection it is there from what is kept", await until(() => document.querySelectorAll(".this-day-row").length === 4) && (await asked("history_look")).length === 0);
  await key(0, "Play").click();
  is("it plays what is on this computer, and says how much that is", await did(0, "3 of 41 songs are on this computer.") && (await asked("queue_play"))[0].songs.map((song) => song.id).join() === "s-1,s-3,s-24");
  await see(() => { window.FAKE_SOME_SONGS = 1; });
  await key(1, "Play Next").click();
  is("a day with none of it here says that it needs a connection", await did(1, "These songs need a connection.") && (await asked("queue_add")).length === 0);
  await shot(page, "thisday-offline");
  await page.close();
  // Set before anything runs: without a connection the first page may be Explore by itself.
  await explore({}, WIDE, "#offline", { before: () => { window.FAKE_NO_DAY = "What was listened to is not kept on this computer yet. Open this once while connected."; } });
  await wait(300);
  is("with nothing kept there is simply no card", await stands() === "hidden" && await see(() => byId("library-said").textContent === ""));
  await see(() => { delete window.FAKE_NO_DAY; location.hash = "#connected"; });
  is("and it comes by itself once there is a connection", await until(() => document.querySelectorAll(".this-day-row").length === 4 && document.querySelector(".this-day").checkVisibility(), null, 9000));
  await page.close();
  }

  // Show me, on the screen after the update.
  if (part("thisday-news")) {
  // By somebody who saw them all, or the newest one opens by itself.
  const seen = () => localStorage.setItem("news-seen", "99");
  const showMe = async () => {
    await see(() => openNews(NEWS.filter((one) => one.release === 2)));
    await until(() => newsIsOpen() && document.querySelector(".is-on > .news-words .ma-btn"));
    await wait(900);
    await page.locator(".news-thing.is-on .news-words .ma-btn").click();
  };
  const inSight = () => until(() => {
    const card = document.querySelector("#view .this-day"), at = card && card.getBoundingClientRect(), box = scroller().getBoundingClientRect();
    return !newsIsOpen() && here.kind === "explore" && at && at.height > 0 && at.top >= box.top - 1 && at.top + Math.min(at.height, 200) <= box.bottom + 1;
  });
  for (const [width, height] of [...SIZES, [900, 600]]) {
    page = await open({ width, height }, "", true, { releases: "real", before: seen });
    await wait(500);
    await showMe();
    is(`Show me leads to the card at ${width} by ${height}`, await inSight());
    await wait(700);
    await shot(page, `thisday-shown-${width}`);
    await page.close();
  }
  page = await open(WIDE, "", true, { releases: "real", before: seen });
  await wait(500);
  await see(() => { window.FAKE_SLOW_DAY = 2500; });
  await showMe();
  is("while the listens come it says so", await until(() => byId("library-said").textContent === "Getting what you listened to."));
  is("and goes to the card when it is there", await inSight() && await see(() => byId("library-said").textContent === ""));
  await page.click("#go-library");
  await see(() => { window.FAKE_SLOW_DAY = 0; window.FAKE_YEARS = []; });
  await showMe();
  is("on a date with nothing it says why there is no card", await until(() => /^You played nothing on \w+ \d+ in other years\. On a day that has something, it stands here\.$/.test(byId("library-said").textContent)));
  await wait(900);
  await shot(page, "thisday-shown-none");
  await page.click("#go-library");
  await see(() => { window.FAKE_NO_DAY = "Atlas can't be reached."; thisDayKnown = null; });
  await showMe();
  is("and when it could not be had, why", await until(() => byId("library-said").textContent === "Atlas can't be reached."));
  await page.close();
  }

  if (part("thisday-looks")) {
  const LONG = "A Band With A Long Name & The Orchestra Of The Quiet Hours feat. Somebody Else";
  const states = {
    usual: null,
    much: [[2025, 1204, 1140, [LONG], 4, { mostly: true, others: 131 }], [2024, 182, 182, [LONG, "The Quiet Hours", LONG], 4, { others: 40 }], [2022, 1, 1, ["Mira Vale"], 1], [2019, 1204, 0, [LONG], 0]],
  };
  for (const [width, height] of [...SIZES, [900, 600]]) {
    for (const [name, years] of Object.entries(states)) {
      await explore(years ? { FAKE_YEARS: years } : {}, { width, height });
      await until(() => document.querySelectorAll(".this-day-row").length === 4);
      await wait(500);
      let wrong = await outside();
      is(`${name}: all of it has room at ${width} by ${height}${wrong && `: ${wrong}`}`, !wrong);
      if (name === "usual") await shot(page, `thisday-${width}`);
      await page.locator(".this-day").evaluate((card) => card.scrollIntoView({ block: "center" }));
      await wait(200);
      await shot(page, `thisday-${name}-${width}`);
      // The longest thing it has to say of a press.
      const tall = () => see(() => [...document.querySelectorAll(".this-day-row")].map((one) => one.getBoundingClientRect().height).join());
      const before = await tall();
      await see(() => { const { core } = window.__TAURI__, real = core.invoke; core.invoke = (name, ...given) => (name === "queue_add" ? Promise.reject("The queue is full. It holds 10,000 songs.") : real(name, ...given)); });
      await key(2, "Play Next").click();
      await key(0, "Play Next").click();
      await until(() => document.querySelectorAll(".this-day-did.is-wrong").length === 2);
      wrong = await outside();
      is(`${name}: what came of a press is whole, and no row changes its height (${before})${wrong && `: ${wrong}`}`, !wrong && (await tall()) === before);
      await wait(300);
      if (width === 960) await shot(page, `thisday-${name}-said`);
      await page.click("#toggle-queue");
      await wait(700);
      wrong = await outside();
      is(`${name}: and with the queue ${width > 900 ? "shut" : "away"}${wrong && `: ${wrong}`}`, !wrong);
      await page.close();
    }
  }
  // A very wide window.
  await explore({}, { width: 2560, height: 1440 });
  await page.click("#toggle-queue");
  await wait(700);
  is("in a very wide window a row stays together", await see(() => [...document.querySelectorAll(".this-day-row.is-here")].every((one) => one.getBoundingClientRect().width <= 1100)));
  await shot(page, "thisday-2560");
  await page.close();
  // Where the names have no room it still says how many more there were.
  await explore({}, { width: 960, height: 640 });
  is("names that have no room are cut before how many more there were", await see(() => { const [names, more] = document.querySelectorAll(".this-day-who")[0].children; return names.scrollWidth > names.clientWidth && more.scrollWidth <= more.clientWidth && more.textContent === " and 6 more" && more.getBoundingClientRect().right <= more.parentNode.getBoundingClientRect().right + 1; }));
  await page.close();
  // The drawing on the update screen has nothing smaller than the smallest letters there are.
  for (const [width, height] of [...SIZES, [900, 600]]) {
    page = await open({ width, height }, "", true, { releases: "real", before: () => localStorage.setItem("news-seen", "99") });
    await see(() => openNews(NEWS.filter((one) => one.release === 2)));
    await wait(1500);
    is(`the month on the leaf can be read at ${width} by ${height}`, await see(() => [...document.querySelectorAll(".drawn-leaf")].every((leaf) => { const month = leaf.querySelector("i"), day = leaf.querySelector("b"), box = leaf.getBoundingClientRect(); return parseFloat(getComputedStyle(month).fontSize) >= 11 && month.scrollWidth <= month.clientWidth && day.getBoundingClientRect().top >= month.getBoundingClientRect().bottom - 1 && day.getBoundingClientRect().bottom <= box.bottom; })));
    await shot(page, `thisday-release-${width}`);
    await page.close();
  }
  // Without covers: Navidrome has none of them.
  page = await open({ width: 1440, height: 900 }, "", true);
  await page.route("**/cover/al-*/**", (route) => route.fulfill({ status: 404, body: "" }));
  await page.click("#go-explore");
  await until(() => document.querySelectorAll(".this-day-covers .is-missing").length > 5);
  await wait(300);
  is("covers that can't be had leave no broken pictures", await see(() => [...document.querySelectorAll(".this-day-covers .cover")].every((one) => getComputedStyle(one).visibility === "hidden")));
  await shot(page, "thisday-bare");
  await page.close();
  }
};
