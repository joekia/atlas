// The colours of covers: which few an artist's sleeves are remembered by, and how bright they may shine behind
// words. Worked out in OKLab, where equal steps look equal and a colour can be made darker without turning
// into another.
"use strict";

// The hues are counted in this many parts of the circle.
const HUES = 24;
// How light a colour of the light is. White words are read on it with room to spare.
const LIGHT_LEVEL = 0.53;
// Skin, wood, paper and rust are on nearly every sleeve: over all of Joey's covers, nearly half of what has a
// colour is between red and amber. There a hue has to be on them for more to say as much about an artist.
const common = (hue) => 1 - 0.6 * Math.max(0, 1 - Math.abs(hue - 0.1) / 0.13);

function oklab(red, green, blue) {
  const [r, g, b] = [red, green, blue].map((part) => (part <= 10 ? part / 3294.6 : ((part / 255 + 0.055) / 1.055) ** 2.4));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
}

// A colour by how light it is, how strong, and its hue in turns of the circle: red, green and blue from 0 to 1.
// They are outside that when the screen has no dots for it.
const dotsOf = (level, strength, hue) => labDots(level, strength * Math.cos(hue * 2 * Math.PI), strength * Math.sin(hue * 2 * Math.PI));

// The same for a colour as OKLab has it.
function labDots(level, a, b) {
  const [l, m, s] = [level + 0.3963377774 * a + 0.2158037573 * b, level - 0.1055613458 * a - 0.0638541728 * b, level - 0.0894841775 * a - 1.291485548 * b].map((part) => part ** 3);
  return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s];
}

// The strongest a hue can be on a screen at this lightness, up to `strength`.
function strongest(level, strength, hue) {
  let much = strength;
  while (much > 0.004 && !dotsOf(level, much, hue).every((part) => part > -0.002 && part < 1.002)) much *= 0.94;
  return much;
}

// The same colour as the page writes it: "rgb(…)". One the screen has no dots for is made weaker until it has.
function shade(level, strength, hue) {
  const dots = dotsOf(level, strongest(level, strength, hue), hue);
  return `rgb(${dots.map((part) => Math.round(255 * Math.min(1, Math.max(0, part <= 0.0031308 ? part * 12.92 : 1.055 * part ** (1 / 2.4) - 0.055)))).join(", ")})`;
}

// A screen has far stronger reds and purples than it has teals. So how colourful a dot is, is weighed against
// the most its hue can be.
const FULL = Array.from({ length: HUES }, (unused, at) => Math.max(...[0.5, 0.65, 0.8].map((level) => strongest(level, 0.4, (at + 0.5) / HUES))));

// The few colours that stand out in some pictures: `[{hue, strength, share}]`, the one with the most of it
// first, and `share` against that one's. Empty when there is no colour to speak of. Each picture is its dots,
// red, green, blue and how solid, one after another. What is white, grey or black does not count, and a small
// sleeve full of colour counts for as much as a wide one: it is how much of the picture has it.
function standOut(pictures, most = 4) {
  const bins = Array.from({ length: HUES }, () => ({ much: 0, a: 0, b: 0 }));
  for (const dots of pictures) {
    const mine = Array.from({ length: HUES }, () => ({ much: 0, a: 0, b: 0 }));
    let all = 0;
    for (let at = 0; at < dots.length; at += 4) {
      const [, a, b] = oklab(dots[at], dots[at + 1], dots[at + 2]);
      const strength = Math.hypot(a, b);
      if (strength < 0.045) continue;
      const hue = (Math.atan2(b, a) / (2 * Math.PI) + 1) % 1;
      const which = Math.floor(hue * HUES) % HUES;
      const much = Math.min(1, strength / FULL[which]) ** 2 * common(hue);
      const bin = mine[which];
      bin.much += much;
      bin.a += a * much;
      bin.b += b * much;
      all += much;
    }
    // A cover with hardly a dot of colour on it says little, and no cover drowns out the others.
    const weight = 1 / (all + dots.length * 0.012);
    mine.forEach((bin, at) => ["much", "a", "b"].forEach((part) => (bins[at][part] += bin[part] * weight)));
  }
  const near = (at, far) => Array.from({ length: 2 * far + 1 }, (unused, step) => (at - far + step + HUES) % HUES);
  const left = bins.map((unused, at) => near(at, 1).reduce((sum, one) => sum + bins[one].much * (one === at ? 1 : 0.6), 0));
  const found = [];
  while (found.length < most) {
    const at = left.indexOf(Math.max(...left));
    if (left[at] < 0.04 * pictures.length || (found.length && left[at] < 0.1 * found[0].much)) break;
    const [much, a, b] = ["much", "a", "b"].map((part) => near(at, 1).reduce((sum, one) => sum + bins[one][part], 0));
    found.push({ hue: (Math.atan2(b, a) / (2 * Math.PI) + 1) % 1, strength: Math.hypot(a, b) / much, much: left[at] });
    near(at, 2).forEach((one) => (left[one] = 0));
  }
  return found.map(({ hue, strength, much }) => ({ hue, strength, share: much / found[0].much }));
}

// The one soft colour that lies over whole pictures in which none stands out, as `{hue, strength}`: a photo in
// purple greys, a brown print. Null when they are grey, or when their soft colours don't agree.
function castOf(pictures) {
  let [a, b, all, count] = [0, 0, 0, 0];
  for (const dots of pictures) {
    for (let at = 0; at < dots.length; at += 4) {
      const [, one, other] = oklab(dots[at], dots[at + 1], dots[at + 2]);
      a += one;
      b += other;
      all += Math.hypot(one, other);
      count += 1;
    }
  }
  const strength = Math.hypot(a, b) / (count || 1);
  return strength < 0.01 || Math.hypot(a, b) < 0.8 * all ? null : { hue: (Math.atan2(b, a) / (2 * Math.PI) + 1) % 1, strength };
}

// A found colour made fit to shine: as light as white words allow, and stronger than it was printed. Yellow
// made dark is brown, so it stays lighter than the others, and goes a little towards gold.
function shining({ hue, strength }, lighter = 0) {
  const yellow = Math.max(0, 1 - Math.abs(hue - 0.28) / 0.08);
  return shade(LIGHT_LEVEL + 0.1 * yellow + lighter, Math.min(0.2, Math.max(0.09, strength * 1.35)), hue - 0.035 * yellow);
}

// How light some pictures are, from 0 to 1, in the way the eye sees it.
function lightness(pictures) {
  let [sum, count] = [0, 0];
  for (const dots of pictures) {
    for (let at = 0; at < dots.length; at += 16) {
      sum += oklab(dots[at], dots[at + 1], dots[at + 2])[0];
      count += 1;
    }
  }
  return count ? sum / count : 0;
}

// The same colour for a key: light enough for a black sign on it.
const keyColour = ({ hue, strength }) => shade(0.84, Math.min(0.13, Math.max(0.07, strength)), hue);

// The dots of a cover, a small picture of it. Asked of the Rust side: the page may show a cover, not read it.
// "pick:" and a file is a picture that was added by hand, "sleeve:" and an id the cover of an album that is not here, and what begins
// with a stroke is the whole path of a picture (album.js).
async function coverDots(id, turn) {
  const [, file] = /^pick:(.+)/.exec(id) || [];
  const path = id.startsWith("/") ? id : id.startsWith("sleeve:") ? `/sleeve/${id.slice(7)}/500` : coverAddress(id, turn);
  const bytes = await (file ? tauri.core.invoke("pick_bytes", { file }) : tauri.core.invoke("cover_bytes", { path }));
  const picture = await createImageBitmap(new Blob([new Uint8Array(bytes)]));
  const canvas = el("canvas");
  canvas.width = canvas.height = 48;
  const pen = canvas.getContext("2d", { willReadFrequently: true });
  pen.imageSmoothingQuality = "high";
  pen.drawImage(picture, 0, 0, 48, 48);
  picture.close();
  return pen.getImageData(0, 0, 48, 48).data;
}

// The colours of some covers, by their ids. A cover that can't be had is left out. The answer is kept for as
// long as the page is open. `turn` is as in `coverAddress`, for the cover of a playlist.
const coloursKept = new Map();

function coverColours(ids, turn) {
  const name = [...ids, turn || ""].join("\n");
  if (!coloursKept.has(name)) {
    const asked = Promise.allSettled(ids.map((id) => coverDots(id, turn))).then((all) => {
      const dots = all.filter((one) => one.status === "fulfilled").map((one) => one.value);
      // With none of them read it may go better the next time.
      if (dots.length < ids.length) coloursKept.delete(name);
      if (!dots.length && ids.length) note(`colours: none of ${ids.length} covers could be read. ${all[0].reason}`);
      // The picture itself goes along when it is asked about one cover.
      return { read: dots.length, found: standOut(dots), cast: castOf(dots), light: lightness(dots), dots: ids.length === 1 ? dots[0] : null };
    });
    coloursKept.set(name, asked);
  }
  return coloursKept.get(name);
}
