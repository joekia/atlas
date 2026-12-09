'use strict';
/* Home, the scroll story: the night sky of songs gathers into a moon over the counts, then the
   wishlist, the current issues drifting like moths, the people behind the records, the listening
   calendar, and the page ends at daybreak with the full stats. */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc;
  const DAY = 86400;
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  const SVG = {
    plus: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>',
    search: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>',
    arrow: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6"/></svg>',
    x: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>',
  };
  const seeded = (seed) => () => { seed = Math.imul(seed ^ (seed >>> 15), 2246822507) ^ Math.imul(seed ^ (seed >>> 13), 3266489909); return ((seed ^= seed >>> 16) >>> 0) / 4294967296; };
  const famOfArtist = (name) => { const a = S.artists.find((x) => A.fold(x.name) === A.fold(name)); return a ? a.fam : A.hash(name) % 8; };
  A.wantCover = (w) => {
    if (w.ref && db.album[w.ref]) return A.cover(db.album[w.ref]);
    if (A.live && w.owned && db.album[w.owned]) return A.cover(db.album[w.owned]);
    if (A.live && w.mbid && w.kind !== 'song') return A.cover({ mbid: w.mbid });
    return A.cover({ key: 'mb:' + A.fold(w.artist) + '|' + A.fold(w.title), fam: famOfArtist(w.artist) });
  };

  /* ---------------------------------------------------------------- listening helpers (shared with Stats) */
  const L = S.listens;
  const dayKey = (ts) => { const d = new Date(ts * 1000); return d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate(); };
  A.listenRange = (from, to) => {
    const ts = L.ts; let lo = 0, hi = ts.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (ts[m] < from) lo = m + 1; else hi = m; }
    const start = lo; hi = ts.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (ts[m] < to) lo = m + 1; else hi = m; }
    return [start, lo];
  };
  A.listenArtist = (i) => (L.ti[i] >= 0 ? db.tracks[L.ti[i]].artist : L.outside[L.to[i]].artist);
  A.topThisWeek = () => {
    const [a, b] = A.listenRange(S.now - 7 * DAY, S.now + 1), c = new Map();
    for (let i = a; i < b; i++) if (L.ti[i] >= 0) c.set(L.ti[i], (c.get(L.ti[i]) || 0) + 1);
    let best = -1, bn = 0; for (const [k, n] of c) if (n > bn) { bn = n; best = k; }
    return best >= 0 ? Object.assign({ n: bn }, db.tracks[best]) : null;
  };
  /* The calendar: 53 weeks, Sunday on top, like the one on GitHub. */
  A.calendar = function (endTs = S.now, weeks = 53) {
    const end = new Date(endTs * 1000); end.setHours(0, 0, 0, 0);
    const start = new Date(end); start.setDate(end.getDate() - end.getDay() - (weeks - 1) * 7);
    const [a, b] = A.listenRange(start.getTime() / 1000, endTs + 1);
    const counts = new Map();
    for (let i = a; i < b; i++) { const k = dayKey(L.ts[i]); counts.set(k, (counts.get(k) || 0) + 1); }
    const vals = [...counts.values()].sort((x, y) => x - y);
    const q = (p) => vals[Math.min(vals.length - 1, Math.floor(p * vals.length))] || 1;
    const t1 = q(0.25), t2 = q(0.5), t3 = q(0.8);
    const days = [], months = [];
    let lastMonth = -1, total = 0;
    for (let w = 0; w < weeks; w++) for (let d = 0; d < 7; d++) {
      const dt = new Date(start); dt.setDate(start.getDate() + w * 7 + d);
      const k = dayKey(dt.getTime() / 1000), n = counts.get(k) || 0, future = dt > end;
      if (d === 0 && dt.getMonth() !== lastMonth && dt.getDate() <= 7) { months.push([w, A.MONTHS[dt.getMonth()]]); lastMonth = dt.getMonth(); }
      if (!future) total += n;
      days.push({ ts: dt.getTime() / 1000, n, future, l: n === 0 ? 0 : n <= t1 ? 1 : n <= t2 ? 2 : n <= t3 ? 3 : 4, today: +dt === +end });
    }
    const html = `<div class="cal__inner"><div></div><div class="cal__months">${months.map(([w, m]) => `<span style="left:calc(${w} * (var(--cs) + var(--cg)))">${m}</span>`).join('')}</div>
      <div class="cal__days" aria-hidden="true"><span></span><span>Mon</span><span></span><span>Wed</span><span></span><span>Fri</span><span></span></div>
      <div class="cal__grid" role="img" aria-label="Listens per day for the last ${weeks} weeks">${days.map((d, i) => `<i data-i="${i}" ${d.future ? 'class="blank"' : `data-l="${d.l}"${d.today ? ' class="today"' : ''}`}></i>`).join('')}</div></div>`;
    return { html, days, total };
  };
  A.bindCalTips = function (root, days) {
    let tip = document.querySelector('.cal__tip');
    if (!tip) { tip = document.createElement('div'); tip.className = 'cal__tip'; document.body.appendChild(tip); }
    const show = (cell) => {
      const d = days[+cell.dataset.i]; if (!d || d.future) return;
      const dt = new Date(d.ts * 1000);
      let top = '';
      if (d.n) {
        const [a, b] = A.listenRange(d.ts, d.ts + DAY), c = new Map();
        for (let i = a; i < b; i++) { const ar = A.listenArtist(i); c.set(ar, (c.get(ar) || 0) + 1); }
        top = [...c].sort((x, y) => y[1] - x[1])[0]?.[0] || '';
      }
      tip.innerHTML = `<b>${dt.toLocaleDateString('en-US', { weekday: 'long', month: 'short', day: 'numeric' })}</b><span>${d.n ? `${d.n} listens${top ? ', mostly ' + esc(top) : ''}` : 'No listens'}</span>`;
      const r = cell.getBoundingClientRect();
      tip.style.opacity = '1';
      const tw = tip.offsetWidth, th = tip.offsetHeight;
      tip.style.left = Math.max(8, Math.min(innerWidth - tw - 8, r.left + r.width / 2 - tw / 2)) + 'px';
      tip.style.top = (r.top - th - 10 < 8 ? r.bottom + 10 : r.top - th - 10) + 'px';
    };
    const hide = () => { tip.style.opacity = '0'; };
    root.addEventListener('pointerover', (e) => { const c = e.target.closest('.cal__grid i'); if (c) show(c); });
    root.addEventListener('pointerleave', hide);
    root.addEventListener('scroll', hide, { passive: true });
    addEventListener('scroll', hide, { passive: true });
    return () => { removeEventListener('scroll', hide); tip.remove(); };
  };

  /* Scatter things (covers, faces) around a block of text without covering it. */
  function scatter(W, H, keepOut, n, sizes, seed, opts = {}) {
    const rnd = seeded(seed), out = [];
    const order = [2, 1, 0, 1, 2, 0, 1, 2, 0, 1, 0, 2];
    let factor = 1, fails = 0, skip = 0;
    for (let tries = 0; out.length < n && tries < 8000; tries++) {
      if (tries && tries % 1600 === 0) factor *= 0.85;
      if (fails > 220) { skip++; fails = 0; }
      const depth = order[(out.length + skip) % order.length], s = sizes[depth];
      fails++;
      const x = -s * 0.25 + rnd() * (W - s * 0.5), y = H * 0.03 + rnd() * (H * 0.94 - s);
      const box = { l: x, t: y, r: x + s, b: y + s };
      const blocked = keepOut.some((k) => (k.depthMin == null || depth >= k.depthMin) && box.l < k.r && box.r > k.l && box.t < k.b && box.b > k.t);
      if (blocked) continue;
      const cx = x + s / 2, cy = y + s / 2;
      if (out.some((o) => Math.hypot(o.cx - cx, o.cy - cy) < ((o.s + s) / 2) * 1.08 * factor)) continue;
      if (opts.edge && Math.abs(cx - W / 2) < W * 0.12 && depth === 2) continue;
      out.push({ x, y, s, depth, cx, cy }); fails = 0;
    }
    return out;
  }
  const rel = (el, base, pad = 0) => { const r = el.getBoundingClientRect(), b = base.getBoundingClientRect(); return { l: r.left - b.left - pad, t: r.top - b.top - pad, r: r.right - b.left + pad, b: r.bottom - b.top + pad }; };

  /* ---------------------------------------------------------------- markup */
  function skyHTML(t, top) {
    const still = A.reduced;
    const counts = `<div class="sky__counts" id="skyCounts">
        <span class="mega num">${A.fmtN(t.songs)}</span><span class="sky__unit">Songs</span>
        <ul class="sky__facts"><li><b>${t.albums}</b>albums</li><li><b>${t.artists}</b>artists</li><li><b>${t.genres}</b>genres</li><li><b>${A.fmtN(Math.round(t.hours))}</b>hours</li></ul>
        ${top ? `<p class="sky__week">Most played this week: <b>${esc(top.title)}</b> by ${esc(top.artist)}</p>` : ''}</div>`;
    return `<section class="sky ${still ? 'sky--still' : ''}" id="sky" aria-label="Your library as a sky of songs">
      <div class="sky__stage">
        <canvas class="sky__canvas" aria-label="A map of ${A.fmtN(t.songs)} songs, one dot each. Drag sideways to turn it, tap a dot to see the song."></canvas>
        <div class="sky__entry">
          <h1 class="sky__mark">Atlas</h1>
          ${A.live ? '' : '<p class="sky__proto proto">Prototype · sample library</p>'}
          <div class="sky__hint"><span>Every dot is a song. <b>Drag to turn them.</b></span><span class="sky__fall" aria-hidden="true"></span></div>
        </div>
        <div class="sky__tip" aria-hidden="true"></div>
        <div class="sky__card" role="dialog" aria-label="Song"></div>
        ${still ? '' : counts}
      </div>${still ? counts : ''}</section>`;
  }
  const wishCover = (w) => `<li data-id="${w.id}"><img class="cov" src="${A.wantCover(w)}" alt=""><b>${esc(w.title)}</b><span>${esc(w.artist)}</span>${w.why === 'replace' ? '<em class="pill">Clean copy</em>' : ''}</li>`;
  function wishHTML() {
    const open = A.want.open();
    return `<section class="wish wrap" id="wish" aria-labelledby="wishAsk">
      <div class="wish__shelf"><div class="wish__head"><h2 class="label">On your wishlist</h2><a class="ulink small" href="#wishlist"><span id="wishN">${open.length}</span> to get</a></div>
        <ul class="wish__covers" id="wishCovers" tabindex="0" aria-label="Wishlist covers">${open.slice(0, 7).map(wishCover).join('')}</ul></div>
      <h2 class="xl wish__ask" id="wishAsk">Have something you want to add?</h2>
      <div class="field field--xl pulse" id="wishField">${SVG.plus}
        <input id="wishQ" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" placeholder="Type an album or an artist" aria-label="Album to add to the wishlist" role="combobox" aria-expanded="false" aria-controls="wishRes" aria-autocomplete="list"></div>
      <div class="wish__res" id="wishRes" role="listbox" aria-label="Matches from MusicBrainz"></div>
      <p class="wish__foot">Matches come from MusicBrainz. Doctor still checks every download.</p></section>`;
  }
  function issuesHTML() {
    return `<section class="issues" id="issues" aria-labelledby="issuesTitle">
      <div class="issues__float" id="flies"></div>
      <div class="issues__fg wrap" id="issuesFg">
        <div id="issuesText"><span class="mega num issues__count" id="issuesN">${A.doc.albumCount()}</span>
        <h2 class="l issues__title" id="issuesTitle">albums need a fix</h2>
        <p class="issues__hint">${A.touch ? 'Tap' : 'Click'} a floating cover to deal with it right here, or open the full list.</p></div>
        <div class="ctiles" id="ctiles"></div>
        <div class="issues__acts" id="issuesActs"><a class="btn btn--lg" href="#doctor-list">Open the full list</a><button class="btn btn--ghost btn--lg" type="button" id="issuesReport">Report a problem</button></div>
      </div></section>`;
  }
  function peopleHTML() {
    const people = db.whoList.filter((w) => w.kind === 'person').length;
    const prod = db.whoList.filter((w) => w.kind !== 'artist' && w.roles).map((w) => [w, w.albums.filter((k) => db.album[k].artistId !== w.id).length]).sort((a, b) => b[1] - a[1])[0];
    return `<section class="peeps" id="people" aria-labelledby="peepsTitle">
      <div class="peeps__float" id="faces"></div>
      <div class="peeps__fg wrap" id="peepsFg">
        <div id="peepsText"><h2 class="xl" id="peepsTitle">The people behind your records</h2>
        <p class="lede">${S.artists.length} artists and ${people} producers, engineers and players are credited across ${S.albums.length} albums.${prod ? ` ${esc(prod[0].name)} worked on ${prod[1]} of them.` : ''}</p></div>
        <div class="field field--xl pulse peeps__find" id="pField">${SVG.search}<input id="pQ" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" placeholder="Search for someone" aria-label="Search for someone"></div>
        <div class="peeps__res" id="pRes"></div>
        <a class="peeps__more ulink" href="#connections" id="peepsMore">or open the connections map ${SVG.arrow}</a>
      </div></section>`;
  }
  function histHTML(cal, tiles) {
    return `<section class="hist wrap" id="listening" aria-labelledby="histTitle">
      <div class="hist__head"><div><h2 id="histTitle">Your listening</h2><p>${A.fmtN(cal.total)} listens in the last year.</p></div><a class="btn btn--ghost" href="#stats">See all your stats</a></div>
      <div class="cal" id="cal" tabindex="0" role="group" aria-label="Listening calendar">${cal.html}</div>
      <div class="cal__legend" aria-hidden="true">Fewer <i style="background:var(--heat0)"></i><i style="background:var(--heat1)"></i><i style="background:var(--heat2)"></i><i style="background:var(--heat3)"></i><i style="background:var(--heat4)"></i> More</div>
      <div class="stiles">${tiles.map(([b, s]) => `<div class="stile"><b>${b}</b><span>${s}</span></div>`).join('')}</div></section>`;
  }
  function dawnHTML() {
    const r = S.doctor.run;
    return `<section class="dawn" id="dawn"><div class="dawn__sky" aria-hidden="true"></div>
      <div class="dawn__day wrap" data-time="morning" id="dawnDay">
        <div class="dawn__cta"><a href="#stats"><span class="xl">Full stats</span><span class="dawn__arrow">${SVG.arrow}</span></a>
          <p>Top artists and songs for any stretch of time, the hours you listen, how your taste drifts, and what’s new to you.</p></div>
        <footer class="foot">
          ${A.live ? `<div><h3>This build</h3><p>Atlas 0.6 on your NAS.</p><p>${S.generated ? `Library built ${A.when(Date.parse(S.generated) / 1000)}.` : ''} ${S.hasMap ? 'The map places songs by how they sound.' : 'Songs sit by genre until the sound analysis reaches them.'}</p></div>`
            : '<div><h3>This build</h3><p>Atlas 0.6, a prototype running on a sample library.</p><p>Covers are drawn for the demo. Names are real, the numbers are made up.</p></div>'}
          <div><h3>Doctor</h3><p>${r.finished ? `Checked ${A.fmtN(A.live ? r.files || r.checked : r.checked)} ${A.live ? 'songs' : 'albums'} ${A.when(r.finished)}.` : 'No nightly check yet.'}</p><p>Next check at ${esc(r.next)}.</p><p><a class="ulink" href="#doctor">Open Doctor</a></p></div>
          <div><h3>Pages</h3><ul>${A.PAGES.filter(([id]) => id !== 'home').map(([id, label, href]) => `<li><a class="ulink" href="${href}">${label}</a></li>`).join('')}</ul></div>
          <div><h3>Elsewhere</h3><ul><li><a class="ulink" href="https://music.tail37e969.ts.net/">Navidrome</a></li><li><a class="ulink" href="https://music.tail37e969.ts.net/doctor/">Doctor’s old pages</a></li>${A.live ? '<li><a class="ulink" href="v5/">Atlas 0.5</a></li>' : ''}<li><button class="ulink" type="button" id="rebuild">Rebuild the map</button></li><li><a class="ulink" href="#home">The new home</a></li></ul></div>
        </footer>
        <div class="foot__base"><span>Everything runs on the NAS. Nothing loads from the internet.</span><span>music.tail37e969.ts.net</span></div>
      </div></section>`;
  }

  /* ---------------------------------------------------------------- the sky */
  function setupSky(main) {
    const sec = main.querySelector('#sky'), canvas = sec.querySelector('canvas'), card = sec.querySelector('.sky__card');
    const counts = sec.querySelector('#skyCounts'), entry = sec.querySelector('.sky__entry');
    let cardOpen = false;
    const sky = A.Sky(canvas, { mode: 'home', tip: sec.querySelector('.sky__tip'), onPick: (tr) => (tr ? showCard(tr) : hideCard()), onResize: place });
    function place() { if (!A.reduced) { const g = sky.geometry(); counts.style.top = Math.round(g.moonCy + g.Rm + Math.max(30, g.H * 0.045)) + 'px'; } }
    place();
    function showCard(tr) {
      const a = db.album[tr.album];
      card.innerHTML = `${A.art(a)}<div><b>${esc(tr.title)}</b><span>${esc(tr.artist)} · ${esc(a.title)}</span>
        <div class="row"><a class="btn btn--sm" href="#album-${a.key}">Open album</a><a class="btn btn--ghost btn--sm" href="#explore-${tr.key}">Find on the map</a></div></div>
        <button class="iconbtn sky__x" type="button" aria-label="Close">${SVG.x}</button>`;
      card.querySelector('.sky__x').onclick = hideCard;
      cardOpen = true;
      gsap.fromTo(card, { autoAlpha: 0, y: 18 }, { autoAlpha: 1, y: 0, duration: A.reduced ? 0.01 : 0.7, ease: 'expo.out' });
    }
    function hideCard() { if (!cardOpen) return; cardOpen = false; sky.pick(-1); gsap.to(card, { autoAlpha: 0, y: 10, duration: 0.25 }); }
    if (A.reduced) return () => sky.destroy();
    gsap.set(counts, { autoAlpha: 0, y: 70 });
    const st = ScrollTrigger.create({
      trigger: sec, start: 'top top', end: 'bottom bottom',
      onUpdate(self) {
        const p = self.progress;
        sky.setMorph(Math.min(1, Math.max(0, (p - 0.02) / 0.5)));
        gsap.set(entry, { autoAlpha: 1 - A.smooth(0.005, 0.1, p) });
        const c = A.smooth(0.38, 0.6, p);
        gsap.set(counts, { autoAlpha: c, y: (1 - c) * 70 });
        if (p > 0.06) hideCard();
      },
    });
    return () => { st.kill(); sky.destroy(); };
  }

  /* ---------------------------------------------------------------- the wishlist and the MusicBrainz quick add */
  function mbSearch(q) {
    const words = A.fold(q).split(/\s+/).filter(Boolean);
    const lib = new Set(S.albums.map((a) => A.fold(a.artist) + '|' + A.fold(a.title)));
    return S.catalog.map(([artist, title, year, type]) => {
      const fa = A.fold(artist), ft = A.fold(title), hay = fa + ' ' + ft;
      if (!words.every((w) => hay.includes(w))) return null;
      const s = (ft.startsWith(words.join(' ')) ? 4 : 0) + (fa.startsWith(words[0]) ? 2 : 0) + (ft.includes(words.join(' ')) ? 1 : 0);
      return { artist, title, year, type: type || 'Album', s, owned: lib.has(fa + '|' + ft), wanted: !!A.want.find(artist, title) };
    }).filter(Boolean).sort((a, b) => b.s - a.s || (b.year || 0) - (a.year || 0)).slice(0, 5);
  }
  A.quickAdd = function (root, { onAdded, flyTarget, onBefore } = {}) {
    const input = root.querySelector('input'), field = root.querySelector('.field'), res = root.querySelector('.wish__res');
    let timer = 0, seq = 0, results = [], sel = -1, q = '';
    // On the NAS the search also finds songs and artists; an artist opens their albums.
    let mode = 'album', disc = null, show = { singles: false, other: false };
    const HINT = { album: 'Type an album or an artist', song: 'Type a song, or Artist - Song', artist: 'Type a band or an artist' };
    if (A.live) {
      field.insertAdjacentHTML('afterend', `<div class="qmode"><div class="seg" role="group" aria-label="Search MusicBrainz for">
        <button type="button" data-mode="album" aria-pressed="true">Albums</button><button type="button" data-mode="song" aria-pressed="false">Songs</button><button type="button" data-mode="artist" aria-pressed="false">Artists</button></div></div>`);
      root.querySelector('.qmode').addEventListener('click', (e) => {
        const b = e.target.closest('[data-mode]'); if (!b || b.dataset.mode === mode) return;
        mode = b.dataset.mode; disc = null;
        root.querySelectorAll('.qmode [data-mode]').forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
        input.placeholder = HINT[mode]; input.setAttribute('aria-label', { album: 'Album', song: 'Song', artist: 'Artist' }[mode] + ' to find on MusicBrainz');
        search(); input.focus();
      });
    }
    const rows = () => [...res.querySelectorAll('.mbrow')];
    // Nothing came back: say so, with a link to the same search on musicbrainz.org itself (Joey, Dec 8)
    const MB_TYPE = { album: 'release_group', song: 'recording', artist: 'artist' };
    const none = (msg) => `<div class="mb__status"><span>${msg}</span> <a class="ulink" href="https://musicbrainz.org/search?query=${encodeURIComponent(q)}&type=${MB_TYPE[mode]}&method=indexed" target="_blank" rel="noopener">Look it up on MusicBrainz</a></div>`;
    const tagOf = (r, add = `<span class="mbrow__add">${SVG.plus}Add</span>`) => (r.owned ? '<span class="pill">In your library</span>' : r.wanted ? '<span class="pill pill--ok">On the wishlist</span>' : add);
    const typedRow = () => `<button type="button" class="mbrow mbrow--typed" role="option" id="mbT" aria-selected="false" data-typed="1"><span class="mbrow__blank">${SVG.plus}</span><span class="mbrow__t"><b>Add “${esc(q)}” as typed</b><span>${mode === 'song' ? 'Saved as a song; write it as Artist - Song' : 'Doctor looks for the closest match on its next run'}</span></span></button>`;
    function renderSongs() {
      const items = results.map((r, i) => {
        const own = r.ownedAlbum && db.album[r.ownedAlbum];
        const img = own ? A.cover(own) : r.rg ? A.cover({ mbid: r.rg, kind: 'album' }) : A.drawCover({ key: r.artist + '|' + r.album });
        return `<button type="button" class="mbrow" role="option" id="mb${i}" aria-selected="false" data-i="${i}" ${r.owned || r.wanted ? 'aria-disabled="true"' : ''}>
          <img class="cov" alt="" src="${img}" loading="lazy"><span class="mbrow__t"><b>${esc(r.title)}</b><span>${esc(r.artist)}${r.album ? ' · ' + esc(r.album) : ''}${r.year ? ' · ' + r.year : ''}</span></span>${tagOf(r)}</button>`;
      }).join('');
      res.innerHTML = `<div class="mb">${items || none('No song by that name came back.')}${typedRow()}</div>`;
      sel = -1; input.setAttribute('aria-expanded', 'true');
    }
    function renderArtists() {
      const items = results.map((r, i) => {
        const who = db.who[r.mbid], about = [r.about, r.country, r.begin ? 'since ' + r.begin : ''].filter(Boolean).join(' · ');
        return `<button type="button" class="mbrow mbrow--artist" role="option" id="mb${i}" aria-selected="false" data-i="${i}" data-artist="1">
          ${A.face(who || { name: r.name, kind: 'artist', family: 'artist' }, 'mbrow__face')}<span class="mbrow__t"><b>${esc(r.name)}</b><span>${esc(about || r.type || 'Artist')}${r.albums ? ` · ${plural(r.albums, 'album')} in your library` : ''}</span></span><span class="mbrow__add">Albums ${SVG.arrow}</span></button>`;
      }).join('');
      res.innerHTML = `<div class="mb">${items || none('No artist by that name came back.')}</div>`;
      sel = -1; input.setAttribute('aria-expanded', 'true');
    }
    const TYPE = (g) => [g.type ? g.type[0].toUpperCase() + g.type.slice(1) : 'Release', ...g.secondary].join(' · ').replace('Ep', 'EP');
    function shown() { return disc.groups.filter((g) => (show.singles || g.type !== 'single') && (show.other || !g.secondary.length)); }
    function renderDisc() {
      const gs = shown(), have = disc.groups.filter((g) => g.owned).length;
      const missing = gs.filter((g) => !g.owned && !g.wanted);
      const n = (f) => disc.groups.filter(f).length;
      res.innerHTML = `<div class="mb mbdisc">
        <div class="mbdisc__head"><button type="button" class="btn btn--ghost btn--sm" data-back>‹ Artists</button><div><b>${esc(disc.name || disc.artist)}</b><span>${plural(disc.groups.length, 'release')} on MusicBrainz${have ? ` · ${have} in your library` : ''}</span></div></div>
        <div class="mbdisc__opts"><div class="seg seg--sm" role="group" aria-label="Also show">
          <button type="button" data-show="singles" aria-pressed="${show.singles}">Singles ${n((g) => g.type === 'single')}</button><button type="button" data-show="other" aria-pressed="${show.other}">Live, compilations ${n((g) => g.secondary.length)}</button></div>
          ${missing.length > 1 ? `<button type="button" class="btn btn--soft btn--sm" data-addall>Add all ${missing.length} you don’t have</button>` : ''}</div>
        ${gs.map((g) => { const i = disc.groups.indexOf(g); return `<button type="button" class="mbrow" role="option" id="mbg${i}" aria-selected="false" data-g="${i}" ${g.owned || g.wanted ? 'aria-disabled="true"' : ''}>
          <img class="cov" alt="" src="${g.owned && db.album[g.owned] ? A.cover(db.album[g.owned]) : A.cover({ mbid: g.mbid, kind: 'album' })}" loading="lazy"><span class="mbrow__t"><b>${esc(g.title)}</b><span>${g.year ? g.year + ' · ' : ''}${esc(TYPE(g))}</span></span>${tagOf(g)}</button>`; }).join('') || '<div class="mb__status">Nothing to show with these filters.</div>'}</div>`;
      sel = -1; input.setAttribute('aria-expanded', 'true');
    }
    function openArtist(r) {
      const my = ++seq;
      res.innerHTML = `<div class="mb"><div class="mb__status"><span class="mb__spin"></span>Getting ${esc(r.name)}’s releases from MusicBrainz…</div></div>`;
      A.api.discography(r.mbid).then((d) => {
        if (my !== seq) return;
        disc = Object.assign(d, { artist: r.name });
        for (const g of disc.groups) if (!g.wanted && A.want.find(g.artist || disc.name, g.title)) g.wanted = true;
        renderDisc();
      }, (e) => { if (my === seq) res.innerHTML = `<div class="mb"><div class="mb__status">${esc(A.api.errText(e))}</div></div>`; });
    }
    const groupWant = (g) => ({ kind: 'album', artist: g.artist || disc.name || disc.artist, title: g.title, year: g.year || '', mbid: g.mbid, type: ['album', 'ep', 'single'].includes(g.type) ? g.type : '', source: 'musicbrainz', note: '' });
    function addGroup(btn) {
      const g = disc.groups[+btn.dataset.g];
      if (!g || g.owned || g.wanted) return;
      onBefore?.();
      const img = btn.querySelector('img'), from = img?.getBoundingClientRect();
      const w = A.want.add(groupWant(g));
      g.wanted = true;
      const top = res.scrollTop; renderDisc(); res.scrollTop = top;
      onAdded?.(w, from, img?.src);
      A.toast(`Added ${g.title} to the wishlist`, { label: 'Undo', run: () => { A.want.remove(w.id); g.wanted = false; if (disc) renderDisc(); } });
    }
    function addAll() {
      const gs = shown().filter((g) => !g.owned && !g.wanted);
      onBefore?.();
      const ws = gs.map((g) => { g.wanted = true; return A.want.add(groupWant(g)); });
      renderDisc();
      onAdded?.(ws[0], null, null);
      A.toast(`Added ${plural(ws.length, 'release')} to the wishlist`, { label: 'Undo', run: () => { ws.forEach((w) => A.want.remove(w.id)); gs.forEach((g) => { g.wanted = false; }); if (disc) renderDisc(); } });
    }
    res.addEventListener('click', (e) => {
      if (e.target.closest('[data-back]')) { disc = null; render(); return; }
      const sh = e.target.closest('[data-show]');
      if (sh) { show[sh.dataset.show] = !show[sh.dataset.show]; renderDisc(); return; }
      if (e.target.closest('[data-addall]')) { addAll(); }
    }, true);
    function render() {
      if (mode === 'song') return renderSongs();
      if (mode === 'artist') return renderArtists();
      const items = results.map((r, i) => {
        const tag = r.owned ? '<span class="pill">In your library</span>' : r.wanted ? '<span class="pill pill--ok">On the wishlist</span>' : `<span class="mbrow__add">${SVG.plus}Add</span>`;
        return `<button type="button" class="mbrow" role="option" id="mb${i}" aria-selected="false" data-i="${i}" ${r.owned || r.wanted ? 'aria-disabled="true"' : ''}>
          <img class="cov" alt="" src="${A.wantCover(r)}" loading="lazy"><span class="mbrow__t"><b>${esc(r.title)}</b><span>${esc(r.artist)}${r.year ? ' · ' + r.year : ''} · ${esc(r.type)}</span></span>${tag}</button>`;
      }).join('');
      res.innerHTML = `<div class="mb">${items || none(`No album came back for “${esc(q)}”.`)}
        <button type="button" class="mbrow mbrow--typed" role="option" id="mbT" aria-selected="false" data-typed="1"><span class="mbrow__blank">${SVG.plus}</span><span class="mbrow__t"><b>Add “${esc(q)}” as typed</b><span>Doctor looks for the closest match on its next run</span></span></button></div>`;
      sel = -1; input.setAttribute('aria-expanded', 'true');
    }
    function search() {
      q = input.value.trim();
      field.classList.toggle('typing', !!q);
      clearTimeout(timer);
      if (q.length < 2) { res.innerHTML = ''; input.setAttribute('aria-expanded', 'false'); return; }
      res.innerHTML = '<div class="mb"><div class="mb__status"><span class="mb__spin"></span>Searching MusicBrainz…</div></div>';
      const my = ++seq;
      disc = null;
      if (A.live) {
        const kind = mode;
        timer = setTimeout(() => {
          A.api.search(q, kind).then((rs) => { if (my !== seq) return; results = rs.map((r) => (kind === 'artist' ? r : Object.assign(r, { wanted: !!(r.wanted || A.want.find(r.artist, r.title)) }))); render(); },
            (e) => { if (my !== seq) return; results = []; render(); const st = res.querySelector('.mb__status span'); if (st) st.textContent = A.api.errText(e); });
        }, 450);
        return;
      }
      timer = setTimeout(() => { if (my === seq) { results = mbSearch(q); render(); } }, 360);
    }
    function choose(btn) {
      if (!btn || btn.getAttribute('aria-disabled') === 'true') return;
      if (btn.dataset.g != null) { addGroup(btn); return; }
      if (btn.dataset.artist) { openArtist(results[+btn.dataset.i]); return; }
      const typed = !!btn.dataset.typed, r = typed ? null : results[+btn.dataset.i];
      let item;
      if (typed) { const m = q.split(/\s+[-–—]\s+/); item = m.length > 1 ? { artist: m[0], title: m.slice(1).join(' - '), typed: true } : { artist: 'Unknown artist', title: q, typed: true }; }
      else item = { artist: r.artist, title: r.title, year: r.year ? String(r.year) : '', mbid: r.mbid || '', type: (r.type || '').split(' ')[0].toLowerCase(), album: r.album || '' };
      onBefore?.();
      const w = mode === 'song'
        ? A.want.add({ kind: 'song', artist: item.artist, title: item.title, album: item.album || '', year: item.year || '', mbid: item.mbid || '', source: typed ? 'manual' : 'musicbrainz', note: typed ? 'Added as typed' : '' })
        : A.want.add({ kind: 'album', artist: item.artist, title: item.title, year: item.year || '', mbid: item.mbid || '', type: ['album', 'ep', 'single'].includes(item.type) ? item.type : '', source: typed ? 'manual' : 'musicbrainz', note: typed ? 'Added as typed' : '' });
      const img = btn.querySelector('img, .mbrow__blank');
      input.value = ''; field.classList.remove('typing'); input.setAttribute('aria-expanded', 'false');
      const from = img?.getBoundingClientRect();
      res.innerHTML = '';
      onAdded?.(w, from, img?.tagName === 'IMG' ? img.src : A.wantCover(w));
      A.toast(`Added ${item.title} to the wishlist`, { label: 'Undo', run: () => A.want.remove(w.id) });
    }
    input.addEventListener('input', search);
    input.addEventListener('keydown', (e) => {
      const rs = rows();
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        if (!rs.length) return; e.preventDefault();
        sel = (sel + (e.key === 'ArrowDown' ? 1 : -1) + rs.length) % rs.length;
        rs.forEach((r, i) => r.setAttribute('aria-selected', String(i === sel)));
        input.setAttribute('aria-activedescendant', rs[sel].id); rs[sel].scrollIntoView({ block: 'nearest' });
      } else if (e.key === 'Enter') {
        e.preventDefault();
        if (disc && sel < 0) return;
        if (results.length || rs.length) choose(rs[sel >= 0 ? sel : 0]); else search();
      } else if (e.key === 'Escape') { input.value = ''; search(); }
    });
    res.addEventListener('click', (e) => choose(e.target.closest('.mbrow')));
  };
  /* Fly a cover from the results into a row of covers (FLIP). */
  A.flyCover = function (src, from, toEl, done) {
    if (!from || !toEl || A.reduced) { done?.(); return; }
    const to = toEl.getBoundingClientRect();
    const fl = document.createElement('img');
    fl.className = 'flyer'; fl.src = src; fl.alt = '';
    Object.assign(fl.style, { left: from.left + 'px', top: from.top + 'px', width: from.width + 'px', height: from.height + 'px' });
    document.body.appendChild(fl);
    gsap.to(fl, { x: to.left - from.left, y: to.top - from.top, width: to.width, height: to.height, borderRadius: 18, duration: 1.05, ease: 'expo.inOut', onComplete: () => { fl.remove(); done?.(); } });
  };
  function setupWish(main) {
    const sec = main.querySelector('#wish'), list = sec.querySelector('#wishCovers'), nEl = sec.querySelector('#wishN');
    let flying = false;
    const paint = () => { if (flying) return; list.innerHTML = A.want.open().slice(0, 7).map(wishCover).join(''); nEl.textContent = A.want.open().length; };
    A.quickAdd(sec, {
      onBefore() { flying = true; },
      onAdded(w, from, src) {
        flying = true;
        list.scrollLeft = 0;
        list.insertAdjacentHTML('afterbegin', wishCover(w));
        const li = list.firstElementChild; li.style.visibility = 'hidden';
        while (list.children.length > 7) list.lastElementChild.remove();
        nEl.textContent = A.want.open().length;
        const target = li.querySelector('.cov');
        const land = () => { li.style.visibility = ''; flying = false; paint(); if (!A.reduced) { const c = list.querySelector('.cov'); if (c) gsap.fromTo(c, { scale: 0.92 }, { scale: 1, duration: 0.6, ease: 'expo.out', clearProps: 'transform' }); } };
        if (from && src) {
          const r = list.getBoundingClientRect();
          if (r.bottom < 0 || r.top > innerHeight) { land(); return; }
          A.flyCover(src, from, target, land);
        } else land();
      },
    });
    const off = A.on('wants', paint);
    if (!A.reduced) {
      gsap.from(sec.querySelector('.wish__ask'), { y: 50, autoAlpha: 0, duration: 1.2, ease: 'expo.out', scrollTrigger: { trigger: sec.querySelector('.wish__ask'), start: 'top 88%', once: true }, clearProps: 'transform,opacity,visibility' });
      gsap.from(list.children, { y: 30, autoAlpha: 0, duration: 1, ease: 'expo.out', stagger: 0.06, scrollTrigger: { trigger: list, start: 'top 90%', once: true }, clearProps: 'transform,opacity,visibility' });
    }
    return off;
  }

  /* ---------------------------------------------------------------- current issues: swat a cover */
  function setupIssues(main) {
    const sec = main.querySelector('#issues'), float = sec.querySelector('#flies'), nEl = sec.querySelector('#issuesN');
    const tilesEl = sec.querySelector('#ctiles'), titleEl = sec.querySelector('#issuesTitle');
    const flies = new Map();   // album key -> { el, slot }
    let slots = [], shown = A.doc.albumCount();
    const phone = () => innerWidth < 760;
    const amp = (d) => (phone() ? [12, 26, 40] : [40, 90, 150])[d];
    const paintTiles = () => {
      tilesEl.innerHTML = A.doc.tiles(false).map(([tab, v, label]) => `<a class="ctile" href="#doctor-${tab}" ${v ? (tab === 'damaged' || tab === 'intake' ? 'data-hot' : '') : 'data-zero'}><b>${v}</b><span>${label}</span></a>`).join('');
    };
    paintTiles();
    function layout() {
      const W = sec.clientWidth, H = sec.clientHeight, ph = phone();
      const sizes = ph ? [58, 76, 96] : [96, 128, 170];
      const grow = (k, v) => ({ ...k, t: k.t - v, b: k.b + v });
      const keep = ph
        ? [grow(rel(sec.querySelector('#issuesText'), sec, 12), 46), grow(rel(tilesEl, sec, 10), 46), grow(rel(sec.querySelector('#issuesActs'), sec, 12), 46)]
        : [rel(sec.querySelector('#issuesFg'), sec, 28)];
      slots = scatter(W, H, keep, ph ? 12 : 22, sizes, 7, { edge: !ph });
      let i = 0;
      for (const f of [...flies.values()]) { if (i >= slots.length) { removeFly(f, false); continue; } f.slot = slots[i++]; place(f); }
    }
    function place(f) {
      const s = f.slot; if (!s) return;
      Object.assign(f.el.style, { left: s.x + 'px', top: s.y + 'px', zIndex: s.depth });
      f.el.dataset.depth = s.depth; f.el.style.setProperty('--sz', s.s + 'px');
    }
    function makeFly(key, idx) {
      const a = db.album[key], parts = A.doc.summaryParts(key);
      const el = document.createElement('div');
      el.className = 'fly';
      el.innerHTML = `<div class="fly__drift"><button class="fly__btn" type="button"><span class="sr-only">${esc(a.title)} by ${esc(a.artist)}: ${esc(parts[0] || 'needs a fix')}. Open quick fixes.</span>
        <span class="fly__art" aria-hidden="true">${A.doc.hasCover(key) ? A.coverImg(a) : '<span class="fly__blank">No cover</span>'}</span>
        ${A.doc.hasClean(key) ? '<span class="fly__badge fly__badge--clean" aria-hidden="true">✓</span>' : `<span class="fly__badge" aria-hidden="true">${A.doc.issuesFor(key).length}</span>`}</button></div>`;
      float.appendChild(el);
      const f = { el, key, slot: slots[idx % Math.max(1, slots.length)] };
      place(f);
      flies.set(key, f);
      if (!A.reduced) {
        const r = seeded(A.hash(key));
        const drift = el.querySelector('.fly__drift');
        f.tweens = [
          gsap.to(drift, { x: (r() - 0.5) * 28, y: (r() - 0.5) * 34, rotation: (r() - 0.5) * 7, duration: 4.5 + r() * 3.5, ease: 'sine.inOut', yoyo: true, repeat: -1, delay: -r() * 4 }),
          gsap.fromTo(el, { y: amp(f.slot?.depth ?? 1) }, { y: -amp(f.slot?.depth ?? 1), ease: 'none', scrollTrigger: { trigger: sec, start: 'top bottom', end: 'bottom top', scrub: true } }),
        ];
      }
      el.querySelector('.fly__btn').addEventListener('click', (e) => swat(f, e.currentTarget));
      return f;
    }
    function removeFly(f, animate) {
      flies.delete(f.key);
      const kill = () => { f.tweens?.forEach((t) => { t.scrollTrigger?.kill(); t.kill(); }); f.el.remove(); };
      if (!animate || A.reduced) { kill(); return; }
      gsap.to(f.el.querySelector('.fly__btn'), { scale: 0.3, rotation: 24, autoAlpha: 0, duration: 0.7, ease: 'power3.in', onComplete: kill });
    }
    function sync(animate = true) {
      const want = [...A.doc.byAlbum().keys()].filter((k) => !db.album[k]?.stub).slice(0, slots.length);
      for (const [k, f] of [...flies]) if (!want.includes(k)) removeFly(f, animate);
      const used = new Set([...flies.values()].map((f) => f.slot));
      want.forEach((k) => {
        if (flies.has(k)) {
          const f = flies.get(k), badge = f.el.querySelector('.fly__badge');
          const clean = A.doc.hasClean(k);
          badge.className = 'fly__badge' + (clean ? ' fly__badge--clean' : ''); badge.textContent = clean ? '✓' : A.doc.issuesFor(k).length;
          return;
        }
        const free = slots.findIndex((s) => !used.has(s));
        const f = makeFly(k, free < 0 ? flies.size : free); used.add(f.slot);
        if (animate && !A.reduced) gsap.from(f.el.querySelector('.fly__btn'), { scale: 0.4, autoAlpha: 0, duration: 0.9, ease: 'expo.out', clearProps: 'transform,opacity,visibility' });
      });
      const n = A.doc.albumCount();
      if (n !== shown) {
        const o = { v: shown }; shown = n;
        gsap.to(o, { v: n, duration: A.reduced ? 0.01 : 0.8, ease: 'power3.out', onUpdate: () => { nEl.textContent = Math.round(o.v); } });
      }
      titleEl.textContent = n === 1 ? 'album needs a fix' : n ? 'albums need a fix' : 'Nothing needs a fix. Nice.';
      paintTiles();
    }
    function swat(f, btn) {
      const a = db.album[f.key];
      const open = () => {
        const r = btn.getBoundingClientRect();
        const parts = A.doc.summaryParts(f.key);
        const p = A.pop(r.left + r.width / 2, r.bottom - 8, `<h3>${esc(a.title)}</h3><p>${esc(a.artist)} · ${esc(parts.join(' · '))}</p>
          <div class="pop__acts"><a class="btn" href="#doctor-album-${f.key}" data-go>Fix it</a><button class="btn btn--soft" type="button" data-fine>It’s fine</button>
          ${A.doc.hasClean(f.key) ? `<span style="justify-self:start">${A.doc.cleanPill(f.key)}</span>` : '<button class="btn btn--ghost" type="button" data-clean>Get a clean copy</button>'}</div>`);
        p.panel.onclick = (e) => {
          if (e.target.closest('[data-go]')) { p.close('go'); return; }
          if (e.target.closest('[data-fine]')) { p.close('fine'); A.doc.fine(f.key); }
          if (e.target.closest('[data-clean]')) { p.close('clean'); const r2 = A.doc.wantClean(f.key); A.toast(`Added a clean copy of ${a.title} to the wishlist`, { label: 'Undo', run: r2.undo }); }
        };
      };
      if (A.reduced) { open(); return; }
      gsap.timeline({ onComplete: open })
        .to(btn, { scaleX: 1.24, scaleY: 0.6, duration: 0.12, ease: 'power2.out' })
        .to(btn, { scaleX: 1, scaleY: 1, duration: 0.8, ease: 'expo.out', clearProps: 'transform' }, '>-0.02');
    }
    // build
    layout();
    sync(false);
    const ro = new ResizeObserver(() => { const w = sec.clientWidth; if (w !== ro.w) { ro.w = w; layout(); } });
    ro.w = sec.clientWidth; ro.observe(sec);
    const off = A.on('doctor', () => sync(true));
    const off2 = A.on('wants', () => sync(true));
    const off3 = A.on('fonts', layout);
    sec.querySelector('#issuesReport').onclick = () => A.openReport();
    if (!A.reduced) {
      gsap.from(sec.querySelector('#issuesText'), { y: 60, autoAlpha: 0, duration: 1.2, ease: 'expo.out', scrollTrigger: { trigger: sec, start: 'top 60%', once: true }, clearProps: 'transform,opacity,visibility' });
      ScrollTrigger.create({ trigger: tilesEl, start: 'top 88%', once: true, onEnter: () => gsap.from(tilesEl.children, { y: 30, autoAlpha: 0, duration: 1, ease: 'expo.out', stagger: 0.05, clearProps: 'transform,opacity,visibility' }) });
    }
    return () => { ro.disconnect(); off(); off2(); off3(); for (const f of flies.values()) f.tweens?.forEach((t) => t.kill()); };
  }

  /* ---------------------------------------------------------------- the people */
  function setupPeople(main) {
    const sec = main.querySelector('#people'), float = sec.querySelector('#faces');
    const input = sec.querySelector('#pQ'), res = sec.querySelector('#pRes'), field = sec.querySelector('#pField');
    const pick = db.whoList.slice(0, 18);
    let made = [];
    function layout() {
      float.innerHTML = '';
      made.forEach((m) => m.forEach((t) => { t.scrollTrigger?.kill(); t.kill(); }));
      made = [];
      const W = sec.clientWidth, H = sec.clientHeight, ph = innerWidth < 760;
      const sizes = ph ? [44, 56, 70] : [58, 80, 108];
      const v = ph ? 36 : 0;
      const keep = ph ? [rel(sec.querySelector('#peepsText'), sec, 12), rel(field, sec, 12), rel(sec.querySelector('#peepsMore'), sec, 8)] : [rel(sec.querySelector('#peepsFg'), sec, 36)];
      const sl = scatter(W, H, keep.map((k) => ({ ...k, t: k.t - v - 30, b: k.b + v + 10 })), ph ? 10 : 16, sizes.map((s) => s + (ph ? 40 : 30)), 31, { edge: !ph });
      sl.forEach((s, i) => {
        const w = pick[i]; if (!w) return;
        const el = document.createElement('div');
        el.className = 'pf'; el.dataset.depth = s.depth;
        Object.assign(el.style, { left: s.x + 'px', top: s.y + 'px' });
        el.innerHTML = `<div class="pf__drift"><a href="#person-${w.id}"><span class="sr-only">${esc(w.name)}, ${esc(w.role)}</span>${A.face(w, '', s.s - (ph ? 40 : 30))}<span class="pf__name" aria-hidden="true">${esc(w.name)}</span></a></div>`;
        float.appendChild(el);
        if (!A.reduced) {
          const r = seeded(A.hash(w.id));
          made.push([
            gsap.to(el.querySelector('.pf__drift'), { x: (r() - 0.5) * 30, y: (r() - 0.5) * 30, duration: 5 + r() * 4, ease: 'sine.inOut', yoyo: true, repeat: -1, delay: -r() * 5 }),
            gsap.fromTo(el, { y: (ph ? [10, 22, 34] : [30, 70, 120])[s.depth] }, { y: -(ph ? [10, 22, 34] : [30, 70, 120])[s.depth], ease: 'none', scrollTrigger: { trigger: sec, start: 'top bottom', end: 'bottom top', scrub: true } }),
          ]);
        }
      });
    }
    layout();
    const ro = new ResizeObserver(() => { const w = sec.clientWidth; if (w !== ro.w) { ro.w = w; layout(); } });
    ro.w = sec.clientWidth; ro.observe(sec);
    const offFonts = A.on('fonts', layout);
    input.addEventListener('input', () => {
      const q = A.fold(input.value.trim());
      field.classList.toggle('typing', !!q);
      if (!q) { res.innerHTML = ''; return; }
      const hits = db.whoList.filter((w) => A.fold(w.name).includes(q)).slice(0, 6);
      res.innerHTML = `<div class="mb">${hits.length ? hits.map((w) => `<a class="srow" href="#person-${w.id}">${A.face(w, 'srow__face')}<span class="srow__t"><b>${esc(w.name)}</b><span>${esc(w.role)} · ${w.albums.length} ${w.albums.length === 1 ? 'album' : 'albums'} · ${w.tracks} songs</span></span></a>`).join('') : `<p class="srow__none">Nobody by that name in the credits.</p>`}</div>`;
    });
    input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { const a = res.querySelector('a'); if (a) { e.preventDefault(); location.hash = a.getAttribute('href'); } } });
    if (!A.reduced) gsap.from(sec.querySelector('#peepsText'), { y: 60, autoAlpha: 0, duration: 1.2, ease: 'expo.out', scrollTrigger: { trigger: sec, start: 'top 60%', once: true }, clearProps: 'transform,opacity,visibility' });
    return () => { ro.disconnect(); offFonts(); made.forEach((m) => m.forEach((t) => t.kill())); };
  }

  /* ---------------------------------------------------------------- listening */
  function historyTiles(cal) {
    const [a, b] = A.listenRange(S.now - 365 * DAY, S.now + 1);
    const hours = new Array(24).fill(0), wd = new Array(7).fill(0), art = new Map();
    for (let i = a; i < b; i++) { const d = new Date(L.ts[i] * 1000); hours[d.getHours()]++; wd[d.getDay()]++; const ar = A.listenArtist(i); art.set(ar, (art.get(ar) || 0) + 1); }
    const h = hours.indexOf(Math.max(...hours)), day = wd.indexOf(Math.max(...wd));
    let streak = 0, run = 0; for (const d of cal.days) { if (d.future) break; run = d.n ? run + 1 : 0; streak = Math.max(streak, run); }
    const topA = [...art].sort((x, y) => y[1] - x[1])[0];
    const hh = h % 12 === 0 ? 12 : h % 12;
    return [[`${hh} ${h < 12 ? 'am' : 'pm'}`, 'Busiest hour of the day'], [['Sundays', 'Mondays', 'Tuesdays', 'Wednesdays', 'Thursdays', 'Fridays', 'Saturdays'][day], 'Your biggest day of the week'],
      [`${streak} days`, 'Longest run of days with music'], [esc(topA?.[0] || '—'), `Most played this year, ${A.fmtN(topA?.[1] || 0)} listens`]];
  }
  A.historyTiles = historyTiles;   // the home page (lab.js) shows the same four
  function setupHistory(main, cal) {
    const sec = main.querySelector('#listening'), box = sec.querySelector('#cal');
    box.scrollLeft = box.scrollWidth;
    const off = A.bindCalTips(box, cal.days);
    if (!A.reduced) {
      const cells = box.querySelectorAll('.cal__grid i');
      gsap.set(cells, { autoAlpha: 0 });
      ScrollTrigger.create({ trigger: box, start: 'top 85%', once: true, onEnter: () => gsap.to(cells, { autoAlpha: 1, duration: 0.5, ease: 'power2.out', stagger: { each: 0.0016 }, clearProps: 'opacity,visibility' }) });
    }
    return off;
  }

  /* ---------------------------------------------------------------- dawn */
  function setupDawn(main) {
    const day = main.querySelector('#dawnDay');
    main.querySelector('#rebuild').onclick = () => {
      if (!A.live) { A.toast('Rebuilding the map. It takes about a minute on the NAS.'); return; }
      fetch('api/rebuild', { method: 'POST', credentials: 'same-origin' }).then((r) => A.toast(r.status === 409 ? 'Atlas is already rebuilding.' : r.ok ? 'Rebuilding. Reload the page when it’s done (a minute or two).' : `Atlas answered ${r.status}`), (e) => A.fail(e));
    };
    const st = ScrollTrigger.create({ trigger: day, start: 'top 45%', onEnter: () => A.setTheme('morning'), onLeaveBack: () => A.setTheme('midnight') });
    return () => st.kill();
  }

  /* ---------------------------------------------------------------- the page */
  // The home before js/lab.js took its place: kept at #home-old until Joey says it can go.
  A.pages.home = {
    theme: 'midnight',
    title: 'The previous home',
    needs: 'listens',
    render(main) {
      const t = db.totals(), top = A.topThisWeek(), cal = A.calendar();
      main.innerHTML = skyHTML(t, top) + wishHTML() + issuesHTML() + peopleHTML() + histHTML(cal, historyTiles(cal)) + dawnHTML();
      const offs = [setupSky(main), setupWish(main), setupIssues(main), setupPeople(main), setupHistory(main, cal), setupDawn(main)];
      return () => offs.forEach((f) => f && f());
    },
  };
})();
