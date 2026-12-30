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

  /* Asks Atlas (with a body: a POST). Gives its answer, or throws its own words. `fine`: an answer that counts whatever it says. */
  async function ask(path, body, fine = () => false) {
    const r = await fetch('api/' + path, body ? { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) } : { credentials: 'same-origin' });
    const j = await json(r);
    if ((!r.ok || j.error) && !fine(j, r)) throw new Error(j.error || `Atlas answered ${r.status}`);
    return j;
  }

  /* The wishlist lives in Atlas (wants.json). */
  const wants = async (body) => (live ? ask('wants', body) : { ok: true, item: null });

  /* MusicBrainz search through Atlas (cached there for a week): albums, songs or artists, by name or by MusicBrainz ID. */
  async function search(q, kind = 'album') {
    const j = await ask('mb/search?q=' + encodeURIComponent(q) + (kind !== 'album' ? '&kind=' + kind : ''), null, (_, r) => r.ok);
    const rows = kind !== 'album' ? j.results || [] : (j.results || []).map((x) => ({ mbid: x.mbid, artist: x.artist, title: x.title, year: x.year, owned: x.owned, wanted: x.wanted,
      type: x.type ? x.type[0].toUpperCase() + x.type.slice(1) + (x.secondary && x.secondary.length ? ' · ' + x.secondary.join(', ') : '') : 'Release' }));
    if (j.is) rows.is = j.is;   // a typed MusicBrainz ID that is another kind of thing (a song's ID under Albums): the quick add switches tabs
    return rows;
  }

  /* An artist's albums, EPs and singles from MusicBrainz, oldest first, each marked owned / wanted. */
  const discography = (mbid) => ask('mb/artist/' + encodeURIComponent(mbid) + '/albums', null, (_, r) => r.ok);

  /* Imported playlists (atlas/playlists/), each song in the library, on the wishlist or missing: all of them, or one by id. */
  const playlists = (id) => ask('playlists' + (id ? '/' + encodeURIComponent(id) : ''), null, (_, r) => { if (r.status === 404) throw new Error('That playlist isn’t there any more.'); });
  /* {action: 'wish', id}: a playlist's missing songs onto the wishlist; {action: 'unwish', ids}: its Undo. */
  const playlistAction = (body) => ask('playlists', body);

  /* New releases (releases1): Atlas's daily MusicBrainz pass over the library's artists, each marked owned / wanted;
     releasesCheck asks for a pass now. */
  const releases = () => ask('releases');
  const releasesCheck = () => ask('releases', { action: 'check' }, (_, r) => r.status === 409);      // 409: it is looking already

  // Ignore on the home page (slskmerge1): keeps a release off it, on every device; on=false brings it back
  const releasesIgnore = (g, on) => ask('releases', { action: on ? 'ignore' : 'unignore', mbid: g.mbid || '', artist: g.artist, title: g.title });

  /* Old listens into Navidrome (ndhistory1): how it stands, or with on = true / false the switch. */
  const plays = (on) => ask('plays', on === undefined ? null : { on }, (j, r) => r.ok && j.on !== undefined);

  A.api = { live, ask, plays, doctor, wants, search, discography, playlists, playlistAction, releases, releasesCheck, releasesIgnore, refreshDoctor, errText };
})();
