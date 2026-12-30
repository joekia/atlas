// Sliding across a group of keys, in the new look (app/ui/slide.js). Called at the end of steps.js. The pictures "slide-*" are for
// looking at: the glass bends what is under its rim in Chromium only, as on Windows.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("slide")) return;
  const page = await open({ width: 1280, height: 800 }, "");
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 6000 }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const middle = async (of) => {
    const { x, y, width, height } = await page.locator(of).boundingBox();
    return [x + width / 2, y + height / 2];
  };
  const down = async (of) => {
    await page.mouse.move(...(await middle(of)));
    await page.mouse.down();
  };
  const over = async (of, steps = 12) => page.mouse.move(...(await middle(of)), { steps });
  // The one key that has the light. The glass needs a moment to be there.
  const lit = (name) => until((name) => [...document.querySelectorAll(".is-slid button")].filter((key) => Number(key.style.getPropertyValue("--near")) > 0.85).map((key) => key.id || key.textContent || key.getAttribute("aria-label")).join() === name, name);
  const glass = () => see(() => Boolean(byId("slide-glass")) && getComputedStyle(byId("slide-glass")).visibility === "visible");
  const gone = () => until(() => !document.querySelector(".is-slid") && !document.documentElement.classList.contains("is-sliding") && getComputedStyle(byId("slide-glass")).visibility === "hidden" && ![...document.querySelectorAll("button")].some((key) => key.style.getPropertyValue("--near")));
  const kind = () => see(() => here.kind);

  // In the look that is out everything is as it was.
  await see(() => localStorage.setItem("design-refresh", "off"));
  await page.reload();
  await until(() => typeof byId === "function" && document.readyState === "complete" && !byId("top").hidden);
  await page.click("#go-library");
  await until(() => here.kind !== "orbits");
  const was = await kind();
  await down("#go-library");
  await over("#go-inbox");
  is("without the new look nothing slides", !(await see(() => Boolean(byId("slide-glass") || document.querySelector(".is-slid")))));
  await page.mouse.up();
  await wait(100);
  is("and nothing is pressed", (await kind()) === was);

  await see(() => localStorage.setItem("design-refresh", "on"));
  await page.reload();
  await until(() => typeof byId === "function" && document.readyState === "complete" && !byId("top").hidden && refreshOn);
  await page.click("#go-library");
  await until(() => here.kind !== "orbits");
  await wait(500);

  // The tabs at the top.
  await see(() => { window.CLICKS = []; document.addEventListener("click", (event) => window.CLICKS.push(event.target.closest("button")?.id)); });
  await down("#go-library");
  await page.mouse.move((await middle("#go-library"))[0] + 3, (await middle("#go-library"))[1]);
  is("a press that hardly moves is no slide yet", !(await see(() => document.querySelector(".is-slid"))));
  await over("#go-playlists");
  await wait(300);
  is("the glass goes with the pointer, and the tab under it is lit", (await glass()) && (await lit("go-playlists")));
  is("nothing is pressed on the way", (await kind()) === "library" && (await see(() => window.CLICKS.length)) === 0);
  await shot(page, "slide-tabs");
  const [x1, y1] = await middle("#go-playlists"), [x2] = await middle("#go-favorites");
  await page.mouse.move((x1 + x2) / 2, y1, { steps: 4 });
  await wait(300);
  is("between two it stands between them, and each has some of the light", await see(() => ["go-playlists", "go-favorites"].every((id) => Number(byId(id).style.getPropertyValue("--near")) > 0.3)));
  await shot(page, "slide-tabs-between");
  await over("#go-inbox");
  await page.mouse.up();
  is("letting go opens the tab under it, and only that one", await until(() => here.kind === "inbox") && (await see(() => window.CLICKS.join())) === "go-inbox");
  is("then the glass is gone and the tab has its own mark", await gone() && await see(() => byId("go-inbox").classList.contains("is-on") && getComputedStyle(document.querySelector(".top nav"), "::after").opacity !== "0"));

  await down("#go-inbox");
  await over("#go-library");
  await page.mouse.move((await middle("#go-library"))[0], 300, { steps: 6 });
  await wait(200);
  is("beside the group no key is lit and the glass goes", (await lit("")) && !(await glass()));
  await page.mouse.up();
  await wait(200);
  is("letting go there presses nothing", (await kind()) === "inbox" && await gone());
  await down("#go-inbox");
  await over("#go-library");
  await page.keyboard.press("Escape");
  is("Escape ends it", await gone());
  await over("#go-inbox");
  await page.mouse.up();
  await wait(200);
  is("and letting go after that presses nothing", (await kind()) === "inbox" && (await see(() => window.CLICKS.join())) === "go-inbox");

  // Held still it is a click like any other.
  await down("#go-library");
  await wait(400);
  is("a key that is held shows the glass", (await glass()) && (await lit("go-library")));
  await page.mouse.up();
  is("and letting go presses it once", await until(() => here.kind === "library") && (await see(() => window.CLICKS.join())) === "go-inbox,go-library" && await gone());
  await page.click("#go-inbox");
  is("a plain click is what it was", await until(() => here.kind === "inbox") && (await see(() => window.CLICKS.length)) === 3);

  // The Inbox' own tabs.
  await until(() => document.querySelectorAll(".box-head .wish-tabs .past-view").length > 3);
  const tab = (n) => `.box-head .wish-tabs .past-view:nth-child(${n})`;
  const named = await page.locator(tab(3)).textContent();
  await down(tab(1));
  await over(tab(3));
  await wait(250);
  is("the tabs of the Inbox do the same", (await glass()) && (await lit(named)));
  await shot(page, "slide-inbox");
  await page.mouse.up();
  is("and the one let go on opens", await until((n) => document.querySelector(n)?.classList.contains("is-on"), tab(3)) && await gone());

  // The keys of the player. The queue is open: ending there must not shut it.
  await until(() => byId("toggle-queue").checkVisibility() && !byId("toggle-words").disabled);
  if (await see(() => byId("toggle-queue").getAttribute("aria-expanded") !== "true")) await page.click("#toggle-queue");
  await wait(400);
  await down("#toggle-queue");
  await over("#toggle-words");
  await wait(250);
  is("so do the keys of the player", (await glass()) && (await lit("toggle-words")));
  await shot(page, "slide-bar");
  await over("#toggle-queue");
  await page.mouse.up();
  await wait(300);
  is("the one that is on stays on", await see(() => byId("toggle-queue").getAttribute("aria-expanded") === "true" && byId("toggle-words").getAttribute("aria-pressed") !== "true") && await gone());
  await down("#toggle-queue");
  await over("#toggle-words");
  await page.mouse.up();
  is("another one opens", await until(() => byId("toggle-words").getAttribute("aria-pressed") === "true") && await gone());
  await page.click("#toggle-queue");
  await see(() => (byId("toggle-yours").disabled = true));
  await down("#toggle-queue");
  await over("#toggle-yours");
  await wait(100);
  is("a key that can do nothing now is not lit", (await lit("")) && !(await glass()));
  await page.mouse.up();
  await see(() => (byId("toggle-yours").disabled = false));
  is("and nothing comes of it", await gone() && await see(() => byId("toggle-queue").getAttribute("aria-expanded") === "true"));
  const [px, py] = await middle("#toggle-pop");
  await page.mouse.move(px, py);
  await page.mouse.down();
  await page.mouse.move(px - 60, py, { steps: 6 });
  is("the key of the mini player is none of them", !(await see(() => document.querySelector(".is-slid"))));
  await page.mouse.up();

  // The tools of Playlists, of which none stays on.
  await page.click("#go-playlists");
  const tools = "#view > .release-actions:has([data-sign=listAdd])";
  await until((tools) => document.querySelectorAll(`${tools} .ma-icon`).length > 3, tools);
  await wait(400);
  const count = await page.locator(`${tools} .ma-icon`).count(), tool = (n) => `${tools} .ma-icon:nth-child(${n})`;
  await see((tool) => document.addEventListener("click", (event) => {
    if (!event.target.closest(tool)) return;
    event.stopImmediatePropagation();
    window.TOOL = true;
  }, true), tool(count));
  await down(tool(1));
  await over(tool(count));
  await wait(250);
  is("and the tools of Playlists", (await glass()) && (await see(() => [...document.querySelectorAll(".is-slid button")].map((key) => Math.round(Number(key.style.getPropertyValue("--near")))).join())) === [...Array(count - 1).fill(0), 1].join());
  await shot(page, "slide-tools");
  await page.mouse.up();
  is("the one let go on is pressed", await until(() => window.TOOL) && await gone());

  // The Settings, by touch: a finger that goes down the page scrolls it, and one that goes across slides.
  await page.click("#go-settings");
  await until(() => byId("settings-tabs").checkVisibility());
  await wait(400);
  await shot(page, "slide-settings");
  const touch = (kind, [x, y]) => see(([kind, x, y]) => (document.elementFromPoint(x, y) || document).dispatchEvent(new PointerEvent(kind, { bubbles: true, cancelable: true, isPrimary: true, pointerId: 7, pointerType: "touch", clientX: x, clientY: y, buttons: kind === "pointerup" ? 0 : 1 })), [kind, x, y]);
  const first = await middle("#settings-tabs .past-view:nth-child(1)"), third = await middle("#settings-tabs .past-view:nth-child(3)");
  await touch("pointerdown", first);
  await touch("pointermove", [first[0] + 2, first[1] + 30]);
  is("a finger that goes down the page does not slide", !(await see(() => document.querySelector(".is-slid"))));
  await touch("pointercancel", first);
  await touch("pointerdown", first);
  await touch("pointermove", [first[0] + 12, first[1]]);
  await touch("pointermove", third);
  await touch("pointerup", third);
  is("one that goes across does", await until(() => document.querySelector("#settings-tabs .past-view:nth-child(3)").classList.contains("is-on")) && await gone());
  await page.locator("#settings-tabs .past-view:nth-child(1)").click();

  // With less movement it steps from key to key.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await wait(200);
  await down("#settings-tabs .past-view:nth-child(1)");
  const second = await middle("#settings-tabs .past-view:nth-child(2)");
  await page.mouse.move(second[0] - 20, second[1], { steps: 8 });
  await wait(120);
  const stands = await see(() => {
    const { left, right } = byId("slide-glass").getBoundingClientRect();
    return [(left + right) / 2, getComputedStyle(document.querySelector("#settings-tabs .past-view:nth-child(2)")).scale];
  });
  is("with less movement it stands on the key, and none grows", Math.abs(stands[0] - second[0]) < 1.5 && ["1", "none"].includes(stands[1]), stands);
  await page.mouse.up();
  is("and it still opens it", await until(() => document.querySelector("#settings-tabs .past-view:nth-child(2)").classList.contains("is-on")) && await gone());
  await page.context().close();
};
