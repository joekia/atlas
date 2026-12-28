'use strict';

/* The grain of the map, and the opening that is made of it.

   The grain is fine grey points in lanes along the orbits. It cannot be pressed and nothing moves it: not the
   hand, not the followed song. While music plays it runs along its lanes, faster than the songs. It is one
   table of numbers and one shader (or, with no WebGL2, far fewer points placed in JavaScript by the same
   rules), on a layer of its own that is clear where no grain is.

   The opening is the same grain as a river that flows across the window and parts round the letters ATLAS,
   with the cover's colours passing over it as light, before every grain bends round into its orbit. So the
   word, the river's timetable and the songs' ride on the current are here too: they are one thing with the
   grain's shader, and the ground (orbit-ground.js) and the look (orbit-look.js) only read them.

   OrbitGrain() gives the grain of one map. */
const OrbitGrain = (() => {
  const { TAU, clamp, clamp01, smooth, easeIO, lerp } = OrbitMap.util;
  const PI = Math.PI;

  /* ---- The numbers, in one place. Lengths are page dots. ---- */
  const GROUND = [10, 10, 10], BONE = [232, 231, 226];
  const GRAINS_GL = 200000, GRAINS_FLAT = 36000, FLAT_GAIN = 2.8;   // (without WebGL2 fewer grains, each that much brighter)
  const COPIES = 4, COPIES_FLAT = 2;  // from close by the grain is drawn up to this many times, so that the ground stays full
  // How many times it is drawn is counted for each picture: as often as puts no more points into the window
  // than the window holds at home, where the grain is drawn once (see `fits`). Every point in the window is
  // work for the graphics chip. The square of the zoom, as it was until Dec 25, 2026, put twice home's points
  // into the window at zoom 1.5 to 2: Joey found zooming in very laggy. FIT: what the count is made with.
  // And it is never sent more often than the zoom alone allows (`most`), wherever the camera is: at the disc's
  // edge and in its empty middle hardly a point of a copy is in the window, and a copy costs the chip its work
  // on every point all the same.
  const FIT = { n: 1600, aim: .97, step: 64, turn: .004, from: 1.2,
    most: zoom => zoom <= 1 ? 1 : zoom < 2.6 ? 1 + (zoom - 1) ** 1.7 : Math.min(COPIES, 3.22 + (zoom - 2.6) * .325) };
  // While the camera moves (it glides, or a hand drags the map or pinches it) only this share of the grain is
  // drawn: the grain streaks past then, and every point of it is work for the graphics chip. It thins out in
  // `goes` seconds and fills in again in `comes` seconds, from when the camera has only its last few dots to go
  // (`landing` in orbit-map.js): it is full again soon after the camera has come to rest. A hand that holds the
  // map still for `held` seconds with the button down is a camera at rest, too.
  const MOVING = { share: .6, goes: .12, comes: .5, held: .25 };
  const LEVELS = 120;               // lanes of the opening's river, from bank to bank
  const RIVER = 5.4;               // the river is brighter than the grain on the orbits: it is the whole picture then
  const BANKS = [.62, .11, .06];    // how wide the river is (in window heights), and how far its banks wander
  const FLOW = 0.03;                // how fast the grain runs past the songs (an angle a second, times the orbit's speed)
  const WORD = { box: [-.5, -.3, 1.2, .6], tw: 960, th: 480, unit: 800, part: .55, bow: 110, wake: 150, trail: 110 };   // the word, as a field for the grain
  // At home the grain is calm: where grain lies on grain it never gets brighter than `cap` (1: white), and one
  // grain alone never brighter than `one`. No song is drawn fainter than LEAST (orbit-look.js). So the dimmest
  // song is brighter than the brightest grain.
  const CALM = { cap: .28, one: .21 };
  const T = {                       // the opening, as shares of its length
    rush: .26,                      // the grain is in
    catch0: .16, catchSpan: .24,    // songs catch on the letters, left to right
    light: [.2, .68],               // the cover's colours pass
    go: .56,                        // the letters let go, and the ground begins to rise
  };
  const SECONDS = 3.6;              // how long the opening takes
  const CHROME = .8;                // from here the header, the bar, the frame and its scales come in
  const approach = (v, to, step) => v < to ? Math.min(to, v + step) : Math.max(to, v - step);
  const ease3 = t => 1 - (1 - t) * (1 - t) * (1 - t);
  // numbers by chance, the same ones every time (a counter that is stirred: it never runs in a short circle)
  const dice = seed => () => { let t = (seed = (seed + 0x6D2B79F5) | 0); t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const frac = x => x - Math.floor(x);
  const hash = k => { k = Math.imul(k ^ 0x9e3779b9, 0x85ebca6b); k ^= k >>> 13; k = Math.imul(k, 0xc2b2ae35); return ((k ^ (k >>> 16)) >>> 0) / 4294967296; };

  /* ---- The grain: a table of twelve numbers a grain. Four for its place on the orbits (its orbit, its orbit in
     order by year, its angle, one to spare), four for its place in the sound cloud (x, y, z, and one number that holds both the
     genre of its song, as the whole part, and when it leaves for the other view, as the rest), four of its own
     (a number by chance, its place across the opening's river, its rank, its brightness). A grain is made
     next to a song picked by chance, so there is grain where the music is: a decade's band is as dense as it has
     songs, and a year with many songs is a denser lane in it.
     An orbit is not kept as a radius but as a share: "this grain is the q-th of all, counted from the middle
     outward" (0 to 1). `quant` is the list that says at which radius the q-th grain lies. That way round, the
     grain can be brought to where the camera looks without losing the library's shape (see `fold` in the shader).
     The table is made a part at a time (`more`), over the first pictures: the map's first picture does not
     wait for all of it. It is in order of rank, so any first part of it is a fair share of the whole. It hangs
     on the songs alone, so it is made once for a library and kept with its layout. ---- */
  const QSIDE = 128, QN = QSIDE * QSIDE;
  function makeGrain(f, n) {
    const { ar, ar2, aa, gx, gy, gz } = f.lay, N = f.N, all = new Float32Array(n * 12);
    const rnd = dice(20261223);
    const bell = () => (rnd() + rnd() - 1) * 1.2;                         // more in the middle than at the ends, -1.2 to 1.2
    // Fine lanes inside wider ones, like the rings of a planet: some thin, some full, some drawn tight.
    const LANE = .0046, BAND = .017, lanes = Math.ceil(1.1 / LANE);
    const laneKeep = Float32Array.from({ length: lanes }, (_, l) => (.1 + .9 * hash(l)) * (.4 + .6 * hash(Math.floor(l * LANE / BAND) + 911)));
    const laneTight = Float32Array.from({ length: lanes }, (_, l) => hash(l + 7717)), laneOff = Float32Array.from({ length: lanes }, (_, l) => (hash(l + 31) - .5) * .5);
    // The opening's river, from bank to bank: most of its lanes are loose and lie over each other, and one in
    // six is a finer thread. Whole reaches of it are fuller or thinner than the next.
    const levelKeep = Float32Array.from({ length: LEVELS }, (_, l) => (.3 + .7 * hash(l + 40507)) * (.45 + .55 * hash(Math.floor(l / LEVELS * 17) + 99)));
    const levelTight = Float32Array.from({ length: LEVELS }, (_, l) => hash(l + 1213) < .16 ? .12 + .3 * hash(l + 77) : 1.6);
    // One grain's orbit, by the dice given: beside a song picked by chance, drawn into its lane. Leaves the song
    // in oP, the radius in oR, the radius in order by year in oR2, and whether it is one of the tight ones in oDrawn.
    let oP = 0, oR = 0, oR2 = 0, oDrawn = false;
    const orbit = rnd => {
      for (;;) {
        oP = Math.floor(rnd() * N);
        const r = ar[oP] + (rnd() - .5) * .012, lane = Math.floor(r / LANE);
        if (rnd() > laneKeep[lane]) continue;
        // half the grain is drawn tight, into ringlets a dot or two wide; the rest lies loose between them
        oDrawn = rnd() < .55;
        const tight = oDrawn ? .06 + .2 * laneTight[lane] : .55 + .45 * laneTight[lane];
        oR = (lane + .5 + laneOff[lane] + (r / LANE - lane - .5) * tight) * LANE;
        oR2 = ar2[oP] + (rnd() + rnd() - 1) * .0024;                       // in order by year: a thin lane on the year's orbit
        return;
      }
    };
    // Where the q-th grain lies: worked out from a sample of orbits, put in order. `share` gives the q of a
    // radius, `radius` the radius of a q; one undoes the other exactly.
    const sample = dice(977), loose = new Float32Array(QN), byYear = new Float32Array(QN), quant = new Float32Array(QN * 2);
    for (let k = 0; k < QN; k++) { orbit(sample); loose[k] = oR; byYear[k] = oR2; }
    loose.sort(); byYear.sort();
    for (let k = 0; k < QN; k++) { quant[k * 2] = loose[k]; quant[k * 2 + 1] = byYear[k]; }
    const share = (list, v) => {
      if (!(v > list[0])) return 0;
      if (v >= list[QN - 1]) return 1;
      let lo = 0, hi = QN - 1;
      while (hi - lo > 1) { const mid = (lo + hi) >> 1; if (list[mid] <= v) lo = mid; else hi = mid; }
      return (lo + (list[hi] > list[lo] ? (v - list[lo]) / (list[hi] - list[lo]) : 0)) / (QN - 1);
    };
    const radius = (list, q) => { const x = clamp01(q) * (QN - 1), i = Math.floor(x), j = Math.min(QN - 1, i + 1); return list[i] + (list[j] - list[i]) * (x - i); };
    const table = { n, made: 0, all, quant, loose, byYear, share, radius };
    table.more = count => {
      const to = Math.min(n, table.made + count);
      for (let g = table.made; g < to; g++) {
        orbit(rnd);
        const p = oP, drawn = oDrawn, at = g * 12;
        all[at] = share(loose, oR);
        all[at + 1] = share(byYear, oR2);
        all[at + 2] = aa[p] + (rnd() - .5) * .8;
        const wide = rnd() < .3 ? .1 : .042;
        const x = gx[p] + bell() * wide, y = gy[p] + bell() * wide, z = gz[p] + bell() * wide;
        all[at + 4] = x; all[at + 5] = y; all[at + 6] = z;
        // its song's genre, and when it leaves for the other view (as its songs do)
        all[at + 7] = f.slot[p] + Math.min(.999, clamp01(.7 * Math.min(1, Math.hypot(x, z) / 1.3) + .3 * rnd()));
        let h = rnd(), level = Math.floor(h * LEVELS);
        while (rnd() > levelKeep[level]) { h = rnd(); level = Math.floor(h * LEVELS); }
        all[at + 8] = rnd();
        all[at + 9] = clamp01((level + .5 + (h * LEVELS - level - .5) * levelTight[level]) / LEVELS);
        all[at + 10] = g / n;                                               // its rank: the first are shown from far away too
        all[at + 11] = (.1 + .24 * rnd()) * (drawn ? .55 : 1);              // how bright: all are faint, and fainter where they lie on each other
      }
      const from = table.made;
      table.made = to;
      return from;
    };
    return table;
  }

  /* ---- The word, as a field the grain can read. The letters are drawn as in the opening of the ATLAS web
     page, on a strip `unit` dots wide and as high as the river is wide. For every place of the strip it
     says: is this a letter; how thin is the grain here (the streamers behind a letter); how far a lane of the
     river that would pass here has stepped up or down, out of the letters' way; and how close the lanes lie here.
     That step is worked out as water would do it. A letter takes up a part of the room (`part`), and so does
     the water before it (the bow) and behind it (the wake, which closes slowly). In every column of the strip
     the lanes share out the room that is left, from the top down. So they part before the word, lie closer
     together past it, never cross and never pile up, and close again behind it.
     Kept as floats for the 2D ground and as a picture (r: letter, g: streamers, b: one over how close the
     lanes lie, a: the step) for the shader.
     Also gives places on the letters' edges for the songs, and the letters as a dark picture. ---- */
  const FACE = '"Agency FB", "Arial Narrow", "Roboto Condensed", sans-serif';
  // The wordmark's own face is asked for as soon as this file is read, well before the library has come: a
  // canvas draws in another face until its own has been read. (`faceRead` stays false if it cannot be read.)
  let faceRead = false;
  document.fonts.load('700 100px "Agency FB"').then(() => { faceRead = true; }, () => {});
  function makeWord(n) {
    const { tw, th, unit } = WORD, cv = document.createElement("canvas"), face = FACE;
    cv.width = tw; cv.height = th;
    const x = cv.getContext("2d", { willReadFrequently: true });
    let fs = 400 * unit / 1400;
    x.font = `700 ${fs}px ${face}`;
    try { x.letterSpacing = (16 * unit / 1400) + "px"; } catch (e) { /* drawn unspaced */ }
    const w = x.measureText("ATLAS").width;
    if (w > unit * .94) { fs = Math.floor(fs * unit * .94 / w); x.font = `700 ${fs}px ${face}`; }
    x.fillStyle = "#fff"; x.textAlign = "center"; x.textBaseline = "alphabetic";
    x.fillText("ATLAS", -WORD.box[0] * unit + 8 * unit / 1400, th / 2 + fs * .36);
    const d = x.getImageData(0, 0, tw, th).data, M = tw * th;
    // (the same letters in the ground's colour, kept as a picture: the 2D ground lays them over the cover's wash)
    x.globalCompositeOperation = "source-in"; x.fillStyle = `rgb(${GROUND.join(",")})`; x.fillRect(0, 0, tw, th);
    const mask = new Float32Array(M), wake = new Float32Array(M), taken = new Float32Array(M), spare = new Float32Array(M), step = new Float32Array(M), loose = new Float32Array(M);
    for (let i = 0; i < M; i++) mask[i] = d[i * 4 + 3] / 255;
    // Row by row, along the current. `wake`: behind each letter the grain is thin and calm, and comes back.
    // Each row has a strength and a length of its own (most faint and short, a few dark and long), so a wake
    // is streamers, not a shadow. `taken`: how much of the room is taken up, by a letter, its bow or its wake.
    const closes = Math.exp(-1 / WORD.wake);
    for (let y = 0; y < th; y++) {
      const row = y >> 1, much = .3 + .7 * Math.pow(hash(row + 523), 1.6);
      const decay = Math.exp(-1 / (WORD.trail * (.3 + 2.2 * Math.pow(hash(row + 17), 2.4))));
      let run = 0, behind = 0, before = 0;
      for (let xx = 0; xx < tw; xx++) {
        const i = y * tw + xx;
        run = Math.max(mask[i], run * decay);
        wake[i] = Math.max(0, much * run - mask[i]) * smooth(tw - 2, tw - 90, xx);
        taken[i] = behind = Math.max(mask[i], behind * closes);
      }
      for (let xx = tw - 1; xx >= 0; xx--) {
        const i = y * tw + xx;
        before = Math.max(mask[i], before - 1 / WORD.bow);
        taken[i] = Math.max(taken[i], before * before * (3 - 2 * before)) * smooth(tw - 2, tw - 90, xx);
      }
    }
    // made soft, across and down
    const blur = (from, to, lines, length, line, step, r) => {
      const share = 1 / (2 * r + 1);
      for (let l = 0; l < lines; l++) {
        const start = l * line, at = i => i < 0 || i >= length ? 0 : from[start + i * step];
        let sum = 0;
        for (let i = 0; i < r; i++) sum += at(i);
        for (let i = 0; i < length; i++) { sum += at(i + r) - at(i - r - 1); to[start + i * step] = sum * share; }
      }
    };
    blur(wake, spare, th, tw, tw, 1, 4); wake.set(spare);
    for (let pass = 0; pass < 2; pass++) { blur(taken, spare, th, tw, tw, 1, 6); blur(spare, taken, tw, th, 1, tw, 9); }
    // Column by column, the lanes share out the room. Where none is taken a lane stays where it is. The lanes
    // that a letter crowds out go to the room beside it, most of them near the letter and none at the strip's
    // top and foot (`near`), so the river's banks stay where they are.
    const lanes = new Float32Array(th), sum = new Float32Array(th + 1), near = Float32Array.from({ length: th }, (_, y) => 1 - smooth(.6, 1, Math.abs((y + .5) / th * 2 - 1)));
    let most = 1e-6;
    for (let xx = 0; xx < tw; xx++) {
      let out = 0, room = 0;
      for (let y = 0; y < th; y++) { const free = 1 - WORD.part * taken[y * tw + xx]; out += 1 - free; room += free * near[y]; lanes[y] = free; }
      const more = out / Math.max(room, 1e-6);
      for (let y = 0; y < th; y++) {
        const close = lanes[y] * (1 + more * near[y]);        // lanes to the dot here; 1 where nothing is in the way
        sum[y + 1] = sum[y] + close;
        loose[y * tw + xx] = Math.min(1, 1 / close);
      }
      for (let y0 = 0, y = 0; y0 < th; y0++) {
        const want = y0 + .5;                               // this lane has that many lanes above it
        while (y < th - 1 && sum[y + 1] < want) y++;
        const by = y + (want - sum[y]) / (sum[y + 1] - sum[y]) - .5 - y0;
        step[y0 * tw + xx] = by;
        most = Math.max(most, Math.abs(by));
      }
    }
    const bytes = new Uint8Array(M * 4);
    for (let i = 0; i < M; i++) {
      bytes[i * 4] = Math.round(mask[i] * 255); bytes[i * 4 + 1] = Math.round(wake[i] * 255);
      bytes[i * 4 + 2] = Math.round(loose[i] * 255); bytes[i * 4 + 3] = Math.round(step[i] / most * 127) + 128;
    }
    // the letters' edges: dots inside a letter with the outside two dots away
    const edges = [];
    for (let y = 2; y < th - 2; y++) for (let xx = 2; xx < tw - 2; xx++) {
      const i = y * tw + xx;
      if (mask[i] > .5 && (mask[i - 2] <= .5 || mask[i + 2] <= .5 || mask[i - 2 * tw] <= .5 || mask[i + 2 * tw] <= .5)) edges.push(xx, y);
    }
    const rnd = dice(4242);
    const sp = { x: new Float32Array(n), y: new Float32Array(n), d: new Float32Array(n), ph: new Float32Array(n), lane: new Float32Array(n) };
    const m = edges.length / 2, x0 = -WORD.box[0] * unit;
    let lo = tw, hi = 0;
    for (let k = 0; k < m; k++) { lo = Math.min(lo, edges[k * 2]); hi = Math.max(hi, edges[k * 2]); }
    for (let i = 0; i < n; i++) {
      const j = Math.floor(rnd() * m) * 2, ex = m ? edges[j] + rnd() - .5 : x0 + (rnd() - .5) * 400, ey = m ? edges[j + 1] + rnd() - .5 : th / 2;
      sp.x[i] = (ex - x0) / unit; sp.y[i] = (ey - th / 2) / unit;
      sp.d[i] = m ? (ex - lo) / Math.max(1, hi - lo) : rnd(); sp.ph[i] = rnd(); sp.lane[i] = .3 + .4 * rnd();
    }
    // (`own`: the letters are in the wordmark's own face, not in the one that stands in until it is read)
    return { mask, wake, step, loose, most, bytes, sp, dark: cv, own: faceRead };
  }
  // where the word stands in the window: its middle and the width of its strip
  const wordAt = f => [f.W / 2, f.H * .47, Math.min(f.W * .84, 1500)];
  // the letter (0 to 1) at a place of the window, for the songs riding in
  function letterAt(word, X, Y, place) {
    const { tw, th, unit, box } = WORD;
    const u = Math.round(((X - place[0]) / place[2] - box[0]) * unit), v = Math.round(((Y - place[1]) / place[2] - box[1]) * unit);
    return u < 0 || v < 0 || u >= tw || v >= th ? 0 : word.mask[v * tw + u];
  }

  /* ---- The grain's shader. Every grain is one point; where it is comes from the
     table and these few numbers. The layer is clear where no grain is: each point is given as light and as how
     much of the ground it covers, so that it lies on the ground under it. ---- */
  const g3 = v => v.toFixed(3), BOX = WORD.box.map(g3);
  const VERT = `#version 300 es
precision highp float;
layout(location=0) in vec4 aRing;   // orbit: which of all the grain it is from the middle outward (0 to 1), the same in order by year, its angle
layout(location=1) in vec4 aSky;    // sound cloud: x, y, z; then its genre (the whole part) and when it leaves for the other view (the rest)
layout(location=2) in vec4 aOwn;    // a number of its own, its place across the opening's river, its rank, its brightness
uniform vec4 uWin;      // window width and height (page dots), screen dots per page dot, how many of the grains show
uniform vec4 uDisc;     // rings: middle x, y, radius, focal length
uniform vec4 uTilt;     // rings: sine and cosine of the tilt, how far the system is turned, how far in order by year
uniform vec4 uSky;      // genres: middle x, y, radius, focal length
uniform vec4 uTurn;     // genres: cosine and sine of the turn, of the tilt
uniform vec4 uClock;    // angle the current has run, clock of the curl, rings (1) or genres (0), brightness
uniform vec4 uView;     // the part of the disc that is in the window: its middle (x, z) and radius, in disc radii, and the angle of its middle
uniform vec4 uSpan;     // the orbits that are in the window, as shares of all the grain: middle and half width, and the same in order by year
uniform vec4 uFilter;   // the genre that is shown alone, how much the rest steps back, how many times the grain is drawn, and which of those times this call begins with
uniform vec4 uCalm;     // the most one grain alone may shine, one over the most grain on grain may (CALM), how far the map is cut to the frame
uniform vec4 uFrame;    // the frame: left, top, right, bottom (page dots)
uniform vec4 uOpen;     // the opening: how far, how much the letters hold, how far the current has run, how far it has come in
uniform vec4 uWord;     // the word: middle x, y, width of its strip, the longest step out of a letter's way
uniform vec4 uLight;    // the cover's colours: middle x, width, how much, how far the unlit grain steps back
uniform sampler2D uWordTex, uCoverTex;
uniform sampler2D uQuant;           // at which radius the q-th grain lies (r), and in order by year (g): ${QSIDE} by ${QSIDE} numbers, row after row
out vec4 vCol;
const float PI = 3.14159265, TAU = 6.2831853;
const vec3 BONE = vec3(${BONE.map(v => (v / 255).toFixed(4)).join(",")});

float easeIO(float t) { return t < .5 ? 4. * t * t * t : 1. - pow(-2. * t + 2., 3.) / 2.; }
float chance(float n) { return fract(sin(n) * 47453.5453); }
vec2 radius(float q) {
  float x = clamp(q, 0., 1.) * ${QN - 1}., i = floor(x);
  int a = int(i), b = min(a + 1, ${QN - 1});
  return mix(texelFetch(uQuant, ivec2(a % ${QSIDE}, a / ${QSIDE}), 0).rg, texelFetch(uQuant, ivec2(b % ${QSIDE}, b / ${QSIDE}), 0).rg, x - i);
}
// From close by only a part of the disc is in the window, and most of the grain would lie outside it. So the
// grain is brought to where the camera looks, in two steps, and both keep the library's shape.
// First across the orbits: only some of them are in the window, a span of q. All the grain is folded into that
// span (in two, in four, up to sixteen, as far as the span allows). As q counts grain and not distance, a lane
// that had twice the grain of the next still has twice: the lanes stay the library's, there are only more grains
// in each. A grain that a fold moves comes in faintly, each in its own time. Changes q, and gives how much of
// the grain is there yet.
float foldAcross(inout float q, vec2 span, float own) {
  float L = log2(.5 / (span.y * 1.25 + .004)) - .5 * own;
  float there = 1., w = .5;
  for (int j = 1; j <= 4; j++) {
    if (L <= float(j)) break;
    float rel = mod(q - span.x + w, 2. * w) - w;       // from the middle of the span it lies in before this fold
    if (abs(rel) > .5 * w) { rel -= sign(rel) * w; there *= smoothstep(float(j), float(j) + .4, L); }
    q = span.x + rel; w *= .5;
  }
  q = fract(q);
  return there;
}
// Then along the orbit: only an arc of it is in the window, and the grain of the rest of the orbit is folded
// into that arc in the same way. Changes ang, and gives how much of the grain is there yet.
float fold(inout float ang, float r, float own) {
  float d = length(uView.xy), cosH = (r * r + d * d - uView.z * uView.z) / (2. * r * d + 1e-5);
  if (cosH <= -1.) return 1.;                          // all of this orbit is in the window
  float L = log2(PI / (acos(min(cosH, 1.)) * 1.3 + .03)) - .5 * own;
  float there = 1., w = PI;
  for (int j = 1; j <= 4; j++) {
    if (L <= float(j)) break;
    float rel = mod(ang - uView.w + w, 2. * w) - w;    // from the middle of the arc it lies on before this fold
    if (abs(rel) > .5 * w) { rel -= sign(rel) * w; there *= smoothstep(float(j), float(j) + .4, L); }
    ang = uView.w + rel; w *= .5;
  }
  return there;
}
vec2 wordUV(vec2 s) { return ((s - uWord.xy) / uWord.z - vec2(${BOX[0]}, ${BOX[1]})) / vec2(${BOX[2]}, ${BOX[3]}); }

void main() {
  float W = uWin.x, H = uWin.y, rank = aOwn.z;
  // From close by the grain is drawn again, further round its orbit. The last of those times only a share of it
  // is drawn, the grains of the lowest rank: a copy comes in grain by grain, not all of it faintly.
  float copy = float(gl_InstanceID) + uFilter.w, first = step(copy, 0.);
  float most = uWin.w * clamp(uFilter.z - copy, 0., 1.);
  float show = 1. - smoothstep(most - .08, most, rank);
  if (show <= 0.) { gl_Position = vec4(2., 2., 2., 1.); gl_PointSize = 1.; vCol = vec4(0.); return; }
  float m = uClock.z, genre = floor(aSky.w), leave = aSky.w - genre;
  float eM = m <= 0. ? 0. : m >= 1. ? 1. : easeIO(clamp((m - leave * .42) / .58, 0., 1.));
  vec2 p = vec2(0.); float a = 0., own2 = fract(aOwn.x * 31.7);

  if (eM > 0.) {            // on the orbits (as pSys in orbit-map.js)
    float RS = uDisc.z, FA = uDisc.w;
    float qa = aRing.x, qb = aRing.y;
    float there = mix(foldAcross(qa, uSpan.xy, own2), foldAcross(qb, uSpan.zw, own2), uTilt.w);
    float r = mix(radius(qa).r, radius(qb).g, uTilt.w);
    float ang = aRing.z + copy * 2.39996 + uTilt.z + uClock.x * min(9., pow(max(.08, r), -1.5));    // inner orbits are faster, as the songs' are
    there *= fold(ang, r, aOwn.x);
    float x = cos(ang) * r * RS, z = sin(ang) * r * RS, z2 = z * uTilt.y;
    float s = FA / (FA - min(z2, FA * .79));
    p = vec2(uDisc.x + x * s, uDisc.y + z * uTilt.x * s);
    a = z2 > FA * .8 ? 0. : (.5 + .5 * smoothstep(-RS, RS * .4, z2)) * there;
  }
  if (eM < 1.) {            // in the sound cloud (as pGal), drifting on a slow curl
    float RG = uSky.z, FG = uSky.w, c = uClock.y, ph = aOwn.x * TAU;
    vec3 q = aSky.xyz;
    q += .028 * vec3(sin(q.y * 7. + q.z * 5. + c * .9 + ph * .3), .7 * sin(q.x * 6. - q.z * 4. + c * .7 + ph * .2), cos(q.x * 5. + q.y * 8. + c * .8 + ph * .25));
    q *= RG;
    float x1 = q.x * uTurn.x - q.z * uTurn.y, z1 = q.x * uTurn.y + q.z * uTurn.x;
    float y1 = q.y * uTurn.z - z1 * uTurn.w, z2 = q.y * uTurn.w + z1 * uTurn.z;
    float s = FG / (FG - min(z2, FG * .9));
    vec2 pG = vec2(uSky.x + x1 * s, uSky.y - y1 * s);
    float aG = z2 >= FG * .9 ? 0. : (.55 + .45 * smoothstep(-RG, RG * .6, z2)) * first;
    vec2 d = p - pG; float k = sin(PI * eM) * .2;        // the way between the two is a curve, as the songs' is
    p = eM > 0. ? pG + d * eM + vec2(-d.y, d.x) * k : pG;
    a = mix(aG, a, eM);
  }

  vec3 col = BONE; float glow = 1.;
  if (uOpen.x < 1.) {       // the opening: a river through the middle of the window, with the word standing in it
    float h = aOwn.y, dd = h - .5, lane = floor(h * ${LEVELS}.), side = step(0., dd);
    float luck = chance(rank * 5113.7 + aOwn.x * 77.7), luck2 = chance(rank * 3371.3 + 1.7);   // two numbers by chance that say nothing of where it is
    float xr = fract(aOwn.x + uOpen.z * (.75 + .5 * chance(lane * 91.3458))) * (W + 160.) - 80.;   // each lane at its own pace
    // its two banks wander, each its own way: the river is wider here and narrower there
    float wide = ${BANKS[0]} + ${BANKS[1]} * sin(xr * .0041 - uOpen.z * 5. + 2.4 * side) + ${BANKS[2]} * sin(xr * .0093 - uOpen.z * 8. + 1. + 3. * side);
    float y0 = H * (.47 + dd * wide);
    // toward the banks the grain thins out to black: fewer grains, and fainter
    float bank = 1. - smoothstep(.17, .5, abs(dd));
    float aS = ${RIVER.toFixed(2)} * (.4 + .6 * bank) * step(luck, bank * bank) * first;
    // along a lane the grain comes in stretches, fuller and thinner: strokes, not rows
    aS *= .3 + .7 * smoothstep(-.35, .45, sin(aOwn.x * TAU * floor(3. + 5. * chance(lane * 7.31)) + lane * 13.7));
    // it comes in from the left as one front, each lane a little before or behind the next, and thin at its
    // front for a long way: the word is found letter by letter
    float lead = mix(.5 + .5 * sin(h * 7.3 + 1.) * cos(h * 17.1), chance(lane * 37.719), .6);
    float come = clamp((uOpen.w - .12 * (1. - lead)) / .88, 0., 1.);
    come = 1. - (1. - come) * (1. - come);
    aS *= smoothstep(0., 520., -120. + (W + 740.) * come - xr);
    // its lanes wander a little, all together, as a river's do
    vec2 s = vec2(xr, y0 + H / 900. * (20. * sin(xr * .0058 + y0 * .013 + uOpen.z * 7.) + 11. * sin(xr * .0027 - y0 * .0085 - uOpen.z * 4. + 2.)));
    // and step up or down, out of the letters' way (see makeWord): the river parts before the word and closes
    // behind it. Each grain a little more or less, so that no lane is a drawn line.
    s.y += (textureLod(uWordTex, wordUV(s), 0.).a * 255. - 128.) / 127. * uWord.w * uOpen.y * (.88 + .24 * luck2);
    // no grain on a letter, and less in the streamers behind it. Where the lanes lie closer, each grain is
    // fainter by most of that: the river bends round the word, it does not draw a line round it
    vec4 t = textureLod(uWordTex, wordUV(s), 0.);
    aS *= (1. - smoothstep(.2, .55, t.r) * uOpen.y) * (1. - .88 * t.g * uOpen.y) * mix(1., t.b, .7 * uOpen.y);
    float q = .7 * clamp(xr / W, 0., 1.) + .3 * h;
    float e = easeIO(clamp((uOpen.x - ${T.go.toFixed(2)} - .16 * q) / .26, 0., 1.));
    // the cover's colours, as light through the dust; the dust that is not lit steps back while it passes
    float b = (s.x - uLight.x) / uLight.y + .5;
    float lit = smoothstep(0., .42, b) * (1. - smoothstep(.58, 1., b)) * uLight.z * (1. - e);
    col = mix(col, textureLod(uCoverTex, vec2(b, s.y / H), 0.).rgb, min(1., lit * 1.15));
    glow = 1. - uLight.w * (1. - e) + 1.5 * lit;
    vec2 d = p - s;
    p = s + d * e + vec2(-d.y, d.x) * sin(PI * e) * .22;            // and bends round into its orbit
    a = mix(aS, a, e);
  }

  // with one genre shown alone, the grain of the others steps back and its own comes forward
  a *= mix(1., abs(genre - uFilter.x) < .5 ? 1.5 : .14, uFilter.y);
  float big = step(.38, fract(rank * 91.7));                          // on a sharp screen some are one page dot, some one screen dot
  gl_PointSize = mix(1., uWin.z, big);
  // how bright: one grain alone has a ceiling. And the map is inside the frame only: outside it there is no
  // grain (in the opening the river fills the window, and what is outside goes as the frame comes in)
  float inside = step(uFrame.x, p.x) * step(p.x, uFrame.z) * step(uFrame.y, p.y) * step(p.y, uFrame.w);
  a = min(a * aOwn.w * uClock.w * glow, uCalm.x) * show * mix(1., inside, uCalm.z);
  a *= (1. + .5 * (1. - big) * step(1.5, uWin.z)) * uCalm.y;
  vCol = vec4(col * a, a);
  gl_Position = vec4(p.x / W * 2. - 1., 1. - p.y / H * 2., 0., 1.);
}`;
  const FRAG = `#version 300 es
precision mediump float;
in vec4 vCol; out vec4 o;
void main() { o = vCol; }`;

  function makeProgram(g) {
    const p = g.createProgram(), parts = [];
    for (const [kind, words] of [[g.VERTEX_SHADER, VERT], [g.FRAGMENT_SHADER, FRAG]]) {
      const part = g.createShader(kind);
      g.shaderSource(part, words); g.compileShader(part);
      if (!g.getShaderParameter(part, g.COMPILE_STATUS)) { note(`map: a part of the grain's shader was refused. ${g.getShaderInfoLog(part)}`); return null; }
      g.attachShader(p, part);
      parts.push(part);
    }
    g.linkProgram(p);
    // (linked, the program needs its parts no more: the context is kept for the next visit, and they would pile up)
    for (const part of parts) g.deleteShader(part);
    if (!g.getProgramParameter(p, g.LINK_STATUS)) { note(`map: the grain's shader was refused. ${g.getProgramInfoLog(p)}`); return null; }
    const at = new Map();
    return { p, at: name => { if (!at.has(name)) at.set(name, g.getUniformLocation(p, name)); return at.get(name); } };
  }
  function texture(g, unit, w, h, bytes) {
    const t = g.createTexture();
    g.activeTexture(g.TEXTURE0 + unit); g.bindTexture(g.TEXTURE_2D, t);
    g.pixelStorei(g.UNPACK_ALIGNMENT, 1);
    g.texImage2D(g.TEXTURE_2D, 0, g.RGBA, w, h, 0, g.RGBA, g.UNSIGNED_BYTE, bytes);
    for (const [k, v] of [[g.TEXTURE_MIN_FILTER, g.LINEAR], [g.TEXTURE_MAG_FILTER, g.LINEAR], [g.TEXTURE_WRAP_S, g.CLAMP_TO_EDGE], [g.TEXTURE_WRAP_T, g.CLAMP_TO_EDGE]]) g.texParameteri(g.TEXTURE_2D, k, v);
    return t;
  }

  const CV = 6;                                // the cover as CV by CV colours, for the light that passes in the opening
  const toHsv = (r, g, b) => {
    const hi = Math.max(r, g, b), d = hi - Math.min(r, g, b);
    const h = !d ? 0 : hi === r ? ((g - b) / d + 6) % 6 : hi === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return [h, hi ? d / hi : 0, hi / 255];
  };
  const fromHsv = (h, s, v) => [5, 3, 1].map(n => { const k = (n + h) % 6; return 255 * v * (1 - s * Math.max(0, Math.min(k, 4 - k, 1))); });

  const make = () => {
    /* ---- What the grain keeps between pictures ----
       Its layer (`gl`: drawn with WebGL2; `flat`: the 2D layer where there is none), its table and what the
       graphics chip has of it, and for the opening the word and the cover's colours (`wash`: CV by CV of them,
       on their way to `washTo`). */
    let env = null, layer = null, gl = null, flat = null, grain = null, prog = null, vao = null, buf = null, sent = 0;
    let texWord = null, texCover = null, texQuant = null, wordUp = false;
    let word = null, spots = null, wash = null, washTo = null, washOf = -2, washFrom = null, washTurn = 0;
    // S: the grain's own numbers as they are now.
    const S = {
      rate: 0, flow: 0,               // how fast the current runs now (0 to 1), and how far it has run
      fg: -1, fk: 0,                  // the genre that is shown alone, and how far the rest of the grain has stepped back
      share: 1, copies: COPIES,       // the share of the grain that is drawn, and how often from close by (see `guard`)
      move: 0,                        // how far the grain has thinned out because the camera moves (0: at rest, 1: all the way)
      sent: 0,                        // how many points the last picture of the grain was made of
      U: null,
    };

    /* The part of the disc that is in the window, for `fold`: the window's four corners are taken back to the
       disc, and a round is laid about them. With the horizon in the window, all of the disc counts as seen.
       Reads the window and the disc out of `U` and writes there what is seen of the disc. */
    const corners = new Float64Array(8);
    function seen(U) {
      let vx = 0, vz = 0, vr = 9;
      for (let k = 0; k < 4; k++) {
        const X = k === 1 || k === 2 ? U.W : 0, Y = k > 1 ? U.H : 0, v = Y - U.cyA, den = U.sA * U.FA + v * U.cA;
        if (den < U.FA * .04) { vr = -1; break; }
        const z = v * U.FA / den, x = (X - U.cxA) * (U.FA - z * U.cA) / U.FA;
        corners[k * 2] = x / U.RS; corners[k * 2 + 1] = z / U.RS; vx += x / U.RS / 4; vz += z / U.RS / 4;
      }
      if (vr > 0) { vr = 0; for (let k = 0; k < 4; k++) vr = Math.max(vr, Math.hypot(corners[k * 2] - vx, corners[k * 2 + 1] - vz) * 1.06); }
      else { vx = vz = 0; vr = 9; }
      U.vx = vx; U.vz = vz; U.vr = vr; U.va = Math.atan2(vz, vx);
      // and the orbits that cross the window, from the nearest to the middle of the disc to the furthest, as
      // shares of all the grain (for `foldAcross`)
      let near = 0, most = 9;
      if (vr < 9) {
        let inside = 0;
        near = 9; most = 0;
        for (let k = 0; k < 4; k++) {
          const ax = corners[k * 2], az = corners[k * 2 + 1], ex = corners[(k * 2 + 2) % 8] - ax, ez = corners[(k * 2 + 3) % 8] - az;
          const along = clamp01(-(ax * ex + az * ez) / (ex * ex + ez * ez + 1e-9));
          near = Math.min(near, Math.hypot(ax + ex * along, az + ez * along)); most = Math.max(most, Math.hypot(ax, az));
          inside += ax * ez - az * ex > 0 ? 1 : -1;
        }
        if (Math.abs(inside) === 4) near = 0;            // the middle of the disc is in the window
      }
      const spanOf = list => { const a = grain.share(list, near * .97), b = grain.share(list, most * 1.03); return [(a + b) / 2, (b - a) / 2]; };
      [U.qa, U.qaw] = spanOf(grain.loose); [U.qb, U.qbw] = spanOf(grain.byYear);
    }

    /* How many times the grain is drawn for this picture: 1 to COPIES, a number with a rest (the last time only
       that share of the grain). The first FIT.n grains of the table are placed as the shader places them, time
       after time, and those that land in the window are counted, until they are as many as the same grains
       put there with the camera at home. The table is in order of rank, so its first part is a fair share of
       all of it. Nothing in this is fitted to one library, one window, one tilt or one order of the orbits, and
       it holds in the middle of a change of view too. (For a few hours on Dec 25, 2026 the number came from a
       curve over the zoom alone, fitted to Joey's library at the home tilt. With the disc laid flat the window
       then held 38% more points than at home, and with another library 34% more.)
       A count with so few grains is a few parts in a hundred off, so it aims a little under home (FIT.aim).
       From close by all the copies fit, and to spare: an eighth of the grains says so, and the rest are not asked.
       The number goes in steps (FIT.step), downwards, and while the camera rests and only the music turns the
       map it is counted anew when the map has turned by FIT.turn: so it stays the same for many pictures, and
       the 2D grain need not place every grain anew. Just past home it comes in over a short way (FIT.from): a
       map that is pushed aside at home has few points in the window, and a whole copy would appear at once as
       the zoom passes 1.
       HOME: the disc with the camera at home, as `onMap` reads it, and how many of the grains were in the
       window there (`inside`). It is worked out again when the window or the order of the orbits changes.
       KEPT: the last count, and the numbers it was made for. */
    const HOME = { n: 0, W: 0, H: 0, oE: -1, morph: 1, sysRot: 0, ang: 0, inside: 0 };
    const EXACT = ["W", "H", "cxA", "cyA", "RS", "FA", "sA", "cA", "oE", "morph", "cxG", "cyG", "RG", "FG", "ct", "st", "vx", "vz", "vr", "va", "qa", "qaw", "qb", "qbw"];
    const TURNS = ["ang", "sysRot", "curl", "cr", "sr"];
    const KEPT = { n: 0, exact: new Float64Array(EXACT.length), turns: new Float64Array(TURNS.length), still: false, copies: 1 };
    function inWindow(U, n, copy) {
      const t = grain.all;
      let inside = 0;
      for (let g = 0; g < n; g++) { onMap(t, g * 12, U, copy); if (mX >= 0 && mX <= U.W && mY >= 0 && mY <= U.H) inside++; }
      return inside;
    }
    function fits(f, U) {
      const n = Math.min(FIT.n, grain.made), most = gl ? COPIES : COPIES_FLAT;
      if (!n) return 1;
      // (the camera's own turn is counted at once: where it comes to rest the number is the one that place has)
      const still = !f.gliding && !f.dragging, play = still && KEPT.still ? FIT.turn : 0;
      let same = KEPT.n === n;
      for (let k = 0; k < EXACT.length; k++) if (KEPT.exact[k] !== U[EXACT[k]]) { KEPT.exact[k] = U[EXACT[k]]; same = false; }
      for (let k = 0; k < TURNS.length; k++) if (!(Math.abs(KEPT.turns[k] - U[TURNS[k]]) <= play)) same = false;
      KEPT.still = still;
      if (same) return KEPT.copies;
      KEPT.n = n;
      for (let k = 0; k < TURNS.length; k++) KEPT.turns[k] = U[TURNS[k]];
      if (HOME.n !== n || HOME.W !== U.W || HOME.H !== U.H || HOME.oE !== U.oE) {
        const h = f.home;
        Object.assign(HOME, { n, W: U.W, H: U.H, oE: U.oE, cxA: h.disc[0], cyA: h.disc[1], RS: h.RS, FA: h.focal, sA: h.sin, cA: h.cos });
        seen(HOME);
        HOME.inside = inWindow(HOME, n, 0);
      }
      let room = HOME.inside * FIT.aim, copies = 0;
      const few = n >> 3;
      let all = 0;
      for (let copy = 0; copy < most; copy++) all += inWindow(U, few, copy);
      if (few && all * 8 * 1.3 <= room) copies = most;
      for (; copies < most; copies++) {
        const inside = inWindow(U, n, copies);
        if (inside > room) { copies += room / inside; break; }
        room -= inside;
      }
      return KEPT.copies = Math.floor((1 + (copies - 1) * smooth(1, FIT.from, f.zoom)) * FIT.step) / FIT.step;
    }

    /* ---- The numbers for this picture: the camera's, the clock's, the frame's, the opening's. The shader gets
       them as uniforms; the 2D grain reads the same ones. ---- */
    function numbers(f, box, clip) {
      const U = S.U || (S.U = {});
      const c = f.centre, t = f.tilt, u = f.turn, i = f.intro, live = i >= 1;
      const zoom = f.zoom, far = f.far;
      U.W = f.W; U.H = f.H; U.dpr = f.dpr;
      // From far away fewer grains, and fainter: the body they make must not drown the songs. On a slow machine
      // fewer too (S.share), each a little brighter for it, but never as bright as a song.
      const rest = (1 - .5 * far) * S.share;
      // While the camera moves fewer again (MOVING), and each one that is left brighter by as much as there are
      // fewer. Its ceilings rise with it (`U.cap`, `U.one`, below), so the layer does not go darker with every
      // move. (`lit`: how much light a share of the grain gives. With WebGL2 the last grains of a share are
      // drawn fainter: see `show` in the shader.)
      const thin = 1 - (1 - MOVING.share) * S.move * S.move * (3 - 2 * S.move), lit = v => Math.max(v - (gl ? .04 : 0), .02), more = lit(rest) / lit(rest * thin);
      U.vis = rest * thin;
      U.gain = lerp(1, .78, far) * (1 + .6 * smooth(1.2, 4, zoom)) * Math.min(1.6, Math.pow(1 / Math.max(.05, S.share), .8)) * more;
      U.cxA = c.disc[0]; U.cyA = c.disc[1]; U.RS = f.RS; U.FA = t.focal; U.sA = t.sin; U.cA = t.cos; U.sysRot = u.sysRot; U.oE = f.oE;
      // (the sound map: as the look fits it into its frame, see `fit` in orbit-look.js)
      const sky = f.look.sky, small = sky ? sky[2] : 1;
      U.cxG = sky ? sky[0] : c.sky[0]; U.cyG = sky ? sky[1] : c.sky[1]; U.RG = f.RG * small; U.FG = u.focal * small; U.cr = u.cos; U.sr = u.sin; U.ct = u.ct; U.st = u.st;
      U.ang = f.time * .012 + S.flow * FLOW; U.curl = S.flow; U.morph = f.morph;
      seen(U);
      U.fg = S.fg; U.fk = S.fk * S.fk * (3 - 2 * S.fk);
      // From close by the same grain is drawn again, further round its orbit (see COPIES and `fits`): as often
      // as the window can take without holding more points than at home, the last time only a share of it.
      U.copies = f.morph > 0 && zoom > 1 ? clamp(fits(f, U), 1, Math.min(gl ? COPIES : COPIES_FLAT, S.copies, FIT.most(zoom))) : 1;
      // calm at home (see CALM); in the opening the river may shine. From close by the grain lies thinner, and
      // one grain alone may be as bright as grain on grain.
      const calm = smooth(.68, 1, i);
      U.cap = lerp(1, CALM.cap, calm); U.one = lerp(4, lerp(CALM.one, CALM.cap, smooth(1.2, 3, zoom)), calm);
      // Where fewer are drawn because the camera moves, both ceilings rise by as much as each grain is brighter: so
      // the layer keeps its light. They stop short of the faintest song (LEAST in orbit-look.js, .54 from far away).
      if (more > 1 && calm === 1) { const up = Math.min(more, .5 / U.cap); U.cap *= up; U.one *= up; }
      // the frame, and how far the map is cut to it
      U.x0 = box[0]; U.y0 = box[1]; U.x1 = box[2]; U.y1 = box[3]; U.clip = clip;
      // the opening, and how far the ground has risen out of the followed song's dot: it begins as the letters let go
      U.intro = i;
      U.rise = live ? 1 : smooth(T.go - .02, .97, i);
      if (!live) {
        const [wx, wy, ww] = wordAt(f), p = clamp01(i / T.rush);
        U.wordX = wx; U.wordY = wy; U.wordW = ww; U.push = word.most * ww / WORD.unit;
        U.hold = 1 - smooth(T.go, T.go + .18, i);
        U.run = i * .36 + .2 * ease3(p);                 // fast as it comes in, then at a walk
        U.come = p;
        U.lightW = .8 * f.W;
        U.lightX = lerp(-.45, 1.45, clamp01((i - T.light[0]) / (T.light[1] - T.light[0]))) * f.W;
        U.lightK = smooth(T.light[0], T.light[0] + .06, i) * (1 - smooth(T.light[1] - .06, T.light[1], i));
      }
      return U;
    }

    /* ---- The same rules as the shader's, for one grain, in JavaScript: for the 2D grain. Gives where the grain
       lies (oX, oY), how bright it is (oA) and, in the opening, its colour when the cover's light is on it (oC,
       0: bone white). ---- */
    let oX = 0, oY = 0, oA = 0, oC = 0;
    // as `foldAcross` in the shader: gives the folded q, and in oThere how much of the grain is there yet
    let oThere = 1;
    function acrossJS(q, mid, half, own) {
      oThere = 1;
      if (half > .39) return frac(q);                          // (nearly) all the orbits are in the window: nothing to fold
      const L = Math.log2(.5 / (half * 1.25 + .004)) - .5 * own;
      for (let j = 1, w = .5; j <= 4 && L > j; j++, w *= .5) {
        let rel = q - mid + w;
        rel = rel - Math.floor(rel / (2 * w)) * 2 * w - w;
        if (Math.abs(rel) > .5 * w) { rel -= Math.sign(rel) * w; oThere *= smooth(j, j + .4, L); }
        q = mid + rel;
      }
      return frac(q);
    }
    // where a grain lies on the map: on its orbit, in the sound cloud, or on its way between the two. Gives mX, mY, mA.
    let mX = 0, mY = 0, mA = 0;
    function onMap(t, at, U, copy) {
      const leave = t[at + 7] % 1, m = U.morph, eM = m <= 0 ? 0 : m >= 1 ? 1 : easeIO(clamp01((m - leave * .42) / .58));
      let X = 0, Y = 0, A = 0;
      if (eM > 0) {
        const RS = U.RS, FA = U.FA;
        // all the grain folded into the orbits that are in the window
        const own2 = frac(t[at + 8] * 31.7);
        let r = 0, there = 1;
        if (U.oE < 1) { r = grain.radius(grain.loose, acrossJS(t[at], U.qa, U.qaw, own2)); there = oThere; }
        if (U.oE > 0) { const r2 = grain.radius(grain.byYear, acrossJS(t[at + 1], U.qb, U.qbw, own2)); r += (r2 - r) * U.oE; there += (oThere - there) * U.oE; }
        const rr = Math.max(.08, r);
        let ang = t[at + 2] + copy * 2.39996 + U.sysRot + U.ang * Math.min(9, 1 / (rr * Math.sqrt(rr)));
        // then the orbit folded into the arc that is in the window (as `fold` in the shader)
        const d = Math.hypot(U.vx, U.vz), cosH = (r * r + d * d - U.vr * U.vr) / (2 * r * d + 1e-5);
        if (cosH > -1) {
          const L = Math.log2(PI / (Math.acos(Math.min(cosH, 1)) * 1.3 + .03)) - .5 * t[at + 8];
          for (let j = 1, w = PI; j <= 4 && L > j; j++, w *= .5) {
            let rel = ang - U.va + w;
            rel = rel - Math.floor(rel / (2 * w)) * 2 * w - w;
            if (Math.abs(rel) > .5 * w) { rel -= Math.sign(rel) * w; there *= smooth(j, j + .4, L); }
            ang = U.va + rel;
          }
        }
        const x = Math.cos(ang) * r * RS, z = Math.sin(ang) * r * RS, z2 = z * U.cA, s = FA / (FA - Math.min(z2, FA * .79));
        X = U.cxA + x * s; Y = U.cyA + z * U.sA * s;
        A = z2 > FA * .8 ? 0 : (.5 + .5 * smooth(-RS, RS * .4, z2)) * there;
      }
      if (eM < 1) {
        const RG = U.RG, FG = U.FG, c = U.curl, ph = t[at + 8] * TAU;
        let qx = t[at + 4], qy = t[at + 5], qz = t[at + 6];
        const ox = Math.sin(qy * 7 + qz * 5 + c * .9 + ph * .3), oy = .7 * Math.sin(qx * 6 - qz * 4 + c * .7 + ph * .2), oz = Math.cos(qx * 5 + qy * 8 + c * .8 + ph * .25);
        qx = (qx + .028 * ox) * RG; qy = (qy + .028 * oy) * RG; qz = (qz + .028 * oz) * RG;
        const x1 = qx * U.cr - qz * U.sr, z1 = qx * U.sr + qz * U.cr, y1 = qy * U.ct - z1 * U.st, z2 = qy * U.st + z1 * U.ct;
        const s = FG / (FG - Math.min(z2, FG * .9)), gX = U.cxG + x1 * s, gY = U.cyG - y1 * s;
        const aG = z2 >= FG * .9 || copy ? 0 : .55 + .45 * smooth(-RG, RG * .6, z2);
        if (eM > 0) { const dx = X - gX, dy = Y - gY, k = Math.sin(PI * eM) * .2; X = gX + dx * eM - dy * k; Y = gY + dy * eM + dx * k; A = aG + (A - aG) * eM; }
        else { X = gX; Y = gY; A = aG; }
      }
      mX = X; mY = Y; mA = A;
    }
    // the word's cell under a place of the window, or -1
    function wordCell(x, y, U) {
      const { tw, th, unit, box } = WORD;
      const u = Math.round(((x - U.wordX) / U.wordW - box[0]) * unit), v = Math.round(((y - U.wordY) / U.wordW - box[1]) * unit);
      return u < 0 || v < 0 || u >= tw || v >= th ? -1 : v * tw + u;
    }
    function placeGrain(g, U, copy) {
      const t = grain.all, at = g * 12;
      let glow = 1;
      oC = 0;
      if (U.intro >= 1) onMap(t, at, U, copy);
      else {                                         // the opening: in the river, or on its way from there to the map
        const W = U.W, H = U.H, h = t[at + 9], dd = h - .5, lane = Math.floor(h * LEVELS);
        const xr = frac(t[at + 8] + U.run * (.75 + .5 * frac(Math.sin(lane * 91.3458) * 47453.5453))) * (W + 160) - 80;
        const side = dd >= 0 ? 1 : 0, bank = 1 - smooth(.17, .5, Math.abs(dd));
        const luck = frac(Math.sin(t[at + 10] * 5113.7 + t[at + 8] * 77.7) * 47453.5453), luck2 = frac(Math.sin(t[at + 10] * 3371.3 + 1.7) * 47453.5453);
        let aS = luck < bank * bank && !copy ? RIVER * (.4 + .6 * bank) : 0;    // toward the banks fewer, and fainter
        const q = .7 * clamp01(xr / W) + .3 * h, e = easeIO(clamp01((U.intro - T.go - .16 * q) / .26));
        if (aS > 0) {
          aS *= .3 + .7 * smooth(-.35, .45, Math.sin(t[at + 8] * TAU * Math.floor(3 + 5 * frac(Math.sin(lane * 7.31) * 47453.5453)) + lane * 13.7));
          const lead = lerp(.5 + .5 * Math.sin(h * 7.3 + 1) * Math.cos(h * 17.1), frac(Math.sin(lane * 37.719) * 47453.5453), .6);
          const come = 1 - clamp01((U.come - .12 * (1 - lead)) / .88);
          aS *= smooth(0, 520, -120 + (W + 740) * (1 - come * come) - xr);
        }
        if (aS <= 0 && e <= 0) { oA = 0; oX = oY = -9; return; }          // not in the river, and not on its way yet
        const y0 = H * (.47 + dd * (BANKS[0] + BANKS[1] * Math.sin(xr * .0041 - U.run * 5 + 2.4 * side) + BANKS[2] * Math.sin(xr * .0093 - U.run * 8 + 1 + 3 * side)));
        let sx = xr, sy = y0 + H / 900 * (20 * Math.sin(xr * .0058 + y0 * .013 + U.run * 7) + 11 * Math.sin(xr * .0027 - y0 * .0085 - U.run * 4 + 2));
        let j = wordCell(sx, sy, U);
        if (j >= 0) { sy += word.step[j] * U.wordW / WORD.unit * U.hold * (.88 + .24 * luck2); j = wordCell(sx, sy, U); }
        const letter = j >= 0 ? word.mask[j] : 0, wake = j >= 0 ? word.wake[j] : 0, loose = j >= 0 ? word.loose[j] : 1;
        aS *= (1 - smooth(.2, .55, letter) * U.hold) * (1 - .88 * wake * U.hold) * lerp(1, loose, .7 * U.hold);
        const b = (sx - U.lightX) / U.lightW + .5, lit = smooth(0, .42, b) * (1 - smooth(.58, 1, b)) * U.lightK * (1 - e);
        if (lit > .02 && wash) {
          const cu = Math.max(0, Math.min(CV - 1, Math.floor(b * CV))), cw = Math.max(0, Math.min(CV - 1, Math.floor(sy / H * CV)));
          const c = (cw * CV + cu) * 4, k = Math.min(1, lit * 1.15);
          oC = (Math.round(lerp(BONE[2], wash[c + 2], k)) << 16) | (Math.round(lerp(BONE[1], wash[c + 1], k)) << 8) | Math.round(lerp(BONE[0], wash[c], k));
        }
        glow = 1 - .25 * U.lightK * (1 - e) + 1.5 * lit;
        if (e > 0) {                                 // only now is its place on the map needed
          onMap(t, at, U, copy);
          const dx = mX - sx, dy = mY - sy, k = Math.sin(PI * e) * .22;
          mX = sx + dx * e - dy * k; mY = sy + dy * e + dx * k; mA = aS + (mA - aS) * e;
        } else { mX = sx; mY = sy; mA = aS; }
      }
      if (U.fk > 0) mA *= lerp(1, Math.floor(t[at + 7]) === U.fg ? 1.5 : .14, U.fk);
      oX = mX; oY = mY; oA = mA * t[at + 11] * glow;
    }

    /* ---- The 2D grain, where there is no WebGL2. Fewer grains, each a little
       brighter, by the same rules. Where every grain lies is kept, and worked out again only when the camera, the
       view or the current has changed. The points are written straight into one picture that is put on the
       layer, which is clear where no grain is. ---- */
    const FLAT = { img: null, u32: null, bx: null, by: null, ba: null, bc: null, was: new Float64Array(40), also: new Float64Array(9), n: -1, turn: 0, top: 0, foot: 0 };
    // what the grain's places hang on: first the numbers that only the current and the music move (slowly), then the rest
    const SLOW = ["ang", "curl", "sysRot", "cr", "sr"];
    const SIG = [...SLOW, "W", "H", "dpr", "gain", "cxA", "cyA", "RS", "FA", "sA", "cA", "oE", "cxG", "cyG", "RG", "FG", "ct", "st",
      "morph", "vx", "vz", "vr", "va", "qa", "qaw", "qb", "qbw", "fg", "fk", "copies", "intro"];
    // and what else all of the picture hangs on: the ceilings, the frame
    const ALSO = ["cap", "one", "x0", "y0", "x1", "y1", "clip", "vis"];
    const BONE32 = (BONE[2] << 16) | (BONE[1] << 8) | BONE[0];
    // 0: nothing has changed. 1: only the slow numbers. 2: more than those.
    function changed(U, n) {
      let how = FLAT.n !== n ? 2 : 0;
      FLAT.n = n;
      for (let k = 0; k < SIG.length; k++) { const v = U[SIG[k]]; if (FLAT.was[k] !== v) { FLAT.was[k] = v; how = Math.max(how, k < SLOW.length ? 1 : 2); } }
      return how;
    }
    function changedAlso(U) {
      let any = false;
      for (let k = 0; k < ALSO.length; k++) { const v = U[ALSO[k]]; if (FLAT.also[k] !== v) { FLAT.also[k] = v; any = true; } }
      return any;
    }
    function drawFlat(f, U) {
      const cv = flat.canvas, c = flat.ctx, w = cv.width, h = cv.height, dpr = U.dpr, sharp = dpr >= 1.5, px = sharp ? 2 : 1;
      let all = changedAlso(U);
      if (!FLAT.img || FLAT.img.width !== w || FLAT.img.height !== h) { FLAT.img = c.createImageData(w, h); FLAT.u32 = new Uint32Array(FLAT.img.data.buffer); FLAT.top = FLAT.foot = 0; all = true; }
      if (!FLAT.bx) { const F32 = () => new Float32Array(grain.n * COPIES_FLAT); FLAT.bx = F32(); FLAT.by = F32(); FLAT.ba = F32(); FLAT.bc = new Uint32Array(grain.n * COPIES_FLAT); }
      // (as with WebGL2: every whole copy, and of the last one only its share, the grains of the lowest rank)
      const { bx, by, ba, bc, u32 } = FLAT, each = Math.min(grain.made, Math.ceil(grain.n * U.vis)), whole = Math.floor(U.copies);
      const n = S.sent = each * whole + Math.min(each, Math.ceil(each * (U.copies - whole)));
      // Where the camera or the view has changed, every grain is placed anew. Where only the current runs (or the
      // music turns the map, slowly), a quarter of them each picture is enough: none is ever more than three behind.
      const how = changed(U, n), part = how === 1 && !f.dragging && !f.gliding ? 4 : 1;
      if (how) { all = true; for (let g = part > 1 ? FLAT.turn++ % part : 0; g < n; g += part) { placeGrain(g % each, U, Math.floor(g / each)); bx[g] = oX; by[g] = oY; ba[g] = oA; bc[g] = oC; } }
      if (!all) return;                            // nothing has changed
      if (cv.style.opacity !== String(U.cap)) cv.style.opacity = U.cap;
      u32.fill(0, FLAT.top * w, FLAT.foot * w);    // only the rows that were drawn on are wiped
      // The grain is thin here, so each grain is brighter than with WebGL2, up to the same ceilings (CALM).
      const gain = U.gain * FLAT_GAIN * 255 / U.cap, one = U.one * 255 / U.cap, { x0, y0, x1, y1, clip } = U;
      const dot = (xi, yi, A, col) => {
        if (xi < 0 || yi < 0 || xi >= w || yi >= h) return;
        const j = yi * w + xi, old = u32[j] >>> 24;
        u32[j] = ((old + (((255 - old) * A) >> 8)) << 24) | col;
      };
      let top = h, foot = 0;
      for (let g = 0; g < n; g++) {
        let A = ba[g] * gain;
        if (A < 4) continue;
        if (A > one) A = one;
        const x = bx[g], y = by[g];
        // the map is inside the frame only (in the opening the river fills the window: see the shader)
        if (x < x0 || y < y0 || x >= x1 || y >= y1) { if (clip >= 1) continue; A *= 1 - clip; }
        const xi = Math.floor(x * dpr), yi = Math.floor(y * dpr);
        if (yi < 0 || yi >= h) continue;
        if (yi < top) top = Math.max(0, yi - px);
        if (yi >= foot) foot = Math.min(h, yi + 2 * px);
        // on a sharp screen some are one page dot (two by two), some one screen dot (and those a little brighter)
        const wide = sharp && g % 8 > 2;
        if (sharp && !wide) A *= 1.5;
        A = A > 255 ? 255 : A | 0;
        const col = bc[g] || BONE32;
        dot(xi, yi, A, col);
        if (wide) { dot(xi + 1, yi, A, col); dot(xi, yi + 1, A, col); dot(xi + 1, yi + 1, A, col); }
      }
      // put on the layer: all the rows drawn on now and before (those are empty now)
      const from = Math.min(top, FLAT.top), to = Math.max(foot, FLAT.foot);
      if (to > from) c.putImageData(FLAT.img, 0, 0, 0, from, w, to - from);
      FLAT.top = Math.min(top, foot); FLAT.foot = foot;
    }

    /* The grain with WebGL2: the numbers go up, the points are drawn, light added to light. It is drawn anew only
       when one of its numbers has changed (the hand's moving changes none), or after a rest (`fresh` is false
       then: a layer that was out of sight may have lost its picture). */
    function drawGL(f, U, fresh) {
      const g = gl, at = prog.at, count = Math.min(grain.made, Math.ceil(grain.n * U.vis));
      const how = changed(U, count), also = changedAlso(U);
      if (!how && !also && fresh) return;
      // The ceiling on grain that lies on grain (CALM.cap): the points are drawn that much brighter and add up
      // to white at the most, and the whole layer is shown at that strength. So a thick lane ends in a soft grey.
      if (layer.canvas.style.opacity !== String(U.cap)) layer.canvas.style.opacity = U.cap;
      // (the canvas can be wider than the map, which is drawn at its left: see `measure` in orbits.js)
      g.viewport(0, 0, Math.round(U.W * U.dpr), g.drawingBufferHeight);
      g.disable(g.BLEND);
      g.clearColor(0, 0, 0, 0);
      g.clear(g.COLOR_BUFFER_BIT);
      g.useProgram(prog.p);
      g.uniform4f(at("uWin"), U.W, U.H, U.dpr, U.vis);
      g.uniform4f(at("uDisc"), U.cxA, U.cyA, U.RS, U.FA);
      g.uniform4f(at("uTilt"), U.sA, U.cA, U.sysRot, U.oE);
      g.uniform4f(at("uSky"), U.cxG, U.cyG, U.RG, U.FG);
      g.uniform4f(at("uTurn"), U.cr, U.sr, U.ct, U.st);
      g.uniform4f(at("uClock"), U.ang, U.curl, U.morph, U.gain);
      g.uniform4f(at("uView"), U.vx, U.vz, U.vr, U.va);
      g.uniform4f(at("uSpan"), U.qa, U.qaw, U.qb, U.qbw);
      g.uniform4f(at("uFilter"), U.fg, U.fk, U.copies, 0);
      g.uniform4f(at("uCalm"), U.one, 1 / U.cap, U.clip, 0);
      g.uniform4f(at("uFrame"), U.x0, U.y0, U.x1, U.y1);
      if (U.intro < 1) {
        g.uniform4f(at("uOpen"), U.intro, U.hold, U.run, U.come);
        g.uniform4f(at("uWord"), U.wordX, U.wordY, U.wordW, U.push);
        g.uniform4f(at("uLight"), U.lightX, U.lightW, U.lightK, .25 * U.lightK);
      } else g.uniform4f(at("uOpen"), 1, 0, 0, 0);
      g.uniform1i(at("uWordTex"), 0); g.uniform1i(at("uCoverTex"), 1); g.uniform1i(at("uQuant"), 2);
      // light on light, to white at the most: and white here is shown as CALM.cap (see above)
      g.enable(g.BLEND); g.blendFunc(g.ONE_MINUS_DST_COLOR, g.ONE);
      g.bindVertexArray(vao);
      // The table is in order of rank: the ones that do not show are not sent. So every whole copy goes in one
      // call, and the last one, of which only a share shows, in a call of its own with that share alone.
      const whole = Math.floor(U.copies), rest = Math.min(count, Math.ceil(count * (U.copies - whole)));
      g.drawArraysInstanced(g.POINTS, 0, count, whole);
      if (rest > 0) {
        g.uniform4f(at("uFilter"), U.fg, U.fk, U.copies, whole);
        g.drawArraysInstanced(g.POINTS, 0, rest, 1);
      }
      S.sent = count * whole + rest;
      g.flush();
    }

    /* More of the grain is made, a part each picture, until it is all there. With less motion asked for there is
       one picture only, so all of it is made for that one. What has been made and the graphics chip does not
       have yet is sent to it: after the map was off the page that is all of it, in one go. */
    function grow(f) {
      if (grain.made < grain.n) grain.more(f.still || !gl ? grain.n : 24000);
      if (gl && sent < grain.made) {
        gl.bindBuffer(gl.ARRAY_BUFFER, buf);
        gl.bufferSubData(gl.ARRAY_BUFFER, sent * 48, grain.all.subarray(sent * 12, grain.made * 12));
        sent = grain.made;
      }
    }

    /* A slow machine draws less grain. While pictures follow one another, the time from one to the next is kept
       as a running mean. Real trouble (slower than 25 pictures a second, for 12 slow pictures) takes something
       away: first the copies that are drawn from close by, then a quarter of the grain at a time, down to half of
       it and no further, for with less the map is not itself. (Until Dec 25, 2026 a step took 45 pictures on
       end, which is as long as many a zoom lasts: the guard never helped while a hand moved the map.) When
       pictures come fast again (quicker than 50 a second, for 120 on end) it is given back, a step at a time
       and at most one every ten seconds of drawing.
       While the mean is slow, the pictures that were slow themselves are counted, and the count begins anew
       when the mean is no longer slow. A screen that is held at 30 pictures a second is neither slow nor fast,
       and two late pictures there lift the mean for a dozen more that came in time. Counted by the mean
       alone, they took grain away that never came back, for at 30 a second no picture is fast.
       A step is in the next picture: the copies come down from what is drawn now, not from all four. (They
       came down from four at one a second: between zoom 1 and 3, where two or three are drawn, a step changed
       nothing for up to three seconds.) And while a step still comes into the picture the pictures do not
       count: they are slow by the grain that is on its way out, and the guard took two steps where one was enough.
       The opening and the two seconds after it do not count, nor do the first QUIET seconds after the map is put
       on the page (`from`): the app is loading then, and a map at rest would never get back what it lost.
       G: what the guard allows now, and what it has counted. */
    const G = { share: 1, copies: COPIES, mean: .016, slow: 0, fast: 0, wait: 2, since: 10, last: -1, ran: false, from: -9 }, QUIET = 4;
    function guard(f) {
      const now = f.env.now, dt = now - G.last;
      G.last = now;
      // Only pictures the page drew of its own accord count. A picture that follows a rest was asked for by the
      // hand, and a slow hand is not a slow computer. With less motion the page never draws of its own accord.
      const ran = G.ran; G.ran = f.active;
      if (!ran || f.still) return;
      if (!gl || !(dt > 0) || dt > .25) return;       // a rest between two pictures does not count
      if (f.intro < 1) G.wait = 2;
      if (now - G.from < QUIET) return;
      if (G.wait > 0) { G.wait -= dt; G.mean = .016; G.slow = G.fast = 0; return; }
      G.mean += (dt - G.mean) * .12; G.since += dt;
      if (!(G.mean > .04) || S.share !== G.share || S.copies !== G.copies) G.slow = 0; else if (dt > .034) G.slow++;
      G.fast = G.mean < .02 ? G.fast + 1 : 0;
      if (G.slow >= 12) {
        const drawn = S.U ? S.U.copies : 1;
        if (drawn > 1) { G.copies = Math.ceil(drawn) - 1; S.copies = Math.min(S.copies, drawn); } else G.share = Math.max(.5, G.share * .75);
        G.slow = 0; G.since = 0;
      } else if (G.fast >= 120 && G.since >= 10 && (G.share < 1 || G.copies < COPIES)) {
        if (G.share < 1) G.share = Math.min(1, G.share / .75); else G.copies++;
        G.fast = 0; G.since = 0;
      }
    }

    /* The cover as a few soft colours, for the light that passes in the opening. Only the colour is kept, not
       how dark a part of the cover is: the light never dims. And it is always colour: a part of the cover with
       little colour in it is given more, and a grey part takes the hue of the album's own colour. (Only a cover
       and an album colour that are both grey leave a white light.) `dots`: the cover as colours.js gives it, a
       square of red, green, blue and how solid, or null: then it is the album's own colour (`own`) all over. */
    function lights(dots, own) {
      const side = dots ? Math.round(Math.sqrt(dots.length / 4)) : 0, by = Math.max(1, Math.floor(side / CV));
      const mine = toHsv(...own), made = new Float32Array(CV * CV * 4);
      for (let k = 0; k < CV * CV; k++) {
        const sum = dots ? [0, 0, 0] : own;
        if (dots) for (let y = 0; y < by; y++) for (let x = 0; x < by; x++) {
          const at = 4 * ((Math.floor(k / CV) * by + y) * side + (k % CV) * by + x);
          for (let n = 0; n < 3; n++) sum[n] += dots[at + n] / (by * by);
        }
        let [h, s, v] = toHsv(...sum);
        if (s < .16 && mine[1] > .06) { h = mine[0]; s = Math.max(s, .5 * mine[1]); }
        if (s > .05) s = Math.max(s, .58);
        made.set(fromHsv(h, Math.min(s, .9), .82 + .18 * v), k * 4);
        made[k * 4 + 3] = 255;
      }
      return made;
    }
    /* What the opening needs: the word, and the followed song's cover as light. `dots` is that cover, or null
       while it has not come (see `art` in orbit-look.js). A cover that comes while its light is passing takes
       the place of the album's colour softly. */
    function ready(f, dots) {
      // (letters that were drawn before the wordmark's own face was read are drawn again)
      if (!word || (!word.own && faceRead)) { word = makeWord(f.N); spots = word.sp; wordUp = false; }
      if (gl && !wordUp) {
        gl.deleteTexture(texWord);
        texWord = texture(gl, 0, WORD.tw, WORD.th, word.bytes);
        wordUp = true;
      }
      const s = f.star;
      let moved = false;
      if (s !== washOf || dots !== washFrom) {
        washTo = lights(dots, [f.acc[s * 3], f.acc[s * 3 + 1], f.acc[s * 3 + 2]]);
        if (!wash || s !== washOf) { wash = washTo.slice(); moved = true; }
        washOf = s; washFrom = dots;
      }
      const part = 1 - Math.exp(-f.dt / .08);
      for (let k = 0; k < wash.length; k++) {
        const left = washTo[k] - wash[k];
        if (left) { wash[k] = Math.abs(left) < 1 ? washTo[k] : wash[k] + left * part; moved = true; }
      }
      if (!moved) return;
      washTurn++;
      if (gl) { gl.deleteTexture(texCover); texCover = texture(gl, 1, CV, CV, Uint8Array.from(wash)); }
    }

    /* ---- Every picture, first: the grain's eased numbers go on. Gives true while any of them still moves. ---- */
    function tick(f) {
      const dt = f.dt, live = f.intro >= 1;
      let busy = false;
      // the current: it runs while music plays (and in the opening), and comes to rest
      const to = env.playing ? 1 : 0;
      if (!live) S.rate = Math.max(to, 1 - smooth(.7, .97, f.intro));
      else {
        S.rate += (to - S.rate) * (1 - Math.exp(-dt / (to > S.rate ? .22 : .4)));
        if (to < .004 && S.rate < .012) S.rate = 0;
      }
      S.flow += dt * S.rate;
      if (S.rate > 0) busy = true;
      // one genre is shown alone: the grain of the others steps back in half a second, and comes back quicker
      const genre = f.v.genre;
      if (S.fk <= 0 && genre >= 0) S.fg = genre;
      const alone = genre >= 0 && genre === S.fg ? 1 : 0;
      if (S.fk !== alone) { S.fk = approach(S.fk, alone, dt / (alone ? .5 : .25)); busy = true; }
      // the share of the grain that is drawn follows what the machine can do (see `guard`)
      if (S.share !== G.share) { S.share = approach(S.share, G.share, dt * .5); busy = true; }
      if (S.copies !== G.copies) { S.copies = approach(S.copies, G.copies, dt); busy = true; }
      // While the camera moves less of the grain is drawn (see MOVING); it fills in again as the camera comes to
      // rest. A hand on the map moves the camera for as long as it moves itself: the map stays awake until the
      // hand has been still for a moment, so that the grain fills in under a hand that holds the map, too.
      const drags = f.dragging && f.hand.still < MOVING.held;
      const moves = drags || (f.gliding && !f.landing) ? 1 : 0;
      if (S.move !== moves) { S.move = approach(S.move, moves, dt / (moves ? MOVING.goes : MOVING.comes)); busy = true; }
      if (drags) busy = true;
      return busy;
    }
    // with less motion asked for nothing eases: every number is where it is going
    function snap(f) {
      S.rate = 0;
      S.fg = f.v.genre; S.fk = f.v.genre >= 0 ? 1 : 0; S.share = G.share; S.copies = G.copies; S.move = 0;
    }

    /* ---- The opening, for the songs: they ride in on the current, catch on the letters' edges, and when the
       letters let go they take their places. ---- */
    function ride(f) {
      const { N, hx, hy, px, py, pa, ps, W, intro } = f, sp = spots, place = wordAt(f), [cx, cy, WW] = place;
      for (let i = 0; i < N; i++) {
        if (!pa[i]) continue;
        const eI = easeIO(clamp01((intro - T.go - .02 - sp.ph[i] * .14) / .27));
        if (eI >= 1) continue;
        const X0 = cx + sp.x[i] * WW, Y0 = cy + sp.y[i] * WW;
        const at = T.catch0 + T.catchSpan * sp.d[i] + .08 * sp.ph[i];
        const t = clamp01((intro - at + .15) / .15), e = ease3(t);
        // from anywhere in the river's height, drawn in to its place as it comes
        let X = X0 - (1 - e) * (.3 + .45 * sp.ph[i]) * W, Y = Y0 + Math.pow(1 - e, 1.6) * (sp.lane[i] * f.H - Y0);
        // behind a letter on its way, a song is not seen
        let a = .95 * smooth(0, .35, t);
        if (t < 1) a *= 1 - .9 * letterAt(word, X, Y, place) * (1 - smooth(.75, 1, t));
        if (eI > 0) { const dx = hx[i] - X0, dy = hy[i] - Y0, k = Math.sin(PI * eI) * .3; X = X0 + dx * eI - dy * k; Y = Y0 + dy * eI + dx * k; }
        px[i] = X; py[i] = Y;
        ps[i] = lerp(1.9, ps[i], eI); pa[i] = lerp(a, pa[i], eI);
      }
    }

    /* The layer, and what draws on it. Asked for when the map comes onto the page: the graphics chip's part
       of it is made anew each time, the table is the library's and is kept. */
    function start(f) {
      env = f.env;
      layer = f.under("webgl2", { alpha: true, premultipliedAlpha: true });
      gl = layer ? layer.gl : null;
      if (gl) { prog = makeProgram(gl); if (!prog) { gl = null; layer.canvas.style.display = "none"; } }
      const n = gl ? GRAINS_GL : GRAINS_FLAT, tables = f.lay.grain ||= {};
      grain = tables[n] ||= makeGrain(f, n);
      sent = 0; wordUp = false; washOf = -2;
      if (gl) {
        vao = gl.createVertexArray(); gl.bindVertexArray(vao);
        buf = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, buf);
        gl.bufferData(gl.ARRAY_BUFFER, grain.n * 48, gl.STATIC_DRAW);
        for (let k = 0; k < 3; k++) { gl.enableVertexAttribArray(k); gl.vertexAttribPointer(k, 4, gl.FLOAT, false, 48, k * 16); }
        // until an opening is seen: a word with no letters, a cover with no colour
        texWord = texture(gl, 0, 1, 1, new Uint8Array([0, 0, 255, 128]));
        texCover = texture(gl, 1, 1, 1, new Uint8Array([0, 0, 0, 255]));
        // where the q-th grain lies, as numbers (not made soft: the shader reads two and goes between them itself)
        texQuant = gl.createTexture();
        gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, texQuant);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG32F, QSIDE, QSIDE, 0, gl.RG, gl.FLOAT, grain.quant);
        for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.NEAREST);
      } else flat = f.under("2d", { alpha: true });
      snap(f);
      FLAT.img = FLAT.bx = null; FLAT.n = -1; FLAT.was.fill(NaN); FLAT.also.fill(NaN);
      HOME.n = KEPT.n = 0;
      G.from = performance.now() / 1000;
    }
    function end() {
      if (gl) { gl.deleteBuffer(buf); gl.deleteVertexArray(vao); gl.deleteTexture(texWord); gl.deleteTexture(texCover); gl.deleteTexture(texQuant); gl.deleteProgram(prog.p); }
      layer = gl = flat = grain = prog = vao = buf = texWord = texCover = texQuant = null;
    }
    function draw(f, U, fresh) {
      if (gl) drawGL(f, U, fresh); else if (flat) drawFlat(f, U);
    }

    return { start, end, tick, snap, guard, grow, ready, ride, numbers, draw,
      // more of the table is still to be made
      get growing() { return grain.made < grain.n; },
      // how many points the grain's last picture was made of
      get sent() { return S.sent; },
      // for the ground, in the opening: the word, and the cover's light as it is now (`turn` counts its changes)
      get word() { return word; }, get wash() { return wash; }, get washTurn() { return washTurn; } };
  };
  // (what the ground and the look read of the opening)
  return Object.assign(make, { WORD, CV, SECONDS, CHROME, texture });
})();
