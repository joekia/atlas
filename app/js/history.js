'use strict';
/* History: every listen, newest first, by day and by listening session, with a search that reads dates and times as
   well as names. All of it is worked out in the browser from the listens the app already has (real.js). */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc, L = S.listens;

  /* ---------------------------------------------------------------- reading a search (tests/history_search.js) */
  const MONTH_NAMES = ['january', 'february', 'march', 'april', 'may', 'june', 'july', 'august', 'september', 'october', 'november', 'december'];
  const DAY_NAMES = ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'];
  const cap = (s) => s[0].toUpperCase() + s.slice(1);
  const MON = MONTH_NAMES.map((n) => cap(n.slice(0, 3)));
  const clockText = (min) => { const h = Math.floor(min / 60) % 24, m = min % 60; return `${h % 12 || 12}${m ? ':' + String(m).padStart(2, '0') : ''} ${h < 12 ? 'AM' : 'PM'}`; };
  /* What a search asks for. `now` is the time in seconds, `years` the first and last year there are listens for (a
     bare "2024" is a year only inside them, so "1979" stays a song), `fold` makes text comparable.
       words  every one has to be in the song's title, artist or album ("in quotes" is always words)
       from, to   seconds: "dec 9 2024", "2024-12", "yesterday", "last week", "since june 2024", "dec 1 to dec 9"
       every  [{m, d, wd}]: "december" (every year), "dec 9" (every year), "friday" (every week)
       times  [[[from, to], …]] in minutes of the day, one list per time asked for: "9pm" is that hour, "9:30pm" ten
              minutes either side, "9pm to 11pm", "after 9pm"; a window may run past midnight
       read   [{label, a, b}]: each date or time it understood, and where in the text, for the page to show */
  function readQuery(q, now, years, fold) {
    const toks = [];
    for (const m of q.matchAll(/"([^"]*)"?|[^\s",]+/g)) toks.push({ s: m[0], word: m[1] === undefined ? null : m[1], a: m.index, b: m.index + m[0].length });
    const T = (i) => (toks[i] && toks[i].word === null ? toks[i].s.toLowerCase() : '');
    const at0 = new Date(now * 1000); at0.setHours(0, 0, 0, 0);
    const Y = at0.getFullYear(), M = at0.getMonth(), D = at0.getDate();
    const sec = (y, m, d) => new Date(y, m, d).getTime() / 1000;
    const real = (y, m, d) => { const x = new Date(y, m, d); return x.getMonth() === m && x.getDate() === d; };
    const short = (y, m, d) => { const x = new Date(y, m, d); return `${MON[x.getMonth()]} ${x.getDate()}`; };
    const oneDay = (y, m, d, pre = '') => ({ kind: 'date', from: sec(y, m, d), to: sec(y, m, d + 1), label: pre + `${short(y, m, d)}, ${new Date(y, m, d).getFullYear()}` });
    const oneMonth = (y, m, pre = '') => ({ kind: 'date', from: sec(y, m, 1), to: sec(y, m + 1, 1), label: pre + `${cap(MONTH_NAMES[(m + 12) % 12])} ${new Date(y, m, 1).getFullYear()}` });
    const oneYear = (y, pre = '') => ({ kind: 'date', from: sec(y, 0, 1), to: sec(y + 1, 0, 1), label: pre + y });
    const monthOf = (s, whole) => MONTH_NAMES.findIndex((n) => n === s || (!whole && (n.slice(0, 3) === s || (s === 'sept' && n === 'september'))));
    const dayOf = (s) => { const m = /^(\d{1,2})(?:st|nd|rd|th)?$/.exec(s); return m && +m[1] >= 1 && +m[1] <= 31 ? +m[1] : 0; };
    const yearOf = (s) => (/^(?:19|20)\d\d$/.test(s) ? +s : 0);
    function dateAt(i) {
      const s = T(i), s1 = T(i + 1), s2 = T(i + 2);
      let m;
      if ((m = /^(\d{4})-(\d{1,2})(?:-(\d{1,2}))?$/.exec(s))) {                                   // 2024-12-09, 2024-12
        const y = +m[1], mo = +m[2] - 1;
        if (mo < 0 || mo > 11 || (m[3] && !real(y, mo, +m[3]))) return null;
        return { n: 1, ...(m[3] ? oneDay(y, mo, +m[3]) : oneMonth(y, mo)) };
      }
      if ((m = /^(\d{1,2})\/(\d{1,2})(?:\/(\d{4}|\d{2}))?$/.exec(s))) {                           // 12/9, 12/9/2024: month first
        const mo = +m[1] - 1, d = +m[2], y = m[3] ? (m[3].length === 2 ? 2000 + +m[3] : +m[3]) : 0;
        if (mo < 0 || mo > 11 || !real(y || 2024, mo, d)) return null;
        return { n: 1, ...(y ? oneDay(y, mo, d) : { kind: 'date', every: { m: mo, d }, label: `${MON[mo]} ${d}, every year` }) };
      }
      if (s === 'today') return { n: 1, ...oneDay(Y, M, D, 'Today · ') };
      if (s === 'yesterday') return { n: 1, ...oneDay(Y, M, D - 1, 'Yesterday · ') };
      if (s === 'last' || s === 'this') {
        const k = s === 'last' ? -1 : 0, pre = cap(s) + ' ' + s1 + ' · ', wd = DAY_NAMES.indexOf(s1);
        if (s1 === 'week') {                                                                       // Sunday to Saturday, as on the calendar
          const d0 = D - at0.getDay() + k * 7;
          return { n: 2, kind: 'date', from: sec(Y, M, d0), to: sec(Y, M, d0 + 7), label: `${pre}${short(Y, M, d0)} – ${short(Y, M, d0 + 6)}` };
        }
        if (s1 === 'month') return { n: 2, ...oneMonth(Y, M + k, pre) };
        if (s1 === 'year') return { n: 2, ...oneYear(Y + k, pre) };
        if (k && wd >= 0) return { n: 2, ...oneDay(Y, M, D - (((at0.getDay() - wd + 6) % 7) + 1), pre) };   // the last one before today
        return null;
      }
      const mo = monthOf(s, false);
      if (mo >= 0) {                                                                               // dec 9 2024, dec 9, dec 2024, december
        const d = dayOf(s1);
        if (d && real(2024, mo, d)) {
          const y = yearOf(s2);
          return y && real(y, mo, d) ? { n: 3, ...oneDay(y, mo, d) } : { n: 2, kind: 'date', every: { m: mo, d }, label: `${MON[mo]} ${d}, every year` };
        }
        if (yearOf(s1)) return { n: 2, ...oneMonth(yearOf(s1), mo) };
        return monthOf(s, true) >= 0 ? { n: 1, kind: 'date', every: { m: mo }, label: `${cap(MONTH_NAMES[mo])}, every year` } : null;
      }
      const d0 = dayOf(s), mo1 = d0 ? monthOf(s1, false) : -1;
      if (mo1 >= 0 && real(2024, mo1, d0)) {                                                       // 9 dec, 9 dec 2024
        const y = yearOf(s2);
        return y && real(y, mo1, d0) ? { n: 3, ...oneDay(y, mo1, d0) } : { n: 2, kind: 'date', every: { m: mo1, d: d0 }, label: `${MON[mo1]} ${d0}, every year` };
      }
      if (DAY_NAMES.includes(s)) return { n: 1, kind: 'date', every: { wd: DAY_NAMES.indexOf(s) }, label: cap(s) + 's' };
      const y = yearOf(s);
      return y >= years[0] && y <= years[1] ? { n: 1, ...oneYear(y) } : null;
    }
    // '9', '9:30', '21:30' with 'am', 'pm' or nothing -> { at: minutes of the day, hour: it names a whole hour, either: am or pm }
    const clock = (s, ap) => {
      const m = /^(\d{1,2})(?::(\d{2}))?$/.exec(s);
      if (!m || +(m[2] || 0) > 59) return null;
      let h = +m[1];
      if (ap) { if (h < 1 || h > 12) return null; h = (h % 12) + (ap === 'pm' ? 12 : 0); }
      else if (!m[2] || h > 23) return null;                                                       // a bare number is not a time
      return { at: h * 60 + +(m[2] || 0), hour: !m[2], either: !ap && h >= 1 && h <= 12 };
    };
    const point = (c) => {
      if (c.hour) return { kind: 'time', at: c.at, win: [[c.at, (c.at + 60) % 1440]], label: `${clockText(c.at)} – ${clockText(c.at + 60)}` };
      const w = (x) => [(x + 1430) % 1440, (x + 11) % 1440];
      return c.either ? { kind: 'time', at: c.at, win: [w(c.at), w((c.at + 720) % 1440)], label: `Around ${clockText(c.at).replace(/ [AP]M$/, '')}, AM or PM` }
        : { kind: 'time', at: c.at, win: [w(c.at)], label: `Around ${clockText(c.at)}` };
    };
    const stretch = (a, b) => ({ kind: 'time', win: [[a, b]], label: `${clockText(a)} – ${clockText(b)}` });
    function timeAt(i) {
      const s = T(i), s1 = T(i + 1);
      let m = /^(\d{1,2}(?::\d{2})?)(am|pm)?[-–](\d{1,2}(?::\d{2})?)(am|pm)?$/.exec(s);          // 9-11pm, 21:00-23:30
      if (m && (m[4] || (m[1].includes(':') && m[3].includes(':')))) {
        const a = clock(m[1], m[2] || m[4] || ''), b = clock(m[3], m[4] || '');
        if (a && b) return { n: 1, ...stretch(a.at, b.at) };
      }
      if ((m = /^(\d{1,2}(?::\d{2})?)(am|pm)$/.exec(s))) { const c = clock(m[1], m[2]); return c && { n: 1, ...point(c) }; }
      if (s1 === 'am' || s1 === 'pm') { const c = clock(s, s1); if (c) return { n: 2, ...point(c) }; }
      const c = clock(s, '');
      return c && { n: 1, ...point(c) };
    }
    const items = [];
    for (let i = 0; i < toks.length;) {
      const tk = toks[i], hit = tk.word === null ? dateAt(i) || timeAt(i) : null;
      if (hit) { items.push({ ...hit, a: tk.a, b: toks[i + hit.n - 1].b }); i += hit.n; }
      else { items.push({ kind: 'word', s: tk.word === null ? tk.s : tk.word, quoted: tk.word !== null, a: tk.a, b: tk.b }); i++; }
    }
    // A date with no year ("dec 9", "december") in a year, and as its latest one that isn't after today ("since dec 1").
    const dated = (x) => x.from !== undefined && x.to !== undefined, yearless = (x) => !!x.every && x.every.m !== undefined;
    const inYear = (x, y) => (x.every.d ? oneDay(y, x.every.m, x.every.d) : oneMonth(y, x.every.m));
    const yearIs = (x) => new Date(x.from * 1000).getFullYear();
    const pin = (x) => (dated(x) ? x : yearless(x) ? inYear(x, Y - (sec(Y, x.every.m, x.every.d || 1) > sec(Y, M, D) ? 1 : 0)) : null);
    // "dec 1 to dec 9", "nov 2024 to jan", "2024-01-01 to 2024-03-01": a side with no year takes it from the other
    function between(a, b) {
      if (!(dated(a) || yearless(a)) || !(dated(b) || yearless(b))) return null;
      let p = dated(a) ? a : dated(b) ? inYear(a, yearIs(b)) : pin(a);
      if (!dated(a) && dated(b) && p.from >= b.to) p = inYear(a, yearIs(b) - 1);
      let n = dated(b) ? b : inYear(b, yearIs(p));
      if (n.to <= p.from) n = dated(b) ? null : inYear(b, yearIs(p) + 1);
      return n && { kind: 'date', from: p.from, to: n.to, label: `${p.label} – ${n.label}` };
    }
    const out = [];
    for (let k = 0; k < items.length; k++) {
      const it = items[k], nx = items[k + 1], pv = out[out.length - 1];
      const w = it.kind === 'word' && !it.quoted ? it.s.toLowerCase() : '', timed = nx && nx.kind !== 'word';
      if (timed && /^(on|at|in|around|from)$/.test(w)) continue;                                   // "on dec 9", "at 9pm"
      if (timed && /^(since|after|before|until)$/.test(w)) {
        const early = w === 'before' || w === 'until', p = nx.kind === 'date' ? pin(nx) : nx;
        if (p && nx.kind === 'date') {
          out.push({ kind: 'date', a: it.a, b: nx.b, label: `${cap(w)} ${p.label}`, ...(early ? { to: w === 'until' ? p.to : p.from } : { from: w === 'after' ? p.to : p.from }) });
          k++; continue;
        }
        if (p && p.at !== undefined) { out.push({ ...(early ? stretch(0, p.at) : stretch(p.at, 0)), a: it.a, b: nx.b, label: `${cap(early ? 'before' : 'after')} ${clockText(p.at)}` }); k++; continue; }
      }
      if (/^(to|through|-|–)$/.test(w) && pv && nx && nx.kind !== 'word' && !pv.joined) {
        // "9 to 11pm": the first hour is in the same half of the day
        const h = pv.kind === 'word' && !pv.quoted && nx.at !== undefined && /^(?:[1-9]|1[0-2])$/.test(pv.s) ? (+pv.s % 12) * 60 + (nx.at >= 720 ? 720 : 0) : -1;
        const both = h >= 0 ? stretch(h, nx.at) : pv.kind !== nx.kind ? null : pv.kind === 'date' ? between(pv, nx) : pv.at !== undefined && nx.at !== undefined ? stretch(pv.at, nx.at) : null;
        if (both) { out[out.length - 1] = { ...both, a: pv.a, b: nx.b, joined: 1 }; k++; continue; }
      }
      out.push(it);
    }
    const f = { words: [], from: -Infinity, to: Infinity, every: [], times: [], read: [] };
    for (const it of out) {
      if (it.kind === 'word') { const w = fold(it.s).trim(); if (w) f.words.push(w); continue; }
      f.read.push({ label: it.label, a: it.a, b: it.b });
      if (it.kind === 'time') f.times.push(it.win);
      else if (it.every) f.every.push(it.every);
      else { if (it.from !== undefined) f.from = Math.max(f.from, it.from); if (it.to !== undefined) f.to = Math.min(f.to, it.to); }
    }
    return f;
  }
  /* Listening sessions: a new one starts after half an hour of silence, counted from the end of one song to the start
     of the next. ts are the listens' start times, oldest first; lenOf(i) a listen's length in seconds.
     Session s holds listens first[s] to first[s + 1] - 1, and of[i] is the session listen i is in. */
  const SILENCE = 30 * 60;
  function sessionsOf(ts, lenOf) {
    const of = new Int32Array(ts.length), first = [];
    for (let i = 0; i < ts.length; i++) {
      if (!i || ts[i] - ts[i - 1] > lenOf(i - 1) + SILENCE) first.push(i);
      of[i] = first.length - 1;
    }
    return { of, first };
  }
  /* ---------------------------------------------------------------- end of reading a search */

  const SVG_FIND = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>';
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  const lenOf = (i) => (L.ti[i] >= 0 && db.tracks[L.ti[i]].len) || 220;      // a song that isn't in the library: about the usual length
  const timeOf = (d) => `${d.getHours() % 12 || 12}:${String(d.getMinutes()).padStart(2, '0')} ${d.getHours() < 12 ? 'AM' : 'PM'}`;
  const lasted = (secs) => { const m = Math.max(1, Math.round(secs / 60)); return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ''}`; };
  const dayNo = (d) => d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate();

  // Worked out once per set of listens: the sessions, how often each song was played, and (for a search that asks for
  // "fridays" or "9pm") each listen's month, day, weekday and minute in this browser's time zone.
  let K = null;
  function know() {
    const n = L.ts.length;
    if (K && K.n === n) return K;
    const ses = sessionsOf(L.ts, lenOf), inLib = new Int32Array(db.tracks.length), out = new Int32Array(L.outside.length);
    for (let i = 0; i < n; i++) { if (L.ti[i] >= 0) inLib[L.ti[i]]++; else out[L.to[i]]++; }
    return (K = { n, of: ses.of, first: ses.first, inLib, out, text: null, when: null });
  }
  const endOf = (s) => (s + 1 < K.first.length ? K.first[s + 1] : K.n);
  function texts() {      // what a word is looked for in, per song: its title, artist and album, and their English names
    if (K.text) return K.text;
    const lib = db.tracks.map((t) => { const a = db.album[t.album]; return A.fold([t.title, t.en, t.artist, db.artist[t.artistId]?.en, a.title, a.en, a.artist].filter(Boolean).join(' \n ')); });
    return (K.text = { lib, out: L.outside.map((o) => A.fold(`${o.title} \n ${o.artist} \n ${o.album || ''}`)) });
  }
  function whens() {
    if (K.when) return K.when;
    const md = new Uint16Array(K.n), min = new Uint16Array(K.n), d = new Date();
    for (let i = 0; i < K.n; i++) { d.setTime(L.ts[i] * 1000); md[i] = (d.getMonth() << 8) | (d.getDate() << 3) | d.getDay(); min[i] = d.getHours() * 60 + d.getMinutes(); }
    return (K.when = { md, min });
  }
  // The listens a search asks for, oldest first (null: all of them).
  function find(f) {
    if (!f.words.length && !f.read.length) return null;
    const [a, b] = A.listenRange(f.from, f.to);
    let okLib = null, okOut = null;
    if (f.words.length) {
      const t = texts(), all = (s) => f.words.every((w) => s.includes(w));
      okLib = t.lib.map(all); okOut = t.out.map(all);
    }
    const w = f.every.length || f.times.length ? whens() : null, hits = [];
    for (let i = a; i < b; i++) {
      if (okLib && !(L.ti[i] >= 0 ? okLib[L.ti[i]] : okOut[L.to[i]])) continue;
      if (w) {
        const m = w.md[i] >> 8, d = (w.md[i] >> 3) & 31, wd = w.md[i] & 7, mn = w.min[i];
        if (!f.every.every((e) => (e.m === undefined || e.m === m) && (e.d === undefined || e.d === d) && (e.wd === undefined || e.wd === wd))) continue;
        if (!f.times.every((wins) => wins.some(([x, y]) => (x <= y ? mn >= x && mn < y : mn >= x || mn < y)))) continue;
      }
      hits.push(i);
    }
    return hits;
  }

  const ui = { q: '' };
  const STEP = 30, FOLD_AT = 15, FOLD_TO = 10;      // sessions drawn at a time; a session longer than 15 songs shows 10 until it's opened
  A.pages.history = {
    theme: 'void', title: 'History', needs: 'listens',
    render(main) {
      if (!L.ts.length) {
        main.innerHTML = `<div class="page wrap"><header class="phead"><div><h1>History</h1></div></header>
          <div class="empty"><b>No listens yet</b><span>${L.error ? `Atlas couldn’t load your listening history (${esc(L.error)}).` : 'Every song you play shows up here once Atlas has your listening history.'}</span></div></div>`;
        return null;
      }
      know();
      const now = S.now, first = new Date(L.ts[0] * 1000), today = new Date(now * 1000);
      const years = [first.getFullYear(), today.getFullYear()];
      const lastYear = new Date(today.getFullYear() - 1, today.getMonth(), 1);
      const TRY = ['yesterday', 'last friday', `${MONTH_NAMES[lastYear.getMonth()]} ${lastYear.getFullYear()}`, '9pm to 11pm'];
      main.innerHTML = `<div class="page wrap hist">
        <header class="phead"><div><h1>History</h1><p class="phead__sub">${plural(K.n, 'listen')} in ${plural(K.first.length, 'session')} since ${first.toLocaleDateString('en-US', { month: 'long', year: 'numeric' })}, newest first. A session ends after half an hour of silence.</p></div>
          <div class="row"><a class="btn btn--soft" href="#stats">Stats</a></div></header>
        <div class="hist__nd" id="hNd" hidden></div>
        <div class="bar hist__bar"><div class="field">${SVG_FIND}<input id="hQ" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" placeholder="${matchMedia('(max-width: 560px)').matches ? 'Name, date or time' : 'Song, album, artist, date or time'}" aria-label="Search your listening history by song, album, artist, date or time" aria-describedby="hRead" value="${esc(ui.q)}"></div></div>
        <div class="hist__read" id="hRead"></div>
        <p class="lib__count" id="hCount" aria-live="polite"></p>
        <div id="hList"></div>
        <div class="hist__more" id="hMore" hidden><button class="btn btn--soft" type="button">Show earlier listens</button></div></div>`;
      const $ = (s) => main.querySelector(s);
      const input = $('#hQ'), read = $('#hRead'), count = $('#hCount'), list = $('#hList'), moreBox = $('#hMore');
      // What is on the page: groups of listens, newest first. Group g is part of session gs[g]: rows ga[g] to gb[g] - 1
      // of `hits` (a search) or of the listens themselves (no search).
      let f = null, hits = null, gs = [], ga = [], gb = [], gday = [], shown = 0, lastDay = 0;
      const at = (k) => (hits ? hits[k] : k);
      const startOf = (g) => new Date(L.ts[K.first[gs[g]]] * 1000);
      const dayOf = (g) => gday[g] || (gday[g] = dayNo(startOf(g)));
      const row = (i, cls = '') => {
        const d = new Date(L.ts[i] * 1000), ti = L.ti[i], n = ti >= 0 ? K.inLib[ti] : K.out[L.to[i]];
        const when = `<time class="htrk__at" datetime="${d.toISOString()}">${timeOf(d)}</time>`, plays = `<span class="htrk__n" title="Played ${plural(n, 'time')} in all">${A.fmtN(n)}×</span>`;
        if (ti >= 0) {
          const t = db.tracks[ti], a = db.album[t.album];
          return `<li class="htrk ${cls}">${when}<a class="htrk__song" href="#album-${esc(a.key)}">${A.art(a, 'cov')}<span class="htrk__t"><b>${esc(t.title)}${t.en ? ` <span class="trk__en">${esc(t.en)}</span>` : ''}</b><span class="htrk__by">${esc(t.artist)} · ${esc(a.title)}</span></span></a>${plays}</li>`;
        }
        const o = L.outside[L.to[i]];
        return `<li class="htrk ${cls}">${when}<span class="htrk__song"><img class="cov" alt="" loading="lazy" decoding="async" src="${A.wantCover({ artist: o.artist, title: o.album || o.title })}"><span class="htrk__t"><b>${esc(o.title)}</b><span class="htrk__by">${esc(o.artist)}${o.album ? ' · ' + esc(o.album) : ''} · not in the library</span></span></span>${plays}</li>`;
      };
      const rows = (g, from, to) => { let h = ''; for (let k = to - 1; k >= from; k--) h += row(at(k)); return h; };
      function session(g) {
        const s = gs[g], a = K.first[s], b = endOf(s), n = gb[g] - ga[g], whole = b - a;
        const t0 = new Date(L.ts[a] * 1000), t1 = new Date((L.ts[b - 1] + lenOf(b - 1)) * 1000);
        let h = '';
        if (dayOf(g) !== lastDay) {
          lastDay = dayOf(g);
          let songs = 0, e = g;
          while (e < gs.length && dayOf(e) === lastDay) { songs += gb[e] - ga[e]; e++; }
          const gap = Math.round((new Date(today.getFullYear(), today.getMonth(), today.getDate()) - new Date(t0.getFullYear(), t0.getMonth(), t0.getDate())) / 864e5);
          const date = t0.toLocaleDateString('en-US', { weekday: 'long', month: 'short', day: 'numeric', ...(t0.getFullYear() === today.getFullYear() ? {} : { year: 'numeric' }) });
          h += `<header class="hday"><h2>${gap === 0 ? 'Today' : gap === 1 ? 'Yesterday' : date}</h2><p>${gap < 2 ? date + ' · ' : ''}${plural(songs, 'song')} · ${plural(e - g, 'session')}</p></header>`;
        }
        const long = n > FOLD_AT;
        h += `<section class="hses" data-g="${g}" aria-label="Session from ${timeOf(t0)} to ${timeOf(t1)}"><header class="hses__head"><b>${timeOf(t0)} – ${timeOf(t1)}</b><span>${n < whole ? `${A.fmtN(n)} of ${plural(whole, 'song')}` : plural(whole, 'song')} · ${lasted((t1 - t0) / 1000)}</span>${n < whole ? `<button type="button" data-whole>Show the whole session</button>` : ''}</header>
          <ol role="list">${rows(g, long ? gb[g] - FOLD_TO : ga[g], gb[g])}${long ? `<li class="htrk__rest"><button class="btn btn--soft btn--sm" type="button" data-rest>Show ${A.fmtN(n - FOLD_TO)} more</button></li>` : ''}</ol></section>`;
        return h;
      }
      function more() {
        const to = Math.min(gs.length, shown + STEP);
        let h = '';
        for (let g = shown; g < to; g++) h += session(g);
        shown = to;
        list.insertAdjacentHTML('beforeend', h);
        moreBox.hidden = shown >= gs.length;
        if (io) { io.unobserve(moreBox); if (!moreBox.hidden) io.observe(moreBox); }      // asks again: is the end of the list still in sight?
      }
      function paint() {
        f = readQuery(ui.q, now, years, A.fold);
        hits = find(f);
        gs = []; ga = []; gb = []; gday = []; shown = 0; lastDay = 0;
        if (hits) for (let k = hits.length - 1; k >= 0;) { const s = K.of[hits[k]]; let j = k; while (j >= 0 && K.of[hits[j]] === s) j--; gs.push(s); ga.push(j + 1); gb.push(k + 1); k = j; }
        else for (let s = K.first.length - 1; s >= 0; s--) { gs.push(s); ga.push(K.first[s]); gb.push(endOf(s)); }
        read.innerHTML = f.read.length
          ? `<span class="label">Read as</span>${f.read.map((r, k) => `<button class="chip" type="button" data-flip="${k}" title="Search for the words “${esc(ui.q.slice(r.a, r.b))}” instead">${esc(r.label)}</button>`).join('')}<p>Press one to search for its words instead.</p>`
          : ui.q.trim() ? '' : `<span class="label">Try</span>${TRY.map((t) => `<button class="chip" type="button" data-try="${esc(t)}">${esc(t)}</button>`).join('')}`;
        let days = 0;      // the days the found listens are on: one Date a day, not one a listen
        if (hits) for (let k = 0, next = -Infinity; k < hits.length; k++) if (L.ts[hits[k]] >= next) { const d = new Date(L.ts[hits[k]] * 1000); next = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1) / 1000; days++; }
        count.textContent = hits && hits.length ? `${plural(hits.length, 'listen')} in ${plural(gs.length, 'session')}, on ${plural(days, 'day')}.` : '';
        list.innerHTML = gs.length ? '' : `<div class="empty"><b>No listens match</b><span>Try a song, an album or an artist, a date like “dec 9” or “2024”, or a time like “9pm”.</span></div>`;
        more();
      }
      const io = 'IntersectionObserver' in window ? new IntersectionObserver((es) => { if (es.some((x) => x.isIntersecting) && shown < gs.length) more(); }, { rootMargin: '1200px' }) : null;
      paint();
      let timer = 0;
      const search = (q, wait = 0) => { ui.q = q; clearTimeout(timer); timer = setTimeout(paint, wait); };
      input.addEventListener('input', () => search(input.value, 140));
      input.addEventListener('keydown', (e) => { if (e.key === 'Escape' && input.value) { e.stopPropagation(); input.value = ''; search(''); } });
      read.addEventListener('click', (e) => {
        const b = e.target.closest('[data-try], [data-flip]'); if (!b) return;
        const r = b.dataset.flip !== undefined && f.read[+b.dataset.flip];
        input.value = r ? `${ui.q.slice(0, r.a)}"${ui.q.slice(r.a, r.b).replace(/"/g, '')}"${ui.q.slice(r.b)}` : b.dataset.try;
        search(input.value); input.focus();
      });
      list.addEventListener('click', (e) => {
        const box = e.target.closest('.hses'); if (!box) return;
        const g = +box.dataset.g, ol = box.querySelector('ol');
        if (e.target.closest('[data-rest]')) { e.target.closest('li').remove(); ol.insertAdjacentHTML('beforeend', rows(g, ga[g], gb[g] - FOLD_TO)); }
        else if (e.target.closest('[data-whole]')) {       // every song of the session, the ones the search found marked
          const s = gs[g], found = new Set(hits.slice(ga[g], gb[g]));
          let h = '';
          for (let i = endOf(s) - 1; i >= K.first[s]; i--) h += row(i, found.has(i) ? 'is-hit' : 'is-other');
          ol.innerHTML = h; e.target.closest('[data-whole]').remove();
          box.querySelector('.hses__head span').textContent = `${plural(endOf(s) - K.first[s], 'song')}, ${A.fmtN(found.size)} of them found`;
        }
      });
      moreBox.addEventListener('click', more);
      // Old listens into Navidrome: the switch, and what it did last
      const nd = $('#hNd');
      function drawNd(p) {
        const l = p.last, day = l && new Date(l.at * 1000).toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });
        const say = p.halted ? `Stopped itself: ${p.halted}. Switch it off and on to try again.`
          : !p.on ? 'Off. Albums you add keep only the plays from Navidrome itself.'
          : p.sending ? 'Adding old plays now.'
          : p.error ? `${p.error} Atlas tries again by itself.`
          : l ? `Last added ${plural(l.plays, 'play')} on ${plural(l.songs, 'song')}, ${day}.` : 'When you add an album, its old plays from ListenBrainz go into Navidrome too.';
        nd.innerHTML = `<button class="swt" type="button" role="switch" aria-checked="${p.on}">Old plays into Navidrome <i aria-hidden="true"></i><b>${p.on ? 'On' : 'Off'}</b></button><p role="status">${esc(say)}</p>`;
        nd.hidden = false;
      }
      nd.addEventListener('click', async (e) => {
        const b = e.target.closest('.swt'); if (!b) return;
        b.disabled = true;
        try { drawNd(await A.api.plays(b.getAttribute('aria-checked') !== 'true')); nd.querySelector('.swt').focus(); }
        catch (err) { b.disabled = false; A.fail(err, 'The switch'); }
      });
      if (A.live) A.api.plays().then(drawNd).catch(() => {});
      return () => { clearTimeout(timer); io?.disconnect(); };
    },
  };
})();
