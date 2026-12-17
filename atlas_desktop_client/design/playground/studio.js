'use strict';

const $ = (selector,root=document) => root.querySelector(selector);
const $$ = (selector,root=document) => [...root.querySelectorAll(selector)];
const header = $('#header');
const preview = $('#preview');
const inspector = $('#inspector');
const rail = $('#rail');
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

const firstPair = {A2:'10',A3:'3',A4:'5',A5:'3',playlist:'3'};
function themeFor(id) {
  return themeIndex.get(id==='playlist'?'A5':id);
}
function preset(id, pair = firstPair[id] || themeFor(id).pairs[0]) {
  return {
    id, pair, palette:'genre', paper:id==='A6', density:78, glow:54, type:100,
    spacing:100, labels:true, player:true, zoom:1, rotation:0, genre:-1, tag:0,
  };
}
let view = preset('A1');
let page = 'playground';
let railMode = 'atlas';
let expanded = false;
let comparison = null;
let divider = 50;
let saved = [];
let additions = [];
let filter = 'all';
let sourceFocus = '';
let lightbox = null;

function renderHeader() {
  header.innerHTML = `<div class="brand">${icon('globe',35)}<strong>Atlas</strong><span>Desktop</span></div>
    <nav aria-label="Design playground">
      ${[['playground','panels','Playground'],['moodboard','grid','Moodboard'],['saved','bookmark','Saved']]
        .map(([key,ico,name]) => `<button data-do="page" data-value="${key}" aria-current="${key===page?'page':'false'}">
          ${icon(ico,17)}${name}${key==='saved' && saved.length ? `<small>${saved.length}</small>`:''}</button>`).join('')}
    </nav>
    <div class="head-actions">
      ${page==='playground' ? `<button data-do="compare" aria-pressed="${!!comparison}" class="compare">
        ${icon('compare',17)}${comparison?'End comparison':'Compare'}</button>
        <button class="primary" data-do="save">${icon('plus',17)}Save view</button>` :
        page==='moodboard' ? `<button class="primary" data-do="add">${icon('plus',18)}Add reference</button>` :
        `<button class="primary" data-do="import">${icon('upload',17)}Import view</button>`}
    </div>`;
}

function tweak(name, label, min, max, step=1) {
  const value = view[name];
  return `<label class="adjust">${label}<output>${value}%</output>
    <input aria-label="${label}" type="range" data-setting="${name}" min="${min}" max="${max}" step="${step}" value="${value}"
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
  const map = view.id==='A1'||view.id==='A2';
  const colour = map || view.id==='A7';
  const ambient = view.pair==='1' || (view.id==='A3' && !view.paper);
  const pair = themeIndex.get(view.pair);
  const theme = themeFor(view.id);
  inspector.innerHTML = `<div class="inspector-title"><h2>${icon('sliders',18)}Adjustments</h2>
    <button class="quiet" data-do="reset">${icon('reset',14)}Reset</button></div>
    ${pinnedSource()}
    <div class="controls">
      <div class="setting">
        <span>Surface</span>
        <div class="segment">${['Dark','Paper'].map((name,i) => `<button data-do="surface" data-value="${i}"
          aria-pressed="${view.paper===!!i}">${icon(i?'sun':'moon',16)}${name}</button>`).join('')}</div>
      </div>
      ${colour ? `<div class="setting"><span>Colour</span>
        <details class="choices"><summary>${palette(view.palette)}${icon('down',14)}</summary>
          <div>${Object.keys(palettes).map(k=>`<button data-do="palette" data-value="${k}">
            ${palette(k)}${k===view.palette ?icon('check',15):''}</button>`).join('')}</div>
        </details></div>`:''}
      ${map?tweak('density','Point density',10,100):''}
      ${map||ambient?tweak('glow',map?'Glow':'Cover glow',0,100):''}
      ${['A5','A6','playlist'].includes(view.id)?tweak('spacing','Row height',80,140,5):''}
      ${tweak('type','Heading size',70,135,5)}
      ${map?toggle('labels','Song labels'):''}
      ${toggle('player','Show player')}
    </div>
    <div class="pairing">
      <div class="pair-title"><span>Paired with</span><button data-do="details" data-value="${theme.id}"
        title="Review ${theme.name} references">View sources ${icon('external',13)}</button></div>
      <button class="pair-preview" data-do="pair">
        <span class="sample-picture">${picture(pair.pictures[0][0])}</span><span>${pair.id.padStart(2,'0')} &nbsp;${pair.name}</span>
        ${icon('down',14)}
      </button>
    </div>`;
}

// Use close crops in the filmstrip. The reference browser always shows the full picture.
const thumbnails = {
  A1:['A1a',[219,345,216,115]], A2:['A2b',[501,303,419,250]],
  A3:['A3b'], A4:['A4a',[90,275,565,305]], A5:['A5a',[57,230,359,182]],
  A6:['A6b'], A7:['A7a',[258,286,338,130]], A8:['A8a',[119,252,310,212]],
  A9:['A9e',[58,1158,546,285]], '3':['3c'], '6':['6a'], '7':['7a'], '10':['10b'],
};
function thumbnail(t) {
  const [id,box] = thumbnails[t.id] || [t.pictures[0][0]];
  const p = pictures.get(id);
  return crop(p.theme,box || p.box,p.name,t.id==='A3'?'meet':'slice');
}
function renderRail() {
  const isAtlas = railMode==='atlas';
  const items = isAtlas?atlasThemes:inspirations;
  const offset = $('.strip')?.scrollLeft || 0;
  rail.innerHTML = `<div class="rail-heading">
    ${[['atlas','Atlas themes',atlasThemes.length],['mood','Moodboard',inspirations.length]].map(([key,name,count]) =>
      `<button data-do="rail" data-value="${key}" aria-pressed="${railMode===key}">${name} <small>${String(count).padStart(2,'0')}</small></button>`).join('')}
    <div class="spacer"></div>
    ${iconButton('previous-theme','left','Previous theme',15)}
    ${iconButton('next-theme','right','Next theme',15)}
  </div>
  <div class="strip" style="--count:${items.length}">
    ${items.map(t=>`<button data-do="theme" data-value="${t.id}"
      title="${t.name}" aria-pressed="${t.id===(isAtlas?themeFor(view.id).id:view.pair)}">
      <span class="thumb">${thumbnail(t)}</span>
      <span class="tile-label"><small>${t.id.padStart(2,'0')}</small>${t.short || t.name}</span>
    </button>`).join('')}
  </div>`;
  const strip = $('.strip');
  strip.scrollLeft = offset;
  const selected = $('[aria-pressed=true]',strip);
  if (selected) {
    const bounds = strip.getBoundingClientRect();
    const tile = selected.getBoundingClientRect();
    if (tile.left < bounds.left) strip.scrollLeft += tile.left-bounds.left;
    if (tile.right > bounds.right) strip.scrollLeft += tile.right-bounds.right;
  }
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
  if (scenes[0]) drawStars(scenes[0],view);
  if (scenes[1] && comparison) drawStars(scenes[1],comparison.view);
}

function render() {
  renderHeader();
  const isPlayground = page==='playground';
  document.body.classList.toggle('expanded',isPlayground && expanded);
  $('#workbench').hidden = !isPlayground;
  library.hidden = isPlayground;
  if (isPlayground) {
    renderInspector();
    renderRail();
    renderPreview();
  } else if (page==='moodboard') renderLibrary();
  else renderSaved();
}

function openPage(key) {
  page = key;
  expanded = false;
  render();
  window.scrollTo(0,0);
}
function choose(id, pair) {
  const next = preset(id,pair);
  if (['A1','A2'].includes(id) && ['A1','A2'].includes(view.id)) {
    const {paper,palette,genre,tag,density,glow,type,labels,player} = view;
    Object.assign(next,{paper,palette,genre,tag,density,glow,type,labels,player});
  }
  view = next;
  page = 'playground';
  dialog.close();
  render();
  window.scrollTo(0,0);
}
function changeTheme(id) {
  const t = themeIndex.get(id);
  if (t.pairs) return choose(t.id);
  const eligible = atlasThemes.filter(a => pairOptions(a.id).includes(t.id));
  const defaultFor = {'1':'A5','2':'A3','3':'A5','4':'A9','5':'A4','6':'A2','7':'A1','8':'A7','9':'A1','10':'A2','11':'A7'};
  const destination = eligible.includes(themeFor(view.id)) ? view.id : defaultFor[id] || eligible[0]?.id;
  if (destination) choose(destination,id);
  else referenceAction('details',id);
}

function pop(title,content,kind='') {
  dialog.className = kind;
  dialog.innerHTML = `<div class="modal-title"><h2 id="dialog-title">${escapeText(title)}</h2>
    ${iconButton('close','close','Close')}</div>${content}`;
  if (!dialog.open) dialog.showModal();
  dialog.scrollTop = 0;
}

function pairDialog() {
  const theme = themeFor(view.id);
  const choices = pairOptions(view.id);
  pop('Paired with '+theme.name,`<div class="pair-list">
    ${choices.map(key => {
      const t = themeIndex.get(key);
      return `<button data-do="use-pair" data-value="${key}" aria-pressed="${view.pair===key}">
        <span class="pair-thumb">${thumbnail(t)}</span>
        <span><strong>${key.padStart(2,'0')} &nbsp; ${t.name}</strong>${t.look}</span>
        ${view.pair===key ? icon('check') : icon('right',15)}</button>`;
    }).join('')}
    <button data-do="details" data-value="${theme.id}">View all sources for ${theme.name} ${icon('external',15)}</button>
  </div>`);
}

function syncClock() {
  for (const control of $$('[data-seek]',preview)) {
    control.value = Math.floor(player.seconds);
    control.parentElement.style.setProperty('--progress', (100*player.seconds/player.track.length)+'%');
  }
  for (const time of $$('.elapsed',preview)) time.textContent = duration(player.seconds);
}

function goScreen(id) {
  const {paper,player:show,labels,type,palette} = view;
  view = {...preset(id),paper,player:show,labels,type,palette};
  dialog.close();
  render();
}
function setExpanded(value) {
  expanded = value;
  if (value) comparison=null;
  render();
  if (value) window.scrollTo(0,0);
}
function nextTheme(delta) {
  const items = railMode==='atlas'?atlasThemes:inspirations;
  const selected = railMode==='atlas'?themeFor(view.id).id:view.pair;
  const i = items.findIndex(t=>t.id===selected);
  changeTheme(items[(i+delta+items.length)%items.length].id);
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
    case 'expand': setExpanded(!expanded); break;
    case 'screen': goScreen(value); break;
    case 'find': goScreen('A9'); $('[data-filter]',preview).focus(); break;
    case 'rail': railMode=value; renderRail(); break;
    case 'theme': changeTheme(value); break;
    case 'previous-theme': nextTheme(-1); break;
    case 'next-theme': nextTheme(1); break;
    case 'reset': view=preset(view.id); render(); break;
    case 'pair': pairDialog(); break;
    case 'use-pair': view.pair=value; dialog.close(); render(); break;
    case 'surface': view.paper=value==='1'; renderInspector(); renderPreview(); break;
    case 'palette': view.palette=value; renderInspector(); renderPreview(); break;
    case 'toggle': view[value]=!view[value]; renderInspector(); renderPreview(); break;
    case 'in':
    case 'out':
      view.zoom=Math.max(.6,Math.min(2,Math.round((view.zoom+(action==='in' ? .2 : -.2))*10)/10));
      renderPreview();
      break;
    case 'center': view.rotation=0; view.zoom=1; renderPreview(); break;
    case 'star': view.tag=Number(value); drawScenes(); break;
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
  if (event.key==='Escape' && !dialog.open) {
    if ($('.choices[open]')) $('.choices').open=false;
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
  $('output',el.parentElement).textContent=view[key]+'%';
  $('.scene',preview).style.setProperty('--'+key,view[key]/100);
  if (key==='density'||key==='glow') redraw();
});

let rotating;
preview.addEventListener('pointerdown',event => {
  if (event.button!==0) return;
  const handle=event.target.closest('canvas,.divider');
  if (!handle) return;
  event.preventDefault();
  rotating={handle,x:event.clientX,y:event.clientY,rotation:view.rotation};
  handle.setPointerCapture(event.pointerId);
});
preview.addEventListener('pointermove',event => {
  if (rotating && rotating.handle.hasPointerCapture(event.pointerId)) {
    const rect = preview.getBoundingClientRect();
    if (rotating.handle.matches('.divider')) moveDivider((event.clientX-rect.left)/rect.width*100);
    else if (Math.abs(event.clientX-rotating.x)>3) {
      view.rotation=(rotating.rotation+(event.clientX-rotating.x)/rect.width*TAU)%TAU;
      redraw();
    }
  } else if (event.target.dataset.day) {
    $('.day',event.target.closest('.stats-layout')).textContent=event.target.dataset.day;
  }
});
preview.addEventListener('pointerup',event => {
  if (!rotating?.handle.matches('canvas') || Math.hypot(event.clientX-rotating.x,event.clientY-rotating.y)>4) return;
  let distance = 85;
  let closest;
  for (const target of $$('.scene:not([inert]) .target',preview)) {
    const bounds = target.getBoundingClientRect();
    const d = Math.hypot(event.clientX-bounds.left-8,event.clientY-bounds.top-8);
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
