'use strict';

// A fixed seed keeps the same sample library in view when comparing settings.
function randomSource(seed) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
}

const palettes = {
  genre: ['#65e6cd', '#6fa8ff', '#bf97ff', '#ff997c', '#ffd17a'],
  ocean: ['#90fbe0', '#79dfff', '#457bef', '#b4e7ff', '#58b3ad'],
  ember: ['#ffd98d', '#ffab5b', '#ff7652', '#de4257', '#f799bc'],
  mono: ['#ffffff', '#cdcdcf', '#dedbd3', '#aaaaaa', '#eeeeee'],
};
const paletteNames = { genre: 'By genre', ocean: 'Ocean', ember: 'Ember', mono: 'Monochrome' };
const genres = ['Alternative', 'Electronic', 'Ambient', 'Pop', 'Jazz'];
const TAU = Math.PI * 2;

function mapColours(view) {
  const colours = palettes[view.palette];
  if (!view.paper) return colours;
  return colours.map(c => {
    const bytes = c.slice(1).match(/../g);
    return 'rgb(' + bytes.map(b => Math.max(0,Math.floor((parseInt(b, 16) - 60) * .69))).join(',') + ')';
  });
}

// Scatter stars along several warped, tilted arms. Distances inside each arm follow
// a bell curve. The coloured filaments, bright song targets and orbit guides share
// one projection so they stay aligned on resize, rotation and zoom.
function drawMap(canvas, view) {
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  if (!w || !h) return [];
  const dpr = Math.min(2, Math.max(1.5, window.devicePixelRatio));
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(h * dpr);
  const ctx = canvas.getContext('2d');
  ctx.scale(dpr, dpr);

  const random = randomSource(71027);
  const bell = () => (random() + random() + random() + random() - 2) * 1.73;
  const colours = mapColours(view);
  const rings = view.id === 'A2';
  const globe = view.pair === '6';
  const terrain = view.pair === '9';
  const tilt = (rings ? -.2 : terrain ? -.12 : -.4) + view.rotation;
  const radius = (globe ? Math.min(.32 * w, .42 * h) : Math.min(.52 * w, 1.14 * h)) * view.zoom;
  const compact = w < 630 && !canvas.closest('.saved-scene');
  const originX = w * (compact ? .53 : (rings || globe ? .645 : .61));
  const originY = h * (compact ? .656 : .515);
  const cos = Math.cos(tilt) * radius;
  const sin = Math.sin(tilt) * radius;
  const project = (x,y) => [originX + x*cos - y*sin, originY + y*cos + x*sin];
  const base = view.paper ? '#22221e' : '#eaf5ff';
  const intensity = view.glow / 100;
  const size = Math.min(1.35, Math.max(.84, w / 1100));
  const fade = (x,y) => Math.max(0, Math.min(1, y / (h*.13), (h-y)/(h*.2),
    Math.max((x/w-.24)*4.7, (y/h-.69)*3.8)));

  function halo(x,y,r,c,alpha) {
    const gradient = ctx.createRadialGradient(x,y,0,x,y,r);
    gradient.addColorStop(0, c);
    gradient.addColorStop(1, 'transparent');
    ctx.globalAlpha = Math.min(1,alpha);
    ctx.fillStyle = gradient;
    ctx.fillRect(x-r,y-r,r*2,r*2);
  }

  // A sparse background and fine, partial trajectories frame the denser cluster.
  ctx.fillStyle = base;
  for (let i=0; i<1450; i++) {
    const x = random()*w, y = random()*h, s = random()*1.2;
    ctx.globalAlpha = (.08 + random()*.45) * fade(x,y);
    ctx.fillRect(x,y,s,s);
  }
  ctx.lineWidth = .65;
  ctx.strokeStyle = base;
  const years = [1990, 2000, 2010, 2020];
  const levels = terrain ? [] : rings ? years.map((_,i) => .245 + i*.225) : [.42,.68,.92,1.14];
  for (const [i,r] of levels.entries()) {
    const round = globe ? 1 : (rings ? .38 : .32);
    ctx.globalAlpha = rings ? .32 : .15;
    ctx.beginPath();
    ctx.ellipse(originX,originY,r*radius,r*radius*round,tilt,0,TAU);
    ctx.stroke();
    if (rings) {
      const [x,y] = project(-.45*r,.893*r*round);
      ctx.font = '11px "IBM Plex Mono", monospace';
      ctx.globalAlpha = .95;
      ctx.fillStyle = base;
      ctx.fillText(years[i]+'s', x, y+14);
    }
  }
  if (globe) {
    ctx.globalAlpha = .18;
    for (let i=-3; i<=3; i++) {
      ctx.beginPath();
      ctx.ellipse(originX,originY,radius * Math.cos(i*.45),radius,tilt,0,TAU);
      ctx.stroke();
      const y = i*.25, [cx,cy] = project(0,y);
      ctx.beginPath();
      ctx.ellipse(cx,cy,Math.sqrt(1-y*y)*radius,radius*.095,tilt,0,TAU);
      ctx.stroke();
    }
  }

  // Staggered contour lines are a second treatment of the same mix.
  function elevation(x,depth) {
    const ridge = x-.14-Math.sin(depth*12)*.1;
    const peak = .4*Math.exp(-4*ridge*ridge);
    return depth*.54-.05-peak*(.56+.15*Math.cos(19*x+depth*5)+.23*Math.cos(6*depth+9*x));
  }
  function scatter(t, branch, spread, grain) {
    let x, y;
    if (terrain) {
      x = t*2.2-1.1;
      y = elevation(x,Math.floor(grain*10)/63) + spread*.002;
    } else if (globe) {
      const phi = rings ? (branch%4-1.5)*.44 + spread*.07 : Math.asin(t*2-1);
      x = Math.cos(phi) * Math.cos(grain);
      y = Math.sin(phi) + .1 * Math.sin(grain) * Math.cos(phi);
    } else if (rings) {
      const r = levels[branch%4] + .024*spread;
      x = Math.cos(grain)*r;
      y = Math.sin(grain)*r*.38 + .014*spread;
    } else {
      const r = .035 + t*1.035;
      const arm = branch * Math.PI*.5;
      const angle = arm + 3.25 * Math.pow(1-t,.9) + .05*Math.sin(t*30+arm);
      x = (r + spread*.032) * Math.cos(angle);
      y = (r + spread*.054) * Math.sin(angle)*.54 + .07*Math.sin(x*7) + .025*spread;
    }
    return [x,y];
  }
  function genreAt(x,y,noise) {
    const n = .8*x + .36*y + noise;
    if (n < -.27) return 0;
    if (n < .06) return 1;
    if (n < .35) return 2;
    if (n < .56) return 3;
    return 4;
  }

  const count = Math.round((globe || rings ? 290 : 540) * view.density * Math.min(1,w/780));
  const buckets = colours.map(() => []);
  for (let i=0; i<count; i++) {
    const arm = i%4;
    const t = Math.pow(random(), .87);
    const loose = random() < .22;
    const grain = random()*TAU;
    const [x,y] = scatter(t,arm,bell()*(loose ? 2.5 : .72),grain);
    const fuzz = terrain ? (loose ? .024 : .002) : loose ? .1 : .019;
    const [px,py] = project(x + bell()*fuzz, y + bell()*fuzz*.62);
    const genre = genreAt(x,y,bell()*.12);
    const s = (.48 + Math.pow(random(),4)*1.24) * size;
    const a = (.28 + random()*.71) * fade(px,py) * (loose ? .66 : 1);
    if (px < 0 || px > w || py < 0 || py > h || a <= .01) continue;
    if (view.genre >= 0 && genre !== view.genre) continue;
    buckets[genre].push([px,py,s,a]);
  }
  if (!view.paper) ctx.globalCompositeOperation = 'lighter';
  buckets.forEach((dots,k) => {
    const c = colours[k];
    if (intensity > 0) {
      // Diffuse light follows the density of the field, never the window edges.
      for (let i=0; i<dots.length; i+=34) {
        const [x,y,,a] = dots[i];
        halo(x,y,38*size,c,intensity*a*.08);
      }
    }
    ctx.fillStyle = c;
    for (const [x,y,s,a] of dots) {
      ctx.globalAlpha = a;
      ctx.fillRect(x,y,s,s);
    }
    for (let i=0; i<dots.length; i+=87) {
      const [x,y,s,a] = dots[i];
      if (intensity) halo(x,y,6*size,c,intensity*a*.60);
      ctx.globalAlpha = Math.min(1,a*1.7);
      ctx.fillStyle = c;
      ctx.beginPath();
      ctx.arc(x,y,s*.9+.4,0,TAU);
      ctx.fill();
    }
  });

  // Brighter stars represent the playable sample. All other dust is decorative.
  const spots = mix.map((track,index) => {
    let [x,y] = anchors[index];
    if (terrain) y = elevation(x,(index*17%23)/22);
    if (rings || globe) {
      const band = Math.max(0, Math.floor((track.year-1990)/10));
      [x,y] = scatter((index+.5)/mix.length, band, 0, index*2.40 + 1.31);
    }
    const [px,py] = project(x,y);
    return {x: px, y: py, index, genre: track.genre};
  }).filter(p => (view.genre < 0 || p.genre === view.genre) &&
    p.x > 10 && p.x < w-10 && p.y > 9 && p.y < h-18);
  ctx.globalCompositeOperation = 'source-over';
  for (const [i,p] of spots.entries()) {
    const neighbour = spots.slice(i+1).find(q => Math.hypot(p.x-q.x,p.y-q.y) < w*.13);
    if (neighbour && !rings && !terrain) {
      ctx.beginPath();
      ctx.moveTo(p.x,p.y);
      ctx.lineTo(neighbour.x,neighbour.y);
      ctx.globalAlpha = .24;
      ctx.stroke();
    }
    halo(p.x,p.y,13,colours[p.genre],.23+intensity*.58);
    ctx.globalAlpha = 1;
    ctx.beginPath();
    ctx.fillStyle = colours[p.genre];
    ctx.arc(p.x,p.y,2.4*size,0,TAU);
    ctx.fill();
  }
  return spots;
}

const anchors = [
  [.027,-.018],[-.12,.12],[.34,.18],[-.35,.1],[.46,-.06],[-.21,-.1],
  [-.52,.045],[.29,-.21],[.53,.19],[-.38,.218],[.15,.157],[-.09,-.24],
  [-.67,.03],[.37,-.14],[.712,.098],[-.23,.24],[.12,-.125],[.256,.306],
  [.47,.344],[-.298,-.2],[-.44,-.062],[.044,.29],[.59,.04],[-.164,.02],
];
