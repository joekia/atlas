'use strict';

// The five swatches always run from light to dark. Selection is marked by
// shape as well as colour so the same map works without any hue at all.
const palettes = {
  genre: ['#f3f5f7','#c6d2dc','#98acbf','#7a899f','#606e80'],
  mono:  ['#f8f8f8','#d1d1d1','#acacac','#898989','#666666'],
  mist:  ['#ebf5f4','#c1d8d5','#96b5b2','#779090','#546a6e'],
};
const paletteNames = {genre:'Silver', mono:'Graphite', mist:'Glacier'};
const genres = ['Alternative', 'Electronic', 'Ambient', 'Pop', 'Jazz'];
const TAU = Math.PI * 2;
function randomSource(seed) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
}

// The sample mix spans four decades. Each decade is a band on the record,
// with the ten year grooves running from the spindle out to the rim.
const bandEdges = [.182,.367,.567,.788,1];
// Stagger the decade starts to keep adjacent songs and dates apart.
const phases = [1.307,1.997,2.073,-1.052];
function decade(song) {
  return Math.floor((song.year-1990)/10);
}
function songAngle(song) {
  const band=decade(song);
  const songs=mix.filter(t=>decade(t)===band);
  return phases[band]+TAU*songs.indexOf(song)/songs.length;
}
function yearRadius(band,year) {
  const inner=bandEdges[band], width=bandEdges[band+1]-inner;
  return inner+width*(.05+.09*(year+.5));
}

// Project the flat record onto the screen. The grain, engraved lines, song
// markers and drag gesture share a single scale about the fixed spindle.
function discPlane(w,h,v) {
  const compact=w<=710;
  const round=Math.sin(v.pitch*Math.PI/180);
  const radius=Math.min(w*(compact ? .471 : .438),h*(compact ? .29 : .36)/round)*v.zoom;
  const cx=w*(compact ? .5 : .516);
  const cy=h*(compact ? .525 : .484);
  return {cx,cy,round,radius};
}
function discPoint(plane,r,angle) {
  const distance=plane.radius*r;
  return [plane.cx+distance*Math.cos(angle),plane.cy+distance*plane.round*Math.sin(angle)];
}
function discAngle(plane,x,y) {
  return Math.atan2((y-plane.cy)/plane.round,x-plane.cx);
}

// Scatter a stable field of stars between the etched year lines. The denser
// streaks follow the grooves. Broader streams curl gently through all four.
let dust;
function sampleDust() {
  if (dust) return dust;
  const random=randomSource(8127);
  const stream=randomSource(9821);
  const bell=()=>random()+random()+random()+random()-2;
  dust=Array.from({length:36000},()=>{
    const band=Math.floor(Math.sqrt(random())*(bandEdges.length-1));
    const lane=Math.floor(random()*10);
    const haze=random()<.13;
    const r=yearRadius(band,lane)+bell()*(haze ? .09 : random()<.40 ? .004 : .019);
    let a=random()*TAU;
    const genre=Math.floor((a/TAU*5+9+bell()*.6+band*.86)%5);
    const arm=.5+.5*Math.cos(3*a+12*r+.44*Math.sin(a*6));
    const line=.58+.42*Math.sin(r*162+band);
    const size=(.54+random()**4*1.73)*(.86+.2*arm);
    const weight=.22+.65*arm**3+.31*line;
    let alpha=(.26+random()*.78)*(haze ? .35 : 1)*weight;
    // Pull part of the dust into three loose arms. Keep its radius so
    // narrowing the view to one genre still reveals the same grooves.
    if (stream()<.38) {
      const spread=stream()+stream()+stream()-1.5;
      a=TAU*Math.floor(stream()*3)/3-4*r+.3*spread+.09*Math.sin(14*r);
      alpha*=1.32;
    }
    return {x:Math.cos(a)*r,y:Math.sin(a)*r,genre,size,alpha};
  });
  return dust;
}

// Draw the light only when the settings change. The browser can then turn
// this surface as a single layer instead of redrawing 36,000 stars per frame.
function starField(canvas,v,plane,dpr) {
  const {radius,round,cx,cy}=plane;
  const side=radius*2.34;
  const pixels=Math.min(3072,Math.round(side*Math.max(dpr,1.5)));
  Object.assign(canvas.style,{left:cx+'px',top:cy+'px',width:side+'px',height:side+'px'});
  const project=`translate(-50%,-50%) scaleY(${round})`;
  const rotate=angle=>{ canvas.style.transform=project+' rotate('+angle+'rad)'; };
  const key=[pixels,side,round,v.zoom,v.density,v.glow,v.palette,v.genre].join('/');
  if (canvas.dataset.field===key) return rotate;
  canvas.width=canvas.height=pixels;
  const g=canvas.getContext('2d');
  g.translate(pixels/2,pixels/2);
  g.scale(pixels/side,pixels/side);
  const points=sampleDust();
  const count=Math.round(points.length*v.density/100*Math.min(1,side/850));
  const scale=Math.max(.72,Math.min(1.45,side/(1270*v.zoom)))*Math.sqrt(v.zoom);
  const colours=palettes[v.palette];
  g.globalCompositeOperation='lighter';
  for (let i=0;i<count;i++) {
    const p=points[i];
    if (v.genre!==-1 && v.genre!==p.genre) continue;
    const x=p.x*radius, y=p.y*radius, diameter=scale*p.size/Math.sqrt(round);
    const colour=colours[p.genre];
    g.fillStyle=colour;
    g.globalAlpha=Math.min(1,p.alpha);
    g.fillRect(x-diameter/2,y-diameter/2,diameter,diameter);
    if (i%47===0 && v.glow) {
      const size=34*scale;
      const flare=g.createRadialGradient(x,y,0,x,y,size);
      flare.addColorStop(0,colour);
      flare.addColorStop(.19,colour+'38');
      flare.addColorStop(1,colour+'00');
      g.fillStyle=flare;
      g.globalAlpha=Math.min(1,p.alpha*v.glow*.006);
      g.fillRect(x-size,y-size,size*2,size*2);
    }
  }
  g.globalCompositeOperation='destination-out';
  g.globalAlpha=1;
  g.fillStyle='#000';
  g.beginPath();
  g.arc(0,0,radius*bandEdges[0],0,TAU);
  g.fill();
  canvas.dataset.field=key;
  return rotate;
}

// A single pixel pass is quicker during drags than tens of thousands of
// individual canvas fills. Each grain contributes light in proportion to the
// area it covers on a pixel, including at fractional display scales.
function addDust(g,v,projection,halo,points) {
  const {cx,cy,radius,dpr}=projection;
  const {width,height}=g.canvas;
  const frame=g.getImageData(0,0,width,height);
  const rgb=palettes[v.palette].map(hex=>hex.slice(1).match(/../g).map(pair=>parseInt(pair,16)));
  const total=Math.round(points.length*v.density/100*Math.min(1,width/dpr/850));
  const u=Math.cos(v.rotation), t=Math.sin(v.rotation);
  const scale=Math.min(1.4,Math.max(.88,width/dpr/1350))*Math.sqrt(v.zoom);
  const flares=[];
  for (let i=0;i<total;i++) {
    const p=points[i];
    if (v.genre>=0 && p.genre!==v.genre) continue;
    const x=(cx+(p.x*u-p.y*t)*radius)*dpr;
    const y=(cy+(p.x*t+p.y*u)*radius)*dpr;
    if (x<0 || y<0 || x>=width || y>=height) continue;
    const s=p.size*scale*dpr;
    const colour=rgb[p.genre];
    for (let py=Math.floor(y);py<y+s && py<height;py++) {
      const opacity=p.alpha*(Math.min(y+s,py+1)-Math.max(y,py));
      for (let px=Math.floor(x);px<x+s && px<width;px++) {
        const light=opacity*(Math.min(x+s,px+1)-Math.max(x,px));
        const off=(py*width+px)*4;
        frame.data[off]+=light*colour[0];
        frame.data[off+1]+=light*colour[1];
        frame.data[off+2]+=light*colour[2];
      }
    }
    if (i%47===0 && v.glow) flares.push({x:x/dpr,y:y/dpr,c:palettes[v.palette][p.genre],a:v.glow*p.alpha/100});
  }
  g.putImageData(frame,0,0);
  g.globalCompositeOperation='lighter';
  for (const {x,y,c,a} of flares) {
    halo(x,y,28*scale,c,a*.12);
    halo(x,y,6*scale,c,a*.62);
  }
  g.globalCompositeOperation='source-over';
}

// A1b groups the same songs by genre. These are overlapping point clouds,
// with a small gap at each label and a common monochrome scale.
const groups = [
  [-.21,-.13,.25,.30,-.55], [.06,.14,.32,.19,-.61], [.23,-.31,.20,.22,.7],
  [-.24,.29,.23,.15,-.6], [.40,.015,.16,.16,.4],
];
let clusters;
function genreClouds() {
  if (clusters) return clusters;
  const random=randomSource(1979);
  const spread=()=>random()+random()+random()-1.5;
  clusters=Array.from({length:47500},(_,i)=>{
    const genre=mix[i%mix.length].genre;
    const [cx,cy,rx,ry,tilt]=groups[genre];
    const haze=random()<.23;
    const a=TAU*random();
    const r=Math.abs(spread())*(haze?1.7:.78)+.16;
    const u=rx*Math.cos(a)*r;
    const w=ry*Math.sin(a)*r;
    const x=cx+u*Math.cos(tilt)-w*Math.sin(tilt)+.021*Math.cos(46*w+genre);
    const y=cy+u*Math.sin(tilt)+w*Math.cos(tilt)+.026*Math.cos(31*u+genre);
    const size=.49+random()**5*1.62;
    const alpha=(.17+random()**2*.77)*(haze ? .54 : 1)*(.69+.31*Math.cos(r*25));
    return {x,y,size,alpha,genre};
  });
  return clusters;
}

function plotGenres(g,v,projection,halo,marker,labelsDrawn) {
  const {cx,cy,radius}=projection;
  const colours=palettes[v.palette];
  const cos=Math.cos(v.rotation), sin=Math.sin(v.rotation);
  function project(x,y) {
    return [cx+(x*cos-y*sin)*radius,cy+(x*sin+y*cos)*radius];
  }
  const labels=[];
  const songs=[];
  for (const [index,[x,y]] of groups.entries()) {
    if (v.genre>=0 && index!==v.genre) continue;
    const [px,py]=project(x,y);
    halo(px,py,radius*.4,colours[index],v.glow*.0023);
    labels.push({index,px,py});
    const list=mix.filter(t=>t.genre===index);
    for (const [i,t] of list.entries()) {
      const phase=i/list.length*TAU-.94;
      const r=.128+(i%3)*.027;
      const [sx,sy]=project(x+Math.cos(phase)*r,y+Math.sin(phase)*r);
      songs.push({index:mix.indexOf(t),x:sx,y:sy});
    }
  }
  addDust(g,v,projection,halo,genreClouds());
  if (v.labels) {
    g.font='12px "DM Mono", monospace';
    g.textAlign='center';
    g.globalAlpha=.94;
    g.shadowColor='#050607';
    g.shadowBlur=5;
    for (const {index,px,py} of labels) {
      if (songs.some(t=>Math.abs(t.x-px)<43 && Math.abs(t.y-py)<15)) continue;
      g.fillStyle=colours[0];
      g.lineWidth=3;
      g.strokeStyle='#060709ba';
      g.strokeText(genres[index],px,py+4);
      g.fillText(genres[index],px,py+4);
      labelsDrawn.push({x:px,y:py,r:36});
    }
    g.shadowBlur=0;
  }
  for (const {index,x,y} of songs) marker(index,x,y);
}

// The etched grooves and the light falling on them stay in place.
function plotDisc(g,v,projection,annotations) {
  const {cx,cy,radius,round,dpr}=projection;
  const w=g.canvas.width/dpr, h=g.canvas.height/dpr;
  const colours=palettes[v.palette];
  const intensity=v.glow/100;
  function path(r) {
    g.beginPath();
    g.ellipse(cx,cy,r*radius,r*radius*round,0,0,TAU);
  }
  function groove(r,opacity,pattern=[]) {
    g.globalAlpha=opacity;
    g.setLineDash(pattern);
    path(r);
    g.stroke();
    g.setLineDash([]);
  }

  // A faint reflection on the two sides facing the light.
  const shine=g.createConicGradient(0,cx,cy);
  for (let i=0;i<=160;i++) {
    const a=i*TAU/160;
    const weight=Math.abs(Math.cos(Math.atan2(Math.sin(a)/round,Math.cos(a))+.65));
    shine.addColorStop(i/160,'rgba(163,187,214,'+(.025+intensity*(.083*weight**9+.052*weight**43))+')');
  }
  g.globalAlpha=1;
  path(1.005);
  g.fillStyle=shine;
  g.fill();
  g.lineWidth=.75;
  g.strokeStyle=colours[1];
  for (let band=0;band<bandEdges.length-1;band++) {
    for (let year=0;year<10;year++) groove(yearRadius(band,year),year%3===0 ? .115 : .065);
  }
  for (const r of bandEdges) groove(r,.32);
  groove(.19,.22);
  groove(1.012,.23);
  groove(1.094,.29,[26,20]);

  const tickCount=180;
  g.beginPath();
  for (let i=0;i<tickCount;i++) {
    const a=i*TAU/tickCount;
    g.moveTo(...discPoint(projection,1.028,a));
    g.lineTo(...discPoint(projection,i%15===0?1.059:1.039,a));
  }
  g.globalAlpha=.36;
  g.stroke();

  const rotate=starField(g.canvas.parentElement.querySelector('.stars'),v,projection,dpr);

  // The quiet centre of the record is open except for the spindle.
  g.fillStyle='#07080a';
  path(.18);
  g.globalAlpha=.98;
  g.fill();
  groove(.136,.21,[1,4]);
  groove(.065,.23);
  g.globalAlpha=.78;
  g.lineWidth=1;
  g.beginPath();
  g.moveTo(cx-7,cy); g.lineTo(cx+7,cy);
  g.moveTo(cx,cy-7); g.lineTo(cx,cy+7);
  g.stroke();
  annotations.push({x:cx,y:cy,r:20});

  const dots=[];
  for (const [index,t] of mix.entries()) {
    if (v.genre!==-1 && v.genre!==t.genre) continue;
    dots.push({index,groove:yearRadius(decade(t),t.year%10),phase:songAngle(t)});
  }
  // Keep type upright and out of the rotating texture.
  if (v.labels && w>525) {
    for (const [band,r] of bandEdges.slice(0,-1).entries()) {
      const [x,y]=discPoint(projection,r,Math.PI/2);
      if (y<h-56) annotations.push({x:x-30,y,r:25,year:(1990+band*10)+'s'});
    }
  }
  function turn(angle) {
    rotate(angle);
    for (const dot of dots) {
      [dot.x,dot.y]=discPoint(projection,dot.groove,dot.phase+angle);
    }
  }
  turn(v.rotation);
  return {dots,annotations,turn};
}

function drawMap(canvas,v) {
  const w = canvas.clientWidth, h = canvas.clientHeight;
  if (!w || !h) return {dots:[],annotations:[]};
  const g = canvas.getContext('2d',{alpha:false,willReadFrequently:true});
  const dpr = Math.min(devicePixelRatio || 1,2);
  const width = Math.round(w*dpr), height = Math.round(h*dpr);
  if (canvas.width!==width || canvas.height!==height) {
    canvas.width=width;
    canvas.height=height;
  }
  g.setTransform(dpr,0,0,dpr,0,0);
  g.globalAlpha=1;
  g.fillStyle='#060709';
  g.fillRect(0,0,w,h);
  const random = randomSource(1209);
  const compact = w<710;
  const intensity = v.glow/100;
  const colours = palettes[v.palette];
  const dots = [], annotations = [];

  function halo(x,y,r,tint,opacity) {
    if (!opacity) return;
    const glow = g.createRadialGradient(x,y,0,x,y,r);
    glow.addColorStop(0,tint);
    glow.addColorStop(1,'transparent');
    g.globalAlpha=opacity;
    g.fillStyle=glow;
    g.fillRect(x-r,y-r,r*2,r*2);
  }
  function marker(index,x,y) {
    const song=mix[index];
    const colour=colours[song.genre];
    const usable = x>12 && x<w-12 && y>19 && y<h-58 &&
      !(compact ? y<h*.28 : (x<w*.353 && y>h*.18 && y<h*.70));
    if (!usable) return;
    halo(x,y,index===v.tag?23:14,colour,.1+intensity*.75);
    g.globalAlpha=1;
    g.fillStyle=colour;
    g.beginPath();
    g.arc(x,y,index===v.tag?3.9:2.65,0,TAU);
    g.fill();
    dots.push({x,y,index});
  }

  // A quiet background behind both plots.
  const skyCount = Math.min(w*h/370,4200);
  g.fillStyle=colours[0];
  for (let i=0; i<skyCount; i++) {
    g.globalAlpha=.05 + random()**3*.34;
    const s=.4+random();
    g.fillRect(w*random(),h*random(),s,s);
  }
  if (v.pair==='10') return plotDisc(g,v,{...discPlane(w,h,v),dpr},annotations);

  const cx = w*(compact ? .53 : .628), cy = h*(compact ? .565 : .473);
  const radius = (compact ? Math.min(w*.54,h*.62) : Math.min(w*.436,h*(h<620 ? .79 : .836)))*v.zoom;
  plotGenres(g,v,{cx,cy,radius,dpr},halo,marker,annotations);
  g.globalAlpha=1;
  return {dots,annotations};
}
