// The volume knob (app/ui/knob.js): its notches, how it is turned, what a notch gives back, and its light in the colour of the cover.
// The numbers are docs/VOLUME.md's. Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  const WIDE = { width: 1280, height: 800 };
  let page, at;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 6000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const loud = () => page.locator("#volume").inputValue();
  const set = (percent) => see((percent) => setVolume(percent), percent);
  // The middle of the bar's knob, and the mouse there.
  const there = async () => {
    const box = await page.locator("#volume").boundingBox();
    at = [box.x + box.width / 2, box.y + box.height / 2];
    await page.mouse.move(...at);
  };
  // Pulls it so far to the right and up, in one go, and lets go.
  const pull = async (right, up = 0) => {
    await there();
    await page.mouse.down();
    await page.mouse.move(at[0] + right, at[1] - up);
    const came = await loud();
    await page.mouse.up();
    return came;
  };
  // What is drawn: which percent's picture, and the words under it. It has gone there when nothing changes any more.
  const rests = () => until(() => byId("volume").parentElement.knob.shown === Number(byId("volume").value));
  const drawn = async () => (await rests()) && see(() => {
    const box = byId("volume").parentElement;
    return [box.style.getPropertyValue("--row") * 10 + Number(box.style.getPropertyValue("--column")), byId("volume-value").textContent, byId("volume").getAttribute("aria-valuetext")].join();
  });
  // Every notch whose mark lights up from now on, by its number.
  const watchPushes = () => see(() => {
    window.PUSHED = [];
    const own = Element.prototype.animate;
    Element.prototype.animate = function (...given) {
      if (this.closest(".bar-loud")) window.PUSHED.push(Math.round((parseFloat(this.style.getPropertyValue("--turn")) + 135) / 13.5));
      return own.apply(this, given);
    };
  });
  const pushed = () => see(() => window.PUSHED.splice(0).join());

  if (part("knob")) {
    page = await open(WIDE);
    await watchPushes();
    is("at full it shows the picture of full", (await drawn()) === "100,0.0 dB,100%");
    is("its two pictures are there, a hundred and one in each", await see(async () => (await Promise.all(["room", "light"].map(async (part) => { const one = new Image(); one.src = `knob-${part}.webp`; await one.decode(); return one.naturalWidth * 11 === one.naturalHeight * 10; }))).every(Boolean)));
    is("a hand reaches every percent, and a press by itself changes none", await see(() => Array.from({ length: 101 }, (_, one) => one).every((one) => knobAt(knobWay(one)) === one)));
    is("each notch holds for 5 px, with the percents between them in the rest", await see(() => Array.from({ length: 17 }, (_, way) => knobAt(118 + way)).join()) === "50,50,50,50,50,51,51,52,53,53,54,54,55,55,55,55,55");

    is("pulled to the left it gets quieter, and the engine is told", (await pull(-120)) === "50" && await see(() => window.FAKE_ASKED.filter(([name, given]) => name === "player_press" && given.what === "volume").pop()[1].to === 50));
    is("half volume says what the engine makes of it, and shows the picture of half", await until(() => byId("volume-value").textContent === "-18.1 dB") && (await drawn()) === "50,-18.1 dB,50%");
    is("a song that the page plays is as loud as the engine would be", await see(() => Math.abs(player.volume - 0.5 ** 3) < 0.001));
    is("up is louder, and so is right", (await pull(0, 60)) === "75" && (await pull(12, 12)) === "85");
    is("down is quieter", (await pull(0, -84)) === "50");
    await there();
    await page.mouse.down();
    is("a press alone changes not a percent", await until(() => document.querySelector(".bar-loud .knob").classList.contains("held")) && (await loud()) === "50");
    await shot(page, "knob-held");
    await page.mouse.move(at[0] + 2, at[1]);
    is("within a notch it holds", (await loud()) === "50");
    await page.keyboard.down("Shift");
    await page.mouse.move(at[0] + 62, at[1]);
    await page.keyboard.up("Shift");
    is("with Shift it goes a fifth as far", (await loud()) === "55");
    await page.mouse.up();
    is("let go it rests", await until(() => !document.querySelector(".bar-loud .knob").classList.contains("held")));
    await page.mouse.move(at[0] + 200, at[1]);
    is("and follows the mouse no more", (await loud()) === "55");
    await there();
    await page.mouse.down();
    await page.mouse.move(at[0] + 900, at[1]);
    await page.mouse.move(at[0] + 876, at[1]);
    is("past its end it does not go on turning", (await loud()) === "90");
    await page.mouse.up();
    await page.locator("#volume").dblclick();
    is("a double-click is full volume", (await loud()) === "100");
    await page.close();
  }

  if (part("knob-notches")) {
    page = await open(WIDE);
    await set(50);
    await until(() => byId("volume-value").textContent === "-18.1 dB");
    await watchPushes();
    await pull(12);
    is("the mark of the notch it comes to lights up", (await loud()) === "55" && (await pushed()) === "11");
    await pull(-36);
    is("one that is gone over in one go is too, and only the last", (await loud()) === "40" && (await pushed()) === "8");
    await pull(4);
    is("between two there is none", (await loud()) === "41" && (await pushed()) === "");
    await see(() => window.FAKE_PLAYER({ percent: 20 }));
    is("changed from elsewhere it turns along, and no mark lights up", await until(() => byId("volume").value === "20") && (await pushed()) === "" && (await drawn()).startsWith("20,"));

    await page.focus("#volume");
    await page.keyboard.press("ArrowRight");
    is("an arrow is one percent", (await loud()) === "21" && (await drawn()).endsWith("21%"));
    await page.keyboard.press("PageUp");
    await page.keyboard.press("PageUp");
    is("Page Up goes to the next notch", (await loud()) === "30");
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("PageDown");
    is("Page Down to the one before", (await loud()) === "30");
    await page.keyboard.press("ArrowLeft");
    await see(() => document.activeElement.blur());
    await page.keyboard.press("Control+ArrowUp");
    is("Ctrl and an arrow goes to the next notch from anywhere", (await loud()) === "30");
    await page.keyboard.press("Control+ArrowDown");
    is("and to the one before", (await loud()) === "25");
    await page.focus("#volume");
    await page.keyboard.press("Home");
    is("Home is silence", (await loud()) === "0" && await until(() => byId("volume-value").textContent === "Muted") && (await drawn()) === "0,Muted,0%");
    await page.keyboard.press("PageDown");
    is("which is the end", (await loud()) === "0");
    await page.keyboard.press("End");
    is("End is full", (await loud()) === "100");

    // The wheel of a mouse, and what a trackpad sends.
    const wheel = async (...pieces) => {
      await see((pieces) => { for (const [by, after] of pieces) { const one = new WheelEvent("wheel", { bubbles: true, cancelable: true }); Object.defineProperties(one, { wheelDeltaY: { value: by }, timeStamp: { value: (window.WHEEL_AT = (window.WHEEL_AT || 1e6) + after) } }); byId("volume").dispatchEvent(one); } }, pieces);
      return loud();
    };
    is("one click of the wheel is one notch", (await wheel([-120, 200])) === "95" && (await wheel([-120, 200], [-120, 200])) === "85" && (await wheel([120, 200])) === "90");
    is("clicks that come at once are not all taken", (await wheel(...Array(6).fill([-120, 15]))) === "80");
    is("a trackpad's small pieces add up to a notch", (await wheel(...Array(23).fill([-10, 10]))) === "80" && (await wheel([-10, 10])) === "75");
    is("and turning back begins anew", (await wheel(...Array(20).fill([-10, 10]), ...Array(20).fill([10, 10]))) === "75");
    await see(() => (byId("volume").parentElement.knob.clicked = 0));
    await there();
    await page.mouse.wheel(0, 240);
    is("a real wheel turns it, and nothing under it moves", await until(() => Number(byId("volume").value) < 75) && await see(() => scrollY === 0));

    await page.close();

    page = await open(WIDE, "", true, { calm: true });
    await see(() => { window.matchMedia = ((own) => (what) => (what.includes("reduced-motion") ? { matches: true, addEventListener() {} } : own.call(window, what)))(window.matchMedia); });
    await watchPushes();
    await pull(-24);
    is("with less motion no mark lights up, and it is there at once", (await loud()) === "90" && (await pushed()) === "");
    await page.close();
  }

  if (part("knob-light")) {
    // The sleeves of this page are one colour on another (fake.js), so each song has to be told a cover of its own.
    page = await open(WIDE);
    const lamp = () => see(() => document.querySelector(".bar-loud .knob").style.getPropertyValue("--lamp"));
    const shines = () => see(() => getComputedStyle(document.querySelector(".bar-loud .knob-light")).backgroundColor);
    const play = (cover, sleeve) => see(([cover, sleeve]) => { window.FAKE_SLEEVE = sleeve; window.FAKE_QUEUE(2, 0, (n) => ({ id: `${cover}-${n}`, cover })); window.FAKE_PLAYER({}, {}); }, [cover, sleeve]);
    is("its light has a colour of the cover that plays", await until(() => document.querySelector(".bar-loud .knob").style.getPropertyValue("--lamp").startsWith("rgb")));
    const first = await lamp();
    is("the video's knob has the same", await see(() => document.querySelector(".watch-end .knob").style.getPropertyValue("--lamp")) === first);
    const parts = async () => (await lamp()).match(/\d+/g).map(Number);
    for (const [name, sleeve, right] of [
      ["red", ["#1b0605", "#c2161c"], ([r, g, b]) => r > 230 && g < 110 && b < 110],
      ["blue", ["#04070f", "#1b4fd8"], ([r, g, b]) => b > 230 && r < 130 && g < 180],
      ["green", ["#050f08", "#1f8f3c"], ([r, g, b]) => g > 170 && r < 130 && b < 150],
      ["yellow", ["#0e0c03", "#e8c81a"], ([r, g, b]) => r > 220 && g > 170 && b < 120],
      ["grey", ["#202020", "#b8b8b8"], null],
    ]) {
      await play(`lamp-${name}`, sleeve);
      const so = async () => { const now = await lamp(); return right ? now && right(now.match(/\d+/g).map(Number)) : now === ""; };
      for (let tries = 0; tries < 60 && !(await so()); tries += 1) await page.waitForTimeout(100);
      is(right ? `a ${name} cover lights it ${name}` : "a cover without a colour leaves it bone white", await so());
      await page.waitForTimeout(800);
      for (const percent of name === "red" ? [0, 5, 25, 60, 100] : [60, 100]) {
        await set(percent);
        await page.waitForTimeout(150);
        const box = await page.locator(".bar-loud").boundingBox();
        await page.mouse.move(600, 300);
await page.screenshot({ path: `/out/knob-${name}-${percent}.png`, clip: { x: box.x - 14, y: box.y - 14, width: box.width + 28, height: box.height + 24 } });
      }
    }
    is("bone white is what it shines then", (await shines()) === "rgb(255, 249, 235)");
    await play("lamp-red", ["#1b0605", "#c2161c"]);
    await until(() => document.querySelector(".bar-loud .knob").style.getPropertyValue("--lamp"));
    await page.waitForTimeout(150);
    const between = (await shines()).match(/\d+/g).map(Number), goal = await parts();
    is("from one colour to the next it goes softly", between[1] < 249 && between[1] > goal[1]);
    await see(() => { window.FAKE_QUEUE(2, null); window.FAKE_PLAYER({}, {}); });
    is("with nothing playing it is bone white again", await until(() => getComputedStyle(document.querySelector(".bar-loud .knob-light")).backgroundColor === "rgb(255, 249, 235)"));
    await see(() => (window.FAKE_NO_COVERS = true));
    await play("lamp-lost", ["#04070f", "#1b4fd8"]);
    await page.waitForTimeout(200);
    await see(() => { window.FAKE_NO_COVERS = false; drawBar(); });
    is("a cover that could not be read is asked for again", await until(() => document.querySelector(".bar-loud .knob").style.getPropertyValue("--lamp")));
    await set(70);
    await page.waitForTimeout(800);
    await shot(page, "knob-blue");
    await page.close();
  }
};
