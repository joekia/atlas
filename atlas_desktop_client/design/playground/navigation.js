'use strict';

// Keep input local to the live canvas. The comparison and saved thumbnails
// only render. A new preview gets its own pointers and camera.
function selectSong(index) {
  view.tag=index;
  const t=skyModel.songs[index];
  if (!view.labels) pop(t.name,`<p>${escapeText(t.artist)} · ${t.year||'Undated'}</p>
    <div class="button-row"><button class="primary" data-do="play-song" data-value="${index}">Play song</button></div>`);
  drawScenes();
}

function panCamera(v,cam,dx,dy) {
  v.panX=clamp(v.panX+dx/cam.w,-maxZoom,maxZoom);
  v.panY=clamp(v.panY+dy/cam.h,-maxZoom,maxZoom);
}
function turnCamera(v,dx,dy) {
  v.rotation=(v.rotation-dx)%TAU;
  v.tilt=clamp(v.tilt+dy,v.pair==='10' ? Math.PI/30 : -Math.PI/2,Math.PI/2);
}
function mapKey(event,canvas) {
  const {key,shiftKey}=event;
  const {cam}=mapFrames.get(canvas);
  if (event.ctrlKey||event.metaKey||event.altKey) return;
  const dx=Number(key==='ArrowRight')-Number(key==='ArrowLeft');
  const dy=Number(key==='ArrowDown')-Number(key==='ArrowUp');
  if (dx||dy) {
    if (shiftKey) panCamera(view,cam,40*dx,40*dy);
    else turnCamera(view,.12*dx,.08*dy);
  } else if (['+','=','-'].includes(key)) {
    zoomAround(view,cam,view.zoom*(key==='-' ? .8 : 1.25));
  } else if (key==='0'||key==='Home') Object.assign(view,homeCamera(view.pair));
  else if (key==='Enter'||key===' ') {
    demoAction('play-song',{dataset:{value:view.tag}});
  } else return;
  event.preventDefault();
  redraw();
}

function bindMap(canvas) {
  const pointers=new Map();
  const cameraNow=()=>camera(skyModel,view,canvas.clientWidth,canvas.clientHeight);
  const relative=event=>{
    const box=canvas.getBoundingClientRect();
    return {
      x:Number.isFinite(event.clientX)?event.clientX-box.left:box.width/2,
      y:Number.isFinite(event.clientY)?event.clientY-box.top:box.height/2,
    };
  };
  const midpoint=()=>{
    const [a,b]=pointers.values();
    return {x:(a.x+b.x)/2,y:(a.y+b.y)/2,d:Math.max(1,Math.hypot(a.x-b.x,a.y-b.y))};
  };
  const hit=event=>{
    const {x,y}=relative(event);
    return pickSong(mapFrames.get(canvas),x,y,event.pointerType==='touch'?16:7);
  };
  let drag=false,panning=false,hover=-1;
  const hint=canvas.parentElement.querySelector('.hover-song');
  function clearHover() {
    hover=-1;
    hint.hidden=true;
    canvas.style.cursor='';
  }
  canvas.addEventListener('pointerleave',clearHover);
  canvas.addEventListener('contextmenu',event=>event.preventDefault());
  canvas.addEventListener('blur',()=>canvas.classList.remove('pointer-focus'));
  canvas.addEventListener('keydown',event=>{
    canvas.classList.remove('pointer-focus');
    clearHover();
    mapKey(event,canvas);
  });
  canvas.addEventListener('pointerdown',event=>{
    if (pointers.size>=2 || event.button>2) return;
    event.preventDefault();
    canvas.classList.add('pointer-focus');
    canvas.focus({preventScroll:true});
    canvas.setPointerCapture(event.pointerId);
    clearHover();
    pointers.set(event.pointerId,relative(event));
    panning=event.shiftKey || event.button!==0;
    drag=pointers.size>1;
  });
  canvas.addEventListener('pointermove',event=>{
    const prev=pointers.get(event.pointerId);
    if (!prev) {
      if (pointers.size || event.pointerType==='touch') return;
      const i=hit(event);
      if (hover===i) return;
      if (i<0 || !view.labels || i===view.tag) { clearHover(); return; }
      hover=i;
      const t=skyModel.songs[i];
      const {screen,cam}=mapFrames.get(canvas);
      hint.textContent=t.name+' · '+t.artist;
      hint.hidden=false;
      hint.style.left=clamp(screen[i*3]+12,4,cam.w-hint.offsetWidth-4)+'px';
      const y=screen[i*3+1];
      hint.style.top=canvas.offsetTop+(y<50?y+14:y-hint.offsetHeight-12)+'px';
      canvas.style.cursor='pointer';
      return;
    }
    const pos=relative(event);
    const dx=pos.x-prev.x,dy=pos.y-prev.y;
    if (!drag && Math.hypot(dx,dy)<4) return;
    drag=true;
    if (pointers.size===2) {
      const cam=cameraNow();
      const a=midpoint();
      pointers.set(event.pointerId,pos);
      const b=midpoint();
      zoomAround(view,cam,view.zoom*b.d/a.d,a.x,a.y);
      panCamera(view,cam,b.x-a.x,b.y-a.y);
    } else {
      pointers.set(event.pointerId,pos);
      const {cam}=mapFrames.get(canvas);
      if (panning || event.shiftKey) panCamera(view,cam,dx,dy);
      else turnCamera(view,dx*TAU/cam.w,dy*Math.PI/(2*cam.h));
    }
    redraw();
  });
  function end(event) {
    if (!pointers.delete(event.pointerId)) return;
    if (event.type==='pointerup' && !panning && !drag) {
      const i=hit(event);
      if (i>=0) selectSong(i);
    }
  }
  for (const type of ['pointerup','pointercancel','lostpointercapture']) canvas.addEventListener(type,end);
  // Safari delivers native trackpad pinches as GestureEvents. Chromium
  // sends Ctrl+wheel, while touchscreens use the two pointers above.
  let startZoom;
  canvas.addEventListener('gesturestart',event=>{
    event.preventDefault();
    if (pointers.size>=2) return;
    startZoom=view.zoom;
    clearHover();
  });
  canvas.addEventListener('gesturechange',event=>{
    if (!startZoom || pointers.size>=2 || !Number.isFinite(event.scale)) return;
    event.preventDefault();
    const {x,y}=relative(event);
    zoomAround(view,cameraNow(),startZoom*event.scale,x,y);
    redraw();
  });
  canvas.addEventListener('gestureend',()=>{startZoom=null;});
  canvas.addEventListener('wheel',event=>{
    event.preventDefault();
    clearHover();
    const cam=cameraNow();
    const {x,y}=relative(event);
    const delta=event.deltaY*(event.deltaMode===1?18:event.deltaMode===2?cam.h:1);
    zoomAround(view,cam,view.zoom*Math.exp(-delta*(event.ctrlKey ? .009 : .0016)),x,y);
    redraw();
  },{passive:false});
}
