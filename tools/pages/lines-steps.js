// What a search finds in the lyrics (app/ui/lines.js, engine/src/lines.rs). Called in the middle of steps.js.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  if (!part("lines")) return;
  const page = await open({ width: 1280, height: 800 });
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 6000 }).then(() => true, () => false);
  const asked = (what) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), what);
  const search = async (words) => {
    await page.fill("#search", words);
    await page.press("#search", "Enter");
    await until((words) => shown && here.kind === "search" && here.words === words, words);
  };
  await search("heart");
  is("without a line of it a search is as it was", await see(() => !document.querySelector(".found-lines").childElementCount && document.querySelector("#view > .link").hidden && document.querySelectorAll("#view .track").length === 8));

  await see(() => (window.FAKE_LINES = 9));
  await search("heart of");
  is("songs with the words in their lyrics stand under the others, a few at first", await until(() => document.querySelectorAll(".found-lines .track").length === 6) && await see(() => document.querySelector(".found-list > .ma-label").textContent === "Lyrics · the first 6. More words find fewer." && document.querySelector(".found-lines").previousElementSibling.classList.contains("tracks")));
  is("each with its line, the words marked, and when it is sung", await see(() => {
    const [first] = document.querySelectorAll(".found-lines .track");
    return first.querySelector(".found-words").textContent === "Oh, heart of of mine" && [...first.querySelectorAll("mark")].map((one) => one.textContent).join() === "heart of" && first.querySelector(".found-at").textContent === "0:51" && Boolean(first.querySelector(".cover") && first.querySelector(".track-heart"));
  }));
  is("one that was found by its sound shows both", await see(() => { const row = document.querySelectorAll(".found-lines .track")[1]; return row.querySelectorAll(".found-words").length === 2 && row.querySelector(".found-under mark").textContent === "heart of" && !row.querySelector(".found-words:not(.found-under) mark"); }));
  await page.locator("#view > .link").click();
  is("a line on top goes there", await until(() => document.querySelector(".found-lines").getBoundingClientRect().top < 260) && (await page.locator("#view > .link").innerText()) === "9 songs have it in the lyrics");
  await page.waitForTimeout(500);
  await shot(page, "lines");
  is("none is wider than its room", await see(() => [...document.querySelectorAll(".found-lines .track")].every((row) => row.scrollWidth <= row.clientWidth + 1)));

  const [lined, plays] = await see(() => [queue.songs.length, playsAsked]);
  await page.locator(".found-lines .track").nth(2).locator(".found-words").click();
  is("a press plays the song from a moment before its line, and what was lined up stays", await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_hear")) && await see(([lined]) => {
    const [given] = window.FAKE_ASKED.filter(([name]) => name === "queue_hear").map(([, given]) => given);
    return given.song.id === "s-42" && given.seconds === 52.69 && queue.songs.length === lined + 1 && !window.FAKE_ASKED.some(([name]) => name === "queue_play");
  }, [lined]));
  is("a Play from before that is still getting its songs gives way to it", await see(() => playsAsked) === plays + 1);
  await page.locator(".found-lines .track").nth(3).locator(".track-title").click();
  is("where nobody knows when it is sung it plays from the start", await until(() => window.FAKE_ASKED.filter(([name]) => name === "queue_hear").length === 2) && (await asked("queue_hear"))[1].seconds === 0 && await see(() => !document.querySelectorAll(".found-lines .track")[3].querySelector(".found-at")));
  await page.locator(".found-list > .ma-btn").click();
  is("More shows all of them", await until(() => document.querySelectorAll(".found-lines .track").length === 9 && !document.querySelector(".found-list > .ma-btn")) && await see(() => document.querySelector(".found-list > .ma-label").textContent === "Lyrics · 9"));

  // Songs that mean it in another language.
  await see(() => { window.FAKE_LINES = 7; window.FAKE_ENGLISH = 8; });
  await search("the rain");
  is("songs that mean it in another language have a list of their own under those that sing it", await until(() => document.querySelectorAll(".found-list").length === 2) && await see(() => [...document.querySelectorAll(".found-list > .ma-label")].map((one) => one.textContent).join("|") === "Lyrics · the first 6. More words find fewer.|In other languages · the first 6. More words find fewer." && document.querySelector("#view > .link").textContent === "15 songs have it in the lyrics"));
  is("each with its line and the English of it, the words marked there", await see(() => {
    const [line, english] = document.querySelectorAll(".found-list:last-child .track .found-words");
    return line.textContent === "雨が降る夜に" && !line.querySelector("mark") && english.textContent === "On a night when the rain falls" && english.querySelector("mark").textContent === "the rain";
  }));
  await see(() => document.querySelector(".found-list:last-child").scrollIntoView());
  await shot(page, "lines-english");
  await page.locator(".found-list:last-child > .ma-btn").click();
  is("More shows the rest of that list and leaves the other", await until(() => document.querySelectorAll(".found-list:last-child .track").length === 8) && await see(() => document.querySelectorAll(".found-list:first-child .track").length === 6 && Boolean(document.querySelector(".found-list:first-child > .ma-btn"))) && (await asked("search_lines")).at(-1).all === "english");
  await see(() => { window.FAKE_LINES = 0; window.FAKE_ENGLISH = 1; });
  await search("only meant");
  is("when nobody sings it, only the others stand there", await until(() => document.querySelectorAll(".found-list").length === 1) && await see(() => document.querySelector(".found-list > .ma-label").textContent === "In other languages · 1" && document.querySelector("#view > .link").textContent === "1 song has it in the lyrics"));
  await see(() => (window.FAKE_ENGLISH = 0));

  // Atlas takes longer than Navidrome.
  await see(() => { window.FAKE_LINES_WAIT = 1500; window.FAKE_LINES = 2; });
  await search("slow heart");
  is("what is slow to come does not keep the rest waiting", await see(() => document.querySelectorAll("#view .track").length === 8 && !document.querySelector(".found-lines .track")));
  is("and comes in behind it", await until(() => document.querySelectorAll(".found-lines .track").length === 2 && !document.querySelector("#view > .link").hidden));
  await see(() => { window.FAKE_LINES_WAIT = 0; window.FAKE_NO_LINES = "Atlas can't be reached: the connection was closed."; });
  await search("no atlas");
  is("when nobody could look it says so, and the rest is there", await until(() => document.querySelector(".found-lines .small")?.textContent === "The lyrics were not looked through. Atlas can't be reached: the connection was closed.") && await see(() => document.querySelectorAll("#view .track").length === 8));
  await see(() => { delete window.FAKE_NO_LINES; window.FAKE_LINES = 3; });
  await page.setViewportSize({ width: 760, height: 620 });
  await search("small");
  await until(() => document.querySelectorAll(".found-lines .track").length === 3);
  await see(() => document.querySelector(".found-lines").scrollIntoView());
  is("in a small window a long line goes on under itself", await see(() => [...document.querySelectorAll(".found-lines .track *")].filter((one) => one.offsetParent && one.offsetWidth).every((one) => one.getBoundingClientRect().right <= document.querySelector(".found-lines").getBoundingClientRect().right + 1)));
  await shot(page, "lines-small");
  await whole(page, "albums");
  await page.close();
};
