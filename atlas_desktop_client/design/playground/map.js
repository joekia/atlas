'use strict';

const palettes = {
  genre: ['#e9edf2','#b4d0df','#9da9d5','#d5b5ac','#8bb9b5'],
  mono:  ['#fafafa','#d4d4d4','#aeaeae','#939393','#767676'],
  mist:  ['#ebf5f4','#c5e3df','#9bd2cd','#8fa5b2','#88a29e'],
};
const paletteNames = {genre:'Silver', mono:'Graphite', mist:'Glacier'};
const genres = ['Alternative', 'Electronic', 'Ambient', 'Pop', 'Jazz'];
const TAU = Math.PI * 2;
const mapFont = '"IBM Plex Mono", monospace';
const highlight = '#ffca85';

function randomSource(seed) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
}

// Clockwise from twelve o'clock. Each track occupies its duration in the
// original running order, even when another genre is being filtered out.
function timeline(songs) {
  const seconds=songs.reduce((n,t)=>n+t.length,0);
  let cursor=0;
  return songs.map((t,index)=>{
    const start=TAU*(cursor/seconds-.25);
    cursor+=t.length;
    const end=TAU*(cursor/seconds-.25);
    return {index,start,end,angle:(start+end)/2};
  });
}
function yearRadius(year) {
  // Keep one year of space between the youngest track and the time scale.
  return (year-firstYear)/(lastYear-firstYear+1);
}
function discPlane(w,h,v) {
  const compact=w<=710;
  const ring=v.pair==='10';
  const radius=compact ? Math.min(w*.418,(h-214)*.402) :
    ring ? Math.min(w*.222,h*.385) : Math.min(w*.347,h*.51);
  return {cx:w*.5,cy:h*(compact ? .49 : .47),radius:Math.max(1,radius)*v.zoom};
}
function discPoint(plane,r,angle) {
  const distance=plane.radius*r;
  return [plane.cx+distance*Math.cos(angle),plane.cy+distance*Math.sin(angle)];
}
function discAngle(plane,x,y) {
  return Math.atan2(y-plane.cy,x-plane.cx);
}
function positions(v) {
  return timeline(mix).map(item=>{
    const song=mix[item.index];
    const ring=v.pair==='10';
    return {...item, r:ring ? yearRadius(song.year) : Math.hypot(song.x,song.y),
      phase:ring ? item.angle : Math.atan2(song.y,song.x)};
  });
}

// Each grain belongs to a particular song and represents a minute listened.
// The small offset is stable when changing colour, zoom or genre. In Orbits
// the offset follows its groove. In Genres it clusters around the sound map
// coordinates of the song, with the vertical compression of web Explore.
const clouds=new Map();
function listeningCloud(pair) {
  if (clouds.has(pair)) return clouds.get(pair);
  const rand=randomSource(8127);
  const gaussian=()=>Math.sqrt(-2*Math.log(1-rand()))*Math.cos(TAU*rand());
  const groups=positions({pair}).map(({index,r,phase})=>{
    const t=mix[index];
    return Array.from({length:t.minutes},()=>{
      let x,y;
      if (pair==='10') {
        const haze=rand()<.22;
        // Spread the oldest track around the centre. Reflect the last
        // groove's outliers inward so they never obscure the time scale.
        const spread=(r===0 || haze) ? .079 : .012+.02*r;
        const offset=Math.abs(r+gaussian()*spread);
        const distance=offset>1 ? 2-offset : offset;
        const a=r===0 ? rand()*TAU : phase+gaussian()*(haze ? 2.1 : 1.02)+3*(distance-r);
        x=Math.cos(a)*distance;
        y=Math.sin(a)*distance;
      } else {
        const width=rand()<.17 ? .22 : .056+.063*rand();
        x=t.x+gaussian()*width;
        y=t.y+gaussian()*width*.8;
      }
      return {x,y,size:.63+rand()**4*1.5,alpha:.18+.77*rand()**1.5};
    });
  });
  clouds.set(pair,groups);
  return groups;
}

// Cache the texture on its own surface. The few labels and hit targets can
// move independently during a manual drag without repainting every minute.
const fields=new WeakMap();
function paintField(g,v,plane,dpr) {
  const {cx,cy,radius}=plane;
  const side=radius*2.52;
  const pixels=Math.min(2800,Math.ceil(side*Math.max(1.65,dpr)));
  const key=[pixels,side,v.pair,v.genre,v.density,v.glow,v.zoom,v.palette].join('/');
  let field=fields.get(g.canvas);
  if (field?.key!==key) {
    const sheet=document.createElement('canvas');
    sheet.width=sheet.height=pixels;
    const ink=sheet.getContext('2d');
    ink.translate(pixels/2,pixels/2);
    ink.scale(pixels/side,pixels/side);
    ink.globalCompositeOperation='lighter';
    const size=Math.min(1.5,Math.max(.73,radius/(255*v.zoom)))*Math.sqrt(v.zoom);
    const power=v.glow/100;
    for (const [index,points] of listeningCloud(v.pair).entries()) {
      const t=mix[index];
      if (v.genre!==-1 && v.genre!==t.genre) continue;
      const colour=palettes[v.palette][t.genre];
      const count=Math.round(points.length*v.density/100);
      for (let i=0;i<count;i++) {
        const p=points[i], x=p.x*radius, y=p.y*radius;
        const width=p.size*size*(v.pair==='10'?1:.81);
        ink.fillStyle=colour;
        ink.globalAlpha=p.alpha*(v.pair==='10'?1:.66);
        ink.fillRect(x-width/2,y-width/2,width,width);
        if (power && i%39===0) {
          const r=24*size;
          const glow=ink.createRadialGradient(x,y,0,x,y,r);
          glow.addColorStop(0,colour);
          glow.addColorStop(.21,colour+'42');
          glow.addColorStop(1,colour+'00');
          ink.fillStyle=glow;
          ink.globalAlpha=power*p.alpha*(v.pair==='10' ? .47 : .21);
          ink.fillRect(x-r,y-r,r*2,r*2);
        }
      }
    }
    field={sheet,key};
    fields.set(g.canvas,field);
  }
  g.save();
  g.translate(cx,cy);
  g.rotate(v.rotation);
  g.drawImage(field.sheet,-side/2,-side/2,side,side);
  g.restore();
}

function plotRings(g,v,plane,dots) {
  const {cx,cy,radius}=plane;
  function arc(r,start,end,colour,width=1) {
    g.beginPath();
    g.arc(cx,cy,r*radius,start,end);
    g.strokeStyle=colour;
    g.lineWidth=width;
    g.stroke();
  }
  function tick(a,r1,r2,colour) {
    g.beginPath();
    g.moveTo(...discPoint(plane,r1,a));
    g.lineTo(...discPoint(plane,r2,a));
    g.lineWidth=1;
    g.strokeStyle=colour;
    g.stroke();
  }
  for (let year=firstYear+1;year<=lastYear;year++) {
    arc(yearRadius(year),0,TAU,year%10===0?'#b8cbd05c':'#c3d7f11c',.7);
  }
  const selected=dots.find(d=>d.index===v.tag);
  if (selected) {
    arc(selected.r,0,TAU,'#edbe773d');
    tick(selected.phase+v.rotation,selected.r,1.025,'#ffcb8599');
  }
  // Each line at the rim marks one minute of the mix. The longer lines
  // separate tracks and the highlighted arc shows the selected duration.
  const seconds=mix.reduce((n,t)=>n+t.length,0);
  for (let s=0;s<seconds;s+=60) {
    const a=TAU*(s/seconds-.25)+v.rotation;
    tick(a,1.005,1.018,'#bdcada75');
  }
  for (const {index,start,end} of timeline(mix)) {
    const active=index===v.tag, enabled=v.genre<0||mix[index].genre===v.genre;
    const a=start+v.rotation;
    tick(a,.994,1.045,enabled?'#b4c2cd96':'#b4c2cd30');
    arc(1.03,a+.009,end+v.rotation-.009,
      active?highlight:enabled?'#d2d9e094':'#aeb9bf30',active?3:1);
  }
}

function drawMap(canvas,v) {
  const w=canvas.clientWidth, h=canvas.clientHeight;
  if (!w || !h) return;
  const dpr=Math.min(devicePixelRatio||1,2);
  const width=Math.round(w*dpr),height=Math.round(h*dpr);
  if (canvas.width!==width || canvas.height!==height) {
    canvas.width=width;
    canvas.height=height;
  }
  const g=canvas.getContext('2d',{alpha:false});
  g.setTransform(dpr,0,0,dpr,0,0);
  g.fillStyle='#060709';
  g.fillRect(0,0,w,h);
  const plane=discPlane(w,h,v);
  const dots=positions(v).filter(d=>v.genre===-1 || mix[d.index].genre===v.genre);
  for (const d of dots) {
    [d.x,d.y]=discPoint(plane,d.r,d.phase+v.rotation);
  }
  if (v.pair==='10') plotRings(g,v,plane,dots);
  paintField(g,v,plane,dpr);
  return {plane,dots,g,w,h};
}

// Labels stay horizontal. Reserve space for the controls, the selected song
// and the other markers before placing dates or names on the canvas.
function annotateMap(scene,v,chart) {
  const {g,plane,dots,w,h}=chart;
  const layer=scene.querySelector('.targets');
  const rect=layer.getBoundingClientRect();
  const scale=rect.width/w;
  const boxes=[...scene.querySelectorAll('.mix-title > *, .map-tools > *, .song-tag, .map-key')].map(el=>{
    const b=el.getBoundingClientRect();
    return {left:(b.left-rect.left)/scale-8,top:(b.top-rect.top)/scale-6,
      right:(b.right-rect.left)/scale+8,bottom:(b.bottom-rect.top)/scale+8};
  });
  const clear=(x,y,dx,dy)=>x>dx && x<w-dx && y>dy && y<h-dy &&
    !boxes.some(b=>x+dx>b.left && x-dx<b.right && y+dy>b.top && y-dy<b.bottom);
  const tag=dots.find(d=>d.index===v.tag);
  const label=scene.querySelector('.song-tag');
  if (tag && label && w>710 && clear(tag.x,tag.y,4,4)) {
    const b=label.getBoundingClientRect();
    const tx=(b.left-rect.left)/scale-9, ty=(b.top-rect.top)/scale+10;
    const dx=tx-tag.x, dy=ty-tag.y;
    const elbow=Math.min(Math.abs(dx)*.8,Math.abs(dy));
    g.beginPath();
    g.moveTo(tag.x,tag.y);
    g.lineTo(tag.x+elbow*Math.sign(dx),ty);
    g.lineTo(tx,ty);
    g.strokeStyle='#ffca8588';
    g.lineWidth=.9;
    g.stroke();
    g.fillStyle=highlight;
    g.fillRect(tx-1.5,ty-1.5,3,3);
  }

  const visible=dots.filter(d=>clear(d.x,d.y,10,10));
  const controls=visible.map(({index,x,y})=>{
    const t=mix[index];
    // Keep neighbouring controls independently clickable on short displays.
    const distance=Math.min(23,...visible.filter(d=>d.index!==index)
      .map(d=>Math.max(Math.abs(d.x-x),Math.abs(d.y-y))));
    const dotSize=(3+3*Math.sqrt(t.plays/250))*Math.min(1.2,v.zoom);
    return `<button class="target" data-do="song" data-value="${index}" aria-pressed="${v.tag===index}"
      style="left:${x}px;top:${y}px;--star:${palettes[v.palette][t.genre]};--dot:${dotSize}px;--hit:${distance}px"
      aria-label="Select ${t.name} by ${t.artist}" title="${t.name} · ${t.artist} · ${t.year}"></button>`;
  });
  for (const {x,y} of visible) boxes.push({left:x-11,right:x+11,top:y-11,bottom:y+11});
  if (v.pair==='10' && v.labels && plane.radius>130) {
    for (const d of dots) {
      const [x,y]=discPoint(plane,1.093,d.angle+v.rotation);
      if (!clear(x,y,9,9)) continue;
      const number=String(d.index+1).padStart(2,'0');
      controls.push(`<button class="rim-index" data-do="song" data-value="${d.index}" tabindex="-1"
        aria-label="Select ${number} · ${mix[d.index].name}" aria-pressed="${v.tag===d.index}"
        style="left:${x}px;top:${y}px">${number}</button>`);
      boxes.push({left:x-10,right:x+10,top:y-9,bottom:y+9});
    }
  }
  if (!v.labels) {
    layer.innerHTML=controls.join('');
    return;
  }
  const fontSize=Math.max(10,Math.min(14,w/107));
  g.font=fontSize+'px '+mapFont;
  g.textBaseline='middle';
  g.textAlign='center';
  function caption(title,x,y,colour) {
    const dx=g.measureText(title).width/2+4, dy=fontSize*.8;
    if (!clear(x,y,dx,dy)) return false;
    boxes.push({left:x-dx,top:y-dy,right:x+dx,bottom:y+dy});
    g.fillStyle='#060709da';
    g.fillRect(x-dx,y-dy,dx*2,dy*2);
    g.fillStyle=colour;
    g.fillText(title,x,y);
    return true;
  }
  if (v.pair==='10') {
    const firstDecade=Math.ceil((firstYear+1)/10)*10;
    for (let year=firstDecade;year<=lastYear;year+=10) {
      for (const a of [1.82,2.2,1.49,2.65,3.14]) {
        const [x,y]=discPoint(plane,yearRadius(year),a);
        if (caption(String(year),x,y,'#c4cdd2')) break;
      }
    }
    if (w>=850) {
      // Short titles at the rim are landmarks for finding familiar songs.
      for (const d of dots) {
        const name=mix[d.index].name;
        if (d===tag || name.length>14) continue;
        const a=d.angle+v.rotation;
        if (Math.abs(Math.cos(a))<.71) continue;
        const [x,y]=discPoint(plane,1.155,a);
        const dir=Math.sign(Math.cos(a));
        const title=name.toUpperCase();
        const tx=x+dir*(24+g.measureText(title).width/2);
        const dx=g.measureText(title).width/2+6;
        if (!clear(tx,y,dx,12)) continue;
        boxes.push({left:tx-dx,right:tx+dx,top:y-12,bottom:y+12});
        controls.push(`<button class="rim-caption" data-do="song" data-value="${d.index}" tabindex="-1"
          style="left:${tx}px;top:${y}px;font-size:${fontSize}px">${title}</button>`);
        g.beginPath();
        g.moveTo(x,y);
        g.lineTo(x+dir*16,y);
        g.strokeStyle='#b9c5d196';
        g.stroke();
      }
    }
  } else {
    for (const [i,name] of genres.entries()) {
      const family=dots.filter(d=>mix[d.index].genre===i);
      if (!family.length) continue;
      const x=family.reduce((s,d)=>s+d.x,0)/family.length;
      const y=family.reduce((s,d)=>s+d.y,0)/family.length;
      for (const [dx,dy] of [[0,0],[0,-25],[0,25],[-43,0],[43,0],[0,-47],[0,47],[67,22],[-67,-22],[0,72],[0,-72]]) {
        if (caption(name,x+dx,y+dy,'#f6f8fc')) break;
      }
    }
  }
  layer.innerHTML=controls.join('');
}
