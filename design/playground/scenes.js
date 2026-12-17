'use strict';

// Local fixtures only. The clock and queue are interactive but never produce audio.
const mix = [
  ['Golden Gate Girl','Balu Brigada','portal',198,0,2025],
  ['Weird Fishes/Arpeggi','Radiohead','rainbows',318,0,2007],
  ['Two Thousand and Seventeen','Four Tet',null,252,1,2017],
  ['All I Need','Radiohead','rainbows',228,0,2007],
  ['Daydreaming','Radiohead',null,384,2,2016],
  ['Roads','Portishead',null,305,1,1994],
  ['Nude','Radiohead','rainbows',255,0,2007],
  ['La femme d’argent','Air',null,428,1,1998],
  ['The Smoke','The Smile',null,219,0,2022],
  ['Lotus Flower','Radiohead','limbs',301,1,2011],
  ['Sunset Lover','Petit Biscuit',null,237,1,2015],
  ['Lover, You Should’ve Come Over','Jeff Buckley',null,404,0,1994],
  ['On Melancholy Hill','Gorillaz',null,233,3,2010],
  ['Treefingers','Radiohead','kid',222,2,2000],
  ['A Walk','Tycho',null,317,2,2011],
  ['So We Won’t Forget','Khruangbin',null,299,4,2020],
  ['Everything In Its Right Place','Radiohead','kid',251,1,2000],
  ['Time Moves Slow','BADBADNOTGOOD',null,273,4,2016],
  ['Space Song','Beach House',null,320,3,2015],
  ['No Surprises','Radiohead','computer',229,0,1997],
  ['Cherry-coloured Funk','Cocteau Twins',null,192,3,1990],
  ['The National Anthem','Radiohead','kid',351,4,2000],
  ['An Ending (Ascent)','Brian Eno',null,266,2,1993],
  ['High and Dry','Radiohead','bends',257,0,1995],
].map(([name,artist,art,length,genre,year]) => ({name,artist,art,length,genre,year}));

const album = [
  ['15 Step',237], ['Bodysnatchers',242], ['Nude',255], ['Weird Fishes/Arpeggi',318],
  ['All I Need',228], ['Faust Arp',129], ['Reckoner',290], ['House of Cards',328],
  ['Jigsaw Falling Into Place',249], ['Videotape',280],
].map(([name,length]) => mix.find(t => t.name === name) ||
  {name, length, artist:'Radiohead', art:'rainbows', genre:0, year:2007});

const december = [
  {name:'Lights Burn Dimmer', artist:'Fred again.. & Jamie T', plays:16, format:'24/192', rate:3333, length:260},
  {name:'Down Is the New Up', artist:'Radiohead', art:'rainbows', plays:8, format:'24/44.1', rate:1629, length:299},
  {name:'Breakfast in America', artist:'Supertramp', plays:23, format:'16/44.1', rate:1001, length:159},
];
const tracks = [...new Set([...mix,...album,...december])];
const playlist = {name:'December', art:'portal', folder:'Playlists', removed:false};
const player = {
  track: mix[1], playing: false, seconds: 84, loved: new Set([december[0]]),
  upNext: [...mix.slice(2),mix[0]], history: [], mixGenre: null,
};
function duration(s) {
  return Math.floor(s/60) + ':' + String(Math.floor(s%60)).padStart(2,'0');
}
function summary(list) {
  const minutes = Math.round(list.reduce((time,t) => time+t.length,0) / 60);
  return `${list.length} tracks <b>·</b> ${minutes >= 60 ? Math.floor(minutes / 60)+' hr ' : ''}${minutes % 60} min`;
}
function artwork(track) {
  return track.art ? cover(track.art) : `<span class="placeholder">${icon('music',26)}</span>`;
}
function loveButton(track) {
  const loved = player.loved.has(track);
  return iconButton('love','heart',(loved?'Unlove ':'Love ') + escapeText(track.name),18,
    `data-track="${tracks.indexOf(track)}" aria-pressed="${loved}"`);
}
function playerBar() {
  const t = player.track;
  const wave = randomSource(tracks.indexOf(t)+16);
  const bars = Array.from({length:106}, (_,i) =>
    `<i style="height:${10+wave()*45+Math.sin(i*.25)**2*45}%"></i>`).join('');
  return `<div class="ma-player">
    <button class="track-button" data-do="screen" data-value="A3" title="Now playing">
      <span class="cover">${artwork(t)}</span>
      <span class="detail"><strong>${t.name}</strong><span>${t.artist}</span></span>
    </button>
    ${loveButton(t)}
    <div class="transport">
      ${iconButton('prev','prev','Previous track',21)}
      ${iconButton('play',player.playing?'pause':'play',player.playing?'Pause demo':'Play demo',19)}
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
      <i></i>Bit-perfect
    </button>
    ${iconButton('queue','queue','Play queue',20)}
  </div>`;
}

function mixButton(v) {
  const pause = player.mixGenre===v.genre && player.playing;
  return `<button class="ma-pill play-button" data-do="mix">
    ${icon(pause?'pause':'play',16)}${pause?'Pause mix':'Play mix'}</button>`;
}

function explore(v) {
  const colours = mapColours(v);
  const list = mix.filter(t => v.genre === -1 || t.genre === v.genre);
  return `<div class="sky">
    <canvas aria-label="Drag to rotate the music map"></canvas>
    <div class="targets"></div>
    <div class="mix-title">
      <div class="eyebrow"><i></i> Made for you</div>
      <h1>Daily Mix</h1>
      <div class="mix-summary">${summary(list)}</div>
      <div class="mix-buttons">${mixButton(v)}${iconButton('shuffle','shuffle','Shuffle mix',18)}</div>
    </div>
    <div class="map-tools">
      <div class="legend">${genres.map((name,i) => `<button data-do="genre" data-value="${i}"
        aria-pressed="${v.genre===i}" class="${v.genre >= 0 && v.genre!==i ? 'dim' : ''}">
        <i style="background:${colours[i]}"></i>${name}</button>`).join('')}</div>
      <div class="zoom-buttons">
        ${iconButton('out','minus','Zoom out',15, v.zoom<=.6?'disabled':'')}
        ${iconButton('in','plus','Zoom in',15, v.zoom>=2?'disabled':'')}
        ${iconButton('center','target','Reset map position',17)}
      </div>
    </div>
  </div>`;
}

function drawStars(scene,v) {
  const canvas = scene.querySelector('canvas');
  if (!canvas) return;
  const dots = drawMap(canvas,v);
  const tag = dots.find(d => d.index===v.tag) || dots[0];
  const targets = scene.querySelector('.targets');
  targets.innerHTML = dots.map(d => {
    const t = mix[d.index];
    return `<button class="target ${d===tag?'selected':''}" data-do="star" data-value="${d.index}"
      style="left:${d.x}px;top:${d.y}px" aria-label="Select ${t.name} by ${t.artist}" title="${t.name} · ${t.artist}"></button>`;
  }).join('');
  if (!tag || !v.labels) return;
  showTag(scene,tag.index,tag.x,tag.y);
}

function showTag(scene,index,x,y) {
  const layer = scene.querySelector('.targets');
  layer.querySelector('.song-tag')?.remove();
  const t = mix[index];
  const compact = layer.clientWidth<630;
  const labelWidth = compact ? 170 : Math.max(205, Math.min(330,layer.clientWidth*.18+82));
  const flip = x>layer.clientWidth-labelWidth && x>layer.clientWidth*.5;
  const low = y < (compact ? layer.clientHeight*.69 : 147);
  layer.insertAdjacentHTML('beforeend',`<button class="song-tag ${flip?'flip':''} ${low?'low':''}"
    style="left:${x}px;top:${y}px" data-do="play-star" data-value="${index}" title="Play ${t.name} in the demo">
    <svg width="62" height="38" aria-hidden="true"><path d="M0 38L36 2H62" stroke="currentColor" stroke-width="1" fill="none"/></svg>
    <span><strong>${t.name}</strong>${t.artist}</span>
  </button>`);
}

function songRows(list, mode='album') {
  return list.map((t,i) => `<div class="song-row ${player.track===t?'current':''}" data-mode="${mode}">
    <button data-do="track" data-mode="${mode}" data-value="${tracks.indexOf(t)}" data-index="${i}">
      <span class="number">${player.track===t && player.playing ? icon('play',13) : String(i+1).padStart(2,'0')}</span>
      <span class="cut">${t.name}</span>
      ${mode==='album'?'':`<span class="artist cut">${t.artist}</span>`}
      <span class="length">${duration(t.length)}</span>
      ${mode!=='playlist'?'':`<span class="plays">${t.plays}</span>
        <span class="sample">FLAC ${t.format} <small>${t.rate} kbps</small></span>`}
    </button>${loveButton(t)}
  </div>`).join('');
}
function albumView() {
  return `<div class="album-layout">
    <div class="sleeve">${cover('rainbows')}</div>
    <div class="record">
      <div class="eyebrow">Album // 2007</div>
      <h1>In Rainbows</h1>
      <div class="byline"><button data-do="screen" data-value="A4">Radiohead</button><b>·</b>${summary(album)}</div>
      <div class="track-list">${songRows(album)}</div>
    </div>
  </div>`;
}
function nowView() {
  const t = player.track;
  return `<div class="now-layout">
    <div class="sleeve">${artwork(t)}</div>
    <div class="readout">
      <div class="eyebrow">[ Now playing ]</div>
      <h1>${t.name}</h1><div class="byline">${t.artist}</div>
      <div class="facts">
        <div>Source <span>FLAC &nbsp; ${t.format || '24/44.1'}</span></div>
        <div>Mode <span class="perfect">● Bit-perfect</span></div>
        <div>Output <span>Sample device</span></div>
      </div>
    </div>
  </div>`;
}
function artistView() {
  return `<div class="artist-layout">
    <div class="eyebrow">Artist // Oxford, UK</div>
    <h1>Radiohead</h1>
    <div class="byline">10 albums <b>·</b> 127 tracks <b>·</b> 2,306 plays</div>
    <div class="discography">
      ${['pablo','bends','computer','kid','amnesiac','thief','rainbows','limbs'].map(key =>
        `<button data-do="record" data-value="${key}" title="${records[key]}">${cover(key)}</button>`).join('')}
    </div>
    <button class="ma-btn" data-do="screen" data-value="A8">Credits ${icon('external',14)}</button>
  </div>`;
}
const records = {
  pablo:'Pablo Honey', bends:'The Bends', computer:'OK Computer', kid:'Kid A',
  amnesiac:'Amnesiac', thief:'Hail to the Thief', rainbows:'In Rainbows', limbs:'The King of Limbs',
};

function playlistView() {
  if (playlist.removed) return `<div class="empty"><h1>Playlist removed</h1>
    <button class="ma-btn" data-do="restore-playlist">Undo</button></div>`;
  const actions = [
    ['list-play','play','Play'],['list-next','playNext','Play Next'],['list-last','playLast','Play Last'],
    ['list-edit','edit','Edit'],['list-delete','trash','Delete'],
  ];
  return `<div class="list-layout">
    <div class="list-heading">
      ${playlist.art ? `<div class="sleeve">${playlist.art.startsWith('blob:')?
        `<img src="${playlist.art}" alt="">`:cover(playlist.art)}</div>` : ''}
      <div class="list-facts">
        <div class="eyebrow">${escapeText(playlist.folder)} // 03 tracks</div>
        <h1>${escapeText(playlist.name)}</h1>
        <div class="list-actions">${actions.map(([action,ico,label]) =>
          iconButton(action,ico,label,20)).join('')}</div>
      </div>
      <button class="ma-btn" data-do="queue">Queue (${player.upNext.length})</button>
    </div>
    <div class="track-list">
      <div class="row-head"><span>#</span><span>Title</span><span class="artist">Artist</span><span>Time</span>
        <span>Plays</span><span>Sample / Bitrate</span><span aria-label="Loved">${icon('heart',14)}</span></div>
      ${songRows(december,'playlist')}
    </div>
  </div>`;
}

function statsView(v) {
  const colour = mapColours(v);
  const rand = randomSource(111);
  let minutes = 0;
  const days = Array.from({length:364},(_,i) => {
    const time = Math.round(rand()**2 * 320);
    minutes += time;
    const index = Math.floor(rand()**2*5);
    const date = new Date(Date.UTC(2026,0,i+1)).toLocaleString('en-GB',{month:'short',day:'numeric',timeZone:'UTC'});
    const label = `${date} · ${time} min · ${genres[index]}`;
    return `<i style="background:${colour[index]};opacity:${.10+time/356}" data-day="${label}" title="${label}"></i>`;
  });
  const bars = Array.from({length:24},(_,i) => {
    const amount = Math.round(6 + Math.sin((i-4)*.2)**2 * (40+rand()*50));
    return `<i style="height:${amount}%;background:${colour[i%5]}" data-day="${i}h · ${amount} plays"></i>`;
  });
  return `<div class="stats-layout">
    <div class="eyebrow">Listening history // 2026</div>
    <h1>${Math.round(minutes/60).toLocaleString('en-GB')} Hours</h1>
    <div class="stats-head"><span>Jan</span><span>Apr</span><span>Jul</span><span>Oct</span><span>Dec</span></div>
    <div class="calendar">${days.join('')}</div>
    <div class="stats-footer"><div class="bars">${bars.join('')}</div>
      <span class="day">Hover over a day or hour</span>
    </div>
  </div>`;
}

// Portrait centres in A8a, the original web credits tree.
const members = [
  ['Thom Yorke','Vocals, guitar',302,340,52,22],
  ['Jonny Greenwood','Guitar, keyboards',231,335,79,40],
  ['Colin Greenwood','Bass',181,390,70,78],
  ['Philip Selway','Drums',266,281,31,76],
  ["Ed O’Brien",'Guitar, vocals',160,322,22,35],
];

function peopleView() {
  return `<div class="credits-layout">
    <div class="eyebrow">Credits // Members</div>
    <svg class="network" width="100%" height="100%" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      ${members.map(([, , , ,x,y]) => `<line x1="50" y1="50" x2="${x}" y2="${y}" vector-effect="non-scaling-stroke" />`).join('')}
    </svg>
    <button class="band" data-do="screen" data-value="A4">Radiohead</button>
    ${members.map(([name,role,cx,cy,x,y],i) => `<button data-do="person" data-value="${i}"
      class="person" style="left:${x}%;top:${y}%" title="${name} · ${role}">
      ${crop(themeIndex.get('A8'),[cx-16,cy-16,32,32])}<span>${name}</span></button>`).join('')}
  </div>`;
}
const menuItems = [
  ['A1','Explore','globe'],['A5','Albums','image'],['playlist','Playlists','queue'],
  ['A4','Artists','music'],['A2','Decades','target'],['A7','History','sliders'],
  ['A8','Credits','link'],['A3','Now playing','play'],
];
function menuView() {
  return `<div class="menu-layout">
    <label class="search-input">${icon('search')}<input type="search" placeholder="Search tracks or artists" aria-label="Search demo tracks" data-filter></label>
    <div class="menu-grid">${menuItems.map(([id,name,ico]) =>
      `<button data-do="screen" data-value="${id}">${icon(ico,23)}<strong>${name}</strong></button>`).join('')}</div>
    <div class="results" hidden></div>
  </div>`;
}

const screens = {
  A1: explore, A2: explore, A3: nowView, A4: artistView, A5: albumView,
  A6: albumView, A7: statsView, A8: peopleView, A9: menuView, playlist: playlistView,
};

function sceneView(v, compare = false) {
  const nav = [
    ['A1','Explore'],['A5','Albums'],['playlist','Playlists'],['A4','Artists'],['A7','History'],
  ];
  const selected = ({A2:'A1',A6:'A5',A8:'A4'})[v.id] || v.id;
  const ambient = v.pair==='1' || (v.id==='A3' && !v.paper);
  return `<div class="scene ma-root ${v.paper?'paper':''} ${v.player?'with-player':''} ${v.labels?'':'no-labels'}"
    data-id="${v.id}" data-pair="${v.pair}" style="--type:${v.type/100};--glow:${v.glow/100};--spacing:${v.spacing/100}"
    ${compare?'inert':''}>
    ${ambient?`<div class="ambient">${v.id==='A3'?artwork(player.track):cover('rainbows')}</div>`:''}
    <div class="scene-nav">
      ${iconButton('screen','menu','Browse and search',18,'data-value="A9"')}
      ${nav.map(([key,label]) => `<button data-do="screen" data-value="${key}" aria-pressed="${selected===key}">${label}</button>`).join('')}
      <div class="spacer"></div>
      ${iconButton('find','search','Search tracks',17)}
      ${iconButton('expand',expanded?'shrink':'expand',expanded?'Exit preview':'Expand preview',17)}
    </div>
    <div class="scene-body">${screens[v.id](v)}</div>
    ${v.player?playerBar():''}
  </div>`;
}
