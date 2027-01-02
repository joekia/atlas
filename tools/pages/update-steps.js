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
  is("the note comes once it is ready, and names it", await comes() && /^Update\s+An update is available\s+0\.6\.0 · Update 76$/i.test(await page.locator("#bar-update .note-words").innerText()));
  await wait(400);
  await shot(page, "update-note");
  is("it stands at the bottom left, over the bar", await see(() => {
    const [note, bar] = [byId("bar-update").getBoundingClientRect(), byId("bar").getBoundingClientRect()];
    return note.left === bar.left && note.bottom <= bar.top && note.top > innerHeight / 2 && note.right < innerWidth / 2 + 60;
  }));
  await wait(9000);
  is("it stays, longer than any other note", await noted());
  const at = (one) => page.locator(one).boundingBox();
  const was = await at("#bar-update");
  await see(() => said("bar-said", "Something of the bar's own", false));
  await wait(900);
  const [note, words] = [await at("#bar-update"), await at("#bar-said")], stacked = note.y + note.height + 8 === words.y && words.y + words.height === was.y + was.height;
  is(`the bar's own words stand under it${stacked ? "" : `: ${JSON.stringify([was, note, words])}`}`, stacked);
  await see(() => said("bar-said", "", false));
  await wait(900);
  is("and it comes down again after them", (await at("#bar-update")).y === was.y);

  // The panel.
  await page.locator("#bar-update .note-title").click();
  is("a press on its words opens the panel", await until(() => byId("ask").open) && await isOpen());
  is("with the new version and this one", (await facts()) === "New version | 0.6.0 · Update 76 | Current version | 0.5.0 · Update 75");
  is("the logo is there, and Return is Update", await until(() => document.querySelector(".update-icon").naturalWidth > 0) && await see(() => document.querySelector(".update-icon").getAttribute("src") === "logo.png" && document.activeElement.textContent === "Update"));
  is("it is in the middle of the window", await see(() => { const box = byId("ask").getBoundingClientRect(); return Math.abs(box.left + box.width / 2 - innerWidth / 2) < 2 && Math.abs(box.top + box.height / 2 - innerHeight / 2) < 2; }));
  await wait(300);
  await shot(page, "update-panel");
  // What the ground shows, as one number: how much light there is, and a sum that changes with where it is.
  const ground = () => see(() => {
    const canvas = document.querySelector(".update-ground"), { data } = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
    let [light, sum] = [0, 0];
    for (let at = 3; at < data.length; at += 4) if (data[at]) [light, sum] = [light + 1, (sum * 31 + data[at] * (at % 9973)) % 1000003];
    return { light: light / (data.length / 4), sum };
  });
  // The new look has nothing behind the art (art-steps.js).
  const strokes = await see(() => !refreshOn);
  is("the strokes are in today's look only", strokes === await see(() => Boolean(document.querySelector(".update-ground"))));
  if (strokes) {
    const [one, two] = [await ground(), (await wait(400), await ground())];
    is("the strokes behind it are there, and move", one.light > 0.02 && one.light < 0.5 && one.sum !== two.sum, JSON.stringify([one, two]));
    is("they take the whole panel, under the words, and no press", await see(() => {
      const [canvas, box, name] = [document.querySelector(".update-ground").getBoundingClientRect(), byId("ask").getBoundingClientRect(), document.querySelector(".ask-update h2").getBoundingClientRect()];
      return Math.abs(canvas.width - box.width) <= 2 && Math.abs(canvas.height - box.height) <= 2 && document.elementFromPoint(name.left + name.width / 2, name.top + name.height / 2).tagName === "H2";
    }));
    const took = await see(async () => {
      let frames = 0;
      const real = CanvasRenderingContext2D.prototype.clearRect;
      CanvasRenderingContext2D.prototype.clearRect = function (...where) { if (this.canvas.className === "update-ground") frames += 1; return real.apply(this, where); };
      await new Promise((done) => setTimeout(done, 1000));
      window.GROUND_FRAMES = () => frames;
      return frames;
    });
    is("at thirty a second at most", took > 3 && took <= 33, String(took));
  }
  await tell({ state: "fetching" });
  is("while a newer one takes its place, Update waits", await see(() => document.querySelector(".ask-update button").disabled));
  await ready(77);
  is("then the panel is about that one", (await facts()).startsWith("New version | 0.6.0 · Update 77") && await see(() => !document.querySelector(".ask-update button").disabled));
  await page.keyboard.press("Escape");
  is("Escape is Later: nothing closes, and the note stays", !(await isOpen()) && await noted() && (await asked()) === 0);
  await wait(100);
  if (strokes) {
    const after = await see(() => window.GROUND_FRAMES());
    await wait(500);
    is("nothing moves any more once it is closed", (await see(() => window.GROUND_FRAMES())) === after);
  }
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
  is("Canary says so and has its own logo. What is not known is left out", (await facts()) === "New version | 0.6.0 · Canary 13 | Current version | 0.5.0" && await see(() => document.querySelector(".ask-update h2").textContent === "ATLAS Canary" && document.querySelector(".update-icon").getAttribute("src") === "logo-canary.png"));
  await until(() => document.querySelector(".update-icon").naturalWidth > 0);
  await wait(300);
  await shot(page, "update-panel-canary");
  await page.keyboard.press("Enter");
  is("Update closes ATLAS and opens it again, once", await until(() => window.FAKE_ASKED.some(([name]) => name === "update_restart")) && (await asked()) === 1 && await see(() => document.querySelector(".ask-update button").disabled));
  await page.keyboard.press("Escape");

  // With less motion asked for the strokes stand still.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await ready(14, { canary: true });
  await comes();
  await page.click("#bar-update-open");
  if (strokes) {
    const [still, later] = [await ground(), (await wait(500), await ground())];
    is("with less motion asked for they stand still", still.light > 0.02 && still.sum === later.sum, JSON.stringify([still, later]));
  }
  await page.keyboard.press("Escape");
  await page.emulateMedia({ reducedMotion: null });

  // Every size of the window, and the map's keys under it.
  await page.click("#go-explore");
  for (const [width, height] of [[1280, 720], [900, 600], [1920, 1080]]) {
    await page.setViewportSize({ width, height });
    await wait(400);
    is(`at ${width} by ${height} the note and its keys are in the window`, await see(() => ["bar-update", "bar-update-open", "bar-update-shut"].every((id) => { const at = byId(id).getBoundingClientRect(); return at.left >= 0 && at.top >= 0 && at.right <= innerWidth && byId(id).contains(document.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2)); })));
  }
  await page.close();
};
