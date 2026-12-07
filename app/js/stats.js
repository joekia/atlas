'use strict';
/* Stats (sky, a pale morning): the whole listening history, for any stretch of time. */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc, L = S.listens;
  const DAY = 86400;
  const PERIODS = [['28', '4 weeks', 28], ['182', '6 months', 182], ['365', 'This year', 365], ['all', 'All time', 0]];
  let period = '365';
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  const firstHeard = new Map();
  // Worked out once, the first time Stats opens: each listen's artist and local hour (a big history has 100,000+
  // listens). Not at load: on the NAS the listens come in after the library (real.js), and only Stats needs this.
  let NL = -1, who = [], hourOf = new Uint8Array(0);
  function prep() {
    if (NL === L.ts.length) return;
    NL = L.ts.length; who = new Array(NL); hourOf = new Uint8Array(NL); firstHeard.clear();
    for (let i = 0; i < NL; i++) {
      const a = (who[i] = A.listenArtist(i));
      if (!firstHeard.has(a)) firstHeard.set(a, L.ts[i]);
    }
    let day = -1, base = 0;
    for (let i = 0; i < NL; i++) {
      const d = Math.floor(L.ts[i] / 3600);   // one Date per hour of listening, not per listen
      if (d !== day) { day = d; base = new Date(L.ts[i] * 1000).getHours(); }
      hourOf[i] = base;
    }
  }
  const byName = new Map(S.artists.map((x) => [x.name, x.id]));
  const artistId = (name) => byName.get(name);

  function compute(days) {
    prep();
    const from = days ? S.now - days * DAY : L.ts[0], to = S.now + 1;
    const [a, b] = A.listenRange(from, to);
    const art = new Map(), song = new Map(), alb = new Map(), hours = new Array(24).fill(0), famN = new Array(9).fill(0), famIn = new Array(9).fill(0);
    let nIn = 0;
    let secs = 0;
    for (let i = a; i < b; i++) {
      const ti = L.ti[i], ar = who[i];
      hours[hourOf[i]]++;
      art.set(ar, (art.get(ar) || 0) + 1);
      if (ti >= 0) {
        const t = db.tracks[ti];
        secs += t.len; famN[t.fam]++; famIn[t.fam]++; nIn++;
        song.set(ti, (song.get(ti) || 0) + 1);
        alb.set(t.album, (alb.get(t.album) || 0) + 1);
      } else {
        secs += 220; famN[8]++;
        song.set(-1 - L.to[i], (song.get(-1 - L.to[i]) || 0) + 1);
      }
    }
    const newArtists = [...art.keys()].filter((n) => firstHeard.get(n) >= from).sort((x, y) => firstHeard.get(y) - firstHeard.get(x));
    return { from, to, n: b - a, secs, art: [...art].sort((x, y) => y[1] - x[1]), song: [...song].sort((x, y) => y[1] - x[1]), alb: [...alb].sort((x, y) => y[1] - x[1]), hours, famN, famIn, nIn, newArtists };
  }
  function months(n) {
    const out = [], end = new Date(S.now * 1000);
    for (let k = n - 1; k >= 0; k--) {
      const s = new Date(end.getFullYear(), end.getMonth() - k, 1), e = new Date(end.getFullYear(), end.getMonth() - k + 1, 1);
      const [a, b] = A.listenRange(s / 1000, e / 1000), fam = new Array(9).fill(0);
      let tot = 0; const newA = new Set();
      const since = s / 1000;
      // genre shares count songs in the library only: a song you haven't got has no genre here
      for (let i = a; i < b; i++) { const ti = L.ti[i]; if (ti >= 0) { fam[db.tracks[ti].fam]++; tot++; } const ar = who[i]; if (firstHeard.get(ar) >= since) newA.add(ar); }
      out.push({ label: A.MONTHS[s.getMonth()], year: s.getFullYear(), fam, tot, newA: newA.size });
    }
    return out;
  }

  function songRow(key, n, i, max) {
    if (key >= 0) {
      const t = db.tracks[key], a = db.album[t.album];
      return `<li><span class="bars__n">${i + 1}</span><a class="bars__b" href="#album-${a.key}" style="--w:${(n / max) * 100}%;--c:${db.fam(t.fam)[1]}">${A.art(a, 'cov')}<span>${esc(t.title)} <small>· ${esc(t.artist)}</small></span></a><span class="bars__v">${n}</span></li>`;
    }
    const o = L.outside[-1 - key];
    return `<li><span class="bars__n">${i + 1}</span><a class="bars__b" href="#wishlist" style="--w:${(n / max) * 100}%;--c:#8A929C" title="Not in the library"><img class="cov" alt="" src="${A.wantCover({ artist: o.artist, title: o.album || o.title })}"><span>${esc(o.title)} <small>· ${esc(o.artist)} · not in the library</small></span></a><span class="bars__v">${n}</span></li>`;
  }
  function artistRow([name, n], i, max) {
    const id = artistId(name), w = id ? db.who[id] : { name, kind: 'person', family: 'artist' };
    const fam = id ? db.fam(db.artist[id].fam)[1] : '#8A929C';
    return `<li><span class="bars__n">${i + 1}</span><a class="bars__b" href="${id ? '#person-' + id : '#wishlist'}" style="--w:${(n / max) * 100}%;--c:${fam}">${A.face(w)}<span>${esc(name)}${id ? '' : ' <small>· not in the library</small>'}</span></a><span class="bars__v">${A.fmtN(n)}</span></li>`;
  }
  function driftSVG(ms) {
    const W = 720, H = 240, pad = 28, bw = (W - pad) / ms.length;
    let g = '';
    ms.forEach((m, i) => {
      let y = H - 22;
      const tot = Math.max(1, m.tot);
      m.fam.forEach((v, f) => {
        if (!v) return;
        const h = (v / tot) * (H - 40);
        g += `<rect x="${pad + i * bw + 3}" y="${(y - h).toFixed(1)}" width="${(bw - 6).toFixed(1)}" height="${Math.max(0, h - 1.5).toFixed(1)}" rx="5" fill="${db.fam(f)[1]}"><title>${m.label} ${m.year}: ${db.fam(f)[0]} ${Math.round((v / tot) * 100)}%</title></rect>`;
        y -= h;
      });
      g += `<text x="${pad + i * bw + bw / 2}" y="${H - 4}" text-anchor="middle">${m.label}</text>`;
    });
    return `<svg class="chart" viewBox="0 0 ${W} ${H}" role="img" aria-label="Share of listens by genre family, month by month"><text x="0" y="16">100%</text><text x="0" y="${H - 24}">0</text>${g}</svg>`;
  }

  A.pages.stats = {
    theme: 'morning', title: 'Stats', needs: 'listens',
    render(main) {
      main.innerHTML = `<div class="page wrap">
        <header class="phead"><div>${A.hour()}<h1>Stats</h1><p class="phead__sub">Every listen since ${new Date(L.ts[0] * 1000).toLocaleDateString('en-US', { month: 'long', year: 'numeric' })}, counted on the NAS. ${A.fmtN(L.ts.length)} so far.</p></div>
          <div class="seg" role="group" aria-label="Period" id="per">${PERIODS.map(([k, l]) => `<button type="button" data-p="${k}" aria-pressed="${k === period}">${l}</button>`).join('')}</div></header>
        <div id="sbody"></div></div>`;
      const body = main.querySelector('#sbody');
      let offTips = null;
      const paint = () => {
        const days = PERIODS.find((p) => p[0] === period)[2];
        const c = compute(days), ms = months(days && days < 182 ? 6 : 12);
        const maxA = c.art[0]?.[1] || 1, maxS = c.song[0]?.[1] || 1, maxH = Math.max(...c.hours), peak = c.hours.indexOf(maxH);
        const libFam = new Array(9).fill(0); db.tracks.forEach((t) => libFam[t.fam]++);
        const famRows = db.families.map(([n, col], f) => [n, col, libFam[f] / Math.max(1, db.tracks.length), c.famIn[f] / Math.max(1, c.nIn)]).filter((r) => r[2] >= 0.005 || r[3] >= 0.005).sort((x, y) => y[3] - x[3] || y[2] - x[2]);
        const famMax = Math.max(0.01, ...famRows.map((r) => Math.max(r[2], r[3])));
        const outside = c.n ? (c.n - c.nIn) / c.n : 0;
        const cal = A.calendar();
        const hh = (h) => (h % 12 === 0 ? 12 : h % 12) + (h < 12 ? ' am' : ' pm');
        body.innerHTML = `
          <div class="shero"><div><b>${A.fmtN(c.n)}</b><span>listens</span></div><div><b>${A.fmtN(Math.round(c.secs / 3600))}</b><span>hours of music</span></div>
            <div><b>${A.fmtN(c.art.length)}</b><span>artists</span></div><div><b>${A.fmtN(c.newArtists.length)}</b><span>new to you</span></div></div>
          <div class="grid2 sec">
            <section class="card"><div class="sec__head"><h2 class="m" style="font-size:2rem">Top artists</h2></div><ol class="bars" role="list">${c.art.slice(0, 10).map((r, i) => artistRow(r, i, maxA)).join('')}</ol></section>
            <section class="card"><div class="sec__head"><h2 class="m" style="font-size:2rem">Top songs</h2></div><ol class="bars" role="list">${c.song.slice(0, 10).map(([k, n], i) => songRow(k, n, i, maxS)).join('')}</ol></section></div>
          <section class="sec"><div class="sec__head"><h2>Top albums</h2></div><div class="covrow">${c.alb.slice(0, 10).map(([k, n]) => A.acard(db.album[k], `${esc(db.album[k].artist)} · ${plural(n, 'listen')}`)).join('')}</div></section>
          <section class="sec"><div class="sec__head"><h2>Every day</h2><p>${A.fmtN(cal.total)} listens in the last year.</p></div><div class="cal" id="scal" tabindex="0" role="group" aria-label="Listening calendar">${cal.html}</div>
            <div class="cal__legend" aria-hidden="true">Fewer <i style="background:var(--heat0)"></i><i style="background:var(--heat1)"></i><i style="background:var(--heat2)"></i><i style="background:var(--heat3)"></i><i style="background:var(--heat4)"></i> More</div></section>
          <div class="grid2 sec">
            <section class="card"><div class="sec__head"><h2 class="m" style="font-size:2rem">When you listen</h2><p>Busiest at ${hh(peak)}</p></div>
              <div class="clock"><div class="clock__bars" role="img" aria-label="Listens by hour of the day, busiest at ${hh(peak)}">${c.hours.map((v, h) => `<i class="${h === peak ? 'peak' : ''}" style="height:${(v / maxH) * 100}%" title="${hh(h)}: ${plural(v, 'listen')}"></i>`).join('')}</div>
              <div class="clock__ax" aria-hidden="true">${c.hours.map((_, h) => `<span>${h % 6 === 0 ? hh(h).replace(' ', '') : ''}</span>`).join('')}</div></div></section>
            <section class="card"><div class="sec__head"><h2 class="m" style="font-size:2rem">What you own and what you play</h2></div>
              <div class="versus">${famRows.map(([n, col, own, play]) => `<div class="versus__row"><span>${esc(n)}</span><div class="versus__bars" style="--c:${col}" title="${Math.round(play * 100)}% of listens, ${Math.round(own * 100)}% of the library"><i style="width:${Math.max(1.5, (play / famMax) * 100)}%"></i><i style="width:${Math.max(1.5, (own / famMax) * 100)}%"></i></div><b class="versus__pct">${Math.round(play * 100)}%<small>${Math.round(own * 100)}%</small></b></div>`).join('')}
              <p class="small muted">Solid: share of your listens to songs in the library. Faint: share of the library.${outside >= 0.01 ? ` ${Math.round(outside * 100)}% of your listens in this stretch were songs that aren’t in the library, so they’re left out here.` : ''}</p></div></section></div>
          <section class="sec card"><div class="sec__head"><h2 class="m" style="font-size:2rem">How your taste drifts</h2><p>Share of listens to songs in your library, by genre, month by month.</p></div>
            <div class="drift">${driftSVG(ms)}<div class="drift__legend">${db.families.map(([n, col], f) => (ms.some((m) => m.fam[f]) ? `<span><i style="--c:${col}"></i>${esc(n)}</span>` : '')).join('')}</div></div></section>
          <section class="sec"><div class="sec__head"><h2>New to you</h2><p>Artists you first played in this stretch.</p></div>
            ${c.newArtists.length ? `<div class="withlist">${c.newArtists.slice(0, 12).map((n) => { const id = artistId(n), w = id ? db.who[id] : { name: n, kind: 'person', family: 'artist' }; return `<a class="credit" href="${id ? '#person-' + id : '#wishlist'}">${A.face(w)}<span><b>${esc(n)}</b><span>First played ${A.when(firstHeard.get(n))}</span></span></a>`; }).join('')}</div>` : '<div class="empty"><b>Nobody new</b><span>Every artist here you’d played before.</span></div>'}</section>`;
        const box = body.querySelector('#scal'); box.scrollLeft = box.scrollWidth;
        offTips?.(); offTips = A.bindCalTips(box, cal.days);
        if (!A.reduced) {
          gsap.from(body.querySelectorAll('.bars__b'), { '--w': '0%', duration: 1.2, ease: 'expo.out', stagger: 0.03 });
          gsap.from(body.querySelectorAll('.clock__bars i'), { scaleY: 0, transformOrigin: '50% 100%', duration: 1, ease: 'expo.out', stagger: 0.02, clearProps: 'transform' });
        }
      };
      paint();
      main.querySelector('#per').onclick = (e) => {
        const b = e.target.closest('[data-p]'); if (!b) return;
        period = b.dataset.p; main.querySelectorAll('[data-p]').forEach((x) => x.setAttribute('aria-pressed', String(x === b))); paint();
      };
      return () => offTips?.();
    },
  };
})();
