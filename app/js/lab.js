'use strict';
/* Lab: three drafts of the new home page on one switch. The library opens as the Atlas wordmark, lets go into the
   constellation, and on the way down settles into one of three big shapes: an ordered system of decade orbits (A),
   the cap of a giant dotted globe (B) or a field that runs to the horizon (C). One song is followed all the way
   (the most played this week, or the dot you click) and opens into its album. The current home page is untouched. */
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
  const MONO = '"IBM Plex Mono", ui-monospace, "SF Mono", monospace';
  const SHAPES = {
    a: { name: 'Ordered system', short: 'System', note: 'Orbits by decade, oldest at the centre' },
    b: { name: 'Giant globe', short: 'Globe', note: 'Placed by sound, raised by plays' },
    c: { name: 'Field', short: 'Field', note: 'Placed by sound, raised by plays' },
  };
  A.LAB_SHAPES = SHAPES;

  /* ---------------------------------------------------------------- the renderer: one canvas, every formation */
  function Cosmos(canvas, opts) {
    const ctx = canvas.getContext('2d', { alpha: false });
    const small = Math.min(innerWidth, innerHeight) < 600, still = A.reduced;
    const tracks = A.skySample('home', opts.keep), N = tracks.length;
    // DG dust points draw the constellation's arms; the rest only light up once a big shape forms (its grid, its rings)
    const DG = small ? 1300 : 2400, D = small ? 2600 : 5600, M = N + D, NG = N + DG;
    let s0 = 977;
    const rnd = () => ((s0 = Math.imul(s0 ^ (s0 >>> 15), 2246822507) ^ Math.imul(s0 ^ (s0 >>> 13), 3266489909), (s0 ^= s0 >>> 16) >>> 0) / 4294967296);
    const gauss = () => { let u = 0, v = 0; while (!u) u = rnd(); while (!v) v = rnd(); return Math.sqrt(-2 * Math.log(u)) * Math.cos(TAU * v); };
    const F = (n = M) => new Float32Array(n);
    const gx = F(), gy = F(), gz = F();               // the constellation (the sound map)
    const wx = F(), wy = F(), wd = F();               // the wordmark
    const ar = F(), aa = F(), aw = F();               // A: orbit radius, angle, speed
    const bth = F(), bph = F(), bh = F();             // B: longitude, distance from the pole, height
    const fx = F(), fu = F(), fg = F(), fh = F();     // C: across, depth, ground, height
    const delay = F(), size = F(), base = F(), ph = F();
    const slot = new Uint8Array(M);
    const px = F(N), py = F(N), pa = F(N);
    const famPal = db.families.map(([, hex]) => hexRgb(hex));
    const DUST = famPal.length, palette = famPal.concat([[205, 205, 205]]);
    const playsOf = opts.plays || ((t) => t.plays || 0), pl = Float32Array.from(tracks, (t) => playsOf(t) || 0);
    let maxPlays = 1; for (let i = 0; i < N; i++) if (pl[i] > maxPlays) maxPlays = pl[i];
    // Most songs have a few plays and a handful have hundreds, so sizes and heights go by the logarithm.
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

    // The big shapes lay the map out flat. A real sound map is long and thin and bunched up, so they use its two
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

    // A: a band of orbits per decade, oldest in the middle, and a busy decade gets a wider band. Along the band a
    // song sits in the order of its direction on the map, evenly spaced: every band is a full ring, and a sound is
    // an arc of colour on it.
    const decs = [...new Set(tracks.filter((t) => t.year > 0).map((t) => Math.floor(t.year / 10) * 10))].sort((p, q) => p - q);
    const rings = decs.map((d) => d + 's');
    if (tracks.some((t) => !(t.year > 0)) || !rings.length) rings.push('Undated');
    const K = rings.length, R0 = 0.16;
    const inRing = Array.from({ length: K }, () => []);
    for (let i = 0; i < N; i++) { const y = tracks[i].year; inRing[y > 0 ? decs.indexOf(Math.floor(y / 10) * 10) : K - 1].push(i); }
    const wts = inRing.map((r) => Math.sqrt(r.length)), wMax = Math.max(1, ...wts);
    const wid = wts.map((w) => Math.max(w, wMax * 0.3)), wSum = wid.reduce((p, q) => p + q, 0);
    const edge = [R0]; for (let k = 0; k < K; k++) edge.push(edge[k] + wid[k] / wSum * (1 - R0));
    for (let k = 0; k < K; k++) {
      const r = inRing[k], n = r.length, lo = edge[k], w = edge[k + 1] - lo, dir = new Map(r.map((i) => [i, Math.atan2(mv[i], mu[i])]));
      r.sort((p, q) => dir.get(p) - dir.get(q));
      r.forEach((i, j) => {
        const y = tracks[i].year;
        ar[i] = lo + w * (0.08 + 0.84 * (y > 0 ? ((y % 10) + rnd()) / 10 : rnd()));   // the year within the decade, inside to outside
        aa[i] = (j + 0.5 + (rnd() - 0.5) * 0.9) / n * TAU;
      });
    }
    for (let i = N; i < M; i++) { ar[i] = 0.1 + Math.floor(rnd() * 84) / 84 * 1.22 + gauss() * 0.0012; aa[i] = rnd() * TAU; }
    for (let i = 0; i < M; i++) aw[i] = Math.min(9, Math.pow(Math.max(0.08, ar[i]), -1.5));

    // B: the map laid over the pole of a globe; the dust becomes an even dot matrix on its surface.
    {
      for (let i = 0; i < N; i++) {
        const rg = Math.min(1, Math.hypot(mu[i], mv[i]) / 1.25);
        bth[i] = Math.atan2(mv[i], mu[i]); bph[i] = 0.03 + 0.55 * Math.pow(rg, 0.85); bh[i] = 0.004 + 0.075 * Math.pow(heat(i), 1.5);
      }
      const PHM = 0.8, dphi = Math.sqrt(TAU * (1 - Math.cos(PHM)) / D);
      let i = N, row = 0;
      for (let p = dphi * 0.5; i < M && p < PHM + dphi; p += dphi, row++) {
        const n = Math.max(1, Math.round(TAU * Math.sin(p) / dphi));
        for (let k = 0; k < n && i < M; k++, i++) { bth[i] = (k + (row % 2) * 0.5) / n * TAU; bph[i] = p; }
      }
      for (; i < M; i++) { bth[i] = rnd() * TAU; bph[i] = rnd() * PHM; }
    }

    // C: the map laid flat; the dust becomes rows across it, and plays lift a song off the ground.
    const XW = 6.5, Z0 = 0.7, Z1 = 7, CAM = 0.55;
    const ground = (x, u) => 0.16 * Math.sin(x * 0.9 + u * TAU) * Math.sin(u * TAU * 2 + 1) + 0.07 * Math.sin(x * 2.3 - u * TAU * 3);
    {
      for (let i = 0; i < N; i++) { fx[i] = mu[i] * XW * 0.9; fu[i] = clamp01(0.5 + mv[i] * 0.46); fh[i] = 0.02 + 0.55 * Math.pow(heat(i), 1.5); }
      const cols = 112, rows = Math.max(1, Math.floor(D / cols));
      for (let k = 0; k < D; k++) { const i = N + k; fx[i] = ((k % cols) + 0.5) / cols * 2 * XW - XW; fu[i] = ((Math.floor(k / cols) % rows) + 0.5) / rows; }
      for (let i = 0; i < M; i++) fg[i] = ground(fx[i], fu[i]);
    }

    // The most played songs are marked sites on every big shape.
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
    let shape = SHAPES[opts.shape] ? opts.shape : 'a', from = shape, mix = 1, mixTween = null;
    let star = Math.max(0, tracks.indexOf(opts.star)), hover = -1, hasWord = false;
    const bIdx = new Int16Array(N).fill(-1); let bX = [], bY = [];
    let running = false, dirty = true, visible = true;
    // geometry, set by resize()
    let RG = 300, cxG = 0, cyG = 0, ct = 1, st = 0, FG = 1000;
    let WW = 800, cxW = 0, cyW = 0;
    let RS = 800, cxA = 0, cyA = 0, FA = 2000; const sA = 0.4, cA = Math.sqrt(1 - sA * sA);
    let RB = 1200, cxB = 0, cyB = 0; const TILT = 0.42, sT = Math.sin(TILT), cT = Math.cos(TILT);
    let Yh = 300, FXs = 800, FY = 800, cxC = 0;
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
      RB = portrait ? Math.max(W * 1.5, H * 1.05) : Math.max(W * 0.95, H * 1.45); cxB = W / 2; cyB = H * (portrait ? 0.34 : 0.3) + RB;
      Yh = H * (portrait ? 0.38 : 0.34); FXs = W * (portrait ? 1.15 : 0.62); FY = H * (portrait ? 0.62 : 0.95); cxC = W / 2;
      dirty = true;
    }
    // a resize wipes a canvas, so draw again straight away instead of leaving it blank until the next frame
    const ro = new ResizeObserver(() => { resize(); opts.onResize?.(); draw(); });
    ro.observe(canvas);
    resize();

    /* Each formation projects a point to the screen: oX, oY, size, alpha and (the field only) a spike length. */
    let oX = 0, oY = 0, oS = 0, oA = 0, oH = 0;
    let cr = 1, sr = 0, sysRot = 0, spin = 0, pan = 0, fly = 0;
    function pGal(i) {
      const x = gx[i] * RG, y = gy[i] * RG, z = gz[i] * RG;
      const x1 = x * cr - z * sr, z1 = x * sr + z * cr, y1 = y * ct - z1 * st, z2 = y * st + z1 * ct;
      const s = FG / (FG - z2);
      oX = cxG + x1 * s; oY = cyG - y1 * s; oS = size[i] * s; oA = base[i] * (0.55 + 0.45 * smooth(-RG, RG * 0.6, z2)); oH = 0;
    }
    function pSys(i) {
      const ang = aa[i] + sysRot + (still ? 0 : time * 0.012 * aw[i]), r = ar[i] * RS;
      const x = Math.cos(ang) * r, z = Math.sin(ang) * r, z2 = z * cA;
      oH = 0;
      if (z2 > FA * 0.8) { oX = oY = -99; oS = oA = 0; return; }
      const s = FA / (FA - z2);
      oX = cxA + x * s; oY = cyA + z * sA * s; oS = size[i] * (0.5 + 0.62 * s); oA = (i < N ? base[i] : 0.42) * (0.5 + 0.5 * smooth(-RS, RS * 0.4, z2));
    }
    const terrain = (th, p) => { const v = Math.sin(th * 6 + time * 0.2) * Math.sin(p * 21 - time * 0.3) + 0.6 * Math.sin(th * 13 - p * 17 + 1.3); return v > 0 ? 0.018 * v * v : 0; };
    function pGlobe(i) {
      const th = bth[i] + spin, p = bph[i], sp = Math.sin(p);
      const x = sp * Math.cos(th), y = Math.cos(p), z = sp * Math.sin(th);
      const y1 = y * cT - z * sT, z1 = y * sT + z * cT;
      const h = i < N ? bh[i] * (still ? 1 : 0.82 + 0.18 * Math.sin(time * 1.5 + ph[i] * TAU)) : terrain(th, p);
      const R = RB * (1 + h), rim = 1 - clamp01(z1);
      oX = cxB + x * R; oY = cyB - y1 * R; oH = 0;
      const vis = smooth(-0.05, 0.06, z1) * (0.3 + 0.7 * rim * rim);
      if (i < N) { oA = base[i] * vis * 1.15; oS = size[i] * 1.05; } else { oA = 0.62 * vis; oS = 1.45; }
    }
    function pField(i) {
      let u = fu[i] - fly; u -= Math.floor(u);
      let x = fx[i] + pan; x -= Math.floor((x + XW) / (2 * XW)) * 2 * XW;
      const k = 1 / (Z0 + u * (Z1 - Z0));
      oX = cxC + x * FXs * k; oY = Yh + (CAM - fg[i]) * FY * k;
      oH = i < N ? Math.min(H * 0.42, fh[i] * FY * k * (still ? 1 : 0.9 + 0.1 * Math.sin(time * 1.3 + ph[i] * TAU))) : 0;
      const fog = smooth(1, 0.5, u) * smooth(0, 0.07, u);
      if (i < N) { oS = Math.min(7, size[i] * (0.5 + 1.9 * k)); oA = base[i] * fog; } else { oS = Math.min(3.2, 0.7 + 2.2 * k); oA = 0.5 * fog; }
    }
    const P = { a: pSys, b: pGlobe, c: pField };
    // the page's own words: canvas labels stay out of that box
    const inKeep = (X, Y) => { const k = opts.keepOut?.(); return !!k && X > k[0] && X < k[2] && Y > k[1] && Y < k[3]; };
    function ringPoint(r, ang) {
      const x = Math.cos(ang) * r * RS, z = Math.sin(ang) * r * RS, z2 = z * cA;
      if (z2 > FA * 0.8) return false;
      const s = FA / (FA - z2); oX = cxA + x * s; oY = cyA + z * sA * s; return true;
    }

    const keyOf = new Int32Array(M), xs = F(), ys = F(), ss = F();
    const KMAX = palette.length * (STEPS + 1) * ALEV;
    const counts = new Int32Array(KMAX + 1), orderBuf = new Int32Array(M);
    const spX = F(N), spY = F(N), spH = F(N);

    function frame() {
      const now = performance.now(), dt = Math.min(0.05, (now - last) / 1000); last = now;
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
      const mE = easeIO(clamp01(morph)), xE = easeIO(clamp01(mix));
      const wOf = (id) => mE * ((shape === id ? xE : 0) + (from === id ? 1 - xE : 0));
      const wA = wOf('a'), wB = wOf('b'), wC = wOf('c');
      const dim = 1 - 0.8 * smooth(0.08, 0.6, open);
      const sp = star;
      cr = Math.cos(rot); sr = Math.sin(rot);
      // every shape keeps the followed song where it can be seen
      // the followed song is held up and to the right; on a tall screen nearer straight up, so it never leaves the side
      sysRot = (H > W * 1.15 ? -1.34 : -0.97) - aa[sp] - (still ? 0 : time * 0.012 * aw[sp]) + drag * 0.5;
      {
        // turn the globe so the song sits on the near side, about a quarter of the way down and never off to the edge
        const tall = H > W * 1.15, sq = Math.sin(bph[sp]), sp2 = sq * sT, lim = (tall ? 0.16 : 0.36) * W / RB;
        const yT = 1 - (H * (tall ? 0.2 : 0.27)) / RB, vmin = sq > lim ? Math.sqrt(1 - (lim / sq) * (lim / sq)) : 0;
        const v = sp2 > 0.001 ? Math.max(vmin, Math.min(1, (Math.cos(bph[sp]) * cT - yT) / sp2)) : 1;
        spin = Math.asin(v) - bth[sp] + drag * 0.5 + (still ? 0 : 0.22 * Math.sin(time * 0.05));
      }
      fly = fu[sp] - lerp(0.72, 0.3, mE) + (still ? 0 : 0.012 * Math.sin(time * 0.15));
      pan = -fx[sp] + (H > W * 1.15 ? 0.25 : 0.9) + drag * 1.2;

      // a few fixed stars: space above a horizon, never inside a planet or under the ground
      const introA = smooth(0.5, 0.9, intro);
      c.fillStyle = ink(1);
      for (const [u, v, s, a, p] of BG) {
        const X = u * W, Y = v * H;
        let k = 1;
        if (wB > 0.01 && Math.hypot(X - cxB, Y - cyB) < RB) k -= wB;
        if (wC > 0.01 && Y > Yh) k -= wC;
        if (k <= 0.02) continue;
        c.globalAlpha = a * k * introA * (still ? 1 : 0.75 + 0.25 * Math.sin(time * 0.8 + p));
        c.fillRect(X, Y, s, s);
      }
      c.globalAlpha = 1;

      // what each shape is drawn on: the decade bands, the limb, the horizon
      c.lineWidth = 1;
      if (wA > 0.02) {
        const al = wA * wA * dim;
        c.strokeStyle = ink(0.11 * al);
        for (let k = 0; k <= K; k++) {
          const r = edge[k];
          c.beginPath();
          let pen = false;
          for (let j = 0; j <= 160; j++) {
            if (!ringPoint(r, j / 160 * TAU)) { pen = false; continue; }
            if (pen) c.lineTo(oX, oY); else { c.moveTo(oX, oY); pen = true; }
          }
          c.stroke();
        }
        c.font = `10.5px ${MONO}`; c.textBaseline = 'middle'; c.textAlign = 'right';
        try { c.letterSpacing = '0.08em'; } catch (e) { /* older browsers draw it unspaced */ }
        for (let k = 0; k < K; k++) {
          if (!ringPoint(edge[k], TAU / 4)) continue;
          if (oX < 70 || oX > W - 20 || oY < 100 || oY > H - 96 || inKeep(oX, oY)) continue;
          c.fillStyle = ink(0.62 * al); c.fillText(rings[k].toUpperCase(), oX - 12, oY);
          c.fillStyle = ink(0.5 * al); c.fillRect(oX - 7, oY, 7, 1);
        }
        if (ringPoint(0, 0)) { c.fillStyle = ink(0.5 * al); c.fillRect(oX - 6, oY, 13, 1); c.fillRect(oX, oY - 6, 1, 13); }
      }
      if (wB > 0.02) {
        c.strokeStyle = ink(0.16 * wB * dim); c.beginPath(); c.arc(cxB, cyB, RB, Math.PI * 1.08, Math.PI * 1.92); c.stroke();
        c.strokeStyle = ink(0.06 * wB * dim); c.beginPath(); c.arc(cxB, cyB, RB * 1.022, Math.PI * 1.08, Math.PI * 1.92); c.stroke();
      }
      if (wC > 0.02) { c.fillStyle = ink(0.2 * wC * dim); c.fillRect(0, Math.round(Yh), W, 1); }

      // the points
      counts.fill(0);
      let n = 0, ns = 0, sX0 = -99, sY0 = -99, starE = 0;
      const pShape = P[shape], pFrom = P[from];
      for (let i = 0; i < M; i++) {
        let X = 0, Y = 0, sz = 0, a = 0, hgt = 0, white = 0;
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
          pShape(i);
          let X1 = oX, Y1 = oY, s1 = oS, a1 = oA, h1 = oH;
          if (mix < 1) {
            const eX = easeIO(clamp01(mix * 1.35 - delay[i] * 0.35));
            if (eX < 1) {
              pFrom(i);
              const dx = X1 - oX, dy = Y1 - oY, k = Math.sin(Math.PI * eX) * 0.16;
              X1 = oX + dx * eX - dy * k; Y1 = oY + dy * eX + dx * k; s1 = lerp(oS, s1, eX); a1 = lerp(oA, a1, eX); h1 = lerp(oH, h1, eX);
            }
          }
          if (eM < 1) {
            const dx = X1 - X, dy = Y1 - Y, k = Math.sin(Math.PI * eM) * 0.2;
            X += dx * eM - dy * k; Y += dy * eM + dx * k; sz = lerp(sz, s1, eM); a = lerp(a, a1, eM); hgt = h1 * eM;
          } else { X = X1; Y = Y1; sz = s1; a = a1; hgt = h1; }
        }
        if (i < N) {
          if (i === sp) { sX0 = X; sY0 = Y - hgt; sz = Math.max(sz, 3.6); if (intro >= 1) a = Math.max(a, 0.95); }
          const b = bIdx[i];
          if (open > 0 && b >= 0) {
            const eo = easeIO(clamp01((open - 0.32 - b * 0.012) / 0.5));
            X = lerp(X, bX[b], eo); Y = lerp(Y, bY[b] + hgt * (1 - eo), eo); sz = lerp(sz, 5, eo); a = lerp(a, 1, eo); hgt *= 1 - eo;
            if (i === sp) starE = eo;
          } else if (i !== sp) a *= dim;
          px[i] = X; py[i] = Y - hgt; pa[i] = a;
        } else a *= dim;
        if (a < 0.03 || X < -8 || Y - hgt < -8 || X > W + 8 || Y - hgt > H + 8) continue;
        if (hgt > 1.5 && ns < N) { spX[ns] = X; spY[ns] = Y - hgt; spH[ns] = hgt; ns++; }
        const k = (slot[i] * (STEPS + 1) + Math.round(white * STEPS)) * ALEV + Math.max(0, Math.min(ALEV - 1, Math.round(a * ALEV) - 1));
        keyOf[n] = k; xs[n] = X; ys[n] = Y - hgt; ss[n] = sz; counts[k + 1]++; n++;
      }
      if (ns) { c.fillStyle = ink(0.13 * dim); for (let j = 0; j < ns; j++) c.fillRect(spX[j] - 0.5, spY[j], 1, spH[j]); }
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

      // the followed song: a bracket around it and a leader out to its tag (the tag itself is on the page)
      const sx = px[sp], sy = py[sp], seen = pa[sp] > 0.05 && sx > -20 && sx < W + 20 && sy > -20 && sy < H + 20;
      const retA = smooth(0.92, 1, intro) * (seen ? 1 : 0);
      const flipX = sx > W - Math.min(360, W * 0.6), flipY = sy < 170;
      const r = lerp(11, 7, starE), dx = flipX ? -1 : 1, dy = flipY ? 1 : -1;
      if (retA > 0.01) {
        c.strokeStyle = ink(0.92 * retA); c.lineWidth = 1; c.beginPath();
        for (const ux of [-1, 1]) for (const uy of [-1, 1]) { c.moveTo(sx + ux * r, sy + uy * (r - 4)); c.lineTo(sx + ux * r, sy + uy * r); c.lineTo(sx + ux * (r - 4), sy + uy * r); }
        c.stroke();
        if (lead > 0.01) {
          c.strokeStyle = ink(0.5 * retA * lead); c.beginPath();
          c.moveTo(sx + dx * r, sy + dy * r); c.lineTo(sx + dx * (r + 20), sy + dy * (r + 20)); c.lineTo(sx + dx * (r + 52), sy + dy * (r + 20)); c.stroke();
        }
      }

      // the most played songs as marked sites, once a big shape has formed
      if (mE > 0.85 && open < 0.3) {
        const al = smooth(0.85, 1, mE) * (1 - smooth(0.05, 0.3, open));
        c.font = `10.5px ${MONO}`; c.textBaseline = 'middle'; c.textAlign = 'left';
        const placed = [{ X: sx + dx * 160, Y: sy + dy * 40, w: 380, h: 110 }];
        for (const i of sites) {
          if (i === sp || pa[i] < 0.3) continue;
          const X = px[i], Y = py[i];
          if (X < 40 || X > W - 260 || Y < 120 || Y > H - 110 || inKeep(X, Y) || inKeep(X + 200, Y)) continue;
          if (placed.some((p) => Math.abs(p.X - X) < p.w && Math.abs(p.Y - Y) < p.h)) continue;
          placed.push({ X, Y, w: 240, h: 22 });
          const title = tracks[i].title.length > 26 ? tracks[i].title.slice(0, 25) + '…' : tracks[i].title;
          c.strokeStyle = ink(0.7 * al); c.beginPath(); c.arc(X, Y, 5.5, 0, TAU); c.stroke();
          c.fillStyle = ink(0.32 * al); c.fillRect(X + 8, Y, 34, 1);
          c.fillStyle = ink(0.72 * al); c.fillText(title.toUpperCase(), X + 48, Y);
        }
      }
      if (hover >= 0 && hover !== sp && pa[hover] > 0.05) { c.strokeStyle = ink(0.8); c.beginPath(); c.arc(px[hover], py[hover], 8, 0, TAU); c.stroke(); }
      if (hover >= 0 && opts.tip) placeTip(hover);
      opts.onFrame?.({ x: sx, y: sy, seen, ax: sx + dx * (r + 60), ay: sy + dy * (r + 20), flipX, flipY, x0: sX0, y0: sY0 });
    }

    /* ---------------------------------------------------------------- input: drag turns it, a click follows a song */
    let down = null;
    const local = (e) => { const r = canvas.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
    function nearest(x, y, maxD) {
      let best = -1, bd = maxD * maxD;
      for (let i = 0; i < N; i++) {
        if (pa[i] < 0.08) continue;
        const ddx = px[i] - x, ddy = py[i] - y, d = ddx * ddx + ddy * ddy;
        if (d < bd) { bd = d; best = i; }
      }
      return best;
    }
    function placeTip(i) { opts.tip.style.transform = `translate(${px[i]}px, ${py[i]}px) translate(-50%, calc(-100% - 16px))`; }
    function setHover(i) {
      if (i === hover) return;
      hover = i; dirty = true;
      const tip = opts.tip; if (!tip) return;
      if (i < 0) { tip.style.opacity = '0'; canvas.style.cursor = ''; return; }
      tip.innerHTML = `${esc(tracks[i].title)} <span>/ ${esc(tracks[i].artist)}</span>`;
      tip.style.opacity = '1'; canvas.style.cursor = 'pointer'; placeTip(i);
    }
    const pickable = () => intro >= 1 && open < 0.05;
    function onDown(e) { const [x, y] = local(e); down = { x, y, lx: x, t: performance.now(), moved: false, id: e.pointerId }; rotV = 0; }
    function onMove(e) {
      const [x, y] = local(e);
      if (down && down.id === e.pointerId) {
        if (!down.moved && Math.hypot(x - down.x, y - down.y) > 6) { down.moved = true; canvas.classList.add('dragging'); try { canvas.setPointerCapture(e.pointerId); } catch (_) { /* fine */ } }
        if (down.moved) { const k = (x - down.lx) * 0.006; rot += k; drag += k; rotV = k; down.lx = x; dirty = true; setHover(-1); }
        return;
      }
      if (e.pointerType === 'mouse') setHover(pickable() ? nearest(x, y, 12) : -1);
    }
    function onUp(e) {
      canvas.classList.remove('dragging');
      if (!down || down.id !== e.pointerId) return;
      const tap = !down.moved && performance.now() - down.t < 500, { x, y } = down; down = null;
      if (tap && pickable()) { const i = nearest(x, y, e.pointerType === 'mouse' ? 14 : 24); if (i >= 0) { setHover(-1); opts.onPick?.(tracks[i], i); } }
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

    return {
      tracks, count: N, dust: D, rings, decades: decs.length,
      setWord(w) {
        if (!w || !w.pts.length) return;
        const n = w.pts.length / 2;
        for (let i = 0; i < M; i++) { const j = Math.floor(rnd() * n) * 2; wx[i] = (w.pts[j] + rnd() * 2 - w.cw / 2) / w.cw; wy[i] = (w.pts[j + 1] + rnd() * 2 - w.ch / 2) / w.cw; wd[i] = w.pts[j] / w.cw; }
        hasWord = true; dirty = true;
      },
      setIntro(v) { intro = v; dirty = true; },
      setMorph(v) { if (v !== morph) { morph = v; dirty = true; } },
      setOpen(v) { if (v !== open) { open = v; dirty = true; if (v > 0.05) setHover(-1); } },
      setLead(v) { if (v !== lead) { lead = v; dirty = true; } },
      setShape(id) {
        if (!SHAPES[id] || id === shape) return;
        from = shape; shape = id; mixTween?.kill();
        if (still) { mix = 1; from = id; dirty = true; return; }
        const o = { v: 0 }; mix = 0;
        mixTween = gsap.to(o, { v: 1, duration: 1.7, ease: 'none', onUpdate: () => { mix = o.v; }, onComplete: () => { mix = 1; from = shape; } });
      },
      shape: () => shape,
      setStar(i) { if (i >= 0 && i < N) { star = i; dirty = true; } },
      star: () => star,
      indexOf: (t) => tracks.indexOf(t),
      setBullets(list) { bIdx.fill(-1); bX = []; bY = []; list.forEach(([i, x, y], k) => { if (i >= 0 && i < N) { bIdx[i] = k; bX[k] = x; bY[k] = y; } else { bX[k] = x; bY[k] = y; } }); dirty = true; },
      redraw() { dirty = true; },
      destroy() { mixTween?.kill(); running = false; gsap.ticker.remove(frame); io.disconnect(); ro.disconnect(); document.removeEventListener('visibilitychange', onVis); },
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
  // "This week" ends at the newest listen, which can be later than the library's last build.
  const weekStart = () => Math.max(S.now, L.ts.length ? L.ts[L.ts.length - 1] : 0) - 7 * DAY;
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

  /* ---------------------------------------------------------------- the page */
  function html(t, shape) {
    const sw = Object.entries(SHAPES).map(([id, s]) => `<button type="button" data-shape="${id}" aria-pressed="${id === shape}"><i>${id.toUpperCase()}</i>${s.short}</button>`).join('');
    return `<section class="lab" id="lab" data-shape="${shape}" aria-label="The new home page, three drafts">
      <div class="lab__stage">
        <canvas class="lab__canvas" aria-label="A map of ${A.fmtN(t.songs)} songs, one dot each. Drag sideways to turn it, click a dot to follow that song."></canvas>
        <div class="lab__term" aria-hidden="true"><div class="lab__log" id="labLog"></div></div>
        <div class="lab__rule" aria-hidden="true"></div>
        <header class="lab__mark" id="labMark"><h1>Atlas</h1><p class="lab__mono">Draft <b id="labShapeTag"></b></p></header>
        <dl class="lab__read lab__mono" id="labRead" aria-hidden="true"></dl>
        <div class="lab__tip" aria-hidden="true"></div>
        <div class="lab__tag" id="labTag" aria-hidden="true"></div>
        <p class="sr-only" id="labFollow" role="status"></p>
        <div class="lab__cap" id="labHero"><h2 class="lab__h">Every dot is a song</h2><p class="lab__mono">Drag to turn <b>/</b> ${A.touch ? 'Tap' : 'Click'} a dot to follow it <b>/</b> Scroll to go with it</p></div>
        <div class="lab__cap lab__cap--count" id="labCount"><p class="lab__mega num">${A.fmtN(t.songs)}</p><h2 class="lab__h">Songs</h2>
          <p class="lab__mono"><b>${A.fmtN(t.albums)}</b> albums <i>/</i> <b>${A.fmtN(t.artists)}</b> artists <i>/</i> <b>${t.genres}</b> genres <i>/</i> <b>${A.fmtN(Math.round(t.hours))}</b> hours</p>
          <p class="lab__mono lab__note" id="labNote"></p></div>
        <div class="lab__cap lab__cap--song" id="labSong"></div>
        <div class="lab__album" id="labAlbum"></div>
        <div class="lab__stagebar" aria-hidden="true"><span class="lab__mono" id="labStage"></span><span class="lab__dashes" id="labDashes"><i></i><i></i><i></i></span></div>
        <div class="lab__switch" role="group" aria-label="Which draft to show"><span class="lab__mono">Draft</span>${sw}</div>
      </div>
    </section>
    <div class="lab__dawn" aria-hidden="true"></div>
    <section class="lab__end" data-time="paper" id="labEnd">
      <div class="lab__endin">
        <h2 class="lab__h lab__h--end">Which one?</h2>
        <p class="lab__lede">The rest of the page gets built on the shape you pick. The albums that need a fix rise out of it, the wishlist and the people settle around it, and at the bottom every dot drops into your listening calendar, where the page turns white like this.</p>
        <div class="lab__again">${Object.entries(SHAPES).map(([id, s]) => `<button type="button" class="lab__pick" data-again="${id}"><i>${id.toUpperCase()}</i><b>${s.name}</b><span>${s.note}</span></button>`).join('')}</div>
        <p class="lab__mono lab__foot"><a href="#home">Back to the current home</a></p>
      </div>
    </section>`;
  }

  A.pages.lab = {
    theme: 'void',
    title: 'New home, three drafts',
    needs: 'listens',
    render(main, r) {
      if (!db.tracks.length) { main.innerHTML = '<div class="page wrap"><div class="empty"><b>No songs yet</b><span>The drafts need a library to draw.</span><a class="btn" href="#home">Back to home</a></div></div>'; return null; }
      let saved = null; try { saved = localStorage.getItem('atlas-lab-shape'); } catch (e) { /* private mode */ }
      let shape = SHAPES[r.params[0]] ? r.params[0] : SHAPES[saved] ? saved : 'a';
      let pick = pickStar();
      const t = db.totals();
      const mates = (tr) => (db.album[tr.album]?.tracks || []).map((k) => db.track[k]).filter(Boolean);
      main.innerHTML = html(t, shape);
      const $ = (s) => main.querySelector(s);
      const sec = $('#lab'), stage = $('.lab__stage'), canvas = $('.lab__canvas'), tagEl = $('#labTag'), albumEl = $('#labAlbum');
      const heroEl = $('#labHero'), countEl = $('#labCount'), markEl = $('#labMark'), termEl = $('.lab__term'), logEl = $('#labLog'), readEl = $('#labRead');
      const songEl = $('#labSong');
      let tagW = 0, stageW = innerWidth;
      let p = 0, introV = A.reduced ? 1 : 0, introDone = A.reduced, openV = 0, tagA = 0, coverBox = null, lastStage = -1, keep = null, countBox = null;

      const cos = Cosmos(canvas, {
        shape, star: pick.t, keep: [pick.t, ...mates(pick.t)], tip: $('.lab__tip'), plays: playsOf,
        onResize: () => measure(),
        keepOut: () => keep,
        onPick(tr, i) { const n = playsOf(tr); pick = { t: tr, why: `${A.fmtN(n)} ${n === 1 ? 'play' : 'plays'}`, tag: 'You picked this' }; cos.setStar(i); follow(); say('follow', `${tr.title} / ${tr.artist}`); },
        onFrame(s) {
          // the tag rides beside the followed song; the cover grows out of the spot the song was at
          tagEl.style.opacity = s.seen ? tagA : 0;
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

      /* the followed song: its tag, its readout, its album */
      function follow() {
        const tr = pick.t, al = db.album[tr.album], fam = db.fam(tr.fam);
        tagEl.innerHTML = `<b>${esc(tr.title)}</b><span>${esc(tr.artist)}</span><span class="lab__mono">[ ${esc(pick.tag)} ] ${esc(pick.why)}</span>`;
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
        albumEl.innerHTML = `<img class="lab__cover" src="${A.cover(al)}" alt="">
          <div class="lab__albody"><h2 class="lab__h lab__h--album">${esc(al.title)}</h2>
            <p class="lab__mono"><b>${esc(al.artist)}</b>${al.year ? ` <i>/</i> ${al.year}` : ''} <i>/</i> ${all.length} ${all.length === 1 ? 'track' : 'tracks'} <i>/</i> ${Math.round(al.len / 60)} min</p>
            <ol class="lab__tracks">${rows.map((x) => `<li data-key="${esc(x.key)}"${x === tr ? ' class="is-star"' : ''}><i class="lab__dot"></i><span>${String(x.n).padStart(2, '0')}</span><span class="lab__tt">${esc(x.title)}</span><span>${A.dur(x.len)}</span></li>`).join('')}</ol>
            ${more > 0 ? `<p class="lab__mono lab__more">+ ${more} more</p>` : ''}
            <a class="lab__open" href="#album-${esc(al.key)}">Open the album</a></div>`;
        measure();
      }
      /* where the album's dots land: the socket at the start of each row */
      function measure() {
        const c = canvas.getBoundingClientRect(), list = [];
        stageW = c.width; tagW = tagEl.offsetWidth;
        albumEl.querySelectorAll('.lab__tracks li').forEach((li) => {
          const b = li.querySelector('.lab__dot').getBoundingClientRect();
          list.push([cos.indexOf(db.track[li.dataset.key]), b.left + b.width / 2 - c.left, b.top + b.height / 2 - c.top]);
        });
        cos.setBullets(list);
        const cov = albumEl.querySelector('.lab__cover');
        { const b = countEl.getBoundingClientRect(); countBox = [b.left - c.left - 24, b.top - c.top - 24, b.right - c.left + 24, b.bottom - c.top + 24]; }
        if (cov) { const old = cov.style.transform; cov.style.transform = 'none'; const b = cov.getBoundingClientRect(); cov.style.transform = old; coverBox = { cx: b.left + b.width / 2 - c.left, cy: b.top + b.height / 2 - c.top }; }
      }

      /* the log */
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

      /* draft switch */
      function setShape(id, quiet) {
        if (!SHAPES[id]) return;
        shape = id; sec.dataset.shape = id; cos.setShape(id);
        main.querySelectorAll('.lab__switch [data-shape]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.shape === id)));
        $('#labShapeTag').textContent = `${id.toUpperCase()} / ${SHAPES[id].name}`;
        $('#labNote').textContent = SHAPES[id].note;
        lastStage = -1; paint();
        if (quiet) return;
        try { localStorage.setItem('atlas-lab-shape', id); } catch (e) { /* private mode */ }
        try { history.replaceState(history.state, '', '#lab-' + id); } catch (e) { /* fine */ }
        say('render', `draft ${id}: ${SHAPES[id].name.toLowerCase()}`);
      }
      main.querySelector('.lab__switch').addEventListener('click', (e) => { const b = e.target.closest('[data-shape]'); if (b) setShape(b.dataset.shape); });
      main.querySelector('.lab__again').addEventListener('click', (e) => {
        const b = e.target.closest('[data-again]'); if (!b) return;
        setShape(b.dataset.again);
        A.scrollTo(sec.offsetTop + (sec.offsetHeight - innerHeight) * 0.5, { duration: 1.6 });
      });

      /* everything on the stage that follows the scroll */
      const STAGES = ['Constellation', '', 'Album'];
      function paint() {
        const m = introDone ? clamp01((p - 0.1) / 0.3) : 0, o = introDone ? clamp01((p - 0.58) / 0.24) : 0;
        openV = o;
        cos.setMorph(m); cos.setOpen(o);
        const inA = smooth(0.8, 0.98, introV);
        const hero = inA * (1 - smooth(0.03, 0.1, p)), count = smooth(0.3, 0.42, p) * (1 - smooth(0.54, 0.62, p)), alb = smooth(0.42, 0.8, o);
        tagA = smooth(0.9, 1, introV) * (1 - smooth(0.02, 0.3, o));
        cos.setLead(tagA);
        heroEl.style.opacity = hero; heroEl.style.transform = `translateY(${(1 - inA) * 24 - smooth(0.03, 0.1, p) * 30}px)`; heroEl.style.visibility = hero > 0.01 ? 'visible' : 'hidden';
        countEl.style.opacity = count; countEl.style.transform = `translateY(${(1 - smooth(0.3, 0.42, p)) * 50 - smooth(0.54, 0.62, p) * 30}px)`; countEl.style.visibility = count > 0.01 ? 'visible' : 'hidden';
        const body = albumEl.querySelector('.lab__albody');
        if (body) { body.style.opacity = alb; body.style.transform = `translateY(${(1 - alb) * 22}px)`; }
        albumEl.style.visibility = o > 0.01 ? 'visible' : 'hidden';
        songEl.style.opacity = alb; songEl.style.transform = `translateY(${(1 - alb) * 30}px)`; songEl.style.visibility = alb > 0.01 ? 'visible' : 'hidden';
        keep = count > 0.05 ? countBox : null;
        markEl.style.opacity = smooth(0.6, 0.8, introV);
        readEl.style.opacity = smooth(0.9, 1, introV) * (1 - smooth(0.3, 0.6, o));
        termEl.style.opacity = lerp(0.62, 0.24, smooth(0.5, 1, introV)) * (1 - 0.55 * smooth(0.26, 0.4, p));
        const sg = p < 0.1 ? 0 : p < 0.58 ? 1 : 2;
        if (sg !== lastStage) {
          lastStage = sg;
          $('#labStage').innerHTML = `<b>0${sg + 1}</b> / 03 <i>/</i> ${esc(sg === 1 ? SHAPES[shape].name : STAGES[sg])}`;
          main.querySelectorAll('#labDashes i').forEach((d, i) => d.classList.toggle('on', i === sg));
        }
      }

      /* the opening: the wordmark is the library, then it lets go */
      let introTween = null;
      if (!A.reduced) {
        let seen = false; try { seen = sessionStorage.getItem('atlas-lab-seen') === '1'; sessionStorage.setItem('atlas-lab-seen', '1'); } catch (e) { /* private mode */ }
        const o = { v: 0 };
        const start = () => {
          if (!sec.isConnected) return;
          try { cos.setWord(sampleWord()); } catch (e) { /* no canvas text: the map fades in instead */ }
          introTween = gsap.to(o, { v: 1, duration: seen ? 2 : 3.8, ease: 'none', onUpdate() { introV = o.v; cos.setIntro(o.v); paint(); }, onComplete() { introDone = true; introV = 1; paint(); } });
          if (p > 0.02) introTween.timeScale(5);
        };
        const fonts = document.fonts && document.fonts.load ? document.fonts.load('700 100px "Agency FB"').catch(() => null) : Promise.resolve();
        Promise.race([fonts, new Promise((res) => setTimeout(res, 900))]).then(start);
      }

      follow();
      setShape(shape, true);
      const trig = ScrollTrigger.create({ trigger: sec, start: 'top top', end: 'bottom bottom', onUpdate(self) { p = self.progress; if (!introDone && p > 0.02) introTween?.timeScale(5); paint(); } });
      const dawn = ScrollTrigger.create({ trigger: $('#labEnd'), start: 'top 45%', onEnter: () => A.setTheme('paper'), onLeaveBack: () => A.setTheme('void') });
      const offFonts = A.on('fonts', () => measure());
      paint();
      return () => { clearTimeout(logT); introTween?.kill(); trig.kill(); dawn.kill(); offFonts?.(); cos.destroy(); };
    },
  };
})();
