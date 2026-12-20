'use strict';

// Bind the renderer to the active canvas. The comparison and saved thumbnails
// have no animation loop. Detached canvases never schedule a second frame.
const mapFrames=new WeakMap();
function drawMap(canvas,model,v,frozen=false) {
  const w=canvas.clientWidth,h=canvas.clientHeight;
  if (!w||!h) return;
  const small=Math.min(window.innerWidth,window.innerHeight)<600;
  const ratio=Math.min(small?1.75:2,window.devicePixelRatio||1);
  if (canvas.width!==Math.round(w*ratio)) canvas.width=Math.round(w*ratio);
  if (canvas.height!==Math.round(h*ratio)) canvas.height=Math.round(h*ratio);
  let frame=mapFrames.get(canvas);
  if (!frame||frame.model!==model||frame.v!==v||frame.small!==small) {
    frame=createOrbitFrame(canvas.getContext('2d',{alpha:false}),model,v,small);
    mapFrames.set(canvas,frame);
  }
  frame.update(w,h,ratio,frozen||!v.motion||matchMedia('(prefers-reduced-motion: reduce)').matches);
  if (v.labels) attachTag(canvas,frame);
  frame.draw();
  if (frame.pending||frame.still||document.hidden) return;
  let last=performance.now();
  function tick(now) {
    frame.pending=false;
    if (!canvas.isConnected||frame.still||document.hidden||mapFrames.get(canvas)!==frame) return;
    frame.advance((now-last)/1000);
    last=now;
    frame.draw();
    frame.pending=requestAnimationFrame(tick);
  }
  frame.pending=requestAnimationFrame(tick);
}

// Measure the tag and protected title box on a resize or label change.
// Animation only writes transforms and opacity, never reads layout.
function attachTag(canvas,frame) {
  const {v,cam}=frame;
  const sky=canvas.parentElement;
  const count=$('.mix-title',sky);
  const readout=$('.map-readout',sky);
  const tools=$('.map-tools',sky);
  const top=$('.scene-nav',sky.closest('.scene')).offsetHeight;
  let tag=$('.song-tag',sky);
  const left=count.offsetLeft,y=count.offsetTop;
  const room=frame.room={
    keep:[left,y,left+count.offsetWidth,y+count.offsetHeight],
    ceiling:top+12,floor:tools.offsetTop-12,
    w:tag.offsetWidth,h:tag.offsetHeight,
  };
  let last='';
  frame.onTag=(i,x,y,flip,alpha)=>{
    if (+tag.dataset.value!==i) {
      tag.outerHTML=selectedSong(i);
      tag=$('.song-tag',sky);
      readout.innerHTML=mapReadout({...v,tag:i});
      room.w=tag.offsetWidth;
      room.h=tag.offsetHeight;
      last='';
    }
    const left=clamp(flip?x-room.w:x,10,cam.w-room.w-10);
    const top=clamp(y-14,room.ceiling,room.floor-room.h);
    const transform=`translate(${Math.round(left)}px,${Math.round(top)}px)`;
    const key=transform+flip+alpha;
    if (last===key) return;
    last=key;
    tag.dataset.flip=flip?'x':'';
    tag.style.transform=transform;
    tag.style.opacity=alpha;
    tag.style.visibility=alpha<.01?'hidden':'visible';
  };
}

function resetMap(canvas) {
  const frame=mapFrames.get(canvas);
  if (frame) frame.velocity=0;
  Object.assign(view,homeCamera(view.pair,view.ordered));
}

// Genres extends past the preview edges. An explicit "Find in Orbits"
// action should never strand its target under the transport or off stage.
function revealSong(canvas,index) {
  const f=mapFrames.get(canvas);
  if (!f) return;
  const {cam,px,py,room}=f;
  const x=px[index],y=py[index];
  const blocked=x<20 || x>cam.w-20 || y<room.ceiling || y>room.floor ||
    (x<room.keep[2] && y>room.keep[1]);
  if (!blocked) return;
  panCamera(view,cam,cam.w*.58-x,cam.h*.43-y);
  drawScenes();
}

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
function turnCamera(v,cam,dx,dy) {
  v.rotation=wrapDrag(v.rotation+dx);
  if (dy) v.tilt=clamp(cameraTilt(v,cam.portrait)+dy,v.pair==='10' ? Math.PI/30 : -Math.PI/2,Math.PI/2);
}
function mapKey(event,canvas) {
  const {key,shiftKey}=event;
  const frame=mapFrames.get(canvas);
  const {cam}=frame;
  frame.velocity=0;
  if (event.ctrlKey||event.metaKey||event.altKey) return;
  const dx=Number(key==='ArrowRight')-Number(key==='ArrowLeft');
  const dy=Number(key==='ArrowDown')-Number(key==='ArrowUp');
  if (dx||dy) {
    if (shiftKey) panCamera(view,cam,40*dx,40*dy);
    else turnCamera(view,cam,.12*dx,.08*dy);
  } else if (['+','=','-'].includes(key)) {
    zoomAround(view,cam,view.zoom*(key==='-' ? .8 : 1.25));
  } else if (key==='0'||key==='Home') resetMap(canvas);
  else if (key==='Enter'||key===' ') {
    demoAction('play-song',{dataset:{value:view.tag}});
  } else return;
  event.preventDefault();
  redraw();
}

function bindMap(canvas) {
  const pointers=new Map();
  const cameraNow=()=>camera(view,canvas.clientWidth,canvas.clientHeight);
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
  let drag=false,panning=false;
  function clearHover() {
    const frame=mapFrames.get(canvas);
    if (!frame) return;
    frame.hover=-1;
    canvas.parentElement.querySelector('.hover-song').hidden=true;
    if (frame.still) frame.draw();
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
    const frame=mapFrames.get(canvas);
    frame.dragging=true;
    frame.velocity=0;
    pointers.set(event.pointerId,relative(event));
    panning=event.shiftKey || event.button!==0;
    drag=pointers.size>1;
  });
  canvas.addEventListener('pointermove',event=>{
    const prev=pointers.get(event.pointerId);
    if (!prev) {
      if (pointers.size || event.pointerType==='touch') return;
      const i=hit(event);
      const frame=mapFrames.get(canvas);
      if (frame.hover===i) return;
      if (i<0 || !view.labels || i===view.tag) { clearHover(); return; }
      frame.hover=i;
      const t=skyModel.songs[i],hint=canvas.parentElement.querySelector('.hover-song');
      const {px,py,cam}=frame;
      hint.textContent=t.name+' · '+t.artist;
      hint.hidden=false;
      hint.style.left=clamp(px[i]+12,4,cam.w-hint.offsetWidth-4)+'px';
      const y=py[i];
      hint.style.top=(y<110?y+14:y-hint.offsetHeight-12)+'px';
      if (frame.still) frame.draw();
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
      else {
        const frame=mapFrames.get(canvas);
        turnCamera(view,cam,dx*.006,dy*Math.PI/(2*cam.h));
        frame.velocity=frame.still?0:dx*.006;
      }
    }
    redraw();
  });
  function end(event) {
    if (!pointers.delete(event.pointerId)) return;
    const frame=mapFrames.get(canvas);
    if (pointers.size===0) frame.dragging=false;
    if (event.type!=='pointerup') frame.velocity=0;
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
