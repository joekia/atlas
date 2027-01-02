'use strict';
/* Lab: the home page (it began as a draft beside the home before it, which is gone since Dec 8).
   The library opens as the Atlas wordmark, lets go into the constellation, and settles into one system: a band of
   orbits per decade, oldest in the middle. That system stays behind the whole page and gets more ordered on the
   way down: the wishlist waits on an orbit outside it, what your artists just put out lights them up in it
   (releases1), the albums that need a fix come out of it as rows you can deal with, the people light up their part of it, and at the end every song drops onto the day it was last
   played in the listening calendar, where the page turns from black to white. One song is followed all the way
   (the most played this week, or the dot you click): it opens into its album and lands on its own day. */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc, L = S.listens;
  const TAU = Math.PI * 2, DAY = 86400;
  const clamp01 = (x) => (x < 0 ? 0 : x > 1 ? 1 : x);
  const smooth = (a, b, x) => { const t = clamp01((x - a) / (b - a)); return t * t * (3 - 2 * t); };
  const easeIO = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
  const easeOut = (t) => 1 - Math.pow(1 - t, 4);
  const lerp = (a, b, t) => a + (b - a) * t;
  const hexRgb = (h) => { const n = parseInt(h.slice(1), 16); return [n >> 16, (n >> 8) & 255, n & 255]; };
  const INK = [237, 237, 237], GROUND = '#0A0A0A';
  const WARN = '242,196,107';   // Doctor's amber: a status colour, the same one the rest of the app uses
  const MONO = '"IBM Plex Mono", ui-monospace, "SF Mono", monospace';

  /* ---------------------------------------------------------------- the renderer: one canvas, every formation */
  function Cosmos(canvas, opts) {
    const ctx = canvas.getContext('2d', { alpha: false });
    const small = Math.min(innerWidth, innerHeight) < 600, still = A.reduced;
    const tracks = A.skySample('home', opts.keep), N = tracks.length;
    // DG dust points draw the constellation's arms; the rest only light up once the system forms (its orbits)
    const DG = small ? 1300 : 2400, D = small ? 2600 : 5600, M = N + D, NG = N + DG;
    let s0 = 977;
    const rnd = () => ((s0 = Math.imul(s0 ^ (s0 >>> 15), 2246822507) ^ Math.imul(s0 ^ (s0 >>> 13), 3266489909), (s0 ^= s0 >>> 16) >>> 0) / 4294967296);
    const gauss = () => { let u = 0, v = 0; while (!u) u = rnd(); while (!v) v = rnd(); return Math.sqrt(-2 * Math.log(u)) * Math.cos(TAU * v); };
    const F = (n = M) => new Float32Array(n);
    const gx = F(), gy = F(), gz = F();               // the constellation (the sound map)
    const wx = F(), wy = F(), wd = F();               // the wordmark
    const ar = F(), ar2 = F(), aa = F(), aw = F();    // the system: orbit radius (loose, then exact), angle, speed
    const delay = F(), size = F(), base = F(), ph = F();
    const slot = new Uint8Array(M);
    const px = F(N), py = F(N), pa = F(N);
    const famPal = db.families.map(([, hex]) => hexRgb(hex));
    const DUST = famPal.length, palette = famPal.concat([[205, 205, 205]]);
    const playsOf = opts.plays || ((t) => t.plays || 0), pl = Float32Array.from(tracks, (t) => playsOf(t) || 0);
    let maxPlays = 1; for (let i = 0; i < N; i++) if (pl[i] > maxPlays) maxPlays = pl[i];
    // Most songs have a few plays and a handful have hundreds, so sizes go by the logarithm.
    const heat = (i) => Math.log1p(pl[i]) / Math.log1p(maxPlays);

    // the constellation: songs where the sound map puts them, then dust for the arms and the halo
    for (let i = 0; i < N; i++) {
      const t = tracks[i], q = Math.pow(heat(i), 1.6);
      gx[i] = t.g[0]; gy[i] = t.g[1] * 0.8; gz[i] = t.g[2];
      size[i] = 1.3 + 2.4 * q; base[i] = 0.66 + 0.34 * q; slot[i] = Math.min(DUST - 1, t.fam);
    }
    for (let i = N; i < M; i++) {
      if (rnd() < 0.22) {
        const r = 0.9 + rnd() * 0.75, th = rnd() * TAU, p = Math.acos(2 * rnd() - 1);
        gx[i] = r * Math.sin(p) * Math.cos(th); gy[i] = r * Math.cos(p) * 0.5; gz[i] = r * Math.sin(p) * Math.sin(th);
      } else {
        const arm = i % 2, r = Math.pow(rnd(), 0.7) * 1.25 + 0.04, th = arm * Math.PI + r * 2.7 + gauss() * 0.32;
        gx[i] = Math.cos(th) * r + gauss() * 0.03; gz[i] = Math.sin(th) * r + gauss() * 0.03; gy[i] = gauss() * 0.045 * (1.3 - r);
      }
      size[i] = 0.6 + rnd() * 0.7; base[i] = 0.2 + rnd() * 0.3; slot[i] = DUST;
    }
    for (let i = 0; i < M; i++) { delay[i] = clamp01(0.7 * Math.min(1, Math.hypot(gx[i], gz[i]) / 1.3) + 0.3 * rnd()); ph[i] = rnd(); }

    // The system lays the map out flat. A real sound map is long and thin and bunched up, so it uses the map's two
    // widest directions, each spread out: half by rank (even), half by position (so clusters stay clusters).
    const spread = (vals) => {
      const n = vals.length, idx = Array.from({ length: n }, (_, i) => i).sort((p, q) => vals[p] - vals[q]), out = F(n);
      if (!n) return out;
      const lo = vals[idx[Math.floor(n * 0.02)]], hi = vals[idx[Math.min(n - 1, Math.floor(n * 0.98))]], span = hi - lo || 1;
      idx.forEach((i, k) => { out[i] = 0.55 * (n > 1 ? k / (n - 1) * 2 - 1 : 0) + 0.45 * Math.max(-1.15, Math.min(1.15, (vals[i] - lo) / span * 2 - 1)); });
      return out;
    };
    const wide = [0, 1, 2].map((k) => { let m = 0, v = 0; for (const t of tracks) m += t.g[k]; m /= N || 1; for (const t of tracks) v += (t.g[k] - m) ** 2; return [v, k]; }).sort((p, q) => q[0] - p[0]);
    const mu = spread(Float32Array.from(tracks, (t) => t.g[wide[0][1]])), mv = spread(Float32Array.from(tracks, (t) => t.g[wide[1][1]]));

    // A band of orbits per decade, oldest in the middle, and a busy decade gets a wider band. Along the band a song
    // sits in the order of its direction on the map, evenly spaced: every band is a full ring, and a sound is an
    // arc of colour on it. Loose at first (ar); once the page asks for order, each year is its own orbit (ar2).
    const decs = [...new Set(tracks.filter((t) => t.year > 0).map((t) => Math.floor(t.year / 10) * 10))].sort((p, q) => p - q);
    const rings = decs.map((d) => d + 's');
    if (tracks.some((t) => !(t.year > 0)) || !rings.length) rings.push('Undated');
    const K = rings.length, R0 = 0.16;
    const ringOf = (t) => (t.year > 0 ? decs.indexOf(Math.floor(t.year / 10) * 10) : K - 1);
    const inRing = Array.from({ length: K }, () => []);
    for (let i = 0; i < N; i++) inRing[ringOf(tracks[i])].push(i);
    const wts = inRing.map((r) => Math.sqrt(r.length)), wMax = Math.max(1, ...wts);
    const wid = wts.map((w) => Math.max(w, wMax * 0.3)), wSum = wid.reduce((p, q) => p + q, 0);
    const edge = [R0]; for (let k = 0; k < K; k++) edge.push(edge[k] + wid[k] / wSum * (1 - R0));
    const yearR = (k, y) => edge[k] + (edge[k + 1] - edge[k]) * (0.08 + 0.84 * (y + 0.5) / 10);
    for (let k = 0; k < K; k++) {
      const r = inRing[k], n = r.length, lo = edge[k], w = edge[k + 1] - lo, dir = new Map(r.map((i) => [i, Math.atan2(mv[i], mu[i])]));
      r.sort((p, q) => dir.get(p) - dir.get(q));
      r.forEach((i, j) => {
        const y = tracks[i].year;
        ar[i] = lo + w * (0.08 + 0.84 * (y > 0 ? ((y % 10) + rnd()) / 10 : rnd()));   // the year within the decade, inside to outside
        ar2[i] = y > 0 ? yearR(k, y % 10) : ar[i];
        aa[i] = (j + 0.5 + (rnd() - 0.5) * 0.9) / n * TAU;
      });
    }
    for (let i = N; i < M; i++) { ar[i] = 0.1 + Math.floor(rnd() * 84) / 84 * 1.22 + gauss() * 0.0012; ar2[i] = ar[i]; aa[i] = rnd() * TAU; }
    for (let i = 0; i < M; i++) aw[i] = Math.min(9, Math.pow(Math.max(0.08, ar[i]), -1.5));

    // The most played songs are marked sites on the system.
    const sites = Array.from({ length: N }, (_, i) => i).sort((p, q) => pl[q] - pl[p]).slice(0, 7).filter((i) => pl[i] > 0);
    const BG = Array.from({ length: 130 }, () => [rnd(), rnd(), 0.5 + rnd() * 0.8, 0.1 + rnd() * 0.3, rnd() * TAU]);

    const STEPS = 6, ALEV = 10, styleCache = new Map();
    function style(key) {
      let s = styleCache.get(key);
      if (s) return s;
      const a = key % ALEV, st = ((key / ALEV) | 0) % (STEPS + 1), p = (key / ALEV / (STEPS + 1)) | 0;
      const c = palette[p] || palette[DUST], f = st / STEPS;
      s = `rgba(${Math.round(lerp(c[0], INK[0], f))},${Math.round(lerp(c[1], INK[1], f))},${Math.round(lerp(c[2], INK[2], f))},${((a + 1) / ALEV).toFixed(2)})`;
      styleCache.set(key, s);
      return s;
    }
    const ink = (a) => `rgba(${INK[0]},${INK[1]},${INK[2]},${a.toFixed(3)})`;

    // state
    let W = 0, H = 0, dpr = 1, time = 0, last = performance.now();
    let rot = 0.6, rotV = 0, drag = 0, intro = still ? 1 : 0, morph = 0, open = 0, lead = 0;
    let order = 0, veil = 0, sitesA = 1;
    let star = Math.max(0, tracks.indexOf(opts.star)), hover = -1, hasWord = false;
    // Following another song is a move, not a cut (swapT counts the seconds since; RET is how long the bracket takes).
    // Where the map stays as it is (the constellation), the bracket glides over to the new song. Where the map turns
    // to hold the song (the system), the bracket closes on the song where you clicked it, the old one fades, and the
    // system turns the short way round to bring it to where it held the last one (swapDur, longer the further it is).
    const RET = 0.55, TEXT = 0.3;   // TEXT: how far through RET the tag changes its words, unseen
    let star0 = star, swapT = 9, swapDur = 0, swing0 = 0, swingNow = 0, glide = false, oldShown = false, fromX = 0, fromY = 0, fl0x = false, fl0y = false;
    let retX = 0, retY = 0, retSeen = false, retFx = false, retFy = false;
    let lift = 0, dtF = 0.016;   // how far the tag is moved up or down, clear of the page's own words; the last frame's length
    // docks: places on the page that some songs fly to (an album's rows, the issue rows, the calendar's days)
    const dIdx = new Int32Array(N).fill(-1);
    let dX = F(0), dY = F(0), dN = 0, dock = { lag: 0, span: 1, step: 0, spread: 0, size: 5, others: 'dim' };
    // marks (a ring round some songs), a spotlight (some songs lit, the rest dimmed), the wishlist's orbit
    let marks = [], markA = 0, pickMode = 'all';
    const spot = new Uint8Array(N); let spotAny = false;
    let wantN = 0, wantA = 0;
    let running = false, dirty = true, visible = true;
    // geometry, set by resize()
    let RG = 300, cxG = 0, cyG = 0, ct = 1, st = 0, FG = 1000;
    let WW = 800, cxW = 0, cyW = 0;
    let wTop = -0.094;   // the top of the wordmark's letters, from its middle, in widths of its strip (setWord measures it)
    let RS = 800, cxA = 0, cyA = 0, FA = 2000;
    let oE = 0, sA = 0.4, cA = Math.sqrt(1 - sA * sA), RSe = RS;   // how ordered the system is this frame, and its tilt
    function resize() {
      const r = canvas.getBoundingClientRect();
      W = Math.max(1, r.width); H = Math.max(1, r.height);
      dpr = Math.min(small ? 1.75 : 2, window.devicePixelRatio || 1);
      canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr);
      const portrait = H > W * 1.15, tilt = portrait ? 0.95 : 0.5;
      ct = Math.cos(tilt); st = Math.sin(tilt);
      RG = Math.min(W * (portrait ? 0.56 : 0.42), H * 0.62) / 0.9; cxG = W * 0.5; cyG = H * 0.5; FG = RG * 3.4;
      WW = Math.min(W * (portrait ? 1.24 : 0.84), 1500); cxW = W / 2; cyW = H * 0.47;
      RS = portrait ? Math.max(W * 1.2, H * 0.62) : Math.max(W * 0.52, H * 0.74); cxA = W * (portrait ? 0.5 : 0.58); cyA = H * (portrait ? 0.44 : 0.5); FA = RS * 2.6;
      dirty = true;
    }
    // a resize wipes a canvas, so draw again straight away instead of leaving it blank until the next frame
    const ro = new ResizeObserver(() => { resize(); opts.onResize?.(); draw(); });
    ro.observe(canvas);
    resize();

    /* Each formation projects a point to the screen: oX, oY, size and alpha. */
    let oX = 0, oY = 0, oS = 0, oA = 0;
    let cr = 1, sr = 0, sysRot = 0;
    function pGal(i) {
      const x = gx[i] * RG, y = gy[i] * RG, z = gz[i] * RG;
      const x1 = x * cr - z * sr, z1 = x * sr + z * cr, y1 = y * ct - z1 * st, z2 = y * st + z1 * ct;
      const s = FG / (FG - z2);
      oX = cxG + x1 * s; oY = cyG - y1 * s; oS = size[i] * s; oA = base[i] * (0.55 + 0.45 * smooth(-RG, RG * 0.6, z2));
    }
    function pSys(i) {
      const ang = aa[i] + sysRot + (still ? 0 : time * 0.012 * aw[i]), r = (ar[i] + (ar2[i] - ar[i]) * oE) * RSe;
      const x = Math.cos(ang) * r, z = Math.sin(ang) * r, z2 = z * cA;
      if (z2 > FA * 0.8) { oX = oY = -99; oS = oA = 0; return; }
      const s = FA / (FA - z2);
      oX = cxA + x * s; oY = cyA + z * sA * s; oS = size[i] * (0.5 + 0.62 * s);
      // once the system is in order every song is a clear mark on its year, the unplayed ones too
      const b0 = i < N ? (base[i] < 0.6 ? base[i] + (0.6 - base[i]) * 0.6 * oE : base[i]) : 0.42 * (1 - 0.4 * oE);
      oA = b0 * (0.5 + 0.5 * smooth(-RSe, RSe * 0.4, z2));
    }
    // the page's own words: canvas labels stay out of that box
    const inKeep = (X, Y) => { const k = opts.keepOut?.(); return !!k && X > k[0] && X < k[2] && Y > k[1] && Y < k[3]; };
    function ringPoint(r, ang) {
      const x = Math.cos(ang) * r * RSe, z = Math.sin(ang) * r * RSe, z2 = z * cA;
      if (z2 > FA * 0.8) return false;
      const s = FA / (FA - z2); oX = cxA + x * s; oY = cyA + z * sA * s; return true;
    }
    function ringPath(c, r, steps) {
      c.beginPath();
      let pen = false;
      for (let j = 0; j <= steps; j++) {
        if (!ringPoint(r, j / steps * TAU)) { pen = false; continue; }
        if (pen) c.lineTo(oX, oY); else { c.moveTo(oX, oY); pen = true; }
      }
      c.stroke();
    }

    const keyOf = new Int32Array(M), xs = F(), ys = F(), ss = F();
    const KMAX = palette.length * (STEPS + 1) * ALEV;
    const counts = new Int32Array(KMAX + 1), orderBuf = new Int32Array(M);

    // where a song will be once the system has finished turning (into oX, oY): the tag picks its side from that,
    // so it does not change sides on the way
    function settled(i) {
      const eM = morph <= 0 ? 0 : easeIO(clamp01((morph - delay[i] * 0.42) / 0.58));
      let X = 0, Y = 0;
      if (eM < 1) { pGal(i); X = oX; Y = oY; }
      if (eM > 0) {
        const was = sysRot; sysRot -= swingNow; pSys(i); sysRot = was;
        if (eM < 1) { const dx = oX - X, dy = oY - Y, k = Math.sin(Math.PI * eM) * 0.2; X += dx * eM - dy * k; Y += dy * eM + dx * k; } else { X = oX; Y = oY; }
      }
      oX = X; oY = Y;
    }

    function frame() {
      const now = performance.now(), dt = Math.min(0.05, (now - last) / 1000); last = now; dtF = dt;
      if (swapT < Math.max(RET, swapDur)) { swapT += dt; dirty = true; }
      if (!still) { time += dt; rot += dt * 0.045; }
      if (Math.abs(rotV) > 0.00005) { rot += rotV; drag += rotV; rotV *= 0.94; dirty = true; }
      if (still && !dirty) return;
      dirty = false;
      draw();
    }

    function draw() {
      const c = ctx;
      c.setTransform(dpr, 0, 0, dpr, 0, 0);
      c.globalCompositeOperation = 'source-over';
      c.fillStyle = GROUND; c.fillRect(0, 0, W, H);
      const mE = easeIO(clamp01(morph));
      oE = easeIO(clamp01(order));
      sA = lerp(0.4, 0.68, oE); cA = Math.sqrt(1 - sA * sA); RSe = RS * lerp(1, H > W * 1.15 ? 0.72 : 0.9, oE);
      // what the songs that stay behind do while others fly to the page: dim (an album opens), fade (the calendar)
      const away = dock.others === 'fade' ? 1 - smooth(0.05, 0.7, open) : dock.others === 'dim' ? 1 - 0.8 * smooth(0.08, 0.6, open) : 1;
      const dim = away * (1 - veil);
      const sp = star;
      cr = Math.cos(rot); sr = Math.sin(rot);
      // a change of song under way: how far the bracket has got (tR, eased eR) and how much of the turn is still to come
      const swapping = swapT < Math.max(RET, swapDur);
      const tR = swapping ? clamp01(swapT / RET) : 1, eR = glide ? easeIO(tR) : easeOut(tR);
      swingNow = swapping && swapT < swapDur ? swing0 * (1 - easeIO(swapT / swapDur)) : 0;
      // the followed song is held up and to the right; on a tall screen nearer straight up, so it never leaves the side
      sysRot = (H > W * 1.15 ? -1.34 : -0.97) - aa[sp] - (still ? 0 : time * 0.012 * aw[sp]) + drag * 0.5 + swingNow;

      // a few fixed stars
      const introA = smooth(0.5, 0.9, intro);
      c.fillStyle = ink(1);
      for (const [u, v, s, a, p] of BG) {
        c.globalAlpha = a * away * introA * (still ? 1 : 0.75 + 0.25 * Math.sin(time * 0.8 + p));
        c.fillRect(u * W, v * H, s, s);
      }
      c.globalAlpha = 1;

      // what the system is drawn on: the decade bands, and once it is ordered the year orbits, the axes and a scale
      c.lineWidth = 1;
      if (mE > 0.02) {
        const al = mE * mE * away * (1 - veil * 0.45);   // the structure stays clearer than the songs behind a column
        c.strokeStyle = ink(lerp(0.11, 0.2, oE) * al);
        for (let k = 0; k <= K; k++) ringPath(c, edge[k], 160);
        if (oE > 0.02) {
          c.strokeStyle = ink(0.07 * oE * al);
          for (let k = 0; k < K; k++) for (let y = 0; y < 10; y++) ringPath(c, yearR(k, y), 96);
          c.strokeStyle = ink(0.1 * oE * al);
          c.beginPath();
          for (const ang of [0, TAU / 4]) { if (ringPoint(1.12, ang)) { c.moveTo(oX, oY); if (ringPoint(1.12, ang + Math.PI)) c.lineTo(oX, oY); } }
          c.stroke();
          c.strokeStyle = ink(0.34 * oE * al);
          c.beginPath();
          for (let j = 0; j < 72; j++) {
            const ang = j / 72 * TAU;
            if (!ringPoint(1.012, ang)) continue;
            const X0 = oX, Y0 = oY;
            if (ringPoint(j % 6 ? 1.03 : 1.055, ang)) { c.moveTo(X0, Y0); c.lineTo(oX, oY); }
          }
          c.stroke();
        }
        c.font = `10.5px ${MONO}`; c.textBaseline = 'middle'; c.textAlign = 'right';
        try { c.letterSpacing = '0.08em'; } catch (e) { /* older browsers draw it unspaced */ }
        for (let k = 0; k < K; k++) {
          if (!ringPoint(edge[k], TAU / 4)) continue;
          if (oX < 70 || oX > W - 20 || oY < 100 || oY > H - 96 || inKeep(oX, oY)) continue;
          c.fillStyle = ink(lerp(0.62, 0.8, oE) * al); c.fillText(rings[k].toUpperCase(), oX - 12, oY);
          c.fillStyle = ink(0.5 * al); c.fillRect(oX - 7, oY, 7, 1);
        }
        if (ringPoint(0, 0)) { c.fillStyle = ink(0.5 * al); c.fillRect(oX - 6, oY, 13, 1); c.fillRect(oX, oY - 6, 1, 13); }
        // the wishlist: not in the library yet, so it waits on an orbit outside the newest decade
        if (wantA > 0.01 && wantN > 0) {
          const wa = wantA * away * mE;
          c.strokeStyle = ink(0.3 * wa);
          c.beginPath();
          for (let j = 0; j < 120; j += 2) {
            if (!ringPoint(1.2, j / 120 * TAU)) continue;
            const X0 = oX, Y0 = oY;
            if (ringPoint(1.2, (j + 1) / 120 * TAU)) { c.moveTo(X0, Y0); c.lineTo(oX, oY); }
          }
          c.stroke();
          c.strokeStyle = ink(0.85 * wa);
          const n = Math.min(wantN, 40);
          for (let k = 0; k < n; k++) if (ringPoint(1.2, (k + 0.5) / n * TAU + (still ? 0 : time * 0.008))) c.strokeRect(Math.round(oX) - 3.5, Math.round(oY) - 3.5, 7, 7);
        }
      }

      // the points
      counts.fill(0);
      let n = 0, sX0 = -99, sY0 = -99, starE = 0;
      for (let i = 0; i < M; i++) {
        let X = 0, Y = 0, sz = 0, a = 0, white = 0;
        const eM = morph <= 0 ? 0 : easeIO(clamp01((morph - delay[i] * 0.42) / 0.58));
        if (eM < 1) {
          pGal(i); X = oX; Y = oY; sz = oS; a = i < NG ? oA : 0;
          if (intro < 1) {
            const eI = hasWord ? easeIO(clamp01((intro - 0.46 - ph[i] * 0.16) / 0.38)) : smooth(0.3, 1, intro);
            if (eI < 1 && hasWord) {
              const X0 = cxW + wx[i] * WW, Y0 = cyW + wy[i] * WW, dx = X - X0, dy = Y - Y0, k = Math.sin(Math.PI * eI) * 0.3;
              X = X0 + dx * eI - dy * k; Y = Y0 + dy * eI + dx * k;
              sz = lerp(i < N ? 1.7 : 1.3, sz, eI); a = lerp(0.95 * smooth(0, 0.16, intro - wd[i] * 0.14), a, eI); white = 1 - eI;
            } else if (eI < 1) a *= eI;
          }
        }
        if (eM > 0) {
          pSys(i);
          if (eM < 1) {
            const dx = oX - X, dy = oY - Y, k = Math.sin(Math.PI * eM) * 0.2;
            X += dx * eM - dy * k; Y += dy * eM + dx * k; sz = lerp(sz, oS, eM); a = lerp(a, oA, eM);
          } else { X = oX; Y = oY; sz = oS; a = oA; }
        }
        if (i < N) {
          // the followed song is a bigger, brighter dot; the one before it gives that up as the bracket leaves
          if (i === sp) { sX0 = X; sY0 = Y; sz = lerp(sz, Math.max(sz, 3.6), eR); if (intro >= 1) a = lerp(a, Math.max(a, 0.95), eR); }
          else if (i === star0 && eR < 1) { sz = lerp(sz, Math.max(sz, 3.6), 1 - eR); a = lerp(a, Math.max(a, 0.95), 1 - eR); }
          let lit = 1;
          if (spotAny) { if (spot[i]) { a = Math.max(a, 0.92); sz *= 1.3; } else lit = 0.28; }
          const b = dIdx[i];
          let eo = 0;
          if (open > 0 && b >= 0) eo = easeIO(clamp01((open - dock.lag - (dock.spread ? ph[i] * dock.spread : b * dock.step)) / dock.span));
          if (eo > 0) {
            X = lerp(X, dX[b], eo); Y = lerp(Y, dY[b], eo); sz = lerp(sz, dock.size, eo); a = lerp(a, 1, eo);
            if (i === sp) starE = eo;
          } else if (i !== sp) a *= (b >= 0 ? 1 - veil * 0.4 : dim) * lit;
          else if (dock.others === 'fade') a *= away;
          px[i] = X; py[i] = Y; pa[i] = a;
        } else a *= dim;
        if (a < 0.03 || X < -8 || Y < -8 || X > W + 8 || Y > H + 8) continue;
        const k = (slot[i] * (STEPS + 1) + Math.round(white * STEPS)) * ALEV + Math.max(0, Math.min(ALEV - 1, Math.round(a * ALEV) - 1));
        keyOf[n] = k; xs[n] = X; ys[n] = Y; ss[n] = sz; counts[k + 1]++; n++;
      }
      c.globalCompositeOperation = small ? 'source-over' : 'lighter';
      for (let k = 1; k <= KMAX; k++) counts[k] += counts[k - 1];
      for (let j = 0; j < n; j++) orderBuf[counts[keyOf[j]]++] = j;
      let cur = -1;
      for (let q = 0; q < n; q++) {
        const j = orderBuf[q], k = keyOf[j];
        if (k !== cur) { c.fillStyle = style(k); cur = k; }
        const h = ss[j];
        c.fillRect(xs[j] - h / 2, ys[j] - h / 2, h, h);
      }
      c.globalCompositeOperation = 'source-over';

      // the albums Doctor has a problem with: an amber ring round their dot
      if (markA > 0.01 && marks.length) {
        c.strokeStyle = `rgba(${WARN},${(0.95 * markA).toFixed(2)})`; c.lineWidth = 1;
        for (const i of marks) { if (pa[i] > 0.05) c.strokeRect(Math.round(px[i]) - 6.5, Math.round(py[i]) - 6.5, 13, 13); }
      }

      // the followed song: a bracket around it and a leader out to its tag (the tag itself is on the page)
      const onStage = (X, Y) => X > -20 && X < W + 20 && Y > -20 && Y < H + 20;
      const moving = tR < 1, sx = moving && glide ? lerp(fromX, px[sp], eR) : px[sp], sy = moving && glide ? lerp(fromY, py[sp], eR) : py[sp];
      const vis = pa[sp] > 0.05 && onStage(sx, sy), introK = smooth(0.92, 1, intro), retA = vis ? introK : 0;
      // The tag hangs off the bracket. During a change it keeps the old words, place and side until they have faded
      // (TEXT), then takes the new ones on the side the song will end on, so it never changes sides on the way.
      const old = moving && !glide && tR < TEXT;   // still beside the song before this one
      const tx = old ? px[star0] : sx, ty = old ? py[star0] : sy;
      let flipX = tx > W - Math.min(360, W * 0.6), flipY = ty < 170;
      if (swapping && tR < TEXT) { flipX = fl0x; flipY = fl0y; }
      else if (swapping) { settled(sp); flipX = oX > W - Math.min(360, W * 0.6); flipY = oY < 170; }
      const seen = old ? oldShown && pa[star0] > 0.05 && onStage(tx, ty) : vis;
      const tagK = !moving ? 1 : tR < TEXT ? 1 - tR / TEXT : smooth(glide ? 0.55 : 0.4, 1, tR);
      const r = lerp(11, 7, starE), dx = flipX ? -1 : 1, dy = flipY ? 1 : -1;
      const bracket = (X, Y, q, al) => {
        c.strokeStyle = ink(0.92 * al); c.lineWidth = 1; c.beginPath();
        for (const ux of [-1, 1]) for (const uy of [-1, 1]) { c.moveTo(X + ux * q, Y + uy * (q - 4)); c.lineTo(X + ux * q, Y + uy * q); c.lineTo(X + ux * (q - 4), Y + uy * q); }
        c.stroke();
      };
      // gliding, it is one bracket on its way; otherwise a new one closes on the new song while the old one fades where it was
      const inA = moving && !glide ? smooth(0, 0.5, tR) : 1;
      if (retA * inA > 0.01) bracket(sx, sy, r + (moving && !glide ? 14 * (1 - eR) : 0), retA * inA);
      if (moving && !glide && oldShown && pa[star0] > 0.05 && onStage(px[star0], py[star0])) bracket(px[star0], py[star0], r, introK * (1 - smooth(0, 0.45, tR)));
      // The page's own words (the headline, the count) can be where the tag would go. It moves up or down clear of
      // them, whichever is nearer and still on the screen, and the leader is drawn longer to reach it.
      let liftTo = 0;
      const room = seen ? opts.tagRoom?.() : null;
      if (room && room.keep) {
        const k = room.keep, m = 12, ax0 = tx + dx * (r + 60), top = ty + dy * (r + 20) - 14;
        const X0 = Math.max(10, Math.min(W - room.w - 10, flipX ? ax0 - room.w : ax0));
        if (X0 < k[2] && X0 + room.w > k[0] && top < k[3] + m && top + room.h > k[1] - m) {
          const up = k[1] - m - room.h - top, down = k[3] + m - top;
          const upOk = top + up > 96, downOk = top + down + room.h < Math.min(H - 8, room.floor ?? H);
          liftTo = upOk && (!downOk || -up <= down) ? up : downOk ? down : up;
        }
      }
      // it slides there; unseen (or with motion off) it is simply there
      if (still || introK * lead * tagK < 0.03 || Math.abs(liftTo - lift) < 0.5) lift = liftTo;
      else { lift += (liftTo - lift) * (1 - Math.exp(-dtF * 9)); dirty = true; }
      const tagY = ty + dy * (r + 20) + lift, ly = tagY < ty ? -1 : 1;
      if (seen && lead > 0.01 && introK * tagK > 0.01) {
        c.strokeStyle = ink(0.5 * introK * lead * tagK); c.lineWidth = 1; c.beginPath();
        c.moveTo(tx + dx * r, ty + ly * r); c.lineTo(tx + dx * (r + 20), tagY); c.lineTo(tx + dx * (r + 52), tagY); c.stroke();
      }
      retX = sx; retY = sy; retSeen = retA * inA > 0.01; retFx = flipX; retFy = flipY;

      // the most played songs as marked sites, once the system has formed
      const sa = smooth(0.85, 1, mE) * (1 - smooth(0.05, 0.3, open)) * sitesA;
      if (sa > 0.02) {
        c.font = `10.5px ${MONO}`; c.textBaseline = 'middle'; c.textAlign = 'left';
        const placed = [{ X: tx + dx * 160, Y: ty + dy * 40 + lift, w: 380, h: 110 }];
        for (const i of sites) {
          if (i === sp || pa[i] < 0.3) continue;
          const X = px[i], Y = py[i];
          if (X < 40 || X > W - 260 || Y < 120 || Y > H - 110 || inKeep(X, Y) || inKeep(X + 200, Y)) continue;
          if (placed.some((p) => Math.abs(p.X - X) < p.w && Math.abs(p.Y - Y) < p.h)) continue;
          placed.push({ X, Y, w: 240, h: 22 });
          const title = tracks[i].title.length > 26 ? tracks[i].title.slice(0, 25) + '…' : tracks[i].title;
          const k = sa * (i === star0 && moving ? eR : 1);   // the song just left gets its site mark back as the bracket goes
          c.strokeStyle = ink(0.7 * k); c.beginPath(); c.arc(X, Y, 5.5, 0, TAU); c.stroke();
          c.fillStyle = ink(0.32 * k); c.fillRect(X + 8, Y, 34, 1);
          c.fillStyle = ink(0.72 * k); c.fillText(title.toUpperCase(), X + 48, Y);
        }
      }
      if (hover >= 0 && hover !== sp && pa[hover] > 0.05) { c.strokeStyle = ink(0.8); c.beginPath(); c.arc(px[hover], py[hover], 8, 0, TAU); c.stroke(); }
      if (hover >= 0 && opts.tip) placeTip(hover);
      opts.onFrame?.({ x: sx, y: sy, seen, ax: tx + dx * (r + 60), ay: tagY, flipX, flipY, x0: sX0, y0: sY0, tagK, swapped: tR >= TEXT });
    }

    /* ---------------------------------------------------------------- input: drag turns it, a click picks a song */
    let down = null;
    const local = (e) => { const r = canvas.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
    function nearest(x, y, maxD) {
      let best = -1, bd = maxD * maxD;
      const test = (i) => { if (pa[i] < 0.08) return; const ddx = px[i] - x, ddy = py[i] - y, d = ddx * ddx + ddy * ddy; if (d < bd) { bd = d; best = i; } };
      if (pickMode === 'marks') marks.forEach(test); else for (let i = 0; i < N; i++) test(i);
      return best;
    }
    function placeTip(i) { opts.tip.style.transform = `translate(${px[i]}px, ${py[i]}px) translate(-50%, calc(-100% - 16px))`; }
    function setHover(i) {
      if (i === hover) return;
      hover = i; dirty = true;
      const tip = opts.tip; if (!tip) return;
      if (i < 0) { tip.style.opacity = '0'; canvas.style.cursor = ''; return; }
      tip.innerHTML = opts.tipText ? opts.tipText(tracks[i], pickMode) : `${esc(tracks[i].title)} <span>/ ${esc(tracks[i].artist)}</span>`;
      tip.style.opacity = '1'; canvas.style.cursor = 'pointer'; placeTip(i);
    }
    const pickable = () => intro >= 1 && pickMode !== 'none' && (pickMode === 'marks' || open < 0.05);
    function onDown(e) { const [x, y] = local(e); down = { x, y, lx: x, t: performance.now(), moved: false, id: e.pointerId }; rotV = 0; }
    function onMove(e) {
      const [x, y] = local(e);
      if (down && down.id === e.pointerId) {
        if (!down.moved && Math.hypot(x - down.x, y - down.y) > 6) { down.moved = true; canvas.classList.add('dragging'); try { canvas.setPointerCapture(e.pointerId); } catch (_) { /* fine */ } }
        if (down.moved) { const k = (x - down.lx) * 0.006; rot += k; drag += k; rotV = k; down.lx = x; dirty = true; setHover(-1); }
        return;
      }
      if (e.pointerType === 'mouse') setHover(pickable() ? nearest(x, y, pickMode === 'marks' ? 16 : 12) : -1);
    }
    function onUp(e) {
      canvas.classList.remove('dragging');
      if (!down || down.id !== e.pointerId) return;
      const tap = !down.moved && performance.now() - down.t < 500, { x, y } = down; down = null;
      if (tap && pickable()) { const i = nearest(x, y, e.pointerType === 'mouse' ? 16 : 26); if (i >= 0) { setHover(-1); opts.onPick?.(tracks[i], i, pickMode, [px[i], py[i]]); } }
    }
    canvas.addEventListener('pointerdown', onDown);
    canvas.addEventListener('pointermove', onMove);
    canvas.addEventListener('pointerup', onUp);
    canvas.addEventListener('pointercancel', () => { down = null; canvas.classList.remove('dragging'); });
    canvas.addEventListener('pointerleave', () => { if (!down) setHover(-1); });

    const io = new IntersectionObserver(([en]) => { visible = en.isIntersecting; sync(); }, { threshold: 0 });
    io.observe(canvas);
    const onVis = () => sync();
    document.addEventListener('visibilitychange', onVis);
    function sync() {
      const want = visible && !document.hidden;
      if (want && !running) { running = true; last = performance.now(); dirty = true; gsap.ticker.add(frame); }
      else if (!want && running) { running = false; gsap.ticker.remove(frame); }
    }
    sync();
    draw();

    const set = (cur, v) => { if (cur !== v) dirty = true; return v; };
    return {
      tracks, count: N, dust: D, rings, decs, decades: decs.length,
      setWord(w) {
        if (!w || !w.pts.length) return;
        const n = w.pts.length / 2;
        for (let i = 0; i < M; i++) { const j = Math.floor(rnd() * n) * 2; wx[i] = (w.pts[j] + rnd() * 2 - w.cw / 2) / w.cw; wy[i] = (w.pts[j + 1] + rnd() * 2 - w.ch / 2) / w.cw; wd[i] = w.pts[j] / w.cw; }
        let top = w.ch; for (let j = 1; j < w.pts.length; j += 2) if (w.pts[j] < top) top = w.pts[j];
        wTop = (top - w.ch / 2) / w.cw;
        hasWord = true; dirty = true;
      },
      // how far down the canvas the wordmark's letters begin
      wordTop() { return cyW + wTop * WW; },
      setIntro(v) { intro = v; dirty = true; },
      setMorph(v) { morph = set(morph, v); },
      setOpen(v) { if (v !== open) { open = v; dirty = true; if (v > 0.05 && pickMode !== 'marks') setHover(-1); } },
      setLead(v) { lead = set(lead, v); },
      setOrder(v) { order = set(order, v); },
      setVeil(v) { veil = set(veil, v); },
      setSites(v) { sitesA = set(sitesA, v); },
      setStar(i) {
        if (i < 0 || i >= N || i === star) return;
        if (!still) {
          // start from where things are now (also when this comes in the middle of the last change): the system keeps
          // its angle and turns the short way round, the bracket leaves from where it is drawn
          const d = (aa[i] - aa[star]) + time * 0.012 * (aw[i] - aw[star]) + swingNow;
          swing0 = ((d + Math.PI) % TAU + TAU) % TAU - Math.PI;
          swapDur = lerp(0.7, 1.4, Math.abs(swing0) / Math.PI); swapT = 0;
          // glide only where the map is not about to turn under the bracket: while this song is still in the constellation
          const inSystem = morph <= 0 ? 0 : easeIO(clamp01((morph - delay[i] * 0.42) / 0.58));
          oldShown = retSeen; glide = retSeen && inSystem < 0.5; fromX = retX; fromY = retY; fl0x = retFx; fl0y = retFy;
        }
        star0 = star; star = i; dirty = true;
      },
      star: () => star,
      indexOf: (t) => tracks.indexOf(t),
      // idx[k] is a song (or -1), xs2/ys2 where it goes on the stage; how: when it leaves and what the others do
      setDocks(idx, xs2, ys2, how) {
        dIdx.fill(-1); dN = idx.length; dX = xs2; dY = ys2;
        for (let k = 0; k < dN; k++) if (idx[k] >= 0 && idx[k] < N) dIdx[idx[k]] = k;
        dock = Object.assign({ lag: 0, span: 1, step: 0, spread: 0, size: 5, others: 'dim' }, how);
        dirty = true;
      },
      setMarks(list) { marks = list.filter((i) => i >= 0 && i < N); dirty = true; },
      setMarkAlpha(v) { markA = set(markA, v); },
      setSpot(list) { spot.fill(0); spotAny = !!(list && list.length); if (spotAny) for (const i of list) if (i >= 0 && i < N) spot[i] = 1; dirty = true; },
      setWanted(n, a) { if (n !== wantN || a !== wantA) { wantN = n; wantA = a; dirty = true; } },
      setPick(mode) { if (mode !== pickMode) { pickMode = mode; setHover(-1); } },
      redraw() { dirty = true; },
      destroy() { running = false; gsap.ticker.remove(frame); io.disconnect(); ro.disconnect(); document.removeEventListener('visibilitychange', onVis); },
    };
  }

  /* The wordmark as a cloud of points: where the letters of ATLAS are, on a strip 1400 wide. */
  function sampleWord() {
    const cw = 1400, ch = 400, cv = document.createElement('canvas');
    cv.width = cw; cv.height = ch;
    const x = cv.getContext('2d', { willReadFrequently: true });
    const face = '"Agency FB", "Arial Narrow", "Roboto Condensed", sans-serif';
    let fs = 400;
    x.font = `700 ${fs}px ${face}`;
    try { x.letterSpacing = '16px'; } catch (e) { /* drawn unspaced */ }
    const w = x.measureText('ATLAS').width;
    if (w > cw * 0.94) { fs = Math.floor(fs * cw * 0.94 / w); x.font = `700 ${fs}px ${face}`; }
    x.fillStyle = '#fff'; x.textAlign = 'center'; x.textBaseline = 'alphabetic';
    x.fillText('ATLAS', cw / 2 + 8, ch / 2 + fs * 0.36);
    const d = x.getImageData(0, 0, cw, ch).data, pts = [];
    for (let yy = 0; yy < ch; yy += 2) for (let xx = 0; xx < cw; xx += 2) if (d[(yy * cw + xx) * 4 + 3] > 128) pts.push(xx, yy);
    return { pts, cw, ch };
  }

  /* ---------------------------------------------------------------- which song to follow */
  // Plays come from the listening history where it knows more than Navidrome's own count (an imported history does).
  let heard = null;
  function playsOf(t) {
    if (!heard || heard.n !== L.ts.length) {
      const by = new Map();
      for (let i = 0; i < L.ti.length; i++) { const x = L.ti[i] >= 0 && db.tracks[L.ti[i]]; if (x) by.set(x, (by.get(x) || 0) + 1); }
      heard = { n: L.ts.length, by };
    }
    return Math.max(t.plays || 0, heard.by.get(t) || 0);
  }
  // "Now" is the newest listen, which can be later than the library's last build.
  const latest = () => Math.max(S.now, L.ts.length ? L.ts[L.ts.length - 1] : 0);
  const weekStart = () => latest() - 7 * DAY;
  function pickStar() {
    const from = weekStart(), c = new Map();
    for (let i = L.ts.length - 1; i >= 0 && L.ts[i] > from; i--) {
      const k = L.ti[i]; if (k < 0 || !db.tracks[k]) continue;
      const e = c.get(k); if (e) e[0]++; else c.set(k, [1, L.ts[i]]);   // newest first, so [1] is its latest play
    }
    let best = -1, bn = 0, bl = 0;
    for (const [k, [n, at]] of c) if (n > bn || (n === bn && at > bl)) { best = k; bn = n; bl = at; }
    if (best >= 0) return { t: db.tracks[best], why: `${bn} ${bn === 1 ? 'play' : 'plays'}`, tag: 'Most played this week' };
    for (let i = L.ts.length - 1; i >= 0; i--) if (L.ti[i] >= 0 && db.tracks[L.ti[i]]) return { t: db.tracks[L.ti[i]], why: A.when(L.ts[i]), tag: 'Last played' };
    let top = db.tracks[0]; for (const t of db.tracks) if (playsOf(t) > playsOf(top)) top = t;
    return { t: top, why: `${A.fmtN(playsOf(top))} plays`, tag: 'Most played' };
  }

  /* ---------------------------------------------------------------- the log: what the services behind Atlas last did */
  function logLines(cos) {
    const t = db.totals(), out = [], p = (svc, msg) => out.push([svc, msg]);
    const stamp = (ts) => { const d = new Date(ts * 1000); return `${A.MONTHS[d.getMonth()]} ${String(d.getDate()).padStart(2, '0')} ${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`; };
    p('atlas', `library index ready: ${A.fmtN(t.songs)} songs, ${A.fmtN(t.albums)} albums, ${A.fmtN(t.artists)} artists`);
    if (!A.live) p('atlas', 'sample library, prototype data');
    p('map', A.live ? (S.hasMap ? 'songs placed by how they sound' : 'no sound analysis yet, songs placed by genre') : 'sample sound map');
    const fresh = S.albums.filter((a) => a.added > S.now - 30 * DAY).sort((x, y) => y.added - x.added);
    if (fresh.length) {
      p('beets', `${fresh.length} ${fresh.length === 1 ? 'album' : 'albums'} imported in the last 30 days`);
      // an album's import date is kept to the day (UTC), so no time of day is shown for it
      const day = (ts) => { const d = new Date(ts * 1000); return `${A.MONTHS[d.getUTCMonth()]} ${String(d.getUTCDate()).padStart(2, '0')}`; };
      fresh.slice(0, 4).reverse().forEach((a) => p('beets', `${day(a.added)}  ${a.title} / ${a.artist}`));
    }
    const D = S.doctor, r = D && D.run;
    if (D && D.offline) p('doctor', 'not answering');
    else if (r) {
      if (r.running) p('doctor', 'checking the library now');
      p('doctor', r.finished ? `checked ${A.fmtN(A.live ? r.files || r.checked : r.checked)} ${A.live ? 'songs' : 'albums'} ${A.when(r.finished)}` : 'no check finished yet');
      const n = A.doc.albumCount();
      p('doctor', `${n} ${n === 1 ? 'album needs' : 'albums need'} a fix${r.next ? `, next check at ${r.next}` : ''}`);
    }
    p('wishlist', `${S.wants.length} on the list, ${A.want.open().length} still wanted`);
    if (L.ts.length) p('listens', `${A.fmtN(L.ts.length)} loaded, the first on ${stamp(L.ts[0])} ${new Date(L.ts[0] * 1000).getFullYear()}`);
    p('render', `${A.fmtN(cos.count)} songs drawn of ${A.fmtN(t.songs)}, ${cos.decades} ${cos.decades === 1 ? 'decade' : 'decades'}`);
    const tail = [];
    for (let i = L.ts.length - 1; i >= 0 && tail.length < 48; i--) {
      const s = L.ti[i] >= 0 ? db.tracks[L.ti[i]] : L.outside[L.to[i]];
      if (s && s.title) tail.push(['listen', `${stamp(L.ts[i])}  ${s.title} / ${s.artist}`]);
    }
    return { boot: out, tail: tail.reverse() };
  }

  /* ---------------------------------------------------------------- what a stretch of the listening history holds */
  const dkey = (ts) => { const d = new Date(ts * 1000); return d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate(); };
  function stretch(from, to) {
    const [a, b] = A.listenRange(from, to), songs = new Map(), arts = new Map(), fams = new Map(), hours = new Array(24).fill(0);
    let secs = 0, outside = 0;
    for (let i = a; i < b; i++) {
      const lib = L.ti[i] >= 0, s = lib ? db.tracks[L.ti[i]] : L.outside[L.to[i]];
      if (!s) continue;
      const k = lib ? 't' + L.ti[i] : 'o' + L.to[i], e = songs.get(k);
      if (e) e.n++; else songs.set(k, { s, n: 1, first: L.ts[i], lib });
      arts.set(s.artist, (arts.get(s.artist) || 0) + 1);
      if (lib) { fams.set(s.fam, (fams.get(s.fam) || 0) + 1); secs += s.len || 0; } else outside++;
      hours[new Date(L.ts[i] * 1000).getHours()]++;
    }
    const desc = (x, y) => y[1] - x[1];
    return { n: b - a, songs: [...songs.values()].sort((x, y) => y.n - x.n || x.first - y.first), arts: [...arts].sort(desc), fams: [...fams].sort(desc), hours, secs, outside };
  }

  /* ---------------------------------------------------------------- the page */
  const CHAPTERS = ['Constellation', 'System', 'Album', 'Wanted', 'New', 'Issues', 'People', 'Listening'];
  const SVG_PLUS = '<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>';
  const SVG_FIND = '<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/></svg>';
  function html(t, cal, tiles) {
    const people = db.whoList.filter((w) => w.kind === 'person').length, r = S.doctor.run;
    return `<div class="lab" id="lab" data-time="void">
      <div class="lab__sky" id="labSky">
        <canvas class="lab__canvas" aria-label="A map of ${A.fmtN(t.songs)} songs, one dot each. Drag sideways to turn it, click a dot to follow that song."></canvas>
        <div class="lab__term" aria-hidden="true"><div class="lab__log" id="labLog"></div></div>
        <div class="lab__rule" aria-hidden="true"></div>
        <dl class="lab__read lab__mono" id="labRead" aria-hidden="true"></dl>
        <div class="lab__tip" aria-hidden="true"></div>
        <div class="lab__tag" id="labTag" aria-hidden="true"></div>
        <div class="lab__stagebar" aria-hidden="true"><span class="lab__mono" id="labStage"></span><span class="lab__dashes" id="labDashes">${'<i></i>'.repeat(CHAPTERS.length)}</span></div>
      </div>
      <div class="lab__hud"><header class="lab__mark" id="labMark"><h1>Atlas</h1><p class="lab__mono">${A.live ? '' : 'Sample library '}<i>/</i> Home</p></header></div>
      <div class="lab__turn" id="labTurn" aria-hidden="true"></div>
      <div class="lab__flow">
        <section class="lab__act" id="labAct" aria-label="Your library as one system, and one song in it">
          <div class="lab__stage">
            <p class="sr-only" id="labFollow" role="status"></p>
            <div class="lab__cap" id="labHero"><h2 class="lab__h">Every dot is a song</h2><p class="lab__mono">Drag to turn <b>/</b> ${A.touch ? 'Tap' : 'Click'} a dot to follow it <b>/</b> Scroll to go with it</p></div>
            <div class="lab__cap lab__cap--count" id="labCount"><p class="lab__mega num">${A.fmtN(t.songs)}</p><h2 class="lab__h">Songs</h2>
              <p class="lab__mono"><b>${A.fmtN(t.albums)}</b> albums <i>/</i> <b>${A.fmtN(t.artists)}</b> artists <i>/</i> <b>${t.genres}</b> genres <i>/</i> <b>${A.fmtN(Math.round(t.hours))}</b> hours</p>
              <p class="lab__mono lab__note">Orbits by decade, oldest at the centre</p></div>
            <div class="lab__cap lab__cap--song" id="labSong"></div>
            <div class="lab__album" id="labAlbum"></div>
          </div>
        </section>
        <section class="lab__sec" id="labWish" aria-labelledby="labWishT"><div class="lab__col" id="labWishCol">
          <h2 class="lab__h" id="labWishT">Wanted</h2>
          <p class="lab__mono" id="labWishLine"></p>
          <p class="lab__lede">Not in the library yet, so they wait on an orbit outside it. Add one here and Doctor checks the download when it lands.</p>
          <ul class="lab__wants" id="labWants"></ul>
          <div class="field" id="labWishField">${SVG_PLUS}<input id="labWishQ" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" placeholder="Type an album or an artist" aria-label="Album to add to the wishlist" role="combobox" aria-expanded="false" aria-controls="labWishRes" aria-autocomplete="list"></div>
          <div class="wish__res" id="labWishRes" role="listbox" aria-label="Matches from MusicBrainz"></div>
          <p class="lab__mono lab__note">Matches come from MusicBrainz · an ID or a link works too</p>
          <div class="lab__acts"><a class="lab__open" href="#wishlist">Open the wishlist</a></div>
        </div></section>
        <section class="lab__sec" id="labNew" aria-labelledby="labNewT"><div class="lab__col" id="labNewCol"></div></section>
        <section class="lab__sec" id="labIssues" aria-labelledby="labIssuesT"><div class="lab__col" id="labIssuesCol"></div></section>
        <section class="lab__sec" id="labPeople" aria-labelledby="labPeopleT"><div class="lab__col" id="labPeopleCol">
          <h2 class="lab__h" id="labPeopleT">The people behind your records</h2>
          <p class="lab__mono"><b>${A.fmtN(S.artists.length)}</b> artists <i>/</i> <b>${A.fmtN(people)}</b> producers, engineers and players <i>/</i> <b>${A.fmtN(S.albums.length)}</b> albums</p>
          <p class="lab__lede">${A.touch ? 'Each has a part of the system: the albums they worked on, by decade.' : 'Point at someone and their part of the system lights up.'}</p>
          <ul class="lab__people" id="labPeopleList"></ul>
          <div class="field" id="labPField">${SVG_FIND}<input id="labPQ" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" placeholder="Search for someone" aria-label="Search for someone"></div>
          <div class="lab__found" id="labPRes"></div>
          <div class="lab__acts"><a class="lab__open" href="#connections">Open the connections map</a><a class="lab__open lab__open--quiet" href="#people">Everyone</a></div>
        </div></section>
        <section class="lab__listen" id="labListen" aria-labelledby="labListenT">
          <div class="lab__lstage" id="labCalStage">
            <h2 class="lab__h" id="labListenT">Your listening</h2>
            <p class="lab__mono"><b>${A.fmtN(cal.total)}</b> listens in the last year <i>/</i> each song lands on the day you last played it</p>
            <div class="cal" id="labCal" tabindex="0" role="group" aria-label="Listening calendar. Arrow keys move the day; what you played shows below.">${cal.html}</div>
            <div class="lab__lfoot"><p class="lab__mono lab__starnote" id="labStarNote"></p>
              <div class="cal__legend" aria-hidden="true">Fewer <i style="background:var(--heat0)"></i><i style="background:var(--heat1)"></i><i style="background:var(--heat2)"></i><i style="background:var(--heat3)"></i><i style="background:var(--heat4)"></i> More</div></div>
          </div>
        </section>
      </div>
    </div>
    <section class="lab__hist" data-time="paper" id="labHist" aria-label="What you listened to">
      <div class="lab__in">
        <div class="lab__detail" id="labDetail"></div>
        <div class="lab__tiles">${tiles.map(([b, s]) => `<div><b class="lab__h">${b}</b><span class="lab__mono">${s}</span></div>`).join('')}</div>
        <div class="lab__acts"><a class="lab__open" href="#stats">See all your stats</a><a class="lab__open" href="#history">See every listen</a></div>
      </div>
    </section>
    <footer class="lab__footer" data-time="paper"><div class="lab__in lab__feet">
      <div><h3 class="lab__mono">This build</h3>${A.live
        ? `<p>Atlas 0.6 on your NAS.${S.generated ? ` Library built ${A.when(Date.parse(S.generated) / 1000)}.` : ''}</p><p>${S.hasMap ? 'The map places songs by how they sound.' : 'Songs sit by genre until the sound analysis reaches them.'}</p><p id="labCopies" hidden></p>`
        : '<p>Atlas 0.6, a prototype running on a sample library.</p><p>Covers are drawn for the demo. Names are real, the numbers are made up.</p>'}</div>
      <div><h3 class="lab__mono">Doctor</h3><p>${S.doctor.offline ? 'Doctor is not answering.' : r.finished ? `Checked ${A.fmtN(A.live ? r.files || r.checked : r.checked)} ${A.live ? 'songs' : 'albums'} ${A.when(r.finished)}.` : 'No check finished yet.'}</p>${r.next ? `<p>Next check at ${esc(r.next)}.</p>` : ''}<p><a href="#doctor">Open Doctor</a></p></div>
      <div><h3 class="lab__mono">Pages</h3><ul>${A.PAGES.filter(([id]) => id !== 'home').map(([, label, href]) => `<li><a href="${href}">${label}</a></li>`).join('')}</ul></div>
      <div><h3 class="lab__mono">Elsewhere</h3><ul><li><a href="https://music.tail37e969.ts.net/">Navidrome</a></li><li><a href="https://music.tail37e969.ts.net/doctor/">Doctor’s old pages</a></li><li><button type="button" id="labRebuild">Rebuild the map</button></li></ul></div>
    </div></footer>`;
  }

  A.pages.lab = {
    theme: 'void',
    title: '',
    needs: 'listens',
    render(main) {
      if (!db.tracks.length) { main.innerHTML = '<div class="page wrap"><div class="empty"><b>No songs yet</b><span>The map needs a library to draw.</span><a class="btn" href="#doctor">Open Doctor</a></div></div>'; return null; }
      let pick = pickStar();
      const t = db.totals(), cal = A.calendar(latest());
      const mates = (tr) => (db.album[tr.album]?.tracks || []).map((k) => db.track[k]).filter(Boolean);
      const issueKeys = () => [...A.doc.byAlbum().keys()].filter((k) => db.album[k] && !db.album[k].stub);
      main.innerHTML = html(t, cal, A.historyTiles ? A.historyTiles(cal) : []);
      const $ = (s) => main.querySelector(s);
      const lab = $('#lab'), sky = $('#labSky'), canvas = $('.lab__canvas'), tagEl = $('#labTag'), albumEl = $('#labAlbum');
      const heroEl = $('#labHero'), countEl = $('#labCount'), termEl = $('.lab__term'), logEl = $('#labLog'), readEl = $('#labRead'), songEl = $('#labSong');
      const actEl = $('#labAct'), issuesEl = $('#labIssues'), wishEl = $('#labWish'), newEl = $('#labNew'), newCol = $('#labNewCol'), peopleEl = $('#labPeople'), listenEl = $('#labListen');
      const issuesCol = $('#labIssuesCol'), wishCol = $('#labWishCol'), calStage = $('#labCalStage'), calBox = $('#labCal'), turnEl = $('#labTurn'), detailEl = $('#labDetail');
      let tagW = 0, tagH = 0, stageW = innerWidth, heroBox = null, tagFloor = 1e9;
      let p = 0, introV = A.reduced ? 1 : 0, introDone = A.reduced, openV = 0, tagA = 0, coverBox = null, lastChap = -1, heroOn = false, countOn = false, countBox = null;
      let geo = null, veil = 0, order = 0, issA = 0, wantA = 0, q = 0, dockMode = '', calDirty = true, theme = 'void', turnAt = null;
      let tagNext = null;   // the tag's words for the song just picked, put in once the bracket has left the old one
      let albumFresh = false;   // the album's rows have been measured for this opening

      const cos = Cosmos(canvas, {
        star: pick.t, tip: $('.lab__tip'), plays: playsOf,
        // the followed song's album and one song of every album with a problem are always among the dots drawn
        keep: [pick.t, ...mates(pick.t), ...issueKeys().map((k) => db.track[db.album[k].tracks[0]]).filter(Boolean)],
        onResize: () => { measure(); calDirty = true; if (dockMode === 'cal') dockCal(); else if (dockMode === 'issues') dockIssues(); },
        // read when asked, not kept: a resize measures the boxes again
        keepOut: () => (countOn ? countBox : null),
        tagRoom: () => { const k = heroOn ? heroBox : countOn ? countBox : null; return k ? { keep: k, w: tagW, h: tagH, floor: tagFloor } : null; },
        tipText: (tr, mode) => (mode === 'marks' && db.album[tr.album] ? `${esc(db.album[tr.album].title)} <span>/ ${esc(A.doc.summaryParts(tr.album)[0] || 'needs a fix')}</span>` : `${esc(tr.title)} <span>/ ${esc(tr.artist)}</span>`),
        onPick(tr, i, mode, at) {
          if (mode === 'marks') { const c = canvas.getBoundingClientRect(); issuePop(tr.album, c.left + at[0], c.top + at[1]); return; }
          const n = playsOf(tr); pick = { t: tr, why: `${A.fmtN(n)} ${n === 1 ? 'play' : 'plays'}`, tag: 'You picked this' }; cos.setStar(i); follow(true); say('follow', `${tr.title} / ${tr.artist}`);
        },
        onFrame(s) {
          // the tag rides beside the followed song; the cover grows out of the spot the song was at
          if (tagNext !== null && s.swapped) { tagEl.innerHTML = tagNext; tagNext = null; tagW = tagEl.offsetWidth; tagH = tagEl.offsetHeight; }
          tagEl.style.opacity = s.seen ? tagA * s.tagK : 0;
          const tx = Math.max(10, Math.min(stageW - tagW - 10, s.flipX ? s.ax - tagW : s.ax));   // never off the side of a phone
          tagEl.style.transform = `translate(${Math.round(tx)}px, ${Math.round(s.ay - 14)}px)`;
          tagEl.dataset.flip = s.flipX ? 'x' : '';
          const cov = albumEl.querySelector('.lab__cover');
          if (cov && coverBox) {
            const e = easeOut(smooth(0.04, 0.62, openV)), k = lerp(0.03, 1, e);
            cov.style.opacity = smooth(0.02, 0.14, openV);
            cov.style.transform = `translate(${(s.x0 - coverBox.cx) * (1 - e)}px, ${(s.y0 - coverBox.cy) * (1 - e)}px) scale(${k})`;
            cov.style.borderRadius = `${lerp(50, 0, smooth(0.5, 1, e))}%`;
          }
        },
      });
      const idxOf = new Map(cos.tracks.map((x, i) => [x, i]));
      const byAlbum = new Map();   // album key -> the dots that are its songs
      cos.tracks.forEach((x, i) => { const l = byAlbum.get(x.album); if (l) l.push(i); else byAlbum.set(x.album, [i]); });

      /* ---- the followed song: its tag, its readout, its album, its day */
      // the day each drawn song was last played, as a cell of the calendar (-1: not in the last year)
      const cellOf = new Map(cal.days.map((d, i) => [dkey(d.ts), i]));
      const lastCell = new Int32Array(cos.count).fill(-1);
      {
        const [a, b] = A.listenRange(cal.days[0].ts, latest() + 1);
        for (let i = a; i < b; i++) {
          const j = L.ti[i] >= 0 ? idxOf.get(db.tracks[L.ti[i]]) : undefined; if (j === undefined) continue;
          const c = cellOf.get(dkey(L.ts[i])); if (c !== undefined) lastCell[j] = c;
        }
      }
      const cIdx = new Int32Array(cos.count), cX = new Float32Array(cos.count), cY = new Float32Array(cos.count);
      const today = Math.max(0, cal.days.findIndex((d) => d.today));
      // moving: you picked another song, so the tag keeps its old words until the bracket is on its way (onFrame changes them)
      function follow(moving) {
        const tr = pick.t, al = db.album[tr.album], fam = db.fam(tr.fam);
        const tagHTML = `<b>${esc(tr.title)}</b><span>${esc(tr.artist)}</span><span class="lab__mono">[ ${esc(pick.tag)} ] ${esc(pick.why)}</span>`;
        if (moving && !A.reduced) tagNext = tagHTML; else { tagNext = null; tagEl.innerHTML = tagHTML; }
        $('#labFollow').textContent = `Following ${tr.title} by ${tr.artist}. ${pick.tag}, ${pick.why}.`;
        const co = (v) => (v >= 0 ? '+' : '−') + Math.abs(v).toFixed(3);
        readEl.innerHTML = `<div><dt>Following</dt><dd>${esc(tr.title.length > 28 ? tr.title.slice(0, 27) + '…' : tr.title)}</dd></div>
          <div><dt>Map</dt><dd>${co(tr.g[0])} ${co(tr.g[1])} ${co(tr.g[2])}</dd></div>
          <div><dt>Genre</dt><dd><i style="background:${fam[1]}"></i>${esc(fam[0])}</dd></div>
          <div><dt>Year</dt><dd>${tr.year || 'undated'}</dd></div>`;
        // what the listening history says about this one song
        const ti = db.tracks.indexOf(tr), from = weekStart(); let n = 0, wk = 0, first = 0, lastTs = 0;
        for (let i = 0; i < L.ts.length; i++) if (L.ti[i] === ti) { n++; if (!first) first = L.ts[i]; lastTs = L.ts[i]; if (L.ts[i] > from) wk++; }
        const day = (ts) => { const d = new Date(ts * 1000); return `${A.MONTHS[d.getMonth()]} ${d.getDate()} ${d.getFullYear()}`; };
        songEl.innerHTML = `<h2 class="lab__h">${esc(tr.title)}</h2>
          <p class="lab__mono"><b>${esc(tr.artist)}</b> <i>/</i> Track ${String(tr.n).padStart(2, '0')} <i>/</i> ${A.dur(tr.len)}${tr.bpm ? ` <i>/</i> ${Math.round(tr.bpm)} bpm` : ''}</p>
          <p class="lab__mono lab__facts">${n ? `<span>[ <b>${A.fmtN(n)}</b> ${n === 1 ? 'listen' : 'listens'} ]</span><span>[ <b>${wk}</b> this week ]</span><span>[ First ${day(first)} ]</span><span>[ Last ${day(lastTs)} ]</span>` : '<span>[ Not played yet ]</span>'}</p>`;
        const all = mates(tr).sort((x, y) => (x.disc - y.disc) || (x.n - y.n)), at = Math.max(0, all.indexOf(tr));
        const room = innerHeight < 720 || innerWidth < 760 ? 6 : 10, lo = Math.max(0, Math.min(all.length - room, at - Math.floor(room / 2)));
        const rows = all.slice(lo, lo + room), more = all.length - rows.length;
        albumEl.innerHTML = `<img class="lab__cover" src="${A.cover(al)}"${A.liveAttr(al)} alt="">
          <div class="lab__albody"><h2 class="lab__h lab__h--album">${esc(al.title)}</h2>
            <p class="lab__mono"><b>${esc(al.artist)}</b>${al.year ? ` <i>/</i> ${al.year}` : ''} <i>/</i> ${all.length} ${all.length === 1 ? 'track' : 'tracks'} <i>/</i> ${Math.round(al.len / 60)} min</p>
            <ol class="lab__tracks">${rows.map((x) => `<li data-key="${esc(x.key)}"${x === tr ? ' class="is-star"' : ''}><i class="lab__dot"></i><span>${String(x.n).padStart(2, '0')}</span><span class="lab__tt">${esc(x.title)}</span><span>${A.dur(x.len)}</span></li>`).join('')}</ol>
            ${more > 0 ? `<p class="lab__mono lab__more">+ ${more} more</p>` : ''}
            <a class="lab__open" href="#album-${esc(al.key)}">Open the album</a></div>`;
        // where this song lands at the end: the day it was last played
        const cell = lastCell[idxOf.get(tr) ?? -1] ?? -1;
        calBox.querySelectorAll('.cal__grid i.is-star').forEach((c) => c.classList.remove('is-star'));
        if (cell >= 0) calBox.querySelector(`.cal__grid i[data-i="${cell}"]`)?.classList.add('is-star');
        $('#labStarNote').innerHTML = cell >= 0
          ? `<i style="background:${fam[1]}"></i><b>${esc(tr.title)}</b> landed on ${new Date(cal.days[cell].ts * 1000).toLocaleDateString('en-US', { weekday: 'long', month: 'short', day: 'numeric' })}, the last day you played it`
          : `<i style="background:${fam[1]}"></i><b>${esc(tr.title)}</b> has not been played in the last year, so it stays in the system`;
        measure();
        if (dockMode === 'album') dockAlbum();
      }
      /* sizes the canvas needs from the page */
      // paint() slides the captions, the cover and the album's rows into place as you scroll: whatever the canvas
      // has to line up with is measured where it comes to rest, not where it is on the way
      const atRest = (el, fn) => { if (!el) return fn(); const was = el.style.transform; el.style.transform = 'none'; try { return fn(); } finally { el.style.transform = was; } };
      function measure() {
        const c = canvas.getBoundingClientRect();
        stageW = c.width; tagW = tagEl.offsetWidth; tagH = tagEl.offsetHeight;
        const cov = albumEl.querySelector('.lab__cover');
        { const b = atRest(countEl, () => countEl.getBoundingClientRect()); countBox = [b.left - c.left - 24, b.top - c.top - 24, b.right - c.left + 24, b.bottom - c.top + 24]; }
        { const b = atRest(heroEl, () => heroEl.getBoundingClientRect()); heroBox = [b.left - c.left, b.top - c.top, b.right - c.left, b.bottom - c.top]; }
        tagFloor = c.height - 8;
        if (cov) { const b = atRest(cov, () => cov.getBoundingClientRect()); coverBox = { cx: b.left + b.width / 2 - c.left, cy: b.top + b.height / 2 - c.top }; }
        // on a narrow screen the log runs the full width, so it stops above where the wordmark forms (the CSS reads this)
        termEl.style.setProperty('--lab-word', `${Math.round(cos.wordTop())}px`);
        if (dockMode === 'album') dockAlbum();
      }
      /* where songs fly to: the socket at the start of each row */
      function sockets(rows, idxFor) {
        const c = canvas.getBoundingClientRect(), idx = [], xs = [], ys = [];
        rows.forEach((li) => {
          const b = li.querySelector('.lab__dot').getBoundingClientRect();
          idx.push(idxFor(li.dataset.key)); xs.push(b.left + b.width / 2 - c.left); ys.push(b.top + b.height / 2 - c.top);
        });
        return [idx, xs, ys];
      }
      function dockAlbum() {
        const at = atRest(albumEl.querySelector('.lab__albody'), () => sockets(albumEl.querySelectorAll('.lab__tracks li'), (k) => idxOf.get(db.track[k]) ?? -1));
        cos.setDocks(...at, { lag: 0.32, span: 0.5, step: 0.012, size: 5, others: 'dim' });
      }
      function dockIssues() { cos.setDocks(...sockets(issuesCol.querySelectorAll('.lab__rows li'), (k) => issueDot.get(k) ?? -1), { lag: 0, span: 0.7, step: 0.05, size: 6, others: 'keep' }); }
      function dockCal() {
        const grid = calBox.querySelector('.cal__grid');
        if (!grid || grid.children.length < 9) return;
        const c = canvas.getBoundingClientRect(), a0 = grid.children[0].getBoundingClientRect(), a8 = grid.children[8].getBoundingClientRect(), box = calBox.getBoundingClientRect();
        const pitch = a8.left - a0.left, x0 = a0.left + a0.width / 2 - c.left, y0 = a0.top + a0.height / 2 - c.top;
        let n = 0;
        for (let j = 0; j < lastCell.length; j++) {
          const cell = lastCell[j]; if (cell < 0) continue;
          const x = x0 + Math.floor(cell / 7) * pitch;
          if (x + c.left < box.left + 2 || x + c.left > box.right - 2) continue;   // a day scrolled out of the calendar's box
          cIdx[n] = j; cX[n] = x; cY[n] = y0 + (cell % 7) * pitch; n++;
        }
        cos.setDocks(cIdx.subarray(0, n), cX, cY, { lag: 0, span: 0.6, spread: 0.4, size: a0.width * 0.84, others: 'fade' });
        // the white page grows out of the followed song's day (today's, if it has none in the last year)
        let from = lastCell[idxOf.get(pick.t) ?? -1] ?? -1;
        if (from >= 0) { const x = x0 + Math.floor(from / 7) * pitch + c.left; if (x < box.left + 2 || x > box.right - 2) from = -1; }
        if (from < 0) from = today;
        turnAt = [x0 + Math.floor(from / 7) * pitch, y0 + (from % 7) * pitch];
        calDirty = false;
      }

      /* ---- the log */
      const lines = logLines(cos);
      let logT = 0, logI = 0;
      function say(svc, msg) {
        const row = document.createElement('div');
        row.innerHTML = `<b>${esc(svc)}</b>${esc(msg)}`;
        logEl.appendChild(row);
        while (logEl.children.length > 30) logEl.firstElementChild.remove();
      }
      function tick() {
        const boot = logI < lines.boot.length, row = boot ? lines.boot[logI] : lines.tail[logI - lines.boot.length];
        if (!row) return;
        say(row[0], row[1]); logI++;
        logT = setTimeout(tick, boot ? 150 : 1500);
      }
      if (A.reduced) { lines.boot.concat(lines.tail.slice(-8)).forEach(([a, b]) => say(a, b)); } else tick();

      /* ---- issues: the albums Doctor has a problem with come out of the system as rows */
      const issueDot = new Map();   // album key -> the dot that stands for it
      const issueRow = (k) => {
        const a = db.album[k], clean = A.doc.hasClean(k);
        return `<li data-key="${esc(k)}"><i class="lab__dot"></i><img class="lab__rcov" src="${A.cover(a)}"${A.liveAttr(a)} alt="" loading="lazy"><span class="lab__tt">${esc(a.title)}</span><span class="lab__by">${esc(a.artist)}</span>
          <span class="lab__why">${esc(A.doc.summaryParts(k).join(' / ') || 'Needs a look')}</span>
          <span class="lab__rowacts"><a class="is-fix" href="#doctor-album-${esc(k)}">Fix</a><button class="is-fine" type="button" data-fine>It’s fine</button>${clean ? '<em>Clean copy wanted</em>' : '<button class="is-clean" type="button" data-clean>Clean copy</button>'}</span></li>`;
      };
      function paintIssues() {
        const keys = issueKeys(), n = A.doc.albumCount(), room = innerWidth < 760 ? 4 : 6, rows = keys.slice(0, room), more = keys.length - rows.length;
        const D = S.doctor, r = D.run;
        const line = D.offline ? 'not answering' : r.finished ? `checked ${A.fmtN(A.live ? r.files || r.checked : r.checked)} ${A.live ? 'songs' : 'albums'} ${A.when(r.finished)}${r.next ? ` <i>/</i> next check at ${esc(r.next)}` : ''}` : 'no check finished yet';
        // with Doctor out of reach there is no count to show: say so instead of "nothing needs a fix"
        issuesCol.innerHTML = `${D.offline ? '' : `<p class="lab__mega num">${n}</p>`}
          <h2 class="lab__h" id="labIssuesT">${D.offline ? 'Doctor is not answering' : n === 1 ? 'Album needs a fix' : n ? 'Albums need a fix' : 'Nothing needs a fix'}</h2>
          <p class="lab__mono">[ Doctor ] ${line}</p>
          ${D.offline ? `<p class="lab__lede">Atlas couldn’t reach Doctor (${esc(D.offline)}), so it can’t say which albums need a fix. The old Doctor pages are at <a href="/doctor/">/doctor/</a>.</p>` : ''}
          ${rows.length ? `<p class="lab__lede">Each one is a dot in the system, ringed in amber. Deal with it here, or ${A.touch ? 'tap' : 'click'} its ring.</p>
          <ol class="lab__rows">${rows.map(issueRow).join('')}</ol>${more > 0 ? `<p class="lab__mono lab__more">+ ${more} more</p>` : ''}` : ''}
          <p class="lab__tally lab__mono">${A.doc.tiles(false).filter(([, v]) => v).map(([tab, v, label]) => `<a href="#doctor-${tab}"><b>${v}</b> ${esc(label)}</a>`).join('')}</p>
          <div class="lab__acts"><a class="lab__open" href="#doctor-list">Open the full list</a><button class="lab__open lab__open--quiet" type="button" data-report>Report a problem</button></div>`;
        issueDot.clear();
        for (const k of keys) { const i = (byAlbum.get(k) || [])[0]; if (i !== undefined) issueDot.set(k, i); }
        cos.setMarks([...issueDot.values()]);
        if (dockMode === 'issues') dockIssues();
      }
      function issueAct(k, what) {
        const a = db.album[k]; if (!a) return;
        if (what === 'fine') { A.doc.fine(k); say('doctor', `marked fine: ${a.title}`); }
        else if (what === 'clean') { const r2 = A.doc.wantClean(k); A.toast(`Added a clean copy of ${a.title} to the wishlist`, { label: 'Undo', run: r2.undo }); say('wishlist', `clean copy wanted: ${a.title}`); }
      }
      function issuePop(k, x, y) {
        const a = db.album[k]; if (!a || !A.doc.issuesFor(k).length) return;
        const pop = A.pop(x, y, `<h3>${esc(a.title)}</h3><p>${esc(a.artist)} · ${esc(A.doc.summaryParts(k).join(' · '))}</p>
          <div class="pop__acts"><a class="btn" href="#doctor-album-${esc(k)}" data-go>Fix it</a><button class="btn btn--soft" type="button" data-fine>It’s fine</button>
          ${A.doc.hasClean(k) ? `<span style="justify-self:start">${A.doc.cleanPill(k)}</span>` : '<button class="btn btn--ghost" type="button" data-clean>Get a clean copy</button>'}</div>`);
        pop.panel.onclick = (e) => {
          if (e.target.closest('[data-go]')) { pop.close('go'); return; }
          if (e.target.closest('[data-fine]')) { pop.close('fine'); issueAct(k, 'fine'); }
          if (e.target.closest('[data-clean]')) { pop.close('clean'); issueAct(k, 'clean'); }
        };
      }
      issuesCol.addEventListener('click', (e) => {
        if (e.target.closest('[data-report]')) { A.openReport(); return; }
        const li = e.target.closest('li[data-key]'); if (!li) return;
        if (e.target.closest('[data-fine]')) issueAct(li.dataset.key, 'fine');
        else if (e.target.closest('[data-clean]')) issueAct(li.dataset.key, 'clean');
      });

      /* ---- the wishlist */
      function paintWish() {
        const open = A.want.open();
        $('#labWishLine').innerHTML = `[ <b>${S.wants.length}</b> on the list ] <b>${open.length}</b> still to get`;
        $('#labWants').innerHTML = open.slice(0, 6).map((w) => `<li><img src="${A.wantCover(w)}" alt="" loading="lazy"><b>${esc(w.title)}</b><span>${esc(w.artist)}</span></li>`).join('');
      }
      A.quickAdd(wishCol, { onAdded(w) { paintWish(); say('wishlist', `added: ${w.title} / ${w.artist}`); } });

      /* ---- new releases (releases1): what the library's artists put out, from Atlas's daily MusicBrainz pass */
      const REL_TABS = [['albums', 'Albums & EPs'], ['singles', 'Singles'], ['coming', 'Coming']];
      const REL_HEAD = { albums: ['New album or EP', 'New albums and EPs', 'No new albums or EPs'], singles: ['New single', 'New singles', 'No new singles'], coming: ['Coming up', 'Coming up', 'Nothing announced'] };
      const REL_KIND = { album: 'Album', ep: 'EP', single: 'Single' };
      const rel = { data: null, tab: 'albums', all: false, err: '', showIgn: false };
      let relT = 0;
      const relNow = () => (A.live ? Date.now() / 1000 : S.now);
      const isoDay = (ts) => new Date(ts * 1000).toISOString().slice(0, 10);
      // MusicBrainz dates can be a year, a month or a day
      const relDate = (d) => {
        const [y, m, dd] = d.split('-').map(Number), thisYear = new Date(relNow() * 1000).getUTCFullYear();
        if (!m) return String(y);
        const t = new Date(Date.UTC(y, m - 1, dd || 1)), mon = A.MONTHS[t.getUTCMonth()];
        return dd ? `${mon} ${dd}${y !== thisYear ? ' ' + y : ''}` : `${mon} ${y}`;
      };
      const relLists = (R) => {
        const today = isoDay(relNow()), from = isoDay(relNow() - 90 * DAY);
        // Ignore (slskmerge1): an ignored release stays off the home page unless you ask to see the ignored ones
        const shown = R.groups.filter((g) => !g.ignored || rel.showIgn), ign = R.groups.filter((g) => g.ignored);
        const recent = shown.filter((g) => g.date <= today && g.date >= from);
        return { albums: recent.filter((g) => g.type !== 'single'), singles: recent.filter((g) => g.type === 'single'), coming: shown.filter((g) => g.date > today).reverse(), today,
          ignored: { albums: ign.filter((g) => g.date <= today && g.date >= from && g.type !== 'single').length, singles: ign.filter((g) => g.date <= today && g.date >= from && g.type === 'single').length, coming: ign.filter((g) => g.date > today).length } };
      };
      // the prototype has no MusicBrainz: a few made up from its catalogue, by artists in the sample library
      function sampleReleases() {
        const have = new Set(S.albums.map((a) => A.fold(a.artist) + '|' + A.fold(a.title)));
        const ids = new Map(S.artists.map((a) => [A.fold(a.name), a.id]));
        const picks = S.catalog.filter(([ar, t]) => ids.has(A.fold(ar)) && !have.has(A.fold(ar) + '|' + A.fold(t))).slice(0, 18);
        const groups = picks.map(([artist, title], i) => ({ mbid: '', title, artist, date: isoDay(S.now - (i < 3 ? -(25 + i * 40) : i * 5 - 12) * DAY),
          type: i % 4 === 3 ? 'single' : i % 7 === 5 ? 'ep' : 'album', secondary: [], arids: [ids.get(A.fold(artist))], owned: null, wanted: null }));
        groups.sort((a, b) => (a.date < b.date ? 1 : -1));
        return { ts: S.now - 3 * 3600, checked: S.artists.length, noid: [], groups, sample: true };
      }
      function loadNew() {
        clearTimeout(relT);
        if (!A.live) { rel.data = sampleReleases(); paintNew(); layout(); return; }
        A.api.releases().then((j) => {
          const first = !rel.data; rel.data = j; rel.err = ''; paintNew(); layout();
          if (first && j.ts) { const L2 = relLists(j); say('musicbrainz', `${L2.albums.length} new albums and EPs, ${L2.singles.length} singles from your artists`); }
          if (j.running || !j.ts) relT = setTimeout(loadNew, j.running ? 10000 : 60000);   // checking, or not checked yet: look again
        }, (e) => { rel.err = A.api.errText(e); paintNew(); });
      }
      const relWanted = (g) => g.wanted || A.want.find(g.artist, g.title);
      const relRow = (g, today) => {
        const kind = [REL_KIND[g.type] || 'Release', ...(g.secondary || []).map((x) => x[0].toUpperCase() + x.slice(1))].join(' · ');
        const act = g.owned ? (db.album[g.owned] ? `<a href="#album-${esc(g.owned)}">In your library</a>` : '<em>In your library</em>')
          : relWanted(g) ? '<em>On the wishlist</em>' : '<button type="button" data-want>Want it</button>';
        const ign = g.ignored ? `<button type="button" data-unignore aria-label="Show ${esc(g.title)} again">Show again</button>`
          : g.owned ? '' : `<button type="button" data-ignore aria-label="Ignore ${esc(g.title)}">Ignore</button>`;
        return `<li data-mb="${esc(g.mbid || g.title)}" data-arids="${esc((g.arids || []).join(' '))}"${g.ignored ? ' data-ign' : ''}><img class="lab__rcov" src="${A.wantCover({ kind: 'album', artist: g.artist, title: g.title, mbid: g.mbid })}" alt="" loading="lazy">
          <span class="lab__tt">${esc(g.title)}</span><span class="lab__by">${esc(g.artist)}</span>
          <span class="lab__why">${esc(kind)} <i>/</i> ${g.date > today ? 'Out ' : ''}${esc(relDate(g.date))}</span><span class="lab__rowacts">${g.ignored ? '<em>Ignored</em>' : act}${ign}</span></li>`;
      };
      function paintNew() {
        const R = rel.data;
        if (!R) {
          newCol.innerHTML = `<h2 class="lab__h" id="labNewT">New from your artists</h2><p class="lab__mono">[ MusicBrainz ] ${rel.err ? esc(rel.err) : 'loading'}</p>`;
          return;
        }
        const Ls = relLists(R), list = Ls[rel.tab], room = innerWidth < 760 ? 4 : 6, rows = rel.all ? list : list.slice(0, room), n = list.length, head = REL_HEAD[rel.tab];
        const line = R.running ? `checking now${R.progress && R.progress[1] ? `, search ${Math.min(R.progress[0] + 1, R.progress[1])} of ${R.progress[1]}` : ''}`
          : R.ts ? `${A.fmtN(R.checked)} artists checked ${A.when(R.ts)}${R.sample ? ' <i>/</i> made up for the prototype' : ''}` : 'not checked yet';
        newCol.innerHTML = `${R.ts ? `<p class="lab__mega num">${A.fmtN(n)}</p>` : ''}
          <h2 class="lab__h" id="labNewT">${!R.ts ? 'New from your artists' : n === 1 ? head[0] : n ? head[1] : head[2]}</h2>
          <p class="lab__mono">[ MusicBrainz ] ${line}</p>
          <p class="lab__lede">${R.ts ? `${rel.tab === 'coming' ? 'Announced by the artists in your library, soonest first.' : 'What the artists in your library put out in the last three months, newest first.'} Want one and it goes on the wishlist.${A.touch ? '' : ' Point at one and its artist lights up.'}`
            : 'Once a day Atlas asks MusicBrainz what the artists in your library put out. The first look takes a couple of minutes.'}</p>
          ${R.ts ? `<div class="lab__dnav lab__mono lab__reltabs" role="group" aria-label="What to show">${REL_TABS.map(([k, label]) => `<button type="button" data-tab="${k}" aria-pressed="${rel.tab === k}">${label} <b>${A.fmtN(Ls[k].length)}</b></button>`).join('')}</div>` : ''}
          ${rows.length ? `<ol class="lab__rows lab__rows--rel">${rows.map((g) => relRow(g, Ls.today)).join('')}</ol>` : ''}
          ${n > room ? `<p class="lab__more"><button class="lab__open lab__open--quiet" type="button" data-all>${rel.all ? 'Show fewer' : `Show all ${A.fmtN(n)}`}</button></p>` : ''}
          ${Ls.ignored[rel.tab] ? `<p class="lab__mono lab__note">${A.fmtN(Ls.ignored[rel.tab])} ignored <i>/</i> <button class="lab__open lab__open--quiet lab__ign" type="button" data-showign>${rel.showIgn ? 'Hide them' : 'Show them'}</button></p>` : ''}
          ${R.error ? `<p class="lab__mono lab__note">The last look didn’t finish: ${esc(R.error)}. Atlas tries again within the hour.</p>` : ''}
          ${R.noid && R.noid.length ? `<p class="lab__mono lab__note">${R.noid.length === 1 ? '1 artist has' : `${R.noid.length} artists have`} no MusicBrainz ID, so Atlas can’t ask about ${R.noid.length === 1 ? 'it' : 'them'}: ${esc(R.noid.join(', '))}</p>` : ''}
          ${A.live && !R.running ? '<div class="lab__acts"><button class="lab__open lab__open--quiet" type="button" data-check>Look again now</button></div>' : ''}`;
      }
      // pointing at a release lights up its artists' songs in the system, as a person does in the next section but one
      const relSpot = (ids) => {
        const set = new Set(ids), out = [];
        cos.tracks.forEach((t, i) => { if (set.has(t.artistId) || set.has(db.album[t.album]?.artistId)) out.push(i); });
        return out.length ? out : null;
      };
      const relLight = (e) => { const li = e.target.closest?.('li[data-arids]'); cos.setSpot(li ? relSpot(li.dataset.arids.split(' ')) : null); };
      newCol.addEventListener('pointerover', relLight); newCol.addEventListener('focusin', relLight);
      newCol.addEventListener('pointerleave', () => cos.setSpot(null)); newCol.addEventListener('focusout', () => cos.setSpot(null));
      newCol.addEventListener('click', (e) => {
        const tab = e.target.closest('[data-tab]');
        if (tab) { rel.tab = tab.dataset.tab; rel.all = false; paintNew(); layout(); newCol.querySelector(`[data-tab="${rel.tab}"]`)?.focus({ preventScroll: true }); return; }
        if (e.target.closest('[data-all]')) { rel.all = !rel.all; paintNew(); layout(); return; }
        if (e.target.closest('[data-showign]')) { rel.showIgn = !rel.showIgn; paintNew(); layout(); return; }
        const ib = e.target.closest('[data-ignore], [data-unignore]'), ili = ib && ib.closest('li[data-mb]');
        if (ili && rel.data) {
          const g = rel.data.groups.find((x) => (x.mbid || x.title) === ili.dataset.mb); if (!g) return;
          const set = (on) => {
            g.ignored = on; paintNew(); layout();
            if (A.live) return A.api.releasesIgnore(g, on).catch((e2) => { g.ignored = !on; paintNew(); layout(); A.fail(e2); });
            return null;
          };
          const on = ib.hasAttribute('data-ignore');
          set(on);
          if (on) { A.toast(`Ignored ${g.title}`, { label: 'Undo', run: () => set(false) }); say('musicbrainz', `ignored: ${g.title} / ${g.artist}`); }
          return;
        }
        if (e.target.closest('[data-check]')) {
          A.api.releasesCheck().then(() => { A.toast('Asking MusicBrainz again. It takes a couple of minutes.'); loadNew(); }, (e2) => A.fail(e2));
          return;
        }
        const li = e.target.closest('li[data-mb]');
        if (li && e.target.closest('[data-want]') && rel.data) {
          const g = rel.data.groups.find((x) => (x.mbid || x.title) === li.dataset.mb); if (!g) return;
          const w = A.want.add({ kind: 'album', artist: g.artist, title: g.title, year: g.date.slice(0, 4), mbid: g.mbid || '', type: g.type, source: 'releases', note: `New release, ${relDate(g.date)}` });
          A.toast(`Added ${g.title} to the wishlist`, { label: 'Undo', run: () => A.want.remove(w.id) });
          say('wishlist', `added: ${g.title} / ${g.artist}`);
        }
      });

      /* ---- the people: each has a part of the system */
      const who = db.whoList.filter((w) => w.kind !== 'artist').concat(db.whoList.filter((w) => w.kind === 'artist')).slice(0, innerWidth < 760 ? 5 : 7);
      const glyph = (w) => {
        const K = Math.max(1, cos.decs.length), R = (k) => 5 + (K > 1 ? k / (K - 1) : 1) * 15;
        const dots = w.albums.slice(0, 30).map((key) => {
          const y = db.album[key]?.year || 0, k = y ? Math.max(0, cos.decs.indexOf(Math.floor(y / 10) * 10)) : K - 1, a = (A.hash(key) % 360) * Math.PI / 180;
          return `<rect x="${(22 + Math.cos(a) * R(k) - 1.5).toFixed(1)}" y="${(22 + Math.sin(a) * R(k) - 1.5).toFixed(1)}" width="3" height="3"/>`;
        }).join('');
        return `<svg class="lab__glyph" viewBox="0 0 44 44" aria-hidden="true"><g>${Array.from({ length: K }, (_, k) => `<circle cx="22" cy="22" r="${R(k).toFixed(1)}"/>`).join('')}</g>${dots}</svg>`;
      };
      $('#labPeopleList').innerHTML = who.map((w) => `<li><a href="#person-${esc(w.id)}" data-who="${esc(w.id)}">${glyph(w)}<span class="lab__tt">${esc(w.name)}</span><span class="lab__by">${esc(w.role || '')}</span><span class="lab__num">${w.albums.length} ${w.albums.length === 1 ? 'album' : 'albums'} <i>/</i> ${A.fmtN(w.tracks)} songs</span></a></li>`).join('');
      const light = (e) => {
        const a = e.target.closest?.('[data-who]'), w = a && db.whoList.find((x) => String(x.id) === a.dataset.who);
        cos.setSpot(w ? w.albums.flatMap((k) => byAlbum.get(k) || []) : null);
      };
      const pList = $('#labPeopleList'), pQ = $('#labPQ'), pRes = $('#labPRes');
      pList.addEventListener('pointerover', light); pList.addEventListener('focusin', light);
      pList.addEventListener('pointerleave', () => cos.setSpot(null)); pList.addEventListener('focusout', () => cos.setSpot(null));
      pQ.addEventListener('input', () => {
        const s = A.fold(pQ.value.trim());
        if (!s) { pRes.innerHTML = ''; return; }
        const hits = db.whoList.filter((w) => A.fold(w.name).includes(s)).slice(0, 6);
        pRes.innerHTML = hits.length ? hits.map((w) => `<a href="#person-${esc(w.id)}"><span class="lab__tt">${esc(w.name)}</span><span class="lab__by">${esc(w.role || '')} <i>/</i> ${w.albums.length} ${w.albums.length === 1 ? 'album' : 'albums'}</span></a>`).join('') : '<p class="lab__mono">Nobody by that name in the credits</p>';
      });
      pQ.addEventListener('keydown', (e) => { if (e.key === 'Enter') { const a = pRes.querySelector('a'); if (a) { e.preventDefault(); location.hash = a.getAttribute('href'); } } });

      /* ---- the listening calendar: pick a day or a week, see what was in it */
      const sel = { mode: 'day', i: today };
      for (let i = today; i >= 0; i--) if (cal.days[i].n) { sel.i = i; break; }
      const endOf = (i) => (cal.days[i + 1] ? cal.days[i + 1].ts : cal.days[i].ts + DAY);
      const fmtDay = (ts, o) => new Date(ts * 1000).toLocaleDateString('en-US', o);
      function paintDetail() {
        const wk = sel.mode === 'week', a = wk ? sel.i - (sel.i % 7) : sel.i, b = wk ? Math.min(today, a + 6) : sel.i;
        const st = stretch(cal.days[a].ts, endOf(b)), room = innerWidth < 760 ? 6 : 10;
        calBox.querySelectorAll('.cal__grid i.is-sel').forEach((c) => c.classList.remove('is-sel'));
        for (let i = a; i <= b; i++) calBox.querySelector(`.cal__grid i[data-i="${i}"]`)?.classList.add('is-sel');
        const mins = Math.round(st.secs / 60), time = mins >= 60 ? `${Math.floor(mins / 60)} h ${mins % 60} min` : `${mins} min`;
        const libN = st.n - st.outside, bars = wk ? Array.from({ length: 7 }, (_, j) => (a + j <= today ? cal.days[a + j].n : 0)) : st.hours, top = Math.max(1, ...bars);
        detailEl.innerHTML = `<div class="lab__dhead">
            <div><h2 class="lab__h">${wk ? `Week of ${fmtDay(cal.days[a].ts, { month: 'short', day: 'numeric' })}` : fmtDay(cal.days[a].ts, { weekday: 'long', month: 'short', day: 'numeric' })}</h2>
              <p class="lab__mono lab__facts"><span>${fmtDay(cal.days[a].ts, { year: 'numeric' })}</span><span>[ <b>${A.fmtN(st.n)}</b> ${st.n === 1 ? 'listen' : 'listens'} ]</span>${st.n ? `<span>[ <b>${st.songs.length}</b> ${st.songs.length === 1 ? 'song' : 'songs'} ]</span><span>[ <b>${st.arts.length}</b> ${st.arts.length === 1 ? 'artist' : 'artists'} ]</span>${mins ? `<span>[ ${time} of your library ]</span>` : ''}` : ''}</p></div>
            <div class="lab__dnav lab__mono" role="group" aria-label="What to show">
              <button type="button" data-mode="day" aria-pressed="${!wk}">Day</button><button type="button" data-mode="week" aria-pressed="${wk}">Week</button>
              <button type="button" data-step="-1" ${a <= 0 ? 'disabled' : ''}>Earlier</button><button type="button" data-step="1" ${b >= today ? 'disabled' : ''}>Later</button></div></div>
          ${st.n ? `<div class="lab__dgrid">
            <div>
              <h3 class="lab__mono">Genres</h3>
              <div class="lab__gbar" role="img" aria-label="Share of listens by genre">${st.fams.map(([f, n]) => `<i style="flex:${n};background:${db.fam(f)[1]}"></i>`).join('')}${st.outside ? `<i class="out" style="flex:${st.outside}"></i>` : ''}</div>
              <ul class="lab__glist lab__mono">${st.fams.slice(0, 6).map(([f, n]) => `<li><i style="background:${db.fam(f)[1]}"></i>${esc(db.fam(f)[0])} <b>${n}</b></li>`).join('')}${st.outside ? `<li><i class="out"></i>Not in the library <b>${st.outside}</b></li>` : ''}</ul>
              <h3 class="lab__mono">${wk ? 'By day' : 'By hour'}</h3>
              <div class="lab__bars${wk ? ' lab__bars--wk' : ''}" role="img" aria-label="${wk ? 'Listens on each day of the week' : 'Listens in each hour of the day'}">${bars.map((n) => `<i style="height:${n ? Math.max(4, Math.round(n / top * 100)) : 0}%"${n ? '' : ' class="nil"'}></i>`).join('')}</div>
              <p class="lab__ticks lab__mono" aria-hidden="true">${wk ? ['S', 'M', 'T', 'W', 'T', 'F', 'S'].map((d) => `<span>${d}</span>`).join('') : '<span>12 am</span><span>6 am</span><span>noon</span><span>6 pm</span>'}</p>
              ${wk && st.arts.length ? `<h3 class="lab__mono">Artists</h3><ol class="lab__arts">${st.arts.slice(0, 5).map(([name, n]) => `<li><b class="num">${n}</b><span class="lab__tt">${esc(name)}</span></li>`).join('')}</ol>` : ''}
            </div>
            <div>
              <h3 class="lab__mono">Songs <i>/</i> ${libN} of ${st.n} from your library</h3>
              <ol class="lab__songs">${st.songs.slice(0, room).map((e) => `<li${e.lib ? '' : ' class="is-out"'}><b class="num">${e.n}×</b>${e.lib ? `<a class="lab__tt" href="#album-${esc(e.s.album)}">${esc(e.s.title)}</a>` : `<span class="lab__tt">${esc(e.s.title)}</span>`}<span class="lab__by">${esc(e.s.artist)}</span><span class="lab__at">${wk ? fmtDay(e.first, { weekday: 'short' }) : new Date(e.first * 1000).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' })}</span></li>`).join('')}</ol>
              ${st.songs.length > room ? `<p class="lab__mono lab__more">+ ${st.songs.length - room} more</p>` : ''}
            </div></div>` : '<p class="lab__lede">Nothing was played.</p>'}`;
      }
      function select(i, mode, show) {
        sel.i = Math.max(0, Math.min(today, i)); if (mode) sel.mode = mode;
        paintDetail();
        if (show) { const r = detailEl.getBoundingClientRect(); if (r.top > innerHeight * 0.72) A.scrollTo(window.scrollY + r.top - innerHeight * 0.5, { duration: 1.1 }); }
      }
      calBox.addEventListener('click', (e) => { const c = e.target.closest('.cal__grid i[data-i]'); if (c && !c.classList.contains('blank')) select(+c.dataset.i, null, true); });
      calBox.addEventListener('keydown', (e) => {
        const step = { ArrowLeft: -7, ArrowRight: 7, ArrowUp: -1, ArrowDown: 1 }[e.key];
        if (step) { e.preventDefault(); select(sel.i + step); } else if (e.key === 'Enter') select(sel.i, null, true);
      });
      calBox.addEventListener('scroll', () => { calDirty = true; update(); }, { passive: true });
      detailEl.addEventListener('click', (e) => {
        const b = e.target.closest('button'); if (!b) return;
        if (b.dataset.mode) select(sel.i, b.dataset.mode);
        else if (b.dataset.step) select(sel.i + (+b.dataset.step) * (sel.mode === 'week' ? 7 : 1));
        detailEl.querySelector(b.dataset.mode ? `[data-mode="${sel.mode}"]` : `[data-step="${b.dataset.step}"]`)?.focus({ preventScroll: true });   // the buttons were redrawn: keep the keyboard where it was
      });
      const offTips = A.bindCalTips(calBox, cal.days);
      $('#labRebuild').onclick = () => {
        if (!A.live) { A.toast('Rebuilding the map. It takes about a minute on the NAS.'); return; }
        fetch('api/rebuild', { method: 'POST', credentials: 'same-origin' }).then((r) => A.toast(r.status === 409 ? 'Atlas is already rebuilding.' : r.ok ? 'Rebuilding. Reload the page when it’s done (a minute or two).' : `Atlas answered ${r.status}`), (e) => A.fail(e));
      };

      // how many songs have their Opus copy, for a phone that takes all of them; nothing when Atlas can't say
      if (A.live) window.AtlasReal.getJSON('api/copies?list=no').then((c) => {
        const el = $('#labCopies');
        if (el) { el.textContent = `Opus copies: ${A.fmtN(c.ready)} of ${A.fmtN(c.songs)}, ${Math.round(c.made / 1e9)} GB.${c.why ? ` ${c.why}` : ''}`; el.hidden = false; }
      }, () => {});

      /* ---- everything that follows the scroll */
      function layout() {
        const sy = window.scrollY, top = (el) => el.getBoundingClientRect().top + sy, pad = parseFloat(getComputedStyle(listenEl).paddingTop) || 0;
        const stick = parseFloat(getComputedStyle(calStage).top) || 0, lis = top(listenEl);
        geo = { vh: innerHeight, act: top(actEl), actH: actEl.offsetHeight, iss: top(issuesEl), wish: top(wishEl), rel: top(newEl), ppl: top(peopleEl), lis,
          pin0: lis + pad - stick, pin1: lis + listenEl.offsetHeight - calStage.offsetHeight - stick };
        calDirty = true;
        measure(); update();
      }
      function update() {
        if (!geo) return;
        const y = window.scrollY, vh = geo.vh;
        p = clamp01((y - geo.act) / Math.max(1, geo.actH - vh));
        // the sections after the album, in page order: the wishlist, the new releases, the albums that need a fix, the people
        const vIn = smooth(geo.wish - vh * 0.8, geo.wish - vh * 0.2, y);
        veil = 0.3 * vIn * (1 - smooth(geo.pin0 - vh * 0.2, geo.pin0 + vh * 0.2, y));
        order = smooth(geo.wish - vh * 0.7, geo.ppl + vh * 0.2, y);
        wantA = smooth(geo.wish - vh * 0.7, geo.wish - vh * 0.2, y) * (1 - smooth(geo.rel - vh * 0.6, geo.rel, y));
        issA = smooth(geo.iss - vh * 0.62, geo.iss - vh * 0.04, y) * (1 - smooth(geo.ppl - vh * 0.95, geo.ppl - vh * 0.4, y));
        q = clamp01((y - geo.pin0) / Math.max(1, geo.pin1 - geo.pin0));
        paint(y);
      }
      function paint(y = window.scrollY) {
        const m = introDone ? clamp01((p - 0.08) / 0.26) : 0, o = introDone ? clamp01((p - 0.52) / 0.22) * (1 - smooth(0.9, 0.985, p)) : 0;
        openV = o;
        cos.setMorph(m); cos.setOrder(order); cos.setVeil(veil);
        const mode = q > 0 ? 'cal' : issA > 0.001 ? 'issues' : 'album';
        if (mode !== dockMode) { dockMode = mode; calDirty = true; albumFresh = false; }
        // the album's rows are measured again each time it starts to open: a font or a cover may have come in since the last time
        if (mode === 'album') { if (o <= 0) albumFresh = false; else if (!albumFresh) { albumFresh = true; dockAlbum(); } }
        if (mode === 'issues') dockIssues(); else if (mode === 'cal' && calDirty) dockCal();
        cos.setOpen(mode === 'cal' ? smooth(0.03, 0.5, q) : mode === 'issues' ? issA : o);
        cos.setMarkAlpha(smooth(geo ? geo.iss - geo.vh * 0.9 : 1e9, geo ? geo.iss - geo.vh * 0.4 : 1e9 + 1, y) * (1 - smooth(geo ? geo.ppl - geo.vh * 0.5 : 1e9, geo ? geo.ppl : 1e9 + 1, y)));
        cos.setWanted(A.want.open().length, wantA);
        cos.setPick(issA > 0.5 ? 'marks' : q > 0.02 || veil > 0.2 ? 'none' : 'all');
        // past the album the sky is a backdrop: its labels, the log and the followed song's tag step back for good
        const inA = smooth(0.8, 0.98, introV), far = geo ? smooth(geo.wish - geo.vh * 0.9, geo.wish - geo.vh * 0.3, y) : 0;
        cos.setSites(1 - far);
        const hero = inA * (1 - smooth(0.03, 0.08, p)), count = smooth(0.26, 0.36, p) * (1 - smooth(0.44, 0.52, p)), alb = smooth(0.42, 0.8, o);
        tagA = smooth(0.9, 1, introV) * (1 - smooth(0.02, 0.3, o)) * (1 - far) * (q > 0 ? 0 : 1);
        cos.setLead(tagA);
        heroEl.style.opacity = hero; heroEl.style.transform = `translateY(${(1 - inA) * 24 - smooth(0.03, 0.08, p) * 30}px)`; heroEl.style.visibility = hero > 0.01 ? 'visible' : 'hidden';
        countEl.style.opacity = count; countEl.style.transform = `translateY(${(1 - smooth(0.26, 0.36, p)) * 50 - smooth(0.44, 0.52, p) * 30}px)`; countEl.style.visibility = count > 0.01 ? 'visible' : 'hidden';
        const body = albumEl.querySelector('.lab__albody');
        if (body) { body.style.opacity = alb; body.style.transform = `translateY(${(1 - alb) * 22}px)`; }
        albumEl.style.visibility = o > 0.01 ? 'visible' : 'hidden';
        songEl.style.opacity = alb; songEl.style.transform = `translateY(${(1 - alb) * 30}px)`; songEl.style.visibility = alb > 0.01 ? 'visible' : 'hidden';
        countOn = count > 0.05; heroOn = hero > 0.05;   // the canvas's labels stay off the count; the followed song's tag stays off whichever of the two is showing
        readEl.style.opacity = smooth(0.9, 1, introV) * (1 - smooth(0.3, 0.6, o)) * (1 - 0.5 * far);
        termEl.style.opacity = lerp(0.62, 0.24, smooth(0.5, 1, introV)) * (1 - 0.55 * smooth(0.24, 0.36, p)) * (1 - far);
        // the end: the songs are in the calendar, and the page turns white from the followed song's day outward
        const turn = easeIO(smooth(0.52, 0.86, q));
        sky.style.opacity = 1 - smooth(0.54, 0.8, q);
        calBox.style.setProperty('--cells', smooth(0.4, 0.62, q));
        // once the disc covers the screen the section is simply white, in its own colours (an inverted genre colour is the wrong colour)
        const white = turn >= 1 || !turnAt && turn > 0.5;
        if (lab.dataset.time !== (white ? 'paper' : 'void')) lab.dataset.time = white ? 'paper' : 'void';
        if (turn > 0.001 && !white) {
          const W = stageW, H = canvas.clientHeight, [x, y2] = turnAt, R = Math.hypot(Math.max(x, W - x), Math.max(y2, H - y2)) + 4;
          turnEl.style.clipPath = `circle(${(R * turn).toFixed(1)}px at ${x.toFixed(1)}px ${y2.toFixed(1)}px)`;
          turnEl.style.visibility = 'visible';
        } else turnEl.style.visibility = 'hidden';
        lab.style.setProperty('--sw', turn > 0.001 && !white ? '0' : '1');   // a genre colour under the inverting disc would be the wrong colour: hide it until the page is white
        lab.style.setProperty('--fade', Math.max(far, geo ? smooth(geo.lis - geo.vh, geo.lis - geo.vh * 0.5, y) : 0).toFixed(3));
        const th = turn > 0.55 ? 'paper' : 'void';
        if (th !== theme) { theme = th; A.setTheme(th); }
        const ch = q > 0 || (geo && y > geo.lis - geo.vh * 0.5) ? 7 : geo && y > geo.ppl - geo.vh * 0.5 ? 6 : geo && y > geo.iss - geo.vh * 0.5 ? 5
          : geo && y > geo.rel - geo.vh * 0.5 ? 4 : geo && y > geo.wish - geo.vh * 0.5 ? 3 : p < 0.08 ? 0 : p < 0.52 ? 1 : 2;
        if (ch !== lastChap) {
          lastChap = ch;
          $('#labStage').innerHTML = `<b>0${ch + 1}</b> / 0${CHAPTERS.length} <i>/</i> ${CHAPTERS[ch]}`;
          main.querySelectorAll('#labDashes i').forEach((d, i) => d.classList.toggle('on', i === ch));
        }
      }

      /* ---- the opening: the wordmark is the library, then it lets go */
      let introTween = null;
      if (!A.reduced) {
        let seen = false; try { seen = sessionStorage.getItem('atlas-lab-seen') === '1'; sessionStorage.setItem('atlas-lab-seen', '1'); } catch (e) { /* private mode */ }
        const o = { v: 0 };
        const start = () => {
          if (!lab.isConnected) return;
          try { cos.setWord(sampleWord()); measure(); } catch (e) { /* no canvas text: the map fades in instead */ }
          introTween = gsap.to(o, { v: 1, duration: seen ? 2 : 3.8, ease: 'none', onUpdate() { introV = o.v; cos.setIntro(o.v); paint(); }, onComplete() { introDone = true; introV = 1; paint(); } });
          if (p > 0.02) introTween.timeScale(5);
        };
        const fonts = document.fonts && document.fonts.load ? document.fonts.load('700 100px "Agency FB"').catch(() => null) : Promise.resolve();
        Promise.race([fonts, new Promise((res) => setTimeout(res, 900))]).then(start);
      }

      follow(); paintIssues(); paintWish(); paintNew(); paintDetail(); loadNew();
      calBox.scrollLeft = calBox.scrollWidth;   // a narrow screen starts at this week
      const onScroll = () => { if (!introDone && p > 0.02) introTween?.timeScale(5); update(); };
      addEventListener('scroll', onScroll, { passive: true });
      const ro = new ResizeObserver(() => layout());
      ro.observe($('.lab__flow'));
      const offs = [A.on('fonts', layout), A.on('doctor', () => { paintIssues(); layout(); }), A.on('wants', () => { paintWish(); paintNew(); paintIssues(); })];
      layout();
      return () => {
        clearTimeout(logT); clearTimeout(relT); introTween?.kill(); removeEventListener('scroll', onScroll); ro.disconnect(); offs.forEach((f) => f?.()); offTips?.(); cos.destroy();
      };
    },
  };
})();
