'use strict';
/* Atlas's server calls. On the NAS (real.js set ATLAS_LIVE) they go to Atlas and Library Doctor;
   in the claude.ai prototype they answer at once and change nothing, so the sample library behaves as before. */
(function () {
  const A = window.Atlas, S = A.db.S;
  const live = (A.live = !!window.ATLAS_LIVE);
  const R = window.AtlasReal;
  let token = window.ATLAS_TOKEN || '';
  // Albums Doctor knows that Atlas's Library doesn't (newer than the last build, or no longer in beets)
  for (const a of S.extraAlbums || []) if (!A.db.album[a.key]) A.db.album[a.key] = a;

  async function json(r) { try { return await r.json(); } catch { return {}; } }
  const errText = (e) => String(e && e.message ? e.message : e || 'Something went wrong');
  A.fail = (e, what) => A.toast(`${what ? what + ': ' : ''}${errText(e)}`);

  /* Doctor's state, re-read after every action and when the page comes back into view */
  let refreshing = null, lastRead = Date.now();
  function refreshDoctor() {
    if (!live) return Promise.resolve();
    if (refreshing) return refreshing;
    refreshing = R.getJSON(R.DOC + '/api/state').then((st) => {
      token = st.token || token; lastRead = Date.now();
      if (st.inbox) S.inboxCount = st.inbox.count;
      const byKey = A.db.album;
      const D = R.toDoctor(st, S, byKey);
      const cur = S.doctor;
      for (const k of Object.keys(cur)) if (!(k in D)) delete cur[k];
      Object.assign(cur, D);
      A.doc?._settle?.();
      A.emit('doctor');
    }).catch((e) => { console.warn('Doctor state', e); }).finally(() => { refreshing = null; });
    return refreshing;
  }
  if (live) {
    document.addEventListener('visibilitychange', () => { if (!document.hidden && Date.now() - lastRead > 60000) refreshDoctor(); });
  }

  /* One Doctor action. Resolves to {ok, msg, undo}; rejects with Doctor's message. A page token from before
     Doctor restarted gets a 409: read the state again for the new token and try once more. */
  async function doctor(op, fields = {}) {
    if (!live) return { ok: true, msg: '', undo: null };
    for (let attempt = 0; attempt < 2; attempt++) {
      const r = await fetch(R.DOC + '/api/action', { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(Object.assign({ token, op }, fields)) });
      const j = await json(r);
      if (r.status === 409 && j.stale && !attempt) { await refreshDoctor(); continue; }
      if (!r.ok || !j.ok) { refreshDoctor(); throw new Error(j.msg || `Doctor answered ${r.status}`); }
      refreshDoctor();
      return j;
    }
    throw new Error('Doctor restarted twice; reload the page');
  }

  /* The wishlist lives in Atlas (wants.json). */
  async function wants(body) {
    if (!live) return { ok: true, item: null };
    const r = await fetch('api/wants', { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
    const j = await json(r);
    if (!r.ok || j.error) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }

  /* MusicBrainz search through Atlas (cached there for a week): albums, songs or artists, by name or by MusicBrainz ID. */
  async function search(q, kind = 'album') {
    const r = await fetch('api/mb/search?q=' + encodeURIComponent(q) + (kind !== 'album' ? '&kind=' + kind : ''), { credentials: 'same-origin' });
    const j = await json(r);
    if (!r.ok) throw new Error(j.error || `Atlas answered ${r.status}`);
    const rows = kind !== 'album' ? j.results || [] : (j.results || []).map((x) => ({ mbid: x.mbid, artist: x.artist, title: x.title, year: x.year, owned: x.owned, wanted: x.wanted,
      type: x.type ? x.type[0].toUpperCase() + x.type.slice(1) + (x.secondary && x.secondary.length ? ' · ' + x.secondary.join(', ') : '') : 'Release' }));
    if (j.is) rows.is = j.is;   // a typed MusicBrainz ID that is another kind of thing (a song's ID under Albums): the quick add switches tabs
    return rows;
  }

  /* An artist's albums, EPs and singles from MusicBrainz, oldest first, each marked owned / wanted. */
  async function discography(mbid) {
    const r = await fetch('api/mb/artist/' + encodeURIComponent(mbid) + '/albums', { credentials: 'same-origin' });
    const j = await json(r);
    if (!r.ok) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }

  /* Imported playlists (atlas/playlists/), each song in the library, on the wishlist or missing: all of them, or one by id. */
  async function playlists(id) {
    const r = await fetch('api/playlists' + (id ? '/' + encodeURIComponent(id) : ''), { credentials: 'same-origin' });
    const j = await json(r);
    if (r.status === 404) throw new Error('That playlist isn’t there any more.');
    if (!r.ok || j.error) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }
  /* {action: 'wish', id}: a playlist's missing songs onto the wishlist; {action: 'unwish', ids}: its Undo. */
  async function playlistAction(body) {
    const r = await fetch('api/playlists', { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
    const j = await json(r);
    if (!r.ok || j.error) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }

  /* New releases (releases1): Atlas's daily MusicBrainz pass over the library's artists, each marked owned / wanted;
     releasesCheck asks for a pass now. */
  async function releases() {
    const r = await fetch('api/releases', { credentials: 'same-origin' });
    const j = await json(r);
    if (!r.ok || j.error) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }
  async function releasesCheck() {
    const r = await fetch('api/releases', { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: '{"action":"check"}' });
    const j = await json(r);
    if (r.status === 409) return j;
    if (!r.ok || j.error) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }

  // Ignore on the home page (slskmerge1): keeps a release off it, on every device; on=false brings it back
  async function releasesIgnore(g, on) {
    const r = await fetch('api/releases', { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: on ? 'ignore' : 'unignore', mbid: g.mbid || '', artist: g.artist, title: g.title }) });
    const j = await json(r);
    if (!r.ok || j.error) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }

  /* Old listens into Navidrome (ndhistory1): how it stands, or with on = true / false the switch. */
  async function plays(on) {
    const r = await fetch('api/plays', on === undefined ? { credentials: 'same-origin' }
      : { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ on }) });
    const j = await json(r);
    if (!r.ok || j.error && j.on === undefined) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }

  A.api = { live, plays, doctor, wants, search, discography, playlists, playlistAction, releases, releasesCheck, releasesIgnore, refreshDoctor, errText };
})();
