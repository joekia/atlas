'use strict';

// Local timing studies only. These original lines are explicitly labelled
// in the view. A timed file picked by the reviewer follows just that track.
let playingOrigin='A2';
const lyricFiles=new Map();
const sampleLines=[
  ['Red tail lights along the bay','The windows catch the sun','Our shadows on the overpass',
    'Are racing us back home','If you get there first','Leave the radio on',
    'I can hear it from the road','I can hear it all night long'],
  ['I kept a key to the old room','And a photograph of snow','The first train of the morning',
    'Shook the water in the glass','When the light came through','It fell across the floor',
    'I could see the whole city','In a square of blue','We stood there for a minute',
    'Listening to the street','The sound of someone leaving','And the door swinging free'],
  ['I know the way by heart','Every corner, every turn','The boats are coming in',
    'One by one','And when the rooftops glow','The lights across the harbour',
    'Draw a line between us','All the way back home'],
];
function sampleCues(t) {
  const lines=sampleLines[trackIndex.get(t)%sampleLines.length];
  const result=[];
  for (let time=0,i=0;time<t.length;i++) {
    result.push({time,text:lines[i%lines.length]});
    time += [4,5,4,5,6,6][i%6];
  }
  return result;
}

function lyricTime(value) {
  if (!value) return NaN;
  if (/^\d+(?:\.\d+)?m?s$/.test(value)) return parseFloat(value)/(value.endsWith('ms')?1000:1);
  if (!/^(?:\d+:)?\d+:[0-5]\d(?:\.\d+)?$/.test(value)) return NaN;
  return value.split(':').reduce((s,n)=>s*60+Number(n),0);
}
function lrcCues(raw) {
  const offset=Number(raw.match(/\[offset:([+-]?\d+)\]/i)?.[1] || 0)/1000;
  const cues=[];
  for (const row of raw.split(/\r?\n/)) {
    const stamps=[...row.matchAll(/\[(\d+:\d\d(?:\.\d+)?)\]/g)];
    if (!stamps.length) continue;
    const last=stamps.at(-1);
    const text=row.slice(last.index+last[0].length).trim();
    for (const [,stamp] of stamps) cues.push({time:Math.max(0,lyricTime(stamp)-offset),text});
  }
  return cues;
}
function ttmlCues(raw) {
  // Only extract plain text and line start times. Never mount imported markup.
  if (/<!DOCTYPE|<!ENTITY/i.test(raw)) return [];
  const doc=new DOMParser().parseFromString(raw,'application/xml');
  if (doc.querySelector('parsererror')) return [];
  return Array.from(doc.getElementsByTagNameNS('*','p'),p=>({
    time:lyricTime(p.getAttribute('begin')||p.querySelector('[begin]')?.getAttribute('begin')),
    text:p.textContent.replace(/\s+/g,' ').trim(),
  }));
}
function timedCues(raw,length) {
  const cues=raw.trimStart().startsWith('<')?ttmlCues(raw):lrcCues(raw);
  return cues.filter(c=>c.text && c.time>=0 && c.time<length).sort((a,b)=>a.time-b.time);
}

function chooseLyrics() {
  const t=player.track;
  const input=document.createElement('input');
  input.type='file';
  input.accept='.lrc,.ttml,.xml';
  input.onchange=async()=>{
    const file=input.files[0];
    if (!file) return;
    try {
      if (file.size>1024*1024) throw Error();
      const cues=timedCues(await file.text(),t.length);
      if (!cues.length) throw Error();
      lyricFiles.set(t,cues);
      if (player.track===t) renderPreview();
      announce('Timed lyrics linked to '+t.name+' for this session');
    } catch {
      pop('No timed lines found','<p>Choose a timed LRC or TTML file up to 1 MB with lines inside the track duration.</p>');
    }
  };
  input.click();
}

function nowView() {
  const t=player.track;
  const r=recordsByKey.get(t.art);
  const own=lyricFiles.has(t);
  const cues=lyricFiles.get(t)||sampleCues(t);
  return `<div class="now-layout" data-playing="${trackIndex.get(t)}">
    <div class="readout">
      ${r?`<button class="sleeve" data-do="record" data-value="${r.key}" title="Open ${r.title}" aria-label="Open ${r.title} in Albums">${artwork(t)}</button>`
        :`<div class="sleeve">${artwork(t)}</div>`}
      <div class="song-heading">
        <h1>${escapeText(t.name)}</h1>${loveButton(t)}
      </div>
      <div class="byline">
        ${artistNames.includes(t.artist)?`<button data-do="artist" data-value="${t.artist}">${t.artist}</button>`:escapeText(t.artist)}
        <b>·</b>
        ${r?`<button data-do="record" data-value="${r.key}">${r.title}</button>`:escapeText(t.album)}
      </div>
    </div>
    <section class="verse" aria-label="Lyrics">
      <div class="verse-heading">
        <div class="eyebrow">${icon('lyrics',16)}Lyrics</div>
        <span>${own?'Local file':'Sample text'}</span>
        <span class="spacer"></span>
        <button class="action follow" data-do="follow" hidden>Follow</button>
        ${own?iconButton('clear-lyrics','reset','Restore sample text',16):''}
        ${iconButton('load-lyrics','upload','Choose a local LRC or TTML file',17)}
      </div>
      <div class="verse-scroll" aria-label="Choose a line to seek">
        ${cues.map(c=>`<button data-do="cue" data-value="${c.time}" tabindex="-1" title="Jump to ${duration(c.time)}">
          <span>${escapeText(c.text)}</span></button>`).join('')}
      </div>
      <button class="signal-path" data-do="format" title="Open audio controls">
        <span>${icon('signal',17)}<strong data-mode-label>${signalMode()}</strong></span>
        <span class="spacer"></span>
        <span>FLAC &nbsp; ${(t.format||'24/44.1').replace('/',' bit &nbsp; ')} kHz</span>
        ${icon('right',14)}
      </button>
    </section>
  </div>`;
}

// Follow the clock until the user scrolls away. Only centre on a cue change,
// so a paused player never fights a reader looking ahead.
function syncLyrics(force=false) {
  for (const verse of $$('.verse',preview)) {
    const pane=$('.verse-scroll',verse);
    const index=pane.dataset.index;
    const time=player.seconds;
    const lines=pane.children;
    let active=Number(index??-1);
    if (!force && index!==undefined &&
      (active<0 || +lines[active].dataset.value<=time) &&
      (active+1===lines.length || +lines[active+1].dataset.value>time)) continue;
    if (active>=0) lines[active].removeAttribute('aria-current');
    lines[Math.max(0,active)].tabIndex=-1;
    active=-1;
    while (active+1<lines.length && +lines[active+1].dataset.value<=time) active++;
    pane.dataset.index=active;
    const focus=lines[Math.max(0,active)];
    focus.tabIndex=0;
    if (active>=0) focus.setAttribute('aria-current','true');
    if (!$('.follow',verse).hidden) continue;
    const top=focus.offsetTop+(focus.offsetHeight-pane.clientHeight)/2;
    const smooth=index!==undefined && !force && !matchMedia('(prefers-reduced-motion: reduce)').matches;
    pane.scrollTo({top,behavior:smooth?'smooth':'instant'});
  }
}
function followLyrics() {
  for (const button of $$('.follow',preview)) button.hidden=true;
  syncLyrics(true);
}
function bindLyrics() {
  function browse(pane) {
    $('.follow',pane.closest('.verse')).hidden=false;
  }
  for (const event of ['wheel','touchmove']) {
    preview.addEventListener(event,e=>{
      const pane=e.target.closest('.verse-scroll');
      if (pane) browse(pane);
    },{passive:true});
  }
  preview.addEventListener('keydown',e=>{
    const line=e.target.closest('[data-do=cue]');
    if (!line) return;
    const pane=line.parentElement;
    const target={ArrowUp:line.previousElementSibling,ArrowDown:line.nextElementSibling,
      Home:pane.firstElementChild,End:pane.lastElementChild}[e.key];
    if (!target) return;
    e.preventDefault();
    browse(pane);
    target.focus({preventScroll:true});
    pane.scrollTop=target.offsetTop+(target.offsetHeight-pane.clientHeight)/2;
  });
}
