'use strict';

// Time divisions stay anchored in seconds when the window changes size.
// A taller graduation marks each quarter minute and each whole minute.
function timeScale(seconds) {
  let minor='',major='';
  for (let s=0;s<=seconds;s+=2.5) {
    const half=s%60===0?12:s%15===0?9:s%5===0?6:3;
    const tick=`M${s} ${16-half}v${half*2}`;
    if (s%5===0) major+=tick;
    else minor+=tick;
  }
  return `<svg aria-hidden="true" viewBox="0 0 ${seconds} 32" preserveAspectRatio="none">
    <path d="${major}" vector-effect="non-scaling-stroke"/>
    <path class="minor" d="${minor}" vector-effect="non-scaling-stroke"/>
  </svg>`;
}

function playerBar(id) {
  const t = player.track;
  const title=id==='A3'?'Back to '+directions[playingOrigin].name:'Now playing · Cover and lyrics';
  const scale = timeScale(t.length);
  return `<div class="player">
    <div class="player-track">
      <button class="track-button" data-do="now" title="${title}" aria-label="${title} · ${t.name} by ${t.artist}">
        <span class="cover">${artwork(t)}</span>
        <span class="detail"><strong>${t.name}</strong><span>${t.artist}</span></span>
      </button>
      ${loveButton(t)}
    </div>
    <div class="transport">
      ${iconButton('prev','prev','Previous track',21)}
      ${iconButton('play',player.playing?'pause':'play',player.playing?'Pause demo':'Play demo',18)}
      ${iconButton('next','next','Next track',21)}
    </div>
    <div class="scrubber">
      <span class="elapsed">${duration(player.seconds)}</span>
      <div class="time-scale" title="Seek · Long marks every minute, medium marks every 15 seconds">
        <div class="graduations">${scale}</div><div class="graduations played">${scale}</div>
        <input type="range" aria-label="Seek demo" min="0" max="${t.length}" value="${player.seconds}" data-seek>
      </div>
      <span>${duration(t.length)}</span>
    </div>
    <button class="format" data-do="format" aria-label="Audio controls, volume and equalizer" title="Audio controls · Volume and EQ">
      <span class="eq-key">${icon('sliders',16)} EQ</span>
      <span class="source-format"><span data-mode-label>${signalMode()}</span><small>FLAC &nbsp; ${t.format||'24/44.1'}</small></span>
    </button>
    ${volumeDial(true)}
    ${iconButton('queue','queue','Play queue',20)}
  </div>`;
}

function mixButton(v) {
  const pause = player.mixGenre===v.genre && player.playing;
  return `<button class="listen" data-do="mix">
    ${icon(pause?'pause':'play',16)}${pause?'Pause mix':'Play mix'}</button>`;
}

function selectedSong(v) {
  const t=mix[v.tag];
  return `<button class="song-tag" data-do="play-song" data-value="${v.tag}" title="Play ${t.name} in the demo">
    <small>Track ${String(v.tag+1).padStart(2,'0')} / ${mix.length}</small>
    <strong>${t.name}</strong>
    <span>${t.artist} · ${t.year}</span>
    <span class="tag-details">${icon('play',12)}${duration(t.length)} <b>/</b> ${t.plays} plays</span>
  </button>`;
}

function explore(v) {
  const colours = palettes[v.palette];
  const list = mix.filter(t => v.genre === -1 || t.genre === v.genre);
  const byYear=v.pair==='10';
  const longest=Math.max(...mix.map(t=>t.length));
  return `<div class="sky">
    <canvas aria-label="${byYear?'Years from the centre, mix order around the rim':'Similar sounds grouped by genre'}. Drag to turn. Select a song for details."></canvas>
    <div class="targets"></div>
    <div class="mix-title">
      <div class="eyebrow"><i class="lengths" aria-label="Track durations in mix order">${list.map(s=>`<i style="height:${s.length*100/longest}%"></i>`).join('')}</i>
        ${v.genre<0?'Made for you':genres[v.genre]}</div>
      <h1>Daily Mix</h1>
      <button class="mix-summary" data-do="mix-list" aria-label="Browse tracks in this mix">${summary(list)}${icon('right',14)}</button>
      <div class="mix-buttons">${mixButton(v)}${iconButton('shuffle','shuffle','Shuffle mix',18)}</div>
    </div>
    ${v.labels?selectedSong(v):''}
    <div class="map-key">
      <div><i class="${byYear?'key-circle':'key-cluster'}"></i>${byYear?`Release year · ${firstYear}–${lastYear}`:'Grouped by sound'}</div>
      ${byYear?'<div><i class="key-arc"></i>Rim · Track duration</div>':''}
      <div><i class="key-point"></i><span class="point-unit"></span></div>
    </div>
    <div class="map-tools">
      <div class="legend">${genres.map((name,i) => `<button data-do="genre" data-value="${i}"
        aria-pressed="${v.genre===i}" class="${v.genre >= 0 && v.genre!==i ? 'dim' : ''}">
        <i style="background:${colours[i]}"></i>${name}</button>`).join('')}</div>
      <div class="zoom-buttons">
        <div class="plot-mode">
          <button data-do="plot" data-value="10" aria-pressed="${v.pair!=='7'}" aria-label="Rings" title="Year rings">${icon('rings',17)}<span>Rings</span></button>
          <button data-do="plot" data-value="7" aria-pressed="${v.pair==='7'}" aria-label="Genres" title="Group by genre">${icon('groups',17)}<span>Genres</span></button>
        </div>
        ${iconButton('out','minus','Zoom out',15,v.zoom<=.6?'disabled':'')}
        ${iconButton('in','plus','Zoom in',15,v.zoom>=2?'disabled':'')}
        ${iconButton('center','target','Reset orbit position',17)}
      </div>
    </div>
  </div>`;
}

function drawIllustration(scene,v) {
  const canvas=scene.querySelector('.sky canvas');
  if (!canvas) return;
  const label=scene.querySelector('.song-tag');
  if (label && Number(label.dataset.value)!==v.tag) label.outerHTML=selectedSong(v);
  const key=scene.querySelector('.point-unit');
  key.textContent=v.density===100 ? 'One dot per minute played' : v.density+'% of listening minutes';
  const chart=drawMap(canvas,v);
  if (chart) annotateMap(scene,v,chart);
}

function songRows(list, mode='record',times=[]) {
  const playlistRow = mode==='playlist';
  const showArt = ['queue','search','loved','session','mix'].includes(mode);
  return list.map((t,i) => `<div class="song-row ${player.track===t?'current':''}" data-mode="${mode}">
    <button data-do="track" data-mode="${mode}" data-value="${tracks.indexOf(t)}" data-index="${i}">
      <span class="number">${player.track===t && player.playing ? icon('play',13) : String(i+1).padStart(2,'0')}</span>
      ${showArt?`<span class="row-art">${artwork(t)}</span>`:''}
      <span class="cut">${t.name}${showArt?`<small>${t.artist}</small>`:''}</span>
      ${playlistRow?`<span class="artist cut">${t.artist}</span>`:''}
      ${times[i]?`<span class="play-time">${times[i]}</span>`:''}
      <span class="length">${duration(t.length)}</span>
      ${playlistRow?`<span class="plays">${t.plays}</span>
        <span class="sample">FLAC ${t.format} <small>${t.rate} kbps</small></span>`:''}
    </button>
    ${(mode==='mix'||mode==='search') && mix.includes(t) ?
      iconButton('locate','target','Find '+escapeText(t.name)+' in Orbits',18,`data-value="${mix.indexOf(t)}"`):''}
    ${loveButton(t)}
  </div>`).join('');
}

function albumShelf(key,items=records) {
  return `<div class="discography" style="--items:${items.length}" aria-label="Browse covers">
    ${items.map(r=>`<button data-do="record" data-value="${r.key}"
      aria-pressed="${r.key===key}" aria-label="${r.title}" title="${r.title} · ${r.year}">
      ${cover(r.key)}<span>${r.title}</span><small>${r.year}</small>
    </button>`).join('')}
  </div>`;
}

function albumsView(v) {
  const record = recordsByKey.get(v.record);
  const {title,artist,year,key,songs} = record;
  const index = records.indexOf(record);
  return `<div class="albums-layout">
    <div class="collection" data-shelf="${v.shelf}">
      <div class="rack-head">
        <div class="eyebrow">Albums <span>${String(index+1).padStart(2,'0')} / ${String(records.length).padStart(2,'0')}</span></div>
        ${iconButton('shelf',v.shelf==='grid'?'image':'grid',v.shelf==='grid'?'Highlight selected cover':'Show all covers',16)}
        ${iconButton('record-back','left','Previous album',17)}
        ${iconButton('record-next','right','Next album',17)}
      </div>
      ${v.shelf==='strip'?`<div class="sleeve">${cover(key)}</div>`:''}
      ${albumShelf(key)}
    </div>
    <div class="record">
      <div class="eyebrow"><i class="hatch"></i>
        <button data-do="artist" data-value="${artist}">${artist}</button> / ${year}</div>
      <h1>${title}</h1>
      <div class="byline">${summary(songs)}
        <div class="spacer"></div>
        ${iconButton('record-play','play','Play record',19)}
        ${iconButton('record-next-up','playNext','Play record next',20)}
        ${iconButton('record-last','playLast','Play record last',20)}
      </div>
      <div class="track-list">${songRows(songs)}</div>
    </div>
  </div>`;
}

function playlistView() {
  if (playlist.removed) return `<div class="empty"><h1>Playlist removed</h1>
    <button class="action" data-do="restore-playlist">Undo</button></div>`;
  const actions = [
    ['list-play','play','Play'],['list-next','playNext','Play Next'],['list-last','playLast','Play Last'],
    ['list-edit','edit','Edit'],['list-delete','trash','Delete'],
  ];
  return `<div class="list-layout">
    <div class="list-heading">
      ${playlist.art ? `<div class="sleeve">${playlist.art.startsWith('blob:')?
        `<img src="${playlist.art}" alt="">`:cover(playlist.art)}</div>` : ''}
      <div class="list-facts">
        <div class="eyebrow">${escapeText(playlist.folder)} / ${summary(december)}</div>
        <h1>${escapeText(playlist.name)}</h1>
        <div class="list-actions">${actions.map(([action,ico,label]) =>
          iconButton(action,ico,label,20)).join('')}</div>
      </div>
      <button class="action" data-do="queue">Queue (${player.upNext.length})</button>
    </div>
    <div class="track-list">
      <div class="row-head"><span>#</span><span>Title</span><span class="artist">Artist</span><span>Time</span>
        <span>Plays</span><span>Sample / Bitrate</span><span aria-label="Loved">${icon('heart',14)}</span></div>
      ${songRows(december,'playlist')}
    </div>
  </div>`;
}

function peopleView(v) {
  const {members,key} = artistProfiles[v.artist];
  return `<div class="people-layout">
    <div class="credits-poster">
      <div class="sleeve">${cover(key)}</div>
      <button class="eyebrow" data-do="screen" data-value="A4">${icon('back',16)}${v.artist}</button>
    </div>
    <div>
      <div class="eyebrow"><i class="hatch"></i>People / ${v.artist}</div>
      <h1>Credits</h1>
      <div class="cast">${members.map(([name,role],i)=>`<button data-do="person" data-value="${i}">
        <small>0${i+1}</small><span>${name}</span><small>${role}</small>${icon('external',16)}</button>`).join('')}</div>
    </div>
  </div>`;
}

const menuGroups = [
  ['Listen', [
    ['screen','A2','Orbits','rings'], ['screen','A3','Now playing','play'], ['queue','','Queue','queue'],
    ['format','','Audio controls','sliders'], ['screen','A7','History','history'], ['stats','','Stats','bars'],
  ]],
  ['Library', [
    ['screen','A5','Albums','disc'], ['screen','A4','Artists','artist'], ['screen','playlist','Playlists','music'],
    ['loved','','Loved tracks','heart'], ['screen','A8','People & credits','link'], ['connections','','Connections','network'],
  ]],
  ['Manage', [
    ['tool','wishlist','Wishlist','bookmark'], ['tool','soulseek','Soulseek','search'],
    ['tool','inbox','Inbox','inbox'], ['tool','doctor','Library Doctor','tools'],
  ]],
];

function menuView() {
  return `<div class="menu-layout">
    <label class="search-input">${icon('search',23)}<input type="search" placeholder="Search songs, artists and albums" aria-label="Search demo library" data-filter></label>
    <div class="menu-grid">${menuGroups.map(([heading,items])=>`<div>
      <div class="eyebrow">${heading}</div>
      ${items.map(([action,value,name,ico])=>`<button data-do="${action}" data-value="${value}">${icon(ico,17)}${name}${icon('right',14)}</button>`).join('')}
    </div>`).join('')}</div>
    <div class="results" hidden></div>
  </div>`;
}

const screens = {
  A2:explore, A3:nowView, A4:artistView, A5:albumsView, playlist:playlistView,
  A7:historyView, A8:peopleView, A9:menuView,
};

function backdrop(v) {
  if (v.id==='A3') return artwork(player.track);
  if (v.id==='A7' && v.pair==='8') return cover(week[v.day].sessions[v.session].record.key);
  if (v.id==='A5' && v.pair==='1') return cover(v.record);
  if (v.id==='playlist' && v.pair==='1' && playlist.art && !playlist.removed) {
    return playlist.art.startsWith('blob:')?`<img src="${playlist.art}" alt="">`:cover(playlist.art);
  }
  return '';
}

function sceneView(v, compare = false) {
  const nav = [
    ['A2','Orbits'],['A5','Albums'],['A4','Artists'],['playlist','Playlists'],['A7','History'],
  ];
  const selected = v.id==='A8'?'A4':v.id;
  const light = backdrop(v);
  return `<div class="scene ${v.player?'with-player':''}" data-id="${v.id}" data-pair="${v.pair}"
    style="--type:${v.type/100};--glow:${v.glow/100};--spacing:${v.spacing/100}"
    ${compare?'inert':''}>
    ${light?`<div class="ambient">${light}</div>`:''}
    <div class="scene-nav">
      <div class="identity">
        ${iconButton('screen',v.id==='A9'?'close':'menu',v.id==='A9'?'Close menu':'Browse and search',19,'data-value="A9"')}
        <button class="home-name" data-do="screen" data-value="A2" aria-label="ATLAS home">ATLAS</button>
      </div>
      <nav aria-label="Desktop">
        ${nav.map(([key,label]) => `<button data-do="screen" data-value="${key}" aria-pressed="${selected===key}">${label}</button>`).join('')}
      </nav>
      <div class="utilities">
        ${iconButton('find','search','Search library',18)}
        ${iconButton('expand',expanded?'shrink':'expand',expanded?'Exit preview':'Expand preview',17)}
      </div>
    </div>
    <div class="scene-body">${screens[v.id](v)}</div>
    ${v.player?playerBar(v.id):''}
  </div>`;
}
