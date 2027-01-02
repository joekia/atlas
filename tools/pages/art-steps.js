// The art on top of the panel of a new version (app/ui/release-art.js): the number in its colour, the song that it follows, what a
// finger does, and that it rests. Called at the end of steps.js. The pretend waveform (fake.js) is quiet for the first fifth of a
// song, then loud, with a hole at three fifths.
"use strict";
module.exports = async ({ part, open, is: holds, shot }) => {
  if (!part("release-art")) return;
  // `found` is written down where a check does not hold.
  const is = (what, ok, ...found) => (ok || console.log(JSON.stringify(found)), holds(what, ok));
  let page = await open({ width: 1280, height: 720 });
  // Not before the map: on a screen made by the processor it has the frames for itself.
  await page.click("#go-library");
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 5000 }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const ready = (number, canary) => see(([number, canary]) => {
    const how = { version: "0.6.1", why: null, on_show: null, newest: null, canary, running: number - 1, state: "app", ready: { number, version: "0.6.2" } };
    window.FAKE_KEEP("update", how);
    window.FAKE_EMIT("update", how);
  }, [number, canary]);
  const opens = async () => {
    await until(() => byId("bar-update").checkVisibility({ visibilityProperty: true, opacityProperty: true }));
    await page.click("#bar-update-open");
    await until(() => art?.bars.length);
  };
  const plays = async (how, line = null) => {
    await see(([how, line]) => window.FAKE_PLAYER(how, line), [how, line]);
    await until(() => !current() || ["s-3", "s-4"].includes(current().id) || (wave.seconds === null && performance.now() - wave.since > 300));
  };
  await see(() => {
    window.DRAWN = 0;
    const real = CanvasRenderingContext2D.prototype.clearRect;
    CanvasRenderingContext2D.prototype.clearRect = function (...where) { if (this.canvas.parentElement?.className === "release-art") window.DRAWN += 1; return real.apply(this, where); };
    // What is drawn. For each bar: how high it is, in px, and how strong at the middle. And all that is in the number: the dots that
    // are away from the middle line and not grey, or with `grey` all that are away from it.
    window.SEEN = () => {
      const canvas = document.querySelector(".release-art canvas"), { width, height } = canvas, sharp = width / canvas.clientWidth, { data } = canvas.getContext("2d").getImageData(0, 0, width, height);
      const at = (x, y) => 4 * (Math.floor(y * sharp) * width + Math.floor(x * sharp)), strong = (x, y) => data[at(x, y) + 3], middle = canvas.clientHeight / 2;
      const bars = [], number = [];
      let orange = 0;
      for (let x = 2; x < canvas.clientWidth; x += 4) {
        // The number is a ghost of 18 of 255 at the most, and a bar at least 7. A bar beside the number ends where there is nothing.
        let high = 0;
        while (high < middle && strong(x, middle - high - 0.5) > 4) high += 0.5;
        bars.push({ high, strong: strong(x, middle) });
        for (let y = 0; y < canvas.clientHeight; y += 1) {
          const dot = at(x, y);
          if (data[dot + 3] > 4 && data[dot] - data[dot + 2] > 90) orange += 1;
          if (data[dot + 3] > 4 && Math.abs(y - middle) > 3) number.push(`${x},${y}`);
        }
      }
      return { bars, number: number.join(" "), dots: number.length, orange, sharp, sum: bars.map(({ high, strong }) => `${high}/${strong}`).join() };
    };
  });
  const seen = () => see(() => window.SEEN());
  const drawn = () => see(() => window.DRAWN);
  const some = (list, from, to) => { const own = list.slice(Math.round(list.length * from), Math.round(list.length * to)); return own.reduce((sum, { high }) => sum + high, 0) / own.length; };
  const light = (list, from, to) => { const own = list.slice(Math.round(list.length * from), Math.round(list.length * to)); return own.reduce((sum, { strong }) => sum + strong, 0) / own.length; };

  // Nothing playing.
  await plays({ goes: false }, { at: null });
  await ready(35, true);
  await opens();
  await wait(900);
  const none = await seen();
  is("nothing playing: a plain line, and the number as a ghost in Canary's orange", none.bars[3].high <= 1 && Math.max(...none.bars.slice(0, 30).map(({ high }) => high)) <= 1 && none.dots > 300 && none.orange >= none.dots, none.dots, none.orange);
  is("the word beside it says Canary, in the same orange", await see(() => { const name = document.querySelector(".release-art .ma-label"); return name.textContent === "Canary" && getComputedStyle(name).color === "rgb(250, 149, 35)"; }));
  const stood = await drawn();
  await wait(500);
  is("nothing is drawn while nothing moves", (await drawn()) === stood);
  await shot(page, "art-nothing");
  await ready(36, true);
  const other = await seen();
  is("a newer one that comes meanwhile has its own number there", other.dots > 300 && other.number !== none.number);

  // A song.
  await plays({ by: "engine", goes: true, at: 60, length: 217 }, { at: 1 });
  await wait(700);
  const loud = await seen();
  is("a song that plays: its bars, and the number is lit where they reach", some(loud.bars, 0.2, 0.35) > 25 && some(loud.bars, 0.65, 0.8) > 25 && loud.orange > 300, some(loud.bars, 0.2, 0.35), loud.orange);
  is("what was heard is brighter than what comes", light(loud.bars, 0.2, 0.3) > 1.4 * light(loud.bars, 0.7, 0.8), light(loud.bars, 0.2, 0.3), light(loud.bars, 0.7, 0.8));
  await shot(page, "art-canary");
  // The hole begins at 130.2 s. The bar that it begins with:
  const hole = async () => (await seen()).bars.findIndex(({ high }, nth, all) => nth > 2 && high < 3 && all[nth - 3].high > 15);
  await plays({ at: 124 });
  await wait(600);
  const from = await hole();
  await see(() => { let at = 124.6; window.GOES = setInterval(() => window.FAKE_PLAYER({ at: (at += 0.25) }), 250); });
  await wait(1000);
  await shot(page, "art-follows");
  const to = await hole();
  await see(() => clearInterval(window.GOES));
  is("it follows the song: what comes is on its way to the middle", from > 70 && to > 50 && from - to >= 3 && from - to <= 12, from, to);
  const waves = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "waveform").length);
  await plays({ goes: false, at: 126 });
  await wait(1200);
  const [still, count] = [await seen(), await drawn()];
  await wait(500);
  is("paused, the bars stand, and nothing is drawn", some(still.bars, 0.2, 0.35) > 25 && (await seen()).sum === still.sum && (await drawn()) === count, some(still.bars, 0.2, 0.35), count, await drawn());

  // A finger.
  const field = await page.locator(".release-art").boundingBox(), [x, y] = [field.x + field.width * 0.8, field.y + field.height / 2];
  const asked = () => see(() => window.FAKE_ASKED.filter(([name]) => /^(player_press|queue_|update_restart)/.test(name)).length), before = await asked();
  await page.mouse.move(x - 60, y);
  await page.mouse.down();
  await page.mouse.move(x, y, { steps: 6 });
  await wait(900);
  const swelled = await seen();
  is("held, the bars swell under the pointer, and not far from it", some(swelled.bars, 0.78, 0.82) > some(still.bars, 0.78, 0.82) + 15 && Math.abs(some(swelled.bars, 0.1, 0.3) - some(still.bars, 0.1, 0.3)) < 2, some(swelled.bars, 0.78, 0.82), some(still.bars, 0.78, 0.82));
  await shot(page, "art-held");
  for (const key of ["Later", "Update"]) {
    const box = await page.locator(`.ask-update button:text-is('${key}')`).boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 8 });
    await page.mouse.up();
    await wait(150);
    is(`let go over ${key}, it presses nothing`, await see(() => byId("ask").open && !document.querySelector(".ask-update").classList.contains("is-going")));
    await page.mouse.move(x, y);
    await page.mouse.down();
  }
  await page.mouse.up();
  is("neither does it change the song, and Return is still Update", (await asked()) === before && await see(() => document.activeElement.textContent === "Update"));
  await page.mouse.move(20, 20);
  await wait(1500);
  const after = await seen(), off = Math.max(...after.bars.slice(-20).map(({ high }, nth) => Math.abs(high - still.bars.slice(-20)[nth].high)));
  is("then they are back where they were", off <= 1, off);

  // A press, seen from picture to picture: how far the highest of what it adds is from where it was.
  const beat = await see(async () => {
    const place = document.querySelector(".release-art"), box = place.getBoundingClientRect(), was = window.SEEN().bars, far = [];
    place.setPointerCapture = () => {};
    const press = (name) => place.dispatchEvent(new PointerEvent(name, { bubbles: true, cancelable: true, pointerId: 31, pointerType: "touch", isPrimary: true, clientX: box.left + box.width * 0.1, clientY: box.top + 40 }));
    press("pointerdown");
    press("pointerup");
    press("pointerleave");
    for (const began = performance.now(); performance.now() - began < 450; ) {
      await new Promise((done) => requestAnimationFrame(done));
      const more = window.SEEN().bars.map(({ high }, nth) => high - was[nth].high), most = Math.max(...more.slice(12));
      if (most > 3) far.push([Math.round(performance.now() - began), more.lastIndexOf(most)]);
    }
    return far;
  });
  is("a press is a beat that runs outward, by finger too", beat.length > 2 && beat.at(-1)[1] - beat[0][1] >= 8 && beat.every(([, at], nth) => !nth || at >= beat[nth - 1][1] - 2), beat);

  // It rests while nobody sees it.
  await plays({ goes: true, at: 60 });
  await wait(300);
  const hides = (on) => see((on) => { Object.defineProperty(document, "hidden", { configurable: true, get: () => on }); document.dispatchEvent(new Event("visibilitychange")); }, on);
  await hides(true);
  await wait(100);
  const hidden = await drawn();
  await see(() => window.FAKE_PLAYER({ at: 61 }));
  await wait(400);
  is("with the window hidden nothing is drawn", (await drawn()) === hidden && await see(() => !due.has(artStep)));
  await hides(false);
  is("and it goes on when it is back", await until((hidden) => window.DRAWN > hidden + 2, hidden));
  await page.keyboard.press("Escape");
  await wait(200);
  const closed = await drawn();
  await see(() => window.FAKE_PLAYER({ at: 62 }));
  await wait(400);
  is("closed, no frame of it is left", (await drawn()) === closed && await see(() => art === null && !due.has(artStep)));

  // What has not arrived of a song, and one that cannot be measured.
  await see(() => (window.FAKE_WAVE = 0.4));
  await plays({ goes: true, at: 70, length: 188 }, { at: 4 });
  await opens();
  await until(() => wave.loud.length > 0);
  await wait(900);
  const partly = await seen();
  is("of a song that has not all arrived there is what has, and then a line", some(partly.bars, 0.2, 0.35) > 20 && some(partly.bars, 0.85, 0.98) <= 1, some(partly.bars, 0.2, 0.35), some(partly.bars, 0.85, 0.98));
  await page.keyboard.press("Escape");

  // ATLAS, in white, and another device.
  await plays({ by: "engine", goes: true, at: 60, length: 217 }, { at: 1 });
  const fetched = await waves();
  await ready(79, false);
  await opens();
  await wait(900);
  is("the waveform is the player bar's: nobody asks for it again", (await waves()) === fetched);
  const white = await seen();
  is("ATLAS has its number in white, and says Update", white.orange === 0 && white.dots > 1000 && white.number !== loud.number && await see(() => { const name = document.querySelector(".release-art .ma-label"); return name.textContent === "Update" && getComputedStyle(name).color === "rgb(236, 235, 231)"; }));
  await shot(page, "art-atlas");
  await plays({ goes: false }, { at: null });
  const mac = { device: "mac", here: true, name: "MacBook Pro", kind: "mac", takes: ["play", "pause", "seek"], playing: true, at: 60, repeat: "off", shuffle: false, song: { id: "s-31", title: "Lanterns", artist: "Tall Houses", album: "Low Rooms", albumId: "al-31", cover: "al-31", length: 200 }, sound: "FLAC 24/96", queue: { stamp: "a", index: 2, of: 12 } };
  await see((mac) => FAKE_EMIT("connect", (window.FAKE_FAR_LIST = { me: "pc", name: "This PC", on: true, devices: [{ device: "pc", here: true, name: "This PC", kind: "windows" }, mac] })), mac);
  await wait(700);
  const elsewhere = await seen();
  await see(() => { far.held = "mac"; drawFar(); });
  await wait(1200);
  const held = await seen();
  is("another device that plays is nothing playing, until the player bar stands for it", some(elsewhere.bars, 0.1, 0.3) <= 1 && some(held.bars, 0.1, 0.3) > 20, some(elsewhere.bars, 0.1, 0.3), some(held.bars, 0.1, 0.3));
  await see(() => { far.held = null; drawFar(); });
  await page.keyboard.press("Escape");

  // With less motion asked for.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await plays({ by: "engine", goes: true, at: 60, length: 217 }, { at: 1 });
  await ready(35, true);
  await opens();
  await wait(300);
  const [calm, once] = [await seen(), await drawn()];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await see(() => window.FAKE_PLAYER({ at: 62 }));
  await wait(500);
  is("with less motion asked for it is one picture, whole at once, that no finger changes", some(calm.bars, 0.2, 0.35) > 25 && calm.orange > 300 && (await seen()).sum === calm.sum && (await drawn()) === once);
  await page.mouse.up();
  await page.keyboard.press("Escape");
  await page.emulateMedia({ reducedMotion: null });

  // A large window, and the smallest one on a screen with three dots to a pixel.
  for (const [width, height, sharp] of [[1920, 1080, 1], [900, 600, 3]]) {
    await page.close();
    page = await open({ width, height }, "", false, { sharp });
    await page.click("#go-library");
    await plays({ by: "engine", goes: false, at: 60, length: 217 }, { at: 1 });
    await ready(135, true);
    await opens();
    await wait(1200);
    is(`at ${width} by ${height} the panel is in the window, with nothing to scroll, and the number has room`, await see(() => { const box = byId("ask"), at = box.getBoundingClientRect(), bars = art.bars; return at.top >= 0 && at.bottom <= innerHeight && box.scrollHeight <= box.clientHeight && !bars[2].number.length && !bars.at(-3).number.length && bars.some(({ number }) => number.length); }));
    const has = await see(() => art.canvas.width / art.canvas.clientWidth);
    is("it is as sharp as the screen, and never more than twice", has === Math.min(2, sharp), has);
    await shot(page, `art-${width}`);
  }
  await page.close();
};
