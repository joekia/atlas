// Opens the app's pages in WebKit with a pretend Rust side, goes through the screens, checks what each step
// should do, and takes a picture of each. Run by tools/nas-show-pages.sh. Any error on a page fails it.
"use strict";
const { webkit } = require("playwright-core");
const fs = require("fs");
const path = require("path");
const UI = "/work/app/ui";
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".ttf": "font/ttf", ".otf": "font/otf" };
const wrong = [];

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
async function open(browser, size, hash, strict, { releases = 0, before } = {}) {
  const page = await browser.newPage({ viewport: size });
  page.releases = releases;
  page.on("pageerror", (why) => wrong.push(`an error on the page: ${why.message}`));
  page.on("console", (line) => line.type() === "error" && !/media:|Failed to load/.test(line.text()) && wrong.push(`the page says: ${line.text()}`));
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.pathname.startsWith("/cover/")) {
      return route.fulfill({ contentType: "image/svg+xml", body: cover(decodeURIComponent(url.pathname.split("/")[2])) });
    }
    if (url.pathname.startsWith("/pick/")) {
      return look(route, "white");
    }
    if (url.pathname.startsWith("/moving/")) {
      return look(route, "film.mp4", "moving.mp4");
    }
    // The small photo of an artist: any picture will do.
    if (url.pathname.startsWith("/look/") && url.pathname.endsWith(".jpg")) {
      return route.fulfill({ contentType: "image/svg+xml", body: cover(url.pathname) });
    }
    // Nobody has the sleeve of every fifth album.
    if (url.pathname.startsWith("/sleeve/")) {
      return /4$/.test(url.pathname.split("/")[2]) ? route.fulfill({ status: 404, body: "" }) : route.fulfill({ contentType: "image/svg+xml", body: cover(url.pathname) });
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
  await page.addInitScript({ path: "/work/tools/pages/fake.js" });
  await page.goto(`http://atlas.test/${hash || ""}`);
  await page.waitForTimeout(500);
  return page;
}

(async () => {
  const browser = await webkit.launch();
  const is = (what, ok) => {
    console.log(`${ok ? "ok  " : "BAD "} ${what}`);
    if (!ok) {
      wrong.push(what);
    }
  };
  const steps = require("/work/tools/pages/steps.js");
  await steps({ open: (size, hash, strict, more) => open(browser, size, hash, strict, more), is, shot: async (page, name) => page.screenshot({ path: `/out/${name}.png` }) });
  await browser.close();
  for (const what of wrong) {
    console.log(`WRONG: ${what}`);
  }
  process.exit(wrong.length ? 1 : 0);
})().catch((why) => {
  // What a page itself complained of is often why a step waited for nothing.
  for (const what of wrong) {
    console.log(`WRONG: ${what}`);
  }
  console.log(`WRONG: ${why.stack || why}`);
  process.exit(1);
});
