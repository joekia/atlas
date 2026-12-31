// When the map's opening plays (Settings, Orbits). How it plays is in the part "map" of steps.js, which calls this at its end.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("opening")) return;
  const page = await open({ width: 1280, height: 800 }, "#map-opening");
  const see = (what, given) => page.evaluate(what, given);
  const map = () => page.locator("atlas-orbits canvas:not(.under)").waitFor({ timeout: 15000 });
  const plays = () => page.waitForFunction(() => { const m = document.querySelector("atlas-orbits"); return m && m.opens && m.frame.intro < 1; }, null, { timeout: 15000 }).then(() => true, () => false);
  // Nothing of it, and the header and the bar are there.
  const none = async () => {
    await page.waitForTimeout(500);
    return see(() => {
      const m = document.querySelector("atlas-orbits");
      return !m.opens && m.frame.intro === 1 && !document.body.classList.contains("map-opens") && sessionStorage.getItem("map-opened") === "1" &&
        [byId("top"), byId("bar")].every((one) => getComputedStyle(one).opacity === "1");
    });
  };
  const asks = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "first_run").length);
  const starts = async (before, when) => {
    await see(([before, when]) => {
      sessionStorage.removeItem("map-opened");
      localStorage.setItem("ran-before", before ? "1" : "");
      if (when) setMapOpening(when);
    }, [before, when]);
    await page.reload();
    await map();
  };
  await page.addInitScript(() => { window.FAKE_RAN_BEFORE = localStorage.getItem("ran-before") === "1"; });

  is("the first time ATLAS runs since the computer was started, the opening plays", await plays() && (await asks()) === 1);
  await starts(true);
  is("the next time it does not", await none() && (await asks()) === 1);
  await starts(true, "every");
  is("with Every time it does", await plays());
  await starts(false, "never");
  is("with Never it does not, and nobody is asked", await none() && (await asks()) === 0);

  await page.click("#go-settings");
  await page.locator("#set-map-opening").scrollIntoViewIfNeeded();
  await page.waitForTimeout(400);
  const lit = () => page.locator('#set-map-opening [aria-pressed="true"]').allInnerTexts().then((all) => all.join());
  is("the Settings have it, under Orbits", (await page.locator("#set-map-opening .set-among button").allInnerTexts()).join() === "Every time,After a restart,Never" && (await lit()) === "Never");
  await shot(page, "settings-opening");
  await page.locator("#set-map-opening").getByText("After a restart").click();
  is("a press on one of them keeps it", (await lit()) === "After a restart" && await see(() => mapOpening.when === "first" && keptChoice("map-opening") === "first"));
  await page.close();
};
