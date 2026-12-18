'use strict';

// Added pictures stay in this browser. Importing one never replaces a numbered source.
const imageTypes = ['image/jpeg','image/png','image/webp','image/gif','image/avif'];
const boardPath = '../moodboard.jpg';
function chooseImage(accept) {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = imageTypes.join(',');
  input.onchange = async () => {
    const file = input.files[0];
    if (!file) return;
    try {
      await checkImage(file);
      accept(file);
    } catch (error) {
      pop('Picture unavailable',`<p>${escapeText(error.message)}</p>`);
    }
  };
  input.click();
}
async function checkImage(file) {
  if (!imageTypes.includes(file.type)) throw Error('Choose a JPG, PNG, GIF, WebP or AVIF image.');
  const url = URL.createObjectURL(file);
  const test = new Image();
  try {
    test.src = url;
    await test.decode();
  } catch {
    throw Error('This picture could not be opened. Try a different image.');
  } finally {
    URL.revokeObjectURL(url);
  }
}

function localPictures(method, value) {
  return new Promise((resolve,reject) => {
    const request = indexedDB.open('atlas-design-pictures',1);
    request.onupgradeneeded = () => request.result.createObjectStore('pictures',{keyPath:'id',autoIncrement:true});
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const db = request.result;
      const tx = db.transaction('pictures',method==='getAll'?'readonly':'readwrite');
      const store = tx.objectStore('pictures');
      const job = method==='getAll'?store.getAll():store[method](value);
      tx.oncomplete = () => { db.close(); resolve(job.result); };
      tx.onabort = () => { db.close(); reject(tx.error); };
    };
  });
}
// WebKit may disable IndexedDB for a file opened directly from Finder. Use
// localStorage for small originals there, and flag any that cannot be retained.
const pictureKey = 'atlas.desktop.picture.';
function asDataURL(file) {
  return new Promise((resolve,reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}
function attachImage(entry) {
  return {...entry,url:URL.createObjectURL(entry.file)};
}
async function storePicture(entry) {
  try {
    const id = await localPictures('add',entry);
    return attachImage({...entry,id});
  } catch {
    const id = Date.now();
    try {
      const url = await asDataURL(entry.file);
      const stored = {id,name:entry.name,notes:entry.notes,group:entry.group,url,fallback:true};
      localStorage.setItem(pictureKey+id,JSON.stringify(stored));
      return stored;
    } catch {
      return attachImage({...entry,id,temporary:true});
    }
  }
}
async function loadPictures() {
  const loaded = [];
  try {
    loaded.push(...(await localPictures('getAll')).map(attachImage));
  } catch { /* A local file can lack IndexedDB. */ }
  try {
    for (let i=0; i<localStorage.length; i++) {
      const key = localStorage.key(i);
      if (!key?.startsWith(pictureKey)) continue;
      const item = JSON.parse(localStorage.getItem(key));
      if (Number.isInteger(item.id) && typeof item.name==='string' &&
          (!item.group || themeIndex.has(item.group)) &&
          imageTypes.some(type => item.url?.startsWith('data:'+type+';base64,'))) loaded.push(item);
    }
  } catch { /* Storage can be unavailable in private browsing. */ }
  additions = loaded;
  if (page==='moodboard') renderLibrary();
}
function addDialog() {
  const selected = sourceFocus || view.pair;
  pop('Add reference',`<form data-form="image">
    <label>Picture<input type="file" name="picture" accept="${imageTypes.join(',')}" required></label>
    <label>Name<input name="title" maxlength="80" placeholder="Use the file name"></label>
    <label>Pair with<select name="group"><option value="">New direction</option>
      ${[...inspirations,...atlasThemes].map(t=>`<option value="${t.id}" ${t.id===selected?'selected':''}>${t.id} · ${t.name}</option>`).join('')}</select></label>
    <label>Notes<textarea name="notes" maxlength="1000" rows="3" placeholder="What would you like to try?"></textarea></label>
    <p>Pictures stay in this browser. Keep your original file for the next design round.</p>
    <p class="error" role="alert"></p>
    <div class="button-row"><button type="button" class="secondary" data-do="close">Cancel</button>
      <button class="primary">Add reference</button></div></form>`);
}
async function addPicture(data,form) {
  const file = data.get('picture');
  try {
    await checkImage(file);
    const entry = {file, name:data.get('title').trim() || file.name, notes:data.get('notes').trim(), group:data.get('group')};
    const stored = await storePicture(entry);
    additions.push(stored);
    if (stored.temporary) announce('No storage available. This picture will last for this session only.');
    filter = 'mine';
    sourceFocus = '';
    dialog.close();
    renderLibrary();
  } catch (error) {
    $('.error',form).textContent = error.message;
  }
}
function detailButton(id) {
  const t = themeIndex.get(id);
  return `<button class="secondary" data-do="details" data-value="${id}">${t.id} · ${t.name} ${icon('right',14)}</button>`;
}
function sourceCard(t) {
  return `<button class="source-card" data-do="details" data-value="${t.id}">
    <span class="source-thumb">${thumbnail(t)}</span>
    <span class="source-name"><small>${t.id.padStart(2,'0')}</small>${t.name}${icon('external',16)}</span>
    <span class="source-copy">${t.look}</span>
    <span class="source-count">${t.pictures.length} pictures</span>
  </button>`;
}
function extraCard(item) {
  return `<button class="source-card" data-do="picture" data-value="U${item.id}">
    <span class="source-thumb"><img src="${item.url}" alt=""></span>
    <span class="source-name">${item.group?`<small>${item.group}</small>`:''}${escapeText(item.name)}${icon('expand',16)}</span>
    <span class="source-copy">${escapeText(item.notes)}</span>
    ${item.temporary?'<span class="source-count">Temporary</span>':''}
  </button>`;
}
function renderLibrary() {
  if (sourceFocus) return renderDetail(themeIndex.get(sourceFocus));
  const categories = [
    ['chosen','Desktop selection',Object.keys(webCues).length],['mood','Inspiration',inspirations.length],
    ['mine','Added',additions.length],['atlas','Web archive',atlasThemes.length],
  ];
  const sets = filter==='atlas'?[atlasThemes]:filter==='mine'?[]:[inspirations];
  library.innerHTML = `<div class="library-heading">
    <div><span class="eyebrow">${themes.length} themes &nbsp; // &nbsp; ${pictures.size} source pictures</span><h1>Moodboard</h1></div>
    <div class="button-row">
      <button class="secondary" data-do="coverage">${icon('panels',16)}Feature map</button>
      <button class="secondary" data-do="picture" data-value="board">${icon('expand',16)}Original board</button>
    </div>
  </div>
  <div class="filters">${categories.map(([key,label,count])=>`<button data-do="filter" data-value="${key}"
    aria-pressed="${filter===key}">${label} <small>${count}</small></button>`).join('')}</div>
  ${filter==='chosen'?`<div class="sources curated">${Object.entries(webCues).map(([key,[name,copy]])=>`
    <div class="selected-source">
      <button class="source-card" data-do="picture" data-value="${key}">
        <span class="source-thumb">${cuePreview(key)}</span>
        <span class="source-name"><small>${key.startsWith('A1')||key.startsWith('A9')?key:key.slice(0,-1)}</small>
          ${name}${icon('expand',15)}</span>
        <span class="source-copy">${copy}</span>
      </button>
      <button class="quiet" data-do="theme" data-value="${key}">Try ${key==='A1b'?'genre groups':directions[studyForSource(key)].name} ${icon('arrow',14)}</button>
    </div>`).join('')}</div><h2 class="inspiration-label">Original inspiration</h2>`:''}
  ${sets.map(set=>`<div class="sources">${set.map(sourceCard).join('')}</div>`).join('')}
  ${filter==='mine'||filter==='chosen'?`<div class="sources">
    ${additions.map(extraCard).join('')}<button class="add-tile" data-do="add">${icon('plus',24)}Add reference</button>
  </div>`:''}`;
}
function renderDetail(t) {
  const related = t.pairs || atlasThemes.filter(a=>a.pairs.includes(t.id)).map(a=>a.id);
  const mine = additions.filter(p=>p.group===t.id);
  library.innerHTML = `<button class="quiet return" data-do="back">${icon('back')}Moodboard</button>
    <div class="source-intro">
      <div class="eyebrow">${t.pairs?'From ATLAS':'Inspiration'} &nbsp; // &nbsp; ${t.id}</div>
      <h1>${t.name}</h1>
      <p>${t.look}</p>
      <div class="paired"><span>Original use</span>${t.fit}</div>
      ${related.length?`<div class="paired"><span>Paired with</span>${related.map(detailButton).join('')}</div>`:''}
      <div class="button-row">
        ${studyForSource(t.id)?`<button class="primary" data-do="theme" data-value="${t.id}">Try in playground ${icon('arrow',15)}</button>`:''}
        <button class="secondary" data-do="picture" data-value="sheet-${t.id}">Open full sheet ${icon('expand',15)}</button>
      </div>
    </div>
    <div class="source-pictures">${t.pictures.map(([id,label])=> `<button data-do="picture" data-value="${id}">
      <span class="frame">${crop(t,pictures.get(id).box,label,'meet')}</span><span class="source-name"><small>${id}</small>${label}${icon('expand',15)}</span></button>`).join('')}
    </div>
    ${mine.length?`<div class="sources">${mine.map(extraCard).join('')}</div>`:''}`;
}

let pinned = null;
function pinnedSource() {
  if (!pinned) return '';
  return `<div class="pinned">
    <div><small>${escapeText(pinned.title)}</small>${iconButton('unpin','close','Unpin reference',15)}</div>
    <button title="Enlarge reference" data-do="picture" data-value="${pinned.key}">${pinned.media}</button>
  </div>`;
}
function openPicture(key) {
  const p = pictures.get(key);
  const item = additions.find(entry=>'U'+entry.id===key);
  const sheet = themeIndex.get(key.replace('sheet-',''));
  const title = p ? key+' · '+p.name : item?.name || sheet?.name || 'Original moodboard';
  const list = p ? p.theme.pictures.map(([id])=>id) : item ? additions.map(entry=>'U'+entry.id) : [key];
  const index = list.indexOf(key);
  const group = p?.id || item?.group || sheet?.id;
  const study = group && studyForSource(group);
  const media = p ? crop(p.theme,p.box,p.name,'meet') :
    `<img src="${item?.url || asset(sheet?'../themes/'+sheet.sheet:boardPath)}" alt="${escapeText(title)}">`;
  lightbox = {key,list,media,title};
  pop(title,`<div class="picture-scroll"><button data-do="magnify" aria-label="Toggle picture size">${media}</button></div>
    ${item?.notes ? `<p>${escapeText(item.notes)}</p>`:''}
    <div class="picture-controls">
      ${list.length>1?`${iconButton('prev-pic','left','Previous picture')}<small>${index+1} / ${list.length}</small>
        ${iconButton('next-pic','right','Next picture')}`:''}
      ${iconButton('magnify','expand','Toggle picture size')}
      <div class="spacer"></div>
      ${item ? iconButton('remove-image','trash','Remove added picture',17,`data-value="${item.id}"`) : ''}
      <button class="secondary" data-do="pin">Pin to preview</button>
      ${study ? `<button class="primary" data-do="theme" data-value="${group}">Try ${group==='A1b'?'genre groups':directions[study].name} ${icon('arrow',15)}</button>` : ''}
    </div>`,'picture-dialog');
}
function stepPicture(direction) {
  const {key,list} = lightbox;
  openPicture(list[(list.indexOf(key) + list.length + direction)%list.length]);
}

function referenceAction(action,value) {
  switch (action) {
    case 'coverage': coverageDialog(); break;
    case 'visit': visitFeature(value); break;
    case 'filter': filter=value; sourceFocus=''; renderLibrary(); break;
    case 'details':
      dialog.close(); sourceFocus=value; openPage('moodboard'); break;
    case 'back': sourceFocus=''; renderLibrary(); window.scrollTo(0,0); break;
    case 'picture': openPicture(value); break;
    case 'pin':
      pinned=lightbox;
      adjusting=true;
      dialog.close();
      openPage('playground');
      inspector.scrollTop=0;
      break;
    case 'unpin': pinned=null; renderInspector(); break;
    case 'prev-pic': stepPicture(-1); break;
    case 'next-pic': stepPicture(1); break;
    case 'magnify': $('.picture-scroll',dialog).classList.toggle('zoomed'); break;
    case 'add': addDialog(); break;
    case 'remove-image':
      pop('Remove this reference?',`<p>This removes only the picture saved in this browser.</p>
        <div class="button-row"><button class="secondary" data-do="close">Cancel</button>
        <button class="primary" data-do="remove-confirmed" data-value="${value}">Remove</button></div>`);
      break;
    case 'remove-confirmed': removePicture(Number(value)); break;
    default: return false;
  }
  return true;
}
async function removePicture(id) {
  const entry = additions.find(p=>p.id===id);
  if (!entry.temporary) {
    try {
      if (entry.fallback) localStorage.removeItem(pictureKey+id);
      else await localPictures('delete',id);
    }
    catch {
      pop('Could not remove picture','<p>Storage is unavailable. Try again when browser storage is enabled.</p>');
      return;
    }
  }
  if (pinned?.key==='U'+id) pinned=null;
  if (!entry.fallback) URL.revokeObjectURL(entry.url);
  additions = additions.filter(p=>p!==entry);
  dialog.close();
  renderLibrary();
}
