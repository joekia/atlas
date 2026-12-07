'use strict';
/* Connections: everyone in the library laid out on an open canvas, close collaborators near each other.
   Drag (or two fingers) to move, pinch or scroll to zoom toward the pointer, tap someone to see who they
   worked with. Drawn only when something moves; people off screen are skipped. */
(function () {
  const A = window.Atlas, db = A.db, esc = A.esc;
  const TAU = Math.PI * 2;
  const layouts = {};   // computed once per visit to the app (per focus, in a big library)
  let layout = null;

  /* A big library shows the best-connected people (and whoever you came to see, with the people around them);
     everyone else is a search away. */
  function pickPeople(focusId) {
    const cap = Math.min(innerWidth, innerHeight) < 600 ? 150 : 220;
    const all = db.whoList;
    if (all.length <= cap) return { list: all, total: all.length, key: 'all' };
    const deg = {};
    for (const l of db.links) { deg[l.a] = (deg[l.a] || 0) + 1; deg[l.b] = (deg[l.b] || 0) + 1; }
    const ranked = all.slice().sort((a, b) => (b.tracks + 40 * (deg[b.id] || 0)) - (a.tracks + 40 * (deg[a.id] || 0)));
    let list = ranked.slice(0, cap), key = 'top' + cap;
    if (focusId && db.who[focusId] && !list.includes(db.who[focusId])) {
      const near = db.neighbours(focusId).slice(0, 24).map((n) => db.who[n.id]).filter(Boolean);
      const extra = [db.who[focusId], ...near.filter((w) => !list.includes(w))];
      list = list.slice(0, cap - extra.length).concat(extra); key = focusId;
    }
    return { list, total: all.length, key };
  }
  function computeLayout(focusId) {
    const pick = pickPeople(focusId);
    if (layouts[pick.key]) return layouts[pick.key];
    const list = pick.list, maxT = Math.max(1, ...list.map((w) => w.tracks));
    const nodes = list.map((w, k) => {
      const d = 54 + 54 * Math.sqrt(w.tracks / maxT);
      const a = k * 2.399963, r = 130 * Math.sqrt(k + 0.5);
      return { w, k, d, x: Math.cos(a) * r, y: Math.sin(a) * r, vx: 0, vy: 0, ph: (k * 1.618) % TAU };
    });
    const by = new Map(nodes.map((n) => [n.w.id, n]));
    const edges = db.links.map((l) => ({ a: by.get(l.a), b: by.get(l.b), w: l.w })).filter((e) => e.a && e.b);
    const deg = new Map(); edges.forEach((e) => { deg.set(e.a, (deg.get(e.a) || 0) + 1); deg.set(e.b, (deg.get(e.b) || 0) + 1); });
    // The map shows each person's three strongest ties (a calm backbone); everything else appears when you tap them.
    const strongest = new Map(nodes.map((n) => [n, []]));
    edges.forEach((e) => { strongest.get(e.a).push(e); strongest.get(e.b).push(e); });
    for (const list of strongest.values()) list.sort((p, q) => q.w - p.w).slice(0, 3).forEach((e) => { e.main = true; });
    const main = edges.filter((e) => e.main);
    const N = nodes.length;
    // Like Roon's map: each group of people who worked together is laid out on its own, the busiest person in
    // the middle with their people around them, then the groups are packed side by side with white space between.
    const adj = new Map(nodes.map((n) => [n, []]));
    main.forEach((e) => { adj.get(e.a).push(e.b); adj.get(e.b).push(e.a); });
    const comps = [], seen = new Set();
    for (const n of nodes) {
      if (seen.has(n)) continue;
      const c = [], st = [n]; seen.add(n);
      while (st.length) { const m = st.pop(); c.push(m); for (const o of adj.get(m)) if (!seen.has(o)) { seen.add(o); st.push(o); } }
      comps.push(c);
    }
    comps.sort((p, q) => q.length - p.length);
    const ROOM = (a, b) => (a.d + b.d) / 2 + 118;                // face, its name underneath and open air around it
    const placed = [];
    for (const c of comps) {
      const M = c.length;
      c.sort((a, b) => (adj.get(b).length - adj.get(a).length) || (b.d - a.d));
      c.forEach((n, i) => { const a = i * 2.399963, r = i ? 70 * Math.sqrt(i) : 0; n.x = Math.cos(a) * r; n.y = Math.sin(a) * r; n.vx = n.vy = 0; });
      if (M > 1) {
        const set = new Set(c), ce = main.filter((e) => set.has(e.a) && set.has(e.b)), IT = Math.min(500, 160 + M * 8);
        for (let it = 0; it < IT; it++) {
          const cool = 1 - it / IT;
          for (let i = 0; i < M; i++) for (let j = i + 1; j < M; j++) {
            const a = c[i], b = c[j];
            let dx = a.x - b.x, dy = a.y - b.y, d2 = dx * dx + dy * dy;
            if (d2 < 0.01) { dx = 0.3 + i * 0.01; dy = 0.2; d2 = 0.13; }
            const d = Math.sqrt(d2), room = ROOM(a, b);
            let f = 3.4e6 / (d2 * d);
            if (d < room) f += (room - d) * 0.3 / d;
            a.vx += dx * f; a.vy += dy * f; b.vx -= dx * f; b.vy -= dy * f;
          }
          for (const e of ce) {
            const dx = e.b.x - e.a.x, dy = e.b.y - e.a.y, d = Math.hypot(dx, dy) || 0.1;
            const f = (d - ROOM(e.a, e.b) * 1.5) * 0.06 / d;
            e.a.vx += dx * f; e.a.vy += dy * f; e.b.vx -= dx * f; e.b.vy -= dy * f;
          }
          for (const n of c) {
            n.vx -= n.x * 0.01; n.vy -= n.y * 0.01;
            const sp = Math.hypot(n.vx, n.vy), cap = 40 * cool + 2;
            if (sp > cap) { n.vx *= cap / sp; n.vy *= cap / sp; }
            n.x += n.vx; n.y += n.vy; n.vx *= 0.55; n.vy *= 0.55;
          }
        }
        for (let it = 0; it < 80; it++) for (let i = 0; i < M; i++) for (let j = i + 1; j < M; j++) {
          const a = c[i], b = c[j], dx = a.x - b.x, dy = a.y - b.y, d = Math.hypot(dx, dy) || 0.1, min = ROOM(a, b);
          if (d < min) { const q = (min - d) / 2 / d; a.x += dx * q; a.y += dy * q; b.x -= dx * q; b.y -= dy * q; }
        }
      }
      let gx = 0, gy = 0; c.forEach((n) => { gx += n.x; gy += n.y; }); gx /= M; gy /= M;
      c.forEach((n) => { n.x -= gx; n.y -= gy; });
      const rad = Math.max(...c.map((n) => Math.hypot(n.x, n.y) + n.d / 2)) + 46;
      // pack: the biggest group in the middle, each next one at the nearest free spot on a spiral
      let px = 0, py = 0;
      if (placed.length) {
        const gapC = M > 1 ? 170 : 70;
        for (let t = 1; ; t++) {
          const a = t * 0.31, r = 9 * Math.sqrt(t) * 6;
          const x = Math.cos(a) * r, y = Math.sin(a) * r * 0.78;
          if (placed.every((q) => Math.hypot(x - q.x, y - q.y) >= q.r + rad + gapC)) { px = x; py = y; break; }
        }
      }
      placed.push({ x: px, y: py, r: rad });
      c.forEach((n) => { n.x += px; n.y += py; });
    }
    let cx = 0, cy = 0; nodes.forEach((n) => { cx += n.x; cy += n.y; }); cx /= N; cy /= N;
    nodes.forEach((n) => { n.x -= cx; n.y -= cy; });
    const R = Math.max(...nodes.map((n) => Math.hypot(n.x, n.y) + n.d / 2));
    const med = nodes.map((n) => n.d).sort((p, q) => p - q)[Math.floor(N / 2)] || 72;
    return (layouts[pick.key] = { nodes, edges, main, by, R, deg, med, total: pick.total });
  }

  A.pages.connections = {
    theme: 'blue', title: 'Connections',
    render(main, r) {
      const p = r.params[0] || '';
      if (p === 'list') return renderList(main);
      if (p !== 'map') return renderTree(main, p || null);
      const focusId = null;
      layout = computeLayout(focusId);
      const { nodes, edges, by, R, med } = layout;
      const go = (id) => { const n = by.get(id); if (n) select(n); else location.hash = '#connections-' + id; };
      main.innerHTML = `<section class="conn" aria-label="Connections">
        <canvas class="conn__lines" aria-hidden="true"></canvas>
        <div class="conn__nodes" id="cnodes"></div>
        <div class="conn__top">${A.hour()}<h1>Everyone</h1><p>${layout.total > nodes.length ? `The ${nodes.length} best-connected of ${A.fmtN(layout.total)} people. Find anyone below.` : `${nodes.length} people, ${edges.length} working ties.`} Drag, zoom, tap someone.</p></div>
        <aside class="conn__card" id="ccard" aria-live="polite"></aside>
        <div class="conn__ui"><div class="field" style="position:relative"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>
            <input id="cQ" type="search" autocomplete="off" placeholder="Find someone" aria-label="Find someone on the map"><div class="conn__find mb" id="cRes" hidden></div></div>
          <button class="iconbtn" type="button" id="cOut" aria-label="Zoom out"><svg viewBox="0 0 24 24"><path d="M6 12h12"/></svg></button>
          <button class="iconbtn" type="button" id="cIn" aria-label="Zoom in"><svg viewBox="0 0 24 24"><path d="M12 6v12M6 12h12"/></svg></button>
          <a class="iconbtn" href="#connections" aria-label="Back to the tree"><svg viewBox="0 0 24 24"><circle cx="5" cy="12" r="2"/><circle cx="19" cy="6" r="2"/><circle cx="19" cy="18" r="2"/><path d="M7 12h4M11 12c3 0 3-6 6-6M11 12c3 0 3 6 6 6"/></svg></a>
          <a class="iconbtn" href="#connections-list" aria-label="Show as a list"><svg viewBox="0 0 24 24"><path d="M8 7h11M8 12h11M8 17h11M4.5 7h.01M4.5 12h.01M4.5 17h.01"/></svg></a></div></section>`;
      const sec = main.querySelector('.conn'), host = sec.querySelector('#cnodes'), canvas = sec.querySelector('canvas'), ctx = canvas.getContext('2d');
      const card = sec.querySelector('#ccard');
      // nodes as buttons, most connected first in the tab order
      nodes.forEach((n) => {
        const b = document.createElement('button');
        b.type = 'button'; b.className = 'cn'; b.dataset.id = n.w.id;
        const roleTxt = n.w.kind === 'person' ? n.w.role : 'Artist';
        b.setAttribute('aria-label', `${n.w.name} ${roleTxt}, ${A.roleLine(n.w)}`);
        b.innerHTML = `${A.face(n.w)}<span class="cn__name">${esc(n.w.name)}</span> <span class="cn__role">${esc(roleTxt)}</span>`;
        b.firstElementChild?.setAttribute('aria-hidden', 'true');
        host.appendChild(b); n.el = b; n.faceEl = b.children[0]; n.nameEl = b.children[1]; n.roleEl = b.children[2];
      });
      // where the face's middle and the name sit inside a node, for placing the name under a shrunken face
      nodes.forEach((n) => { n.c = n.faceEl.offsetTop + n.faceEl.offsetHeight / 2; n.nt = n.nameEl.offsetTop; });

      // nodes stack by size (bigger on top) inside their own layer, so the card and controls always sit above them
      nodes.slice().sort((a, b) => a.d - b.d).forEach((n, i) => { n.el.style.zIndex = String(i + 1); });

      /* A flat, open canvas: the map moves under the camera (cam.x/y in layout units, cam.z = pixels per unit).
         Nothing is redrawn while nothing moves, and people off screen aren't touched at all. */
      let W = 0, H = 0, dpr = 1, fitZ = 1, dirty = true, styleGen = 1;
      const cam = { x: 0, y: 0, z: 1 };
      // Moving without zooming just slides the drawn layer (one transform) until it nears the edge of a margin
      // drawn around the screen; then everything is laid out again around the new view.
      const PAD = 260, base = { x: 0, y: 0, z: 0 };
      let focus = null, vx = 0, vy = 0, intro = A.reduced ? 1 : 0;
      const last = { x: NaN, y: NaN, z: NaN, W: 0, H: 0 };
      function resize() {
        const b = sec.getBoundingClientRect(); W = b.width; H = b.height;
        dpr = Math.min(2, devicePixelRatio || 1);
        canvas.width = (W + 2 * PAD) * dpr; canvas.height = (H + 2 * PAD) * dpr;
        fitZ = Math.max(0.05, Math.min(W - 48, H - 240) / (2 * R));
        if (!resize.done) { cam.z = startZ() * 0.7; resize.done = true; }
        dirty = true;
      }
      const ro = new ResizeObserver(resize); ro.observe(sec); resize();
      const cy0 = () => H * 0.5;
      // zoom is set by how big a typical face looks: about 64 px on arrival (56 on a phone)
      function startZ() { return Math.max(fitZ * 1.1, (W < 760 ? 36 : 40) / med); }
      const neighbours = (n) => new Set(edges.filter((e) => e.a === n || e.b === n).map((e) => (e.a === n ? e.b : e.a)));
      let nbSet = new Set();
      const lerp = (a, b, t) => a + (b - a) * t;

      function frame() {
        if (intro < 1) { intro = Math.min(1, intro + 1 / 60); dirty = true; }
        if (!drag && !pinch && (Math.abs(vx) > 0.05 || Math.abs(vy) > 0.05)) { cam.x -= vx / cam.z; cam.y -= vy / cam.z; vx *= 0.9; vy *= 0.9; }
        if (cam.x !== last.x || cam.y !== last.y || cam.z !== last.z || W !== last.W || H !== last.H) {
          last.x = cam.x; last.y = cam.y; last.z = cam.z; last.W = W; last.H = H; dirty = true;
        } else if (settle && !drag && !pinch) { settle = false; dirty = true; }
        if (!dirty) return;
        dirty = false;
        const ox = (base.x - cam.x) * cam.z, oy = (base.y - cam.y) * cam.z;
        if (cam.z === base.z && n0 === styleGen && intro >= 1 && Math.abs(ox) < PAD * 0.85 && Math.abs(oy) < PAD * 0.85 && (drag?.moved || pinch || Math.abs(vx) > 0.05 || Math.abs(vy) > 0.05)) {
          const t = `translate3d(${ox.toFixed(1)}px,${oy.toFixed(1)}px,0)`;
          host.style.transform = t; canvas.style.transform = t;
          settle = true;
          return;
        }
        settle = false;
        draw();
      }
      let settle = false;
      function draw() {
        const ei = 1 - Math.pow(1 - intro, 3), z = cam.z, cx = W / 2, cy = cy0();
        base.x = cam.x; base.y = cam.y; base.z = z;
        host.style.transform = ''; canvas.style.transform = '';
        for (const n of nodes) {
          const X = cx + (n.x - cam.x) * z, Y = cy + (n.y - cam.y) * z, s = (n.d * z) / 72, half = 64 * s + 24 + PAD;
          n.X = X; n.Y = Y;
          const on = X > -half && X < W + half && Y > -half && Y < H + half;
          if (!on) { if (n.vis) { n.el.style.visibility = 'hidden'; n.vis = false; } continue; }
          if (!n.vis) { n.el.style.visibility = ''; n.vis = true; n.op = null; }
          const delay = Math.min(0.6, n.k / nodes.length * 0.8), e = intro < 1 ? Math.max(0, Math.min(1, (ei - delay) / (1 - delay))) : 1;
          const x = e < 1 ? lerp(cx, X, e) : X, y = e < 1 ? lerp(cy, Y, e) : Y, sc = e < 1 ? s * (0.4 + 0.6 * e) : s;
          // Names stay readable when the faces get small, like the fixed-size labels on Roon's map. Zoomed in, the
          // whole node scales. Zoomed out, the node stops at 0.88 and only the face inside it keeps shrinking, with
          // the labels moved up under it. (Scaling the node all the way down and the labels back up inside it made
          // each node's layer as big as its blown-up labels: Safari reserved gigabytes for them and reloaded the page.)
          const K = Math.max(sc, 0.88), f = (sc / K).toFixed(3);
          n.el.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(1)}px,0) scale(${K.toFixed(3)})`;
          if (f !== n.f) {
            n.f = f;
            const dy = ((n.nt - n.c) * (sc / K - 1)).toFixed(1);
            n.faceEl.style.transform = f === '1.000' ? '' : `scale(${f})`;
            n.nameEl.style.transform = n.roleEl.style.transform = +dy ? `translateY(${dy}px)` : '';
          }
          const dim = focus && n !== focus && !nbSet.has(n);
          const op = (e * (dim ? 0.16 : 1)).toFixed(2);
          if (op !== n.op) { n.el.style.opacity = op; n.op = op; }
          const px = n.d * z, name = px > 34 || (px > 18 && (layout.deg.get(n) || 0) >= 4) || n === focus || (focus && nbSet.has(n)), role = px > 84 || n === focus;
          if (name !== n.nm) { n.el.classList.toggle('cn--name', name); n.nm = name; }
          if (role !== n.rl) { n.el.classList.toggle('cn--role', role); n.rl = role; }
        }
        n0 = styleGen;
        const col = lineColours(ctx);
        ctx.setTransform(dpr, 0, 0, dpr, PAD * dpr, PAD * dpr);
        ctx.clearRect(-PAD, -PAD, W + 2 * PAD, H + 2 * PAD);
        // ties, drawn like Roon's map: thin straight grey lines, purple for the person in focus; skipped when both
        // ends are off the same side
        ctx.lineCap = 'round';
        for (const e of edges) {
          const a = e.a, b = e.b;
          if (!e.main && !(focus && (a === focus || b === focus))) continue;
          if ((a.X < -PAD && b.X < -PAD) || (a.X > W + PAD && b.X > W + PAD) || (a.Y < -PAD && b.Y < -PAD) || (a.Y > H + PAD && b.Y > H + PAD)) continue;
          const hot = focus && (a === focus || b === focus);
          const al = (hot ? 0.85 : focus ? 0.05 : 0.2) * ei;
          if (al < 0.01) continue;
          ctx.strokeStyle = hot ? `rgba(${col.acc},${al})` : `rgba(${col.ink},${al})`;
          ctx.lineWidth = hot ? 1.2 + Math.min(2.5, Math.log1p(e.w) / 1.6) : 1;
          ctx.beginPath(); ctx.moveTo(a.X, a.Y); ctx.lineTo(b.X, b.Y); ctx.stroke();
        }
      }
      let n0 = 0;
      gsap.ticker.add(frame);

      // input: drag to move, wheel and pinch to zoom toward the pointer, two fingers move too, tap a face to focus
      let drag = null; const pts = new Map(); let pinch = null;
      const clampZ = (zz) => Math.max(Math.min(fitZ * 0.8, 14 / med), Math.min(320 / med, zz));
      const rel = (cx_, cy_) => { const b = sec.getBoundingClientRect(); return [cx_ - b.left, cy_ - b.top]; };
      function zoomAt(f, x, y) {
        const z0 = cam.z, z1 = clampZ(z0 * f); if (z1 === z0) return;
        const wx = cam.x + (x - W / 2) / z0, wy = cam.y + (y - cy0()) / z0;
        cam.z = z1; cam.x = wx - (x - W / 2) / z1; cam.y = wy - (y - cy0()) / z1;
      }
      sec.addEventListener('pointerdown', (e) => {
        if (e.target.closest('.conn__ui, .conn__card')) return;
        gsap.killTweensOf(cam);
        pts.set(e.pointerId, rel(e.clientX, e.clientY));
        if (pts.size === 2) { const [a, b] = [...pts.values()]; pinch = { d: Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, mx: (a[0] + b[0]) / 2, my: (a[1] + b[1]) / 2 }; drag = null; return; }
        drag = { x: e.clientX, y: e.clientY, lx: e.clientX, ly: e.clientY, moved: false, id: e.pointerId, t: performance.now(), target: e.target.closest('.cn') };
        vx = vy = 0;
      });
      sec.addEventListener('pointermove', (e) => {
        if (pts.has(e.pointerId)) pts.set(e.pointerId, rel(e.clientX, e.clientY));
        if (pinch && pts.size === 2) {
          const [a, b] = [...pts.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, mx = (a[0] + b[0]) / 2, my = (a[1] + b[1]) / 2;
          cam.x -= (mx - pinch.mx) / cam.z; cam.y -= (my - pinch.my) / cam.z;
          zoomAt(d / pinch.d, mx, my);
          pinch.d = d; pinch.mx = mx; pinch.my = my; return;
        }
        if (!drag || drag.id !== e.pointerId) return;
        const dx = e.clientX - drag.lx, dy = e.clientY - drag.ly;
        if (!drag.moved && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) { drag.moved = true; sec.classList.add('is-dragging'); try { sec.setPointerCapture(e.pointerId); } catch (_) {} }
        if (drag.moved) { cam.x -= dx / cam.z; cam.y -= dy / cam.z; vx = dx; vy = dy; drag.lx = e.clientX; drag.ly = e.clientY; }
      });
      const up = (e) => {
        pts.delete(e.pointerId); if (pts.size < 2) pinch = null;
        sec.classList.remove('is-dragging');
        if (!drag || drag.id !== e.pointerId) return;
        const d = drag; drag = null;
        if (!d.moved && performance.now() - d.t < 500) {
          if (d.target) select(by.get(d.target.dataset.id)); else if (!e.target.closest('.conn__card, .conn__ui')) select(null);
        }
      };
      sec.addEventListener('pointerup', up);
      sec.addEventListener('pointercancel', (e) => { pts.delete(e.pointerId); drag = null; pinch = null; sec.classList.remove('is-dragging'); });
      sec.addEventListener('wheel', (e) => {
        if (e.target.closest('.conn__card, .conn__find')) return;
        e.preventDefault(); gsap.killTweensOf(cam);
        if (e.ctrlKey && sec._gesture) return;
        const [x, y] = rel(e.clientX, e.clientY), dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
        zoomAt(Math.exp(-dy * (e.ctrlKey ? 0.01 : 0.0015)), x, y);
      }, { passive: false });
      gesturesZoom(sec, pts, () => [W / 2, cy0()], rel, zoomAt);
      sec.querySelector('#cIn').onclick = () => gsap.to(cam, { z: clampZ(cam.z * 1.5), duration: 0.6, ease: 'expo.out' });
      sec.querySelector('#cOut').onclick = () => gsap.to(cam, { z: clampZ(cam.z / 1.5), duration: 0.6, ease: 'expo.out' });
      host.addEventListener('click', (e) => { const b = e.target.closest('.cn'); if (b && e.detail === 0) select(by.get(b.dataset.id)); });   // keyboard Enter
      host.addEventListener('focusin', (e) => { const b = e.target.closest('.cn'); if (b && b.matches(':focus-visible')) glide(by.get(b.dataset.id), false); });

      function glide(n, zoomIn = true) {
        // keep the person clear of the card: a little left of centre on a wide screen, a little up on a phone
        const dx = W >= 760 ? -Math.min(200, W * 0.14) : 0, dy = W < 760 ? (150 + (H - 162 - H * 0.42)) / 2 - H / 2 : 0;
        const z = zoomIn ? clampZ(Math.max(cam.z, 92 / med)) : cam.z;
        gsap.to(cam, { x: n.x - dx / z, y: n.y - dy / z, z, duration: A.reduced ? 0.01 : 1.1, ease: 'expo.inOut' });
      }
      function select(n) {
        nodes.forEach((m) => m.el.classList.remove('is-focus'));
        focus = n; nbSet = n ? neighbours(n) : new Set(); styleGen++; dirty = true;
        if (!n) { gsap.to(card, { autoAlpha: 0, duration: 0.25 }); return; }
        n.el.classList.add('is-focus');
        glide(n);
        const nb = db.neighbours(n.w.id);
        card.innerHTML = `<button class="iconbtn conn__x" type="button" aria-label="Close"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg></button>
          ${A.face(n.w)}<h2>${esc(n.w.name)}</h2><p>${esc(A.roleLine(n.w))} · worked with ${nb.length} ${nb.length === 1 ? 'person' : 'people'}</p>
          <ul>${nb.slice(0, 12).map((x) => `<li><button type="button" data-go="${x.id}">${A.face(db.who[x.id])}${esc(db.who[x.id].name)}<span>${x.w} songs</span></button></li>`).join('')}</ul>
          <div class="acts"><a class="btn btn--sm" href="#person-${n.w.id}">Open their page</a></div>`;
        card.querySelector('.conn__x').onclick = () => select(null);
        card.querySelector('ul').onclick = (e) => { const b = e.target.closest('[data-go]'); if (b) go(b.dataset.go); };
        gsap.fromTo(card, { autoAlpha: 0, y: 16 }, { autoAlpha: 1, y: 0, duration: A.reduced ? 0.01 : 0.7, ease: 'expo.out' });
      }
      // find someone
      const q = sec.querySelector('#cQ'), res = sec.querySelector('#cRes');
      q.addEventListener('input', () => {
        const f = A.fold(q.value.trim());
        const hits = f ? db.whoList.filter((w) => A.fold(w.name).includes(f)).slice(0, 6) : [];
        res.hidden = !f;
        res.innerHTML = hits.length ? hits.map((w) => `<button type="button" class="mbrow" data-go="${w.id}">${A.face(w)}<span class="mbrow__t"><b>${esc(w.name)}</b><span>${esc(A.roleLine(w))}</span></span></button>`).join('') : '<p class="srow__none">Nobody by that name.</p>';
      });
      q.addEventListener('keydown', (e) => { if (e.key === 'Enter') { const b = res.querySelector('[data-go]'); if (b) { e.preventDefault(); b.click(); } } if (e.key === 'Escape') { q.value = ''; res.hidden = true; } });
      res.addEventListener('click', (e) => { const b = e.target.closest('[data-go]'); if (b) { q.value = ''; res.hidden = true; q.blur(); go(b.dataset.go); } });
      const onKey = (e) => {
        if (e.key === 'Escape' && focus && !document.querySelector('#sheet:not([hidden])')) { select(null); return; }
        if (e.target.closest && e.target.closest('input, textarea, select') || e.altKey || e.metaKey || e.ctrlKey) return;
        const k = e.key, st = 80 / cam.z;
        if (k === 'ArrowLeft') cam.x -= st; else if (k === 'ArrowRight') cam.x += st; else if (k === 'ArrowUp') cam.y -= st; else if (k === 'ArrowDown') cam.y += st;
        else if (k === '+' || k === '=') zoomAt(1.4, W / 2, cy0()); else if (k === '-' || k === '_') zoomAt(1 / 1.4, W / 2, cy0());
        else return;
        e.preventDefault(); gsap.killTweensOf(cam);
      };
      document.addEventListener('keydown', onKey);
      const want = focusId;
      if (want && by.get(want)) setTimeout(() => select(by.get(want)), A.reduced ? 0 : 900);
      else gsap.to(cam, { z: startZ(), duration: A.reduced ? 0.01 : 2.2, ease: 'expo.out', delay: 0.15 });
      return () => { gsap.ticker.remove(frame); ro.disconnect(); document.removeEventListener('keydown', onKey); };
    },
  };


  /* ---------------------------------------------------------------- the tree (the default view, 0.6.5)
     Type an artist, band or producer: they sit at the root, and their people branch out by what they did
     (members and guests first, then producers, then writers and engineers). Open anyone to see the rest of their
     work; any name can become the new root. For an artist, MusicBrainz and Wikidata add who they came from:
     the bands their members went on to, who inspired them and who they inspired. */
  const FAM_OF = (role) => (A.db.S.ROLE_FAMILY && A.db.S.ROLE_FAMILY[role]) || (/vocal|guitar|bass|drum|keyboard|piano|synth|perform|instrument|strings|horn|sax|percussion|featur/i.test(role) ? 'performance'
    : /produc|arrang|program/i.test(role) ? 'production' : /engineer|mix|master|record/i.test(role) ? 'engineering' : /compos|lyric|writ/i.test(role) ? 'writing' : 'performance');
  const GROUPS = [['performance', 'Members and guests', true], ['production', 'Producers', true], ['writing', 'Writers', false], ['engineering', 'Engineers and mixers', false]];
  const isId = (s) => /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(String(s || ''));
  const lineageCache = {};
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;

  // Who did what for an artist, from the album credits and the songs' own artists.
  function peopleOf(artistId) {
    const art = db.artist[artistId];
    const albums = new Set(art ? art.albums : []);
    const out = new Map();
    const add = (w, role, albumKey) => {
      if (!w || w.id === artistId) return;
      let e = out.get(w.id);
      if (!e) out.set(w.id, (e = { w, roles: new Map(), albums: new Set() }));
      e.roles.set(role, (e.roles.get(role) || 0) + 1);
      if (albumKey) e.albums.add(albumKey);
    };
    for (const k of albums) {
      const al = db.album[k]; if (!al) continue;
      for (const [name, role, pid] of al.credits || []) {
        const p = pid ? db.person[pid] : null;
        add(p ? db.who[p.artistId || p.id] : db.whoList.find((x) => x.name === name), role || 'Credit', k);
      }
      for (const tk of al.tracks) { const t = db.track[tk]; if (t && t.artistId && t.artistId !== artistId) add(db.who[t.artistId], 'Featured', k); }
    }
    // people whose credits name this artist but who aren't on the album's short credit list
    for (const p of A.db.S.people) {
      if (!p.artists || !p.artists[artistId]) continue;
      const w = db.who[p.artistId || p.id];
      if (!w || out.has(w.id) || w.id === artistId) continue;
      for (const [role] of Object.entries(p.roles || {}).sort((a, b) => b[1] - a[1]).slice(0, 2)) add(w, role, null);
      for (const k of p.albums) if (albums.has(k)) out.get(w.id)?.albums.add(k);
    }
    return [...out.values()].map((e) => {
      const roles = [...e.roles.entries()].sort((a, b) => b[1] - a[1]).map(([r]) => r);
      return { w: e.w, roles, fam: FAM_OF(roles[0]), albums: [...e.albums] };
    });
  }

  function renderTree(main, rootId) {
    const root = rootId ? db.who[rootId] : null;
    main.innerHTML = `<section class="tree" aria-label="Connections">
      <header class="tree__head">${A.hour()}
        <div class="tree__bar"><h1>Connections</h1>
          <div class="seg" role="group" aria-label="View"><button type="button" aria-pressed="true">Tree</button><button type="button" data-view="map">Everyone</button><button type="button" data-view="list">List</button></div></div>
        <div class="tree__findwrap"><div class="field field--xl tree__find"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>
          <input id="tQ" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" placeholder="Artist, band or producer" aria-label="Start the tree from" role="combobox" aria-expanded="false" aria-controls="tRes" aria-autocomplete="list" value="${root ? esc(root.name) : ''}"></div>
          <div class="tree__res mb" id="tRes" role="listbox" hidden></div></div>
      </header>
      <div class="sp" id="tStage">
        <canvas class="sp__lines" aria-hidden="true"></canvas>
        <div class="sp__nodes" id="tNodes"></div>
        <aside class="sp__card" id="tCard" aria-live="polite"></aside>
        <div class="sp__ui"><button class="iconbtn" type="button" id="tOut" aria-label="Zoom out"><svg viewBox="0 0 24 24"><path d="M6 12h12"/></svg></button>
          <button class="iconbtn" type="button" id="tIn" aria-label="Zoom in"><svg viewBox="0 0 24 24"><path d="M12 6v12M6 12h12"/></svg></button>
          <button class="iconbtn" type="button" id="tHome" aria-label="Back to the middle"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3"/></svg></button></div>
      </div>
    </section>`;
    const sec = main.querySelector('.tree'), q = sec.querySelector('#tQ'), res = sec.querySelector('#tRes');
    const stage = sec.querySelector('#tStage'), canvas = stage.querySelector('canvas'), ctx = canvas.getContext('2d'), host = sec.querySelector('#tNodes'), card = sec.querySelector('#tCard');
    sec.querySelector('.seg').onclick = (e) => { const b = e.target.closest('[data-view]'); if (b) location.hash = '#connections-' + b.dataset.view; };
    const goRoot = (id) => { if (id && id !== rootId) location.hash = '#connections-' + id; };

    // ---- find someone
    const findHits = (f) => db.whoList.filter((w) => A.fold(w.name).includes(f))
      .sort((a, b) => (a.kind === 'person') - (b.kind === 'person') || (A.fold(b.name).startsWith(f) - A.fold(a.name).startsWith(f)) || b.tracks - a.tracks).slice(0, 8);
    q.addEventListener('input', () => {
      const f = A.fold(q.value.trim());
      const hits = f ? findHits(f) : [];
      res.hidden = !f; q.setAttribute('aria-expanded', String(!!f));
      res.innerHTML = hits.length ? hits.map((w) => `<button type="button" class="mbrow" role="option" data-go="${w.id}">${A.face(w)}<span class="mbrow__t"><b>${esc(w.name)}</b><span>${esc(A.roleLine(w))}</span></span></button>`).join('')
        : '<p class="srow__none">Nobody by that name in your library.</p>';
    });
    q.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') { const b = res.querySelector('[data-go]'); if (b) { e.preventDefault(); goRoot(b.dataset.go); } }
      if (e.key === 'Escape') { res.hidden = true; q.setAttribute('aria-expanded', 'false'); }
    });
    res.addEventListener('click', (e) => { const b = e.target.closest('[data-go]'); if (b) goRoot(b.dataset.go); });
    q.addEventListener('focus', () => { if (q.value.trim() && root && A.fold(q.value) === A.fold(root.name)) q.select(); });

    if (!root) {
      stage.classList.add('sp--empty');
      const top = db.whoList.filter((w) => w.kind !== 'person').slice(0, 10);
      const prods = db.whoList.filter((w) => w.kind === 'person' && w.family === 'production').slice(0, 4);
      stage.innerHTML = `<div class="tree__empty"><p class="tree__lead">Start with anyone in your library. They sit in the middle; tap a group around them and their people spread out from there. Tap anyone to keep going.</p>
        <p class="label">Your most played artists</p><div class="chips tree__chips">${top.map((w) => `<button class="chip" type="button" data-go="${w.id}">${A.face(w, '', 24)}${esc(w.name)}</button>`).join('')}</div>
        ${prods.length ? `<p class="label">Or a producer</p><div class="chips tree__chips">${prods.map((w) => `<button class="chip" type="button" data-go="${w.id}">${A.face(w, '', 24)}${esc(w.name)}</button>`).join('')}</div>` : ''}</div>`;
      stage.onclick = (e) => { const b = e.target.closest('[data-go]'); if (b) goRoot(b.dataset.go); };
      setTimeout(() => { if (matchMedia('(pointer: fine)').matches) q.focus(); }, 300);
      return () => {};
    }

    // ---- the model: nodes with children that are worked out when they open
    let seq = 0;
    const N = (o) => Object.assign({ key: 'n' + seq++, open: false, kids: null }, o);
    const albumNode = (k, note) => { const a = db.album[k]; return a ? N({ kind: 'album', album: a, note }) : null; };
    const byYear = (a, b) => (db.album[a]?.year || 0) - (db.album[b]?.year || 0);
    function workOf(w, exclude) {
      // the rest of someone's work: albums they're on, newest last; the root's own albums at the end
      const keys = [...new Set(w.albums)].sort(byYear);
      const other = keys.filter((k) => db.album[k]?.artistId !== exclude), mine = keys.filter((k) => db.album[k]?.artistId === exclude);
      return [...other.map((k) => albumNode(k)), ...mine.map((k) => albumNode(k, 'with ' + root.name))].filter(Boolean);
    }
    const whoNode = (w, sub, extra) => N(Object.assign({ kind: 'who', w, sub, expand: () => workOf(w, root.id) }, extra));
    const lin = { state: 'off', data: null };
    function rootKids() {
      const kids = [];
      if (root.kind !== 'person') {
        const ppl = peopleOf(root.id);
        const members = new Map((lin.data?.members || []).map((m) => [m.id, m]));
        for (const [fam, label, open] of GROUPS) {
          let rows = ppl.filter((p) => p.fam === fam);
          if (fam === 'performance') {
            // MusicBrainz members first (in the library or not), then everyone credited as playing or singing
            const inLib = new Set(rows.map((p) => p.w.id));
            const mem = [...members.values()];
            const memRows = mem.map((m) => (db.who[m.id] ? null : N({ kind: 'ext', name: m.name, sub: ['Member', m.years, m.roles.join(', ')].filter(Boolean).join(' · '), href: 'https://musicbrainz.org/artist/' + m.id })));
            rows.sort((a, b) => (members.has(b.w.id) - members.has(a.w.id)) || b.albums.length - a.albums.length);
            const nodes = rows.map((p) => { const m = members.get(p.w.id); return whoNode(p.w, m ? ['Member', m.years, m.roles.join(', ')].filter(Boolean).join(' · ') : `${p.roles.slice(0, 2).join(', ')} · ${plural(p.albums.length || 1, 'album')}`); });
            for (const m of mem) if (db.who[m.id] && !inLib.has(m.id)) nodes.unshift(whoNode(db.who[m.id], ['Member', m.years, m.roles.join(', ')].filter(Boolean).join(' · ')));
            const all = [...nodes, ...memRows.filter(Boolean)];
            if (all.length) kids.push(N({ kind: 'group', label, count: all.length, open, list: all }));
            continue;
          }
          rows.sort((a, b) => b.albums.length - a.albums.length || b.w.tracks - a.w.tracks);
          if (rows.length) kids.push(N({ kind: 'group', label, count: rows.length, open, list: rows.map((p) => whoNode(p.w, `${p.roles.slice(0, 2).join(', ')} · ${plural(p.albums.length || 1, 'album')} with them`)) }));
        }
        const own = (db.artist[root.id]?.albums || []).slice().sort(byYear);
        if (own.length) kids.push(N({ kind: 'group', label: 'Their albums', count: own.length, open: false, list: own.map((k) => albumNode(k)).filter(Boolean) }));
      } else {
        // a producer or engineer at the root: the artists they worked with, each opening into the albums
        const by = new Map();
        for (const k of root.albums) { const a = db.album[k]; if (!a) continue; const e = by.get(a.artistId) || { id: a.artistId, name: a.artist, keys: [] }; e.keys.push(k); by.set(a.artistId, e); }
        const rows = [...by.values()].sort((a, b) => b.keys.length - a.keys.length);
        kids.push(N({ kind: 'group', label: 'Artists they worked with', count: rows.length, open: true, list: rows.map((e) => {
          const w = db.who[e.id];
          return w ? whoNode(w, `${plural(e.keys.length, 'album')} together`, { expand: () => e.keys.sort(byYear).map((k) => albumNode(k)).filter(Boolean) })
            : N({ kind: 'group', label: e.name, count: e.keys.length, open: false, list: e.keys.map((k) => albumNode(k)).filter(Boolean) });
        }) }));
      }
      // where they came from, from MusicBrainz and Wikidata
      const L = lin.data;
      const extOrWho = (x, sub) => (x.id && db.who[x.id] ? whoNode(db.who[x.id], sub, { inLib: true })
        : N({ kind: 'ext', name: x.name, sub: sub ? sub + ' · not in your library' : 'Not in your library', href: x.id ? 'https://musicbrainz.org/artist/' + x.id : x.qid ? 'https://www.wikidata.org/wiki/' + x.qid : null }));
      if (lin.state === 'loading') kids.push(N({ kind: 'note', label: 'Looking up who they came from…', busy: true }));
      else if (L && !L.error) {
        if (L.bands?.length) kids.push(N({ kind: 'group', label: 'Bands they were in', count: L.bands.length, open: true, list: L.bands.map((b) => extOrWho(b, b.years ? 'Member ' + b.years : 'Member')) }));
        if (L.offshoots?.length) kids.push(N({ kind: 'group', label: 'Members went on to', count: L.offshoots.length, open: true, list: L.offshoots.map((o) => extOrWho(o, 'Through ' + o.via.join(', '))) }));
        if (L.influencedBy?.length) kids.push(N({ kind: 'group', label: 'Inspired by', count: L.influencedBy.length, open: true, list: L.influencedBy.map((x) => extOrWho(x, '')) }));
        if (L.influenced?.length) kids.push(N({ kind: 'group', label: 'Inspired', count: L.influenced.length, open: false, list: L.influenced.map((x) => extOrWho(x, '')) }));
        if (!L.bands?.length && !L.offshoots?.length && !L.influencedBy?.length && !L.influenced?.length) kids.push(N({ kind: 'note', label: L.qid ? 'MusicBrainz and Wikidata list no bands or influences for them yet.' : 'MusicBrainz has no members or Wikidata link for them yet.' }));
      } else if (L && L.error) kids.push(N({ kind: 'note', label: L.error }));
      return kids;
    }
    const top = N({ kind: 'root', w: root, open: true });
    const kidsOf = (n) => {
      if (n.kids) return n.kids;
      if (n.kind === 'root') n.kids = rootKids();
      else if (n.kind === 'group') n.kids = n.list.length > SHOW + 1 ? [...n.list.slice(0, SHOW), N({ kind: 'more', rest: n.list.slice(SHOW), label: `${n.list.length - SHOW} more` })] : n.list;
      else if (n.expand) { const all = n.expand(); n.kids = all.length > SHOW + 1 ? [...all.slice(0, SHOW), N({ kind: 'more', rest: all.slice(SHOW), label: `${all.length - SHOW} more` })] : all; }
      else n.kids = [];
      return n.kids;
    };
    const canOpen = (n) => n.kind === 'group' || (n.kind === 'who' && n.w.albums.length > 0);

    // ---- the sprawl: every open node fans its children out away from where it came from, on an open canvas
    const SHOW = 6;                                     // bubbles per fan before a "more" bubble
    const D = { root: 168, group: 64, who: 112, album: 104, ext: 92, more: 76, note: 64 };          // bubble sizes
    const FOOT = { root: 128, group: 96, who: 104, album: 100, ext: 94, more: 58, note: 120 };      // room each needs, labels included
    const els = new Map();
    let vis = [], selected = null, alive = true, firstFit = true;
    const cam = { x: 0, y: 0, z: 0.8 };
    let W = 0, H = 0, dpr = 1, dirty = true;

    function layout() {
      const out = [];
      const walk = (n, depth, parent) => { n.depth = depth; n.parent = parent; out.push(n); if (n.open) for (const c of kidsOf(n)) walk(c, depth + 1, n); };
      walk(top, 0, null);
      top.ix = 0; top.iy = 0; top.dir = -Math.PI / 2;
      const fan = (n) => {
        if (!n.open) return;
        const kids = kidsOf(n), k = kids.length;
        if (!k) return;
        if (n.kind === 'root') {
          const r = Math.max(stage.clientWidth < 760 ? 360 : 330, (k * 260) / TAU);
          kids.forEach((c, i) => { const a = -Math.PI / 2 + (i * TAU) / k; c.dir = a; c.ix = n.ix + Math.cos(a) * r; c.iy = n.iy + Math.sin(a) * r; });
        } else {
          const spread = Math.min(n.kind === 'group' ? 2.7 : 2.4, Math.max(0.9, k * 0.42));
          const stag = k >= 5, base = n.kind === 'group' ? 250 : 230;
          const r = Math.max(base, ((k - 1) * 236) / (spread * (stag ? 1.9 : 1)));
          kids.forEach((c, i) => {
            const a = k === 1 ? n.dir : n.dir + spread * (i / (k - 1) - 0.5), rr = r + (stag && i % 2 ? 150 : 0);
            c.dir = a; c.ix = n.ix + Math.cos(a) * rr; c.iy = n.iy + Math.sin(a) * rr;
          });
        }
        kids.forEach(fan);
      };
      fan(top);
      // settle: keep everyone near their spot, push apart anything that overlaps (the middle stays put)
      for (const n of out) { n.lx = n.ix; n.ly = n.iy; }
      for (let it = 0; it < 90; it++) {
        for (let i = 0; i < out.length; i++) for (let j = i + 1; j < out.length; j++) {
          const a = out[i], b = out[j]; let dx = b.lx - a.lx, dy = b.ly - a.ly, d = Math.hypot(dx, dy);
          const min = FOOT[a.kind] + FOOT[b.kind] + 16;
          if (d >= min) continue;
          if (d < 0.01) { dx = Math.cos(b.dir || 0); dy = Math.sin(b.dir || 0); d = 1; }
          const push = (min - d) / d * 0.5;
          if (a !== top) { a.lx -= dx * push; a.ly -= dy * push; } else { b.lx += dx * push; b.ly += dy * push; }
          if (b !== top) { b.lx += dx * push; b.ly += dy * push; } else { a.lx -= dx * push; a.ly -= dy * push; }
        }
        for (const n of out) if (n !== top) { n.lx += (n.ix - n.lx) * 0.06; n.ly += (n.iy - n.ly) * 0.06; }
      }
      return out;
    }

    function nodeHTML(n) {
      const lbl = (name, role) => `<span class="sp__name">${esc(name)}</span>${role ? `<span class="sp__role">${esc(role)}</span>` : ''}`;
      switch (n.kind) {
        case 'root': return `<button type="button" class="spn spn--root" data-k="${n.key}" aria-label="${esc(n.w.name)}, ${esc(A.roleLine(n.w))}"><span class="spn__b">${A.face(n.w, '', D.root)}${lbl(n.w.name, n.w.kind === 'person' ? n.w.role : 'Artist')}</span></button>`;
        case 'group': return `<button type="button" class="spn spn--group" data-k="${n.key}" aria-expanded="${!!n.open}"><span class="spn__b"><b>${esc(n.label)}</b><span>${n.count}</span></span></button>`;
        case 'who': return `<button type="button" class="spn spn--who${n.inLib ? ' spn--lib' : ''}" data-k="${n.key}" aria-expanded="${!!n.open}" aria-label="${esc(n.w.name)}, ${esc(n.sub || A.roleLine(n.w))}"><span class="spn__b">${A.face(n.w, '', D.who)}${lbl(n.w.name, (n.sub || '').split(' · ')[0])}</span></button>`;
        case 'album': return `<a class="spn spn--album" data-k="${n.key}" href="#album-${n.album.key}" aria-label="${esc(n.album.title)} by ${esc(n.album.artist)}"><span class="spn__b">${A.art(n.album, 'spn__cov')}${lbl(n.album.title, [n.album.year, n.note].filter(Boolean).join(' · '))}</span></a>`;
        case 'ext': return `<button type="button" class="spn spn--ext" data-k="${n.key}" aria-label="${esc(n.name)}, not in your library"><span class="spn__b"><span class="spn__ring" aria-hidden="true">${esc(A.initials(n.name))}</span>${lbl(n.name, (n.sub || '').split(' · ')[0] || 'Not in your library')}</span></button>`;
        case 'more': return `<button type="button" class="spn spn--more" data-k="${n.key}" aria-label="Show ${esc(n.label)}"><span class="spn__b"><span class="spn__more">+${n.rest.length}</span></span></button>`;
        default: return `<div class="spn spn--note${n.busy ? ' is-busy' : ''}" data-k="${n.key}"><span class="spn__b"><span>${esc(n.label)}</span></span></div>`;
      }
    }

    let tween = null;
    function render(focus) {
      const list = layout();
      const keep = new Set(list.map((n) => n.key));
      for (const [k, el] of els) if (!keep.has(k)) { el.remove(); els.delete(k); }
      for (const n of list) {
        let el = els.get(n.key);
        if (!el) {
          host.insertAdjacentHTML('beforeend', nodeHTML(n)); el = host.lastElementChild; els.set(n.key, el);
          const from = n.parent && n.parent.x != null ? n.parent : null;
          n.x = from ? from.x : n.lx; n.y = from ? from.y : n.ly; n.a = 0;
          el.style.setProperty('--d', (D[n.kind] || 80) + 'px');
        }
        if (n.kind === 'group' || n.kind === 'who') el.setAttribute('aria-expanded', String(!!n.open));
        el.classList.toggle('is-open', !!n.open);
        el.classList.toggle('is-sel', n === selected);
        // when the line arrives from below, the name goes above the bubble so the line meets the face itself
        el.classList.toggle('spn--up', n.kind !== 'root' && n.kind !== 'group' && n.kind !== 'note' && Math.sin(n.dir || 0) < -0.4);
      }
      vis = list;
      const from = list.map((n) => [n.x, n.y, n.a ?? 1]);
      tween?.kill();
      const prog = { t: 0 };
      const step = () => {
        if (!alive) return;
        const e = 1 - Math.pow(1 - prog.t, 3);
        list.forEach((n, i) => { n.x = from[i][0] + (n.lx - from[i][0]) * e; n.y = from[i][1] + (n.ly - from[i][1]) * e; n.a = from[i][2] + (1 - from[i][2]) * Math.min(1, e * 1.5); });
        dirty = true;
      };
      if (A.reduced) { prog.t = 1; step(); } else tween = gsap.to(prog, { t: 1, duration: 0.7, ease: 'none', onUpdate: step });
      if (firstFit) { firstFit = false; fit(list, false); }
      else if (focus) fit([focus.parent, focus, ...(focus.open ? kidsOf(focus) : [])].filter(Boolean), true);
    }

    // the camera: the canvas moves under it (cam.x/y in canvas units, cam.z = pixels per unit)
    function resize() {
      const b = stage.getBoundingClientRect(); W = b.width; H = b.height;
      dpr = Math.min(2, devicePixelRatio || 1);
      canvas.width = W * dpr; canvas.height = H * dpr; dirty = true;
    }
    const clampZ = (z) => Math.max(0.2, Math.min(2.2, z));
    function fit(nodes, animate) {
      let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
      for (const n of nodes) { const r = FOOT[n.kind] || 90; x0 = Math.min(x0, n.lx - r); x1 = Math.max(x1, n.lx + r); y0 = Math.min(y0, n.ly - r); y1 = Math.max(y1, n.ly + r + 40); }
      const cardW = selected && W >= 760 ? 380 : 0, cardH = selected && W < 760 ? (card.offsetHeight || 240) + 24 : 0;
      const z = clampZ(Math.min((W - cardW - 60) / (x1 - x0), (H - 110 - cardH) / (y1 - y0), 0.95));
      const x = (x0 + x1) / 2 + cardW / 2 / z, y = (y0 + y1) / 2 + (20 + cardH / 2) / z;
      if (!animate || A.reduced) { Object.assign(cam, { x, y, z }); dirty = true; return; }
      gsap.to(cam, { x, y, z, duration: 1.1, ease: 'expo.inOut', onUpdate: () => { dirty = true; } });
    }
    const ro = new ResizeObserver(resize); ro.observe(stage); resize();

    function draw() {
      const z = cam.z, cx = W / 2, cy = H / 2;
      const ls = Math.min(W < 760 ? 1.75 : 1.5, Math.max(1, 0.9 / z)).toFixed(2);
      stage.classList.toggle('sp--far', z < 0.5);
      for (const n of vis) {
        const el = els.get(n.key); if (!el) continue;
        n.X = cx + (n.x - cam.x) * z; n.Y = cy + (n.y - cam.y) * z;
        el.style.transform = `translate3d(${n.X.toFixed(1)}px,${n.Y.toFixed(1)}px,0) scale(${z.toFixed(3)})`;
        el.style.opacity = (n.a ?? 1).toFixed(2);
        if (el._ls !== ls) { el.style.setProperty('--ls', ls); el._ls = ls; }
      }
      const col = lineColours(ctx);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0); ctx.clearRect(0, 0, W, H);
      ctx.lineCap = 'round'; ctx.lineJoin = 'round';
      const path = new Set(); for (let s = selected; s; s = s.parent) path.add(s);
      for (const n of vis) {
        const p = n.parent; if (!p) continue;
        const hot = path.has(n), al = Math.min(p.a ?? 1, n.a ?? 1);
        const dx = n.X - p.X, dy = n.Y - p.Y, len = Math.hypot(dx, dy); if (len < 1) continue;
        // a gentle curve leaving the parent in its own direction, ending in an open arrowhead at the bubble's edge
        const pd = p.kind === 'root' ? Math.atan2(dy, dx) : p.dir;
        const c1x = p.X + Math.cos(pd) * len * 0.45, c1y = p.Y + Math.sin(pd) * len * 0.45;
        const rEnd = ((D[n.kind] || 70) / 2 + 8) * z, rStart = ((D[p.kind] || 70) / 2 + 6) * z;
        const ex = n.X - (n.X - c1x) / Math.hypot(n.X - c1x, n.Y - c1y) * rEnd, ey = n.Y - (n.Y - c1y) / Math.hypot(n.X - c1x, n.Y - c1y) * rEnd;
        const sx = p.X + Math.cos(Math.atan2(c1y - p.Y, c1x - p.X)) * rStart, sy = p.Y + Math.sin(Math.atan2(c1y - p.Y, c1x - p.X)) * rStart;
        ctx.strokeStyle = hot ? `rgba(${col.acc},${0.9 * al})` : `rgba(${col.ink},${0.3 * al})`;
        ctx.lineWidth = hot ? 2 : 1.25;
        ctx.beginPath(); ctx.moveTo(sx, sy); ctx.quadraticCurveTo(c1x, c1y, ex, ey); ctx.stroke();
        const ang = Math.atan2(ey - c1y, ex - c1x), h = 8;
        ctx.strokeStyle = hot ? `rgba(${col.acc},${0.95 * al})` : `rgba(${col.ink},${0.5 * al})`;
        ctx.beginPath(); ctx.moveTo(ex - Math.cos(ang - 0.45) * h, ey - Math.sin(ang - 0.45) * h); ctx.lineTo(ex, ey); ctx.lineTo(ex - Math.cos(ang + 0.45) * h, ey - Math.sin(ang + 0.45) * h); ctx.stroke();
      }
    }
    const frame = () => { if (!dirty || !alive) return; dirty = false; draw(); };
    gsap.ticker.add(frame);

    // ---- the card for whoever is selected
    function showCard(n) {
      if (!n || n.kind === 'group' || n.kind === 'more' || n.kind === 'album' || n.kind === 'note') { gsap.to(card, { autoAlpha: 0, duration: 0.2 }); return; }
      const w = n.w;
      if (n.kind === 'ext') {
        card.innerHTML = `<button class="iconbtn sp__x" type="button" aria-label="Close"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg></button>
          <span class="spn__ring spn__ring--card" aria-hidden="true">${esc(A.initials(n.name))}</span><h2>${esc(n.name)}</h2><p>${esc(n.sub || 'Not in your library')}</p>
          ${n.href ? `<div class="acts"><a class="btn btn--sm" href="${esc(n.href)}" target="_blank" rel="noopener">Look them up ↗</a></div>` : ''}`;
      } else {
        const nAlb = w.albums.length;
        card.innerHTML = `<button class="iconbtn sp__x" type="button" aria-label="Close"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg></button>
          ${A.face(w, '', 72)}<h2>${esc(w.name)}</h2><p>${esc(n.sub || A.roleLine(w))}</p>
          <p class="sp__hint">${n.kind === 'root' ? `Tap a group around ${esc(w.name)} to spread it out.` : nAlb ? `${plural(nAlb, 'album')} in your library${n.open ? ', spread out around them.' : '.'}` : 'Nothing else of theirs in your library.'}</p>
          <div class="acts"><a class="btn btn--sm" href="#person-${w.id}">Open their page</a>${n.kind !== 'root' ? `<button class="btn btn--soft btn--sm" type="button" data-root="${w.id}">Start from them</button>` : ''}</div>`;
      }
      card.querySelector('.sp__x').onclick = () => select(null);
      gsap.fromTo(card, { autoAlpha: 0, y: 14 }, { autoAlpha: 1, y: 0, duration: A.reduced ? 0.01 : 0.5, ease: 'expo.out' });
    }
    function select(n) { selected = n; showCard(n); for (const m of vis) els.get(m.key)?.classList.toggle('is-sel', m === n); dirty = true; }
    card.addEventListener('click', (e) => { const r = e.target.closest('[data-root]'); if (r) goRoot(r.dataset.root); });

    function activate(n) {
      if (n.kind === 'more') {
        const p = n.parent, i = p.kids.indexOf(n), next = n.rest.slice(0, SHOW), left = n.rest.slice(SHOW);
        p.kids.splice(i, 1, ...next, ...(left.length ? [N({ kind: 'more', rest: left, label: `${left.length} more` })] : []));
        render(p); return;
      }
      if (n.kind === 'group') {
        n.open = !n.open;
        if (n.open) for (const s of n.parent.kids || []) if (s !== n && s.kind === 'group' && s.open && W < 760) s.open = false;
        select(null); render(n.open ? n : n.parent); return;
      }
      if (n.kind === 'who') {
        if (selected === n && n.open) { n.open = false; select(null); render(n.parent); return; }
        if (canOpen(n)) n.open = true;
        select(n); render(n); return;
      }
      if (n.kind === 'root' || n.kind === 'ext') { select(selected === n ? null : n); if (selected) fit([n], true); }
    }

    // ---- input: drag to move, wheel and pinch to zoom toward the pointer, tap to open
    let drag = null, pinch = null; const pts = new Map();
    const rel = (x, y) => { const b = stage.getBoundingClientRect(); return [x - b.left, y - b.top]; };
    function zoomAt(f, x, y) {
      const z0 = cam.z, z1 = clampZ(z0 * f); if (z1 === z0) return;
      const wx = cam.x + (x - W / 2) / z0, wy = cam.y + (y - H / 2) / z0;
      cam.z = z1; cam.x = wx - (x - W / 2) / z1; cam.y = wy - (y - H / 2) / z1; dirty = true;
    }
    stage.addEventListener('pointerdown', (e) => {
      if (e.target.closest('.sp__ui, .sp__card')) return;
      gsap.killTweensOf(cam);
      pts.set(e.pointerId, rel(e.clientX, e.clientY));
      if (pts.size === 2) { const [a, b] = [...pts.values()]; pinch = { d: Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, mx: (a[0] + b[0]) / 2, my: (a[1] + b[1]) / 2 }; drag = null; return; }
      drag = { x: e.clientX, y: e.clientY, lx: e.clientX, ly: e.clientY, moved: false, id: e.pointerId, t: performance.now(), target: e.target.closest('.spn') };
    });
    stage.addEventListener('pointermove', (e) => {
      if (pts.has(e.pointerId)) pts.set(e.pointerId, rel(e.clientX, e.clientY));
      if (pinch && pts.size === 2) {
        const [a, b] = [...pts.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, mx = (a[0] + b[0]) / 2, my = (a[1] + b[1]) / 2;
        cam.x -= (mx - pinch.mx) / cam.z; cam.y -= (my - pinch.my) / cam.z; zoomAt(d / pinch.d, mx, my);
        pinch.d = d; pinch.mx = mx; pinch.my = my; dirty = true; return;
      }
      if (!drag || drag.id !== e.pointerId) return;
      if (!drag.moved && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6) { drag.moved = true; stage.classList.add('is-dragging'); try { stage.setPointerCapture(e.pointerId); } catch (_) {} }
      if (drag.moved) { cam.x -= (e.clientX - drag.lx) / cam.z; cam.y -= (e.clientY - drag.ly) / cam.z; drag.lx = e.clientX; drag.ly = e.clientY; dirty = true; }
    });
    const up = (e) => {
      pts.delete(e.pointerId); if (pts.size < 2) pinch = null;
      stage.classList.remove('is-dragging');
      if (!drag || drag.id !== e.pointerId) return;
      const d = drag; drag = null;
      if (d.moved) { e.preventDefault(); stage.addEventListener('click', (ev) => { ev.preventDefault(); ev.stopPropagation(); }, { capture: true, once: true }); return; }
      if (performance.now() - d.t > 600) return;
      if (!d.target && !e.target.closest('.sp__card, .sp__ui')) select(null);
    };
    stage.addEventListener('pointerup', up);
    stage.addEventListener('pointercancel', (e) => { pts.delete(e.pointerId); drag = null; pinch = null; stage.classList.remove('is-dragging'); });
    stage.addEventListener('wheel', (e) => {
      if (e.target.closest('.sp__card')) return;
      e.preventDefault(); gsap.killTweensOf(cam);
      if (e.ctrlKey && stage._gesture) return;
      const [x, y] = rel(e.clientX, e.clientY), dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
      zoomAt(Math.exp(-dy * (e.ctrlKey ? 0.01 : 0.0015)), x, y);
    }, { passive: false });
    host.addEventListener('click', (e) => {
      const el = e.target.closest('.spn'); if (!el) return;
      const n = vis.find((x) => x.key === el.dataset.k); if (!n) return;
      if (n.kind === 'album') return;           // a link to the album page
      e.preventDefault(); activate(n);
    });
    host.addEventListener('focusin', (e) => {
      const el = e.target.closest('.spn'); if (!el || !el.matches(':focus-visible')) return;
      const n = vis.find((x) => x.key === el.dataset.k);
      if (n && (n.X < 80 || n.X > W - 80 || n.Y < 80 || n.Y > H - 80)) gsap.to(cam, { x: n.lx, y: n.ly, duration: 0.6, ease: 'expo.out', onUpdate: () => { dirty = true; } });
    });
    stage.querySelector('#tIn').onclick = () => gsap.to(cam, { z: clampZ(cam.z * 1.4), duration: 0.5, ease: 'expo.out', onUpdate: () => { dirty = true; } });
    stage.querySelector('#tOut').onclick = () => gsap.to(cam, { z: clampZ(cam.z / 1.4), duration: 0.5, ease: 'expo.out', onUpdate: () => { dirty = true; } });
    stage.querySelector('#tHome').onclick = () => { select(null); fit(vis, true); };
    const onKey = (e) => {
      if (e.key === 'Escape' && selected && !document.querySelector('#sheet:not([hidden])')) { select(null); return; }
      if (e.target.closest && e.target.closest('input, textarea, select') || e.altKey || e.metaKey || e.ctrlKey) return;
      const k = e.key, st = 80 / cam.z;
      if (k === 'ArrowLeft') cam.x -= st; else if (k === 'ArrowRight') cam.x += st; else if (k === 'ArrowUp') cam.y -= st; else if (k === 'ArrowDown') cam.y += st;
      else if (k === '+' || k === '=') zoomAt(1.3, W / 2, H / 2); else if (k === '-' || k === '_') zoomAt(1 / 1.3, W / 2, H / 2);
      else return;
      e.preventDefault(); gsap.killTweensOf(cam); dirty = true;
    };
    document.addEventListener('keydown', onKey);
    gesturesZoom(stage, pts, () => [W / 2, H / 2], rel, zoomAt);

    // the first group (members and guests, or the artists a producer worked with) starts spread out
    function refreshRoot() {
      const old = new Map((top.kids || []).filter((k) => k.kind === 'group').map((k) => [k.label, k]));
      top.kids = null;
      const fresh = kidsOf(top);
      if (!old.size) fresh.forEach((k) => { if (k.kind === 'group') k.open = false; });   // show less: one group at a time to start
      top.kids = fresh.map((k) => {
        if (k.kind !== 'group') return k;
        const o = old.get(k.label);
        if (o && (o.open || k.label !== GROUPS[0][1])) return o;
        k.open = false;                 // groups that arrive later (MusicBrainz members, bands, influences) wait for a tap
        return k;
      });
      if (!top.kids.some((k) => k.open) && stage.clientWidth >= 760) { const g = top.kids.find((k) => k.kind === 'group'); if (g) g.open = true; }
    }
    refreshRoot();
    render();

    // lineage, for artists and people with a MusicBrainz id
    const lin_apply = (d) => { lin.data = d; lin.state = 'done'; refreshRoot(); render(); };
    if (A.live && isId(root.id)) {
      if (lineageCache[root.id]) lin_apply(lineageCache[root.id]);
      else {
        lin.state = 'loading'; refreshRoot(); render();
        let tries = 0;
        const poll = () => window.AtlasReal.getJSON('api/lineage/' + root.id).then((d) => {
          if (!alive) return;
          if (d.pending && ++tries < 40) { setTimeout(poll, 1500); return; }
          if (d.pending) d = { error: 'Still looking them up. Come back in a minute.' };
          if (!d.error) lineageCache[root.id] = d;
          lin_apply(d);
        }).catch((e) => { if (alive) lin_apply({ error: e.status === 429 ? 'Busy looking up other artists. Try again in a moment.' : 'Couldn’t look up who they came from right now.' }); });
        poll();
      }
    }
    return () => { alive = false; tween?.kill(); gsap.killTweensOf(cam); gsap.ticker.remove(frame); ro.disconnect(); document.removeEventListener('keydown', onKey); };
  }


  /* Lines are drawn in the page's own ink and accent, so the maps read on a dark or a light page. Read again only
     when the page's colours change. */
  let lineCol = { t: null };
  function lineColours(ctx) {
    const t = document.documentElement.dataset.time;
    if (lineCol.t === t) return lineCol;
    const cs = getComputedStyle(ctx.canvas), rgb = (v) => {
      ctx.fillStyle = '#000'; ctx.fillStyle = (v || '').trim() || '#000';
      const h = ctx.fillStyle; if (h[0] !== '#') return h.match(/[\d.]+/g).slice(0, 3).join(',');
      const n = parseInt(h.slice(1), 16); return [n >> 16 & 255, n >> 8 & 255, n & 255].join(',');
    };
    lineCol = { t, ink: rgb(cs.getPropertyValue('--ink')), acc: rgb(cs.getPropertyValue('--accent')) };
    return lineCol;
  }
  /* Safari on a Mac sends a trackpad pinch as gesture events rather than ctrl+wheel, and left alone it zooms the
     whole page. Here it zooms the map. A pinch on a touch screen is already handled by the pointer events. */
  function gesturesZoom(el, pts, mid, rel, zoomAt) {
    let g = 1;
    el.addEventListener('gesturestart', (e) => { e.preventDefault(); g = 1; el._gesture = true; });
    el.addEventListener('gesturechange', (e) => {
      e.preventDefault();
      if (pts.size >= 2 || !(e.scale > 0)) return;
      const [x, y] = Number.isFinite(e.clientX) ? rel(e.clientX, e.clientY) : mid();
      zoomAt(e.scale / g, x, y); g = e.scale;
    });
    el.addEventListener('gestureend', (e) => { e.preventDefault(); setTimeout(() => { el._gesture = false; }, 120); });
  }

  function renderList(main) {
    const sorted = db.links.filter((l) => db.who[l.a] && db.who[l.b]).map((l) => ({ a: { w: db.who[l.a] }, b: { w: db.who[l.b] }, w: l.w })).sort((a, b) => b.w - a.w);
    main.innerHTML = `<div class="page wrap"><header class="phead"><div>${A.hour()}<h1>Connections</h1><p class="phead__sub">Who worked with whom, by songs made together. ${sorted.length} ties.</p></div>
      <a class="btn btn--soft" href="#connections">Back to the tree</a></header>
      <div class="bar"><div class="field"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg><input id="clQ" type="search" placeholder="Find someone" aria-label="Find someone"></div></div>
      <div id="clist"></div></div>`;
    const box = main.querySelector('#clist');
    const paint = (f = '') => {
      const all = sorted.filter((e) => !f || A.fold(e.a.w.name + ' ' + e.b.w.name).includes(f)), rows = all.slice(0, 300);
      box.innerHTML = (rows.length ? rows.map((e) => `<div class="linkrow"><a href="#person-${e.a.w.id}">${A.face(e.a.w)}<b>${esc(e.a.w.name)}</b></a><span>${e.w} songs</span><a href="#person-${e.b.w.id}"><b>${esc(e.b.w.name)}</b>${A.face(e.b.w)}</a></div>`).join('') : '<div class="empty"><b>Nobody by that name</b></div>') + (all.length > rows.length ? `<p class="small muted" style="margin-top:16px">Showing the closest 300 of ${A.fmtN(all.length)} ties. Search to narrow it down.</p>` : '');
    };
    paint();
    main.querySelector('#clQ').addEventListener('input', (e) => paint(A.fold(e.target.value.trim())));
  }
})();
