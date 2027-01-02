// Opens the app's pages in WebKit with a pretend Rust side, goes through the screens, checks what each step
// should do, and takes a picture of each. Run by tools/nas-show-pages.sh. Any error on a page fails it.
//
// The steps are cut into parts (steps.js), and a few of them run side by side, each in a process and a browser of its
// own. With the names of parts after it, only those run. With --patient, for tools/release.py, a part that fails has one
// more go once all others are done, by itself: some steps measure time, and a busy NAS is late.
"use strict";
const { fork } = require("child_process");
const { once } = require("events");
const { chromium, webkit } = require("playwright-core");
const fs = require("fs");
const path = require("path");
const UI = "/work/app/ui";
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".ttf": "font/ttf", ".otf": "font/otf", ".svg": "image/svg+xml" };
const wrong = [];
// The Mac's web view is WebKit. Windows' is Chromium, which tools/nas-show-pages.sh --chromium asks for. A player there may
// begin without a press, as Tauri has it. On Linux it makes each letter a whole number of dots wide, and words come out
// wider than on Windows: the second switch stops that. In its pictures the player bar can be white where the map stands
// still behind it. That is the picture only: in a window on a screen the bar is dark (looked at Dec 25, 2026).
const browserHere = () => (process.env.ATLAS_BROWSER === "chromium" ? chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required", "--font-render-hinting=none"] }) : webkit.launch());

// A cover: one flat colour and a square, made from its id.
function cover(id) {
  let sum = 0;
  for (const letter of id) {
    sum = (sum * 31 + letter.charCodeAt(0)) % 360;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><rect width="400" height="400" fill="hsl(${sum},35%,30%)"/><rect x="90" y="90" width="220" height="220" fill="hsl(${(sum + 40) % 360},45%,55%)"/></svg>`;
}

// What an artist's page is dressed in: a white photo, the worst ground words can stand on, a white logo, and a
// second of video, answered in parts as the Rust side does. Anything else is not there.
function look(route, name, file = "film.mp4") {
  if (name.startsWith("white")) {
    return route.fulfill({ contentType: "image/svg+xml", body: '<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="900"><rect width="1600" height="900" fill="#fff"/></svg>' });
  }
  if (name.startsWith("logo")) {
    return route.fulfill({ contentType: "image/svg+xml", body: '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="200"><path d="M0 0h90v200H0zM150 0h300v80H150zM510 0h90v200h-90z" fill="#fff"/></svg>' });
  }
  if (!name.startsWith("film")) {
    return route.fulfill({ status: 404, body: "" });
  }
  const film = fs.readFileSync(`/work/tools/pages/${file}`), [, from, to] = /bytes=(\d+)-(\d*)/.exec(route.request().headers().range || "bytes=0-");
  const last = Math.min(to ? Number(to) : film.length - 1, film.length - 1);
  return route.fulfill({ status: 206, contentType: "video/mp4", headers: { "Accept-Ranges": "bytes", "Content-Range": `bytes ${from}-${last}/${film.length}` }, body: film.subarray(Number(from), last + 1) });
}

// The rules the app's window has for what a page may load. What comes by media:// in the app has the page's own
// address here, and Playwright puts a style of its own on a page to take its picture.
const RULES = JSON.parse(fs.readFileSync("/work/app/tauri.conf.json")).app.security.csp.replace("media-src ", "media-src 'self' ").replace("style-src ", "style-src 'unsafe-inline' ");

// What the page has for its news (app/ui/news.js): the first so many of the made-up releases, with drawings of their own,
// or with "real" what is in the app. With none, so that no other step has a screen come up over it.
function news(name, releases) {
  if (releases === "real") return null;
  if (name === "news-drawings.js") return releases ? fs.readFileSync("/work/tools/pages/made-up-drawings.js") : null;
  const made = JSON.parse(fs.readFileSync("/work/tools/pages/made-up-news.json"));
  // After the last one they come round again, under higher numbers.
  while (made[0].release < releases) made.unshift({ ...made[3], release: made[0].release + 1, date: null });
  return `const NEWS = ${JSON.stringify(made.filter((one) => one.release <= releases))};\n`;
}

// `releases` can be changed on the page that comes back, as `page.releases`: an update goes in at the next reload.
// `covers` is one picture for every cover, and `sharp` how many dots the screen has to a pixel of the page.
async function open(browser, size, hash, strict, { releases = 0, before, covers, sharp = 1 } = {}) {
  const page = await browser.newPage({ viewport: size, deviceScaleFactor: sharp });
  page.releases = releases;
  page.on("pageerror", (why) => wrong.push(`an error on the page: ${why.message}`));
  page.on("console", (line) => line.type() === "error" && !/media:|Failed to load/.test(line.text()) && wrong.push(`the page says: ${line.text()}`));
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.pathname.startsWith("/cover/")) {
      return route.fulfill({ contentType: "image/svg+xml", body: covers || cover(decodeURIComponent(url.pathname.split("/")[2])) });
    }
    if (url.pathname.startsWith("/pick/")) {
      return look(route, "white");
    }
    if (url.pathname.startsWith("/moving/")) {
      // One was damaged on this computer, and one is no better when it is fetched anew.
      if (/^\/moving\/al-(6\.|7\.)/.test(url.pathname) && (!url.search || url.pathname.includes("al-7."))) return route.fulfill({ contentType: "video/mp4", body: "no video" });
      return look(route, "film.mp4", "moving.mp4");
    }
    // Music videos: twelve seconds with sound, and a still of each but the last.
    if (url.pathname.startsWith("/video/")) {
      if (url.pathname.endsWith(".mp4")) {
        return /^\/video\/dead/.test(url.pathname) ? route.fulfill({ status: 502, body: "" }) : look(route, "film.mp4", "clip.mp4");
      }
      return /^\/video\/4/.test(url.pathname) ? route.fulfill({ status: 404, body: "" }) : route.fulfill({ contentType: "image/svg+xml", body: cover(url.pathname).replace('width="400" height="400">', 'width="1280" height="720" viewBox="0 88 400 225">') });
    }
    // The small photo of an artist: any picture will do.
    if (url.pathname.startsWith("/look/") && url.pathname.endsWith(".jpg")) {
      return route.fulfill({ contentType: "image/svg+xml", body: cover(url.pathname) });
    }
    // Nobody has the sleeve of every fifth album.
    if (url.pathname.startsWith("/sleeve/")) {
      return /4$/.test(url.pathname.split("/")[2]) ? route.fulfill({ status: 404, body: "" }) : route.fulfill({ contentType: "image/svg+xml", body: covers || cover(url.pathname) });
    }
    // Covers an album has or could have (album.js). The eighth find has no picture.
    if (url.pathname.startsWith("/album-cover/")) {
      return /us-7/.test(url.pathname) ? route.fulfill({ status: 404, body: "" }) : route.fulfill({ contentType: "image/svg+xml", body: cover(url.pathname) });
    }
    if (url.pathname.startsWith("/face/")) {
      return route.fulfill({ contentType: "image/svg+xml", body: cover(url.pathname) });
    }
    if (url.pathname.startsWith("/look/")) {
      return look(route, url.pathname.slice("/look/".length));
    }
    const file = path.join(UI, url.pathname === "/" ? "index.html" : decodeURIComponent(url.pathname));
    if (!fs.existsSync(file)) {
      return route.fulfill({ status: 404, body: "" });
    }
    let body = fs.readFileSync(file);
    if (/^news(-drawings)?\.js$/.test(path.basename(file))) {
      body = news(path.basename(file), page.releases) || body;
    }
    if (file.endsWith("app.js")) {
      // The web view answers media:// in the app. Here covers come from the same place as the pages.
      body = body.toString().replace('"media://localhost"', '"http://atlas.test"');
    }
    return route.fulfill({ contentType: TYPES[path.extname(file)] || "application/octet-stream", body, headers: strict ? { "Content-Security-Policy": RULES } : {} });
  });
  if (before) await page.addInitScript(before);
  // With --new-look every page opens in it, as if the switch in the Settings were on.
  if (process.env.ATLAS_NEW_LOOK) await page.addInitScript(() => { try { if (localStorage.getItem("design-refresh") === null) localStorage.setItem("design-refresh", "on"); } catch {} });
  await page.addInitScript({ path: "/work/tools/pages/fake.js" });
  await page.goto(`http://atlas.test/${hash || ""}`);
  await page.waitForTimeout(500);
  return page;
}

// The whole list of the "albums", "songs" or "artists": the tab, and the key that leads to it.
async function whole(page, what) {
  await page.click("#go-library");
  await page.locator(".shelf-all", { hasText: `All ${what}` }).click({ timeout: 5000 });
  await page.waitForFunction((kind) => here.kind === kind && document.querySelector("#view .card, #view .artist-card, #view .track, #view .name"), what, { timeout: 5000 });
}

const STEPS = "/work/tools/pages/steps.js";
// How many parts run at a time.
const BESIDE = 4;
// How long a part may take, in seconds: five times what the longest one takes on a busy NAS. The browser itself can get stuck
// (seen Dec 24, 2026: its web process waited for a lock of its own, for good), and nothing in a step ends that.
const LONGEST = 360;

// The names of the parts, as the steps themselves give them, so that none can be left out.
async function allParts() {
  const names = new Set();
  const open = () => {
    throw new Error("the steps open a page outside of a part");
  };
  await require(STEPS)({ part: (name) => (names.add(name), false), open });
  return [...names];
}

// A process and all that it started. The browser has a group of its own, so it is looked for by its parents.
function endAll(pid) {
  const parents = new Map(fs.readdirSync("/proc").filter((one) => /^\d+$/.test(one)).flatMap((one) => {
    try {
      return [[Number(one), Number(fs.readFileSync(`/proc/${one}/stat`, "utf8").split(") ").pop().split(" ")[1])]];
    } catch (unused) {
      return [];
    }
  }));
  const under = (one) => [...parents].filter(([, parent]) => parent === one).flatMap(([child]) => [...under(child), child]);
  for (const one of [...under(pid), pid]) {
    try {
      process.kill(one, "SIGKILL");
    } catch (unused) {
      // It is gone already.
    }
  }
}

// One part, in this process. The last thing it does is to hand over what was wrong: a part that ends without that has
// not come to its end.
async function runPart(name) {
  const is = (what, ok) => {
    console.log(`${ok ? "ok  " : "BAD "} ${what}`);
    if (!ok) {
      wrong.push(what);
    }
  };
  try {
    const browser = await browserHere();
    await require(STEPS)({
      part: (one) => one === name, is, open: (size, hash, strict, more) => open(browser, size, hash, strict, more), whole,
      shot: async (page, picture) => {
        if (process.env.ATLAS_NEW_LOOK) for (const one of await page.evaluate(require("./round.js"))) is(`${picture}: ${one}`, false);
        await page.screenshot({ path: `/out/${picture}.png` });
      },
    });
    await browser.close();
  } catch (why) {
    // What a page itself complained of is often why a step waited for nothing. It stands before this.
    wrong.push(why.stack || String(why));
  }
  process.send(wrong, () => process.exit());
}

// Runs a part in a process of its own, and says what it said once it is over, so that no two are mixed up. One that is
// stuck is ended with its browser, and begun once more. Stuck twice is a fault.
async function startPart(name, again = false) {
  const began = Date.now(), child = fork(__filename, ["--part", name], { silent: true });
  let said = "", told = null, stuck = false;
  const limit = setTimeout(() => {
    stuck = true;
    endAll(child.pid);
  }, LONGEST * 1000);
  for (const out of [child.stdout, child.stderr]) out.setEncoding("utf8").on("data", (words) => (said += words));
  child.on("message", (list) => (told = list));
  const [[code, signal]] = await Promise.all([once(child, "close"), once(child, "disconnect")]);
  clearTimeout(limit);
  if (stuck && !again) {
    console.log(`-- ${name}: stuck for ${LONGEST} s, so it begins once more. Its last words: ${said.trimEnd().split("\n").pop() || "none"}`);
    return startPart(name, true);
  }
  const checks = (said.match(/^(ok|BAD) /gm) || []).length;
  console.log(`-- ${name}: ${checks} checks, ${Math.round((Date.now() - began) / 1000)} s\n${said.trimEnd()}`);
  if (stuck) told = [`it was stuck twice, for ${LONGEST} s each time. Its last words are above`];
  else if (!told) told = [`it stopped halfway (${signal || code}). Its last words are above`];
  else if (!checks) told.push("it checked nothing");
  return { name, checks, wrong: told.map((what) => `${name}: ${what}`) };
}

async function runParts(asked, patient) {
  const all = await allParts(), unknown = asked.filter((name) => !all.includes(name));
  if (unknown.length) throw new Error(`there is no part "${unknown.join('", "')}". There are: ${all.join(", ")}`);
  // The last ones take the longest, so they go first.
  // The part "refresh" looks at the switch itself, which starts off.
  const left = (asked.length ? all.filter((name) => asked.includes(name)) : all.filter((name) => name !== "refresh" || !process.env.ATLAS_NEW_LOOK)).reverse(), ended = [];
  const began = Date.now(), count = left.length;
  await Promise.all(Array.from({ length: BESIDE }, async () => {
    while (left.length) ended.push(await startPart(left.shift()));
  }));
  if (patient) {
    for (const one of ended.filter(({ wrong }) => wrong.length)) {
      console.log(`-- ${one.name}: once more, by itself. The first time: ${one.wrong.join("; ")}`);
      Object.assign(one, await startPart(one.name));
    }
  }
  const found = ended.flatMap((one) => one.wrong);
  console.log(`-- ${ended.reduce((sum, one) => sum + one.checks, 0)} checks in ${count} ${count === 1 ? "part" : "parts"}, ${Math.round((Date.now() - began) / 1000)} s`);
  for (const what of found) {
    console.log(`WRONG: ${what}`);
  }
  process.exitCode = found.length ? 1 : 0;
}

const [first, second] = process.argv.slice(2), names = process.argv.slice(2).filter((one) => one !== "--patient");
(first === "--part" ? runPart(second) : runParts(names, names.length < process.argv.length - 2)).catch((why) => {
  console.log(`WRONG: ${why.stack || why}`);
  process.exit(1);
});
