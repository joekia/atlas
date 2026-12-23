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
  const UNDER = "Daily mix, Picked for today";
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
  is("it is asked for before Explore is, and not after it", await see(() => window.FAKE_ASKED.map(([name]) => name).filter((name) => /^(this_day|explore)$/.test(name)).slice(-2).join()) === "this_day,explore");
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
    took({ ...queue, serial: queue.serial + 1, songs, serials: songs.map((unused, at) => at + 1), at: 0, from: { ...from, id: from.id.replace(/\d+$/, year), name: from.name.replace(/\d+$/, year) } });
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
  is("it brings them, and the keyboard goes on with them", await years() === 10 && !(await page.locator(".this-day .past-more").count()) && await see(() => document.activeElement === document.querySelectorAll(".this-day-year")[3]));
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
    await page.click("#go-albums");
    await page.click("#go-explore");
    is(`with ${many} there ${first === 1 ? "is" : "are"} ${first}`, await until(([first, more]) => document.querySelectorAll(".this-day-row").length === first && document.querySelectorAll(".this-day .past-more").length === more, [first, more]));
    if (many === 1) await shot(page, "thisday-one");
  }
  // Somebody else signs in while an answer is still on its way.
  await see(() => { window.FAKE_SLOW_DAY = 600; window.FAKE_YEARS = [[2020, 5, 5, ["Of Somebody Else"], 1]]; });
  await see(() => { askThisDay(); window.FAKE_SLOW_DAY = 0; window.FAKE_YEARS = [[2021, 6, 6, ["Mira Vale"], 1]]; openThisDay(); });
  await page.click("#go-albums");
  await page.click("#go-explore");
  await wait(900);
  is("an answer for whoever signed out meanwhile is not shown", (await rows()) === "2021 | Mira Vale | 6 listens" && await see(() => thisDayKnown.years[0].year) === 2021);
  // None.
  await see(() => { window.FAKE_YEARS = []; });
  await page.click("#go-albums");
  await page.click("#go-explore");
  await wait(300);
  is("a date with nothing has no card, no heading and no room for one", await stands() === "hidden" && await see(() => {
    const [head, next] = [document.querySelector("#view .album-head"), document.querySelector("#view > p.ma-label")], card = document.querySelector(".this-day");
    const gap = () => next.getBoundingClientRect().top - head.getBoundingClientRect().bottom, was = gap();
    card.remove();
    return was === gap();
  }));
  await shot(page, "thisday-none");
  await see(() => { delete window.FAKE_YEARS; window.FAKE_NO_DAY = "Atlas can't be reached."; });
  await page.click("#go-albums");
  await page.click("#go-explore");
  await wait(300);
  is("when it can't be had there was a card for today already, and it stays", await stands() === "hidden" || await stands() === UNDER);
  await page.close();

  await explore({ FAKE_NO_DAY: "Atlas can't be reached." });
  await wait(300);
  is("when it can't be had Explore is there without it, and says nothing of it", await stands() === "hidden" && await see(() => byId("library-said").textContent === "" && document.querySelectorAll("#view .card").length > 8 && /on this day: Atlas can't be reached/.test(byId("log").textContent)));
  await see(() => { delete window.FAKE_NO_DAY; });
  await page.click("#go-albums");
  await page.click("#go-explore");
  is("and the next time it is asked for again", await until(() => document.querySelectorAll(".this-day-row").length === 4) && await stands() === UNDER);

  // The list that is kept may be too old for last year's day.
  await see(() => { window.FAKE_BEHIND = true; window.FAKE_NEW_LISTENS = true; window.FAKE_YEARS = [[2025, 5, 5, ["Mira Vale"], 1]]; });
  const was = (await asked("this_day")).length;
  await page.click("#go-albums");
  await page.click("#go-explore");
  is("when the list ends before last year's day, Atlas is asked for the rest once", await until((was) => window.FAKE_ASKED.filter(([name]) => name === "this_day").length === was + 2, was) && (await wait(400), (await asked("history_look")).length === 1 && (await asked("this_day")).length === was + 2));
  await page.close();
  }

  // The first time the listens may take a minute.
  if (part("thisday-late")) {
  await explore({ FAKE_SLOW_DAY: 900 });
  const [cards, waited] = await see(() => [document.querySelectorAll("#view .card").length, byId("library-said").textContent]);
  is("Explore does not wait for it", cards > 8 && waited === "" && await stands() === "hidden");
  const first = await frames(1500);
  is(`when it comes nothing on the page moves (it came after ${first.came} ms, ${first.moved} moved)`, first.came > 200 && first.moved === 0);
  is("it stands at the end then", (await stands()) === `${await see(() => document.querySelector(".this-day").previousElementSibling.textContent)}, nothing`);
  await page.locator(".this-day").scrollIntoViewIfNeeded();
  await wait(400);
  await shot(page, "thisday-late");
  await page.getByRole("button", { name: "Get a new one" }).evaluate((one) => one.click());
  await until(() => here.marks[0].endsWith(" m1"));
  is("and stays there while the page does", (await stands()).endsWith(", nothing"));
  await page.click("#go-albums");
  await page.click("#go-explore");
  await until(() => shown && here.kind === "explore");
  is("the next time it is under the mix at once, though the answer takes as long", await stands() === UNDER);
  const second = await frames(1300);
  is("and nothing moves when that comes", second.moved === 0 && second.came < 100);

  // Whoever leaves before it comes.
  await see(() => { window.FAKE_YEARS = [[2020, 7, 7, ["Mira Vale"], 1]]; });
  await page.click("#go-albums");
  await page.click("#go-explore");
  await until(() => shown && here.kind === "explore");
  await page.click("#go-albums");
  await until(() => shown && here.kind === "albums");
  const albums = await see(() => view.innerHTML.length);
  await wait(1200);
  is("an answer that comes late lands on no other page", await see(() => !document.querySelector(".this-day")) && (await see(() => view.innerHTML.length)) === albums);
  await page.click("#back");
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
  await page.click("#go-albums");
  await until(() => shown && here.kind === "albums");
  await later(3);
  await wait(5400);
  await see(() => { window.FAKE_SLOW_DAY = 300; });
  const back = await see(async () => {
    const seen = new Set(), began = performance.now();
    byId("back").click();
    while (performance.now() - began < 1200) {
      const card = document.querySelector("#view .this-day-row");
      if (card && card.checkVisibility()) seen.add(card.getAttribute("aria-label"));
      await new Promise(requestAnimationFrame);
    }
    return [...seen].join();
  });
  is(`Back does not show yesterday's for a moment (${back})`, back === "Jan 1, 2026" && (await dates()) === NEW);
  await page.close();

  // Explore is opened anew before the page notices the new day: what lies under it is yesterday's all the same. And the
  // new day's listens take long.
  await explore({}, WIDE, "", { before: clock("2026-12-31T23:58:00") });
  await page.click("#go-albums");
  await until(() => shown && here.kind === "albums");
  await later(3);
  await page.click("#go-explore");
  await until(() => shown && here.kind === "explore");
  await wait(5400);
  is("every Explore on the way back is asked for anew", await see(() => trail.filter(({ place }) => place.kind === "explore").every(({ place }) => place.stale && place.thisDay.card.hidden)) && (await dates()) === NEW);
  await see(() => { window.FAKE_SLOW_DAY = 4000; });
  await later(24 * 60);
  is("yesterday's goes though today's takes long", await until(() => !document.querySelector(".this-day").checkVisibility(), null, 7500));
  is("and today's comes", await until(() => document.querySelector(".this-day").checkVisibility() && document.querySelector(".this-day-row").getAttribute("aria-label") === "Jan 2, 2026", null, 6000));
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

  // A new day with nothing.
  await explore({}, WIDE, "", { before: clock("2026-12-31T23:58:00") });
  await see(() => { window.FAKE_YEARS = []; });
  await later(3);
  is("a new day with nothing takes the card away", await until(() => !document.querySelector(".this-day").checkVisibility() && document.querySelector("#view .about > .ma-label").textContent === "Friday, January 1", null, 8000));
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
  await page.click("#go-albums");
  await see(() => { window.FAKE_SLOW_DAY = 0; window.FAKE_YEARS = []; });
  await showMe();
  is("on a date with nothing it says why there is no card", await until(() => /^You played nothing on \w+ \d+ in other years\. On a day that has something, it stands here\.$/.test(byId("library-said").textContent)));
  await wait(900);
  await shot(page, "thisday-shown-none");
  await page.click("#go-albums");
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
  // Without covers: Navidrome has none of them.
  page = await open(WIDE, "", true);
  await page.route("**/cover/al-*/**", (route) => route.fulfill({ status: 404, body: "" }));
  await page.click("#go-explore");
  await until(() => document.querySelectorAll(".this-day-covers .is-missing").length > 5);
  await wait(300);
  is("covers that can't be had leave no broken pictures", await see(() => [...document.querySelectorAll(".this-day-covers .cover")].every((one) => getComputedStyle(one).visibility === "hidden")));
  await shot(page, "thisday-bare");
  await page.close();
  }
};
