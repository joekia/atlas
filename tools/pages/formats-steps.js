// What a search says of files: "24/96" (app/ui/formats.js, engine/src/catalogue/formats.rs). Called in the middle of steps.js.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  if (!part("formats")) return;
  const page = await open({ width: 1280, height: 800 });
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 6000 }).then(() => true, () => false);
  const played = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").map(([, given]) => given).at(-1));
  const search = async (words, form) => {
    await see((form) => (window.FAKE_FORM = form), form);
    await page.fill("#search", words);
    await page.press("#search", "Enter");
    await until((words) => shown && here.kind === "search" && here.words === words, words);
  };
  const labels = () => see(() => [...document.querySelectorAll("#view > .ma-label, #view > .form-head > .body")].map((one) => one.textContent).join("|"));
  const ids = (what) => see((what) => [...document.querySelectorAll(what)].map((one) => one.dataset.song || one.dataset.album), what);

  await search("24/96", { songs: 230, albums: 70 });
  is("a search for 24/96 says how many songs and albums are so, and shows both", (await labels()) === "24 bit, 96 kHz: 230 songs, 70 albums|Albums|Songs" && (await ids("#view .card")).length === 24 && (await ids("#view .track")).length === 50);
  is("nothing says that nothing was found", await see(() => byId("library-said").textContent === ""));
  is("an album of which not all songs are so says how many", await see(() => { const [all, some] = document.querySelectorAll("#view .card"); return !all.textContent.includes(" of ") && some.textContent.includes("3 of 10 songs"); }));
  await shot(page, "formats");
  await page.locator("#view > .grid + .ma-btn").click();
  is("More has the next albums, until all are there", await until(() => document.querySelectorAll("#view .card").length === 70) && await see(() => document.querySelector("#view > .grid + .ma-btn").hidden));
  await see(() => document.querySelector("#view > .tracks").scrollIntoView());
  await shot(page, "formats-songs");
  await see(() => (scroller().scrollTop = scroller().scrollHeight));
  is("the songs go on by themselves", await until(() => document.querySelectorAll("#view .track").length >= 150));
  await see(() => (scroller().scrollTop = scroller().scrollHeight));
  const all = (await until(() => document.querySelectorAll("#view .track").length === 230)) && await ids("#view .track");
  is("to the last one, each of them once", all && new Set(all).size === 230 && await see(() => document.querySelector("#view > .tracks + .ma-btn").hidden));

  // All of them play, also the ones that are not on show yet.
  await search("24/96 vale", { songs: 230, albums: 30 });
  is("with a name there are the artists too", (await labels()) === "24 bit, 96 kHz: 230 songs, 30 albums|Artists|Albums|Songs" && (await see(() => document.querySelector("#view .names").textContent)) === "Mira Vale2");
  await page.locator("#view .track").nth(3).locator(".track-title").click();
  await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play"));
  let asked = await played();
  is("a press on a song lines up all of them and starts there", asked.songs.length === 230 && asked.at === 3 && JSON.stringify(asked.from) === JSON.stringify({ kind: "search", id: "24/96 vale", name: "vale · 24 bit, 96 kHz" }));
  const key = (name) => page.locator("#view .form-head").getByRole("button", { name, exact: true });
  const again = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length);
  const had = await again();
  await key("Play").click();
  await until((had) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length > had, had);
  asked = await played();
  is("Play starts with the first", asked.songs.length === 230 && asked.at === 0);
  await key("Play Last").click();
  is("Play Last adds them to the queue", await until(() => window.FAKE_ASKED.some(([name, given]) => name === "queue_add" && given.songs.length === 230 && given.next === false)));
  await key("Play Next").click();
  is("Play Next puts them behind the song that plays", await until(() => window.FAKE_ASKED.some(([name, given]) => name === "queue_add" && given.songs.length === 230 && given.next === true)));
  await key("Shuffle").click();
  is("Shuffle mixes them", await until((had) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length > had + 1, had));
  is("the queue's heading leads back to the search", await see(() => JSON.stringify(fromPlace({ kind: "search", id: "24/96 vale" })) === JSON.stringify({ kind: "search", words: "24/96 vale" })));

  await search("24/96 night", { songs: 5, albums: 2, names: true });
  is("what has the words in its name comes first, as ever", (await labels()) === "Artists · 1|Albums · 4|Songs · 8|24 bit, 96 kHz: 5 songs, 2 albums|Artists|Albums|Songs");
  await see(() => document.querySelector(".form-head").scrollIntoView());
  await shot(page, "formats-names");
  const before = await again();
  await page.locator("#view > .tracks").first().locator(".track .track-title").nth(1).click();
  await until((before) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length > before, before);
  is("and a press on one of those plays it alone", (await played()).songs.length === 1);

  await search("24/96 nobody", { songs: 0, albums: 0 });
  is("when no song is so, that is said, and there is nothing to press", (await labels()) === "24 bit, 96 kHz: no songs" && !(await page.locator("#view .form-head button").count()) && await see(() => byId("library-said").textContent === ""));
  await search("24/96", { songs: 0, albums: 0, waits: true });
  is("while the library is still being read, that is said", (await labels()).endsWith("your library is still being read. Try again in a minute."));

  await page.setViewportSize({ width: 760, height: 620 });
  await search("24/96 small", { songs: 230, albums: 70 });
  is("in a small window nothing is wider than its room", await see(() => [...document.querySelectorAll("#view > *")].every((one) => one.scrollWidth <= view.clientWidth + 1)));
  await shot(page, "formats-small");
  await see(() => delete window.FAKE_FORM);
  await whole(page, "albums");
  await page.close();
};
