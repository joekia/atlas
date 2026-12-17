'use strict';

// Only design choices travel with a view. Imported files have no access to audio,
// playlist edits, user pictures or markup.
const storageKey = 'atlas.desktop.views.1';
const variants = {A1:['9'],A3:['1']};
function pairOptions(id) {
  return [...themeFor(id).pairs,...(variants[id]||[])];
}
function readStudy(data) {
  if (data?.version !== 1 || typeof data.name!=='string' || !data.name.trim() || typeof data.notes!=='string') return;
  const v = data.view;
  if (!v || typeof v.id !== 'string' || !Object.hasOwn(screens,v.id) || !pairOptions(v.id).includes(v.pair)) return;
  if (typeof v.palette!=='string'|| !Object.hasOwn(palettes,v.palette)) return;
  const normalized = preset(v.id,v.pair);
  normalized.palette = v.palette;
  for (const field of ['paper','labels','player']) {
    if (typeof v[field]!=='boolean') return;
    normalized[field] = v[field];
  }
  const limits = {density:[10,100],glow:[0,100],type:[70,135],spacing:[80,140],zoom:[.6,2],
    rotation:[-TAU,TAU],genre:[-1,genres.length-1],tag:[0,mix.length-1]};
  for (const [field,[min,max]] of Object.entries(limits)) {
    const n = v[field];
    if (!Number.isFinite(n)||n<min||n>max) return;
    if ((field==='genre'||field==='tag') && !Number.isInteger(n)) return;
    normalized[field] = n;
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
  return v.id==='playlist'?'Playlist':themeFor(v.id).name;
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
    ${saved.length ? `<div class="saved-grid">${saved.map(({name,notes,view:v},i) => `<article>
      <div class="saved-scene"><button class="open-overlay" data-do="restore" data-value="${i}" aria-label="Open ${escapeText(name)}"></button>
        ${sceneView(v,true)}</div>
      <div class="saved-main">
        <div class="saved-info">${themeFor(v.id).id} + ${v.pair} &nbsp; // &nbsp; ${v.paper?'Paper':'Dark'} &nbsp; // &nbsp; ${v.type}% type</div>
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
    if (canvas) drawStars(scene,saved[i].view);
  });
  syncClock();
}
function exportStudy(index) {
  const study = saved[index];
  const url = URL.createObjectURL(new Blob([JSON.stringify(study,null,2)],{type:'application/json'}));
  const link = document.createElement('a');
  link.href = url;
  link.download = 'Atlas-'+study.name.replace(/[^\w.-]+/g,'-')+'.json';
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
      pop('Unable to import','<p>Choose a JSON view exported by the Atlas desktop playground.</p>');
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
  pop('Compare current view with',`<div class="pair-list">
    <button data-do="baseline" data-value="default">
      <span class="pair-thumb">${thumbnail(themeFor(view.id))}</span>
      <span><strong>${viewName(view)}</strong>Original theme settings</span>${icon('right',16)}</button>
    <button data-do="baseline" data-value="surface">
      <span class="pair-thumb">${icon(view.paper?'moon':'sun',24)}</span>
      <span><strong>${view.paper?'Dark':'Paper'} surface</strong>Same layout and adjustments</span>${icon('right',16)}</button>
    ${view.id==='A1'||view.id==='A2'?`<button data-do="baseline" data-value="other">
      <span class="pair-thumb">${thumbnail(themeIndex.get(view.id==='A1'?'A2':'A1'))}</span>
      <span><strong>${view.id==='A1'?'Orbits':'Star map'}</strong>Same mix and colours</span>${icon('right',16)}</button>`:''}
    ${saved.map((s,i)=>`<button data-do="against" data-value="${i}">
      <span class="pair-thumb">${thumbnail(themeFor(s.view.id))}</span>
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
    case 'restore':
      view={...saved[value].view};
      comparison=null;
      openPage('playground');
      break;
    case 'compare': compareDialog(); break;
    case 'against': startComparison(saved[value]); break;
    case 'baseline': {
      let left = preset(view.id);
      if (value==='surface') left={...view,paper:!view.paper};
      if (value==='other') {
        const id = view.id==='A1'?'A2':'A1';
        left = {...view,id,pair:preset(id).pair};
      }
      startComparison({name:value==='surface'?(left.paper?'Paper':'Dark'):viewName(left),view:left});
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
