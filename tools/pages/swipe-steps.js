// Swipes in the new look (app/ui/swipe.js): a page to the one before and back again, and the keys beside a song. The numbers are
// docs/SWIPES.md's. Called at the end of steps.js, and cut into parts as it is. The pictures "swipe-*" are for looking at.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  const WIDE = { width: 1280, height: 800 };
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 6000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const ready = () => until(() => typeof byId === "function" && document.readyState === "complete" && !byId("top").hidden && Boolean(here) && shown);
  const start = async (size = WIDE, look = "on") => {
    page = await open(size, "");
    await see((look) => localStorage.setItem("design-refresh", look), look);
    await page.reload();
    await ready();
    // A finger, and two on a trackpad, that begin on `of` or at a place. `way` has each step: how far it is from the start.
    await see(() => {
      const at = (of) => {
        if (Array.isArray(of)) return of;
        const { left, top, width, height } = (typeof of === "string" ? document.querySelector(of) : of).getBoundingClientRect();
        return [left + width / 2, top + height / 2];
      };
      const drawn = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
      window.FINGER = async (of, way, lets = "pointerup") => {
        const [x, y] = at(of), on = document.elementFromPoint(x, y);
        const send = (type, by = 0, down = 0) => on.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, pointerId: 7, pointerType: "touch", isPrimary: true, button: type === "pointermove" ? -1 : 0, buttons: 1, clientX: x + by, clientY: y + down }));
        send("pointerdown");
        for (const step of way) {
          send("pointermove", ...[step].flat());
          // (a finger that rests on a song picks it: on a busy NAS a picture can take that long)
          if (Math.hypot(...[step].flat()) > 11) await drawn();
        }
        if (lets) send(lets, ...[way.at(-1)].flat());
      };
      window.PAD = async (of, steps) => {
        const [x, y] = at(of), on = document.elementFromPoint(x, y);
        for (const step of steps) {
          const [by, down = 0] = [step].flat(), one = new WheelEvent("wheel", { bubbles: true, cancelable: true, clientX: x, clientY: y, deltaX: -by, deltaY: down });
          Object.defineProperty(one, "wheelDeltaX", { value: by * 1.2 });
          on.dispatchEvent(one);
          await drawn();
        }
      };
      window.ROW = (nth) => [...document.querySelectorAll("#view .track[data-song]")][nth];
    });
  };
  const finger = (of, way, lets) => see(([of, way, lets]) => window.FINGER(of, way, lets), [of, way, lets]);
  const pad = (of, steps) => see(([of, steps]) => window.PAD(of, steps), [of, steps]);
  const onRow = (nth, way, lets) => see(([nth, way, lets]) => window.FINGER(window.ROW(nth), way, lets), [nth, way, lets]);
  const to = async (place) => {
    await see((place) => { go(place); }, place);
    await until((kind) => shown && here.kind === kind, place.kind);
    await wait(60);
  };
  const kind = () => see(() => here.kind);
  const still = () => until(() => !document.documentElement.classList.contains("is-turning") && !document.querySelector(".sw-arrow"));
  // A place on the page that is no song.
  const empty = () => see(() => { const { left, top, width } = byId("library").getBoundingClientRect(); return [left + width / 2, top + 6]; });
  const asked = (what) => see((what) => window.FAKE_ASKED.filter(([name]) => name === what).map(([, given]) => given), what);
  const titles = () => see(() => queue.songs.map((song) => song.title));

  if (part("swipe-pages")) {
    await start();
    const forwardIs = () => see(() => { const key = document.querySelector("#sw-forward"); return key.checkVisibility() && !key.disabled; });
    is("the new look has a key for Forward beside Back, which rests", await see(() => byId("back").nextElementSibling.id === "sw-forward") && !(await forwardIs()));
    await to({ kind: "playlists" });
    await to({ kind: "songs" });
    await see(() => { byId("library").scrollTop = 300; });
    await page.click("#back");
    is("Back goes to the page before", await until(() => here.kind === "playlists") && await still());
    is("then Forward can be pressed", await forwardIs());
    await page.click("#sw-forward");
    is("and leads to where one was, scrolled as it was", await until(() => here.kind === "songs" && byId("library").scrollTop === 300) && !(await forwardIs()) && await still());
    await page.keyboard.press("Alt+ArrowLeft");
    is("so do Alt and the arrows", await until(() => here.kind === "playlists") && await still());
    await page.keyboard.press("Alt+ArrowRight");
    await until(() => here.kind === "songs");
    await still();
    await page.keyboard.press("Control+[");
    await until(() => here.kind === "playlists");
    await still();
    await to({ kind: "favorites" });
    is("going anywhere new, there is nothing to go forward to", !(await forwardIs()) && await see(() => ahead.length === 0));

    // By finger.
    await finger(await empty(), [6, 40, 70], null);
    is("swiped to the right an arrow comes, with a ring that fills", await see(() => { const arrow = document.querySelector(".sw-arrow:not(.sw-ahead)"); return Number(arrow?.style.getPropertyValue("--sw-progress")) === 0.7; }));
    await shot(page, "swipe-arrow");
    await see(() => dispatchEvent(new PointerEvent("pointerup", { pointerId: 7, pointerType: "touch" })));
    is("let go too early nothing goes, and the arrow is away", await still() && (await kind()) === "favorites");
    await finger(await empty(), [20, 60, 110, 60]);
    is("nor when it was taken back", await still() && (await kind()) === "favorites");
    await finger(await empty(), [20, 60, 130]);
    is("swiped all the way the page goes back", await until(() => here.kind === "playlists") && await still());
    await finger(await empty(), [-20, -60, -130]);
    is("and to the left forward again", await until(() => here.kind === "favorites") && await still());
    await finger(await empty(), [-20, -60, -130]);
    is("with nothing to go to no arrow comes", !(await see(() => document.querySelector(".sw-arrow"))) && (await kind()) === "favorites");
    await finger(await empty(), [[2, 30], [130, 60]]);
    is("up and down is no swipe", (await kind()) === "favorites" && !(await see(() => document.querySelector(".sw-arrow"))));
    await finger(await empty(), [20, 60, 130], "pointercancel");
    is("nor one that the system took away", await still() && (await kind()) === "favorites");

    // On a trackpad.
    await pad(await empty(), [8, 20, 30]);
    is("on a trackpad too it draws back when it was too short", await until(() => document.querySelector(".sw-arrow.sw-dismiss") || !document.querySelector(".sw-arrow")) && await still() && (await kind()) === "favorites");
    await wait(200);
    await pad(await empty(), [8, 30, 40, 40, 60, 60, 40, 20, 10, 5]);
    is("and goes once the ring is full, one page and no more", await until(() => here.kind === "playlists") && await still() && await see(() => trail.length > 0));
    await wait(200);
    await pad(await empty(), [[3, 20], [9, 40], [30, 60], [90, 60]]);
    is("scrolled up or down nothing goes", (await kind()) === "playlists");
    await wait(200);
    await see(() => { const one = new WheelEvent("wheel", { bubbles: true, deltaX: -240 }); Object.defineProperty(one, "wheelDeltaX", { value: 240 }); byId("library").dispatchEvent(one); });
    await wait(200);
    is("a mouse's wheel never does", (await kind()) === "playlists");

    // From the Settings it shuts them, and slides nothing.
    await page.click("#go-settings");
    await wait(400);
    await finger("#settings .set-title", [20, 60, 130]);
    is("in the Settings it goes back to the page", await until(() => byId("settings").hidden) && (await kind()) === "playlists");
    await still();

    // The slide itself, held in the middle of its way.
    const hold = async (does, share) => {
      await see((does) => { turnPage(does === "back" ? back : forward); }, does);
      await until(() => document.getAnimations().some((one) => one.effect.pseudoElement?.includes("(page)")));
      await see((share) => { for (const one of document.getAnimations()) if (one.effect.pseudoElement?.startsWith("::view-transition")) { one.pause(); one.currentTime = one.effect.getComputedTiming().duration * share; } }, share);
      await wait(120);
    };
    const letGo = () => see(() => { for (const one of document.getAnimations()) if (one.effect.pseudoElement?.startsWith("::view-transition")) one.finish(); });
    await to({ kind: "library" });
    await until(() => document.querySelector("#view .card[data-album]"));
    const album = await see(() => document.querySelector("#view .card[data-album]").dataset.album);
    await to({ kind: "album", id: album });
    await wait(1200);
    await hold("back", 0.18);
    is("the page on top leaves, and what stands around it lies over it", await see(() => { const names = document.getAnimations().map((one) => one.effect.pseudoElement).filter(Boolean); return ["page", "page-top", "page-bar"].every((name) => names.some((one) => one.includes(`(${name})`))); }));
    is("the large cover flies to its card", await see(() => document.getAnimations().some((one) => one.effect.pseudoElement === "::view-transition-group(page-sleeve)") && !document.documentElement.classList.contains("no-sleeve")));
    await shot(page, "swipe-back");
    await letGo();
    is("and all of it is gone afterwards", await still() && (await kind()) === "library" && await see(() => !document.querySelector(".sw-sleeve")));
    await hold("forward", 0.18);
    await shot(page, "swipe-forward");
    await letGo();
    await still();
    const flies = () => see(() => document.getAnimations().some((one) => one.effect.pseudoElement?.includes("(page-sleeve)")));
    await page.keyboard.press("Alt+ArrowLeft");
    await still();
    await see(() => { byId("library").scrollTop = 400; });
    await hold("forward", 0.4);
    await letGo();
    await still();
    await hold("back", 0.4);
    is("a card that is scrolled away has no cover come to it: that leaves with its page", await see(() => document.documentElement.classList.contains("no-sleeve")) && await flies());
    await shot(page, "swipe-back-away");
    await letGo();
    await still();
    await to({ kind: "playlists" });
    await to({ kind: "album", id: album });
    await hold("back", 0.4);
    is("nor does one fly to a page without its card", !(await flies()));
    await letGo();
    await still();
    await to({ kind: "library" });
    await to({ kind: "album", id: album });
    await page.keyboard.press("Alt+ArrowLeft");
    await page.keyboard.press("Alt+ArrowLeft");
    is("pressed twice in a row it goes back twice", await until(() => here.kind === "playlists") && await still());

    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.click("#sw-forward");
    is("with less motion the page changes at once", (await kind()) === "library" && await see(() => !document.documentElement.classList.contains("is-turning")));
    await page.close();

    await start(WIDE, "off");
    await to({ kind: "playlists" });
    await to({ kind: "favorites" });
    await finger(await empty(), [20, 60, 130]);
    is("without the new look nothing swipes, and there is no key for Forward", (await kind()) === "favorites" && await see(() => !document.querySelector("#sw-forward, .sw-arrow")));
    await page.keyboard.press("Alt+ArrowLeft");
    await page.keyboard.press("Alt+ArrowRight");
    is("but the keyboard goes forward there too", (await kind()) === "favorites");
    await page.close();
  }

  if (part("swipe-songs")) {
    await start();
    // The pretend queue takes songs.
    await see(() => { window.FAKE_ADDS = true; });
    await to({ kind: "songs" });
    await until(() => document.querySelectorAll("#view .track[data-song]").length > 8);
    const tray = () => see(() => { const row = document.querySelector(".sw-active"); return row ? [Math.round(parseFloat(row.style.getPropertyValue("--sw-x"))), [...row.querySelectorAll(".sw-action")].map((key) => key.getAttribute("aria-label")).join()].join(" ") : null; });
    const lands = (words) => until((words) => { const row = document.querySelector(".sw-active"); return (row ? [Math.round(parseFloat(row.style.getPropertyValue("--sw-x"))), [...row.querySelectorAll(".sw-action")].map((key) => key.getAttribute("aria-label")).join()].join(" ") : null) === words; }, words);
    const says = (words) => until((words) => notesOpen.at(-1)?.node.querySelector(".note-title").textContent === words, words);
    const undo = () => see(() => notesOpen.at(-1).node.querySelector("button").click());
    const name = (nth) => see((nth) => window.ROW(nth).querySelector(".track-title").textContent, nth);
    const songs = await titles(), third = await name(2);

    await onRow(2, [6, 20, 30]);
    is("a song that is pulled a little goes back into its place", await lands(null) && (await see(() => window.FAKE_ASKED.every(([asked]) => asked !== "queue_add"))));
    await onRow(2, [20, 120, 180]);
    is("pulled to the right it has Play next and Add to queue beside it, and they stay", await lands("244 Play next,Add to queue"));
    await wait(200);
    await shot(page, "swipe-song-keys");
    is("the song's name has room beside them, and nothing stands out of the row", await see(() => { const row = document.querySelector(".sw-active"), its = row.getBoundingClientRect(), title = row.querySelector(".track-title").getBoundingClientRect(), last = [...row.querySelectorAll(".sw-action")].at(-1).getBoundingClientRect(); return title.left >= last.right && title.right <= its.right && title.width > 40; }));
    await page.locator(".sw-action", { hasText: "Add to queue" }).click();
    is("Add to queue puts it at the end, and a note says so", await says(`${third} is in the queue`) && (await titles()).join() === [...songs, third].join() && await lands(null));
    is("not at the top of the page as well", await see(() => byId("library-said").textContent === ""));
    is("the note stands at the bottom left, over the bar", await see(() => { const note = notesOpen.at(-1).node.getBoundingClientRect(), bar = byId("bar").getBoundingClientRect(); return note.left === bar.left && note.right <= byId("side").getBoundingClientRect().left && note.bottom < bar.top; }));
    await shot(page, "swipe-song-note");
    await undo();
    is("Undo takes it out again", await until((many) => queue.songs.length === many, songs.length) && (await titles()).join() === songs.join() && await see(() => !notesOpen.length));

    await onRow(2, [20, 180, 340], null);
    is("pulled further than both, Play next takes the place of the other", await until(() => { const [first, second] = document.querySelectorAll(".sw-ready .sw-action"); return second && second.getBoundingClientRect().width < 6 && first.getBoundingClientRect().width > 300; }));
    await shot(page, "swipe-song-far");
    await see(() => dispatchEvent(new PointerEvent("pointerup", { pointerId: 7, pointerType: "touch" })));
    const at = await see(() => queue.at);
    is("and letting go does it at once", await says(`${third} plays next`) && await see(([at, third]) => queue.songs[at + 1].title === third, [at, third]) && await lands(null));
    await undo();
    is("which can be taken back too", await until((many) => queue.songs.length === many, songs.length) && (await titles()).join() === songs.join());

    // Its heart.
    const loved = (nth) => see((nth) => window.ROW(nth).classList.contains("is-loved"), nth);
    const plain = await see(() => [...document.querySelectorAll("#view .track[data-song]")].findIndex((row, nth) => nth > 2 && !row.classList.contains("is-loved") && row.dataset.song !== current().id));
    await onRow(plain, [-20, -60]);
    is("pulled to the left there is Love", await lands("-112 Love"));
    await wait(200);
    await shot(page, "swipe-song-love");
    await onRow(plain, [-20, -50, -100]);
    is("pulled on it is loved at once", await until((nth) => window.ROW(nth).classList.contains("is-loved"), plain) && await says(`${await name(plain)} is loved`) && (await asked("love_song")).at(-1).on === true);
    await undo();
    is("Undo takes the heart back", await until((nth) => !window.ROW(nth).classList.contains("is-loved"), plain) && (await asked("love_song")).at(-1).on === false);
    await onRow(plain, [-20, -100]);
    await until((nth) => window.ROW(nth).classList.contains("is-loved"), plain);
    await lands(null);
    await onRow(plain, [-20, -60]);
    is("one that is loved has Take back there", await lands("-112 Take back"));
    await page.locator(".sw-action").click();
    is("which does it", await until((nth) => !window.ROW(nth).classList.contains("is-loved"), plain) && await says(`${await name(plain)} is not loved any more`));

    // What shuts the keys, and what does not play a song by the way.
    const plays = (await asked("queue_play")).length;
    await onRow(2, [20, 180]);
    await lands("244 Play next,Add to queue");
    await page.mouse.click(...(await see(() => { const { right, top, height } = document.querySelector(".sw-active").getBoundingClientRect(); return [right - 60, top + height / 2]; })));
    is("a press on the song beside its keys only shuts them", await lands(null) && (await asked("queue_play")).length === plays);
    await onRow(2, [20, 180]);
    await lands("244 Play next,Add to queue");
    await page.keyboard.press("Escape");
    is("so does Escape", await lands(null));
    await onRow(2, [20, 180]);
    await lands("244 Play next,Add to queue");
    await onRow(4, [20, 180]);
    is("only one song has its keys open", await until(() => document.querySelectorAll(".sw-active").length === 1) && await see(() => document.querySelector(".sw-active") === window.ROW(4)));
    await see(() => { byId("library").scrollTop = 60; });
    is("scrolling shuts them", await lands(null));
    await see(() => { byId("library").scrollTop = 0; });
    await wait(100);

    // A trackpad over a song, and at the edge of the page. What a mouse does stays as it is.
    await see(() => window.PAD(window.ROW(3), [12, 40, 90, 200, 300]));
    is("a trackpad opens the keys, and does nothing by itself", await lands("244 Play next,Add to queue") && await see(() => !document.querySelector(".sw-ready")) && (await kind()) === "songs");
    await wait(200);
    await see(() => window.PAD(window.ROW(3), [-20, -200, -90]));
    is("and shuts them again", await lands(null));
    await wait(200);
    const edge = await see(() => { const { left, top, height } = window.ROW(3).getBoundingClientRect(); return [left + 20, top + height / 2]; });
    await finger(edge, [20, 60, 130]);
    is("at the edge of the page it is the page that goes, also over a song", await until(() => here.kind !== "songs") && await still());
    await page.click("#sw-forward");
    await until(() => here.kind === "songs");
    await still();
    const box = await see(() => { const { left, top, width, height } = window.ROW(2).getBoundingClientRect(); return [left + width / 2, top + height / 2]; });
    await page.mouse.move(...box);
    await page.mouse.down();
    await page.mouse.move(box[0] + 120, box[1], { steps: 6 });
    is("a mouse picks the song", await see(() => several.rows.size === 1 && !document.querySelector(".sw-active")));
    await page.mouse.up();
    await onRow(4, [20, 180]);
    is("while songs are picked none has its keys", !(await tray()) && (await kind()) === "songs");
    await page.keyboard.press("Escape");

    // In the queue.
    const line = await titles(), last = line.length - 1;
    const inQueue = (at, way, lets) => see(([at, way, lets]) => window.FINGER([...document.querySelectorAll("#queue-box .queue-row")].find((row) => Number(row.dataset.at) === at), way, lets), [at, way, lets]);
    await inQueue(last, [20, 90]);
    is("a song in the queue has Play next and Take out, as signs", await lands("112 Play next,Take out") && await see(() => [...document.querySelectorAll(".sw-action span")].every((word) => !word.checkVisibility())));
    await wait(200);
    await shot(page, "swipe-queue-keys");
    await page.locator(".sw-action").first().click();
    is("Play next moves it there", await says(`${line[last]} plays next`) && await see(([title, many]) => queue.songs[queue.at + 1].title === title && queue.songs.length === many, [line[last], line.length]));
    await undo();
    is("and Undo puts it back where it was", await until((line) => queue.songs.map((song) => song.title).join() === line, line.join()));
    await inQueue(last - 1, [20, 90]);
    await lands("112 Play next,Take out");
    await page.locator(".sw-action").last().click();
    is("Take out takes it out", await says(`${line[last - 1]} is out of the queue`) && await see((many) => queue.songs.length === many - 1, line.length));
    await undo();
    is("and Undo puts it back there too", await until((line) => queue.songs.map((song) => song.title).join() === line, line.join()));
    await inQueue(last, [-20, -60]);
    is("to the left it has Love", await lands(`-112 ${await see((at) => queue.songs[at].loved, last) ? "Take back" : "Love"}`));
    await shot(page, "swipe-queue-love");
    await page.close();

    // History does not know of a song whether it is loved.
    await start();
    await to({ kind: "history" });
    await until(() => document.querySelectorAll("#view .track[data-song]").length > 4);
    const heart = await see(() => [...document.querySelectorAll("#view .track[data-song]")].findIndex((row) => row.dataset.song === "s-4"));
    await see((nth) => window.ROW(nth).scrollIntoView({ block: "center" }), heart);
    await wait(100);
    await onRow(heart, [-20, -50, -100]);
    is("one in History that was loved already stays so, and there is nothing to take back", await says(`${await name(heart)} is loved already`) && (await asked("love_song")).length === 0 && await see(() => !notesOpen.at(-1).node.querySelector("button")));
    await page.close();

    await start({ width: 960, height: 700 });
    await to({ kind: "songs" });
    await until(() => document.querySelectorAll("#view .track[data-song]").length > 8);
    await onRow(2, [20, 180]);
    await wait(400);
    await shot(page, "swipe-song-narrow");
    is("beside the queue in a small window the keys and the name have room", await see(() => { const row = document.querySelector(".sw-active"), title = row.querySelector(".track-title").getBoundingClientRect(), last = [...row.querySelectorAll(".sw-action")].at(-1).getBoundingClientRect(); return title.left >= last.right && title.right <= row.getBoundingClientRect().right && title.width > 40; }));
    await page.close();
  }
};
