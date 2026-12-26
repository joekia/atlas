// Added to a copy of today's pages for measuring them beside the Swift app (build-today.sh). Plays the pretend server's songs
// and opens what the user's name asks for: trial-bar, trial-now or trial-alone.
"use strict";
(async () => {
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  while (document.readyState !== "complete" || !tauri) await wait(50);
  let session;
  while (!(session = await tauri.core.invoke("session").catch(() => null)) || !session.signed_in) await wait(200);
  const songs = await Promise.all(["s-1", "s-2", "s-5", "s-3"].map((id) => tauri.core.invoke("song", { id })));
  await change(tauri.core.invoke("queue_play", { songs, at: 0, from: null }));
  const [, shows, frames] = session.user.split("-");
  if (shows !== "bar") openNow();
  await wait(100);
  if (shows === "alone") byId("toggle-words").click();
  // Just before the measuring: is this window on show, as the Mac sees it, and does it draw?
  await wait(4000);
  let drawn = 0, counts = true;
  requestAnimationFrame(function step() { drawn += 1; if (counts) requestAnimationFrame(step); });
  await wait(1000);
  counts = false;
  localStorage.setItem("trial-state", JSON.stringify({ on_show: !document.hidden, frames_in_a_second: drawn, playing: isGoing() }));
  if (!frames) return;
  // When each frame came, for 30 seconds, kept where it can be read after the app is closed.
  await wait(1000);
  const came = [], from = performance.now();
  await new Promise((done) => requestAnimationFrame(function step(now) { came.push(Math.round(now * 100) / 100); performance.now() - from < 30000 ? requestAnimationFrame(step) : done(); }));
  localStorage.setItem("frames", JSON.stringify(came));
})();
