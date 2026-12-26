// Repairing one song on the Fixes tab (app/ui/fixes.js, engine/src/repair.rs), step by step. What each step says is as the
// engine puts it (engine/tests/repair.rs). Called in the middle of steps.js.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("repair")) return;
  const page = await open({ width: 1280, height: 720 }, "");
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 9000 }).then(() => true, () => false);
  const told = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "fixes_tell").map(([, given]) => given.what));
  const steps = page.locator(".fix-repair");
  const press = (words) => steps.locator("button", { hasText: words }).first().click();
  // How the repair stands from now on, and the page asks for it.
  const stands = (repair, look) => see(([repair, look]) => {
    const what = (act, more = {}) => ({ act: `repair-${act}`, song: 21, at: { album: "al-2", disc: 1, track: 3, title: "Half Light" }, ...more });
    const keyed = (keys) => keys.map(([words, act, main, more]) => ({ words, main, what: what(act, more) }));
    const copies = (repair.copies || []).map((copy) => ({ ...copy, keys: keyed([["Get it", "get", false, { copy: copy.id }]]) }));
    const now = { state: "none", words: "", note: "", far: null, hear: [], ...repair, copies, keys: keyed(repair.keys || []) };
    const quiet = look === "quiet", fine = { words: "It's fine", main: quiet, what: { act: "fine", aid: 2 } }, clean = { words: "Get a clean copy", what: { act: "clean", aid: 2 } };
    window.FAKE_FIXES = { busy: true, copies: [], parts: [], out: [], albums: look === "gone" ? [] : [{ key: "a2", title: "Slow Signal", artist: "Oskar Lind", album: "al-2", cover: "c-2", facts: "2001 · FLAC 24/96 · 10 songs", wanted: false, keys: quiet ? [fine, clean] : [clean, fine],
      wrongs: [{ kind: "short", words: quiet ? "1 song is shorter than on another edition" : "1 song breaks off", note: "", keys: [], fine: null, songs: [{ id: 21, disc: 1, track: 3, title: "Half Light", words: quiet ? "Ends quietly at 2:51. Another edition runs to 3:07" : "Breaks off at 2:51 of 3:07", spot: 0.916, ends: true, from: 159, of: 186.6, quiet, repair: now }] }] }] };
    traySoon();
  }, [repair, look]);
  const said = (words) => until((words) => document.querySelector(".fix-repair > .small")?.textContent === words, words);
  const COPIES = [["c1", "3:07", "Slow Signal (2001)", "FLAC 16/44.1 · 23 MB · free now"], ["c2", "3:07", "2001 - Slow Signal [24-96]", "FLAC 24/96 · 71 MB · 4th in line"], ["c3", "3:06", "Oskar Lind - Slow Signal", "FLAC 16/44.1 · 22 MB · free now"], ["c4", "3:07", "Lind", "FLAC 16/44.1 · 23 MB · 2nd in line"], ["c5", "3:07", "music", "FLAC 16/44.1 · 23 MB · 9th in line"], ["c6", "3:08", "A folder with quite a long name indeed, for a folder of songs that somebody shares with everybody", "FLAC 16/44.1 · 23 MB · 31st in line"]].map(([id, time, title, words]) => ({ id, time, title, words }));

  await stands({ keys: [["Repair this song", "search", false]] }, "quiet");
  await page.click("#go-inbox");
  await page.locator('.wish-tabs [data-tab="fixes"]').click();
  is("of a song that ends quietly it is said, and that it's fine is the first key", await until(() => document.querySelector(".fix-song .small")?.textContent === "Ends quietly at 2:51. Another edition runs to 3:07") && await see(() => {
    const keys = [...document.querySelectorAll(".fix-card button")].filter((key) => key.offsetParent && key.matches(".ma-btn"));
    return keys.map((key) => key.textContent.trim()).join() === "Repair this song,It's fine,Get a clean copy" && keys.filter((key) => key.classList.contains("is-on")).map((key) => key.textContent.trim()).join() === "It's fine";
  }));
  await stands({ keys: [["Repair this song", "search", true]] });
  is("one that breaks off is to be repaired", await until(() => document.querySelector(".fix-repair .ma-btn.is-on")?.textContent.trim() === "Repair this song" && document.querySelectorAll(".fix-card .ma-btn.is-on").length === 1 && document.querySelector(".fix-wrong .tray-state").textContent === "1 song breaks off"));
  await page.waitForTimeout(600);
  await shot(page, "repair-1");
  await press("Repair this song");
  is("the press has Atlas look for it", await until(() => window.FAKE_ASKED.some(([name]) => name === "fixes_tell")) && JSON.stringify(await told()) === JSON.stringify([{ act: "repair-search", song: 21, at: { album: "al-2", disc: 1, track: 3, title: "Half Light" } }]));

  await stands({ state: "searching", words: "Looking for it on Soulseek.", keys: [["Stop", "stop"]] });
  is("it says that it looks, and can be stopped", await said("Looking for it on Soulseek.") && await steps.locator("button", { hasText: "Stop" }).isVisible());
  await see(() => (window.MARKED = document.querySelector(".fix-head img")));
  const FOUND = "6 copies are whole. 12 others end too early as well.";
  await stands({ state: "found", words: FOUND, copies: COPIES, keys: [["Search again", "search"], ["Leave it", "stop"]] });
  is("four of the copies are listed, and a key for the others", await said(FOUND) && await see(() => document.querySelectorAll(".fix-found").length === 4 && document.querySelector(".fix-repair > .link").textContent === "and 2 more" && document.querySelector(".fix-time").textContent === "3:07"));
  is("nothing else on the card was drawn anew", await see(() => window.MARKED.isConnected));
  await shot(page, "repair-2");
  await page.locator(".fix-repair > .link").click();
  is("a press shows them", await see(() => document.querySelectorAll(".fix-found").length === 6 && !document.querySelector(".fix-repair > .link")));
  is("and none is wider than the card", await see(() => { const card = document.querySelector(".fix-card").getBoundingClientRect(); return [...document.querySelectorAll(".fix-found *")].every((one) => one.getBoundingClientRect().right <= card.right - 14); }));
  await steps.locator(".fix-found").nth(1).locator("button").click();
  is("one of them is got, by a press", await until(() => window.FAKE_ASKED.filter(([name]) => name === "fixes_tell").length === 2) && (await told()).at(-1).act === "repair-get" && (await told()).at(-1).copy === "c2");

  await stands({ state: "getting", words: "On its way, 40%.", note: "2001 - Slow Signal [24-96] · FLAC 24/96 · 71 MB", far: 0.4, keys: [["Stop", "stop"]] });
  is("it says how far it is", await said("On its way, 40%.") && await see(() => { const bar = document.querySelector(".fix-repair > .fix-bar"); return bar.style.getPropertyValue("--spot") === "0.4" && bar.offsetWidth > 100; }));
  await stands({ state: "checking", words: "It is here. Doctor plays it through and compares it with yours." });
  is("then Doctor plays it through", await said("It is here. Doctor plays it through and compares it with yours.") && await see(() => !document.querySelector(".fix-repair button")));

  const NEW = { song: 21, size: 71000000, quality: "FLAC 16/44.1", seconds: 187 }, HERE = "It is here. It is the same song, and it plays to the end.";
  await stands({ state: "here", words: HERE, note: "Yours is FLAC 24/96, the new one is FLAC 16/44.1.", hear: [{ name: "Yours", time: "2:51", far: 0.916, from: 159, new: null }, { name: "New", time: "3:07", far: 1, from: 159, new: NEW }], keys: [["Put it in", "put", true], ["Throw it away", "away"]] });
  is("both are there to be heard, and the quality of each is said", await said(HERE) && await see(() => [...document.querySelectorAll(".fix-both")].map((row) => row.innerText.replace(/\s+/g, " ").trim()).join() === "Yours 2:51,New 3:07" && [...document.querySelectorAll(".fix-repair > .small")].at(-1).textContent === "Yours is FLAC 24/96, the new one is FLAC 16/44.1."));
  await page.waitForTimeout(300);
  await shot(page, "repair-3");
  await page.getByTitle("Hear yours from the same moment · Half Light").click();
  await until(() => window.FAKE_ASKED.filter(([name]) => name === "queue_hear").length === 1);
  await page.getByTitle("Hear the new one from the same moment · Half Light").click();
  is("each is heard from the same moment, a little before the old one ends", await until(() => window.FAKE_ASKED.filter(([name]) => name === "queue_hear").length === 2) && await see(() => {
    const asked = (what) => window.FAKE_ASKED.filter(([name]) => name === what).map(([, given]) => given);
    return asked("queue_hear").every((one) => one.seconds === 159) && !("new" in asked("fixes_song")[0].song) && asked("fixes_song")[1].song.new.size === 71000000;
  }));

  await see(() => (window.FAKE_SAID = { said: "Half Light is whole again. The old file is in the trash for 14 days.", undo: { act: "repair-undo", song: 21 } }));
  await press("Put it in");
  await until(() => window.FAKE_ASKED.at(-1) && window.FAKE_ASKED.filter(([name]) => name === "fixes_tell").length === 3);
  await stands({}, "gone");
  is("what became of it is said, with Undo", await until(() => document.querySelector(".fix-card.is-gone .fix-said p")?.textContent === "Half Light is whole again. The old file is in the trash for 14 days.") && (await told()).at(-1).act === "repair-put" && await page.locator(".fix-card .fix-said button", { hasText: "Undo" }).isVisible());
  await page.waitForTimeout(400);
  await shot(page, "repair-4");
  await page.locator(".fix-card .fix-said button", { hasText: "Undo" }).click();
  is("and Undo has the old file put back", await until(() => window.FAKE_ASKED.filter(([name]) => name === "fixes_tell").length === 4) && (await told()).at(-1).act === "repair-undo");

  await page.setViewportSize({ width: 760, height: 620 });
  await stands({ state: "failed", words: "The other side refused it.", copies: COPIES.slice(3), keys: [["Search again", "search"], ["Leave it", "stop"]] });
  is("in a small window all of it stays in its card", await said("The other side refused it.") && await see(() => [...document.querySelectorAll(".fix-card :is(button, p, span)")].filter((one) => one.offsetParent).every((one) => one.getBoundingClientRect().right <= document.querySelector(".fix-card").getBoundingClientRect().right + 1)));
  await shot(page, "repair-small");
  await page.close();
};
