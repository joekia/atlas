'use strict';
/* Atlas core: helpers, the library index, covers and faces, smooth scroll on one clock,
   the router with day/night transitions, the menu, search, sheets and toasts. */
(function () {
  const A = (window.Atlas = {});
  const $ = (A.$ = (s, el = document) => el.querySelector(s));
  const $$ = (A.$$ = (s, el = document) => [...el.querySelectorAll(s)]);
  const esc = (A.esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c])));
  A.fmtN = (n) => Number(n || 0).toLocaleString('en-US');
  A.plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  A.human = (n) => { n = Math.max(0, +n || 0); for (const u of ['B', 'KB', 'MB', 'GB', 'TB']) { if (n < 1024 || u === 'TB') return (u === 'B' || u === 'KB' ? Math.round(n) : n.toFixed(1)) + ' ' + u; n /= 1024; } return ''; };
  A.dur = (s) => { s = Math.round(s || 0); const m = Math.floor(s / 60); return `${m}:${String(s % 60).padStart(2, '0')}`; };
  A.hours = (s) => Math.round((s || 0) / 360) / 10;
  A.yr = (y) => (y ? ` · ${y}` : '');
  const MONTHS = (A.MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']);
  A.when = (ts) => {
    const d = new Date(ts * 1000), now = new Date();
    const t = d.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
    if (d.toDateString() === now.toDateString()) return 'today at ' + t;
    const y = new Date(now); y.setDate(now.getDate() - 1);
    if (d.toDateString() === y.toDateString()) return 'yesterday at ' + t;
    return `${MONTHS[d.getMonth()]} ${d.getDate()}`;
  };
  A.reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
  A.touch = matchMedia('(hover: none), (pointer: coarse)').matches;
  A.hash = (s) => { let h = 2166136261; for (const c of String(s)) { h ^= c.codePointAt(0); h = Math.imul(h, 16777619); } return h >>> 0; };
  A.initials = (name) => {
    const w = String(name || '?').replace(/[^\p{L}\p{N}\s]/gu, ' ').trim().split(/\s+/).filter(Boolean);
    if (!w.length) return '?';
    return (w.length === 1 ? [...w[0]].slice(0, 2).join('') : [...w[0]][0] + [...w[w.length - 1]][0]).toUpperCase();
  };
  A.fold = (s) => String(s || '').normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().replace(/&/g, 'and');

  /* ---------------------------------------------------------------- the library index */
  const S = window.SAMPLE;
  const db = (A.db = { S, families: S.FAMILIES });
  db.fam = (i) => S.FAMILIES[i] || S.FAMILIES[8];
  db.albums = S.albums;
  db.tracks = S.tracks;
  db.album = Object.fromEntries(S.albums.map((a) => [a.key, a]));
  db.track = Object.fromEntries(S.tracks.map((t) => [t.key, t]));
  db.artist = Object.fromEntries(S.artists.map((a) => [a.id, a]));
  db.person = Object.fromEntries(S.people.map((p) => [p.id, p]));
  // "Who": artists and credited people as one list (an artist who also produces is one entry).
  const who = {};
  for (const a of S.artists) who[a.id] = { id: a.id, name: a.name, en: a.en || '', kind: 'artist', role: 'Artist', family: 'artist', fam: a.fam, tracks: a.tracks, albums: [...a.albums], plays: a.plays, photo: a.picture || null };
  for (const p of S.people) {
    if (p.artistId && who[p.artistId]) {
      const w = who[p.artistId]; w.kind = 'both'; w.credits = p.albums; w.creditRoles = p.roles; w.photo = w.photo || p.photo || null;
      for (const k of p.albums) if (!w.albums.includes(k)) w.albums.push(k);
    } else {
      who[p.id] = { id: p.id, name: p.name, kind: 'person', role: p.topRole, family: p.family, fam: null, tracks: p.tracks, albums: [...p.albums], roles: p.roles, photo: p.photo || null };
    }
  }
  db.who = who;
  db.whoList = Object.values(who).sort((a, b) => b.tracks - a.tracks || a.name.localeCompare(b.name));
  // Links: everyone on the same album is connected; weight is shared songs.
  const links = {};
  for (const al of S.albums) {
    const ids = [al.artistId, ...al.credits.map(([n, , id]) => { const p = id ? db.person[id] : S.people.find((x) => x.name === n); return p ? (p.artistId || p.id) : null; })].filter(Boolean);
    const uniq = [...new Set(ids)];
    for (let i = 0; i < uniq.length; i++) for (let j = i + 1; j < uniq.length; j++) {
      const k = uniq[i] < uniq[j] ? uniq[i] + '|' + uniq[j] : uniq[j] + '|' + uniq[i];
      const l = links[k] || (links[k] = { a: uniq[i], b: uniq[j], w: 0, albums: [] });
      l.w += al.tracks.length; l.albums.push(al.key);
    }
  }
  db.links = Object.values(links);
  db.neighbours = (id) => db.links.filter((l) => l.a === id || l.b === id).map((l) => ({ id: l.a === id ? l.b : l.a, w: l.w, albums: l.albums })).sort((x, y) => y.w - x.w);
  db.totals = () => ({
    songs: S.tracks.length, albums: S.albums.length, artists: S.artists.length, people: Object.keys(who).length,
    genres: new Set(S.albums.map((a) => a.fam)).size, hours: A.hours(S.tracks.reduce((s, t) => s + t.len, 0)),
  });
  db.search = (q, limit = 12) => {
    const t = A.fold(q).trim();
    if (!t) return [];
    const score = (s) => { const f = A.fold(s); return f.startsWith(t) ? 3 : f.includes(' ' + t) ? 2 : f.includes(t) ? 1 : 0; };
    const out = [];
    // an English name (0.6.23; artists 0.6.25) finds the album, song or artist too, and shows in brackets like Narjo and Feishin show it
    const named = (x) => (x.en ? `${x.title} (${x.en})` : x.title);
    for (const w of db.whoList) { const s = Math.max(score(w.name), w.en ? score(w.en) : 0); if (s) out.push({ s: s + 0.4, w: w.tracks, kind: w.kind === 'person' ? w.role : 'Artist', title: w.en ? `${w.name} (${w.en})` : w.name, href: '#person-' + w.id, who: w }); }
    for (const a of S.albums) { const s = Math.max(score(a.title), a.en ? score(a.en) : 0, score(a.artist) * 0.6); if (s) out.push({ s, w: a.plays, kind: 'Album', title: named(a), sub: a.artist, href: '#album-' + a.key, album: a }); }
    for (const tr of S.tracks) { const s = Math.max(score(tr.title), tr.en ? score(tr.en) : 0); if (s >= 2) out.push({ s: s - 0.6, w: tr.plays, kind: 'Song', title: named(tr), sub: tr.artist, href: '#album-' + tr.album, album: db.album[tr.album] }); }
    return out.sort((a, b) => b.s - a.s || b.w - a.w).slice(0, limit);
  };

  /* ---------------------------------------------------------------- covers and faces */
  // Sample covers are drawn in code (shapes only, never a real sleeve). On the NAS the real covers come from Atlas
  // (covers/ for albums in the library, api/caa/<release group> for wishlist and MusicBrainz results); a drawn one
  // stands in when there is none.
  const coverCache = {};
  const hsl = (h, s, l) => `hsl(${Math.round(h)} ${Math.round(s)}% ${Math.round(l)}%)`;
  function hexHue(hex) {
    const n = parseInt(hex.slice(1), 16), r = (n >> 16) / 255, g = ((n >> 8) & 255) / 255, b = (n & 255) / 255;
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
    if (!d) return 210;
    let h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return (h * 60 + 360) % 360;
  }
  A.cover = function (item) {
    if (window.ATLAS_LIVE && item) {
      if (item.cover) return 'covers/' + encodeURIComponent(item.cover);
      if (item.mbid && item.kind !== 'song' && /^[0-9a-f-]{36}$/.test(item.mbid)) return 'api/caa/' + item.mbid;
    }
    return A.drawCover(item);
  };
  // A real cover that fails to load (no cover in the archive, offline) turns into a drawn one.
  document.addEventListener('error', (e) => {
    const img = e.target;
    if (img.tagName !== 'IMG' || img.dataset.drawn || !/(^|\/)(covers|api\/caa)\//.test(img.getAttribute('src') || '')) return;
    const face = img.closest('.face--photo');
    if (face) { face.classList.remove('face--photo'); face.textContent = face.dataset.i || ''; return; }
    img.dataset.drawn = '1';
    img.src = A.drawCover({ key: img.getAttribute('src'), fam: img.dataset.fam != null ? +img.dataset.fam : undefined });
  }, true);
  A.drawCover = function (item) {
    const key = item.key || (item.artist + '|' + item.title);
    if (coverCache[key]) return coverCache[key];
    const h = A.hash(key), rnd = ((s) => () => { s = Math.imul(s ^ (s >>> 15), 2246822507) ^ Math.imul(s ^ (s >>> 13), 3266489909); return ((s ^= s >>> 16) >>> 0) / 4294967296; })(h || 1);
    const famHex = db.fam(item.fam ?? (h % 8))[1];
    const base = (hexHue(famHex) + (rnd() - 0.5) * 70 + 360) % 360;
    const style = h % 6;
    const dark = hsl(base, 30 + rnd() * 30, 9 + rnd() * 10), mid = hsl(base + 20, 45 + rnd() * 30, 32 + rnd() * 18);
    const lit = hsl(base - 30 + rnd() * 60, 60 + rnd() * 30, 62 + rnd() * 18), pale = hsl(base + 180, 25, 86);
    let body = '';
    if (style === 0) body = `<rect width="200" height="200" fill="${dark}"/><circle cx="${60 + rnd() * 80}" cy="${70 + rnd() * 50}" r="${34 + rnd() * 30}" fill="${lit}"/><rect y="${130 + rnd() * 30}" width="200" height="80" fill="${mid}" opacity=".85"/>`;
    else if (style === 1) { for (let i = 0; i < 7; i++) body += `<rect y="${i * 30}" width="200" height="${16 + rnd() * 14}" fill="${i % 2 ? mid : lit}" opacity="${0.35 + rnd() * 0.65}"/>`; body = `<rect width="200" height="200" fill="${dark}"/>` + body; }
    else if (style === 2) { body = `<rect width="200" height="200" fill="${pale}"/>`; const hot = Math.floor(rnd() * 36); for (let i = 0; i < 36; i++) body += `<circle cx="${25 + (i % 6) * 30}" cy="${25 + Math.floor(i / 6) * 30}" r="${i === hot ? 11 : 4}" fill="${i === hot ? lit : dark}"/>`; }
    else if (style === 3) { body = `<rect width="200" height="200" fill="${mid}"/>`; for (let i = 6; i > 0; i--) body += `<circle cx="100" cy="${200 + rnd() * 10}" r="${i * 30}" fill="none" stroke="${i % 2 ? lit : dark}" stroke-width="${8 + rnd() * 8}" opacity=".9"/>`; }
    else if (style === 4) body = `<rect width="200" height="200" fill="${dark}"/><path d="M0 ${120 + rnd() * 40} C 60 ${60 + rnd() * 60}, 140 ${160 + rnd() * 30}, 200 ${90 + rnd() * 40} L200 200 L0 200 Z" fill="${mid}"/><path d="M0 ${160 + rnd() * 20} C 80 ${120 + rnd() * 40}, 120 ${190}, 200 ${150 + rnd() * 30} L200 200 L0 200 Z" fill="${lit}" opacity=".9"/>`;
    else body = `<rect width="100" height="200" fill="${lit}"/><rect x="100" width="100" height="200" fill="${dark}"/><circle cx="100" cy="${80 + rnd() * 40}" r="${40 + rnd() * 18}" fill="${mid}"/>`;
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200">${body}<rect width="200" height="200" fill="url(#g)" opacity=".18"/><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#000"/></linearGradient></defs></svg>`;
    return (coverCache[key] = 'data:image/svg+xml,' + encodeURIComponent(svg));
  };
  A.coverImg = (item, cls = '') => `<img class="cov ${cls}" src="${A.cover(item)}"${item.fam != null ? ` data-fam="${item.fam}"` : ''}${A.liveAttr(item)} alt="" loading="lazy" decoding="async">`;

  /* Animated covers (0.6.43). An album that has one (album.live, from the NAS) gets data-live on its cover wherever
     it is drawn, and a cover that is on screen swaps to the animated one once that has all arrived; off screen it
     goes back to the still one. The big cover on the album page and the Lyrics page gets the album's own file
     (GET live/<key>.webp, 15 MB on average); every other cover gets the small copy Atlas makes of it (?s=1, 400 px,
     about 1 MB), and stays still while that copy isn't made yet. Not with reduced motion, nor when the browser asks
     to save data. */
  const LIVE_OK = !A.reduced && !(navigator.connection && navigator.connection.saveData) && 'IntersectionObserver' in window;
  let liveSeen = null;
  A.liveAttr = (album) => {
    if (!album || !album.live || !LIVE_OK) return '';
    if (!liveSeen) liveWatch();
    return ` data-live="${esc(album.key)}"`;
  };
  function liveWatch() {
    const still = new WeakMap(), loading = new WeakMap();
    const drop = (img) => { const im = loading.get(img); if (im) { im.onload = im.onerror = null; im.removeAttribute('src'); loading.delete(img); } };
    liveSeen = new IntersectionObserver((ents) => ents.forEach(({ target: img, isIntersecting }) => {
      drop(img);
      if (!isIntersecting) { if (still.has(img)) { img.src = still.get(img); still.delete(img); } return; }
      if (still.has(img)) return;
      const big = img.clientWidth >= 200 && img.closest('.ahero__art, .live__cover');
      const url = 'live/' + encodeURIComponent(img.dataset.live) + '.webp' + (big ? '' : '?s=1'), im = new Image();
      loading.set(img, im);
      im.onload = () => { if (loading.get(img) !== im) return; loading.delete(img); if (img.isConnected) { still.set(img, img.getAttribute('src')); img.src = url; } };
      im.onerror = () => { if (loading.get(img) === im) loading.delete(img); };
      im.src = url;
    }), { rootMargin: '120px' });
    const add = (n) => { if (n.nodeType === 1) (n.matches('img[data-live]') ? [n] : n.querySelectorAll('img[data-live]')).forEach((img) => liveSeen.observe(img)); };
    new MutationObserver((ms) => ms.forEach((m) => m.addedNodes.forEach(add))).observe(document.documentElement, { childList: true, subtree: true });
  }
  const ROLE_TINT = { artist: '#8EC3F2', production: '#4C9BE0', engineering: '#2BC4A5', writing: '#B98CF5', performance: '#E7A9C6' };
  A.tint = (w) => (w.fam != null && w.kind !== 'person' ? db.fam(w.fam)[1] : ROLE_TINT[w.family] || '#8EC3F2');
  A.face = (w, cls = '', fs) => (window.ATLAS_LIVE && w.photo
    ? `<span class="face face--photo ${cls}" style="--c:${A.tint(w)}${fs ? `;--fs:${fs}px` : ''}" data-i="${esc(A.initials(w.name))}" aria-hidden="true"><img src="covers/${encodeURIComponent(w.photo)}" alt="" loading="lazy" decoding="async"></span>`
    : `<span class="face ${cls}" style="--c:${A.tint(w)}${fs ? `;--fs:${fs}px` : ''}" aria-hidden="true">${esc(A.initials(w.name))}</span>`);

  /* ---------------------------------------------------------------- smooth scroll on one clock */
  let lenis = null;
  if (!A.reduced) {
    lenis = new Lenis({ lerp: 0.1, smoothWheel: true, syncTouch: false, anchors: false });
    gsap.ticker.add((t) => lenis.raf(t * 1000));
    gsap.ticker.lagSmoothing(0);
  }
  A.scrollTo = (target, opts = {}) => {
    if (lenis) lenis.scrollTo(target, Object.assign({ duration: 1.3, easing: (t) => 1 - Math.pow(1 - t, 4) }, opts));
    else if (typeof target === 'number') scrollTo(0, target);
    else (typeof target === 'string' ? $(target) : target)?.scrollIntoView();
  };
  A.stopScroll = () => lenis?.stop();
  A.startScroll = () => lenis?.start();
  A.resetScroll = () => { if (lenis) lenis.scrollTo(0, { immediate: true, force: true }); else scrollTo(0, 0); };
  // Back and Forward land where you were: each history entry keeps its own scroll position (history.state.y).
  // New pages start at the top; their entry has no state yet.
  let saveT = 0, saving = true;
  const saveScroll = () => { clearTimeout(saveT); if (!saving) return; try { history.replaceState(Object.assign({}, history.state, { y: Math.round(scrollY) }), ''); } catch (e) { /* Safari limits how often */ } };
  addEventListener('scroll', () => { clearTimeout(saveT); if (saving) saveT = setTimeout(saveScroll, 160); }, { passive: true });
  addEventListener('click', (e) => { if (e.target.closest?.('a[href^="#"]')) saveScroll(); }, true);
  A.landScroll = () => {
    A.resetScroll();
    const y = +(history.state && history.state.y) || 0;
    if (y <= 0) return;
    // lenis still has the last page's height until its observer runs: measure first, or it stops short
    const to = () => { lenis?.resize?.(); const max = document.documentElement.scrollHeight - innerHeight; if (lenis) lenis.scrollTo(Math.min(y, max), { immediate: true, force: true }); else scrollTo(0, Math.min(y, max)); };
    to(); requestAnimationFrame(to);
  };
  /* Cards and rows rise into place the first time they scroll into view. The page's observers end with the page. */
  const reveals = [];
  A.reveal = (els, { y = 40, duration = 1, stagger = 0.05 } = {}) => {
    if (A.reduced) return;
    const io = new IntersectionObserver((ents) => {
      const on = ents.filter((e) => e.isIntersecting).map((e) => e.target);
      on.forEach((el) => io.unobserve(el));
      if (on.length) gsap.from(on, { y, autoAlpha: 0, duration, ease: 'expo.out', stagger, clearProps: 'transform,opacity,visibility' });
    }, { rootMargin: '0px 0px -5% 0px' });
    els.forEach((el) => io.observe(el));
    reveals.push(io);
  };

  /* Phones: the corner buttons step out of the way while you scroll down, and come back as soon as you scroll up. */
  let lastY = 0;
  addEventListener('scroll', () => {
    const y = scrollY, html = document.documentElement;
    if (innerWidth >= 600 || html.classList.contains('menu-open')) { html.classList.remove('corner-away'); lastY = y; return; }
    if (Math.abs(y - lastY) < 10) return;
    html.classList.toggle('corner-away', y > lastY && y > 140);
    lastY = y;
  }, { passive: true });

  /* ---------------------------------------------------------------- toast */
  let toastTimer = 0;
  A.toast = function (msg, action) {
    let t = $('#toast');
    t.innerHTML = `<span>${esc(msg)}</span>${action ? `<button type="button" class="toast__act">${esc(action.label)}</button>` : ''}`;
    if (action) t.querySelector('button').onclick = () => { action.run(); t.classList.remove('on'); };
    t.classList.add('on');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.remove('on'), action ? 5200 : 2800);
  };

  /* ---------------------------------------------------------------- sheet (a page that slides over the page) */
  A.sheet = function (html, { wide = false, theme = null, label = 'Details', onClose = null } = {}) {
    const root = $('#sheet');
    root.innerHTML = `<div class="sheet__scrim" data-close></div><section class="sheet__panel ${wide ? 'wide' : ''}" role="dialog" aria-modal="true" aria-label="${esc(label)}" ${theme ? `data-time="${theme}"` : ''} data-lenis-prevent>
      <button class="iconbtn sheet__x" type="button" data-close aria-label="Close"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg></button>
      <div class="sheet__body">${html}</div></section>`;
    root.hidden = false;
    A.stopScroll();
    const panel = $('.sheet__panel', root), last = document.activeElement;
    gsap.fromTo(panel, { yPercent: 8, autoAlpha: 0 }, { yPercent: 0, autoAlpha: 1, duration: A.reduced ? 0.01 : 0.6, ease: 'expo.out' });
    gsap.fromTo($('.sheet__scrim', root), { autoAlpha: 0 }, { autoAlpha: 1, duration: 0.3 });
    const close = (instant) => {
      document.removeEventListener('keydown', key);
      A._closeSheet = null;
      onClose?.(instant === true); onClose = null;
      if (instant === true) { root.hidden = true; root.innerHTML = ''; A.startScroll(); return; }
      gsap.to(panel, { yPercent: 6, autoAlpha: 0, duration: A.reduced ? 0.01 : 0.35, ease: 'power3.in' });
      gsap.to($('.sheet__scrim', root), { autoAlpha: 0, duration: 0.3, onComplete: () => { root.hidden = true; root.innerHTML = ''; A.startScroll(); last?.focus?.(); } });
    };
    A._closeSheet = close;
    const key = (e) => { if (e.key === 'Escape') close(); };
    document.addEventListener('keydown', key);
    root.onclick = (e) => { if (e.target.closest('[data-close]')) close(); };
    setTimeout(() => $('.sheet__x', root).focus(), 50);
    return { root: panel, close };
  };

  /* ---------------------------------------------------------------- popover (anchored menu) */
  A.pop = function (x, y, html, onClose) {
    const p = $('#pop');
    p.innerHTML = `<div class="pop__panel" role="dialog" aria-modal="false">${html}</div>`;
    p.hidden = false;
    const panel = $('.pop__panel', p);
    const r = panel.getBoundingClientRect();
    const left = Math.max(12, Math.min(innerWidth - r.width - 12, x - r.width / 2));
    const top = Math.max(12, Math.min(innerHeight - r.height - 12, y + 18));
    Object.assign(panel.style, { left: left + 'px', top: top + 'px' });
    gsap.fromTo(panel, { y: 8, autoAlpha: 0, scale: 0.96 }, { y: 0, autoAlpha: 1, scale: 1, duration: A.reduced ? 0.01 : 0.35, ease: 'power3.out' });
    const close = (why) => {
      document.removeEventListener('pointerdown', out, true); document.removeEventListener('keydown', key);
      gsap.to(panel, { autoAlpha: 0, y: 6, duration: 0.18, onComplete: () => { p.hidden = true; p.innerHTML = ''; } });
      onClose?.(why);
    };
    const out = (e) => { if (!panel.contains(e.target)) close('outside'); };
    const key = (e) => { if (e.key === 'Escape') close('escape'); };
    setTimeout(() => { document.addEventListener('pointerdown', out, true); document.addEventListener('keydown', key); }, 0);
    setTimeout(() => panel.querySelector('button, a')?.focus(), 60);
    return { panel, close };
  };

  /* ---------------------------------------------------------------- router + day/night transitions */
  A.pages = {};
  /* Two page colours: 'void' (black: listening and exploring) and 'paper' (white: looking after the library).
     atlas.css [data-time]. Only music carries colour. */
  const tone = (theme) => (theme === 'paper' ? { ground: '#F2F2F0', ink: '#0B0B0B' } : { ground: '#0A0A0A', ink: '#EDEDED' });
  A.setTheme = (theme) => {
    document.documentElement.dataset.time = theme;
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', tone(theme).ground);
  };
  // Plain hash names (#library, #album-a4, #doctor-album-a4), so a view can be bookmarked or sent.
  const routes = [
    [/^(?:home|lab)?$/, 'lab'], [/^explore(?:-([\w-]+))?$/, 'explore'], [/^library(?:-(playlists))?$/, 'library'], [/^album-([\w-]+)$/, 'album'],
    [/^people$/, 'people'], [/^person-([\w-]+)$/, 'person'], [/^connections(?:-([\w-]+))?$/, 'connections'],
    [/^wishlist$/, 'wishlist'], [/^doctor(?:-([a-z]+))?(?:-([\w-]+))?$/, 'doctor'], [/^stats$/, 'stats'], [/^inbox(?:-([\w-]+))?$/, 'inbox'],
    [/^playlists$/, 'playlists'], [/^playlist-([\w-]+)$/, 'playlist'], [/^lyrics$/, 'lyrics'], [/^videos$/, 'videos'], [/^history$/, 'history'],
    [/^soulseek(?:-(search))?$/, 'soulseek'],
  ];
  let current = null, ctx = null, cleanup = null, busy = false, firstLoad = true;
  const main = () => $('#main');
  function match(hash) {
    const path = decodeURIComponent(hash.replace(/^#/, ''));
    // Home is js/lab.js (page 'lab'); an address nobody knows opens it too.
    for (const [re, name] of routes) { const m = path.match(re); if (m) return { name, params: m.slice(1), path, key: path || 'home' }; }
    return { name: 'lab', params: [], path: '', key: 'home' };
  }
  const titleOf = (r) => { const t = A.pages[r.name]?.title; return (typeof t === 'function' ? t(r) : t) || 'Atlas'; };
  // Home, Stats and History read the whole listening history, which comes in after the library (real.js: window.ATLAS_LISTENS).
  const waitsForListens = (r) => A.pages[r.name]?.needs === 'listens' && window.ATLAS_LISTENS && !window.SAMPLE?.listens?.ready;
  function themeOf(r) { return (A.pages[r.name] && (typeof A.pages[r.name].theme === 'function' ? A.pages[r.name].theme(r) : A.pages[r.name].theme)) || 'void'; }
  function mount(r) {
    ctx = gsap.context(() => {});
    const page = A.pages[r.name];
    ctx.add(() => {
      try { cleanup = page.render(main(), r) || null; }
      catch (e) {
        console.error(e); cleanup = null;
        main().innerHTML = `<div class="page wrap"><div class="empty"><b>This page hit a problem</b><span>${esc(String(e && e.message || e))}</span><a class="btn" href="#home">Back to home</a></div></div>`;
      }
    });
    document.title = (page.title ? (typeof page.title === 'function' ? page.title(r) : page.title) + ' · ' : '') + 'Atlas';
    document.documentElement.dataset.page = r.name;
    { const mh = $('#mhead span'), t = titleOf(r); if (mh) mh.innerHTML = t && t !== 'Atlas' ? `<i>/</i> ${esc(t)}` : ''; }
    $$('[data-nav]').forEach((a) => a.toggleAttribute('aria-current', (a.dataset.nav === 'home' ? r.name === 'lab' : a.dataset.nav === r.name) || (r.name === 'album' && a.dataset.nav === 'library') || (r.name === 'person' && a.dataset.nav === 'people') || ((r.name === 'playlist' || r.name === 'playlists') && a.dataset.nav === 'library')));
    A.menuVisible(true);
  }
  function unmount() {
    try { cleanup?.(); } catch (e) { console.error(e); }
    cleanup = null; ctx?.revert(); ctx = null;
    reveals.splice(0).forEach((io) => io.disconnect());
    // A page's listeners on #main go with it (dupsearch1): #main stays between pages, so a listener a page added to it
    // kept running after you left, and each visit added another. Joey, Dec 19: "Searches keep duplicating when only
    // pasted once": eleven trips between Downloads and Search meant eleven searches for one paste.
    const m = main(); if (m) m.replaceWith(m.cloneNode(false));
  }
  async function go() {
    // the browser's own scroll restore is set per history entry, and each new #page entry starts on 'auto'
    if ('scrollRestoration' in history) history.scrollRestoration = 'manual';
    const r = match(location.hash);
    if (busy) { pending = true; return; }
    if (waitsForListens(r)) {
      const msg = $('.boot__msg');
      if (msg) msg.textContent = 'Loading your listening history…';
      else A.toast('Loading your listening history…');
      await window.ATLAS_LISTENS;
      if (match(location.hash).key !== r.key || busy) return;   // you went somewhere else meanwhile; that go() handles it
    }
    const theme = themeOf(r);
    const same = current && current.key === r.key;
    if (same) return;
    busy = true;
    A.closeMenu(true);
    const pop = $('#pop'); if (!pop.hidden) { pop.hidden = true; pop.innerHTML = ''; }
    if (!$('#sheet').hidden) A._closeSheet?.(true);
    const html = document.documentElement;
    if (firstLoad) {
      // index.html already drew this page's colours and heading (.boot--page), or the home splash (.boot)
      const fromBoot = !!main().querySelector('.boot') && (r.name === 'lab' || !!main().querySelector('.boot--page'));
      A.setTheme(theme); mount(r); current = r; firstLoad = false; busy = false;
      if (!A.reduced && !fromBoot) gsap.from(main(), { autoAlpha: 0, duration: 0.8, ease: 'power2.out' });
      A.landScroll();
      if (pending) { pending = false; go(); }
      return;
    }
    const prevTheme = html.dataset.time;
    saving = false; clearTimeout(saveT);
    A.stopScroll();
    if (A.reduced) {
      await gsap.to(main(), { autoAlpha: 0, duration: 0.15 });
      unmount(); A.setTheme(theme); mount(r); A.landScroll();
      await gsap.to(main(), { autoAlpha: 1, duration: 0.2 });
    } else if (prevTheme !== theme && tone(prevTheme).ground !== tone(theme).ground) {
      // Going to a white page the light rises from the horizon; going back, the black falls from the top. The
      // page's name rides in on it and dissolves into the page.
      const curtain = $('#curtain'), disc = $('.curtain__disc', curtain), label = $('.curtain__label', curtain);
      const rise = theme === 'paper';
      const d = Math.hypot(innerWidth / 2, innerHeight) * 2.08;
      gsap.killTweensOf([curtain, label]); gsap.set(curtain, { clearProps: 'opacity,visibility' });
      Object.assign(disc.style, { width: d + 'px', height: d + 'px', left: (innerWidth - d) / 2 + 'px', top: (rise ? innerHeight - d / 2 : -d / 2) + 'px', background: tone(theme).ground });
      if (label) { label.textContent = titleOf(r); label.style.color = tone(theme).ink; gsap.fromTo(label, { autoAlpha: 0, y: rise ? 40 : -40 }, { autoAlpha: 1, y: 0, duration: 0.6, delay: 0.42, ease: 'expo.out' }); }
      curtain.hidden = false;
      await gsap.fromTo(disc, { scale: 0 }, { scale: 1, duration: 0.95, ease: 'expo.inOut' });
      unmount(); A.setTheme(theme); mount(r); A.landScroll();
      gsap.set(main(), { autoAlpha: 1 });
      gsap.to(curtain, { autoAlpha: 0, duration: 0.5, ease: 'power1.out', onComplete: () => { curtain.hidden = true; gsap.set(curtain, { clearProps: 'opacity,visibility' }); gsap.set(disc, { scale: 0 }); if (label) label.textContent = ''; } });
      gsap.from(main().children, { y: 36, autoAlpha: 0, duration: 1.1, ease: 'expo.out', stagger: 0.06, clearProps: 'transform,opacity,visibility' });
    } else {
      await gsap.to(main(), { autoAlpha: 0, y: -12, duration: 0.22, ease: 'power2.in' });
      unmount(); A.setTheme(theme); mount(r); A.landScroll();
      gsap.fromTo(main(), { autoAlpha: 0, y: 22 }, { autoAlpha: 1, y: 0, duration: 0.8, ease: 'expo.out', clearProps: 'transform' });
    }
    current = r; busy = false; saving = true; A.startScroll();
    $('#main').focus({ preventScroll: true });
    if (pending) { pending = false; go(); }
  }
  let pending = false;
  A.go = (href) => { if (location.hash === href) return; location.hash = href; };
  addEventListener('hashchange', go);

  /* ---------------------------------------------------------------- menu */
  const PAGES = [
    // the black pages first, then the white ones
    ['home', 'Home', '#home', 'Map, wishlist, issues, people'],
    ['explore', 'Explore', '#explore', 'The whole map, by layer'],
    ['lyrics', 'Lyrics', '#lyrics', 'The words, as they’re sung'],
    ['videos', 'Videos', '#videos', 'Music videos, and what’s coming'],
    ['history', 'History', '#history', 'Every listen, by session'],
    ['wishlist', 'Wishlist', '#wishlist', 'What you want next'],
    ['people', 'People', '#people', 'Artists and credits'],
    ['connections', 'Connections', '#connections', 'Who worked with whom'],
    ['library', 'Library', '#library', 'Every album, your playlists'],
    ['inbox', 'Inbox', '#inbox', 'New downloads, Soulseek search'],
    ['doctor', 'Doctor', '#doctor', 'Fix what’s broken'],
    ['stats', 'Stats', '#stats', 'Your listening'],
  ];
  A.PAGES = PAGES;
  let menuOpen = false;
  A.menuVisible = (on) => document.documentElement.classList.toggle('menu-on', !!on);
  function tileExtra(id) {
    const t = db.totals();
    if (id === 'library') return `<span class="tile__covers">${S.albums.slice(0, 3).map((a) => A.coverImg(a)).join('')}</span>`;
    if (id === 'doctor') return `<span class="tile__num">${A.issueCount ? A.issueCount() : ''}</span>`;
    if (id === 'wishlist') return `<span class="tile__num">${S.wants.filter((w) => !w.have).length}</span>`;
    if (id === 'people') return `<span class="tile__faces">${db.whoList.slice(0, 4).map((w) => A.face(w)).join('')}</span>`;
    if (id === 'explore' || id === 'home') return `<span class="tile__dots" aria-hidden="true"></span>`;
    if (id === 'stats') return `<span class="tile__spark" aria-hidden="true">${Array.from({ length: 14 }, (_, i) => `<i style="height:${20 + ((A.hash('s' + i) % 80))}%"></i>`).join('')}</span>`;
    if (id === 'connections') return `<span class="tile__num small">${A.fmtN(t.people)}</span>`;
    if (id === 'history') return `<span class="tile__num small">${A.fmtN(S.listens.n || S.listens.ts.length)}</span>`;
    if (id === 'inbox') return S.inboxCount != null ? `<span class="tile__num small">${A.fmtN(S.inboxCount)}</span>` : (A.live ? '' : '<span class="tile__num small">5</span>');
    return '';
  }
  const navOf = (name) => ({ album: 'library', person: 'people', playlist: 'library', playlists: 'library', soulseek: 'inbox' }[name] || name);
  function buildMenu() {
    const nav = $('#menu');
    nav.innerHTML = `<div class="menu__panel" data-lenis-prevent>
      <button class="menu__search" type="button" data-search><svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg><span>Search the library</span><kbd>/</kbd></button>
      <ul class="menu__tiles">${PAGES.map(([id, label, href, sub]) => `<li><a class="tile menu__tile" data-nav="${id}" data-hour="${themeOf({ name: id, params: [] })}" href="${href}" ${navOf(current?.name) === id ? 'aria-current="page"' : ''}>
        <span class="tile__label">${label}</span><span class="tile__sub">${sub}</span>${tileExtra(id)}</a></li>`).join('')}</ul></div>`;
  }
  A.openMenu = function () {
    if (menuOpen) return;
    menuOpen = true;
    buildMenu();
    const nav = $('#menu'), btn = $('#menuBtn');
    nav.hidden = false; btn.setAttribute('aria-expanded', 'true'); document.documentElement.classList.add('menu-open');
    A.stopScroll();
    const panel = $('.menu__panel', nav), r = btn.getBoundingClientRect();
    const cx = r.left + r.width / 2, cy = r.top + r.height / 2;
    if (!A.reduced) {
      gsap.fromTo(panel, { clipPath: `circle(0px at ${cx}px ${cy}px)` }, { clipPath: `circle(${Math.hypot(innerWidth, innerHeight)}px at ${cx}px ${cy}px)`, duration: 0.8, ease: 'expo.inOut' });
      gsap.from($$('.menu__tile, .menu__search', nav), { y: 28, autoAlpha: 0, duration: 0.9, ease: 'expo.out', stagger: 0.035, delay: 0.18 });
    }
    setTimeout(() => $('.menu__tile', nav)?.focus(), 80);
    nav.onclick = (e) => {
      const tile = e.target.closest('.menu__tile');
      if (tile && navOf(current?.name) === tile.dataset.nav && (tile.dataset.nav !== 'doctor' || !current.params[0])) { e.preventDefault(); A.closeMenu(); A.scrollTo(0); return; }
      if (e.target.closest('[data-search]')) { A.closeMenu(); setTimeout(A.openSearch, 200); }
      else if (e.target === nav || e.target.classList.contains('menu__panel')) A.closeMenu();
    };
  };
  A.closeMenu = function (instant) {
    if (!menuOpen) return;
    menuOpen = false;
    const nav = $('#menu'), btn = $('#menuBtn');
    btn.setAttribute('aria-expanded', 'false'); document.documentElement.classList.remove('menu-open');
    const panel = $('.menu__panel', nav), r = btn.getBoundingClientRect();
    const done = () => { nav.hidden = true; nav.innerHTML = ''; };
    if (instant || A.reduced || !panel) { done(); A.startScroll(); return; }
    gsap.to(panel, { clipPath: `circle(0px at ${r.left + r.width / 2}px ${r.top + r.height / 2}px)`, duration: 0.6, ease: 'expo.inOut', onComplete: done });
    A.startScroll();
    btn.focus({ preventScroll: true });
  };
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && menuOpen) A.closeMenu();
    if (menuOpen && e.key === 'Tab') {
      const f = $$('#menu a, #menu button'); if (!f.length) return;
      const first = f[0], last = f[f.length - 1], btn = $('#menuBtn');
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); btn.focus(); }
      else if (!e.shiftKey && document.activeElement === btn) { e.preventDefault(); first.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); btn.focus(); }
    }
    if (e.key === '/' && !/INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName)) { e.preventDefault(); A.openSearch(); }
  });

  /* ---------------------------------------------------------------- search */
  A.searchRows = (rows) => rows.length ? rows.map((r) => `<a class="srow" href="${r.href}">
      ${r.album ? A.coverImg(r.album, 'srow__cov') : A.face(r.who, 'srow__face')}
      <span class="srow__t"><b>${esc(r.title)}</b>${r.sub ? `<span>${esc(r.sub)}</span>` : ''}</span><span class="srow__k">${esc(r.kind)}</span></a>`).join('')
    : '<p class="srow__none">Nothing in the library matches that.</p>';
  /* Atlas's own pages in the search (slskmerge1; Joey, Dec 19: '"Search the Library" will also return some of the pages
     if you type in something like "Soulseek" or "Playlists", "wishlists"'): each with the words that find it. A word
     of the query has to start a word of the page's name or its other words. */
  const FINDS = [
    ['Home', '#home', 'The map, the wishlist, new releases', 'home map start front'],
    ['Explore', '#explore', 'The whole map, by layer', 'explore map galaxy'],
    ['Library', '#library', 'Every album', 'library albums collection'],
    ['Playlists', '#library-playlists', 'Apple Music and Spotify playlists, in the Library', 'playlists playlist apple music spotify navidrome'],
    ['Lyrics', '#lyrics', 'The words, as they’re sung', 'lyrics words karaoke sing'],
    ['Videos', '#videos', 'Music videos, and how far the downloads are', 'videos music video clips vidarr youtube progress downloads'],
    ['Listening history', '#history', 'Every listen, by session', 'history listens listening scrobbles sessions plays'],
    ['Wishlist', '#wishlist', 'What you want next', 'wishlist wishlists wants want deepcrate'],
    ['Quick add', 'add.html', 'Add to the wishlist from a link or a name', 'quick add tiktok link'],
    ['People', '#people', 'Artists and credits', 'people artists credits producers'],
    ['Connections', '#connections', 'Who worked with whom', 'connections network graph'],
    ['Inbox', '#inbox', 'New downloads to import', 'inbox imports import downloads beets review'],
    ['Soulseek search', '#inbox-search', 'Search Soulseek and get a whole folder, in the Inbox', 'soulseek slsk slskd search find download'],
    ['Soulseek downloads', '#inbox-downloads', 'What slskd is getting, in the Inbox', 'soulseek slsk slskd downloads transfers queue'],
    ['Soulseek stats', '#inbox-downloads', 'Uploaded, downloaded, share ratio, in the Inbox', 'soulseek slsk slskd stats statistics ratio uploads uploaded peers', 'stats'],
    ['Trash', '#inbox-trash', 'What was trashed from the Inbox, kept 14 days', 'trash bin deleted restore'],
    ['Import history', '#inbox-history', 'Every import from the Inbox, with Undo', 'import history undo imported'],
    ['Doctor', '#doctor', 'Fix what’s broken', 'doctor fix issues broken health covers tags'],
    ['Stats', '#stats', 'Your listening', 'stats statistics listening charts top'],
  ];
  const pageHits = (v) => {
    const q = A.fold(v).split(/\s+/).filter(Boolean);
    if (!q.length || q.join('').length < 2) return [];
    return FINDS.filter(([name, , sub, words]) => {
      const ws = A.fold(name + ' ' + words).split(/\s+/);
      return q.every((w) => ws.some((x) => x.startsWith(w)));
    }).slice(0, 4);
  };
  const PAGE_ICON = '<span class="srow__ico" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M5 3h10l4 4v14H5z"/><path d="M15 3v4h4"/></svg></span>';
  const pageRows = (L) => (L.length ? `<div class="search__pages">${L.map(([name, href, sub, , open]) => `<a class="srow srow--page" href="${href}"${open ? ` data-open-stats` : ''}>${PAGE_ICON}<span class="srow__t"><b>${esc(name)}</b><span>${esc(sub)}</span></span><span class="srow__k">Page</span></a>`).join('')}</div>` : '');
  A.openSearch = function () {
    const s = A.sheet(`<div class="search"><label class="label" for="q">Search the library</label>
      <div class="field field--xl"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>
      <input id="q" type="search" autocomplete="off" spellcheck="false" placeholder="${A.live ? 'Albums, artists, people, songs, lyrics' : 'Albums, artists, people, songs'}"></div>
      <div class="search__res" id="qres" aria-live="polite"></div></div>`, { label: 'Search' });
    const input = $('#q', s.root), res = $('#qres', s.root);
    let lt = 0, lseq = 0;
    setTimeout(() => input.focus(), 120);
    // lines from the lyrics (beets' lyrics plugin, searched on the NAS) come in under the library results
    const lyricsFor = (v) => {
      const my = ++lseq;
      window.AtlasReal.getJSON('api/lyrics/search?q=' + encodeURIComponent(v)).then((d) => {
        if (my !== lseq || input.value.trim() !== v || !d.results?.length) return;
        res.querySelector('.srow__none')?.remove();
        res.insertAdjacentHTML('beforeend', `<div class="search__lyr"><p class="label">In the lyrics${d.total > 12 ? ` · ${A.fmtN(d.total)} songs` : ''}</p>${d.results.slice(0, 12).map((r) => {
          const al = db.album[r.album];
          return `<button type="button" class="srow srow--lyr" data-lyr="${esc(r.k)}" data-album="${al ? esc(r.album) : ''}">${al ? A.coverImg(al, 'srow__cov') : '<span class="srow__cov srow__cov--none" aria-hidden="true"></span>'}
            <span class="srow__t"><b>${esc(r.title)}</b><span class="srow__line">“${A.markWords(r.line, v)}”</span><span>${esc(r.artist)}</span></span><span class="srow__k">Lyrics</span></button>`;
        }).join('')}</div>`);
      }).catch(() => {});
    };
    input.oninput = () => {
      const v = input.value.trim();
      const pages = v ? pageHits(v) : [], hits = v ? db.search(v) : [];
      res.innerHTML = v ? pageRows(pages) + (hits.length || !pages.length ? A.searchRows(hits) : '') : '';
      clearTimeout(lt); lseq++;
      if (A.live && window.AtlasReal && v.length >= 3) lt = setTimeout(() => lyricsFor(v), 280);
    };
    res.onclick = (e) => {
      const b = e.target.closest('[data-lyr]');
      if (b) {
        const v = input.value.trim(); s.close();
        if (b.dataset.album) location.hash = '#album-' + b.dataset.album;
        setTimeout(() => A.openLyrics(b.dataset.lyr, v), b.dataset.album ? 650 : 380);
        return;
      }
      if (e.target.closest('[data-open-stats]')) { try { localStorage.setItem('atlas-slsk-stats', '1'); } catch { /* the panel stays as it was */ } }
      if (e.target.closest('a')) s.close();
    };
  };

  /* ---------------------------------------------------------------- lyrics (0.6.8) */
  const lyr = { have: null, at: 0 };
  A.lyricsHave = () => {
    if (!A.live || !window.AtlasReal) return Promise.resolve(new Set());
    if (lyr.have && Date.now() - lyr.at < 60000) return Promise.resolve(lyr.have);
    return window.AtlasReal.getJSON('api/lyrics').then((d) => { lyr.have = new Set(d.have || []); lyr.at = Date.now(); return lyr.have; }).catch(() => lyr.have || new Set());
  };
  A.lyrFold = (v) => String(v || '').normalize('NFKD').replace(/[̀-ͯ]/g, '').toLowerCase().replace(/[‘’ʼ`']/g, '').replace(/[^\p{L}\p{N} ]+/gu, ' ').replace(/\s+/g, ' ').trim();
  A.markWords = (line, q) => {
    const words = A.lyrFold(q).split(' ').filter((w) => w.length > 1);
    if (!words.length) return esc(line);
    const re = new RegExp(`(${words.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})`, 'giu');
    return String(line || '').split(re).map((part, i) => (i % 2 ? `<mark>${esc(part)}</mark>` : esc(part))).join('');
  };
  const mmss = (t) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, '0')}`;
  A.openLyrics = function (k, q = '') {
    const t = db.track[k], al = t && db.album[t.album];
    const s = A.sheet(`<div class="lyr"><p class="label">Lyrics</p><h2>${esc(t ? t.title : 'Lyrics')}</h2>
      <p class="lyr__by">${t ? esc(t.artist) : ''}${al ? ` · <a class="link" href="#album-${al.key}" data-close>${esc(al.title)}</a>` : ''}</p>
      <div class="lyr__body" id="lyrBody"><p class="muted">Loading…</p></div></div>`, { label: 'Lyrics' });
    const body = $('#lyrBody', s.root);
    window.AtlasReal.getJSON('api/lyrics/' + encodeURIComponent(k)).then((d) => {
      const fq = A.lyrFold(q);
      if (!t) { s.root.querySelector('h2').textContent = d.title; s.root.querySelector('.lyr__by').textContent = d.artist; }
      body.innerHTML = d.lines.map((l) => (l.text
        ? `<p class="lyr__l${fq && A.lyrFold(l.text).includes(fq) ? ' is-hit' : ''}">${l.t != null ? `<span class="lyr__t">${mmss(l.t)}</span>` : ''}<span>${fq ? A.markWords(l.text, q) : esc(l.text)}</span></p>`
        : '<p class="lyr__gap" aria-hidden="true"></p>')).join('')
        + `<p class="lyr__src">${d.synced ? 'Timed lyrics' : 'Lyrics'} from <a class="link" href="https://lrclib.net" target="_blank" rel="noopener">LRCLIB</a>, kept by beets on your NAS.</p>`;
      s.root.querySelector('.is-hit')?.scrollIntoView({ block: 'center' });
    }).catch(() => { body.innerHTML = '<p class="muted">Couldn’t load the lyrics right now.</p>'; });
  };

  /* ---------------------------------------------------------------- boot */
  A.boot = function () {
    $('#menuBtn').addEventListener('click', () => (menuOpen ? A.closeMenu() : A.openMenu()));
    $('#searchBtn').addEventListener('click', () => A.openSearch());
    // the wordmark and the page's name at the top of every page but Home (atlas.css .mhead)
    document.body.insertAdjacentHTML('beforeend', '<a class="mhead" id="mhead" href="#home"><b>Atlas</b><span class="lab__mono"></span></a><div class="mrule" aria-hidden="true"></div>');
    go();
  };
})();
