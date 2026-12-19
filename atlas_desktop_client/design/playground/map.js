'use strict';

// Family labels follow ATLAS. The palette order keeps Rock & Alt (0),
// Electronic (1), Pop (3) and Jazz (4) from the older saved mix studies.
const genres=['Rock & Alt','Electronic','Hip-Hop & Rap','Pop','Jazz & Blues','R&B & Soul','Classical & Score','Folk & Country','Other'];
const webFamilies=['Hip-Hop & Rap','R&B & Soul','Jazz & Blues','Classical & Score','Folk & Country',
  'Electronic','Rock & Alt','Pop','Other'];
const palettes={
  genre:['#54c4ad','#63a8dc','#ae90db','#b8d8f3','#9ed5c7','#d78caf','#e1e5e8','#ceb88d','#959ca5'],
  mono: ['#f1f3f5','#c3c6c9','#a5a7aa','#d9dbdd','#81858a','#c1bdbc','#fcfcfc','#b0adab','#94999c'],
  mist: ['#a5cbca','#86accc','#9096c3','#cee6ee','#88b9ae','#cdbfcf','#dfe8eb','#b2beb7','#8797a9'],
};
const paletteNames={genre:'ATLAS',mono:'Graphite',mist:'Glacier'};
const TAU=Math.PI*2;
const mapFont='"IBM Plex Mono", monospace';
const minZoom=.45, maxZoom=12;
function homeCamera(pair) {
  // Look across the year rings, and down onto the wide axes of ATLAS's
  // sound map so neighbouring families are easier to distinguish.
  const degrees=Math.PI/180;
  return {rotation:pair==='7'?100*degrees:0,tilt:(pair==='7'?70:25)*degrees,zoom:1,panX:0,panY:0};
}
function clamp(n,min,max) { return Math.max(min,Math.min(max,n)); }

function mapHash(key) {
  let seed=2166136261;
  for (const ch of String(key)) seed=Math.imul(seed^ch.codePointAt(0),16777619);
  return seed>>>0;
}
function randomSource(key) {
  let seed=mapHash(key);
  return ()=>{
    seed=(Math.imul(seed,1664525)+1013904223)>>>0;
    return seed/4294967296;
  };
}

// Same placement rules as ATLAS web's real.js expandLib. Keep measured
// coordinates. Place unanalysed songs near mapped album siblings, then
// fall back to their family's region. Inputs are stable across reloads.
function gaussian(hash) {
  const unit=h=>(h%100000)/100000;
  const u=Math.max(1e-6,unit(hash)),v=unit(Math.imul(hash,2654435761)>>>0);
  return Math.sqrt(-2*Math.log(u))*Math.cos(TAU*v);
}
function soundMap(songs) {
  const centres=genres.map(name=>{
    const i=webFamilies.indexOf(name),angle=TAU*i/webFamilies.length+.4,r=.48+i%3*.12;
    return [Math.cos(angle)*r,i%2 ? .18 : -.12,Math.sin(angle)*r];
  });
  const placed=new Map();
  const album=t=>t.albumKey ?? t.art ?? t.artist+'/'+t.album;
  for (const t of songs) if (t.g) {
    const key=album(t),sum=placed.get(key)||[0,0,0,0];
    for (let k=0;k<3;k++) sum[k]+=t.g[k];
    sum[3]++;
    placed.set(key,sum);
  }
  return songs.map(t=>{
    let point=t.g;
    if (!point) {
      const key=album(t),p=placed.get(key);
      const h=mapHash(t.key??(key+'/'+t.name)),a=mapHash(key);
      const c=centres[t.genre];
      point=p ? [
        p[0]/p[3]+gaussian(h)*.03,
        p[1]/p[3]+gaussian(h^7)*.03,
        p[2]/p[3]+gaussian(h^13)*.03,
      ] : [
        c[0]+gaussian(a)*.16+gaussian(h)*.07,
        c[1]+gaussian(a^3)*.14+gaussian(h^5)*.06,
        c[2]+gaussian(a^9)*.16+gaussian(h^11)*.07,
      ];
    }
    return [point[0],point[1]*.8,point[2]];
  });
}

// Use the two widest axes of the sound map to order each closed decade
// ring, as in ATLAS web. The third dimension is retained for Genres.
function soundDirections(points) {
  const axes=[0,1,2].map(k=>{
    const mean=points.reduce((sum,p)=>sum+p[k],0)/points.length;
    const spread=Math.sqrt(points.reduce((sum,p)=>sum+(p[k]-mean)**2,0)/points.length);
    return {k,mean,spread};
  }).sort((a,b)=>b.spread-a.spread);
  const component=(p,a)=>(p[a.k]-a.mean)/(a.spread||1);
  return points.map(p=>Math.atan2(component(p,axes[1]),component(p,axes[0])));
}

function decadeLayout(songs,points) {
  const byDecade=new Map();
  songs.forEach((t,i)=>{
    const decade=Math.floor(t.year/10)*10;
    if (!byDecade.has(decade)) byDecade.set(decade,[]);
    byDecade.get(decade).push(i);
  });
  const angles=soundDirections(points);
  const bands=[...byDecade].sort(([a],[b])=>(a||Infinity)-(b||Infinity)).map(([year,ids])=>
    ({name:year?year+'s':'Undated',ids,weight:Math.sqrt(ids.length)}));
  // Give busy decades more room without making a sparse decade disappear.
  const minimum=Math.max(...bands.map(b=>b.weight))*.32;
  const total=bands.reduce((n,b)=>n+Math.max(minimum,b.weight),0);
  const disc=new Array(songs.length);
  let edge=0;
  for (const band of bands) {
    const {ids}=band;
    const width=Math.max(minimum,band.weight)/total;
    const years=[...new Set(ids.map(i=>songs[i].year))].sort((a,b)=>a-b);
    const oldest=ids.find(i=>songs[i].year===years[0]);
    ids.sort((a,b)=>angles[a]-angles[b]);
    ids.forEach((i,j)=>{
      const t=songs[i], rand=randomSource(t.key??t.artist+'/'+t.name);
      const angle=TAU*(j+.15+.7*rand())/ids.length;
      const year=(years.indexOf(t.year)+.04+.92*rand())/years.length;
      const r=edge===0 && i===oldest ? 0 : edge+width*(edge===0?Math.sqrt(year):year);
      disc[i]=[r*Math.cos(angle),0,r*Math.sin(angle)];
    });
    edge+=width;
    band.edge=edge;
  }
  return {disc,bands};
}

// Some editions share exactly the same measured sound coordinates. Keep
// the first at its location and fan the other pins within the album's
// placement tolerance. Leave the source coordinates and ring order intact.
function fanDuplicates(points) {
  const counts=new Map();
  for (const p of points) {
    const k=p.join(',');
    const count=counts.get(k)||0;
    counts.set(k,count+1);
    if (!count) continue;
    const a=count*Math.PI*(3-Math.sqrt(5)), r=.03*Math.sqrt(count/(count+4));
    p[0]+=r*Math.cos(a);
    p[1]+=r*Math.sin(a);
    p[2]+=r*Math.cos(a*2);
  }
}

function mapModel(songs) {
  const points=soundMap(songs);
  const {disc,bands}=decadeLayout(songs,points);
  fanDuplicates(points);
  const groups=genres.map((name,genre)=>({name,genre,indices:[],centre:[0,0,0]}));
  const index=new Map();
  let extent=0;
  songs.forEach((t,i)=>{
    index.set(t,i);
    const group=groups[t.genre];
    group.indices.push(i);
    const p=points[i];
    extent=Math.max(extent,Math.hypot(...p));
    for (let k=0;k<3;k++) group.centre[k]+=p[k];
  });
  for (const g of groups) if (g.indices.length) g.centre=g.centre.map(n=>n/g.indices.length);
  return {songs,points,disc,bands,groups,index,extent:extent||1};
}

// The disc and constellation share a perspective camera. Angles are in
// radians and panning is stored as a fraction of the viewport for resizing.
// Fit the projected song positions with a margin on all four edges.
// For a sparse map the origin can be far from the bounding box. Recenter
// around the data, without ever changing the user's pan or zoom values.
function constellationBounds(model,sy,cy,st,ct,focal) {
  let left=Infinity,right=-Infinity,top=Infinity,bottom=-Infinity;
  for (const p of model.points) {
    const z=p[0]*sy+p[2]*cy;
    const scale=1/(1-(z*ct-p[1]*st)/(model.extent*focal));
    const x=(p[0]*cy-p[2]*sy)*scale;
    const y=(p[1]*ct+z*st)*scale;
    left=Math.min(left,x);
    right=Math.max(right,x);
    top=Math.min(top,y);
    bottom=Math.max(bottom,y);
  }
  return {width:right-left,height:bottom-top,cx:(left+right)/2,cy:(top+bottom)/2};
}

function camera(model,v,w,h) {
  const ring=v.pair==='10', tilt=v.tilt;
  const sy=Math.sin(v.rotation),cy=Math.cos(v.rotation),st=Math.sin(tilt),ct=Math.cos(tilt);
  const focal=3.4;
  const b=ct/focal;
  const compact=w<=710;
  const frameW=w*(compact ? .93 : .842);
  const frameH=h*(compact ? .92 : w<930 && h<455 ? .74 : .81);
  let radius,offsetX=0,offsetY=0;
  const x=w/2+w*v.panX,y=h/2+h*v.panY;
  if (ring) {
    radius=Math.min(frameW*Math.sqrt(1-b*b),frameH*(1-b*b)/st)/2;
    offsetY=st*b/(1-b*b);
  } else {
    const bounds=constellationBounds(model,sy,cy,st,ct,focal);
    radius=Math.min(frameW/Math.max(.1,bounds.width),frameH/Math.max(.1,bounds.height));
    offsetX=bounds.cx;
    offsetY=bounds.cy;
  }
  const scale=radius*v.zoom;
  const depth=1/(focal*(ring?1:model.extent));
  // Apply yaw, then pitch, then perspective divide. Reuse the destination
  // buffer so dragging with thousands of points doesn't allocate per song.
  function project(p,out,at=0) {
    const a=p[0]*cy-p[2]*sy,z=p[0]*sy+p[2]*cy;
    const s=1/(1-(z*ct-p[1]*st)*depth);
    out[at]=x+(a*s-offsetX)*scale;
    out[at+1]=y+((p[1]*ct+z*st)*s-offsetY)*scale;
    out[at+2]=s;
    return out;
  }
  return {w,h,x,y,ring,radius,project};
}

function zoomAround(v,cam,zoom,x=cam.w/2,y=cam.h/2) {
  zoom=clamp(zoom,minZoom,maxZoom);
  const factor=1-zoom/v.zoom;
  v.panX=clamp(v.panX+(x-cam.x)/cam.w*factor,-maxZoom,maxZoom);
  v.panY=clamp(v.panY+(y-cam.y)/cam.h*factor,-maxZoom,maxZoom);
  v.zoom=zoom;
}

const mapFrames=new WeakMap();

function drawBands(ctx,cam,model) {
  ctx.strokeStyle='#99afc141';
  ctx.lineWidth=.85;
  const p=[],point=[0,0,0];
  for (const {edge} of model.bands) {
    ctx.beginPath();
    for (let i=0;i<=180;i++) {
      const a=i*TAU/180;
      point[0]=edge*Math.cos(a);
      point[2]=edge*Math.sin(a);
      cam.project(point,p);
      if (i) ctx.lineTo(p[0],p[1]);
      else ctx.moveTo(p[0],p[1]);
    }
    ctx.closePath();
    ctx.stroke();
  }
}

function drawMap(canvas,model,v) {
  const w=canvas.clientWidth,h=canvas.clientHeight;
  if (!w || !h) return;
  const dpi=Math.min(window.devicePixelRatio||1,3);
  if (canvas.width!==Math.round(w*dpi)) canvas.width=Math.round(w*dpi);
  if (canvas.height!==Math.round(h*dpi)) canvas.height=Math.round(h*dpi);
  const ctx=canvas.getContext('2d');
  ctx.setTransform(dpi,0,0,dpi,0,0);
  ctx.clearRect(0,0,w,h);
  const cam=camera(model,v,w,h);
  let frame=mapFrames.get(canvas);
  if (!frame || frame.model!==model) {
    frame={model,screen:new Float32Array(model.songs.length*3)};
    mapFrames.set(canvas,frame);
  }
  const {screen}=frame;
  const groups=v.genre<0?model.groups:[model.groups[v.genre]];
  Object.assign(frame,{cam,groups});
  if (cam.ring) drawBands(ctx,cam,model);
  const space=cam.ring?model.disc:model.points;
  const size=clamp(Math.sqrt(w*h)/390,1.65,3)*clamp(Math.sqrt(v.zoom),.8,2.2);
  // One square for one visible recording, including the selected track.
  // Only perspective and magnification affect size. No dust, bloom or
  // playback-dependent particle count. Grouping draw calls saves fill changes.
  for (const group of groups) {
    ctx.fillStyle=palettes[v.palette][group.genre];
    for (const i of group.indices) {
      const j=i*3;
      cam.project(space[i],screen,j);
      const x=screen[j],y=screen[j+1],side=size*screen[j+2];
      if (x<0 || y<0 || x>w || y>h) continue;
      ctx.fillRect(x-side/2,y-side/2,side,side);
    }
  }
  if (v.labels) drawMapLabels(ctx,frame,v);
  const i=v.tag*3;
  const x=screen[i],y=screen[i+1];
  if (x>=0 && x<=w && y>=0 && y<=h) {
    const r=clamp(size*4.45,10,14);
    ctx.beginPath();
    for (const dx of [-r,r]) for (const dy of [-r,r]) {
      ctx.moveTo(x+dx*.43,y+dy);
      ctx.lineTo(x+dx,y+dy);
      ctx.lineTo(x+dx,y+dy*.43);
    }
    ctx.lineWidth=3.5;
    ctx.strokeStyle='#060709d9';
    ctx.stroke();
    ctx.lineWidth=1.5;
    ctx.strokeStyle='#f5f6f7';
    ctx.stroke();
  }
  return frame;
}

function drawMapLabels(ctx,{cam,model,groups,screen},v) {
  const {w,h}=cam;
  const font=clamp(w/106,10,14);
  ctx.font=font+'px '+mapFont;
  ctx.textBaseline='middle';
  ctx.textAlign='center';
  ctx.lineWidth=4;
  ctx.lineJoin='round';
  ctx.strokeStyle='#060709e8';
  const placed=[{x:screen[v.tag*3],y:screen[v.tag*3+1],width:32}];
  function label(name,[x,y],colour) {
    if (x<20 || x>w-20 || y<font || y>h-font) return;
    const width=ctx.measureText(name).width+12;
    const gap=cam.ring?1.1*font:font+6;
    if (placed.some((p,i)=>Math.abs(p.y-y)<(i?gap:font+10) && Math.abs(p.x-x)<(p.width+width)/2)) return;
    placed.push({x,y,width});
    ctx.strokeText(name,x,y);
    ctx.fillStyle=colour;
    ctx.fillText(name,x,y);
  }
  if (cam.ring) {
    const x=Math.sin(v.rotation),z=Math.cos(v.rotation);
    for (const b of model.bands) {
      const pos=cam.project([x*b.edge,0,z*b.edge],[]);
      label(b.name,pos,'#a9b1ba');
    }
  } else {
    for (const g of groups) if (g.indices.length) {
      const pos=cam.project(g.centre,[]);
      pos[1]-=font*1.7;
      if (Math.abs(pos[1]-screen[v.tag*3+1])<font+8) pos[1]+=font*3.4;
      label(g.name,pos,'#e2e6eb');
    }
  }
}

// Use the actual rendered frame for picking. A small constant radius permits
// precise mouse selection in dense areas, with extra room for a fingertip.
function pickSong(frame,x,y,radius=7) {
  let best=-1,distance=radius*radius;
  for (const g of frame.groups) for (const i of g.indices) {
    const j=i*3;
    const dx=frame.screen[j]-x;
    if (Math.abs(dx)>radius) continue;
    const dy=frame.screen[j+1]-y;
    const d=dx*dx+dy*dy;
    if (d<distance) { best=i; distance=d; }
  }
  return best;
}

function connectSong(canvas,tag,{cam,screen},v) {
  const x=screen[v.tag*3],y=screen[v.tag*3+1];
  const {w,h}=cam;
  const outside=x<0 || x>w || y<0 || y>h;
  tag.classList.toggle('offscreen',outside);
  const left=x<w*.42 && (x>w*.27 || y>h*.31) || (x>w*.73 && y<h*.31);
  tag.classList.toggle('left',left);
  if (w<=710 || outside) {
    tag.style.top='';
    return;
  }
  const inset=left ? tag.offsetLeft+tag.offsetWidth+13 : tag.offsetLeft-13;
  const endY=tag.offsetTop+tag.querySelector('strong').offsetHeight/2+3;
  const dx=inset-x,dy=endY-y;
  const sign=Math.sign(dx);
  const length=Math.min(Math.abs(dx)*.57,Math.abs(dy));
  const ctx=canvas.getContext('2d');
  ctx.lineWidth=1;
  ctx.strokeStyle='#e0e5efa1';
  ctx.beginPath();
  ctx.moveTo(x+sign*8,y+Math.sign(dy)*Math.min(8,Math.abs(dy)));
  ctx.lineTo(x+sign*length,endY);
  ctx.lineTo(inset,endY);
  ctx.stroke();
}
