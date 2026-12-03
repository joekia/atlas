'use strict';
/* The sky: every song is a star, coloured by its genre family. On the home page the stars gather
   into a dotted moon as you scroll; on Explore the same sky fills the screen with colour layers.
   One canvas, drawn on the GSAP ticker only while it is on screen. */
(function () {
  const A = window.Atlas, db = A.db;
  const TAU = Math.PI * 2;
  const MOON = [214, 229, 245];
  const hexRgb = (h) => { const n = parseInt(h.slice(1), 16); return [n >> 16, (n >> 8) & 255, n & 255]; };
  const clamp01 = (x) => (x < 0 ? 0 : x > 1 ? 1 : x);
  const smooth = (a, b, x) => { const t = clamp01((x - a) / (b - a)); return t * t * (3 - 2 * t); };
  const easeIO = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
  const lerp = (a, b, t) => a + (b - a) * t;
  A.smooth = smooth;

  /* Colour layers. Each maps a track to a palette slot; palettes are small so drawing can batch. */
  const famPal = db.families.map(([, hex]) => hexRgb(hex));
  const ramp = (stops, n) => Array.from({ length: n }, (_, i) => {
    const x = i / (n - 1) * (stops.length - 1), k = Math.min(stops.length - 2, Math.floor(x)), f = x - k;
    return [0, 1, 2].map((c) => Math.round(lerp(stops[k][c], stops[k + 1][c], f)));
  });
  const maxPlays = Math.max(1, ...db.tracks.map((t) => t.plays));
  const LAYERS = {
    genre: { label: 'Genre', pal: famPal, slot: (t) => t.fam,
      legend: () => db.families.filter((_, i) => db.albums.some((a) => a.fam === i)).map(([n, c]) => ({ name: n, c })) },
    plays: { label: 'Plays', pal: ramp([[40, 60, 92], [76, 155, 224], [142, 195, 242], [255, 236, 200]], 8),
      slot: (t) => Math.min(7, Math.round(Math.pow(t.plays / maxPlays, 0.45) * 7)), ramp: ['Never played', 'Most played'] },
    decade: { label: 'Decade', pal: ramp([[242, 196, 107], [213, 139, 176], [155, 108, 240], [76, 155, 224], [127, 227, 201]], 8),
      slot: (t) => Math.max(0, Math.min(7, Math.floor((t.year - 1955) / 10))), ramp: ['1950s', '2020s'] },
    tempo: { label: 'Tempo', pal: ramp([[76, 155, 224], [127, 227, 201], [242, 196, 107], [255, 142, 128]], 8),
      slot: (t) => Math.max(0, Math.min(7, Math.round((t.bpm - 70) / 90 * 7))), ramp: ['Slow', 'Fast'] },
  };
  A.SKY_LAYERS = LAYERS;

  /* A big library draws a sample of its songs: the most played ones, then an even spread of the rest (the same
     songs every time). Songs a page asks to see (opts.keep) are always in it. */
  const samples = {};
  A.skySample = function (mode, keep) {
    const all = db.tracks, small = Math.min(innerWidth, innerHeight) < 600;
    const cap = mode === 'home' ? (small ? 3000 : 6000) : (small ? 6000 : 12000);
    if (all.length <= cap) return all;
    const id = mode + cap;
    let s = samples[id];
    if (!s) {
      const top = all.slice().sort((a, b) => b.plays - a.plays).slice(0, Math.floor(cap * 0.3));
      const inTop = new Set(top), p = (cap - top.length) / (all.length - top.length);
      s = samples[id] = top.concat(all.filter((t) => !inTop.has(t) && A.hash(t.key) / 4294967296 < p));
    }
    if (keep && keep.length) { const have = new Set(s); const add = keep.filter((t) => !have.has(t)); if (add.length) return s.concat(add); }
    return s;
  };

  A.Sky = function (canvas, opts = {}) {
    const mode = opts.mode || 'home';
    const ctx = canvas.getContext('2d', { alpha: false });
    const tracks = A.skySample(mode, opts.keep), N = tracks.length;
    const rnd = (() => { let s = 977; return () => ((s = Math.imul(s ^ (s >>> 15), 2246822507) ^ Math.imul(s ^ (s >>> 13), 3266489909), (s ^= s >>> 16) >>> 0) / 4294967296); })();
    const gauss = () => { let u = 0, v = 0; while (!u) u = rnd(); while (!v) v = rnd(); return Math.sqrt(-2 * Math.log(u)) * Math.cos(TAU * v); };

    // Points: the songs first, then dust that gives the galaxy its arms (dust is not clickable).
    const small = Math.min(innerWidth, innerHeight) < 600;
    const D = mode === 'home' ? Math.round(Math.min(small ? 1300 : 2200, Math.max(small ? 800 : 1100, 2600 - N))) : (small ? 600 : 900);
    const M = N + D;
    const gx = new Float32Array(M), gy = new Float32Array(M), gz = new Float32Array(M);
    const mx = new Float32Array(M), my = new Float32Array(M), mz = new Float32Array(M);
    const delay = new Float32Array(M), size = new Float32Array(M), base = new Float32Array(M), dith = new Float32Array(M);
    const slot = new Uint8Array(M);
    const px = new Float32Array(N), py = new Float32Array(N), pa = new Float32Array(N);
    for (let i = 0; i < N; i++) {
      const t = tracks[i];
      gx[i] = t.g[0]; gy[i] = t.g[1] * 0.8; gz[i] = t.g[2];
      size[i] = 1.25 + 2.3 * Math.sqrt(t.plays / maxPlays);
      base[i] = 0.62 + 0.38 * Math.sqrt(t.plays / maxPlays);
    }
    for (let i = N; i < M; i++) {
      const halo = rnd() < 0.22;
      if (halo) {
        const r = 0.9 + rnd() * 0.75, th = rnd() * TAU, ph = Math.acos(2 * rnd() - 1);
        gx[i] = r * Math.sin(ph) * Math.cos(th); gy[i] = r * Math.cos(ph) * 0.5; gz[i] = r * Math.sin(ph) * Math.sin(th);
        size[i] = 0.55 + rnd() * 0.7; base[i] = 0.18 + rnd() * 0.3;
      } else {
        const arm = i % 2, r = Math.pow(rnd(), 0.7) * 1.25 + 0.04, th = arm * Math.PI + r * 2.7 + gauss() * 0.32;
        gx[i] = Math.cos(th) * r + gauss() * 0.03; gz[i] = Math.sin(th) * r + gauss() * 0.03; gy[i] = gauss() * 0.045 * (1.3 - r);
        size[i] = 0.6 + rnd() * 0.75; base[i] = 0.2 + rnd() * 0.32;
      }
    }
    for (let i = 0; i < M; i++) {
      const r = Math.hypot(gx[i], gz[i]);
      delay[i] = clamp01(0.7 * Math.min(1, r / 1.3) + 0.3 * rnd());
      dith[i] = rnd();
    }

    // The moon: a Fibonacci sphere. Bands of equal count keep the flow tidy (no criss-crossing).
    (function moonMap() {
      const order = Array.from({ length: M }, (_, i) => i).sort((a, b) => gy[b] - gy[a]);
      const B = Math.max(8, Math.round(Math.sqrt(M / 3))), per = M / B;
      const ga = Math.PI * (3 - Math.sqrt(5));
      for (let b = 0; b < B; b++) {
        const lo = Math.round(b * per), hi = Math.round((b + 1) * per);
        const gal = order.slice(lo, hi).sort((p, q) => Math.atan2(gz[p], gx[p]) - Math.atan2(gz[q], gx[q]));
        const fib = [];
        for (let k = lo; k < hi; k++) { const y = 1 - 2 * (k + 0.5) / M, r = Math.sqrt(1 - y * y), th = k * ga; fib.push([Math.cos(th) * r, y, Math.sin(th) * r]); }
        fib.sort((p, q) => Math.atan2(p[2], p[0]) - Math.atan2(q[2], q[0]));
        gal.forEach((i, k) => { mx[i] = fib[k][0]; my[i] = fib[k][1]; mz[i] = fib[k][2]; });
      }
    })();

    // A few fixed background stars that stay when the songs leave for the moon.
    const BG = Array.from({ length: 150 }, () => [rnd(), rnd(), 0.4 + rnd() * 0.9, 0.12 + rnd() * 0.35, rnd() * TAU]);
    const famCenters = db.families.map((_, f) => {
      let x = 0, y = 0, z = 0, n = 0;
      for (let i = 0; i < N; i++) if (tracks[i].fam === f) { x += gx[i]; y += gy[i]; z += gz[i]; n++; }
      return n ? [x / n, y / n, z / n, n] : null;
    });

    let layer = 'genre', filter = null, picked = -1, hover = -1;
    function applyLayer() {
      const L = LAYERS[layer];
      for (let i = 0; i < N; i++) slot[i] = L.slot(tracks[i]);
      palette = L.pal.concat([[200, 214, 232]]);
      DUST = palette.length - 1;
      for (let i = N; i < M; i++) slot[i] = DUST;
      styleCache.clear();
    }
    let palette = [], DUST = 0;
    const styleCache = new Map();
    const STEPS = 6, ALEV = 10;
    function style(key) {
      let s = styleCache.get(key);
      if (s) return s;
      const a = key % ALEV, st = ((key / ALEV) | 0) % (STEPS + 1), p = (key / ALEV / (STEPS + 1)) | 0;
      const c = palette[p] || palette[DUST], f = st / STEPS;
      s = `rgba(${Math.round(lerp(c[0], MOON[0], f))},${Math.round(lerp(c[1], MOON[1], f))},${Math.round(lerp(c[2], MOON[2], f))},${((a + 1) / ALEV).toFixed(2)})`;
      styleCache.set(key, s);
      return s;
    }
    applyLayer();

    // View state. On Explore the camera orbits a target point (cam.tx/ty/tz, in map units) at a zoom; panning
    // moves the target in the screen plane and flying to a song tweens target and zoom together.
    let W = 0, H = 0, dpr = 1, Rg = 300, Rm = 120, moonCy = 200;
    let morph = 0, rot = 0.6, rotV = 0, tilt = mode === 'home' ? 0.5 : 0.62, tiltV = 0, last = performance.now(), time = 0;
    const cam = { tx: 0, ty: 0, tz: 0, zoom: 1 };
    const ZMIN = 0.55, ZMAX = mode === 'explore' ? 40 : 3.2;
    let running = false, dirty = true, visible = true, resized = false, halo = null, flight = null;
    const reduced = A.reduced;

    function resize() {
      const r = canvas.getBoundingClientRect();
      W = Math.max(1, r.width); H = Math.max(1, r.height);
      dpr = Math.min(small ? 1.75 : 2, window.devicePixelRatio || 1);
      canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr);
      const portrait = H > W * 1.15;
      Rg = (mode === 'home' ? Math.min(W * (portrait ? 0.56 : 0.42), H * 0.62) : Math.min(W * (portrait ? 0.5 : 0.4), H * 0.56)) / 0.9;
      if (!resized) { tilt = portrait ? 0.95 : tilt; resized = true; }
      Rm = Math.max(86, Math.min(W * 0.25, H * 0.16, 168));
      moonCy = Math.max(Rm + 56, H * 0.24);
      dirty = true;
    }
    const ro = new ResizeObserver(() => { resize(); opts.onResize?.(); });
    ro.observe(canvas);
    resize();

    // Batching: a counting sort by fill style keeps style changes to a few dozen per frame.
    const keyOf = new Int32Array(M), xs = new Float32Array(M), ys = new Float32Array(M), ss = new Float32Array(M);
    const KMAX = (16 + 1) * (STEPS + 1) * ALEV;
    const counts = new Int32Array(KMAX + 1), orderBuf = new Int32Array(M);

    function frame(nowMs) {
      const now = nowMs ?? performance.now();
      const dt = Math.min(0.05, (now - last) / 1000); last = now; time += dt;
      if (!reduced) rot += dt * (mode === 'home' ? lerp(0.045, 0.09, morph) : 0.025 / Math.max(1, cam.zoom));
      if (Math.abs(rotV) > 0.00005) { rot += rotV; rotV *= 0.94; dirty = true; }
      if (Math.abs(tiltV) > 0.00005) { tilt = Math.max(0.05, Math.min(1.45, tilt + tiltV)); tiltV *= 0.9; dirty = true; }
      if (reduced && !dirty) return;
      dirty = false;
      draw();
    }

    function draw() {
      const c = ctx;
      c.setTransform(dpr, 0, 0, dpr, 0, 0);
      c.globalCompositeOperation = 'source-over';
      c.fillStyle = '#07090D'; c.fillRect(0, 0, W, H);
      const mt = easeIO(clamp01(morph));
      const cx = W / 2, cy = lerp(H * (mode === 'home' ? 0.5 : 0.48), moonCy, mt);
      const RG = Rg * cam.zoom, TX = cam.tx * RG, TY = cam.ty * RG, TZ = cam.tz * RG;
      const tl = lerp(tilt, 0.28, mt), ct = Math.cos(tl), st = Math.sin(tl), cr = Math.cos(rot), sr = Math.sin(rot);
      const F = RG * 3.4, NEAR = F * 0.8;
      const grow = mode === 'explore' ? Math.min(2.4, 1 + 0.32 * Math.log2(Math.max(1, cam.zoom))) : 1;

      // background stars (fixed, faintly twinkling)
      c.fillStyle = '#E9ECF0';
      for (const [u, v, s, a, ph] of BG) { c.globalAlpha = a * (reduced ? 1 : 0.75 + 0.25 * Math.sin(time * 0.8 + ph)); c.fillRect(u * W, v * H, s, s); }
      c.globalAlpha = 1;
      c.globalCompositeOperation = small ? 'source-over' : 'lighter';

      // nebulae: one soft glow per genre family, fading as the moon forms
      if (mt < 0.98 && layer === 'genre' && !small) {
        for (let f = 0; f < famCenters.length; f++) {
          const fc = famCenters[f]; if (!fc) continue;
          const x = fc[0] * RG - TX, y = fc[1] * RG - TY, z = fc[2] * RG - TZ;
          const x1 = x * cr - z * sr, z1 = x * sr + z * cr, y1 = y * ct - z1 * st, z2 = y * st + z1 * ct;
          if (z2 > NEAR) continue;
          const s = F / (F - z2), X = cx + x1 * s, Y = cy - y1 * s, r = RG * 0.27 * s;
          if (X + r < 0 || Y + r < 0 || X - r > W || Y - r > H) continue;
          const col = famPal[f], g = c.createRadialGradient(X, Y, 0, X, Y, r);
          g.addColorStop(0, `rgba(${col[0]},${col[1]},${col[2]},${0.075 * (1 - mt)})`); g.addColorStop(1, `rgba(${col[0]},${col[1]},${col[2]},0)`);
          c.fillStyle = g; c.fillRect(X - r, Y - r, r * 2, r * 2);
        }
      }
      // moonlight halo (drawn once per size, then stamped)
      if (mt > 0.02) {
        if (!halo || halo.R !== Rm) {
          halo = document.createElement('canvas'); halo.R = Rm;
          const sz = Math.ceil(Rm * 4.8); halo.width = halo.height = sz;
          const h = halo.getContext('2d'), g = h.createRadialGradient(sz / 2, sz / 2, Rm * 0.6, sz / 2, sz / 2, Rm * 2.3);
          g.addColorStop(0, 'rgba(142,195,242,0.13)'); g.addColorStop(1, 'rgba(142,195,242,0)');
          h.fillStyle = g; h.fillRect(0, 0, sz, sz);
        }
        c.globalAlpha = mt; c.drawImage(halo, cx - halo.width / 2, cy - halo.height / 2); c.globalAlpha = 1;
      }

      // points
      const Lx = -0.52, Ly = 0.5, Lz = 0.69;
      const moonDot = Math.max(1.35, Math.min(2.5, Rm / 62));
      counts.fill(0);
      let n = 0;
      for (let i = 0; i < M; i++) {
        const e = mode === 'home' ? easeIO(clamp01((morph - delay[i] * 0.42) / 0.58)) : 0;
        const x = lerp(gx[i] * RG - TX, mx[i] * Rm, e), y = lerp(gy[i] * RG - TY, my[i] * Rm, e), z = lerp(gz[i] * RG - TZ, mz[i] * Rm, e);
        const x1 = x * cr - z * sr, z1 = x * sr + z * cr;
        const y1 = y * ct - z1 * st, z2 = y * st + z1 * ct;
        if (z2 > NEAR) { if (i < N) pa[i] = 0; continue; }
        const s = F / (F - z2);
        const X = cx + x1 * s, Y = cy - y1 * s;
        let a = base[i] * (0.55 + 0.45 * smooth(-RG, RG * 0.6, z2));
        let sz = Math.min(9, size[i] * s * grow);
        if (e > 0) {
          // on the moon: light from the upper left, dots dithered across the terminator, back side hidden
          const nx = mx[i] * cr - mz[i] * sr, nz1 = mx[i] * sr + mz[i] * cr, ny = my[i] * ct - nz1 * st, nz = my[i] * st + nz1 * ct;
          const lit = Math.max(0, nx * Lx + ny * Ly + nz * Lz);
          const am = (lit > dith[i] * 0.92 ? 0.55 + 0.45 * lit : 0.07) * smooth(-0.1, 0.12, nz);
          a = lerp(a, am, e);
          sz = lerp(sz, moonDot, e);
        }
        if (i < N) {
          if (filter && !filter[i]) a *= 0.12;
          px[i] = X; py[i] = Y; pa[i] = a;
        }
        if (a < 0.03 || X < -8 || Y < -8 || X > W + 8 || Y > H + 8) continue;
        const k = (slot[i] * (STEPS + 1) + Math.round(e * STEPS)) * ALEV + Math.max(0, Math.min(ALEV - 1, Math.round(a * ALEV) - 1));
        keyOf[n] = k; xs[n] = X; ys[n] = Y; ss[n] = sz; counts[k + 1]++; n++;
      }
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

      // orbit and its satellite (the most played song this week), once the moon has formed
      if (mode === 'home' && mt > 0.75) {
        const oa = smooth(0.75, 1, mt);
        const rx = Rm * 1.8, ry = Rm * 0.36, rotE = -0.2;
        c.save(); c.translate(cx, cy);
        // the far half of the orbit passes behind the moon
        c.save(); c.beginPath(); c.rect(-W, -H, W * 2, H * 2); c.arc(0, 0, Rm * 1.01, 0, TAU); c.clip('evenodd');
        c.rotate(rotE); c.strokeStyle = `rgba(233,236,240,${0.13 * oa})`; c.lineWidth = 1;
        c.beginPath(); c.ellipse(0, 0, rx, ry, 0, Math.PI, TAU); c.stroke(); c.restore();
        c.rotate(rotE);
        c.strokeStyle = `rgba(233,236,240,${0.22 * oa})`;
        c.beginPath(); c.ellipse(0, 0, rx, ry, 0, 0, Math.PI); c.stroke();
        const ang = reduced ? 0.6 : time * 0.35;
        const sx = Math.cos(ang) * rx, sy = Math.sin(ang) * ry;
        const behind = Math.sin(ang) < 0 && Math.hypot(sx, sy) < Rm;
        if (!behind) {
          const g = c.createRadialGradient(sx, sy, 0, sx, sy, 12);
          g.addColorStop(0, `rgba(255,236,200,${0.9 * oa})`); g.addColorStop(1, 'rgba(255,236,200,0)');
          c.fillStyle = g; c.fillRect(sx - 12, sy - 12, 24, 24);
          c.fillStyle = `rgba(255,246,230,${oa})`; c.beginPath(); c.arc(sx, sy, 2.6, 0, TAU); c.fill();
        }
        c.restore();
      }

      // labels stay clear of the page's own header, controls and buttons (opts.safe() gives that box)
      const safe = Object.assign({ top: 132, bottom: H - 210, right: W }, opts.safe ? opts.safe() : null);
      // genre names on Explore, fading out as you zoom in past them
      const genreA = mode === 'explore' ? 1 - smooth(2.2, 4, cam.zoom) : 0;
      const placed = [];
      if (genreA > 0.02 && layer === 'genre' && opts.labels !== false) {
        c.font = '500 12.5px "IBM Plex Sans", system-ui, sans-serif'; c.textAlign = 'center';
        const labels = [];
        for (let f = 0; f < famCenters.length; f++) {
          const fc = famCenters[f]; if (!fc) continue;
          const x = fc[0] * RG - TX, y = fc[1] * RG - TY, z = fc[2] * RG - TZ;
          const x1 = x * cr - z * sr, z1 = x * sr + z * cr, y1 = y * ct - z1 * st, z2 = y * st + z1 * ct;
          if (z2 > NEAR) continue;
          const s = F / (F - z2);
          labels.push({ t: db.families[f][0], X: cx + x1 * s, Y: cy - y1 * s, z: z2 });
        }
        labels.sort((p, q) => q.z - p.z);
        for (const l of labels) {
          const w = c.measureText(l.t).width + 16;
          if (l.Y < safe.top || l.Y > safe.bottom || l.X < 0 || l.X > safe.right) continue;
          if (placed.some((p) => Math.abs(p.X - l.X) < (p.w + w) / 2 && Math.abs(p.Y - l.Y) < 22)) continue;
          placed.push({ X: l.X, Y: l.Y, w });
          c.fillStyle = `rgba(233,236,240,${(0.42 + 0.4 * smooth(-RG, RG, l.z)) * genreA})`;
          c.fillText(l.t, l.X, l.Y);
        }
      }
      // close up, the songs name themselves: the biggest ones on screen first, never overlapping
      const songA = mode === 'explore' ? smooth(2.6, 4.5, cam.zoom) : 0;
      if (songA > 0.02) {
        c.textBaseline = 'alphabetic';
        c.font = '500 12px "IBM Plex Sans", system-ui, sans-serif'; c.textAlign = 'left';
        const cand = [];
        for (let i = 0; i < N; i++) {
          if (pa[i] < 0.12 || px[i] < 0 || py[i] < safe.top || px[i] > safe.right - 60 || py[i] > safe.bottom) continue;
          cand.push(i);
        }
        cand.sort((p, q) => (q === picked) - (p === picked) || size[q] - size[p]);
        const room = [];
        let shown = 0;
        for (const i of cand) {
          if (shown >= (small ? 14 : 28)) break;
          const t = tracks[i], w = Math.min(220, c.measureText(t.title).width) + 10, X = px[i] + 9, Y = py[i] + 4;
          if (room.some((p) => X < p.X + p.w && X + w > p.X && Math.abs(p.Y - Y) < 16) || placed.some((p) => Math.abs(p.X - X) < (p.w + w) / 2 && Math.abs(p.Y - Y) < 20)) continue;
          room.push({ X, Y, w }); shown++;
          c.fillStyle = `rgba(233,236,240,${(i === picked ? 0.95 : 0.62) * songA})`;
          c.fillText(t.title.length > 34 ? t.title.slice(0, 33) + '…' : t.title, X, Y, 220);
        }
      }

      // the picked or hovered song gets a ring (and the hover tip follows its dot while the map moves)
      for (const i of [picked, hover]) {
        if (i < 0 || pa[i] < 0.05) continue;
        c.strokeStyle = 'rgba(233,236,240,.9)'; c.lineWidth = 1.5;
        c.beginPath(); c.arc(px[i], py[i], 9, 0, TAU); c.stroke();
      }
      if (hover >= 0 && opts.tip) placeTip(hover);
    }

    /* ---------------------------------------------------------------- input
       Drag turns the map. On Explore: Shift-drag (or the right or middle button) moves it, the wheel or a pinch
       zooms toward the pointer, two fingers move and zoom together, and a tap on a song flies to it. */
    let down = null, pinch = null;
    const pointers = new Map();
    const clampZ = (z) => Math.max(ZMIN, Math.min(ZMAX, z));
    function nearest(x, y, maxD = 16) {
      let best = -1, bd = maxD * maxD;
      for (let i = 0; i < N; i++) {
        if (pa[i] < 0.08) continue;
        const dx = px[i] - x, dy = py[i] - y, d = dx * dx + dy * dy;
        if (d < bd) { bd = d; best = i; }
      }
      return best;
    }
    // The screen's right and up directions in map units, for the current turn and tilt.
    function axes() {
      const cr = Math.cos(rot), sr = Math.sin(rot), ct = Math.cos(tilt), st = Math.sin(tilt);
      return [[cr, 0, -sr], [-sr * st, ct, -cr * st]];
    }
    // Move the target by a screen offset (pixels): content follows the pointer.
    function panBy(dx, dy) {
      const [rt, up] = axes(), k = Rg * cam.zoom;
      const u = -dx / k, v = dy / k;
      cam.tx = clampT(cam.tx + rt[0] * u + up[0] * v); cam.ty = clampT(cam.ty + rt[1] * u + up[1] * v); cam.tz = clampT(cam.tz + rt[2] * u + up[2] * v);
      dirty = true;
    }
    const clampT = (v) => Math.max(-2, Math.min(2, v));
    // Zoom by f keeping the map point under (x, y) where it is.
    function zoomAt(f, x, y) {
      const z0 = cam.zoom, z1 = clampZ(z0 * f);
      if (z1 === z0) return;
      const ox = x - W / 2, oy = y - H * 0.48;
      panBy(-ox, -oy); cam.zoom = z1; panBy(ox, oy);
      dirty = true;
    }
    function stopFlight() { if (flight) { flight.kill(); flight = null; } }
    function flyTo(t, zoom, dur = 1.1) {
      stopFlight();
      if (reduced || !window.gsap) { Object.assign(cam, t, { zoom }); dirty = true; return; }
      flight = gsap.to(cam, { tx: t.tx, ty: t.ty, tz: t.tz, zoom: clampZ(zoom), duration: dur, ease: 'power3.inOut', onUpdate: () => { dirty = true; }, onComplete: () => { flight = null; } });
    }
    const songAt = (i) => ({ tx: gx[i], ty: gy[i], tz: gz[i] });
    const local = (e) => { const r = canvas.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
    const explore = mode === 'explore';
    function onDown(e) {
      pointers.set(e.pointerId, local(e));
      if (pointers.size === 2 && explore) {
        const [a, b] = [...pointers.values()];
        pinch = { d: Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, mx: (a[0] + b[0]) / 2, my: (a[1] + b[1]) / 2 }; down = null; stopFlight(); return;
      }
      const [x, y] = local(e);
      const pan = explore && (e.shiftKey || e.button === 1 || e.button === 2);
      down = { x, y, t: performance.now(), lx: x, ly: y, moved: false, id: e.pointerId, pan };
      rotV = 0; tiltV = 0;
      if (pan) e.preventDefault();
    }
    function onMove(e) {
      const p = local(e);
      if (pointers.has(e.pointerId)) pointers.set(e.pointerId, p);
      if (pinch && pointers.size === 2) {
        const [a, b] = [...pointers.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, mx = (a[0] + b[0]) / 2, my = (a[1] + b[1]) / 2;
        panBy(mx - pinch.mx, my - pinch.my);
        zoomAt(d / pinch.d, mx, my);
        pinch.d = d; pinch.mx = mx; pinch.my = my; return;
      }
      if (down && down.id === e.pointerId) {
        const dx = p[0] - down.lx, dy = p[1] - down.ly;
        if (!down.moved && Math.hypot(p[0] - down.x, p[1] - down.y) > 6) {
          down.moved = true; stopFlight(); canvas.classList.add(down.pan ? 'panning' : 'dragging'); try { canvas.setPointerCapture(e.pointerId); } catch (_) {}
        }
        if (down.moved) {
          if (down.pan) panBy(dx, dy);
          else {
            const k = 0.006 / Math.sqrt(Math.max(1, cam.zoom));
            rot += dx * k; rotV = dx * k;
            if (explore) { tilt = Math.max(0.05, Math.min(1.45, tilt + dy * k * 0.66)); tiltV = dy * k * 0.66; }
          }
          down.lx = p[0]; down.ly = p[1]; dirty = true;
          setHover(-1);
        }
        return;
      }
      if (e.pointerType === 'mouse' && morph < 0.2) { setHover(nearest(p[0], p[1], 12), p); canvas.classList.toggle('can-pan', explore && e.shiftKey); }
    }
    function onUp(e) {
      pointers.delete(e.pointerId);
      if (pointers.size < 2) pinch = null;
      canvas.classList.remove('dragging', 'panning');
      if (!down || down.id !== e.pointerId) return;
      const tap = !down.moved && performance.now() - down.t < 500 && !down.pan;
      const { x, y } = down; down = null;
      if (tap && morph < 0.25) {
        const i = nearest(x, y, e.pointerType === 'mouse' ? 14 : 24);
        picked = i; dirty = true;
        if (i >= 0 && explore) { setHover(-1); flyTo(songAt(i), Math.max(cam.zoom, 7)); }
        opts.onPick?.(i >= 0 ? tracks[i] : null, i);
      }
    }
    function setHover(i, p) {
      if (i === hover) { if (i >= 0 && p) placeTip(i); return; }
      hover = i; dirty = true;
      const tip = opts.tip;
      if (!tip) return;
      if (i < 0) { tip.style.opacity = '0'; canvas.style.cursor = ''; return; }
      const t = tracks[i];
      tip.innerHTML = `${A.esc(t.title)} <span>· ${A.esc(t.artist)}</span>`;
      tip.style.opacity = '1'; canvas.style.cursor = 'pointer';
      placeTip(i);
    }
    function placeTip(i) { const tip = opts.tip; if (tip) tip.style.transform = `translate(${px[i]}px, ${py[i]}px) translate(-50%, calc(-100% - 16px))`; }
    function onLeave() { if (!down) setHover(-1); }
    function onWheel(e) {
      if (!explore) return;
      e.preventDefault();
      stopFlight();
      const [x, y] = local(e);
      const dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
      zoomAt(Math.exp(-dy * (e.ctrlKey ? 0.01 : 0.0015)), x, y);
    }
    function onKey(e) {
      if (!explore || e.altKey || e.metaKey || e.ctrlKey) return;
      const step = 60, k = e.key;
      if (k === 'ArrowLeft') panBy(step, 0); else if (k === 'ArrowRight') panBy(-step, 0);
      else if (k === 'ArrowUp') panBy(0, step); else if (k === 'ArrowDown') panBy(0, -step);
      else if (k === '+' || k === '=') zoomAt(1.4, W / 2, H * 0.48); else if (k === '-' || k === '_') zoomAt(1 / 1.4, W / 2, H * 0.48);
      else if (k === '0') flyTo({ tx: 0, ty: 0, tz: 0 }, 1, 0.9);
      else return;
      e.preventDefault(); stopFlight();
    }
    canvas.addEventListener('pointerdown', onDown);
    canvas.addEventListener('pointermove', onMove);
    canvas.addEventListener('pointerup', onUp);
    canvas.addEventListener('pointercancel', (e) => { pointers.delete(e.pointerId); down = null; pinch = null; canvas.classList.remove('dragging', 'panning'); });
    canvas.addEventListener('pointerleave', onLeave);
    canvas.addEventListener('wheel', onWheel, { passive: false });
    if (explore) {
      canvas.tabIndex = 0;
      canvas.addEventListener('keydown', onKey);
      canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    }

    /* ---------------------------------------------------------------- run only while visible */
    const io = new IntersectionObserver(([en]) => { visible = en.isIntersecting; sync(); }, { threshold: 0 });
    io.observe(canvas);
    const onVis = () => sync();
    document.addEventListener('visibilitychange', onVis);
    function sync() {
      const want = visible && !document.hidden;
      if (want && !running) { running = true; last = performance.now(); dirty = true; gsap.ticker.add(tick); }
      else if (!want && running) { running = false; gsap.ticker.remove(tick); }
    }
    const tick = () => frame();
    sync();
    draw();

    return {
      setMorph(t) { if (t !== morph) { morph = t; dirty = true; if (t > 0.2) setHover(-1); } },
      setLayer(name) { if (LAYERS[name] && name !== layer) { layer = name; applyLayer(); dirty = true; } },
      layer: () => layer,
      setFilter(fn) { filter = fn ? Uint8Array.from(tracks, (t) => (fn(t) ? 1 : 0)) : null; dirty = true; },
      pick(i) { picked = i; dirty = true; },
      indexOf: (t) => tracks.indexOf(t),
      count: () => N,
      geometry: () => ({ W, H, Rm, moonCy }),
      zoomBy(f) { stopFlight(); zoomAt(f, W / 2, H * 0.48); },
      flyToSong(i, z = 7) { if (i >= 0 && i < N) flyTo(songAt(i), Math.max(cam.zoom, z)); },
      flyToSet(list) {
        const idx = list.filter((i) => i >= 0 && i < N); if (!idx.length) return;
        let x = 0, y = 0, z = 0; for (const i of idx) { x += gx[i]; y += gy[i]; z += gz[i]; }
        x /= idx.length; y /= idx.length; z /= idx.length;
        let r = 0; for (const i of idx) r = Math.max(r, Math.hypot(gx[i] - x, gy[i] - y, gz[i] - z));
        flyTo({ tx: x, ty: y, tz: z }, Math.max(1, Math.min(10, 0.8 / Math.max(0.05, r))));
      },
      resetView() { flyTo({ tx: 0, ty: 0, tz: 0 }, 1, 0.9); },
      zoomLevel: () => cam.zoom,
      redraw() { dirty = true; },
      destroy() {
        stopFlight();
        running = false; gsap.ticker.remove(tick); io.disconnect(); ro.disconnect();
        document.removeEventListener('visibilitychange', onVis);
      },
    };
  };
})();
