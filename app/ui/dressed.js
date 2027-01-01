// Now playing in the look of whoever plays: the title in the font that was picked for them, their logo when that is
// switched on, and the colours of the cover, which flow over the whole window while the music plays. One key has it
// plain. That is kept for the next time.
//
// The font and the logo are the ones of the artist's page (artist.js, picks.js), so a pick made there is worn here
// too. Read after app.js and before library.js, whose functions it uses once something is on show.
"use strict";

let nowPlain = keptChoice("now-look") === "plain";
// Whether an artist's logo stands in the place of their name. Switched on in Settings.
let nowLogo = keptChoice("now-logo") === "on";

// The last artists that played, by id: an artist's look is found by all of their albums.
const nowArtists = new Map();
// What the words on show are drawn from, and which call of `dressNow` is the latest.
let nowWorn = "";
let nowTurn = 0;

const isCalm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const comeIn = (node, time = 320) => isCalm() || moveOnce(node, [{ opacity: 0 }, { opacity: 1 }], time, "ease-out");

// Moves something once, and leaves it as it is without it. It holds the last frame until then: WebKit sometimes shows
// the first one again for a moment at the end, when something else moves too (seen Dec 23, one time in twenty).
function moveOnce(node, frames, duration, easing) {
  const move = node.animate(frames, { duration, easing, fill: "forwards" });
  move.finished.then(() => move.cancel(), () => {});
  return move;
}

// ---- The colours that flow
//
// They are the cover itself. It lies over itself four times, each layer turning at its own pace, two of them on rounds
// across the window; then all of it is wound up like a whirl and made soft. So every colour of the cover is there, in
// the share it has on it, and no shape of it is left. It is worked out on a grid of this many dots, thirty times a
// second. There is nothing sharp in it, so the graphics chip draws the whole window out of those (`flowGlass`).
// Stretching the picture itself shows its dots (Joey, Dec 22: "The background is very low quality").
//
// That Apple Music makes its own this way, from the picture and not from a few colours picked out of it, is described
// in https://www.aadishv.dev/music (Joey, Dec 22). The way is from there, the code is not.
const FLOW_WIDE = 96, FLOW_HIGH = 60;
// How long each one stands, in ms: two frames of a screen that has 60 a second.
const FLOW_STANDS = 30;
// How long the colours of one song take to become those of the next, and how long it takes to come to rest, in ms.
const FLOW_CHANGE = 1400, FLOW_REST = 1600;
// How fast it all goes: 1 is lively.
const FLOW_PACE = 0.8;
// The cover is this many dots wide and high here.
const COVER_DOTS = 24;
// Each layer: half its width (the window is 1 wide), how fast it turns, how wide its round is and how fast it goes
// round, both in turns of a circle in a second, and where it starts. The first lies under all of it.
const LAYERS = [[0.66, 0.013, 0, 0, 0.05], [0.44, -0.027, 0.13, 0.017, 0.3], [0.32, -0.021, 0.29, -0.026, 0.62], [0.22, 0.031, 0.34, 0.033, 0.1]];
// How far the middle is wound up, in turns, and how far from it that reaches.
const WHIRL = 0.46, WHIRL_REACH = 0.72;
// How many dots to each side are made one, twice over.
const FLOW_SOFT = 4;

// `at` is how far it has flowed, in seconds, and `speed` how fast it does now, 0 to 1. `was`, `next` and `mix`: from
// which cover to which, and how far along. A cover is its dots in OKLab, one after another, and so are `parts`: what
// was worked out last, `[light, a, b]` with a grid for each. `glass` draws them.
const flow = { canvas: document.createElement("canvas"), glass: null, parts: null, spare: null, at: 40, speed: 0, was: null, next: null, mix: 1, of: "", last: 0, frame: 0 };
flow.canvas.id = "now-flow";
flow.canvas.setAttribute("aria-hidden", "true");
byId("now").prepend(flow.canvas);

// How bright a dot is on the screen, by how much light it gives: worked out once.
const SCREEN = Float32Array.from({ length: 1025 }, (unused, at) => 255 * (at / 1024 <= 0.0031308 ? (at / 1024) * 12.92 : 1.055 * (at / 1024) ** (1 / 2.4) - 0.055));

// From 0 to 1 with no corner at either end.
const soft = (part) => ((at) => at * at * (3 - 2 * at))(Math.min(1, Math.max(0, part)));

const flowCover = () => (flow.mix === 1 ? flow.next : flow.next.map((part, at) => flow.was[at] + (part - flow.was[at]) * flow.mix));

// A cover made fit to lie behind words: dark, and stronger in colour than it was printed. How light and how colourful
// its parts are is measured against the cover itself, so a dark or a pale one has as much life in it as a loud one. What
// is white, grey or black on it takes on some of its main colour, or a white sleeve would be a fog. `dots` as
// `coverDots` has them.
function wearable(dots, main) {
  const side = Math.sqrt(dots.length / 4), by = side / COVER_DOTS, all = COVER_DOTS * COVER_DOTS, made = new Float32Array(all * 3);
  const [, warm, gold] = oklab(...main.match(/\d+/g).map(Number));
  for (let at = 0; at < all; at += 1) {
    for (let y = 0; y < by; y += 1) {
      for (let x = 0; x < by; x += 1) {
        const dot = 4 * ((Math.floor(at / COVER_DOTS) * by + y) * side + (at % COVER_DOTS) * by + x);
        oklab(dots[dot], dots[dot + 1], dots[dot + 2]).forEach((part, n) => (made[at * 3 + n] += part / (by * by)));
      }
    }
  }
  const each = (what) => Float32Array.from({ length: all }, (unused, at) => what(at * 3)).sort();
  const lights = each((at) => made[at]), strengths = each((at) => Math.hypot(made[at + 1], made[at + 2]));
  const darkest = lights[Math.floor(all * 0.08)], range = Math.max(0.25, lights[Math.floor(all * 0.94)] - darkest), mood = 0.05 * lights[all >> 1];
  const gain = Math.min(2.6, Math.max(1.35, 0.15 / (strengths[Math.floor(all * 0.9)] || 1)));
  for (let at = 0; at < all * 3; at += 3) {
    const [light, a, b] = made.subarray(at, at + 3), strength = Math.hypot(a, b), hue = (Math.atan2(b, a) / (2 * Math.PI) + 1) % 1;
    const much = soft(strength / 0.07), more = strength ? Math.min(0.19, strength * gain) / strength : 0;
    // Yellow made dark is brown, so it stays lighter.
    const yellow = 0.06 * much * Math.max(0, 1 - Math.abs(hue - 0.28) / 0.08);
    made[at] = 0.17 + mood + Math.min(1, Math.max(0, (light - darkest) / range)) * (0.21 + 0.1 * much) + yellow;
    made[at + 1] = a * more * much + warm * 0.6 * (1 - much);
    made[at + 2] = b * more * much + gold * 0.6 * (1 - much);
  }
  return made;
}

// Makes a grid of numbers soft, along its rows or down its columns: each dot becomes what those around it are like.
function soften(from, to, count, length, step, next) {
  const wide = 2 * FLOW_SOFT + 1, reach = FLOW_SOFT * step, inner = length - FLOW_SOFT - 1;
  for (let row = 0; row < count; row += 1) {
    const first = row * next, last = first + (length - 1) * step;
    let sum = 0;
    for (let at = -FLOW_SOFT; at <= FLOW_SOFT; at += 1) sum += from[first + Math.max(0, at) * step];
    // Its two ends have the dot at the edge for what is not there.
    for (let at = 0, dot = first; at < length; at += 1, dot += step) {
      to[dot] = sum / wide;
      sum += from[at < inner ? dot + reach + step : last] - from[at > FLOW_SOFT ? dot - reach : first];
    }
  }
}

// Darker at the top and at the foot, where small words are. `from` is how far down the window it is, 0 to 1.
const flowDim = (from) => 1 - 0.32 * soft(1 - from / 0.24) - 0.4 * soft((from - 0.66) / 0.34);

// The colour of one dot of the grid on the screen: red, green and blue, up to 255.
function flowColour(dot) {
  const dim = flowDim((Math.floor(dot / FLOW_WIDE) + 0.5) / FLOW_HIGH);
  return labDots(...flow.parts.map((part) => part[dot] * dim)).map((lit) => SCREEN[Math.round(1024 * Math.min(1, Math.max(0, lit)))]);
}

// What draws the grid, at every point of the window. Between the dots of the grid it goes by the sixteen around each
// place, so that there is no corner in it anywhere. A screen has 256 steps of brightness and the dark has few of them,
// which would show as rings: so each dot is lighter or darker by less than one step, by chance.
const GLASS = `#version 300 es
precision highp float;
uniform sampler2D grid;
uniform vec2 size;
out vec4 dot_;
float chance(vec2 at) {
  vec3 p = fract(at.xyx * vec3(.1031, .1030, .0973));
  p += dot(p, p.yzx + 33.33);
  return fract((p.x + p.y) * p.z);
}
vec3 between(vec2 at) {
  vec2 many = vec2(textureSize(grid, 0)), place = at * many - .5, whole = floor(place), f = place - whole, g = 1. - f;
  vec2 w0 = g * g * g / 6., w1 = (4. + f * f * (3. * f - 6.)) / 6., w3 = f * f * f / 6., w2 = 1. - w0 - w1 - w3;
  vec2 near = w0 + w1, far = w2 + w3;
  vec2 a = (whole - .5 + w1 / near) / many, b = (whole + 1.5 + w3 / far) / many;
  return near.y * (near.x * texture(grid, a).rgb + far.x * texture(grid, vec2(b.x, a.y)).rgb)
    + far.y * (near.x * texture(grid, vec2(a.x, b.y)).rgb + far.x * texture(grid, b).rgb);
}
void main() {
  float down = 1. - gl_FragCoord.y / size.y;
  vec3 lab = between(vec2(gl_FragCoord.x / size.x, down)) * (1. - .32 * smoothstep(0., 1., 1. - down / .24) - .4 * smoothstep(0., 1., (down - .66) / .34));
  vec3 lms = vec3(lab.x + .3963377774 * lab.y + .2158037573 * lab.z, lab.x - .1055613458 * lab.y - .0638541728 * lab.z, lab.x - .0894841775 * lab.y - 1.291485548 * lab.z);
  lms *= lms * lms;
  vec3 lit = clamp(vec3(dot(lms, vec3(4.0767416621, -3.3077115913, .2309699292)), dot(lms, vec3(-1.2684380046, 2.6097574011, -.3413193965)), dot(lms, vec3(-.0041960863, -.7034186147, 1.707614701))), 0., 1.);
  lit = mix(1.055 * pow(lit, vec3(1. / 2.4)) - .055, lit * 12.92, lessThanEqual(lit, vec3(.0031308)));
  vec2 at = gl_FragCoord.xy;
  dot_ = vec4(lit + (vec3(chance(at), chance(at + 61.7), chance(at + 113.1)) + vec3(chance(at + 171.3), chance(at + 229.9), chance(at + 283.3)) - 1.) / 255., 1.);
}`;

// Gives what draws the grid: the graphics chip or, where the web view has none to give, a small picture that is shown
// large.
function flowGlass() {
  const { canvas } = flow, chip = canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false });
  if (!chip) {
    canvas.width = FLOW_WIDE;
    canvas.height = FLOW_HIGH;
    const pen = canvas.getContext("2d"), image = pen.createImageData(FLOW_WIDE, FLOW_HIGH);
    return () => {
      for (let dot = 0; dot < FLOW_WIDE * FLOW_HIGH; dot += 1) image.data.set([...flowColour(dot), 255], dot * 4);
      pen.putImageData(image, 0, 0);
    };
  }
  const program = chip.createProgram();
  for (const [kind, words] of [[chip.VERTEX_SHADER, "#version 300 es\nvoid main() { gl_Position = vec4(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1., 0., 1.); }"], [chip.FRAGMENT_SHADER, GLASS]]) {
    const part = chip.createShader(kind);
    chip.shaderSource(part, words);
    chip.compileShader(part);
    chip.attachShader(program, part);
  }
  chip.linkProgram(program);
  if (!chip.getProgramParameter(program, chip.LINK_STATUS) && !chip.isContextLost()) note(`colours: the graphics chip can't draw them. ${chip.getProgramInfoLog(program)}`);
  chip.useProgram(program);
  chip.bindTexture(chip.TEXTURE_2D, chip.createTexture());
  for (const [what, how] of [[chip.TEXTURE_MIN_FILTER, chip.LINEAR], [chip.TEXTURE_MAG_FILTER, chip.LINEAR], [chip.TEXTURE_WRAP_S, chip.CLAMP_TO_EDGE], [chip.TEXTURE_WRAP_T, chip.CLAMP_TO_EDGE]]) chip.texParameteri(chip.TEXTURE_2D, what, how);
  chip.texStorage2D(chip.TEXTURE_2D, 1, chip.RGBA16F, FLOW_WIDE, FLOW_HIGH);
  const size = chip.getUniformLocation(program, "size"), dots = new Float32Array(FLOW_WIDE * FLOW_HIGH * 4);
  return () => {
    // One dot a point, also on a screen that has four there: nothing in it is sharp, and it looks the same (compared on
    // Dec 25, 2026: no dot differs by more than its grain). On a whole large screen four times as many are a lot of work.
    const [wide, high] = [innerWidth, innerHeight];
    if (canvas.width !== wide || canvas.height !== high) Object.assign(canvas, { width: wide, height: high });
    const [lights, as, bs] = flow.parts;
    for (let dot = 0, at = 0; at < dots.length; dot += 1, at += 4) {
      dots[at] = lights[dot];
      dots[at + 1] = as[dot];
      dots[at + 2] = bs[dot];
    }
    chip.viewport(0, 0, wide, high);
    chip.uniform2f(size, wide, high);
    chip.texSubImage2D(chip.TEXTURE_2D, 0, 0, 0, FLOW_WIDE, FLOW_HIGH, chip.RGBA, chip.FLOAT, dots);
    chip.drawArrays(chip.TRIANGLES, 0, 3);
  };
}

// The chip can be taken away, when the Mac sleeps for one. The plain glow is there until it is back.
flow.canvas.addEventListener("webglcontextlost", (event) => {
  event.preventDefault();
  flow.canvas.classList.remove("is-lit");
});
flow.canvas.addEventListener("webglcontextrestored", () => {
  flow.glass = null;
  if (!flow.next || !flow.of || (nowPlain && !roomIsOpen())) return;
  drawFlow();
  flow.canvas.classList.add("is-lit");
});

function drawFlow() {
  flow.parts ||= [0, 1, 2].map(() => new Float32Array(FLOW_WIDE * FLOW_HIGH));
  flow.spare ||= new Float32Array(FLOW_WIDE * FLOW_HIGH);
  const t = flow.at, cover = flowCover(), turn = 2 * Math.PI, high = innerHeight / innerWidth || 0.625, { parts, spare } = flow, [lights, as, bs] = parts;
  // Each layer's five numbers, one after another: this runs thirty times a second, over every dot.
  const many = LAYERS.length, layers = new Float64Array(many * 5);
  LAYERS.forEach(([half, spin, away, round, start], at) => {
    const angle = turn * (spin * t + start), path = turn * (round * t + start);
    layers.set([away * Math.cos(path), away * high * 1.3 * Math.sin(path), Math.cos(angle) / half, Math.sin(angle) / half, away ? 0 : 1], at * 5);
  });
  // It is wound up and let go again, slowly, so that it never comes round to the same picture.
  const wound = turn * WHIRL * (1 + 0.3 * Math.sin(0.11 * t)), most = COVER_DOTS - 1.001, line = 3 * COVER_DOTS;
  const middleX = 0.1 * Math.sin(0.07 * t + 1), middleY = 0.1 * high * Math.sin(0.09 * t);
  for (let row = 0, dot = 0; row < FLOW_HIGH; row += 1) {
    const down = ((row + 0.5) / FLOW_HIGH - 0.5) * high - middleY;
    for (let column = 0; column < FLOW_WIDE; column += 1, dot += 1) {
      const across = (column + 0.5) / FLOW_WIDE - 0.5 - middleX;
      const near = Math.max(0, 1 - Math.sqrt(across * across + down * down) / WHIRL_REACH), angle = wound * near * near, cos = Math.cos(angle), sin = Math.sin(angle);
      const x = across * cos - down * sin + middleX, y = across * sin + down * cos + middleY;
      let light = 0, a = 0, b = 0;
      for (let one = 0; one < many * 5; one += 5) {
        const left = x - layers[one], top = y - layers[one + 1], u = left * layers[one + 2] + top * layers[one + 3], v = top * layers[one + 2] - left * layers[one + 3];
        let much = 1;
        if (!layers[one + 4]) {
          const far = u * u + v * v;
          if (far >= 1.21) continue;
          if (far > 0.25) {
            const part = (Math.sqrt(far) - 0.5) / 0.6;
            much = 1 - part * part * (3 - 2 * part);
          }
        }
        // The dot of the cover that lies here, between the four around it.
        const h = Math.min(most, Math.max(0, (u * 0.5 + 0.5) * COVER_DOTS - 0.5)), k = Math.min(most, Math.max(0, (v * 0.5 + 0.5) * COVER_DOTS - 0.5));
        const at = 3 * ((k | 0) * COVER_DOTS + (h | 0)), right = h - (h | 0), low = k - (k | 0), below = at + line;
        const p = (1 - right) * (1 - low), q = right * (1 - low), r = (1 - right) * low, s = right * low;
        light += (cover[at] * p + cover[at + 3] * q + cover[below] * r + cover[below + 3] * s - light) * much;
        a += (cover[at + 1] * p + cover[at + 4] * q + cover[below + 1] * r + cover[below + 4] * s - a) * much;
        b += (cover[at + 2] * p + cover[at + 5] * q + cover[below + 2] * r + cover[below + 5] * s - b) * much;
      }
      lights[dot] = light;
      as[dot] = a;
      bs[dot] = b;
    }
  }
  for (const part of parts) {
    for (let again = 0; again < 2; again += 1) {
      soften(part, spare, FLOW_HIGH, FLOW_WIDE, 1, FLOW_WIDE);
      soften(spare, part, FLOW_WIDE, FLOW_HIGH, FLOW_WIDE, 1);
    }
  }
  flow.glass ||= flowGlass();
  flow.glass();
}

// On Now playing, and behind the picture for the whole screen (room.js), which has no plain view and may have a video over them.
const flowShows = () => (roomIsOpen() ? !document.querySelector("#room-film.is-lit > .is-lit") : nowIsOpen() && !nowPlain);

// Goes on for as long as it is on show and something in it moves. With no music it comes to rest.
function flowOn() {
  if (flow.frame || !flow.next || !flowShows()) return;
  flow.last = 0;
  const step = (now) => {
    flow.frame = 0;
    if (!flowShows()) return;
    const passed = flow.last ? Math.min(100, now - flow.last) : 33;
    const calm = isCalm(), goal = isGoing() && !calm ? 1 : 0;
    flow.last = now;
    flow.speed += Math.max(-passed / FLOW_REST, Math.min(passed / FLOW_REST, goal - flow.speed));
    flow.mix = calm ? 1 : Math.min(1, flow.mix + passed / FLOW_CHANGE);
    flow.at += (passed / 1000) * FLOW_PACE * flow.speed;
    drawFlow();
    if (!flow.speed && !goal && flow.mix === 1) return;
    // In a frame of the words where there are any (sung.js).
    flow.frame = inStep(step, FLOW_STANDS);
  };
  flow.frame = inStep(step, 0);
}

// Gives it the cover of a song, if `still` says that this is the one on show. The one of the song before turns into it.
async function flowIn(song, still) {
  const colours = song.cover && (await coverColours([song.cover]));
  if (!still()) return;
  if (!colours || !colours.dots) {
    // Nothing is known of its colours. The plain glow is under this.
    flow.canvas.classList.remove("is-lit");
    flow.of = "";
    return;
  }
  const { shines, tint } = shadesOf(colours);
  byId("now").style.setProperty("--tint", tint);
  if (flow.of !== song.cover) {
    const next = wearable(colours.dots, shines[0]);
    // The one that is on show now, also when it was still on its way.
    const shown = flow.next && flow.of ? flowCover() : null;
    Object.assign(flow, { of: song.cover, was: shown || next, next, mix: shown ? 0 : 1 });
  }
  flow.canvas.classList.add("is-lit");
  flowOn();
}

// ---- The cover

// One that did not come is asked for again so many times, at longer and longer waits, from this many ms on.
const COVER_ASKS = 6, COVER_AGAIN = 2000;
let coverAsks = 0;

// A new cover comes over the old one once it is here. The covers of one album's songs look alike, so there nothing
// is seen to change. One that did not come (`missed` so many times) leaves its place empty, and the next look asks for it again.
async function nowCover(song, missed = 0) {
  const old = byId("now-cover"), light = byId("cover-light");
  const address = song && song.cover ? `${mediaBase}/cover/${encodeURIComponent(song.cover)}/400` : "";
  byId("now-album").disabled = !(song && song.album_id);
  light.hidden = !address;
  if (old.dataset.from === address) return;
  clearTimeout(coverAsks);
  old.dataset.from = address;
  if (!address) {
    old.classList.add("is-missing");
    old.removeAttribute("src");
    light.removeAttribute("src");
    return;
  }
  light.src = address;
  const cover = el("img", "cover");
  cover.alt = "";
  cover.src = address;
  const came = await cover.decode().then(() => true, () => false);
  if (old.dataset.from !== address || !old.isConnected) return;
  if (came) cover.dataset.from = address;
  else if (missed < COVER_ASKS) coverAsks = setTimeout(() => nowIsOpen() && nowFor?.cover === song.cover && nowCover(nowFor, missed + 1), COVER_AGAIN << missed);
  cover.classList.toggle("is-missing", !came);
  old.removeAttribute("id");
  cover.id = "now-cover";
  old.after(cover);
  const coming = came && !old.classList.contains("is-missing") && comeIn(cover, 500);
  const large = came ? wholeCover(song.cover) : null;
  if (coming && coming.finished) await coming.finished.catch(() => {});
  old.remove();
  // The picture as it is in the library, in the place of the small one.
  const whole = await large;
  if (!whole || !cover.isConnected || cover.id !== "now-cover") return;
  whole.dataset.from = address;
  whole.id = "now-cover";
  cover.replaceWith(whole);
}

// ---- The words

// The title, and who it is by: in letters, or with their logo when that is switched on. `look` is null for the plain
// view, and for an artist nothing is known of.
async function nowWords(song, artist, look, dressed) {
  const words = el("div", "now-text");
  const title = song ? song.title || "No title" : "Nothing is playing";
  const head = dressed ? artistName(title, await fontOf(look), 24) : el("h2", "display-m", title);
  head.id = "now-title";
  words.append(head);
  if (!song) return words;
  const link = (name, place) => {
    const key = press("bar-link", () => goTo(place), name);
    key.disabled = !place.id;
    return key;
  };
  const by = el("p", "body");
  by.id = "now-by";
  let who = song.artist ? link(song.artist, { kind: "artist", id: song.artist_id }) : null;
  if (dressed && nowLogo && artist && look && look.logo) {
    const mark = press("now-logo", () => goTo({ kind: "artist", id: artist.id }));
    mark.title = artist.name;
    await artistLogo(mark, artist.name, look.logo);
    if (mark.firstChild) {
      words.append(mark);
      // The logo says it. A song with a guest on it still says who.
      if (song.artist === artist.name) who = null;
    }
  }
  const parts = [who, song.album && link(song.album, { kind: "album", id: song.album_id })].filter(Boolean);
  parts.forEach((part, at) => by.append(...(at ? [" · "] : []), part));
  words.append(by);
  return words;
}

// Puts new words in the place of the old ones, which fade as these come.
function putWords(words) {
  const old = byId("now-text"), { offsetTop: top, offsetWidth: wide } = old;
  old.replaceWith(words);
  words.id = "now-text";
  if (isCalm() || !wide) return;
  // What goes out keeps its size: the stylesheet knows it by its id.
  for (const one of old.querySelectorAll("[id]")) {
    const { fontSize, lineHeight, letterSpacing, color, margin } = getComputedStyle(one);
    Object.assign(one.style, { fontSize, lineHeight, letterSpacing, color, margin });
    one.removeAttribute("id");
  }
  old.removeAttribute("id");
  old.setAttribute("aria-hidden", "true");
  Object.assign(old.style, { position: "absolute", top: `${top}px`, width: `${wide}px`, pointerEvents: "none" });
  words.after(old);
  comeIn(words);
  old.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 200, fill: "forwards" }).finished.catch(() => {}).then(() => old.remove());
}

// ---- The look

// The artist of a song and what their page is dressed in. A song names one album: what is known of all of them finds
// more, and Navidrome says what the artist is called without the guests.
async function nowLook(song) {
  if (!song.artist_id) return {};
  let artist = nowArtists.get(song.artist_id);
  if (!artist) {
    artist = await tauri.core.invoke("artist", { id: song.artist_id, have: null }).then((got) => ({ id: song.artist_id, name: got.page.name || "", albums: got.page.albums }), () => null);
    if (artist) {
      nowArtists.set(song.artist_id, artist);
      if (nowArtists.size > 30) nowArtists.delete(nowArtists.keys().next().value);
    } else {
      artist = { id: song.artist_id, name: song.artist || "", albums: song.album_id ? [{ id: song.album_id }] : [] };
    }
  }
  return { artist, look: await artistLook(artist) };
}

// Where the song leads, a playlist for it (Joey, Dec 29, 2026: "Add to playlist should be in this submenu"), and who made it
// (Dec 28, 2026: "where there's a meatball menu icon for album/artist/song credits"). The credits' own key on the bar is not there meanwhile (side.js).
function nowMenu() {
  const song = nowFor, rows = [];
  if (!song) return;
  if (song.artist_id) rows.push(["artists", "Go to the artist", () => goTo({ kind: "artist", id: song.artist_id })]);
  if (song.album_id) rows.push(["albums", "Go to the album", () => goTo({ kind: "album", id: song.album_id })]);
  if (lineUp) rows.push(["listAdd", "Add to playlist", () => addToPlaylist([song])]);
  rows.push(["credits", peopleOnShow() ? "Close Song credits" : "Song credits", () => byId("toggle-people").click()]);
  openEdit(byId("now-more"), `"${song.title || "No title"}"`, rows);
}

// The key for plain or not, and the one with the three dots.
function drawNowKey(song) {
  byId("now-more").hidden = !song;
  if (song) buttonIcon(byId("now-more"), "dots", `More · ${song.title || "No title"}`);
  const key = byId("now-look");
  key.hidden = !song;
  buttonIcon(key, "look", nowPlain ? "Dress it in the artist's look" : "The artist's look is on. Press to have it plain");
  lightKey(key, !nowPlain);
}

// Draws the song, and dresses the view for it. Called for the same song again it changes only what is not as it was:
// a pick may have been made in between.
async function dressNow(song) {
  // Pages that take the place of others may have it open at once. What it needs is read a little later.
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => nowIsOpen() && dressNow(nowFor), { once: true });
    return;
  }
  const mine = ++nowTurn, dressed = Boolean(song) && !nowPlain;
  const words = async (artist, look) => {
    const worn = JSON.stringify([song && song.id, dressed, look && [look.font, look.caps, nowLogo && look.logo]]);
    if (worn === nowWorn) return;
    const made = await nowWords(song, artist, look, dressed);
    if (mine !== nowTurn) return;
    nowWorn = worn;
    putWords(made);
  };
  byId("now").classList.toggle("is-dressed", dressed);
  nowCover(song);
  drawNowKey(song);
  if (!dressed) {
    flow.canvas.classList.remove("is-lit");
    words(null, null);
    return;
  }
  flowIn(song, () => mine === nowTurn);
  const looked = nowLook(song);
  // One that is slow to come does not hold up the rest.
  if (!(await inTime(looked)) && mine === nowTurn) words(null, null);
  const { artist, look } = await looked;
  if (mine === nowTurn) words(artist, look);
}

// Both are in the settings too.
function setNowLogo(on) {
  nowLogo = on;
  keepChoice("now-logo", on ? "on" : "off");
  if (nowIsOpen()) dressNow(nowFor);
}

function setNowPlain(plain) {
  nowPlain = plain;
  keepChoice("now-look", plain ? "plain" : "dressed");
  dressNow(nowFor);
}

byId("now-look").addEventListener("click", () => setNowPlain(!nowPlain));
byId("now-more").addEventListener("click", nowMenu);
