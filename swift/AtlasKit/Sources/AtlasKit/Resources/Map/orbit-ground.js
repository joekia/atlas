'use strict';

/* The ground of the map: the colours of the followed song's cover, flowing over the window as a dark tint.

   It is the colour of the album and artist pages (dressed.js) turned well down: about half as strong, lightest
   round the followed song's dot, which it comes out of, and black far from it. It lies where the songs are and
   hardly anywhere else. With music it flows, slowly. It is worked out on a small grid in OKLab, and the
   graphics chip draws every dot of the screen out of that; with no WebGL2 the same sum is done in JavaScript on
   a coarse grid and made soft by the browser.

   This is one file because it is one sum from the cover's dots to the screen, in two ways of drawing it. The
   cover itself comes later than the song (colours.js asks the Rust side for it): until it is here the ground
   is made from the album's colour alone, and a cover that arrives spreads over that from the song's dot, as
   the colours of a newly followed song do.

   OrbitGround() gives the ground of one map. */
const OrbitGround = (() => {
  const { TAU, clamp, clamp01, smooth, lerp } = OrbitMap.util;
  const { WORD, CV, texture } = OrbitGrain;

  /* ---- The numbers, in one place. ---- */
  const MUTE = .66, PALER = .75;   // how light the ground is, as a share of what flows behind Now playing (in OKLab), and how much of its colour is left
  const FAR_L = .05, WIDE = .84, CORE = .16, FALL = 1.5;   // its light: far from the followed song, round it, right at it; how fast it falls off
  const KNEE = 0.31;                // above this the ground's light is held down
  const LOUD = 1.5;                 // how much more light the ground's strongest channel may have than a grey of its lightness (see `glare`)
  const FRONT = 1.4;                // a new cover's colours take this long to spread
  const FOG_GAP = 0.09;             // while the map moves, where the songs are is told to the ground this often
  const WASH = .13;                 // the cover's colours on the ground itself, under the grain, while they pass in the opening

  /* ---- The cover, made fit to lie behind dots and words (dressed.js, `wearable`): dark, and stronger in colour
     than it was printed, measured against the cover itself so that a pale one has as much life as a loud one.
     What is white, grey or black on it takes on some of the album's main colour (`main`: red, green, blue).
     `dots`: the cover as colours.js gives it, a square of red, green, blue and how solid, or null while it has
     not come: then it is the album's colour all over. Gives it as COVER by COVER dots in OKLab, one after another. */
  const COVER = 24;
  function wearable(dots, main) {
    const all = COVER * COVER, made = new Float32Array(all * 3);
    const [, warm, gold] = oklab(...main);
    const side = dots ? Math.round(Math.sqrt(dots.length / 4)) : 0, by = Math.max(1, Math.floor(side / COVER)), flat = oklab(...main);
    for (let at = 0; at < all; at++) {
      const sum = [0, 0, 0];
      if (dots) for (let y = 0; y < by; y++) for (let x = 0; x < by; x++) {
        const dot = 4 * ((Math.floor(at / COVER) * by + y) * side + (at % COVER) * by + x);
        for (let n = 0; n < 3; n++) sum[n] += dots[dot + n] / (by * by);
      }
      made.set(dots ? oklab(...sum) : flat, at * 3);
    }
    const each = what => Float32Array.from({ length: all }, (unused, at) => what(at * 3)).sort();
    const lights = each(at => made[at]), strengths = each(at => Math.hypot(made[at + 1], made[at + 2]));
    const darkest = lights[Math.floor(all * 0.08)], range = Math.max(0.25, lights[Math.floor(all * 0.94)] - darkest), mood = 0.05 * lights[all >> 1];
    const gain = Math.min(2.6, Math.max(1.35, 0.15 / (strengths[Math.floor(all * 0.9)] || 1)));
    const own = strengths.reduce((sum, strength) => sum + strength, 0) / all;   // how much colour the cover has of its own
    for (let at = 0; at < all * 3; at += 3) {
      const light = made[at], a = made[at + 1], b = made[at + 2], strength = Math.hypot(a, b), hue = (Math.atan2(b, a) / TAU + 1) % 1;
      const much = smooth(0, 0.07, strength), more = strength ? Math.min(0.19, strength * gain) / strength : 0;
      // Yellow made dark is brown, so it stays lighter.
      const yellow = 0.06 * much * Math.max(0, 1 - Math.abs(hue - 0.28) / 0.08);
      made[at] = 0.17 + mood + clamp01((light - darkest) / range) * (0.21 + 0.1 * much) + yellow;
      made[at + 1] = a * more * much + warm * 0.6 * (1 - much);
      made[at + 2] = b * more * much + gold * 0.6 * (1 - much);
    }
    return showable(lift(made, main, own));
  }
  /* A black or grey cover would leave the ground with nothing in it. So a cover that comes out too dark is made
     lighter as a whole, and one with too little colour is given more: its own where it has some, the album's
     main colour where it has none. A cover that has light and colour of its own is left as it is.
     LIGHT and COLOUR: how light and how strong in colour a cover is to be at least, taken all in all. A cover
     with no colour of its own at all (black and white) is given less, PLAIN: its ground is a quiet one.
     `own`: how strong the cover's colours were as it was printed. */
  const LIGHT = 0.36, COLOUR = 0.13, PLAIN = 0.07;
  function lift(made, main, own) {
    const all = COVER * COVER, [, warm, gold] = oklab(...main), tint = Math.hypot(warm, gold);
    let light = 0, strong = 0;
    for (let at = 0; at < all * 3; at += 3) { light += made[at] / all; strong += Math.hypot(made[at + 1], made[at + 2]) / all; }
    const aim = lerp(PLAIN, COLOUR, smooth(0.015, 0.04, own));
    const lighter = Math.min(2, Math.max(1, LIGHT / light)), more = Math.min(3, Math.max(1, aim / (strong || 1)));
    if (lighter === 1 && more === 1) return made;
    for (let at = 0; at < all * 3; at += 3) {
      made[at] *= lighter;
      let a = made[at + 1] * more, b = made[at + 2] * more;
      // what is still without colour takes the album's
      const short = aim * 0.8 - Math.hypot(a, b);
      if (more > 1 && short > 0 && tint > 0.012) { a += warm / tint * short; b += gold / tint * short; }
      const most = Math.min(1, 0.2 / (Math.hypot(a, b) || 1));
      made[at + 1] = a * most; made[at + 2] = b * most;
    }
    return made;
  }
  /* A dark colour cannot be as strong as a light one: a screen has no dark orange as strong as its bright orange.
     Asked for one all the same, it cuts off what it cannot show, and every orange, tan and pink comes out as the
     same plain red. So each dot of the cover is made weaker until the screen can show it, and keeps its hue.
     (STRONG: made dark, a colour looks weaker too; the ground gives this much of that back. Light, a and b are
     all darkened alike on the ground, so a colour that can be shown here can be shown at every darkness.) */
  const STRONG = 1.45;
  function showable(made) {
    for (let at = 0; at < made.length; at += 3) {
      let a = made[at + 1] * STRONG, b = made[at + 2] * STRONG;
      for (let tries = 0; tries < 40; tries++) {
        const [l, m, s] = [made[at] + 0.3963377774 * a + 0.2158037573 * b, made[at] - 0.1055613458 * a - 0.0638541728 * b, made[at] - 0.0894841775 * a - 1.291485548 * b].map(part => part ** 3);
        if (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s >= 0 && -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s >= 0 && -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s >= 0) break;
        a *= 0.93; b *= 0.93;
      }
      made[at + 1] = a / STRONG; made[at + 2] = b / STRONG;
    }
    return made;
  }
  /* Warm colours deepen as they darken, as embers do: far from the followed song a yellow leans to orange and an
     orange to red, by EMBER at most (a part of a turn of the colour wheel, in radians), and never as far as RED.
     Greens and all the cool colours are left as they are. Nearer to red the screen has more dark colour to give,
     and a little of that is taken. `far`: 0 at the followed song, where a colour is the cover's own, to 1.
     Gives the colour's a and b in `leant`. */
  const EMBER = 0.65, RED = 0.51, leant = [0, 0];
  function lean(a, b, far) {
    const hue = Math.atan2(b, a), turn = Math.min(0.7 * Math.max(0, hue - RED), EMBER * far) * (1 - smooth(1.75, 2.2, hue));
    const cos = Math.cos(turn) * (1 + 0.6 * turn), sin = Math.sin(turn) * (1 + 0.6 * turn);
    leant[0] = a * cos + b * sin; leant[1] = b * cos - a * sin;
    return leant;
  }
  /* A red, a blue or a magenta has far more light in its one strong channel than an olive or a grey of the same
     lightness: on the screen a ground of such a cover came out three times as bright as the default one, and
     the grey grain on it took its colour. So the ground is measured by its strongest channel too. Gives how
     many times stronger that channel is than a grey's of the same lightness (1: a grey; an olive about 1.5; a
     full red about 3). Above LOUD the colour is darkened as a whole, light, a and b alike, which keeps its hue. */
  function glare(L, a, b) {
    if (!(L > 1e-4)) return 1;
    const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3, m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3, s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
    return Math.max(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s) / (L * L * L);
  }

  /* ---- The colours that flow (dressed.js, `drawFlow`). The cover lies over itself four times, each layer turning
     at its own pace, three of them on rounds; then all of it is wound up like a whirl and made soft. Here the
     whirl's middle is the followed song. It is worked out on a grid of GW by GH dots and the graphics chip draws
     every dot of the screen out of those, so nothing of the cover's own dots is ever seen.
     Each layer: half its width (the window is 1 wide), how fast it turns, how wide its round is and how fast it
     goes round (turns of a circle in a second), and where it starts. The first lies under all of it. */
  const GW = 72, GH = 45, FLOW_SOFT = 3, FLOW_PACE = 0.8;
  const LAYERS = [[0.9, 0.013, 0, 0, 0.05], [0.44, -0.027, 0.13, 0.017, 0.3], [0.32, -0.021, 0.29, -0.026, 0.62], [0.22, 0.031, 0.34, 0.033, 0.1]];
  const WHIRL = 0.46, WHIRL_REACH = 0.72;
  // Past the cover's edge it goes on as in a mirror, so that no edge is ever smeared out.
  const fold = x => { const m = x - 2 * Math.floor(x / 2); return m > 1 ? 2 - m : m; };
  function soften(from, to, count, length, step, next) {
    const wide = 2 * FLOW_SOFT + 1;
    for (let row = 0; row < count; row++) {
      const first = row * next, last = first + (length - 1) * step;
      let sum = 0;
      for (let at = -FLOW_SOFT; at <= FLOW_SOFT; at++) sum += from[first + Math.max(0, at) * step];
      for (let at = 0; at < length; at++) {
        to[first + at * step] = sum / wide;
        sum += from[Math.min(last, first + (at + FLOW_SOFT + 1) * step)] - from[Math.max(first, first + (at - FLOW_SOFT) * step)];
      }
    }
  }
  // `parts`: three grids, light, a and b. `t`: how far it has flowed, in seconds. (mx, my): the whirl's middle,
  // from the window's middle, in widths of the window. `high`: the window's height in widths.
  function flowInto(parts, spare, cover, t, mx, my, high) {
    const layers = LAYERS.map(([half, spin, away, round, start]) => {
      const angle = TAU * (spin * t + start), path = TAU * (round * t + start);
      return [away * Math.cos(path), away * high * 1.3 * Math.sin(path), Math.cos(angle) / half, Math.sin(angle) / half, away ? 0 : 1];
    });
    // It is wound up and let go again, slowly, so that it never comes round to the same picture.
    const wound = TAU * WHIRL * (1 + 0.3 * Math.sin(0.11 * t)), [L, A, B] = parts;
    for (let row = 0, dot = 0; row < GH; row++) {
      const down = ((row + 0.5) / GH - 0.5) * high - my;
      for (let col = 0; col < GW; col++, dot++) {
        const across = (col + 0.5) / GW - 0.5 - mx;
        const near = Math.max(0, 1 - Math.hypot(across, down) / WHIRL_REACH), angle = wound * near * near, cos = Math.cos(angle), sin = Math.sin(angle);
        const x = across * cos - down * sin, y = across * sin + down * cos;
        let light = 0, a = 0, b = 0;
        for (let n = 0; n < 4; n++) {
          const one = layers[n], left = x - one[0], top = y - one[1], u = left * one[2] + top * one[3], v = top * one[2] - left * one[3];
          const much = one[4] ? 1 : 1 - smooth(0.5, 1.1, Math.hypot(u, v));
          if (much <= 0) continue;
          // The dot of the cover that lies here, between the four around it.
          const h = Math.min(COVER - 1.001, Math.max(0, fold(u * 0.5 + 0.5) * COVER - 0.5)), k = Math.min(COVER - 1.001, Math.max(0, fold(v * 0.5 + 0.5) * COVER - 0.5));
          const at = 3 * ((k | 0) * COVER + (h | 0)), right = h % 1, low = k % 1, below = at + 3 * COVER;
          const p = (1 - right) * (1 - low), q = right * (1 - low), r = (1 - right) * low, s = right * low;
          light += (cover[at] * p + cover[at + 3] * q + cover[below] * r + cover[below + 3] * s - light) * much;
          a += (cover[at + 1] * p + cover[at + 4] * q + cover[below + 1] * r + cover[below + 4] * s - a) * much;
          b += (cover[at + 2] * p + cover[at + 5] * q + cover[below + 2] * r + cover[below + 5] * s - b) * much;
        }
        L[dot] = light; A[dot] = a; B[dot] = b;
      }
    }
    for (const part of parts) for (let again = 0; again < 2; again++) {
      soften(part, spare, GH, GW, 1, GW);
      soften(spare, part, GW, GH, GW, 1);
    }
  }

  /* What draws the ground, at every dot of the screen (dressed.js, `GLASS`). `grid` is the flow, already as dark
     as it is to be at each place, in OKLab; its fourth number says how much of it shows whether songs are there or
     not. `fog` is how much of the library is at each place. Between the dots of a grid it goes by the sixteen
     around, so there is no corner in it anywhere; and each dot of the screen is lighter or darker by less than
     one step, by chance, so that the dark shows no rings.
     `frame` is the map's frame and `clip` how far the ground is cut to it; `word` is the opening's word, which
     stays dark while its letters hold (wordAt: its middle, its strip's width, how much they hold). */
  const BOXED = WORD.box.map(v => v.toFixed(3));
  const GLASS = `#version 300 es
precision highp float;
uniform sampler2D grid, fog, word;
uniform vec2 size, page;
uniform vec3 fogAt;
uniform vec4 frame, wordAt;
uniform float dimmer, least, shade, clip;
out vec4 dot_;
float chance(vec2 at) {
  vec3 p = fract(at.xyx * vec3(.1031, .1030, .0973));
  p += dot(p, p.yzx + 33.33);
  return fract((p.x + p.y) * p.z);
}
vec4 between(sampler2D from, vec2 at) {
  vec2 many = vec2(textureSize(from, 0)), place = at * many - .5, whole = floor(place), f = place - whole, g = 1. - f;
  vec2 w0 = g * g * g / 6., w1 = (4. + f * f * (3. * f - 6.)) / 6., w3 = f * f * f / 6., w2 = 1. - w0 - w1 - w3;
  vec2 near = w0 + w1, far = w2 + w3;
  vec2 a = (whole - .5 + w1 / near) / many, b = (whole + 1.5 + w3 / far) / many;
  return near.y * (near.x * texture(from, a) + far.x * texture(from, vec2(b.x, a.y)))
    + far.y * (near.x * texture(from, vec2(a.x, b.y)) + far.x * texture(from, b));
}
void main() {
  vec2 at = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / size;
  vec4 flow = between(grid, at);
  // where the songs are: the fog's grid has cells of fogAt.x page dots and a margin of fogAt.y cells
  float songs = clamp(between(fog, (at * page / fogAt.x + fogAt.y + .5) / vec2(textureSize(fog, 0))).r, 0., 1.);
  // (least: how much of the ground is there where no songs are. Up close the songs lie far apart: more.)
  float pool = mix(least + (1. - least) * pow(min(1., 1.7 * songs), .7), 1., clamp(flow.a, 0., 1.));
  // darker at the top and at the foot, where small words are (shade: 0 when the map is alone)
  float words = 1. - shade * (.3 * smoothstep(0., 1., 1. - at.y / .2) + .34 * smoothstep(0., 1., (at.y - .7) / .3));
  // the map is inside the frame only, and in the opening the letters stay dark
  vec2 pg = at * page;
  float inside = step(frame.x, pg.x) * step(pg.x, frame.z) * step(frame.y, pg.y) * step(pg.y, frame.w);
  float letters = 1. - texture(word, ((pg - wordAt.xy) / wordAt.z - vec2(${BOXED[0]}, ${BOXED[1]})) / vec2(${BOXED[2]}, ${BOXED[3]})).r * wordAt.w;
  vec3 lab = flow.rgb * pool * words * dimmer * mix(1., inside, clip) * letters;
  vec3 lms = vec3(lab.x + .3963377774 * lab.y + .2158037573 * lab.z, lab.x - .1055613458 * lab.y - .0638541728 * lab.z, lab.x - .0894841775 * lab.y - 1.291485548 * lab.z);
  lms *= lms * lms;
  vec3 lit = max(vec3(0.), vec3(dot(lms, vec3(4.0767416621, -3.3077115913, .2309699292)), dot(lms, vec3(-1.2684380046, 2.6097574011, -.3413193965)), dot(lms, vec3(-.0041960863, -.7034186147, 1.707614701))));
  // on the page's own black (#0a0a0a)
  lit = min(lit + .003035, 1.);
  lit = mix(1.055 * pow(lit, vec3(1. / 2.4)) - .055, lit * 12.92, lessThanEqual(lit, vec3(.0031308)));
  vec2 px = gl_FragCoord.xy;
  dot_ = vec4(lit + (vec3(chance(px), chance(px + 61.7), chance(px + 113.1)) + vec3(chance(px + 171.3), chance(px + 229.9), chance(px + 283.3)) - 1.) / 255., 1.);
}`;
  // The cover's colours on the ground itself while they pass in the opening: light added to the
  // ground, in the river only, and not on the letters. It is stirred so that no steps show.
  const WASHED = `#version 300 es
precision highp float;
uniform vec4 uWin, uLight, uWord;       // uWord: the word's middle x, y, the width of its strip, how much the letters hold
uniform sampler2D uCoverTex, uWordTex;
out vec4 o;
float chance(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
void main() {
  vec2 at = vec2(gl_FragCoord.x, uWin.y * uWin.z - gl_FragCoord.y) / uWin.z;      // in page dots, from the top left
  float b = (at.x - uLight.x) / uLight.y + .5, v = at.y / uWin.y;
  float much = smoothstep(0., .45, b) * (1. - smoothstep(.55, 1., b)) * (1. - smoothstep(.1, .36, abs(v - .47))) * uLight.z;
  much *= 1. - texture(uWordTex, ((at - uWord.xy) / uWord.z - vec2(${BOXED[0]}, ${BOXED[1]})) / vec2(${BOXED[2]}, ${BOXED[3]})).r * uWord.w;   // the letters stay dark
  vec3 c = texture(uCoverTex, vec2(b, v)).rgb * much * ${WASH.toFixed(3)};
  o = vec4(max(vec3(0.), c + step(.0001, much) * (chance(gl_FragCoord.xy) - .5) / 255.), 1.);
}`;
  // A program that fills the map with one shader. Gives a function draw(wide, high, uniforms): the map's size
  // in dots of the screen, then numbers, lists of 2 to 4 numbers, or {int: n}. null if the chip will not have it.
  function program(gl, frag) {
    const prog = gl.createProgram(), parts = [];
    for (const [kind, words] of [[gl.VERTEX_SHADER, "#version 300 es\nvoid main(){gl_Position=vec4(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.,0.,1.);}"], [gl.FRAGMENT_SHADER, frag]]) {
      const part = gl.createShader(kind); gl.shaderSource(part, words); gl.compileShader(part);
      if (!gl.getShaderParameter(part, gl.COMPILE_STATUS)) { note(`map: a part of the ground's shader was refused. ${gl.getShaderInfoLog(part)}`); return null; }
      gl.attachShader(prog, part);
      parts.push(part);
    }
    gl.linkProgram(prog);
    // (linked, the program needs its parts no more: the context is kept for the next visit, and they would pile up)
    for (const part of parts) gl.deleteShader(part);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) { note(`map: the ground's shader was refused. ${gl.getProgramInfoLog(prog)}`); return null; }
    const at = new Map(), where = n => { if (!at.has(n)) at.set(n, gl.getUniformLocation(prog, n)); return at.get(n); };
    const draw = (wide, high, u) => {
      gl.useProgram(prog);
      gl.viewport(0, 0, wide, high);
      for (const [k, val] of Object.entries(u)) {
        const l = where(k);
        if (l == null) continue;
        if (Array.isArray(val)) gl["uniform" + val.length + "f"](l, ...val);
        else if (typeof val === "object") gl.uniform1i(l, val.int);
        else gl.uniform1f(l, val);
      }
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
    draw.program = prog;
    return draw;
  }
  // The ground on the graphics chip: its grids, the word and the cover for the opening, and the drawing. null if
  // the chip will not have the program.
  function makeTint(g) {
    const draw = program(g, GLASS);
    if (!draw) return null;
    const wash = program(g, WASHED);
    const soft = unit => {
      const t = g.createTexture();
      g.activeTexture(g.TEXTURE0 + unit);
      g.bindTexture(g.TEXTURE_2D, t);
      for (const [what, how] of [[g.TEXTURE_MIN_FILTER, g.LINEAR], [g.TEXTURE_MAG_FILTER, g.LINEAR], [g.TEXTURE_WRAP_S, g.CLAMP_TO_EDGE], [g.TEXTURE_WRAP_T, g.CLAMP_TO_EDGE]]) g.texParameteri(g.TEXTURE_2D, what, how);
      return t;
    };
    const grid = soft(0), fog = soft(1);
    // The flow's grid never changes its size: it is made once, and only filled anew after that.
    g.activeTexture(g.TEXTURE0); g.bindTexture(g.TEXTURE_2D, grid); g.texStorage2D(g.TEXTURE_2D, 1, g.RGBA16F, GW, GH);
    // until an opening is seen: a word with no letters, a cover with no colour
    let wordT = texture(g, 2, 1, 1, new Uint8Array([0, 0, 255, 128])), coverT = texture(g, 3, 1, 1, new Uint8Array([0, 0, 0, 255]));
    return {
      grid(data) { g.activeTexture(g.TEXTURE0); g.bindTexture(g.TEXTURE_2D, grid); g.texSubImage2D(g.TEXTURE_2D, 0, 0, 0, GW, GH, g.RGBA, g.FLOAT, data); },
      fog(data, w, h) { g.activeTexture(g.TEXTURE1); g.bindTexture(g.TEXTURE_2D, fog); g.texImage2D(g.TEXTURE_2D, 0, g.R16F, w, h, 0, g.RED, g.FLOAT, data); },
      word(bytes) { g.deleteTexture(wordT); wordT = texture(g, 2, WORD.tw, WORD.th, bytes); },
      cover(dots) { g.deleteTexture(coverT); coverT = texture(g, 3, CV, CV, dots); },
      draw(wide, high, u) { g.disable(g.BLEND); draw(wide, high, { grid: { int: 0 }, fog: { int: 1 }, word: { int: 2 }, ...u }); },
      wash(wide, high, u) {
        if (!wash) return;
        g.enable(g.BLEND); g.blendFunc(g.ONE, g.ONE);
        wash(wide, high, { uCoverTex: { int: 3 }, uWordTex: { int: 2 }, ...u });
        g.disable(g.BLEND);
      },
      // The chip is told to begin at once. Left to itself it may put the drawing off until the next grid comes.
      done() { g.flush(); },
      free() { for (const t of [grid, fog, wordT, coverT]) g.deleteTexture(t); g.deleteProgram(draw.program); if (wash) g.deleteProgram(wash.program); },
    };
  }
  // A small tile of grain: each dot black or white, and nearly clear, by a chance that is the same every time.
  function grainTile() {
    const tile = document.createElement("canvas"), side = tile.width = tile.height = 128, pen = tile.getContext("2d"), data = pen.createImageData(side, side);
    for (let at = 0, seed = 7; at < side * side; at++) {
      seed = Math.imul(seed ^ (seed >>> 15), 2246822507) + 0x9e3779b9 | 0;
      const chance = ((seed ^ (seed >>> 13)) >>> 0) / 4294967296, white = chance < 0.5;
      data.data.set([white ? 255 : 0, white ? 255 : 0, white ? 255 : 0, Math.round(Math.abs(chance - 0.5) * 2 * (white ? 3 : 20))], at * 4);
    }
    pen.putImageData(data, 0, 0);
    return tile;
  }

  return () => {
    /* What the ground keeps between pictures. Its layer and what draws on it: `tint` with WebGL2, `flat` the
       2D layer where there is none. `kept`: the followed song and its cover (`dots` as they came, `cover` made
       fit to wear, `turn` counts the covers), how far the colours have flowed (`at`, at the pace `pace`) and
       how far a new cover's have spread (`front`); the flow as it was worked out last (`parts`), as it is on
       show (`shown`: light, a and b in OKLab, already as dark as it is to be at each place, and how much of
       it shows whether songs are there or not) and as it was when the cover changed (`was`); where the songs
       are (`fogBuf`); and the words by which each of these knows that it need not be made again. */
    let env = null, layer = null, tint = null, flat = null, wordOn = null, washOn = -1;
    const blank = () => ({ star: -1, dots: undefined, cover: null, turn: 0, at: 40, pace: 0, front: 1, flowKey: "", gridKey: "", fogKey: "",
      fogBuf: new Float32Array(0), fogAt: [14, 0, 0], fogSize: null, groundKey: "", groundAt: -9, fogWhen: -9, speck: null,
      parts: [0, 1, 2].map(() => new Float32Array(GW * GH)), spare: new Float32Array(GW * GH), shown: new Float32Array(GW * GH * 4), was: new Float32Array(GW * GH * 4),
      passed: null, sheet: null, sheetPen: null, sheetData: null });
    let kept = blank();

    // Where the colours come out of: the followed song's dot (the window's middle if it is not on the map at all).
    function source(f) {
      const s = f.star, x = f.hx[s], y = f.hy[s];
      return x > -90 ? [x, y] : [f.W / 2, f.H / 2];
    }
    /* Another song is followed, or the followed song's cover has come (`dots`: see `wearable`): what is on show
       now is kept as it is, and the new colours spread over it from the song's dot. */
    function follow(f, dots, atOnce) {
      const s = kept.star = f.star;
      kept.dots = dots;
      kept.was.set(kept.shown);
      kept.cover = wearable(dots, [f.acc[s * 3], f.acc[s * 3 + 1], f.acc[s * 3 + 2]]);
      kept.turn++;
      kept.front = atOnce ? 1 : 0;
    }
    /* The ground's own clocks: how fast the colours flow (with music: slowly; with none: not at all), and how
       far a new cover's colours have spread. */
    function clocks(f, dt, dots) {
      if (f.star !== kept.star || dots !== kept.dots) follow(f, dots, kept.star < 0);
      kept.pace += clamp((env.playing ? 1 : 0) - kept.pace, -dt / 1.6, dt / 1.6);
      kept.at += dt * FLOW_PACE * kept.pace;
      if (kept.front < 1) kept.front = Math.min(1, kept.front + dt / FRONT);
      // (a fog that was made a moment ago may not be the last word: see `fog`. One more picture will tell.)
      const late = env.now - kept.fogWhen;
      return kept.front < 1 || (kept.pace > 0 && !env.playing) || (late >= 0 && late < FOG_GAP + 0.02);
    }
    // Nothing was moved for this picture (less motion is asked for): everything of the ground's is where it ends.
    function settle(f, dots) {
      if (f.star !== kept.star || dots !== kept.dots) follow(f, dots, true);
      kept.front = 1; kept.pace = 0;
    }
    // Words that are the same as long as the songs' homes are where they were: the window, the camera, the songs, the frame.
    function homes(f, box) {
      let sum = 0;
      for (let i = 0; i < f.N; i += 61) sum += f.hx[i] + 1.7 * f.hy[i];
      return [f.W, f.H, f.v.genre, f.zoom.toFixed(4), sum.toFixed(1), box.join(",")].join("|");
    }
    /* The ground is drawn anew only when something in it has changed: not while the hand moves, for one. (`fresh`:
       the last picture was less than a quarter of a second ago. After a longer rest it is drawn in any case: a
       layer that has been out of sight may have lost what was on it.) And while music plays and nothing else
       happens it changes so slowly that twenty times a second is enough, as on Now playing. */
    /* `U`: the numbers of this picture (see `numbers` in orbit-grain.js). `opens`: in the opening, the grain,
       which has the word and the cover's light. */
    function draw(f, box, clip, U, fresh, opens) {
      const now = env.now, since = now - kept.groundAt, here = homes(f, box), [sx, sy] = source(f), live = f.intro >= 1;
      const key = [here, f.dpr, f.intro, !!f.room?.bare, kept.at, kept.star, kept.turn, kept.front, sx.toFixed(1), sy.toFixed(1), live ? 0 : opens.washTurn].join("|");
      const steady = env.playing && live && kept.front >= 1 && !f.gliding && !f.dragging;
      // (`owed`: the fog on show is not of this picture's homes yet)
      const owed = live && kept.fogKey !== here;
      if (fresh && ((key === kept.groundKey && !owed) || (steady && since >= 0 && since < 0.045))) return;
      kept.groundKey = key; kept.groundAt = now;
      // While the map changes shape the songs move far in every picture, and the ground goes with them in every one.
      // (In the opening the fog is made in `field`, before the songs are moved.)
      const shaping = (f.morph > 0 && f.morph < 1) || (f.order > 0 && f.order < 1);
      if (live) fog(f, here, f.still || shaping ? 0 : steady ? 0.25 : FOG_GAP);
      const changed = flowNow(f, U.rise);
      if (!tint) { ground2d(f, box, clip, U, live ? null : opens); return; }
      if (!live && opens.word !== wordOn) { tint.word(opens.word.bytes); wordOn = opens.word; }
      if (!live && opens.washTurn !== washOn) { tint.cover(Uint8Array.from(opens.wash)); washOn = opens.washTurn; }
      tintGl(f, box, clip, U, changed);
      tint.done();
    }
    /* The flow as it is on show (`kept.shown`: light, a, b in OKLab, already as dark as it is to be at each place,
       and how much of it shows whether songs are there or not), on its grid of GW by GH. Worked out anew only
       when something in it has changed; gives true if it was. The graphics chip draws the ground out of this,
       and so does the 2D ground where there is no WebGL2: both are the same sum. `rise`: how far the ground
       has risen out of the followed song's dot (1 but in the opening). */
    function flowNow(f, rise) {
      const { W, H } = f, [sx, sy] = source(f), high = H / W;
      // (the flow is slow: it is worked out anew for every twenty-fifth of a second of its own time, no oftener)
      // (closest of all there is a little light everywhere, far from the followed song too)
      const at = Math.round(kept.at * 25) / 25, everywhere = 0.12 * smooth(5, 9, f.zoom);
      const flowKey = [at, sx.toFixed(1), sy.toFixed(1), W, H, kept.star, kept.turn].join("|"), gridKey = [flowKey, sx, sy, kept.front, rise, everywhere.toFixed(3)].join("|");
      if (gridKey === kept.gridKey) return false;
      if (flowKey !== kept.flowKey) flowInto(kept.parts, kept.spare, kept.cover, at, sx / W - 0.5, (sy / H - 0.5) * high, high);
      kept.flowKey = flowKey; kept.gridKey = gridKey;
      // How dark it is at each place: lightest round the followed song, black far from it, and right at the
      // song some of it shows whether songs are there or not, so that the colour is seen to come out of that
      // dot. A new cover's colours come over the old as a soft front that spreads from the dot; in the opening
      // the ground itself rises out of the dot in the same way.
      const [L, A, Bb] = kept.parts, { shown, was } = kept, front = kept.front;
      const wide = 0.36 * W, reach = Math.hypot(Math.max(sx, W - sx), Math.max(sy, H - sy)), soft = 0.26 * W;
      const edge = (reach + soft) * (1 - (1 - front) ** 2), come = (reach + soft) * (1 - (1 - rise) ** 2);
      for (let row = 0, dot = 0; row < GH; row++) {
        const dy = (row + 0.5) / GH * H - sy;
        for (let col = 0; col < GW; col++, dot++) {
          const dx = (col + 0.5) / GW * W - sx, d = Math.hypot(dx, dy);
          const round = 1 / (1 + (d / wide) ** 2), core = Math.exp(-((d / 80) ** 2));
          const up = rise >= 1 ? 1 : 1 - smooth(come - soft, come, d);
          const light = up * (FAR_L + everywhere + WIDE * Math.pow(round, FALL) + CORE * core), free = up * 0.55 * core;
          const new_ = front >= 1 ? 1 : 1 - smooth(edge - soft, edge, d), at = dot * 4;
          // (never lighter than about 0.4 before it is turned down: a loud cover is held down softly)
          const lit = L[dot] * light, held = lit > KNEE ? (KNEE + 0.09 * (1 - Math.exp((KNEE - lit) / 0.09))) / lit : 1, strong = light * held * STRONG * PALER;
          // (the embers: at the followed song a colour is the cover's own; further out a warm one leans to red)
          const [a, b] = lean(A[dot], Bb[dot], smooth(0.02, 0.5, 1 - round));
          // (and none with a channel much stronger than a grey of its lightness has: see `glare`)
          const by = glare(lit * held, a * strong, b * strong), calm = by > LOUD ? Math.cbrt(LOUD / by) : 1;
          shown[at] = was[at] + (lit * held * calm - was[at]) * new_;
          shown[at + 1] = was[at + 1] + (a * strong * calm - was[at + 1]) * new_;
          shown[at + 2] = was[at + 2] + (b * strong * calm - was[at + 2]) * new_;
          shown[at + 3] = was[at + 3] + (free - was[at + 3]) * new_;
        }
      }
      return true;
    }
    // How much of the ground there is at this zoom. Closer up there is less of it, so that the songs stand clear.
    // Closest of all the songs lie far apart and there is little else in the window: there it comes back a
    // little, and shows between the songs too (`least`: how much of it is there where no songs are).
    function depth(f) {
      const deep = smooth(5, 8, f.zoom);
      return { dimmer: MUTE * (1 - 0.4 * smooth(1.6, 4.5, f.zoom) + 0.15 * deep), least: lerp(0.08, 0.5, smooth(1.6, 4, f.zoom)) + 0.2 * deep };
    }
    function tintGl(f, box, clip, U, changed) {
      // (the canvas can be wider than the map, which is drawn at its left: see `measure` in orbits.js)
      const { W, H } = f, live = f.intro >= 1, wide = Math.round(W * f.dpr), high = layer.canvas.height;
      if (changed) tint.grid(kept.shown);
      tint.draw(wide, high, { size: [W * f.dpr, H * f.dpr], page: [W, H], fogAt: kept.fogAt, ...depth(f), shade: f.room?.bare ? 0 : 1, frame: box, clip,
        wordAt: live ? [0, 0, 1, 0] : [U.wordX, U.wordY, U.wordW, U.hold] });
      // in the opening the cover's colours pass over it as light
      if (!live && U.lightK > .004) tint.wash(wide, high, { uWin: [W, H, f.dpr, 0], uLight: [U.lightX, U.lightW, U.lightK, 0], uWord: [U.wordX, U.wordY, U.wordW, U.hold] });
    }
    /* Where the songs are (0 to 1 on the map's coarse grid: `crowd` in orbit-map.js), for the ground: worked out
       anew only when their homes have moved, and then no sooner than `gap` seconds after the last time (while
       the map swings or the camera moves it need not be exact in every picture; `draw` and `clocks` see to it
       that the last one is). Each song counts by how bright it is in this picture: so in the opening it is made
       once, before the songs are moved. */
    function fog(f, here, gap) {
      const since = env.now - kept.fogWhen;
      if (here === kept.fogKey || (since >= 0 && since < gap)) return;
      kept.fogKey = here; kept.fogWhen = env.now;
      const { sums, w, h, pad, cell, thick } = f.crowd(0.045);
      if (kept.fogBuf.length !== w * h) kept.fogBuf = new Float32Array(w * h);
      const buf = kept.fogBuf;
      for (let at = 0; at < buf.length; at++) buf[at] = 1 - Math.exp(-sums[at] * thick);
      kept.fogAt = [cell, pad, 0]; kept.fogSize = [w, h];
      if (tint) tint.fog(buf, w, h);
    }
    /* Where there is no WebGL2: the same ground, by the same sum as the shader's (GLASS), worked out in
       JavaScript for each cell of the map's coarse grid (the one that says where the songs are, 14 page dots)
       and drawn from there, made soft by the browser. So it is as dark as the shader's, it lies where the songs
       are and nowhere else, and in the opening it rises out of the followed song's dot. Over it: the opening's
       light and letters (`opens`: see `draw`), the frame's cut, and a fine grain so that the dark shows no rings. */
    function ground2d(f, box, clip, U, opens) {
      const c = flat.ctx, { W, H } = f;
      c.globalCompositeOperation = "source-over";
      c.fillStyle = "rgb(10,10,10)"; c.fillRect(0, 0, W, H);
      /* The first time a browser draws in a new way costs it far more than any time after, and in the opening
         that fell where the cover's light comes and where the letters let go: it stood still for a moment
         there. So before the opening's clock starts (f.intro is 0 until then: see `open` in orbits.js) both
         are drawn once as they will be later, and nothing of it is seen: the letters at half strength here,
         under the rest of the ground, which covers them; the light in its place below, with nothing in it. */
      const tried = Boolean(opens) && f.intro === 0;
      const letters = strength => {
        const wb = WORD.box, ww = U.wordW;
        c.globalAlpha = strength;
        c.drawImage(opens.word.dark, U.wordX + wb[0] * ww, U.wordY + wb[1] * ww, wb[2] * ww, wb[3] * ww);
        c.globalAlpha = 1;
      };
      if (tried) letters(.5);
      if (kept.fogSize) {
        const [w, h] = kept.fogSize, [cell, pad] = kept.fogAt, { dimmer, least } = depth(f), shade = f.room?.bare ? 0 : 1, { shown, fogBuf } = kept;
        const sheet = kept.sheet ||= document.createElement("canvas");
        if (sheet.width !== w || sheet.height !== h || !kept.sheetData) {
          sheet.width = w; sheet.height = h;
          kept.sheetPen = sheet.getContext("2d", { alpha: false }); kept.sheetData = kept.sheetPen.createImageData(w, h); kept.sheetData.data.fill(255);
        }
        const data = kept.sheetData.data, step = t => { t = clamp01(t); return t * t * (3 - 2 * t); };
        // light as the screen has it, on the page's own black (#0a0a0a)
        const screen = lit => { const x = Math.min(1, Math.max(0, lit) + 0.003035); return 255 * (x <= 0.0031308 ? x * 12.92 : 1.055 * Math.pow(x, 1 / 2.4) - 0.055); };
        for (let y = 0, at = 0; y < h; y++) {
          const down = clamp01((y - pad) * cell / H), gy = clamp(down * GH - 0.5, 0, GH - 1.001), row = gy | 0, fy = gy - row;
          // darker at the top and at the foot, where small words are (not when the map is alone)
          const words = (1 - shade * (0.3 * step(1 - down / 0.2) + 0.34 * step((down - 0.7) / 0.3))) * dimmer;
          for (let x = 0; x < w; x++, at++) {
            // the flow here, between the four dots of its grid around
            const gx = clamp((x - pad) * cell / W * GW - 0.5, 0, GW - 1.001), col = gx | 0, fx = gx - col;
            const p = (row * GW + col) * 4, q = p + GW * 4, w0 = (1 - fx) * (1 - fy), w1 = fx * (1 - fy), w2 = (1 - fx) * fy, w3 = fx * fy;
            const free = clamp01(shown[p + 3] * w0 + shown[p + 7] * w1 + shown[q + 3] * w2 + shown[q + 7] * w3);
            // where the songs are it shows, and hardly at all where none are
            const pool = least + (1 - least) * Math.pow(Math.min(1, 1.7 * fogBuf[at]), 0.7), k = (pool + (1 - pool) * free) * words;
            const L = (shown[p] * w0 + shown[p + 4] * w1 + shown[q] * w2 + shown[q + 4] * w3) * k;
            const a = (shown[p + 1] * w0 + shown[p + 5] * w1 + shown[q + 1] * w2 + shown[q + 5] * w3) * k;
            const b = (shown[p + 2] * w0 + shown[p + 6] * w1 + shown[q + 2] * w2 + shown[q + 6] * w3) * k;
            const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3, m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3, s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
            data[at * 4] = screen(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s);
            data[at * 4 + 1] = screen(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s);
            data[at * 4 + 2] = screen(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s);
          }
        }
        kept.sheetPen.putImageData(kept.sheetData, 0, 0);
        // (the cell at (x, y) stands for the place ((x - pad) * cell, (y - pad) * cell))
        c.imageSmoothingEnabled = true; c.imageSmoothingQuality = "high";
        c.drawImage(sheet, -(pad + 0.5) * cell, -(pad + 0.5) * cell, w * cell, h * cell);
      }
      // in the opening the cover's colours pass over it as light, and the letters stay dark while they hold
      if (opens) {
        if (U.lightK > .004 || tried) washFlat(c, U, opens.wash, tried);
        if (U.hold > .004) letters(U.hold);
      }
      // the map is inside the frame only
      if (clip > 0) {
        c.fillStyle = `rgba(10,10,10,${clip.toFixed(3)})`;
        c.fillRect(0, 0, W, box[1]); c.fillRect(0, box[3], W, H - box[3]); c.fillRect(0, box[1], box[0], box[3] - box[1]); c.fillRect(box[2], box[1], W - box[2], box[3] - box[1]);
      }
      // a fine grain over it all, one step lighter or darker at each dot of the screen, so that the dark shows
      // no rings (the shader does the same)
      kept.speck ||= c.createPattern(grainTile(), "repeat");
      c.save(); c.setTransform(1, 0, 0, 1, 0, 0);
      c.fillStyle = kept.speck; c.fillRect(0, 0, W * f.dpr, H * f.dpr);
      c.restore();
    }
    /* The same without WebGL2, in the opening: the cover's colours pass as a band of light from left to right,
       strongest at the height of the word. Made as gradients on a sheet of its own, a quarter of the window's
       size (it is all soft), and added to the ground. (`ground2d` lays the dark letters over it.) `wash`: the
       cover as CV by CV colours. `tried`: before the opening's clock starts (see `ground2d`). The band has no
       light in it then and would lie left of the window, where the browser draws none of it: so for that
       once it is laid at the sheet's left edge, a little off the dots as it lies later. It adds nothing. */
    function washFlat(c, U, wash, tried) {
      const W = U.W, H = U.H, w = Math.ceil(W / 4), h = Math.ceil(H / 4), STOPS = 12;
      const sheet = kept.passed ||= document.createElement("canvas");
      if (sheet.width !== w || sheet.height !== h) { sheet.width = w; sheet.height = h; }
      const p = sheet.getContext("2d");
      p.setTransform(.25, 0, 0, .25, 0, 0); p.globalCompositeOperation = "source-over"; p.clearRect(0, 0, W + 4, H + 4);
      const x0 = tried ? 2.3 : U.lightX - U.lightW / 2, across = p.createLinearGradient(x0, 0, x0 + U.lightW, 0);
      for (let k = 0; k <= STOPS; k++) {
        const b = k / STOPS, much = smooth(0, .45, b) * (1 - smooth(.55, 1, b)) * U.lightK * WASH;
        const cu = Math.min(CV - 1, Math.floor(b * CV)), sum = [0, 0, 0];
        for (let row = 1; row < CV - 1; row++) for (let ch = 0; ch < 3; ch++) sum[ch] += wash[(row * CV + cu) * 4 + ch] / (CV - 2);
        across.addColorStop(b, `rgba(${sum.map(Math.round).join(",")},${much.toFixed(4)})`);
      }
      p.fillStyle = across; p.fillRect(x0, 0, U.lightW, H);
      p.globalCompositeOperation = "destination-in";
      const down = p.createLinearGradient(0, 0, 0, H);
      for (let k = 0; k <= STOPS; k++) down.addColorStop(k / STOPS, `rgba(0,0,0,${(1 - smooth(.1, .36, Math.abs(k / STOPS - .47))).toFixed(3)})`);
      p.fillStyle = down; p.fillRect(0, 0, W, H);
      c.globalCompositeOperation = "lighter"; c.imageSmoothingEnabled = true; c.imageSmoothingQuality = "high";
      c.drawImage(sheet, 0, 0, w, h, 0, 0, w * 4, h * 4);
      c.globalCompositeOperation = "source-over";
    }

    /* The layer, and what draws on it: asked for when the map comes onto the page, and made anew each time.
       The ground is the lowest layer, so it asks first. */
    function start(f) {
      env = f.env;
      layer = f.under("webgl2");
      tint = layer ? makeTint(layer.gl) : null;
      flat = tint ? null : f.under("2d");
      if (layer && !tint) layer.canvas.style.display = "none";
      // (the colours go on flowing from where they were; all else is worked out for the first picture)
      kept = { ...blank(), at: kept.at };
      wordOn = null; washOn = -1;
    }
    function end() {
      if (tint) tint.free();
      layer = tint = flat = null;
    }

    return { start, end, clocks, settle, fog, homes, draw };
  };
})();
