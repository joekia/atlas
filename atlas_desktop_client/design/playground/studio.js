'use strict';

const $ = (selector,root=document) => root.querySelector(selector);
const $$ = (selector,root=document) => [...root.querySelectorAll(selector)];
const header = $('#header');
const preview = $('#preview');
const inspector = $('#inspector');
const library = $('#library');
const dialog = $('#dialog');
const statusBox = $('#status');
let messageTimer;

function announce(text) {
  clearTimeout(messageTimer);
  statusBox.textContent = text;
  statusBox.classList.add('visible');
  messageTimer = setTimeout(() => statusBox.classList.remove('visible'), 3500);
}

let view = preset('A2');
let page = 'playground';
let menuOrigin = 'A2';
let expanded = false;
let adjusting = window.innerWidth>=1230;
let comparison = null;
let divider = 50;
let saved = [];
let additions = [];
let filter = 'chosen';
let sourceFocus = '';
let lightbox = null;
const drafts = new Map();
const reduceMotion=matchMedia('(prefers-reduced-motion: reduce)');
let turnRecord, spinFrame;

function renderHeader() {
  header.innerHTML = `<div class="brand">${icon('studio',21)}<strong>Design studio</strong><span>Desktop</span></div>
    <nav aria-label="Design playground">
      ${[['playground','panels','Playground'],['moodboard','grid','Moodboard'],['saved','bookmark','Saved']]
        .map(([key,ico,name]) => `<button data-do="page" data-value="${key}" aria-current="${key===page?'page':'false'}">
          ${icon(ico,16)}${name}${key==='saved' && saved.length ? `<small>${saved.length}</small>`:''}</button>`).join('')}
    </nav>
    <div class="head-actions">
      ${page==='playground' ? `<button data-do="compare" aria-pressed="${!!comparison}" class="compare" title="Compare views">
        ${icon('compare',16)}${comparison?'End comparison':'Compare'}</button>
        <button class="secondary" data-do="adjust" aria-pressed="${adjusting}" title="Toggle adjustments">
          ${icon('sliders',17)}Adjust</button>
        <button class="primary" data-do="save">${icon('plus',16)}Save view</button>` :
        page==='moodboard' ? `<button class="primary" data-do="add">${icon('plus',18)}Add reference</button>` :
        `<button class="primary" data-do="import">${icon('upload',17)}Import view</button>`}
    </div>`;
}

function tweak(name, label, min, max, step=1, unit='%') {
  const value = view[name];
  return `<label class="adjust">${label}<output>${value}${unit}</output>
    <input aria-label="${label}" type="range" data-setting="${name}" data-unit="${unit}" min="${min}" max="${max}" step="${step}" value="${value}"
      style="--fill:${(value-min)/(max-min)*100}%"></label>`;
}
function toggle(name,label) {
  return `<button class="toggle" role="switch" aria-checked="${view[name]}" data-do="toggle" data-value="${name}">
    ${label}<i></i></button>`;
}
function palette(key) {
  return `<span class="swatches">${palettes[key].map(c=>`<i style="background:${c}"></i>`).join('')}</span>${paletteNames[key]}`;
}
function renderInspector() {
  inspector.hidden=!adjusting;
  document.body.classList.toggle('adjusting',adjusting);
  const map = view.id==='A2';
  const disc = map && view.pair==='10';
  const ambient = !!backdrop(view);
  const pair = themeIndex.get(view.pair);
  const study = directions[view.id];
  inspector.innerHTML = `<div class="inspector-title"><h2>${study.name}</h2>
    <button class="quiet" data-do="reset">${icon('reset',14)}Reset</button></div>
    ${pinnedSource()}
    <div class="controls">
      <div class="setting"><div class="pair-title"><span>Inspiration</span>
        <button data-do="details" data-value="${pair.id}">View source ${icon('external',13)}</button></div>
        <button class="pair-preview" data-do="pair" aria-label="Change inspiration">
          <span class="sample-picture">${thumbnail(pair)}</span><span>${pair.name}</span>
          ${icon('down',14)}
        </button>
      </div>
      ${map ? `<div class="setting"><span>Genre tones</span>
        <details class="choices"><summary>${palette(view.palette)}${icon('down',14)}</summary>
          <div>${Object.keys(palettes).map(k=>`<button data-do="palette" data-value="${k}">
            ${palette(k)}${k===view.palette ?icon('check',15):''}</button>`).join('')}</div>
        </details></div>`:''}
      ${disc?tweak('pitch','Viewing angle',16,90,1,'°'):''}
      ${map?tweak('density','Point density',10,100):''}
      ${map||ambient?tweak('glow',map?'Glow':'Cover glow',0,100):''}
      ${['A5','playlist','A7'].includes(view.id)?tweak('spacing','Row height',80,140,5):''}
      ${view.id==='A9'?'':tweak('type','Heading size',70,135,5)}
      ${view.id==='A4'?`<button class="secondary" data-do="customise">${icon('edit',15)}Artwork & type</button>`:''}
      ${disc?(reduceMotion.matches ? '<span class="quiet">Spin paused by Reduce Motion</span>' : toggle('spin','Spin during playback')):''}
      ${map?toggle('labels','Song labels'):''}
      ${toggle('player','Show player')}
    </div>
    <div class="pairing">
      <div class="pair-title"><span>References</span>
        <button data-do="page" data-value="moodboard">Moodboard ${icon('external',13)}</button></div>
      <div class="reference-links">${study.sources.map(key=>`<button data-do="picture" data-value="${key}"
        title="${pictures.get(key).name}"><span>${cuePreview(key)}</span><small>${key}</small></button>`).join('')}</div>
    </div>`;
}

function thumbnail(t) {
  const key = ({'3':'3c','9':'9b','10':'10b',A2:'A2b'})[t.id] || t.pictures[0][0];
  return picture(key);
}

function renderPreview() {
  const body = $('.scene-body',preview);
  const scroll = body?.scrollTop || 0;
  const id = $('.scene',preview)?.dataset.id;
  preview.innerHTML = sceneView(view) + (comparison?`
    <div class="baseline">${sceneView(comparison.view, true)}</div>
    <div class="compare-label left">A · ${escapeText(comparison.name)}</div>
    <div class="compare-label right">B · Current</div>
    <label class="divider">${icon('compare',20)}
      <input type="range" min="5" max="95" value="${divider}" aria-label="Compare views" data-split>
    </label>`:'');
  preview.style.setProperty('--split',divider+'%');
  if (view.id===id) $('.scene-body',preview).scrollTop = scroll;
  drawScenes();
  syncClock();
}
function drawScenes() {
  const scenes = $$('.scene',preview);
  turnRecord=scenes[0] && drawIllustration(scenes[0],view);
  if (scenes[1] && comparison) drawIllustration(scenes[1],comparison.view);
  syncSpin();
}

// The demo record takes three minutes to turn. Keep playback independent
// of the animation and stop the disc while a listener picks a song.
function syncSpin() {
  cancelAnimationFrame(spinFrame);
  if (!turnRecord || !view.spin || !player.playing || comparison ||
      reduceMotion.matches || document.hidden || dialog.open) return;
  const targets=$('.targets',preview);
  let last=performance.now();
  function spin(now) {
    const elapsed=Math.min(100,Math.max(0,now-last));
    last=now;
    if (!rotating && !targets.matches(':hover, :focus-within')) {
      view.rotation=(view.rotation+elapsed*TAU/180000)%TAU;
      turnRecord(view.rotation);
    }
    spinFrame=requestAnimationFrame(spin);
  }
  spinFrame=requestAnimationFrame(spin);
}
document.addEventListener('visibilitychange',syncSpin);
dialog.addEventListener('close',syncSpin);
reduceMotion.addEventListener('change',()=>{
  if (page==='playground') renderInspector();
  syncSpin();
});

function render() {
  renderHeader();
  const isPlayground = page==='playground';
  document.body.classList.toggle('expanded',isPlayground && expanded);
  $('#workbench').hidden = !isPlayground;
  library.hidden = isPlayground;
  // Release hidden canvases and inactive copies of a saved screen.
  if (isPlayground) {
    library.replaceChildren();
    renderInspector();
    renderPreview();
  } else {
    turnRecord=null;
    syncSpin();
    preview.replaceChildren();
    if (page==='moodboard') renderLibrary();
    else renderSaved();
  }
}

function openPage(key) {
  page = key;
  expanded = false;
  render();
  window.scrollTo(0,0);
}
function goScreen(id,settings={}) {
  if (id==='A9' && view.id!=='A9') menuOrigin=view.id;
  drafts.set(view.id,view);
  const next = {...(drafts.get(id) || preset(id)),player:view.player};
  if (['A4','A8'].includes(id) && view.artist) next.artist=view.artist;
  view={...next,...settings};
  if (id==='A4' && drafts.get(id)?.artist!==view.artist) {
    view.lettering=artistProfiles[view.artist].lettering || 'artist';
  }
  dialog.close();
  if (page==='playground') render();
  else openPage('playground');
}
function changeTheme(key) {
  const id = studyForSource(key);
  if (!id) return;
  const group = pictures.get(key)?.theme.id || key;
  if (key==='A1b'||key==='A2a'||key==='A2b'||key==='A2') {
    goScreen('A2',{pair:key==='A1b'?'7':'10',rotation:0,zoom:1});
  } else goScreen(id,pairOptions(id).includes(group)?{pair:group}:{});
}

function pop(title,content,kind='') {
  dialog.className = kind;
  dialog.innerHTML = `<div class="modal-title"><h2 id="dialog-title">${escapeText(title)}</h2>
    ${iconButton('close','close','Close')}</div>${content}`;
  if (!dialog.open) dialog.showModal();
  syncSpin();
  dialog.scrollTop = 0;
}

function pairDialog() {
  const theme = directions[view.id];
  const choices = pairOptions(view.id);
  pop('Inspiration for '+theme.name,`<p>${theme.description}</p><div class="pair-list">
    ${choices.map(key => {
      const t = themeIndex.get(key);
      return `<button data-do="use-pair" data-value="${key}" aria-pressed="${view.pair===key}">
        <span class="pair-thumb">${thumbnail(t)}</span>
        <span><strong>${key.padStart(2,'0')} &nbsp; ${t.name}</strong>${t.look}</span>
        ${view.pair===key ? icon('check') : icon('right',15)}</button>`;
    }).join('')}
  </div>`);
}

function syncClock() {
  syncPanels();
  for (const control of $$('[data-seek]',preview)) {
    control.value = Math.floor(player.seconds);
    control.parentElement.style.setProperty('--progress', (100*player.seconds/player.track.length)+'%');
  }
  for (const time of $$('.elapsed',preview)) time.textContent = duration(player.seconds);
}

function setExpanded(value) {
  expanded = value;
  if (value) comparison=null;
  render();
  if (value) window.scrollTo(0,0);
}
function goAction(button) {
  const {do:action,value} = button.dataset;
  if (referenceAction(action,value) || savedAction(action,value)) return;
  switch (action) {
    case 'page':
      if (value==='moodboard') sourceFocus='';
      openPage(value);
      break;
    case 'close': dialog.close(); break;
    case 'adjust': adjusting=!adjusting; render(); break;
    case 'expand': setExpanded(!expanded); break;
    case 'screen': goScreen(value==='A9' && view.id==='A9'?menuOrigin:value); break;
    case 'find': goScreen('A9'); $('[data-filter]',preview).focus(); break;
    case 'theme': changeTheme(value); break;
    case 'reset': {
      const defaults=preset(view.id);
      for (const key of ['record','artist','day','session']) {
        if (key in defaults) defaults[key]=view[key];
      }
      view=defaults;
      render();
      break;
    }
    case 'pair': pairDialog(); break;
    case 'plot':
    case 'use-pair':
      if (view.id==='A2' && (value==='7')!==(view.pair==='7')) {
        view.rotation=0;
        view.zoom=1;
      }
      view.pair=value;
      dialog.close();
      render();
      break;
    case 'palette': view.palette=value; renderInspector(); renderPreview(); break;
    case 'toggle': view[value]=!view[value]; renderInspector(); renderPreview(); break;
    case 'in':
    case 'out':
      view.zoom=Math.max(.6,Math.min(2,Math.round((view.zoom+(action==='in' ? .2 : -.2))*10)/10));
      renderPreview();
      break;
    case 'center': view.rotation=0; view.zoom=1; renderPreview(); break;
    case 'song':
      view.tag=Number(value);
      if (!view.labels) pop(mix[view.tag].name,`<p>${mix[view.tag].artist} · ${mix[view.tag].year}</p>
        <div class="button-row"><button class="primary" data-do="play-song" data-value="${value}">Play song</button></div>`);
      drawScenes();
      break;
    case 'genre':
      view.genre=view.genre===Number(value)?-1:Number(value);
      if (view.genre>=0) view.tag = mix.findIndex(t=>t.genre===view.genre);
      renderPreview();
      break;
    default: demoAction(action,button);
  }
}

document.addEventListener('click',event => {
  if (!event.target.closest('.choices')) $('.choices[open]')?.removeAttribute('open');
  const button = event.target.closest('button[data-do]');
  if (!button || button.disabled) return;
  const restore = button.matches(':focus-visible') && event.detail===0;
  const {do:name,value} = button.dataset;
  goAction(button);
  if (restore && !dialog.open && !button.isConnected) {
    const match = $$('button[data-do]').find(b=>b.dataset.do===name && b.dataset.value===value && !b.closest('[inert]'));
    match?.focus({preventScroll:true});
  }
});
dialog.addEventListener('click',event => {
  if (event.target!==dialog) return;
  const r = dialog.getBoundingClientRect();
  if (event.clientX<r.left||event.clientX>r.right||event.clientY<r.top||event.clientY>r.bottom) dialog.close();
});
dialog.addEventListener('submit',event=>{
  event.preventDefault();
  const form=event.target;
  const data=new FormData(form);
  if (form.dataset.form==='image') {
    addPicture(data,form);
    return;
  }
  const name=data.get('title').trim();
  if (!name) {
    const input=$('input',form);
    input.setCustomValidity('Enter a name');
    input.reportValidity();
    input.oninput=()=>input.setCustomValidity('');
    return;
  }
  if (form.dataset.form==='save') saveStudy({version:1,name,notes:data.get('notes').trim(),view:{...view}});
  if (form.dataset.form==='rename') {
    playlist.name=name;
    dialog.close();
    renderPreview();
  }
});
document.addEventListener('keydown',event => {
  if (!dialog.open && page==='playground' && event.key.toLowerCase()==='k' && (event.metaKey||event.ctrlKey)) {
    event.preventDefault();
    goScreen('A9');
    $('[data-filter]',preview).focus();
  }
  if (event.key==='Escape' && !dialog.open) {
    if ($('.choices[open]')) $('.choices').open=false;
    else if (page==='playground' && view.id==='A9') {
      const field=$('[data-filter]',preview);
      if (field.value) { field.value=''; filterTracks(field); }
      else goScreen(menuOrigin);
    }
    else if (expanded) setExpanded(false);
    else if (comparison) { comparison=null; render(); }
  }
  if (dialog.open && dialog.classList.contains('picture-dialog')) {
    if (event.key==='ArrowLeft') stepPicture(-1);
    if (event.key==='ArrowRight') stepPicture(1);
  }
});

function moveDivider(next) {
  divider=Math.min(95,Math.max(5,next));
  preview.style.setProperty('--split',divider+'%');
  $('[data-split]',preview).value=divider;
}
let pendingDraw;
function redraw() {
  if (pendingDraw) return;
  pendingDraw=requestAnimationFrame(()=>{pendingDraw=null; drawScenes();});
}

document.addEventListener('input',event => {
  const el = event.target;
  if (el.matches('[data-history]')) {
    $('.session-list',dialog).innerHTML=findSessions(el.value);
    return;
  }
  if (el.matches('[data-filter]')) return filterTracks(el);
  if (el.matches('[data-seek]')) {
    player.seconds=Number(el.value);
    lastTime=performance.now();
    syncClock();
  }
  if (el.matches('[data-split]')) moveDivider(Number(el.value));
  if (!el.dataset.setting) return;
  const key = el.dataset.setting;
  view[key] = Number(el.value);
  el.style.setProperty('--fill',(view[key]-el.min)/(el.max-el.min)*100+'%');
  $('output',el.parentElement).textContent=view[key]+el.dataset.unit;
  $('.scene',preview).style.setProperty('--'+key,view[key]/100);
  if (view.id==='A2') redraw();
});

let rotating;
preview.addEventListener('pointerdown',event => {
  if (event.button!==0) return;
  const handle=event.target.closest('.sky canvas,.divider');
  if (!handle) return;
  event.preventDefault();
  rotating={handle,x:event.clientX,y:event.clientY,rotation:view.rotation};
  if (turnRecord && handle.matches('canvas')) {
    const bounds=handle.getBoundingClientRect();
    const plane=discPlane(bounds.width,bounds.height,view);
    rotating.angle=(x,y)=>discAngle(plane,x-bounds.left,y-bounds.top);
  }
  handle.setPointerCapture(event.pointerId);
});
preview.addEventListener('pointermove',event => {
  if (rotating && rotating.handle.hasPointerCapture(event.pointerId)) {
    const rect = preview.getBoundingClientRect();
    if (rotating.handle.matches('.divider')) moveDivider((event.clientX-rect.left)/rect.width*100);
    else if (Math.hypot(event.clientX-rotating.x,event.clientY-rotating.y)>4 || rotating.dragged) {
      const {x,y,angle,rotation}=rotating;
      const delta=angle ? angle(event.clientX,event.clientY)-angle(x,y) : (event.clientX-x)/rect.width*TAU;
      rotating.dragged=true;
      view.rotation=(rotation+delta)%TAU;
      if (turnRecord) turnRecord(view.rotation);
      else redraw();
    }
  }
});
preview.addEventListener('pointerup',event => {
  if (!rotating?.handle.matches('canvas') || rotating.dragged) return;
  let distance = 85;
  let closest;
  for (const target of $$('.scene:not([inert]) .target:not([hidden])',preview)) {
    const bounds = target.getBoundingClientRect();
    const d = Math.hypot(event.clientX-bounds.left-bounds.width/2,event.clientY-bounds.top-bounds.height/2);
    if (d < distance) {
      distance = d;
      closest = target;
    }
  }
  if (closest) goAction(closest);
});
preview.addEventListener('lostpointercapture',()=>{rotating=null;});

loadSaved();
loadPictures();
render();
new ResizeObserver(redraw).observe(preview);
