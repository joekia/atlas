// Added to a copy of today's pages for measuring them beside the Swift app (build-today.sh). Plays the pretend server's songs
// and opens what the user's name asks for: trial-<bar, now or alone>-<run>-<songs, with dots>[-frames].
"use strict";
(async () => {
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  for (const old of ["trial-state", "frames"]) localStorage.removeItem(old);
  while (document.readyState !== "complete" || !tauri) await wait(50);
  let session;
  while (!(session = await tauri.core.invoke("session").catch(() => null)) || !session.signed_in) await wait(200);
  const [, shows, run, ids, frames] = session.user.split("-");
  const songs = await Promise.all(ids.split(".").map((id) => tauri.core.invoke("song", { id: `s-${id}` })));
  await change(tauri.core.invoke("queue_play", { songs, at: 0, from: null }));
  // It opens on the map, which draws all the time. The Swift app's trial shows the library, so this one does too.
  if (shows !== "map") {
    while (!here || !shown) await wait(50);
    await go({ kind: "library" });
  }
  if (!["bar", "map"].includes(shows)) openNow();
  await wait(100);
  if (shows === "alone") byId("toggle-words").click();
  // Twice a second, whether the page is on show and the song goes: a line for each, with the time.
  let said = `${run}\n`;
  setInterval(() => {
    said += `${Date.now() / 1000} ${document.hidden ? 0 : 1} ${isGoing() ? 1 : 0} ${typeof flow === "object" && flow.drawn || 0}\n`;
    localStorage.setItem("trial-state", said);
  }, 500);
  if (!frames) return;
  // When each frame came, for 30 seconds, by the clock at the moment it was called: the Swift side counts the same way.
  await wait(6000);
  if (shows === "map") {
    localStorage.setItem("frames", JSON.stringify(await mapMoves()));
    return;
  }
  const came = [], from = performance.now();
  await new Promise((done) => requestAnimationFrame(function step() { const now = performance.now(); came.push(Math.round(now * 100) / 100); now - from < 30000 ? requestAnimationFrame(step) : done(); }));
  localStorage.setItem("frames", JSON.stringify(came));
})();
