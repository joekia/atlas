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

function tweak(key,label,min,max,step=1) {
  return dial({key,label,min,max,step,value:view[key],reset:preset(view.id)[key]});
}
function toggle(name,label) {
  return `<button class="toggle" role="switch" aria-checked="${view[name]}" data-do="toggle" data-value="${name}">
    ${label}<i></i></button>`;
}
function palette(key) {
  return `<span class="swatches">${mapColours(skyModel,key).map(c=>`<i style="background:${c}"></i>`).join('')}</span>${paletteNames[key]}`;
}
function renderInspector() {
  inspector.hidden=!adjusting;
  document.body.classList.toggle('adjusting',adjusting);
  const map = view.id==='A2';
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
      <div class="controls-dials">
      ${map?dial({key:'tilt',label:'Tilt',value:Math.round(view.tilt*180/Math.PI),
        min:view.pair==='7'?-90:6,max:90,unit:'°',reset:Math.round(homeTilt(view.pair,view.ordered)*180/Math.PI)}):''}
      ${ambient?tweak('glow','Cover glow',0,100):''}
      ${['A5','songs','playlist','A7'].includes(view.id)?tweak('spacing','Row height',80,140,5):''}
      ${view.id==='A9'?'':tweak('type','Heading',70,135,5)}
      </div>
      ${view.id==='A4'?`<button class="secondary" data-do="customise">${icon('edit',15)}Artwork & type</button>`:''}
      ${map?toggle('labels','Song labels'):''}
      ${toggle('player','Show player')}
      ${map||view.id==='songs'?`<div class="setting map-library">
        <div class="pair-title"><span>Library</span><span>${skyModel.songs.length.toLocaleString('en-US')} songs</span></div>
        <div class="sample-picker">
          <button data-do="sample" aria-pressed="${skyModel.songs===sampleSongs}">Desktop · 4,348</button>
          <button data-do="home-sample" aria-pressed="${skyModel.songs===homeSongs}">Home · 883</button>
        </div>
        <button class="secondary" data-do="library-file">${icon('upload',15)}Open ATLAS library</button>
        <p>${skyModel.songs===homeSongs?'Original home page sample. ':skyModel.songs===sampleSongs?'Sample plays and sound positions. ':''}An ATLAS lib.json file stays in this window.</p>
      </div>`:''}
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
  if (view.id==='A2') Object.assign(view,mapSelection(view));
  const body = $('.scene-body',preview);
  const scroll = body?.scrollTop || 0;
  const id = $('.scene',preview)?.dataset.id;
  const canvas=$('.scene:not([inert]) .sky canvas',preview);
  preview.innerHTML = sceneView(view) + (comparison?`
    <div class="baseline">${sceneView(comparison.view, true)}</div>
    <div class="compare-label left">A · ${escapeText(comparison.name)}</div>
    <div class="compare-label right">B · Current</div>
    <label class="divider">${icon('compare',20)}
      <input type="range" min="5" max="95" value="${divider}" aria-label="Compare views" data-split>
    </label>`:'');
  // Keep the same particles, clock and transition when the controls change.
  const frame=mapFrames.get(canvas);
  if (frame && frame.model===skyModel && frame.v===view) {
    $('.sky canvas',preview).replaceWith(canvas);
    frame.hover=-1;
    frame.velocity=0;
  }
  preview.style.setProperty('--split',divider+'%');
  if (view.id===id) $('.scene-body',preview).scrollTop = scroll;
  drawScenes();
  syncClock();
  syncSound();
}
function drawScenes() {
  const scenes = $$('.scene',preview);
  if (scenes[0]) drawIllustration(scenes[0],view);
  const tilt=$('[data-setting=tilt]',inspector);
  if (tilt && view.id==='A2') {
    const portrait=mapFrames.get($('.sky canvas',preview))?.cam.portrait;
    const angle=Math.round(cameraTilt(view,portrait)*180/Math.PI);
    tilt.dataset.reset=Math.round(homeTilt(view.pair,view.ordered,portrait)*180/Math.PI);
    if (+tilt.value!==angle) { tilt.value=angle; paintDial(tilt); }
  }
  if (scenes[1] && comparison) drawIllustration(scenes[1],comparison.view);
}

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
  if (id==='A3' && view.id!=='A3') {
    const previous=view.id==='A9'?menuOrigin:view.id;
    if (previous!=='A3') playingOrigin=previous;
  }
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
    const pair=key==='A1b'?'7':'10';
    goScreen('A2',{pair,...homeCamera(pair)});
  } else goScreen(id,pairOptions(id).includes(group)?{pair:group}:{});
}

function pop(title,content,kind='') {
  dialog.className = kind;
  dialog.innerHTML = `<div class="modal-title"><h2 id="dialog-title">${escapeText(title)}</h2>
    ${iconButton('close','close','Close')}</div>${content}`;
  if (!dialog.open) dialog.showModal();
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
  syncLyrics();
  for (const control of $$('[data-seek]',preview)) {
    control.value = Math.floor(player.seconds);
    control.setAttribute('aria-valuetext',duration(player.seconds)+' of '+duration(player.track.length));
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
      if (view.id==='A2' && skyModel.songs===homeSongs) defaults.tag=homeStar;
      view=defaults;
      render();
      break;
    }
    case 'pair': pairDialog(); break;
    case 'plot':
    case 'use-pair':
      if (view.id==='A2' && (value==='7')!==(view.pair==='7')) {
        Object.assign(view,homeCamera(value,view.ordered));
      }
      view.pair=value;
      dialog.close();
      render();
      break;
    case 'palette': view.palette=value; renderInspector(); renderPreview(); break;
    case 'toggle':
      view[value]=!view[value];
      if (value==='ordered') view.tilt=homeTilt(view.pair,view.ordered);
      renderInspector();
      renderPreview();
      break;
    case 'library-file': chooseLibrary(); break;
    case 'sample': setLibrary(sampleSongs); break;
    case 'home-sample': setLibrary(homeSongs); break;
    case 'in':
    case 'out': {
      const canvas=preview.querySelector('.sky canvas');
      zoomAround(view,camera(view,canvas.clientWidth,canvas.clientHeight),view.zoom*(action==='in'?1.25:.8));
      drawScenes();
      break;
    }
    case 'center': resetMap($('.sky canvas',preview)); drawScenes(); break;
    case 'genre':
      view.genre=view.genre===Number(value)?-1:Number(value);
      Object.assign(view,mapSelection(view));
      renderPreview();
      break;
    default: demoAction(action,button);
  }
}

function dismissChoices(event) {
  for (const menu of $$('.choices[open]')) if (!menu.contains(event.target)) menu.open=false;
}
document.addEventListener('focusin',dismissChoices);
document.addEventListener('click',event => {
  dismissChoices(event);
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
    if ($('.choices[open]')) $('.choices[open]').open=false;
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
  pendingDraw=requestAnimationFrame(()=>{
    pendingDraw=null;
    drawScenes();
    syncLyrics(true);
  });
}

document.addEventListener('input',event => {
  const el = event.target;
  if (el.matches('[data-history]')) {
    $('.session-list',dialog).innerHTML=findSessions(el.value);
    return;
  }
  if (el.matches('[data-song-query]')) {
    Object.assign(songBrowser,{query:el.value,page:0});
    refreshSongs();
    return;
  }
  if (el.matches('[data-song-jump]')) {
    songBrowser.page=Number(el.value);
    refreshSongs();
    $('[data-song-jump]',preview).focus();
    return;
  }
  if (el.matches('[data-songs]')) return filterLibrary(el);
  if (el.matches('[data-filter]')) return filterTracks(el);
  if (el.matches('[data-seek]')) {
    player.seconds=Number(el.value);
    lastTime=performance.now();
    followLyrics();
    syncClock();
  }
  if (el.matches('[data-split]')) moveDivider(Number(el.value));
  if (el.hasAttribute('data-audio')) return changeSound(el.dataset.audio,Number(el.value));
  if (!el.dataset.setting) return;
  const key = el.dataset.setting;
  paintDial(el);
  if (key==='tilt') {
    view.tilt=el.value===el.dataset.reset?homeTilt(view.pair,view.ordered):Number(el.value)*Math.PI/180;
    redraw();
    return;
  }
  view[key] = Number(el.value);
  $('.scene',preview).style.setProperty('--'+key,view[key]/100);
  if (view.id==='A2' || view.id==='A3') redraw();
});

preview.addEventListener('pointerdown',event=>{
  const handle=event.target.closest('.divider');
  if (!handle || event.button!==0) return;
  event.preventDefault();
  handle.setPointerCapture(event.pointerId);
});
preview.addEventListener('pointermove',event=>{
  const handle=event.target.closest('.divider');
  if (handle?.hasPointerCapture(event.pointerId)) {
    const rect=preview.getBoundingClientRect();
    moveDivider((event.clientX-rect.left)/rect.width*100);
  }
});
document.fonts.ready.then(redraw);
matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change',()=>{
  if (page==='playground' && view.id==='A2') renderPreview();
});
document.addEventListener('visibilitychange',()=>{
  if (!document.hidden && page==='playground') redraw();
});

bindDials();
bindLyrics();
loadSaved();
loadPictures();
render();
new ResizeObserver(redraw).observe(preview);
