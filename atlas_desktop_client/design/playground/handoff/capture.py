"""Render the desktop design references in headless WebKit, without a server."""

import argparse
import json
from datetime import datetime, timedelta, timezone
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent
VIEWPORT = {"width": 1440, "height": 900}

# Freeze the same live renderer at reproducible times. The two home frames
# correspond to the approximate phase of the reference images on main.
FRAMES = [
    ("rings", "10", 12.4925, False, False),
    ("genres", "7", 7.7265, False, False),
    ("transition", "7", 8.4265, False, False),
    ("wishlist", "10", 17.8675, False, True),
    ("ordered", "10", 24.875, True, True),
]

# CSS pixels in the expanded preview. Keep the selector beside its measurement
# so a client engineer can inspect the exact rule or take another measurement.
ELEMENTS = {
    "library": [".scene-nav", ".home-name", ".scene-nav nav button", ".player", ".player .cover",
                ".transport [data-do=play]", ".time-scale", ".compact-dial .dial-wheel"],
    "rings": [".sky canvas", ".song-count", ".song-unit", ".library-stats", ".map-readout",
              ".song-tag", ".song-tag strong", ".tag-artist", ".tag-details", ".map-tools", ".plot-mode"],
    "genres": [".song-unit", ".map-key", ".song-tag", ".mix-buttons .listen", ".zoom-buttons"],
    "albums": [".collection", ".collection .discography", ".collection .discography button",
               ".record", ".record h1", ".record .song-row", ".record .cut", ".record .number",
               ".record .song-row:nth-child(3) [data-do=song-next]",
               ".record .song-row:nth-child(3) [data-do=song-last]"],
    "songs": [".songs-heading h1", ".songs-heading .search-input", ".song-titles",
              ".song-table .song-row", ".song-table .cut", ".song-table .song-row .song-performer",
              ".song-table .song-row .song-meta", ".song-pagination"],
    "artists": [".artist-banner", ".artist-banner h1", ".artist-actions", ".releases", ".release-heading h2"],
    "playlist": [".list-heading .sleeve", ".list-heading h1", ".row-head", ".list-layout .song-row"],
    "history": [".totals h1", ".timeline", ".session-list", ".session .song-row"],
    "credits": [".credits-poster", ".people-layout h1", ".cast button"],
    "now-playing": [".readout .sleeve", ".song-heading h1", ".verse-heading", ".verse-scroll", ".signal-path"],
    "audio": [".sound-dialog", ".rack", ".master-control .dial-wheel", ".trace", ".eq-dials .dial-wheel"],
    "menu": [".menu-layout .search-input", ".menu-grid", ".menu-grid button"],
}

MEASURE = """selectors => Object.fromEntries(selectors.map(selector=>{
  const element=document.querySelector(selector);
  if (!element) throw Error('Missing '+selector);
  const box=element.getBoundingClientRect(), s=getComputedStyle(element);
  const round=n=>Math.round(n*100)/100;
  return [selector, {
    rect:[box.x,box.y,box.width,box.height].map(round),
    family:s.fontFamily.split(',')[0].replaceAll('"',''),
    size:round(parseFloat(s.fontSize)), weight:Number(s.fontWeight),
    line:s.lineHeight, tracking:s.letterSpacing, color:s.color
  }];
}))"""

MAP = """([pair,time,ordered,wishlist,transition])=>{
  view={...preset('A2',pair),tag:homeStar,player:false,ordered,wishlist,...homeCamera(pair,ordered)};
  render();
  const f=mapFrames.get(document.querySelector('.sky canvas'));
  const advance=seconds=>{
    while(seconds>0) { f.advance(Math.min(.05,seconds)); seconds-=.05; }
  };
  advance(time-(transition ? .7 : 0));
  if (transition) {
    document.querySelector('[data-do=plot][data-value="10"]').click();
    advance(.7);
    if (Math.abs(f.morph-.5)>.001) throw Error('Missing midpoint');
  }
  f.draw();
}"""


def capture(browser, entry, output):
    output.mkdir(parents=True, exist_ok=True)
    page = browser.new_page(viewport=VIEWPORT, device_scale_factor=1, reduced_motion="no-preference")
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda msg: errors.append(msg.text[:160]) if msg.type=="error" else None)
    page.on("request", lambda req: errors.append("Network request") if req.url.startswith(("http:", "https:")) else None)
    start = datetime(2026, 12, 19, tzinfo=timezone.utc)
    page.clock.install(time=start)
    page.clock.pause_at(start + timedelta(minutes=1))
    page.goto(entry.resolve().as_uri(), timeout=60000)
    page.evaluate("document.fonts.ready")
    page.evaluate("setExpanded(true)")
    output_data = {"engine": "WebKit", "viewport": VIEWPORT, "units": "CSS px", "rect": ["x", "y", "width", "height"]}
    screens = output_data["screens"] = {}

    def shoot(name):
        page.evaluate("document.fonts.ready")
        page.evaluate("Promise.all(Array.from(document.images,i=>i.decode()))")
        if name in ELEMENTS:
            screens[name] = page.evaluate(MEASURE, ELEMENTS[name])
        page.screenshot(path=output / (name + ".png"))
        print(name, flush=True)

    page.evaluate("drawScenes()")
    shoot("library")
    page.evaluate("setLibrary(homeSongs)")
    page.clock.fast_forward(5000)  # Let the library notification clear.
    page.clock.fast_forward(500)
    for name, pair, seconds, ordered, wishlist in FRAMES:
        page.evaluate(MAP, [pair, seconds, ordered, wishlist, name == "transition"])
        shoot(name)
    page.evaluate("view.player=true; setLibrary(sampleSongs)")
    page.clock.fast_forward(5000)
    page.clock.fast_forward(500)
    for name, screen in [("albums", "A5"), ("songs", "songs"), ("artists", "A4"), ("playlist", "playlist"),
                         ("history", "A7"), ("credits", "A8"), ("menu", "A9"), ("now-playing", "A3")]:
        page.evaluate("id=>goScreen(id)", screen)
        page.evaluate("document.fonts.ready")
        if name == "albums":
            row = page.locator(".record .song-row").nth(2)
            box = row.bounding_box()
            page.mouse.move(box["x"] + 80, box["y"] + box["height"] / 2)
            assert row.locator(".row-queue").is_visible()
        page.clock.fast_forward(350)
        shoot(name)
        page.mouse.move(0, 0)
        if name == "songs":
            page.locator(".song-columns summary").evaluate("el=>el.click()")
            shoot("show")
    page.evaluate("soundDialog(); document.querySelector('[data-do=curve][data-value=Warm]').click()")
    page.clock.fast_forward(350)
    shoot("audio")
    if errors:
        raise RuntimeError(errors)
    (output / "measurements.json").write_text(json.dumps(output_data, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="Capture directory")
    parser.add_argument("--entry", type=Path, default=ROOT.parent / "index.html", help="Optional portable ATLAS file")
    args = parser.parse_args()
    with sync_playwright() as playwright:
        engine = playwright.webkit.launch()
        try:
            capture(engine, args.entry, args.output)
        finally:
            engine.close()
