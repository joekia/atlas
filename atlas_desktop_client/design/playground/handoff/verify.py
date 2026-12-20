"""Exercise the design brief in real time. Use the checkout or a packed HTML file."""

import argparse
from pathlib import Path

from playwright.sync_api import sync_playwright

from capture import ROOT, VIEWPORT


def check(browser, entry):
    page = browser.new_page(viewport=VIEWPORT, device_scale_factor=1, reduced_motion="no-preference")
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: errors.append(m.text[:160]) if m.type == "error" else None)
    page.on("request", lambda req: errors.append("Network request") if req.url.startswith(("http:", "https:")) else None)
    page.goto(entry.resolve().as_uri(), timeout=60000)
    run = page.evaluate

    def click(action, value="", scope=""):
        key = f'[data-value="{value}"]' if value else ""
        page.locator(f'{scope} [data-do="{action}"]{key}').filter(visible=True).first.click()

    run("document.fonts.ready")
    click("home-sample")
    click("expand")
    page.mouse.move(2, 2)
    page.wait_for_function("() => !document.querySelector('#status').classList.contains('visible')")
    page.wait_for_timeout(400)
    run("""() => {
      window.surface=document.querySelector('.sky canvas');
      window.mapFrame=mapFrames.get(surface);
    }""")
    assert run("surface.width===1440 && surface.height===900 && mapFrame.px.length===883")
    for reduced in (False, True):
        if reduced:
            page.emulate_media(reduced_motion="reduce")
            page.wait_for_function("() => mapFrame.still")
            page.wait_for_timeout(350)
        before = page.screenshot()
        page.wait_for_timeout(5000)
        assert (page.screenshot() == before) == reduced, "Unexpected motion after 5 seconds"

    click("plot", "7")
    assert run("mapFrame.morph===0")
    page.emulate_media(reduced_motion="no-preference")
    page.wait_for_function("() => !mapFrame.still")
    click("plot", "10")
    page.wait_for_function("() => mapFrame.morph>.45 && mapFrame.morph<.65", timeout=5000)
    assert run("surface===document.querySelector('.sky canvas')")
    page.wait_for_function("() => mapFrame.morph===1")
    x, y = run("""() => {
      const {px,py}=mapFrame;
      const i=px.findIndex((x,i)=>x>350 && x<540 && py[i]>200 && py[i]<370);
      return [px[i],py[i]];
    }""")
    page.mouse.click(x, y)
    page.wait_for_function("""() => {
      const {px,py}=mapFrame;
      return view.tag!==homeStar &&
        Math.abs(Math.atan2((py[view.tag]-450)/.4,px[view.tag]-835.2)+.97)<.00001;
    }""", timeout=6000)
    click("toggle", "wishlist")
    click("toggle", "ordered")
    page.wait_for_function("() => mapFrame.order===1 && view.wishlist")
    print("Passed 5-second motion and reduced-motion pairs, transition, pick, grid and wishlist")

    click("screen", "A5", ".scene-nav")
    row = page.locator(".record .song-row").nth(2)
    buttons = row.locator(".row-queue")
    page.mouse.move(0, 0)
    assert not buttons.is_visible()
    row.hover()
    assert buttons.is_visible()
    page.mouse.move(0, 0)
    row.locator("[data-do=track]").focus()
    assert buttons.is_visible()
    run("window.current=[player.track,player.playing,player.seconds,player.upNext.length]")
    row.locator("[data-do=song-next]").click()
    row.locator("[data-do=song-last]").click()
    assert run("""() => {
      const song=recordsByKey.get('rainbows').songs[2];
      return current[0]===player.track && current[1]===player.playing && current[2]===player.seconds &&
        player.upNext.length===current[3]+2 && player.upNext[0]===song && player.upNext.at(-1)===song;
    }""")
    click("screen", "songs", ".scene-nav")
    assert run("songPage(view).total===883")
    click("expand")
    click("sample")
    jump = page.locator("[data-song-jump]")
    assert run("songPage(view).total===4348")
    jump.select_option("43")
    assert page.locator(".song-table .number").last.inner_text() == "4348"
    page.locator("[data-song-query]").fill("Weird Fishes")
    assert page.locator(".song-table .song-row").count() > 0
    click("screen", "A2", ".scene-nav")
    click("plot", "7")
    page.wait_for_function("() => mapFrames.get(document.querySelector('canvas')).morph===0")
    click("screen", "songs", ".scene-nav")
    click("locate", scope=".song-table")
    assert run("""() => {
      const f=mapFrames.get(document.querySelector('.sky canvas'));
      return view.pair==='7' && f.px[view.tag]>=0 && f.px[view.tag]<f.cam.w &&
        f.py[view.tag]>=f.room.ceiling && f.py[view.tag]<=f.room.floor;
    }""")
    print("Passed album focus, hover, queue order, playback preservation, Songs, search and location")

    click("screen", "A2", ".scene-nav")
    click("expand")
    for count in (883, 4348):
        for mode in ("rings", "genres", "ordered"):
            measurements = run("""([count,mode])=>{
              const pair=mode==='genres'?'7':'10', ordered=mode==='ordered';
              view={...preset('A2',pair),ordered};
              setLibrary(count===883?homeSongs:sampleSongs);
              const f=mapFrames.get(document.querySelector('.sky canvas')), t=[];
              for (let n=0;n<100;n++) {
                const start=performance.now();
                f.advance(.016);
                f.draw();
                if (n>=10) t.push(performance.now()-start);
              }
              return t.sort((a,b)=>a-b);
            }""", [count, mode])
            mean = sum(measurements) / len(measurements)
            print(f"{count:4} {mode:7} mean {mean:.2f} ms, median {measurements[45]} ms, p95 {measurements[85]} ms")
            if count == 883:
                assert mean < 8, "Reference redraw over budget"
    if errors:
        raise RuntimeError(errors)
    print("No HTTP requests or browser errors")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--entry", type=Path, default=ROOT.parent / "index.html")
    args = parser.parse_args()
    with sync_playwright() as playwright:
        engine = playwright.webkit.launch()
        try:
            check(engine, args.entry)
        finally:
            engine.close()
