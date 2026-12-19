'use strict';

const themeIndex = new Map(themes.map(t => [t.id, t]));
const atlasThemes = themes.filter(t => t.pairs);
const inspirations = themes.filter(t => !t.pairs);
const pictures = new Map(themes.flatMap(t => t.pictures.map(([id, name, ...box]) =>
  [id, { id, name, box, theme: t }])));

const packed = JSON.parse(document.getElementById('packed').textContent);
document.getElementById('packed').remove();
function asset(path) {
  if (!packed[path]) return path;
  // Use just one URL per sheet, even when many crops are visible in the portable file.
  if (Array.isArray(packed[path])) {
    const [type, data] = packed[path];
    const raw = atob(data);
    const bytes = new Uint8Array(raw.length);
    for (let i=0; i<raw.length; i++) bytes[i]=raw.charCodeAt(i);
    packed[path] = URL.createObjectURL(new Blob([bytes], {type}));
  }
  return packed[path];
}

function escapeText(value) {
  return String(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;').replaceAll("'", '&#39;');
}

function crop(theme, box, label = '', fit = 'slice') {
  const alt = label ? `role="img" aria-label="${escapeText(label)}"` : 'aria-hidden="true"';
  const [x,y,w,h] = box;
  // The portable version can include the individual originals. Their sheet
  // positions stay the coordinate system for record sleeves and thumbnails.
  const source = theme.pictures.find(([id,,a,b,c,d]) =>
    packed[id] && x>=a && y>=b && x+w<=a+c && y+h<=b+d);
  let img;
  if (source) {
    const [id,,a,b,c,d] = source;
    img = `<image href="${asset(id)}" x="${a}" y="${b}" width="${c}" height="${d}" preserveAspectRatio="none"/>`;
  } else {
    img = `<image href="${asset('../themes/' + theme.sheet)}" width="1600" height="${theme.height}"/>`;
  }
  // An inner viewport clips neighbouring pictures when a portrait is letterboxed.
  return `<svg class="crop" ${alt} viewBox="0 0 ${w} ${h}" preserveAspectRatio="xMidYMid ${fit}">
    <svg width="${w}" height="${h}" viewBox="${box.join(' ')}" overflow="hidden">${img}</svg>
  </svg>`;
}

function picture(id, box) {
  const p = pictures.get(id);
  return crop(p.theme, box || p.box, p.name);
}

function cuePreview(id) {
  const p=pictures.get(id);
  if (id==='A9d') return picture(id,[65,967,185,101]);
  return crop(p.theme,p.box,'',id==='A3d'||id==='A3a'||id==='A5b'?'meet':'slice');
}

// A private export can supply full-size covers, portraits and transparent logos.
// In the repository the sleeves come from the supplied ATLAS reference sheets.
function catalogImage(id,ext='jpg') {
  const key = 'catalog/'+id+'.'+ext;
  return packed[key] ? asset(key) : '';
}
const covers = {
  portal: [61,235,121], rainbows: [394,859,149], computer: [560,632,149],
  amnesiac: [61,859,149], bends: [394,632,149], kid: [728,632,149],
  thief: [228,859,149], pablo: [228,632,149], limbs: [728,859,149],
};
function cover(id) {
  const src = catalogImage(id);
  if (src) return `<img class="crop" src="${src}" alt="">`;
  if (id==='moon') return `<svg class="crop" aria-hidden="true" viewBox="0 0 200 200">
    <rect width="200" height="200" fill="#d0d1cd"/>
    <g font-family="IBM Plex Mono,monospace" fill="#252729" font-size="12">
      <text x="12" y="24">RADIOHEAD</text><text x="12" y="184">A MOON SHAPED POOL</text>
    </g><circle cx="100" cy="100" r="52" fill="#343536"/>
    <circle cx="115" cy="94" r="47" fill="#d0d1cd"/></svg>`;
  const [x,y,w] = covers[id];
  return crop(themeIndex.get('A5'), [x,y,w,w]);
}

const icons = {
  network: '<circle cx="12" cy="5" r="3"/><circle cx="5" cy="18" r="3"/><circle cx="19" cy="18" r="3"/><path d="m6.5 15.4 4-7.8m3 0 4 7.8M8 18h8"/>',
  panels: '<rect x="3" y="3" width="18" height="18" rx="1.5"/><path d="M15 3v18M3 15h12"/>',
  grid: '<path d="M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z"/>',
  bookmark: '<path d="M5.5 3h13v18L12 17l-6.5 4z"/>',
  compare: '<path d="M9 4H3v16h6M15 4h6v16h-6M12 2v20"/>',
  plus: '<path d="M5 12h14M12 5v14"/>',
  minus: '<path d="M5 12h14"/>',
  sliders: '<path d="M3 7h3m5 0h10M3 17h10m5 0h3"/><circle cx="8.5" cy="7" r="2.5"/><circle cx="15.5" cy="17" r="2.5"/>',
  reset: '<path d="M3.5 5v5h5M4 10a8.3 8.3 0 1 1 1 7"/>',
  close: '<path d="m5 5 14 14M19 5 5 19"/>',
  arrow: '<path d="M4 12h15m-6-6 6 6-6 6"/>',
  back: '<path d="M20 12H5m6-6-6 6 6 6"/>',
  external: '<path d="M5 19 19 5M7 5h12v12"/>',
  down: '<path d="m5 9 7 7 7-7"/>',
  right: '<path d="m9 5 7 7-7 7"/>',
  left: '<path d="m15 5-7 7 7 7"/>',
  expand: '<path d="M3 9V3h6M15 3h6v6M21 15v6h-6M9 21H3v-6"/>',
  shrink: '<path d="M9 3v6H3M15 3v6h6M21 15h-6v6M3 15h6v6"/>',
  target: '<circle cx="12" cy="12" r="7.5"/><path d="M12 1.5v5M12 17.5v5M1.5 12h5M17.5 12h5"/><circle cx="12" cy="12" r="1.3"/>',
  play: '<path fill="currentColor" stroke="none" d="M6 3 21 12 6 21Z"/>',
  pause: '<path fill="currentColor" stroke="none" d="M5 4h5v16H5zM14 4h5v16h-5z"/>',
  prev: '<path fill="currentColor" stroke="none" d="M5 5h2.2v14H5zM19 5 8 12l11 7Z"/>',
  next: '<path fill="currentColor" stroke="none" d="M17 5h2.2v14H17zM5 5l11 7-11 7Z"/>',
  shuffle: '<path d="M3 6h2c6 0 7 12 13 12h3M3 18h2q2.5 0 5-3M14 9q2-3 4-3h3M18 3l3 3-3 3m0 6 3 3-3 3"/>',
  queue: '<path d="M3 5h18M3 12h10M3 19h10"/><path fill="currentColor" stroke="none" d="M16 10l7 5-7 5z"/>',
  heart: '<path d="M12 20.7 4 13c-6.2-6.3 2.5-13.6 8-7 5.5-6.6 14.2.7 8 7z"/>',
  menu: '<path d="M2 6h20M2 12h20M2 18h14"/>',
  search: '<circle cx="10" cy="10" r="7"/><path d="m15 15 6 6"/>',
  download: '<path d="M12 2v13m-5-5 5 5 5-5M4 16v5h16v-5"/>',
  upload: '<path d="M12 15V2m-5 5 5-5 5 5M4 16v5h16v-5"/>',
  check: '<path d="m4 12 5 5L20 6"/>',
  trash: '<path d="M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7v1"/>',
  link: '<path d="m9 15 6-6M10 7l2-2c6-6 13 1 7 7l-2 2M7 10l-2 2c-6 6 1 13 7 7l2-2"/>',
  music: '<path d="M10 17V5l11-2v12"/><ellipse cx="6.5" cy="17.5" rx="3.5" ry="3"/><ellipse cx="17.5" cy="15.5" rx="3.5" ry="3"/>',
};

function icon(name, size = 18) {
  return `<svg aria-hidden="true" class="icon" width="${size}" height="${size}" viewBox="0 0 24 24"
    fill="none" stroke="currentColor" stroke-width="1.65" stroke-linejoin="round">${icons[name]}</svg>`;
}

function iconButton(action, name, label, size = 18, extra = '') {
  return `<button type="button" class="icon-button" data-do="${action}" aria-label="${label}"
    title="${label}" ${extra}>${icon(name,size)}</button>`;
}

Object.assign(icons, {
  playNext: '<path d="M3 5h18M3 11h7M3 17h7"/><path fill="currentColor" stroke="none" d="M14 8l8 5-8 5z"/>',
  playLast: '<path d="M3 5h18M3 11h18M3 17h8"/><path fill="currentColor" stroke="none" d="M14 13l8 5-8 5z"/>',
  edit: '<path d="m4 15 12-12 5 5L9 20l-6 1zM13 6l5 5"/>',
  image: '<rect x="3" y="3" width="18" height="18"/><circle cx="9" cy="9" r="2"/><path d="m3 19 6-5 3 3 4-5 5 5"/>',
  folder: '<path d="M2 5h8l2 3h10v12H2z"/>',
  hide: '<path d="M2 2l20 20M9 5c5-2 10 1 13 7-1 2-2 3-3 4M5 7c-1 1-2 2-3 5 4 7 9 9 14 6M9 9a4 4 0 0 0 6 6"/>',
});

Object.assign(icons, {
  star: '<path d="m12 2 3 6.3 7 .95-5 4.9 1.2 7-6.2-3.3-6.2 3.3 1.2-7-5-4.9 7-.95Z"/>',
  rings: '<ellipse cx="12" cy="12" rx="10.5" ry="7.5"/><ellipse cx="12" cy="12" rx="6" ry="4"/><circle cx="12" cy="12" r=".8"/>',
  groups: '<circle cx="8" cy="8" r="3"/><circle cx="17.5" cy="12" r="3.8"/><circle cx="9" cy="18" r="2.4"/><circle cx="16" cy="4" r=".65"/><circle cx="3" cy="13" r=".65"/><circle cx="16" cy="20" r=".65"/>',
  studio: '<path stroke-width="2.8" d="M1 20 9 4M7 20l8-16m-2 16 8-16"/>',
  history: '<path d="M3 5v5h5M4 9a9 9 0 1 1 0 6M12 6v6l4 2"/>',
  more: '<path stroke-width="3.2" stroke-linecap="round" d="M5 12h.1M12 12h.1M19 12h.1"/>',
  signal: '<path d="M2 10v4m4-8v12m4-16v20m4-16v12m4-10v8m4-6v4"/>',
  lyrics: '<path d="M3 4h18M3 10h12M3 16h18M3 22h10"/>',
  disc: '<circle cx="12" cy="12" r="9.6"/><circle cx="12" cy="12" r="2.1"/><path d="M5.6 12a6.5 6.5 0 0 1 6.5-6.5"/>',
  artist: '<circle cx="12" cy="7.5" r="4.7"/><path d="M3.5 21a8.5 7.6 0 0 1 17 0"/>',
  inbox: '<path d="M2 13 6 4h12l4 9v6H2zm0 0h6l2 3h4l2-3h6"/>',
  tools: '<path d="M2 12h5L10 4l4 16 3-8h5"/>',
  calendar: '<path d="M3 5h18v16H3zM7 2v6M17 2v6M3 11h18"/>',
  bars: '<path stroke-width="2.4" d="M4 19v-8m5 8V4m6 15V8m5 11v-5"/>',
});
