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

async function open(browser, size, hash) {
  const page = await browser.newPage({ viewport: size });
  page.on("pageerror", (why) => wrong.push(`an error on the page: ${why.message}`));
  page.on("console", (line) => line.type() === "error" && !/media:|Failed to load/.test(line.text()) && wrong.push(`the page says: ${line.text()}`));
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.pathname.startsWith("/cover/")) {
      return route.fulfill({ contentType: "image/svg+xml", body: cover(decodeURIComponent(url.pathname.split("/")[2])) });
    }
    const file = path.join(UI, url.pathname === "/" ? "index.html" : decodeURIComponent(url.pathname));
    if (!fs.existsSync(file)) {
      return route.fulfill({ status: 404, body: "" });
    }
    let body = fs.readFileSync(file);
    if (file.endsWith("app.js")) {
      // The web view answers media:// in the app. Here covers come from the same place as the pages.
      body = body.toString().replace('"media://localhost"', '"http://atlas.test"');
    }
    return route.fulfill({ contentType: TYPES[path.extname(file)] || "application/octet-stream", body });
  });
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
  await steps({ open: (size, hash) => open(browser, size, hash), is, shot: async (page, name) => page.screenshot({ path: `/out/${name}.png` }) });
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
