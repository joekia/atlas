// You and this song (app/ui/yours.js): what there is to say about the song that plays, in every state it can be in.
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  const WIDE = { width: 1280, height: 720 };
  const SIZES = [[1440, 900], [1280, 720], [960, 640], [800, 700]];
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const wait = (long) => page.waitForTimeout(long);
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const asked = (what) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).length, what);
  // Whether it says exactly this: its numbers with their labels, or the line that stands in their place.
  const says = (words) => until((wanted) => (byId("yours").hidden ? byId("yours-said").textContent : [...document.querySelectorAll("#yours-numbers :is(.yours-facts > div, .yours-never, .small)")].map((one) => [...one.childNodes].map((part) => part.textContent).join(" ")).join(" | ")) === wanted, words);
  // Another song plays, with this for its past.
  const plays = (n, past = null, more = {}) => see(([n, past, more]) => {
    window.FAKE_PAST = past;
    window.FAKE_QUEUE(3, 0, (at) => (at ? {} : { id: `s-${n}`, title: `Song ${n}`, ...more }), { serial: Math.random() });
    return tauri.core.invoke("queue").then(took);
  }, [n, past, more]);
  // Everything that stands outside of its box, or is cut where it may not be.
  const outside = () => see(() => {
    const box = byId("yours-box").getBoundingClientRect(), found = [];
    for (const one of document.querySelectorAll("#yours-box *:not(.box-light, .box-light *)")) {
      const at = one.getBoundingClientRect();
      if (at.width && (at.right > box.right + 1 || at.left < box.left - 1)) found.push(`${one.tagName}.${one.className}`);
    }
    for (const one of document.querySelectorAll("#yours-numbers :is(dd, dt, p), #yours-said, #yours-name")) if (one.scrollWidth > one.clientWidth + 1) found.push(`"${one.textContent}" is cut`);
    if (byId("yours").scrollWidth > byId("yours").clientWidth) found.push("it can be scrolled sideways");
    return found.slice(0, 5).join(", ");
  });
  const DAY = { times: 3, first: "Mar 9, 2019", week: null, bars: [], next: [] };
  const NEVER = { times: 0, first: null, week: null, bars: [], next: [] };
  const days = (many) => Array.from({ length: many }, (unused, n) => ({ told: n === many - 1 ? "Today" : `Tuesday, Dec ${n + 1}`, times: (n * 5) % 4 || (n ? 0 : 1) }));

  if (part("yours")) {
  page = await open(WIDE, "", true);
  await page.click("#go-explore");
  await wait(300);
  is("nothing is asked for before somebody looks", (await asked("song_past")) === 0 && (await asked("history_look")) === 0 && !(await page.locator("#yours-box").isVisible()));
  await page.click("#toggle-yours");
  is("its key puts you and the song in the queue's place", await says("First played Mar 9, 2019 | times since 197 | most in one week 19 Jul 4 – 10, 2021") && await see(() =>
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
  await page.locator(".yours-row .mini").nth(0).click();
  is("one lines it up as the next, and says so", await until(() => document.querySelector(".yours-did").textContent === "Undertow 6 plays next.") && (await queued()) === "queue_add s-6 true");
  await page.locator(".yours-row .mini").nth(1).click();
  is("the other puts it at the end", await until(() => document.querySelector(".yours-did").textContent === "Undertow 6 is at the end of the queue.") && (await queued()).endsWith("queue_add s-6 false"));
  is("neither asks for the song's past again", (await asked("song_past")) === 1);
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
  is("and comes in their place", await says("First played Mar 9, 2019 | times since 194 | most in one week 19 Jul 4 – 10, 2021"));
  await see(() => { window.FAKE_SLOW_PAST = 0; });

  // The same song once more is asked for again, without anything on show moving.
  await see(() => { document.querySelector(".yours-facts").kept = true; enginePlay += 1; drawYours(); });
  await wait(200);
  is("the same song once more changes nothing when nothing changed", await see(() => document.querySelector(".yours-facts").kept === true));
  await see(() => { window.FAKE_NEW_LISTENS = true; window.FAKE_PAST = { times: 198 }; lookedAt = -Infinity; return lookForListens(); });
  is("new listens come in by themselves", await says("First played Mar 9, 2019 | times since 198 | most in one week 19 Jul 4 – 10, 2021"));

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

  // Show me, on the screen after the update.
  if (part("yours-news")) {
  const shown = () => until(() => !newsIsOpen() && byId("yours-box").checkVisibility() && byId("toggle-yours").getAttribute("aria-pressed") === "true");
  page = await open(WIDE, "", true, { releases: "real" });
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
  await page.click("#go-albums");
  await page.click("#toggle-yours");
  const states = [
    ["never", NEVER, "You have not played this before."],
    ["lately", { ...NEVER, lately: "Today" }, "You played this for the first time today."],
    ["lately-on", { ...NEVER, lately: "Dec 9, 2026" }, "You played this for the first time on Dec 9, 2026."],
    ["once", { ...DAY, times: 1 }, "Played once Mar 9, 2019"],
    ["day", DAY, "First played Mar 9, 2019 | times, all that day 3"],
    ["new", { times: 7, first: "Dec 1, 2026", week: { times: 5, told: "Dec 13 – 19, 2026" }, bars: days(23) }, "First played Dec 1, 2026 | times since 7 | most in one week 5 Dec 13 – 19, 2026"],
    ["yesterday", { times: 4, first: "Yesterday", week: null, bars: [{ told: "Yesterday", times: 3 }, { told: "Today", times: 1 }] }, "First played Yesterday | times since 4"],
    ["much", { times: 12408, first: "Sep 29, 2018", week: { times: 1204, told: "Dec 29, 2019 – Jan 4, 2020" }, bars: Array.from({ length: 52 }, (unused, n) => ({ told: `${["January", "September"][n % 2]} 2020`, times: (n * 37) % 90 })) }, "First played Sep 29, 2018 | times since 12,408 | most in one week 1,204 Dec 29, 2019 – Jan 4, 2020"],
  ];
  for (const [nth, [name, past, words]] of states.entries()) {
    await plays(30 + nth, past, name === "much" ? { title: "A Title That Goes On And On, As Those Of Some Live Recordings Do (Live At The Harbour, December 31, 1999) [Remastered]", artist: "A Band With A Long Name & The Orchestra Of The Quiet Hours feat. Somebody Else" } : {});
    is(`${name}: it says "${words}"`, await says(words));
    const wrong = await outside();
    is(`${name}: all of it has room${wrong && `: ${wrong}`}`, !wrong);
    await wait(900);
    await shot(page, `yours-state-${name}`);
  }
  is("with bars or without, never more of them than told", await see(() => document.querySelectorAll(".yours-bars i").length === 52));

  // What comes after it can't always be played.
  await plays(40, { ...DAY, next: [{ id: null, title: "Somebody else's", artist: "Outsider", album: "", album_id: null, times: 4 }] });
  is("a song that is not in the library stands there without keys", await until(() => document.querySelector(".yours-row.is-outside")) && await see(() => !document.querySelector(".yours-row button") && document.querySelector(".yours-row").title === "Not in your library"));
  await plays(41);
  await until(() => document.querySelectorAll(".yours-row .mini").length === 6);
  await see(() => { window.FAKE_NO_HEARD = true; });
  await page.locator(".yours-row .mini").first().click();
  is("one that is gone says so", await until(() => document.querySelector(".yours-did").textContent === "It is not in your library any more."));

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
  is("without a connection it is there, and says up to when it was counted", await says("First played Mar 9, 2019 | times since 197 | most in one week 19 Jul 4 – 10, 2021 | Counted up to Dec 20, 2026. There is no connection.") && (await asked("history_look")) === 0);
  await page.locator(".yours-row .mini").first().click();
  is("a song that is not on this computer says that it needs one", await until(() => document.querySelector(".yours-did").textContent === "This song needs a connection.") && (await asked("queue_add")) === 0);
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
