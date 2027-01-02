// The map, beside what the part "map" of steps.js looks at: the names of its keys, music that comes in, and the map
// over the whole window. Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  const sky = (page) => page.locator("atlas-orbits"), there = (page) => sky(page).locator("canvas:not(.under)").waitFor({ timeout: 15000 });

  if (part("orbits-keys")) {
    const page = await open({ width: 1280, height: 800 });
    await there(page);
    // The iPhone and the iPad have them under the same names in one menu, and press them here by these names.
    const names = () => sky(page).evaluate((m) => [...m.querySelectorAll(".orbit-actions button, .orbit-tools button")].map((key) => key.dataset.does).join());
    is("the map's keys have the names they have on the iPhone", (await names()) === "Daily mix,Play this song,Play next,Add to queue,Rings,Genres,Years,Zoom out,Zoom in,Center,Only the map");
    is("a screen reader and the pointer are told them, with the song they are about", await sky(page).evaluate((m) => {
      const song = m.frame.model.songs[m.state.tag].name, key = (name) => m.querySelector(`[data-does="${name}"]`);
      return ["Play this song", "Play next", "Add to queue"].every((name) => [key(name).title, key(name).getAttribute("aria-label")].every((words) => words === `${name} · ${song}`)) &&
        key("Years").title === "Years · Y" && key("Center").title === "Center" && key("Only the map").title === "Only the map · H";
    }));
    // The narrowest map that has them in one row: a word more on a key must not push the two rows into each other.
    const apart = [];
    for (const width of [862, 981]) {
      await page.evaluate((width) => { document.querySelector("atlas-orbits").style.right = `${innerWidth - width}px`; }, width);
      await page.waitForTimeout(300);
      apart.push(await sky(page).evaluate((m) => m.querySelector(".orbit-tools").getBoundingClientRect().left - m.querySelector(".orbit-actions").getBoundingClientRect().right));
    }
    is(`and they stand clear of each other on the narrowest map that has them in one row: ${apart.map(Math.round).join(" and ")} apart`, apart.every((far) => far > 12));
    await page.close();
  }

  if (part("orbits-new")) {
    const page = await open({ width: 1280, height: 800 });
    await there(page);
    const see = (what, given) => page.evaluate(what, given), asks = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "orbit_library").length);
    const has = (many) => page.waitForFunction((many) => here.kind === "orbits" && shown && document.querySelector("atlas-orbits")?.frame.model.songs.length === many, many, { timeout: 15000 }).then(() => true, () => false);
    const press = (kind) => page.click(`#go-${kind}`);
    // So many songs more are in Navidrome, and the list behind the bell hears of an album that came in.
    const comes = (many) => see((many) => {
      window.FAKE_CAME = many;
      const notes = [{ ids: [`in/${many}`], kind: "arrived", label: "Inbox", title: "Bloom came in", more: "", covers: [], album: "al-1", sleeve: null, wants: null }];
      window.FAKE_NOTICES = () => ({ notes: notes.splice(0) });
      window.STOOD = notesOpen.at(-1);
      noticesSoon();
    }, many);
    const told = () => page.waitForFunction(() => notesOpen.length > 0 && notesOpen.at(-1) !== window.STOOD, null, { timeout: 8000 }).then(() => true, () => false);
    await has(4348);
    await see(() => { const m = document.querySelector("atlas-orbits"); m.frame.zoomBy(.5); m.paint(); window.ZOOM = m.state.zoom; });
    await comes(12);
    is("an album that came in is on the map that is on show, with the camera where it was", await has(4360) && await see(() => document.querySelector("atlas-orbits").state.zoom === window.ZOOM && !byId("library-said").textContent));

    await press("library");
    await page.waitForFunction(() => here.kind === "library" && shown, null, { timeout: 8000 });
    let before = await asks();
    await comes(24);
    is("what comes in while another tab is open asks for nothing yet", await told() && (await asks()) === before);
    await press("orbits");
    is("and is on the map when one comes back to it", await has(4372));

    await press("library");
    before = await asks();
    await press("orbits");
    await has(4372);
    is("with nothing new the map stands there still, and the library is not asked for again", (await asks()) === before);
    await see(() => { here.told -= 61 * 60000; window.FAKE_CAME = 36; });
    await press("library");
    await press("orbits");
    is("after an hour it is, and what nobody told of is there too", await has(4384));
    await page.close();
  }

  // The queue beside the map. In a window about as high as it is wide the map lies as in an upright one with the queue open, and as
  // in a wide one without it. On the way it must go from the one to the other evenly. (Joey, Jan 2, 2027: "When closing sidebar
  // under orbits, the view resets harshly." It grew by half, and was cut back in one picture.)
  if (part("orbits-beside")) {
    const page = await open({ width: 1862, height: 1944 });
    await there(page);
    const rests = () => page.waitForFunction(() => { const f = document.querySelector("atlas-orbits").frame; return !f.gliding && !f.turning; }, null, { timeout: 15000 });
    // The clock of the slide is turned by hand, so that a slow machine measures as many places as a fast one.
    const slides = () => sky(page).evaluate(async (m) => {
      const seen = [], note = () => { const { RS, RG, x, y } = m.frame.cam, { left, right } = m.getBoundingClientRect(); seen.push({ wide: right - left, RS, RG, x: x / m.frame.W, y: y / m.frame.H }); };
      note();
      byId("toggle-queue").click();
      const all = document.getAnimations().filter((one) => one.transitionProperty === "right" && [m, byId("side")].includes(one.effect.target));
      for (const one of all) one.pause();
      for (let step = 1; step <= 24; step += 1) {
        for (const one of all) one.currentTime = 360 * step / 24 - .01;
        m.measure();
        note();
      }
      for (const one of all) one.play();
      await new Promise((done) => setTimeout(done, 700));
      note();
      return seen;
    });
    const even = (seen, of) => {
      const all = seen.map((one) => one[of]), [from, to] = [all[0], all.at(-1)], room = Math.max(Math.abs(to - from), Math.abs(from) * .02);
      const steps = all.slice(1).map((one, nth) => Math.abs(one - all[nth]));
      return { from, to, step: Math.max(...steps) / room, out: Math.max(...all.map((one) => Math.max(one - Math.max(from, to), Math.min(from, to) - one))) / room };
    };
    const reads = (seen) => Object.fromEntries(["RS", "RG", "x", "y"].map((of) => [of, even(seen, of)]));
    const good = (all) => Object.values(all).every(({ step, out }) => step < .2 && out < .02);
    const says = (all) => Object.entries(all).map(([of, { from, to, step, out }]) => `${of} ${from.toFixed(2)} to ${to.toFixed(2)}, step ${step.toFixed(2)}, out ${out.toFixed(2)}`).join("; ");
    for (const [width, height] of [[1862, 1944], [1280, 800], [1000, 1100]]) {
      await page.setViewportSize({ width, height });
      await page.waitForTimeout(700);
      for (const way of ["comes", "goes"]) {
        await rests();
        const seen = reads(await slides());
        is(`${width} by ${height}: the map goes evenly to its new place while the queue ${way}`, good(seen));
        if (!good(seen)) console.log(`     ${says(seen)}`);
      }
    }
    // Pressed again half way, it turns round from where it is.
    await page.setViewportSize({ width: 1862, height: 1944 });
    await page.waitForTimeout(700);
    await rests();
    const turned = await sky(page).evaluate(async (m) => {
      const lies = () => [m.frame.cam.RS, m.frame.cam.x / m.frame.W], was = lies(), all = () => document.getAnimations().filter((one) => one.transitionProperty === "right" && [m, byId("side")].includes(one.effect.target));
      const at = (part) => { for (const one of all()) { one.pause(); one.currentTime = one.effect.getComputedTiming().endTime * part; } m.measure(); return lies(); };
      byId("toggle-queue").click();
      const half = at(.4);
      byId("toggle-queue").click();
      const back = at(.01);
      for (const one of all()) one.play();
      // Until it lies still: a busy machine draws the way back slowly.
      let now = lies(), still = 0;
      for (let n = 0; n < 100 && still < 5; n++) {
        await new Promise((done) => setTimeout(done, 100));
        const then = lies();
        still = all().length === 0 && then.join() === now.join() ? still + 1 : 0;
        now = then;
      }
      return { was, half, back, now };
    });
    const near = ([one, other], [RS, x], far) => Math.abs(one / RS - 1) < far && Math.abs(other - x) < far;
    is("pressed again half way, the map turns round from where it is", !near(turned.half, turned.was, .01) && near(turned.back, turned.half, .01) && near(turned.now, turned.was, .0001));
    if (near(turned.half, turned.was, .01) || !near(turned.back, turned.half, .01) || !near(turned.now, turned.was, .0001)) console.log(`     ${JSON.stringify(turned)}`);
    // A window that is pulled from upright to wide. The size of the page alone is changed here, as the browser does it in one go.
    const pulled = await sky(page).evaluate(async (m) => {
      const lies = () => m.frame.cam.x / m.frame.W, seen = [];
      m.style.right = `${innerWidth - 1500}px`;
      m.measure();
      while (m.frame.active && m.frame.turning) await new Promise(requestAnimationFrame);
      seen.push(lies());
      m.style.right = `${innerWidth - 1750}px`;
      m.measure();
      do { seen.push(lies()); await new Promise(requestAnimationFrame); } while (m.frame.turning && seen.length < 300);
      await new Promise((done) => setTimeout(done, 300));
      seen.push(lies());
      m.style.right = "";
      m.measure();
      return seen;
    });
    is("a window that is pulled from upright to wide has no cut either", pulled[0] === .5 && Math.abs(pulled[1] - .5) < .001 && Math.abs(pulled.at(-1) - .58) < .0001 && pulled.length > 3 && pulled.every((x, nth) => !nth || x >= pulled[nth - 1]));
    await page.close();
  }

  if (part("orbits-whole")) {
    const page = await open({ width: 1280, height: 800 });
    await there(page);
    const see = (what, given) => sky(page).evaluate(what, given), rests = () => page.waitForFunction(() => { const m = document.querySelector("atlas-orbits"); return m.frame.intro === 1 && !m.frame.active && !m.next; }, null, { timeout: 20000 }).catch(() => {});
    // The same pictures of both, for the two shapes: what is written, how many songs are drawn beside the frame's place, and how
    // large the map is (how far the songs lie from each other).
    const looks = (shape, picture) => see((m, shape) => { m.shapes[shape](); }, shape).then(() => page.waitForTimeout(1600)).then(rests).then(() => shot(page, picture)).then(() => see((m) => {
      const f = m.frame, pen = m.canvas.getContext("2d"), said = [], side = Math.round(Math.max(52, m.clientWidth * .036));
      pen.fillText = (words, x, y) => { if (x > 0 && y > 0) said.push(words); CanvasRenderingContext2D.prototype.fillText.call(pen, words, x, y); };
      m.paint();
      delete pen.fillText;
      const on = [...f.pa.keys()].filter((i) => f.pa[i] > 0), name = m.callout.getBoundingClientRect(), count = m.querySelector(".orbit-count"), keys = m.querySelector(".orbit-actions");
      const a = f.model.songs.findIndex((one) => one.key === "s-41"), b = f.model.songs.findIndex((one) => one.key === "s-903");
      return { scales: said.filter((words) => /^(\d{4}|\d{3}°)$/.test(words)).length, outside: on.filter((i) => f.hx[i] < side || f.hx[i] > m.clientWidth - side || f.hy[i] < byId("top").offsetHeight || f.hy[i] > m.querySelector(".orbit-tools").offsetTop).length,
        apart: Math.round(Math.hypot(f.hx[a] - f.hx[b], f.hy[a] - f.hy[b])), name: name.top >= byId("top").offsetHeight && name.bottom <= keys.offsetTop && name.left >= 0 && name.right <= m.clientWidth, line: count.offsetLeft - keys.offsetLeft };
    }));
    const framed = [await looks("r", "orbits-rings-frame"), await looks("g", "orbits-genres-frame")];
    is("as it comes the map has its frame, with the years and the bearings, and no song beside it", framed[0].scales > 8 && framed.every((one) => !one.outside && one.line === 20 && one.name));

    await page.click("#go-settings");
    const row = page.locator("#set-map-whole");
    await row.scrollIntoViewIfNeeded();
    is("the Settings have it, under Orbits, and it is off", /^Over the whole window\s+Without the frame and its scales\.$/.test((await row.innerText()).trim()) && await page.evaluate(() => !mapWhole && byId("set-map-whole").closest(".set-group").getAttribute("aria-label") === "Orbits"));
    await shot(page, "orbits-whole-settings");
    await row.locator("[role=switch]").click();
    is("a press switches it on and keeps it", await page.evaluate(() => mapWhole && keptChoice("map-whole") === "on"));
    await page.evaluate(() => closeSettings());
    await there(page);
    const whole = [await looks("r", "orbits-rings-whole"), await looks("g", "orbits-genres-whole")];
    is("then the songs go out to the window's edges, and nothing is written on a scale", whole.every((one) => !one.scales && one.outside > 100));
    is("the map is as large as before, in both shapes", whole.every((one, at) => Math.abs(one.apart - framed[at].apart) <= 2));
    is("the song's name keeps clear of the header and the keys, and the count is in line with them", whole.every((one) => one.name && one.line === 0));

    // Where the pointer is the year and the bearing are read, inside what the header and the keys leave free.
    await see((m) => { m.shapes.r(); });
    await page.waitForTimeout(1600);
    await rests();
    await page.mouse.move(820, 300);
    await page.mouse.move(840, 320, { steps: 4 });
    await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.look.seen === 1, null, { timeout: 8000 }).catch(() => {});
    const read = await see((m) => {
      const pen = m.canvas.getContext("2d"), said = [];
      pen.fillText = (words, x, y) => { if (x > 0 && y > 0) said.push([words, x, y]); CanvasRenderingContext2D.prototype.fillText.call(pen, words, x, y); };
      m.paint();
      delete pen.fillText;
      const year = said.find(([words]) => /^\d{4}$/.test(words)), deg = said.find(([words]) => /^\d{3}°$/.test(words));
      return [year, deg, byId("top").offsetHeight];
    });
    is(`the year and the bearing are read where they can be seen: ${JSON.stringify(read)}`, read[0] && read[1] && read[0][2] > read[2] + 8 && read[0][2] < read[2] + 40 && read[1][1] > 20);
    await shot(page, "orbits-whole-pointer");
    // Close up songs lie under the header too, which stays to be read.
    await see((m) => { m.frame.zoomBy(Math.log(3)); m.paint(true); });
    await page.mouse.move(640, 790);
    await page.waitForTimeout(1200);
    await rests();
    await shot(page, "orbits-whole-close");
    await see((m) => m.querySelector('[data-does="Center"]').click());
    await page.waitForTimeout(1200);
    await page.keyboard.press("h");
    await page.waitForTimeout(500);
    await rests();
    await shot(page, "orbits-whole-alone");
    await page.keyboard.press("Escape");
    await page.click("#toggle-queue");
    await page.waitForTimeout(700);
    await rests();
    await shot(page, "orbits-whole-queue");
    await page.click("#toggle-queue");
    await page.setViewportSize({ width: 900, height: 600 });
    await page.waitForTimeout(500);
    await rests();
    await shot(page, "orbits-whole-small");
    await page.setViewportSize({ width: 1280, height: 800 });

    await page.reload();
    await there(page);
    is("it is so again at the next start", await page.evaluate(() => mapWhole && byId("page").classList.contains("map-whole")) && await see((m) => m.frame.look.whole && m.frame.look.box[0] < 0));
    await page.evaluate(() => setMapWhole(false));
    const again = await looks("r", "orbits-rings-frame-again");
    is("and switched off the frame is back at once", again.scales > 8 && !again.outside && again.line === 20);
    await page.close();
  }
};
