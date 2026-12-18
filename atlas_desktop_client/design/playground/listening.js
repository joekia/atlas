'use strict';

// Seven days of sample listening. Session lengths, day totals, ranking and
// the replay queue are all derived from the same track objects.
const week = [
  ['Mon', [540,'bends',2,5], [1155,'rainbows',0,7]],
  ['Tue', [470,'kid',1,4], [830,'computer',6,5], [1280,'portal',1,6]],
  ['Wed', [1135,'pablo',0,5]],
  ['Thu', [515,'thief',3,6], [990,'amnesiac',1,8], [1230,'kid',0,6]],
  ['Fri', [940,'portal',1,7], [1330,'bends',2,6]],
  ['Sat', [585,'limbs',1,5], [810,'computer',0,10], [1210,'rainbows',3,7]],
  ['Sun', [610,'kid',0,4], [965,'portal',0,6], [1267,'rainbows',2,8]],
].map(([name,...rows],i)=>{
  const sessions = rows.map(([time,id,start,count])=>{
    const record = recordsByKey.get(id);
    const songs = record.songs.slice(start,start+count);
    const end = time+Math.round(songs.reduce((n,t)=>n+t.length,0)/60);
    return {record, songs, time, end};
  }).reverse();
  return {name, date:String(7+i).padStart(2,'0'), sessions, songs:sessions.flatMap(s=>s.songs)};
});
const weekSongs = week.flatMap(d=>d.songs);
const sessionCount = week.reduce((total,d)=>total+d.sessions.length,0);
function hourMinute(min) {
  return [Math.floor(min/60),min%60].map(n=>String(n).padStart(2,'0')).join(':');
}

function dayPlot(v,day,i) {
  const active = v.day===i;
  const minutes = day.songs.reduce((n,t)=>n+t.length/60,0);
  // One bar per song. Signal mirrors duration around zero. Control room
  // stacks bars from the bottom. Both share a single time scale.
  const bars = day.songs.map(t=>`<i style="height:${t.length/4.8}%" title="${t.name} · ${duration(t.length)}"></i>`);
  return `<button aria-pressed="${active}" data-do="day" data-value="${i}"
    aria-label="${day.name} ${day.date} December · ${listeningTime(day.songs)}">
    <span class="plot">${bars.join('')}</span>
    <span>${day.name} <b>${day.date}</b><small>${Math.round(minutes)}m</small></span>
  </button>`;
}

function historyView(v) {
  const day = week[v.day];
  const current = day.sessions[v.session];
  return `<div class="history-layout">
    <div class="timeline-head">
      <div>
        <div class="eyebrow"><i class="hatch"></i> Listening history</div>
        <div class="totals"><h1>${listeningTime(weekSongs)}</h1>
          <div>${weekSongs.length} plays<br>${sessionCount} sessions</div>
        </div>
      </div>
      <div class="week-meta">
        <div class="eyebrow">07 — 13 Dec 2026</div>
        <div class="row-actions">
          ${iconButton('search-history','search','Search history',17)}
          <button class="action" data-do="stats">${icon('bars',15)}Weekly stats</button>
        </div>
      </div>
    </div>
    <div class="timeline" aria-label="Tracks by day and duration">
      ${week.map((d,i)=>dayPlot(v,d,i)).join('')}
    </div>
    <div class="journal">
      <div class="session-list">
        <div class="eyebrow">${day.name} ${day.date} Dec / ${listeningTime(day.songs)}</div>
        ${day.sessions.map((s,i)=>`<button data-do="session" data-value="${i}" aria-pressed="${i===v.session}">
          <span class="session-art">${cover(s.record.key)}</span>
          <span>${hourMinute(s.time)} — ${hourMinute(s.end)}<small>${s.record.title}</small></span>
          ${icon('right',15)}</button>`).join('')}
      </div>
      <div class="session">
        <div class="byline">${summary(current.songs)}<div class="spacer"></div>
          <button class="listen" data-do="replay">${icon('play',14)}Replay session</button></div>
        <div class="track-list">${songRows(current.songs,'session',listenTimes(current))}</div>
      </div>
    </div>
  </div>`;
}

function statsDialog() {
  const ranked = records.map(r=>({record:r, plays:weekSongs.filter(t=>t.art===r.key).length}))
    .sort((a,b)=>b.plays-a.plays);
  pop('Listening this week',`<p>7 – 13 December 2026 · ${weekSongs.length} plays · ${listeningTime(weekSongs)}</p>
    <div class="ranking">${ranked.map(({record:r,plays})=>`<button data-do="record" data-value="${r.key}">
      <span style="width:${100*plays/ranked[0].plays}%"></span>
      <strong>${r.title}</strong><small>${plays} plays</small>
    </button>`).join('')}</div>
    <div class="button-row"><button class="secondary" data-do="screen" data-value="A7">Listening history ${icon('arrow',15)}</button></div>`);
}


function listenTimes(session) {
  let elapsed = 0;
  return session.songs.map(t=>{
    const time = hourMinute(session.time+Math.floor(elapsed/60));
    elapsed+=t.length;
    return time;
  });
}

function findSessions(term='') {
  const query=term.trim().toLowerCase();
  const results=[];
  week.forEach((day,i)=>{
    const date=new Date(Date.UTC(2026,11,Number(day.date)));
    const name=date.toLocaleString('en-GB',{weekday:'long',timeZone:'UTC'});
    day.sessions.slice().reverse().forEach((s,revIndex)=>{
      const j=day.sessions.length-1-revIndex;
      const time=hourMinute(s.time)+' — '+hourMinute(s.end);
      const text=[name,day.date+' December',s.record.title,s.record.artist,time,...listenTimes(s),...s.songs.map(t=>t.name)].join(' ').toLowerCase();
      if (!text.includes(query)) return;
      results.unshift(`<button data-do="jump-session" data-day="${i}" data-value="${j}">
        <span class="session-art">${cover(s.record.key)}</span>
        <span>${s.record.title} · ${s.record.artist}<small>${day.name} ${day.date} Dec &nbsp; / &nbsp; ${time}</small></span>
        ${icon('right',15)}</button>`);
    });
  });
  return results.join('') || '<p>No sessions match this search.</p>';
}
function historyDialog() {
  pop('Search history',`<label class="search-input">${icon('search',18)}
    <input type="search" data-history aria-label="Search sessions" placeholder="Song, artist, day or time" autofocus>
    </label><div class="session-list">${findSessions()}</div>`,'history-dialog');
}
