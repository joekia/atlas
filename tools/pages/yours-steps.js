// You and this song (app/ui/yours.js): what there is to say about the song that plays, in every state it can be in.
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  const WIDE = { width: 1280, height: 720 };
  const SIZES = [[1440, 900], [1280, 720], [960, 640], [800, 700]];
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const wait = (long) => page.waitForTimeout(long);
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const asked = (what) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).length, what);
  // Whether it says exactly this: its numbers with their labels, or the line that stands in their place.
  const says = (words) => until((wanted) => [...document.querySelectorAll("#yours-said:not(:empty), #yours-numbers :is(.yours-facts > div, .yours-never), #yours-until:not(:empty)")].map((one) => [...one.childNodes].map((part) => part.textContent).join(" ")).join(" | ") === wanted, words);
  // Another song plays, with this for its past.
  const plays = (n, past = null, more = {}) => see(([n, past, more]) => {
    window.FAKE_PAST = past;
    window.FAKE_QUEUE(3, 0, (at) => (at ? {} : { id: `s-${n}`, title: `Song ${n}`, ...more }), { serial: Math.random() });
    return tauri.core.invoke("queue").then(took);
  }, [n, past, more]);
  // Everything that stands outside of its box, or is cut where it may not be.
  const outside = () => see(() => {
    const box = byId("yours-box").getBoundingClientRect(), found = [];
    for (const one of document.querySelectorAll("#yours-box *:not(.box-light, .box-light *, .track-title > span, .yours-old *)")) {
      const at = one.getBoundingClientRect();
      if (at.width && (at.right > box.right + 1 || at.left < box.left - 1)) found.push(`${one.tagName}.${one.className}`);
    }
    for (const one of document.querySelectorAll("#yours-numbers :is(dd, dt, p), #yours-said, #yours-until, #yours-name, .yours-did")) if (one.scrollWidth > one.clientWidth + 1) found.push(`"${one.textContent}" is cut`);
    if (byId("yours").scrollWidth > byId("yours").clientWidth) found.push("it can be scrolled sideways");
    return found.slice(0, 5).join(", ");
  });
  // Whether the so-many-th row says this, where somebody sees it.
  const did = (nth, words) => until(([nth, words]) => {
    const told = document.querySelectorAll(".yours-row")[nth].querySelector(".yours-did"), at = told.getBoundingClientRect(), box = byId("yours").getBoundingClientRect();
    return told.textContent === words && at.height > 0 && at.top >= box.top && at.bottom <= Math.min(box.bottom, byId("bar").getBoundingClientRect().top) && told.scrollWidth <= told.clientWidth;
  }, [nth, words]);
  // How the panel looks in each frame while something is done, for so long.
  const frames = (does, long, given) => see(async ([does, long, given]) => {
    const seen = [], began = performance.now(), opacity = (node) => Number(getComputedStyle(node).opacity);
    let over = false;
    const done = Promise.resolve((0, eval)(`(${does})`)(given)).then(() => (over = true));
    while (!over || performance.now() - began < long) {
      await new Promise(requestAnimationFrame);
      seen.push({ high: byId("yours-past").offsetHeight, numbers: opacity(byId("yours-numbers")), rows: opacity(byId("yours-rows")), old: document.querySelectorAll(".yours-old").length, scroll: byId("yours").scrollTop, at: performance.now() - began });
    }
    await done;
    return seen;
  }, [String(does), long, given]);
  const DAY = { times: 3, first: "Mar 9, 2019", week: null, bars: [], next: [] };
  const NEVER = { times: 0, first: null, week: null, bars: [], next: [] };
  const days = (many) => Array.from({ length: many }, (unused, n) => ({ told: n === many - 1 ? "Today" : `Tuesday, Dec ${n + 1}`, times: (n * 5) % 4 || (n ? 0 : 1), best: n > 11 && n < 19 && n % 4 > 0 }));

  if (part("yours")) {
  page = await open(WIDE, "", true);
  // Not Explore: On this day asks for new listens there.
  await page.click("#go-library");
  await wait(300);
  is("nothing is asked for before somebody looks", (await asked("song_past")) === 0 && (await asked("history_look")) === 0 && !(await page.locator("#yours-box").isVisible()));
  await page.click("#toggle-yours");
  is("its key puts you and the song in the queue's place", await says("First played Mar 9, 2019 | times in all 197 | most in one week 19 Jul 4 – 10, 2021") && await see(() =>
    byId("toggle-yours").getAttribute("aria-pressed") === "true" && byId("toggle-queue").getAttribute("aria-expanded") === "false" && !byId("queue-box").checkVisibility() && byId("yours-song").textContent === "Undertow · Tall Houses"));
  is("the song goes with its names, the time and the zones of the clock", await see(() => {
    const [, { id, names, now, zone }] = window.FAKE_ASKED.find(([name]) => name === "song_past");
    return id === "s-1" && names.join() === "Undertow,Tall Houses,Paper Lanterns" && Math.abs(now - Date.now() / 1000) < 20 && zone.length > 0 && zone.every((one) => one.length === 2);
  }));
  is("Atlas is asked for new listens once", (await asked("history_look")) === 1);
  is("there is a bar for each stretch of time, as high as it is much", await see(() => {
    const bars = [...document.querySelectorAll(".yours-bars i")], high = (at) => parseFloat(getComputedStyle(bars[at], "::before").height), row = document.querySelector(".yours-bars").clientHeight;
    return bars.length === 32 && Math.abs(high(10) - row) < 1.5 && high(1) >= 3 && high(1) < row / 5 && bars[0].classList.contains("is-none") && high(0) === 0 && document.querySelector(".yours-chart figcaption").innerText.replace(/\s+/g, " ") === "Jan – Mar 2019 Now";
  }));
  await page.locator(".yours-bars i").nth(10).hover();
  is("a bar that is pointed at says when it was and how much", await see(() => document.querySelector(".yours-chart figcaption").innerText.replace(/\s+/g, " ") === "Jul – Sep 2021 34 times"));
  await page.mouse.move(300, 300);
  is("and leaves the line as it was", await see(() => document.querySelector(".yours-chart figcaption").innerText.endsWith("Now")));
  is("the colours are the cover's", await until(() => document.querySelector("#yours-past > .box-light.is-lit") && /^rgb/.test(byId("yours-past").style.getPropertyValue("--tint"))));
  is("what often comes after it has its own keys, always in sight", await see(() => {
    const rows = [...document.querySelectorAll(".yours-row")];
    return rows.length === 3 && rows[0].innerText.replace(/\s+/g, " ") === "Undertow 6 Tall Houses 40 times" && rows.every((row) => [...row.querySelectorAll(".mini")].length === 2 && getComputedStyle(row.querySelector(".mini")).opacity === "1");
  }));
  const queued = () => see(() => window.FAKE_ASKED.filter(([name]) => /^queue_(add|play|jump)$/.test(name)).map(([name, given]) => `${name} ${name === "queue_add" ? `${given.songs.map((song) => song.id)} ${given.next}` : given.at}`).join(", "));
  is("the bar with the best week in it is white, and so is its sign", await see(() => {
    const colour = (node) => { const { backgroundColor, opacity } = getComputedStyle(node, "::before"); return `${backgroundColor} ${opacity}`; };
    const best = document.querySelectorAll(".yours-bars .is-best");
    return best.length === 1 && best[0] === document.querySelectorAll(".yours-bars i")[10] && colour(best[0]) === "rgb(255, 255, 255) 1" && colour(document.querySelector(".yours-facts .is-best dt")) === "rgb(255, 255, 255) 1" && colour(document.querySelectorAll(".yours-bars i")[9]) !== colour(best[0]);
  }));
  await page.locator(".yours-row .mini").nth(0).click();
  is("one lines it up as the next, and says so in the row that was pressed", await did(0, "Plays next.") && (await queued()) === "queue_add s-6 true");
  await page.locator(".yours-row .mini").nth(1).click();
  is("the other puts it at the end", await did(0, "At the end of the queue.") && (await queued()).endsWith("queue_add s-6 false"));
  is("neither asks for the song's past again", (await asked("song_past")) === 1);
  is("a moment later the row is as it was", await until(() => !document.querySelector(".yours-row.is-told") && document.querySelector(".yours-did").textContent === "" && document.querySelector(".yours-under").checkVisibility({ visibilityProperty: true }), null, 7000));
  is("a name that is cut is whole where it is pointed at", await see(() => [...document.querySelectorAll(".yours-row .track-title > span")].every((name) => name.title && name.title === name.textContent)));
  await page.locator(".yours-row .track-title").nth(2).click();
  is("pressed, it plays now, and the queue is not lost", await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_jump")) && (await queued()).endsWith("queue_add s-12 true, queue_jump 2"));
  is("then it is that song's past that is on show", await until(() => byId("yours-song").textContent.startsWith("Half Light")) && (await asked("song_past")) === 2);
  is("Atlas is not asked again for each song that starts", (await asked("history_look")) === 1);

  // Whoever skips through some songs sees the last one's, once.
  await see(() => { window.FAKE_SLOW_PAST = 120; });
  const before = await asked("song_past");
  for (const n of [21, 22, 23, 24]) await plays(n);
  is("skipping through songs asks for the first and the last of them", await until(() => byId("yours-song").textContent.startsWith("Song 24")) && (await asked("song_past")) === before + 2);
  await see(() => { window.FAKE_SLOW_PAST = 900; });
  await plays(25, { times: 194 });
  is("a slow answer is waited for in words, not with the numbers of the song before", await says("Getting what you listened to.") && await see(() => byId("yours-song").textContent.startsWith("Song 25")));
  is("and comes in their place", await says("First played Mar 9, 2019 | times in all 194 | most in one week 19 Jul 4 – 10, 2021"));
  await see(() => { window.FAKE_SLOW_PAST = 0; });

  // The same song once more is asked for again, without anything on show moving.
  await see(() => { document.querySelector(".yours-facts").kept = true; enginePlay += 1; drawYours(); });
  await wait(200);
  is("the same song once more changes nothing when nothing changed", await see(() => document.querySelector(".yours-facts").kept === true));
  // Nothing that is seen changed: the listens of other songs, and the connection.
  await page.setViewportSize({ width: 1280, height: 640 });
  await wait(900);
  await see(() => { byId("yours").scrollTop = 40; });
  const calm = await frames(async () => { window.FAKE_PAST = { ...window.FAKE_PAST, until: "Today", mark: "h9" }; await askYours(); lineUp = false; await askYours(); lineUp = true; await askYours(); }, 400);
  is("nothing moves when only other songs were heard, or the connection goes and comes", calm.every((one) => one.numbers === 1 && one.rows === 1 && one.scroll === 40 && !one.old) && await see(() => document.querySelector(".yours-facts").kept === true));
  const more = await frames(async () => { window.FAKE_PAST = { ...window.FAKE_PAST, times: 196 }; await askYours(); }, 400);
  is("a new listen of this song changes its number where it stands", more.every((one) => one.numbers === 1 && one.rows === 1 && one.scroll === 40) && await says("First played Mar 9, 2019 | times in all 196 | most in one week 19 Jul 4 – 10, 2021"));
  await page.setViewportSize(WIDE);
  await see(() => { window.FAKE_NEW_LISTENS = true; window.FAKE_PAST = { times: 198 }; lookedAt = -Infinity; return lookForListens(); });
  is("new listens come in by themselves", await says("First played Mar 9, 2019 | times in all 198 | most in one week 19 Jul 4 – 10, 2021"));

  // From one to the other and back.
  await page.click("#toggle-people");
  is("the credits take its place", await page.locator("#people-box").isVisible() && !(await page.locator("#yours-box").isVisible()) && await see(() => byId("toggle-yours").getAttribute("aria-pressed") === "false"));
  await page.click("#toggle-yours");
  await page.click("#toggle-yours");
  is("the same key puts the queue back", await page.locator("#queue-box").isVisible() && !(await page.locator("#yours-box").isVisible()));
  const quiet = await asked("song_past");
  await plays(26);
  await wait(200);
  is("out of sight it asks for nothing", (await asked("song_past")) === quiet);
  await page.click("#toggle-queue");
  await wait(500);
  await page.click("#toggle-yours");
  await wait(500);
  is("with nothing at the right it opens there", await page.locator("#yours-box").isVisible() && await see(() => byId("yours-song").textContent.startsWith("Song 26")));
  is("it is kept when the pages change", await see(() => { keepPlace(); return JSON.parse(sessionStorage.getItem(PLACE)).looks.includes("side-yours"); }));
  await page.close();
  }

  // What goes wrong when things come at a bad moment.
  if (part("yours-moments")) {
  page = await open(WIDE, "", true);
  await page.click("#go-explore");
  await page.click("#toggle-yours");
  await until(() => document.querySelectorAll(".yours-row").length === 3);
  const tint = () => see(() => byId("yours-past").style.getPropertyValue("--tint"));

  // A cover that is slow to come is not the light of the song after it.
  await plays(60, null, { cover: "slow-3" });
  await wait(300);
  await plays(61, null, { cover: "c-7" });
  await until(() => byId("yours-past").style.getPropertyValue("--tint"));
  const its = await tint();
  await wait(2000);
  is("the light stays the one of the song on show", Boolean(its) && (await tint()) === its && await see(() => document.querySelectorAll("#yours-past > .box-light").length === 1));

  // A double click plays the song that was pressed, and only that.
  for (const apart of [0, 60, 150, 300]) {
    await plays(100 + apart);
    await wait(700);
    const from = await see(() => window.FAKE_ASKED.length), first = await see(() => (document.querySelector(".yours-row") || { dataset: {} }).dataset.song);
    const at = await page.locator(".yours-row .track-title").first().boundingBox();
    await page.mouse.click(at.x + 20, at.y + 8);
    await wait(apart);
    await page.mouse.click(at.x + 20, at.y + 8);
    await wait(800);
    is(`two presses ${apart} ms apart play one song`, (await see((from) => window.FAKE_ASKED.slice(from).filter(([name]) => /^queue_(add|jump)$/.test(name)).map(([name, given]) => (name === "queue_add" ? given.songs.map((song) => song.id).join() : name)).join(), from)) === `${first},queue_jump`);
  }
  is("later its rows can be pressed again", await see(() => performance.now() > yours.still));

  // The song on show is always the one that plays, also while an answer is awaited.
  const names = (title, words) => until(([title, words]) => byId("yours-song").textContent.startsWith(title) && byId("yours-said").textContent === words && !document.querySelector("#yours-numbers > *, #yours-rows > *"), [title, words], 700);
  await see(() => { window.FAKE_SLOW_PAST = 2500; });
  await plays(70);
  await wait(500);
  await plays(71);
  is("while an answer is awaited the next song has its own name", await names("Song 71", "Getting what you listened to."));
  await until(() => document.querySelectorAll(".yours-bars i").length === 32, null, 9000);
  await see(() => { askYours(); });
  await plays(72);
  is("also when the song before was being asked about again", await names("Song 72", "Getting what you listened to."));
  await until(() => document.querySelectorAll(".yours-bars i").length === 32, null, 9000);
  await see(() => { window.FAKE_SLOW_PAST = 600; });
  await plays(73);
  await see(() => tauri.core.invoke("queue").then((told) => took({ ...told, songs: [], serials: [], at: null })));
  await wait(1200);
  is("and a queue that was emptied meanwhile is empty", await names("", "Play a song to see since when you know it, and how often you came back."));
  await see(() => { window.FAKE_SLOW_PAST = 0; });

  // The keyboard keeps its place.
  await plays(80);
  await until(() => document.querySelectorAll(".yours-row").length === 3);
  await wait(600);
  await page.locator(".yours-row .track-title").first().focus();
  await page.keyboard.press("Enter");
  await until(() => !byId("yours-song").textContent.startsWith("Song 80"));
  is("the keyboard stays in the panel when a song in it is played", await see(() => document.activeElement === byId("yours-box")));
  await page.keyboard.press(process.platform === "darwin" ? "Alt+Tab" : "Tab");
  is("and goes on to the first song there", await see(() => document.activeElement === document.querySelector(".yours-row .track-title")));
  await plays(81);
  await until(() => byId("yours-song").textContent.startsWith("Song 81"));
  is("and when a song ends by itself", await see(() => document.activeElement === byId("yours-box")));
  await page.locator("#next").focus();
  await plays(82);
  await until(() => byId("yours-song").textContent.startsWith("Song 82"));
  is("from elsewhere it is not taken away", await see(() => document.activeElement === byId("next")));

  // From a song with much to say to one without, and to a slow answer: nothing is cut off.
  await wait(900);
  const soft = (seen) => {
    const steps = seen.slice(1).map((one, at) => ({ by: Math.abs(one.high - seen[at].high), gap: one.at - seen[at].at })), way = Math.abs(seen.at(-1).high - seen[0].high);
    // Between two frames it goes at most as far as its time allows, and there were some on the way. A fade that has begun
    // never falls back.
    const falls = seen.some((one, at) => at && one.numbers < seen[at - 1].numbers && one.numbers < 0.99 && !(one.old && !seen[at - 1].old));
    return !falls && way > 60 && steps.filter((one) => one.by > 0).length > 4 && steps.every((one) => one.by <= way * Math.max(0.3, one.gap / 120)) && seen.some((one) => one.old > 0) && seen.at(-1).old === 0;
  };
  const start = (n, past, slow) => ({ n, past, slow });
  const turn = ({ n, past, slow }) => { window.FAKE_SLOW_PAST = slow; window.FAKE_PAST = past; window.FAKE_QUEUE(3, 0, (at) => (at ? {} : { id: `s-${n}`, title: `Song ${n}` }), { serial: Math.random() }); return tauri.core.invoke("queue").then(took); };
  is("the numbers go softly to a song that was never played", soft(await frames(turn, 900, start(90, NEVER, 0))));
  is("and come back softly", soft(await frames(turn, 900, start(91, null, 0))));
  is("and make room softly for the line that says to wait", soft(await frames(turn, 900, start(92, null, 1500))));
  await until(() => document.querySelectorAll(".yours-bars i").length === 32);
  await see(() => { window.FAKE_SLOW_PAST = 0; });
  await page.close();

  // Now playing itself is open again too, and the same scripts are not there yet when it is drawn.
  page = await open(WIDE, "", true);
  await page.click("#toggle-yours");
  await page.click("#open-now");
  await wait(600);
  await see(() => keepPlace());
  await page.reload();
  is("pages that come with Now playing open draw it whole", await until(() => nowIsOpen() && document.querySelector("#now-text") && byId("now-title").textContent !== "Nothing is playing" && flow.canvas.classList.contains("is-lit") && document.querySelectorAll(".yours-bars i").length === 32));
  await page.close();
  }

  // Show me, on the screen after the update.
  if (part("yours-news")) {
  const shown = () => until(() => !newsIsOpen() && byId("yours-box").checkVisibility() && byId("toggle-yours").getAttribute("aria-pressed") === "true");
  // By somebody who saw them all, or the newest one opens by itself.
  page = await open(WIDE, "", true, { releases: "real", before: () => localStorage.setItem("news-seen", "99") });
  await wait(600);
  const showMe = async () => {
    await see(() => openNews(NEWS.filter((one) => one.release === 1)));
    await until(() => newsIsOpen() && document.querySelector(".is-on > .news-words .ma-btn"));
    await wait(900);
    await page.locator(".news-thing.is-on .news-words .ma-btn").click();
  };
  await showMe();
  is("Show me opens it for the song that plays", await shown() && await until(() => document.querySelectorAll(".yours-bars i").length === 32));
  await wait(700);
  await showMe();
  is("Show me leaves it open when it is there already", await shown());
  await page.click("#toggle-queue");
  await wait(700);
  await page.click("#toggle-queue");
  await wait(700);
  await see(() => openSettings());
  await showMe();
  is("it comes with nothing at the right and Settings open too", await shown());
  await see(() => tauri.core.invoke("queue").then((told) => took({ ...told, songs: [], serials: [], at: null })));
  await page.click("#toggle-yours");
  await wait(700);
  await showMe();
  is("with nothing playing it opens and says to play a song", await shown() && await says("Play a song to see since when you know it, and how often you came back."));
  await page.close();

  page = await open(WIDE, "", true);
  await page.click("#toggle-yours");
  await until(() => document.querySelector(".yours-facts"));
  await see(() => keepPlace());
  await page.reload();
  is("pages that take these pages' place have it open as it was", await until(() => byId("yours-box").checkVisibility() && document.querySelectorAll(".yours-bars i").length === 32));
  await page.close();
  }

  if (part("yours-states")) {
  page = await open(WIDE, "", true);
  await whole(page, "albums");
  await page.click("#toggle-yours");
  const states = [
    ["never", NEVER, "You have not played this before."],
    ["lately", { ...NEVER, lately: "Today" }, "You played this for the first time today."],
    ["lately-on", { ...NEVER, lately: "Dec 9, 2026" }, "You played this for the first time on Dec 9, 2026."],
    ["once", { ...DAY, times: 1 }, "Played once Mar 9, 2019"],
    ["day", DAY, "First played Mar 9, 2019 | times, all that day 3"],
    ["new", { times: 7, first: "Dec 1, 2026", week: { times: 5, told: "Dec 13 – 19, 2026" }, bars: days(23) }, "First played Dec 1, 2026 | times in all 7 | most in one week 5 Dec 13 – 19, 2026"],
    ["yesterday", { times: 4, first: "Yesterday", week: null, bars: [{ told: "Yesterday", times: 3 }, { told: "Today", times: 1 }] }, "First played Yesterday | times in all 4"],
    ["much", { times: 12408, first: "Sep 29, 2018", week: { times: 1204, told: "Dec 29, 2019 – Jan 4, 2020" }, bars: Array.from({ length: 52 }, (unused, n) => ({ told: `${["January", "September"][n % 2]} 2020`, times: (n * 37) % 90, best: n === 24 })) }, "First played Sep 29, 2018 | times in all 12,408 | most in one week 1,204 Dec 29, 2019 – Jan 4, 2020"],
  ];
  states.push(["empty", { ...NEVER, until: null }, "There is nothing yet. Atlas gets what you listen to from ListenBrainz."]);
  for (const [nth, [name, past, words]] of states.entries()) {
    await plays(30 + nth, past, name === "much" ? { title: "A Title That Goes On And On, As Those Of Some Live Recordings Do (Live At The Harbour, December 31, 1999) [Remastered]", artist: "A Band With A Long Name & The Orchestra Of The Quiet Hours feat. Somebody Else" } : {});
    is(`${name}: it says "${words}"`, await says(words));
    const wrong = await outside();
    is(`${name}: all of it has room${wrong && `: ${wrong}`}`, !wrong);
    if (name === "much") is("never more bars than told", await see(() => document.querySelectorAll("#yours-numbers .yours-bars i").length === 52));
    if (name === "yesterday") is("two bars are still bars, one at each end of their line", await see(() => {
      const [one, other] = [...document.querySelectorAll(".yours-bars i")].map((bar) => bar.getBoundingClientRect()), row = document.querySelector(".yours-bars").getBoundingClientRect();
      return one.width <= 24 && other.width <= 24 && Math.abs(one.left - row.left) < 1 && Math.abs(other.right - row.right) < 1 && row.width <= 221;
    }));
    await wait(900);
    await shot(page, `yours-state-${name}`);
  }

  // What comes after it can't always be played.
  await plays(40, { ...DAY, next: [{ id: null, title: "Somebody else's", artist: "Outsider", album: "", album_id: null, times: 4 }] });
  is("a song that is not in the library stands there without keys", await until(() => document.querySelector(".yours-row.is-outside")) && await see(() => !document.querySelector(".yours-row button") && document.querySelector(".yours-row").title === "Not in your library"));
  await plays(41);
  await until(() => document.querySelectorAll(".yours-row .mini").length === 6);
  await wait(600);
  await see(() => { window.FAKE_NO_HEARD = true; });
  await page.locator(".yours-row .mini").first().click();
  is("one that is gone says so", await did(0, "Not in your library any more."));

  // An id that nobody ever gave, and a song with next to no names.
  await see(() => { window.FAKE_PAST = null; window.FAKE_QUEUE(1, 0, () => ({ id: "x/y?z", title: null, artist: undefined, album: null, cover: null, album_id: null })); return tauri.core.invoke("queue").then(took); });
  is("a song without names or a cover breaks nothing", await until(() => byId("yours-song").textContent === "" && yours.song === "x/y?z") && await see(() => window.FAKE_ASKED.filter(([name]) => name === "song_past").at(-1)[1].names.join() === ",,"));

  await see(() => tauri.core.invoke("queue").then((told) => took({ ...told, songs: [], serials: [], at: null })));
  is("with nothing playing it says what it is for", await says("Play a song to see since when you know it, and how often you came back.") && await see(() => byId("yours-song").textContent === ""));
  await wait(400);
  await shot(page, "yours-state-nothing");
  await page.close();
  }

  if (part("yours-offline")) {
  page = await open(WIDE, "#offline", true);
  await see(() => { window.FAKE_PAST = { until: "Dec 20, 2026" }; });
  await page.click("#toggle-yours");
  is("without a connection it is there, and says up to when it was counted", await says("First played Mar 9, 2019 | times in all 197 | most in one week 19 Jul 4 – 10, 2021 | Counted up to Dec 20, 2026.") && (await asked("history_look")) === 0);
  await page.locator(".yours-row .mini").first().click();
  is("a song that is not on this computer says that it needs one", await did(0, "This song needs a connection.") && (await asked("queue_add")) === 0);
  await wait(700);
  await shot(page, "yours-state-offline");
  await see(() => { window.FAKE_PAST = () => { throw "What was listened to is not kept on this computer yet. Open this once while connected."; }; took({ ...queue, at: 0, then: "stay" }); });
  is("with nothing kept one line says what to do", await says("What was listened to is not kept on this computer yet. Open this once while connected."));
  await wait(400);
  await shot(page, "yours-state-not-kept");
  await see(() => { window.FAKE_PAST = null; location.hash = "#connected"; });
  is("and it comes by itself once there is a connection", await until(() => document.querySelectorAll(".yours-bars i").length === 32 && window.FAKE_ASKED.filter(([name]) => name === "history_look").length === 1, null, 12000));
  await page.close();
  }

  if (part("yours-looks")) {
  // In every size it is seen what came of a press.
  for (const [width, height] of [[1280, 800], ...SIZES]) {
    page = await open({ width, height }, "", true);
    await page.click("#go-explore");
    await page.click("#toggle-yours");
    await until(() => document.querySelectorAll(".yours-row").length === 3);
    await wait(900);
    await page.locator(".yours-row .mini").first().click();
    is(`what came of a press is in sight at ${width} by ${height}`, await did(0, "Plays next."));
    await wait(300);
    await shot(page, `yours-did-${width}-${height}`);
    await plays(50, { ...DAY });
    await says("First played Mar 9, 2019 | times, all that day 3");
    await wait(600);
    is(`and nothing is left empty under the numbers at ${width} by ${height}`, await see(() => {
      const past = byId("yours-past"), last = Math.max(...[...document.querySelectorAll(".yours-facts > div > *")].map((one) => one.getBoundingClientRect().bottom));
      return Math.abs(past.getBoundingClientRect().bottom - last - parseFloat(getComputedStyle(past).paddingBottom)) < 2.5;
    }));
    await page.close();
  }
  for (const [width, height] of [...SIZES, [900, 600]]) {
    page = await open({ width, height }, "", true);
    await page.click("#go-explore");
    await wait(300);
    await page.click("#toggle-yours");
    await until(() => document.querySelector("#yours-past > .is-lit"));
    await wait(1200);
    const wrong = await outside();
    is(`at ${width} by ${height} it is in sight, and all of it has room${wrong && `: ${wrong}`}`, !wrong && await see(() => {
      const at = document.querySelector(".yours-bars").getBoundingClientRect();
      return at.top > 0 && at.bottom < byId("bar").getBoundingClientRect().top;
    }));
    is(`and the bar has room for its four keys at ${width}`, await see(() => byId("bar").scrollWidth <= byId("bar").clientWidth && byId("toggle-queue").getBoundingClientRect().right <= innerWidth && byId("wave").clientWidth > (innerWidth < 900 ? 40 : 100)));
    await shot(page, `yours-${width}`);
    await page.click("#open-now");
    await wait(1500);
    is(`in Now playing it stands beside the lyrics at ${width}`, await page.locator("#yours-box").isVisible() && await page.locator("#words").isVisible() && !(await outside()));
    await shot(page, `yours-now-${width}`);
    await page.click("#open-now");
    await page.click("#go-orbits");
    await wait(900);
    if (!(await page.locator("#yours-box").isVisible())) await page.click("#toggle-yours");
    await wait(1200);
    is(`and beside the map at ${width}`, await page.locator("#yours-box").isVisible() && !(await outside()));
    await shot(page, `yours-map-${width}`);
    await see(() => go({ kind: "artist", id: "ar-1" }));
    await wait(1300);
    await shot(page, `yours-artist-${width}`);
    await page.close();
  }
  }
};
