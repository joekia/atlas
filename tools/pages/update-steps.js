// A new version is ready (app/ui/update-note.js): the note at the bottom left, and the panel that puts it in. Called at the end
// of steps.js. That the new version takes the old one's place is tried in tools/wine/update.py.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("update-note")) return;
  const page = await open({ width: 1280, height: 720 }, "");
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 5000 }).then(() => true, () => false);
  const tell = (what) => see((what) => {
    const how = { version: "0.5.0", why: null, on_show: null, newest: null, canary: false, running: 75, ready: null, ...what };
    window.FAKE_KEEP("update", how);
    window.FAKE_EMIT("update", how);
  }, what);
  const ready = (number, more = {}) => tell({ state: "app", ready: { number, version: "0.6.0" }, ...more });
  const noted = () => page.locator("#bar-update").isVisible();
  const comes = () => until(() => byId("bar-update").checkVisibility({ visibilityProperty: true, opacityProperty: true }));
  const goes = () => until(() => !byId("bar-update").checkVisibility({ visibilityProperty: true }));
  const isOpen = () => see(() => byId("ask").open && Boolean(document.querySelector(".ask-update")));
  const facts = () => see(() => [...document.querySelectorAll(".update-facts > *")].map((one) => one.textContent).join(" | "));
  const asked = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "update_restart").length);
  const wait = (long) => page.waitForTimeout(long);

  for (const state of ["current", "building", "fetching"]) await tell({ state });
  await wait(500);
  is("nothing is said while a new version is only on its way", !(await noted()));
  await ready(76);
  is("the note comes once it is ready, and names it", await comes() && /^An update is available\s+0\.6\.0 · Update 76$/.test(await page.locator("#bar-update p").innerText()));
  await wait(400);
  await shot(page, "update-note");
  is("it stands at the bottom left, over the bar", await see(() => {
    const [note, bar] = [byId("bar-update").getBoundingClientRect(), byId("bar").getBoundingClientRect()];
    return note.left === bar.left && note.bottom <= bar.top && note.top > innerHeight / 2 && note.right < innerWidth / 2 + 60;
  }));
  await wait(9000);
  is("it stays, longer than any other note", await noted());
  await see(() => said("bar-said", "Something of the bar's own", false));
  is("the bar's own words go before it", await goes());
  await see(() => said("bar-said", "", false));
  is("and it is there again after them", await comes());
  await see(() => byId("bar-news").classList.add("is-on"));
  is("so does the note of a release", await goes());
  await see(() => byId("bar-news").classList.remove("is-on"));
  await comes();

  // The panel.
  await page.locator("#bar-update p").click();
  is("a press on its words opens the panel", await until(() => byId("ask").open) && await isOpen());
  is("with the new version and this one", (await facts()) === "New version | 0.6.0 · Update 76 | This version | 0.5.0 · Update 75");
  is("the logo is there, and Return is Update", await until(() => document.querySelector(".update-icon").naturalWidth > 0) && await see(() => document.querySelector(".update-icon").getAttribute("src") === "logo.png" && document.activeElement.textContent === "Update"));
  is("it is in the middle of the window", await see(() => { const box = byId("ask").getBoundingClientRect(); return Math.abs(box.left + box.width / 2 - innerWidth / 2) < 2 && Math.abs(box.top + box.height / 2 - innerHeight / 2) < 2; }));
  await wait(300);
  await shot(page, "update-panel");
  await tell({ state: "fetching" });
  is("while a newer one takes its place, Update waits", await see(() => document.querySelector(".ask-update button").disabled));
  await ready(77);
  is("then the panel is about that one", (await facts()).startsWith("New version | 0.6.0 · Update 77") && await see(() => !document.querySelector(".ask-update button").disabled));
  await page.keyboard.press("Escape");
  is("Escape is Later: nothing closes, and the note stays", !(await isOpen()) && await noted() && (await asked()) === 0);
  await page.click("#bar-update-open");
  await until(() => byId("ask").open);
  await page.mouse.click(200, 200);
  is("so is a press beside it", !(await isOpen()) && await noted() && (await asked()) === 0);
  await page.click("#bar-update-open");
  await page.click(".ask-update button:text-is('Later')");
  is("and Later", !(await isOpen()) && (await asked()) === 0);

  // Sent away.
  await page.click("#bar-update-shut");
  is("the cross sends the note away and opens nothing", await goes() && !(await isOpen()));
  await ready(77);
  await wait(400);
  is("the same version does not bring it back", !(await noted()));
  await page.reload();
  await until(() => typeof updates !== "undefined" && updates?.ready && !byId("top").hidden);
  await wait(600);
  is("not even when ATLAS is opened again", !(await noted()));
  await ready(78);
  is("a newer one does", await comes());

  // Canary, and a version that is not known.
  await ready(13, { canary: true, running: null });
  await see(() => localStorage.removeItem("atlas-update-shut"));
  await ready(13, { canary: true, running: null });
  await comes();
  await page.click("#bar-update-open");
  is("Canary says so and has its own logo. What is not known is left out", (await facts()) === "New version | 0.6.0 · Canary 13 | This version | 0.5.0" && await see(() => document.querySelector(".ask-update h2").textContent === "ATLAS Canary" && document.querySelector(".update-icon").getAttribute("src") === "logo-canary.png"));
  await until(() => document.querySelector(".update-icon").naturalWidth > 0);
  await wait(300);
  await shot(page, "update-panel-canary");
  await page.keyboard.press("Enter");
  is("Update closes ATLAS and opens it again, once", await until(() => window.FAKE_ASKED.some(([name]) => name === "update_restart")) && (await asked()) === 1 && await see(() => document.querySelector(".ask-update button").disabled));
  await page.keyboard.press("Escape");

  // Every size of the window, and the map's keys under it.
  await page.click("#go-explore");
  for (const [width, height] of [[1280, 720], [900, 600], [1920, 1080]]) {
    await page.setViewportSize({ width, height });
    await wait(400);
    is(`at ${width} by ${height} the note and its keys are in the window`, await see(() => ["bar-update", "bar-update-open", "bar-update-shut"].every((id) => { const at = byId(id).getBoundingClientRect(); return at.left >= 0 && at.top >= 0 && at.right <= innerWidth && byId(id).contains(document.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2)); })));
  }
  await page.close();
};
