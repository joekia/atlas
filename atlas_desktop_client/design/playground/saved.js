'use strict';

// Only design choices travel with a view. Imported files have no access to audio,
// playlist edits, user pictures or markup.
const storageKey = 'atlas.desktop.views.1';
function readStudy(data) {
  if (data?.version!==1 || typeof data.name!=='string' || !data.name.trim() || typeof data.notes!=='string') return;
  const v = data.view;
  if (!v || typeof v.id!=='string') return;
  // Keep the settings from retired layouts, including the globe in older
  // Orbits studies. These now open on the same disc as the decade rings.
  const legacy = (v.id==='A1' && ['7','9'].includes(v.pair)) ||
    (v.id==='A6' && v.pair==='5') || (v.id==='A8' && v.pair==='7') ||
    (v.id==='A2' && v.pair==='6');
  const id = legacy?({A1:'A2',A2:'A2',A6:'A5',A8:'A8'})[v.id]:v.id;
  if (!Object.hasOwn(screens,id) || (!legacy && !pairOptions(id).includes(v.pair))) return;
  const normalized = preset(id,legacy?undefined:v.pair);
  // Legacy pitch and spin were animation settings. Only the manually placed
  // camera is restored. Early JSON exports didn't have tilt or panning.
  if (id==='A5' && v.shelf===undefined) normalized.shelf='strip';
  if (!['ocean','ember'].includes(v.palette)) {
    if (typeof v.palette!=='string' || !Object.hasOwn(palettes,v.palette)) return;
    normalized.palette = v.palette;
  }
  if (typeof v.paper!=='boolean') return;
  for (const field of ['labels','player']) {
    if (typeof v[field]!=='boolean') return;
    normalized[field] = v[field];
  }
  const limits = {density:[10,100],glow:[0,100],type:[70,135],spacing:[80,140],zoom:[minZoom,maxZoom],
    rotation:[-TAU,TAU],genre:[-1,genres.length-1],tag:[0,Number.MAX_SAFE_INTEGER]};
  if (id==='A2') {
    for (const key of ['ordered','wishlist','motion']) {
      if (!Object.hasOwn(v,key)) continue;
      if (typeof v[key]!=='boolean') return;
      normalized[key]=v[key];
    }
    const cameraLimits={tilt:[normalized.pair==='7'?-Math.PI/2:.09,Math.PI/2],
      panX:[-maxZoom,maxZoom],panY:[-maxZoom,maxZoom]};
    for (const [field,range] of Object.entries(cameraLimits)) {
      if (Object.hasOwn(v,field)) limits[field]=range;
    }
  }
  for (const [field,[min,max]] of Object.entries(limits)) {
    const n = v[field];
    if (!Number.isFinite(n)||n<min||n>max) return;
    if ((field==='genre'||field==='tag') && !Number.isInteger(n)) return;
    normalized[field] = n;
  }
  for (const [key,options] of [
    ['record',records.map(r=>r.key)], ['artist',artistNames], ['lettering',['artist','font','house']],
    ['day',week.map((_,i)=>i)], ['shelf',['grid','strip']],
  ]) {
    if (!Object.hasOwn(normalized,key) || !Object.hasOwn(v,key)) continue;
    if (!options.includes(v[key])) return;
    normalized[key]=v[key];
  }
  if (id==='songs') {
    if (!Object.hasOwn(songOrders,v.order)||!Array.isArray(v.columns)||
        !v.columns.every(k=>typeof k==='string'&&Object.hasOwn(songFields,k))) return;
    normalized.order=v.order;
    normalized.columns=Array.from(new Set(v.columns));
  }
  if (id==='A2') Object.assign(normalized,mapSelection(normalized));
  if (id==='A7' && Object.hasOwn(v,'session')) {
    if (!Number.isInteger(v.session) || !week[normalized.day].sessions[v.session]) return;
    normalized.session=v.session;
  }
  return {version:1,name:data.name.trim().slice(0,80),notes:data.notes.slice(0,1500),view:normalized};
}
function loadSaved() {
  try {
    const items = JSON.parse(localStorage.getItem(storageKey) || '[]');
    saved = items.map(readStudy).filter(Boolean);
  } catch { saved=[]; }
}
function persist() {
  try {
    localStorage.setItem(storageKey, JSON.stringify(saved));
    return true;
  } catch {
    announce('Browser storage unavailable. Export your view before leaving.');
    return false;
  }
}
function viewName(v) {
  return directions[v.id].name;
}
function saveDialog() {
  pop('Save view',`<form data-form="save">
    <label>Name<input required name="title" maxlength="80" value="${viewName(view)} · ${saved.length+1}" autofocus></label>
    <label>Notes<textarea name="notes" rows="4" maxlength="1500" placeholder="What should we keep or change?"></textarea></label>
    <p>This saves the desktop layout and adjustments in this browser. You can export the view and notes from Saved.</p>
    <div class="button-row"><button type="button" class="secondary" data-do="close">Cancel</button>
      <button class="primary">Save view</button></div></form>`);
  $('input',dialog).select();
}
function saveStudy(study) {
  saved.unshift(study);
  dialog.close();
  if (persist()) announce('Saved · '+study.name);
  renderHeader();
  if (page==='saved') renderSaved();
}
function renderSaved() {
  library.innerHTML = `<div class="library-heading">
    <div><span class="eyebrow">Desktop // Local collection</span><h1>Saved views</h1></div>
    <button class="secondary" data-do="page" data-value="playground">${icon('back',16)}Playground</button></div>
    <div class="starting-points">
      <div class="eyebrow">Starting points</div>
      ${Object.entries(baseNames).map(([id,name])=>`<button class="secondary" data-do="base" data-value="${id}">
        ${icon(id==='A2'?'rings':'disc',16)}${name}${icon('arrow',15)}</button>`).join('')}
    </div>
    ${saved.length ? `<div class="saved-grid">${saved.map(({name,notes,view:v},i) => `<article>
      <div class="saved-scene"><button class="open-overlay" data-do="restore" data-value="${i}" aria-label="Open ${escapeText(name)}"></button>
        ${sceneView(v,true)}</div>
      <div class="saved-main">
        <div class="saved-info">${viewName(v)} &nbsp; / &nbsp; ${themeIndex.get(v.pair).name} &nbsp; // &nbsp; ${v.type}% type</div>
        <h2>${escapeText(name)}</h2>
        <p>${escapeText(notes)}</p>
        <div class="button-row"><button class="secondary" data-do="restore" data-value="${i}">Open</button>
          <button class="secondary" data-do="against" data-value="${i}">${icon('compare',16)}Compare</button>
          <span class="spacer"></span>
          ${iconButton('export','download','Export view as JSON',18,`data-value="${i}"`)}
          ${iconButton('remove','trash','Remove saved view',17,`data-value="${i}"`)}
        </div>
      </div></article>`).join('')}</div>` :
      `<div class="empty-saved">${icon('bookmark',34)}<h2>Your first view</h2>
        <p>Adjust a theme and choose Save view. You can add notes and compare it with your next idea.</p>
        <button class="primary" data-do="page" data-value="playground">Open playground ${icon('arrow',15)}</button></div>`}`;
  $$('.saved-scene').forEach((frame,i) => {
    const scene = $('.scene',frame);
    if (!scene) return;
    const canvas = $('canvas',scene);
    if (canvas) drawIllustration(scene,saved[i].view);
  });
  syncClock();
}
function exportStudy(index) {
  const study = saved[index];
  const url = URL.createObjectURL(new Blob([JSON.stringify(study,null,2)],{type:'application/json'}));
  const link = document.createElement('a');
  link.href = url;
  link.download = 'ATLAS-'+study.name.replace(/[^\w.-]+/g,'-')+'.json';
  link.click();
  setTimeout(()=>URL.revokeObjectURL(url),1500);
}
function importStudy() {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = 'application/json,.json';
  input.onchange = async () => {
    const file = input.files[0];
    if (!file) return;
    try {
      if (file.size>64*1024) throw Error();
      const study = readStudy(JSON.parse(await file.text()));
      if (!study) throw Error();
      saveStudy(study);
    } catch {
      pop('Unable to import','<p>Choose a JSON view exported by the ATLAS desktop playground.</p>');
    }
  };
  input.click();
}

function compareDialog() {
  if (comparison) {
    comparison=null;
    render();
    return;
  }
  const other = pairOptions(view.id).find(key=>key!==view.pair);
  const pair = themeIndex.get(other);
  pop('Compare current view with',`<div class="pair-list">
    <button data-do="baseline" data-value="default">
      <span class="pair-thumb">${thumbnail(themeIndex.get(pairOptions(view.id)[0]))}</span>
      <span><strong>${baseNames[view.id] || viewName(view)}</strong>Starting settings</span>${icon('right',16)}</button>
    <button data-do="baseline" data-value="${other}">
      <span class="pair-thumb">${thumbnail(pair)}</span>
      <span><strong>${pair.name}</strong>Same adjustments with another reference</span>${icon('right',16)}</button>
    ${saved.map((s,i)=>`<button data-do="against" data-value="${i}">
      <span class="pair-thumb">${thumbnail(themeIndex.get(s.view.pair))}</span>
      <span><strong>${escapeText(s.name)}</strong>Saved view</span>${icon('right',16)}</button>`).join('')}
    </div><p>Drag the line to compare. Adjustments change the right side.</p>`);
}
function startComparison(base) {
  comparison=base;
  divider=50;
  dialog.close();
  openPage('playground');
}
function savedAction(action,value) {
  switch (action) {
    case 'save': saveDialog(); break;
    case 'export': exportStudy(value); break;
    case 'import': importStudy(); break;
    case 'base':
    case 'restore':
      drafts.set(view.id,view);
      view=action==='base'?startingPoint(value):{...saved[value].view};
      comparison=null;
      openPage('playground');
      break;
    case 'compare': compareDialog(); break;
    case 'against': startComparison(saved[value]); break;
    case 'baseline': {
      const left = value==='default' ? startingPoint(view.id) : {...view,pair:value};
      if (view.id==='A2' && value!=='default') Object.assign(left,homeCamera(value,left.ordered));
      const name = value==='default' ? (baseNames[left.id] || viewName(left)) : themeIndex.get(value).name;
      startComparison({name,view:left});
      break;
    }
    case 'remove':
      pop('Remove saved view?',`<p>${escapeText(saved[value].name)} will be removed from this browser.</p>
        <div class="button-row"><button class="secondary" data-do="close">Cancel</button>
        <button class="primary" data-do="discard" data-value="${value}">Remove</button></div>`);
      break;
    case 'discard':
      saved.splice(Number(value),1);
      persist();
      dialog.close();
      render();
      break;
    default: return false;
  }
  return true;
}
