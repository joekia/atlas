// The top of the window: the row does what a title bar does. On the Mac its three buttons stand in it, on Windows the page draws three keys.
module.exports = async ({ part, open, whole, is, shot }) => {
  if (!part("row")) return;
  const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
  // What the window was asked for since the last look.
  const asked = () => page.evaluate(() => {
    const all = window.FAKE_ASKED.filter(([name]) => name.startsWith("window_")).slice(window.ROW_SEEN || 0);
    window.ROW_SEEN = (window.ROW_SEEN || 0) + all.length;
    return all.map(([name, what]) => name.slice(7) + (what && "away" in what ? ` ${what.away ? "away" : "here"}` : "")).join(", ");
  });
  const spot = (one) => page.locator(one).first().evaluate((node) => { const { left, top, width, height } = node.getBoundingClientRect(); return { left, top, width, height, right: left + width }; });
  // The buttons, drawn where the engine puts them (engine/src/window.rs), for the pictures.
  const lights = () => page.evaluate(() => {
    const clamp = (least, at, most) => Math.round(Math.min(most, Math.max(least, at))), row = clamp(64, innerHeight * 0.091, 90), edge = clamp(24, innerWidth * 0.031, 66);
    document.querySelectorAll(".a-light").forEach((one) => one.remove());
    ["#ff5f57", "#febc2e", "#28c840"].forEach((colour, nth) => {
      const one = Object.assign(document.createElement("i"), { className: "a-light" });
      Object.assign(one.style, { position: "fixed", zIndex: 99, width: "14px", height: "14px", borderRadius: "50%", background: colour, left: `${edge + nth * 23}px`, top: `${Math.round((row - 14) / 2)}px`, pointerEvents: "none", opacity: document.documentElement.classList.contains("has-buttons") && !buttonsAway ? 1 : 0 });
      document.body.append(one);
    });
    return { right: edge + 60, middle: row / 2 };
  });
  let page = await open({ width: 1280, height: 828 });
  is("the page asks how the window is, and has room for the buttons", (await asked()) === "row here, keys" && await page.evaluate(() => document.documentElement.classList.contains("has-buttons")));
  await whole(page, "albums");
  is("the word is gone from the row, and stays on what's new", await page.evaluate(() => !document.querySelector(".top .wordmark") && !/ATLAS/i.test(byId("top").innerText) && Boolean(document.querySelector(".news-top .wordmark"))));
  const tight = [];
  for (const [width, height] of [[2560, 1440], [1920, 1080], [1280, 828], [1080, 700], [900, 600]]) {
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(350);
    const { right, middle } = await lights(), back = await spot("#back"), nav = await spot(".top nav"), card = await spot("#view .card");
    const fits = back.left - right >= 12 && back.left - right <= 28 && Math.abs(back.top + back.height / 2 - middle) <= 1.5 && nav.left - back.right >= 12 && Math.abs(right - 60 - card.left) <= 1;
    if (!fits) tight.push(`${width}: ${JSON.stringify({ right, middle, back, nav: nav.left, card: card.left })}`);
    await shot(page, `row-${width}`);
  }
  is(`they stand in line with the covers and in the middle of the row, with the back key after them, in every window${tight.length ? `: ${tight.join("; ")}` : ""}`, !tight.length);
  await page.setViewportSize({ width: 1280, height: 828 });
  await page.waitForTimeout(350);

  // Moving the window.
  const [back, nav, search] = [await spot("#back"), await spot(".top nav"), await spot("#search")];
  const between = [(back.right + nav.left) / 2, 40];
  await asked();
  await page.mouse.click(...between);
  is("a press between the back key and the tabs moves the window", (await asked()) === "drag");
  await page.mouse.click((nav.right + search.left) / 2, 40);
  await page.mouse.click(4, 6);
  is("so does one before the search, and one in the window's corner", (await asked()) === "drag, drag");
  await page.mouse.click(600, 400, { button: "right" });
  await page.mouse.click(20, 300);
  is("and none on the page under it", (await asked()) === "");
  await page.click("#go-explore");
  is("a press on a tab opens it", (await page.locator("#go-explore.is-on").count()) === 1 && (await asked()) === "");
  await page.click("#back");
  is("a press on the back key goes back", await until(() => byId("go-library").classList.contains("is-on")) && (await asked()) === "");
  await page.click("#search");
  await page.keyboard.type("paper");
  is("a press on the search is for typing", await page.evaluate(() => document.activeElement === byId("search") && byId("search").value === "paper") && (await asked()) === "");
  await page.mouse.click(...between);
  is("a press beside it leaves the field", await page.evaluate(() => document.activeElement !== byId("search")) && (await asked()) === "drag");
  await page.evaluate(() => { byId("search").value = ""; });
  await page.click("#shows");
  await page.mouse.click(...between);
  is("a menu that is open closes", await until(() => byId("shows-menu").hidden));
  await page.waitForTimeout(600);
  await asked();
  await page.mouse.dblclick(...between);
  is("a double click does what the Mac is set to, once", (await asked()) === "drag, twice");
  await page.waitForTimeout(600);
  await page.mouse.click(...between);
  await page.mouse.move(...between);
  await page.mouse.down({ clickCount: 2 });
  await page.mouse.move(between[0] + 9, between[1]);
  await page.mouse.up({ clickCount: 2 });
  is("and nothing when the mouse was moved meanwhile", (await asked()) === "drag");

  // They go out of sight with the row.
  await page.click("#open-now");
  await page.mouse.move(600, 500);
  is("on Now playing they go with the row", await until(() => byId("page").classList.contains("is-top-away") && buttonsAway) && (await asked()) === "row away");
  await lights();
  await shot(page, "row-now-rest");
  await page.mouse.move(600, 8);
  is("and come back with it", await until(() => !byId("page").classList.contains("is-top-away") && !buttonsAway) && (await asked()) === "row here");
  await page.waitForTimeout(500);
  await lights();
  await shot(page, "row-now");
  await page.click("#open-now");

  // The map, alone and not.
  await page.click("#go-orbits");
  await page.waitForFunction(() => { const map = document.querySelector("atlas-orbits"); return map && map.frame && !map.frame.active && !document.documentElement.classList.contains("map-opens"); }, null, { timeout: 25000 }).catch(() => {});
  await page.mouse.move(640, 400);
  await asked();
  await lights();
  await shot(page, "row-map");
  await page.evaluate(() => mapOnly(true));
  is("on the map alone they are gone too", await until(() => buttonsAway) && (await asked()) === "row away");
  await page.mouse.move(640, 10);
  is("until the top of the window is pointed at", await until(() => !buttonsAway) && (await asked()) === "row here");
  const seen = () => page.evaluate(() => { let heard = 0; const map = document.querySelector("atlas-orbits"); map.addEventListener("pointerdown", () => (window.MAP_HEARD = (window.MAP_HEARD || 0) + 1), true); return heard; });
  await seen();
  await page.mouse.click(640, 10);
  is("a press there moves the window and not the map", (await asked()) === "drag" && !(await page.evaluate(() => window.MAP_HEARD)));
  await page.mouse.click(640, 60);
  is("and one below it is the map's", (await asked()) === "" && (await page.evaluate(() => window.MAP_HEARD)) === 1);
  await page.evaluate(() => mapOnly(false));

  // The Mac's own full screen hides them.
  await page.click("#go-library");
  await page.waitForTimeout(400);
  await asked();
  await page.evaluate(() => window.FAKE_EMIT("window-row", false));
  is("in full screen the row begins at the edge again, and moves nothing", await until(() => Math.abs(byId("back").getBoundingClientRect().left - byId("top").getBoundingClientRect().left) < 1) && await (async () => { await page.mouse.click(400, 40); return (await asked()) === ""; })());
  await lights();
  await shot(page, "row-full");
  await page.evaluate(() => window.FAKE_EMIT("window-row", true));
  is("and back from it the room is there", await until(() => byId("back").getBoundingClientRect().left - byId("top").getBoundingClientRect().left === 80));
  await page.close();

  // On Windows the page draws the keys.
  page = await open({ width: 1280, height: 828 }, "", false, { releases: 1, before: () => {
    window.FAKE_PC = { large: false, whole: false, front: true };
    // The release is opened further down, and not by itself before the first press.
    localStorage.setItem("news-seen", "1");
  } });
  await page.click("#go-library");
  await page.waitForTimeout(400);
  const keys = () => page.evaluate(() => ["shrink", "enlarge", "close"].map((name) => byId(`window-${name}`).getAttribute("aria-label")).join());
  const stands = (large, whole, front) => page.evaluate((now) => window.FAKE_EMIT("window-keys", now), { large, whole, front });
  // Where the Rust side was told that the key that enlarges is, or "none".
  const snaps = () => page.evaluate(() => { const last = window.FAKE_ASKED.filter(([name]) => name === "window_snaps").pop(); return last && last[1].at ? last[1].at.map(Math.round).join() : "none"; });
  const placed = () => page.evaluate(() => { const { left, top, width, height } = byId("window-enlarge").getBoundingClientRect(); return [left, top, width, height].map((one) => Math.round(one * devicePixelRatio)).join(); });
  is("on Windows there are three keys at the right, and no room at the left", (await keys()) === "Minimize,Maximize,Close" && await page.evaluate(() => byId("back").getBoundingClientRect().left === byId("top").getBoundingClientRect().left && !document.documentElement.classList.contains("has-buttons")));
  const crowded = [];
  // (the new look has Forward beside Back, and a little less room round its tabs in the smallest window)
  const room = await page.evaluate(() => refreshOn) ? 8 : 12;
  for (const [width, height] of [[2560, 1440], [1920, 1080], [1280, 828], [1080, 700], [900, 600]]) {
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(350);
    const [back, nav, search, settings, shrink, close] = [await spot("#back"), await spot(".top nav"), await spot("#search"), await spot("#go-settings"), await spot("#window-shrink"), await spot("#window-close")];
    const sign = await spot("#window-close svg path"), row = await spot("#top");
    const fits = nav.left - back.right >= 12 && search.left - nav.right >= room && shrink.left - settings.right >= 12 && close.right === width && close.top === 0 && Math.abs(close.height - row.height) <= 1 &&
      Math.abs(sign.top + sign.height / 2 - settings.top - settings.height / 2) <= 1.5 && (await snaps()) === (await placed());
    if (!fits) crowded.push(`${width}: ${JSON.stringify({ back: back.right, nav: [nav.left, nav.right], search: search.left, settings: settings.right, shrink: shrink.left, close, sign, snaps: await snaps(), placed: await placed() })}`);
    await shot(page, `row-pc-${width}`);
  }
  is(`they stand in the middle of the row and reach the corner, in every window, and Windows knows where the one that enlarges is${crowded.length ? `: ${crowded.join("; ")}` : ""}`, !crowded.length);
  // Whatever the tabs show, and however wide the window is.
  const near = [];
  for (const shows of ["icons", "names", "both"]) {
    await page.evaluate((now) => { byId("go-library").parentElement.className = `shows-${now}`; }, shows);
    for (const width of [900, 990, 1080, 1081, 1180, 1280, 1400, 1500, 1560, 1620, 1700, 1750, 1800, 1920, 2100, 2101, 2560]) {
      await page.setViewportSize({ width, height: 828 });
      const gaps = await page.evaluate(() => {
        const at = (one) => document.querySelector(one).getBoundingClientRect(), tabs = [...document.querySelectorAll(".top nav button")].map((one) => one.getBoundingClientRect());
        return [Math.min(...tabs.map((tab) => tab.left)) - at("#back").right, at("#search").left - Math.max(...tabs.map((tab) => tab.right)), at("#window-shrink").left - at("#go-settings").right].map(Math.round);
      });
      if (Math.min(...gaps) < 10) near.push(`${shows} at ${width}: ${gaps}`);
    }
  }
  is(`nothing in the row comes too near to anything else${near.length ? `: ${near.join("; ")}` : ""}`, !near.length);
  await page.setViewportSize({ width: 1280, height: 828 });
  await page.waitForTimeout(350);
  const pressed = () => page.evaluate(() => { const all = window.FAKE_ASKED.filter(([name]) => name === "window_key").map(([, what]) => what.name).slice(window.KEYS_SEEN || 0); window.KEYS_SEEN = (window.KEYS_SEEN || 0) + all.length; return all.join(); });
  await page.click("#window-shrink");
  await page.click("#window-enlarge");
  await page.mouse.click(1279, 0);
  is("a press on each does what it says, also in the window's corner", (await pressed()) === "shrink,enlarge,close");
  is("and leaves the keyboard where it was", await page.evaluate(() => !byId("window-keys").contains(document.activeElement)));
  await asked();
  await page.mouse.click(300, 40);
  is("the row moves the window here too", (await asked()) === "drag");
  await page.waitForTimeout(600);
  await page.mouse.dblclick(300, 40);
  is("and a double click counts as soon as it is pressed: Windows has the mouse after that", (await asked()) === "drag, twice");
  await stands(true, false, false);
  is("a large window can be given back its size, and one behind others has paler keys", (await keys()) === "Minimize,Restore,Close" && await page.evaluate(() => byId("window-keys").classList.contains("is-behind")));
  await page.evaluate(() => window.FAKE_EMIT("window-pointed", true));
  is("the key that enlarges is lit when Windows says that the pointer is on it", await page.evaluate(() => getComputedStyle(document.querySelector("#window-enlarge svg")).backgroundColor !== "rgba(0, 0, 0, 0)"));
  await shot(page, "row-pc-large");
  await page.evaluate(() => window.FAKE_EMIT("window-pointed", false));
  await page.keyboard.press("F11");
  is("F11 asks for the whole screen", (await pressed()) === "whole");
  await page.evaluate(() => openNews(NEWS.slice(0, 1)));
  await until(() => newsIsOpen());
  await page.keyboard.press("F11");
  is("also while What's new is open", (await pressed()) === "whole");
  await page.keyboard.press("Escape");
  await until(() => !newsIsOpen());
  await stands(false, true, true);
  await asked();
  await page.mouse.click(300, 40);
  is("there the row moves nothing, and the key leads back", (await asked()) === "" && (await keys()) === "Minimize,Restore,Close");
  await stands(false, false, true);
  await page.click("#open-now");
  await page.mouse.move(600, 500);
  is("on Now playing they go with the row, and Windows lets go of the key", await until(() => byId("window-keys").classList.contains("is-away")) && (await snaps()) === "none" && (await asked()) === "snaps");
  await page.mouse.move(600, 8);
  is("and come back with it", await until(() => !byId("window-keys").classList.contains("is-away")) && (await snaps()) === (await placed()));
  await page.waitForTimeout(500);
  await shot(page, "row-pc-now");
  // On the key that enlarges the pointer is Windows', and the page only hears of it.
  const onKey = (on) => page.evaluate((now) => {
    if (now) document.documentElement.dispatchEvent(new PointerEvent("pointerleave"));
    window.FAKE_EMIT("window-pointed", now);
  }, on);
  await onKey(true);
  await page.waitForTimeout(1700);
  is("they stay while the pointer rests on the key that enlarges", await page.evaluate(() => !byId("window-keys").classList.contains("is-away")) && (await snaps()) === (await placed()));
  await onKey(false);
  is("and go when it leaves the window from there", await until(() => byId("window-keys").classList.contains("is-away")));
  await page.evaluate(() => closeNow());
  await page.click("#go-orbits");
  await page.evaluate(() => mapOnly(true));
  await page.mouse.move(600, 8);
  await until(() => !byId("window-keys").classList.contains("is-away"));
  await onKey(true);
  await page.waitForTimeout(400);
  is("on the map alone too", await page.evaluate(() => !byId("window-keys").classList.contains("is-away")) && (await snaps()) === (await placed()));
  await onKey(false);
  is("where they go at once", await until(() => byId("window-keys").classList.contains("is-away")) && (await snaps()) === "none");
  await page.evaluate(() => mapOnly(false));
  await page.mouse.move(600, 500);
  // A box that asks for something.
  await page.click("#go-library");
  await pressed();
  await page.evaluate(() => { askWith([el("p", "", "A question")]).then((answer) => (window.ASK_SAID = [answer])); });
  const at = await spot("#window-shrink");
  await asked();
  await page.mouse.click(at.left + 10, 20);
  is("over a box that asks something they work as on any window, and the box stays", (await pressed()) === "shrink" && (await asked()) === "key" && await page.evaluate(() => byId("ask").open && !window.ASK_SAID));
  await page.mouse.move(640, 414);
  await page.mouse.down();
  await page.mouse.move(at.left + 10, 20);
  await page.mouse.up();
  is("a hand that lets go there after it pressed in the box presses nothing", (await pressed()) === "" && await page.evaluate(() => byId("ask").open));
  await page.mouse.click(300, 600);
  is("and a press beside it still puts it away", await until(() => !byId("ask").open && window.ASK_SAID?.[0] === null));
  await page.close();

  page = await open({ width: 1280, height: 828 }, "", false, { before: () => {
    window.FAKE_PC = { large: false, whole: false, front: true };
    Object.defineProperty(navigator, "userAgent", { value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/143.0.0.0" });
  } });
  await page.click("#go-settings");
  is("exclusive mode has a switch on Windows, and it is on", await until(() => document.querySelector("#set-sound-alone input")?.checked && soundTold.devices.length));
  await page.click("#set-sound-alone input");
  is("it can be switched off", await until(() => window.FAKE_ALONE === false && !document.querySelector("#set-sound-alone input").checked));
  is("Windows is told that the page is dark, for its scroll bars and lists", await page.evaluate(() => getComputedStyle(document.documentElement).colorScheme === "dark"));
  await page.locator("#set-sound-alone").scrollIntoViewIfNeeded();
  await shot(page, "row-pc-settings");
  // A video while a song plays: Windows gives it its sound only once the song has let go of the device.
  await page.evaluate(() => { window.FAKE_VIDEOS = [1]; });
  if (!(await page.evaluate(() => isGoing()))) await page.evaluate(() => pressPlay());
  await until(() => isGoing());
  const early = await page.evaluate(() => { openWatch(current()); return new Promise((done) => setTimeout(() => done([watchIsOpen(), watchFilm.hasAttribute("src")]), 250)); });
  is("a video waits until the song has let go of the sound", early.join() === "true,false" && await until(() => watchFilm.hasAttribute("src")));
  await page.evaluate(() => wholeWatch());
  await until(() => watch.whole && !watch.turning);
  await page.evaluate(() => { window.ROOM_WHOLE = []; window.FAKE_EMIT("window-keys", { large: false, whole: true, front: true }); });
  const kept = await page.evaluate(() => watch.whole);
  await page.evaluate(() => window.FAKE_EMIT("window-keys", { large: false, whole: false, front: true }));
  is("Restore over a video that has the whole screen is known to the video", kept && await until(() => !watch.whole && !watch.turning && byId("watch-whole").dataset.sign === "whole" && window.ROOM_WHOLE.join() === "false"));
  await page.close();

  page = await open({ width: 1280, height: 828 }, "#signed-out", false, { before: () => {
    window.FAKE_PC = { large: false, whole: false, front: true };
    Object.defineProperty(navigator, "userAgent", { value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/143.0.0.0" });
  } });
  is("the sign-in begins under Windows' keys too", await page.evaluate(() => { const first = [...document.querySelectorAll(".hello > *")].find((one) => one.checkVisibility()); return first.getBoundingClientRect().top >= 75 && !byId("window-keys").hidden; }));
  is("and names the place where Windows keeps the password", await page.evaluate(() => byId("kept-in").textContent === "Windows' Credential Manager" && theSettings().some(({ name }) => name === "Tabs and taskbar")));
  await shot(page, "row-pc-sign-in");
  await page.close();

  page = await open({ width: 1280, height: 828 }, "#signed-out");
  await lights();
  is("the sign-in begins under the buttons", await page.evaluate(() => { const first = [...document.querySelectorAll(".hello > *")].find((one) => one.checkVisibility()); return first.getBoundingClientRect().top >= 75; }));
  await asked();
  await page.mouse.click(640, 10);
  is("and can be moved by the strip at the top", (await asked()) === "drag");
  is("the Mac draws its scroll bars as it did", await page.evaluate(() => getComputedStyle(document.documentElement).colorScheme === "normal"));
  await shot(page, "row-sign-in");
  await page.close();
};
