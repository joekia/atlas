'use strict';

function playerBar() {
  const t = player.track;
  const wave = randomSource(tracks.indexOf(t)+16);
  const bars = Array.from({length:164}, (_,i) =>
    `<i style="height:${8+wave()*52+Math.sin(i*.125)**4*34}%"></i>`).join('');
  return `<div class="player">
    <div class="player-track">
      <button class="track-button" data-do="screen" data-value="A3" title="Now playing">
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
      <div class="wave">
        <div class="wavebars">${bars}</div><div class="wavebars played">${bars}</div>
        <input type="range" aria-label="Seek demo" min="0" max="${t.length}" value="${player.seconds}" data-seek>
      </div>
      <span>${duration(t.length)}</span>
    </div>
    <button class="format" data-do="format" title="Simulated output details">
      ${icon('signal',18)}<span>Bit-perfect<small>FLAC &nbsp; ${t.format||'24/44.1'}</small></span>
    </button>
    ${iconButton('queue','queue','Play queue',20)}
  </div>`;
}

function mixButton(v) {
  const pause = player.mixGenre===v.genre && player.playing;
  return `<button class="listen" data-do="mix">
    ${icon(pause?'pause':'play',16)}${pause?'Pause mix':'Play mix'}</button>`;
}

function explore(v) {
  const colours = palettes[v.palette];
  const list = mix.filter(t => v.genre === -1 || t.genre === v.genre);
  return `<div class="sky">
    <canvas aria-label="${v.pair==='7'?'Genre groups':'Decade rings'}. Drag to rotate. Select a marked song for details."></canvas>
    <div class="targets"></div>
    <div class="mix-title">
      <div class="eyebrow"><i class="hatch"></i> Made for you</div>
      <h1>Daily Mix</h1>
      <button class="mix-summary" data-do="mix-list" aria-label="Browse tracks in this mix">${summary(list)}${icon('right',14)}</button>
      <div class="mix-buttons">${mixButton(v)}${iconButton('shuffle','shuffle','Shuffle mix',19)}</div>
    </div>
    <div class="map-tools">
      <div class="legend">${genres.map((name,i) => `<button data-do="genre" data-value="${i}"
        aria-pressed="${v.genre===i}" class="${v.genre >= 0 && v.genre!==i ? 'dim' : ''}">
        <i style="background:${colours[i]}"></i>${name}</button>`).join('')}</div>
      <div class="zoom-buttons">
        <div class="plot-mode">
          <button data-do="plot" data-value="10" aria-pressed="${v.pair!=='7'}" title="Decade rings">${icon('orbit',17)}<span>Rings</span></button>
          <button data-do="plot" data-value="7" aria-pressed="${v.pair==='7'}" title="Group by genre">${icon('groups',17)}<span>Genres</span></button>
        </div>
        ${iconButton('out','minus','Zoom out',15,v.zoom<=.6?'disabled':'')}
        ${iconButton('in','plus','Zoom in',15,v.zoom>=2?'disabled':'')}
        ${iconButton('center','target','Reset orbit position',17)}
      </div>
    </div>
  </div>`;
}

function drawIllustration(scene,v) {
  if (v.id==='A4') return drawPoster(scene,v);
  const canvas = scene.querySelector('.sky canvas');
  if (!canvas) return;
  const {dots,annotations} = drawMap(canvas,v);
  const tag = dots.find(d => d.index===v.tag) || dots[0];
  const targets = scene.querySelector('.targets');
  targets.innerHTML = dots.map(d => {
    const t = mix[d.index];
    return `<button class="target" data-do="song" data-value="${d.index}" aria-pressed="${d===tag}"
      style="left:${d.x}px;top:${d.y}px" aria-label="Select ${t.name} by ${t.artist}" title="${t.name} · ${t.artist}"></button>`;
  }).join('');
  if (!tag || !v.labels) return;
  const {x,y,index} = tag;
  const t = mix[index];
  const w = targets.clientWidth, h = targets.clientHeight;
  const labelWidth=Math.min(230,Math.max(x,w-x)-58);
  targets.insertAdjacentHTML('beforeend',`<button class="song-tag"
    style="left:${x}px;top:${y}px;--tag-width:${labelWidth}px" data-do="play-song" data-value="${index}"
    title="Play ${t.name} in the demo">
    <svg width="52" height="38" aria-hidden="true"><path d="M0 38L36 2H52" stroke="currentColor" stroke-width="1" fill="none"/></svg>
    <span><strong>${t.name}</strong><small>${t.artist} &nbsp;/&nbsp; ${t.year}</small></span>
  </button>`);

  // Try all four ends of the leader before covering a song or another label.
  const label=targets.querySelector('.song-tag');
  const width=label.offsetWidth, height=label.offsetHeight;
  const positions=[[false,false],[true,false],[false,true],[true,true]];
  const blocks=[...annotations,...dots.filter(d=>d!==tag)];
  const bounds=targets.getBoundingClientRect();
  const scale=bounds.width/w;
  const controls=Array.from(scene.querySelectorAll('.mix-title > *, .map-tools > *'),el=>{
    const rect=el.getBoundingClientRect();
    return {left:(rect.left-bounds.left)/scale,right:(rect.right-bounds.left)/scale,
      top:(rect.top-bounds.top)/scale,bottom:(rect.bottom-bounds.top)/scale};
  });
  const scored=positions.map(([flip,low])=>{
    const left=x+(flip?-52-width:52), right=left+width;
    const top=y+(low?18:-18-height), bottom=top+height;
    let score=left<5 || right>w-5 || top<5 || bottom>h-5 ? 1000:0;
    if (controls.some(p=>left<p.right+5 && right>p.left-5 && top<p.bottom+5 && bottom>p.top-5)) score+=100;
    for (const p of blocks) {
      const r=p.r||11;
      if (p.x+r>left && p.x-r<right && p.y+12>top && p.y-12<bottom) score+=p.r?8:1;
    }
    return {score,flip,low};
  });
  const best=scored.sort((a,b)=>a.score-b.score)[0];
  label.classList.toggle('flip',best.flip);
  label.classList.toggle('low',best.low);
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
      iconButton('locate','orbit','Find '+escapeText(t.name)+' in Orbits',18,`data-value="${mix.indexOf(t)}"`):''}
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

function nowView() {
  const t = player.track;
  const r = recordsByKey.get(t.art);
  return `<div class="now-layout">
    <div class="sleeve">${artwork(t)}</div>
    <div class="readout">
      <div class="eyebrow"><i class="hatch"></i> Now playing</div>
      <h1>${t.name}</h1>
      <div class="byline">${r?`<button data-do="artist" data-value="${r.artist}">${t.artist}</button>
        <b>·</b><button data-do="record" data-value="${t.art}">${r.title}</button>`:t.artist}</div>
      <div class="facts">
        <div>Source <span>FLAC &nbsp; ${t.format || '24/44.1'}</span></div>
        <div>Mode <span>● Bit-perfect</span></div>
        <div>Output <span>Sample device</span></div>
      </div>
      <div class="row-actions">
        <button class="action" data-do="lyrics">${icon('lyrics',15)}Lyrics</button>
        <button class="action" data-do="queue">${icon('queue',16)}Queue</button>
        ${loveButton(t)}
      </div>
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


// Artist art can be swapped without changing the house type or other artists.
const artistProfiles = {
  Radiohead: {place:'Oxford, UK', key:'kid', face:'dots', members:[
    ['Thom Yorke','Vocals, guitar'], ['Jonny Greenwood','Guitar, keyboards'],
    ['Colin Greenwood','Bass'], ['Philip Selway','Drums'], ['Ed O’Brien','Guitar, vocals'],
  ]},
  'Balu Brigada': {place:'Auckland, NZ', key:'portal', face:'serif', members:[
    ['Henry Beasley','Vocals, guitar'], ['Pierre Beasley','Vocals, bass'],
  ]},
};
const artistNames = Object.keys(artistProfiles);
function artistView(v) {
  const p = artistProfiles[v.artist];
  const releases = records.filter(r=>r.artist===v.artist).sort((a,b)=>b.year-a.year);
  const art = p.cover ? `<img src="${p.cover}" alt="">` : v.pair==='2' ? cover(p.key) :
    '<canvas class="landscape" aria-hidden="true"></canvas>';
  const face = v.lettering==='artist' ? (p.font?'custom':p.face) : 'house';
  return `<div class="artist-layout">
    <div class="artist-banner" data-face="${face}" style="--artist-font:Artist${artistNames.indexOf(v.artist)}">
      <div class="artist-art">${art}</div>
      <div class="artist-top">
        <div class="eyebrow"><i class="hatch"></i>Artists</div>
        <div class="spacer"></div>
        ${artistNames.map(name=>`<button data-do="artist" data-value="${name}" aria-pressed="${v.artist===name}">${name}</button>`).join('')}
      </div>
      <h1>${v.artist}</h1>
      <div class="byline">${p.place}<b>·</b>${releases.length} ${releases.length===1?'release':'releases'}</div>
      <div class="row-actions">
        <button class="listen" data-do="artist-play">${icon('play',15)}Play artist</button>
        <button class="action" data-do="screen" data-value="A8">${icon('link',15)}Credits</button>
        <button class="action" data-do="customise">${icon('edit',15)}Artwork & type</button>
      </div>
    </div>
    <div class="releases">
      ${releases.length===1?`<div class="highlight">
        <button class="release-feature" data-do="record" data-value="${releases[0].key}">
          <span class="sleeve">${cover(releases[0].key)}</span>
          <span><small class="eyebrow">Featured release</small>
            <strong>${releases[0].title}</strong><small>${releases[0].year}</small></span>
        </button>
        <div class="top-tracks">${songRows(releases[0].songs.slice(0,3),'highlight')}</div>
      </div>`:`<div class="eyebrow">Discography</div>${albumShelf(null,releases)}`}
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
    ['screen','A2','Orbits','orbit'], ['screen','A3','Now playing','play'], ['queue','','Queue','queue'],
    ['lyrics','','Lyrics','lyrics'], ['screen','A7','History','history'], ['stats','','Stats','bars'],
  ]],
  ['Library', [
    ['screen','A5','Albums','disc'], ['screen','A4','Artists','artist'], ['screen','playlist','Playlists','music'],
    ['loved','','Loved tracks','heart'], ['screen','A8','People & credits','link'], ['connections','','Connections','globe'],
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
        <button class="logotype" data-do="screen" data-value="A2" aria-label="Atlas home">${icon('orbit',30)}Atlas</button>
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
    ${v.player?playerBar():''}
  </div>`;
}
