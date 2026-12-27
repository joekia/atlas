// The same moves of the map's camera in both apps, for 30 seconds: in, along, round, out and back, one after the other. Gives
// the moment each frame came, by the page's own clock.
"use strict";
async function mapMoves() {
  const map = document.querySelector("atlas-orbits"), f = map.frame, came = [], from = performance.now();
  const steps = [() => f.zoomBy(Math.log(6), 700, 300), () => f.panBy(200, 60), () => f.turnBy(0.6, 0.1), () => f.zoomBy(-Math.log(6), 700, 300), () => f.turnBy(-0.8, -0.1)];
  let turn = 0;
  const moves = setInterval(() => { steps[turn++ % steps.length](); map.paint(true); }, 900);
  await new Promise((done) => requestAnimationFrame(function step() { const now = performance.now(); came.push(Math.round(now * 100) / 100); now - from < 30000 ? requestAnimationFrame(step) : done(); }));
  clearInterval(moves);
  return came;
}
