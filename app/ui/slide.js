// Sliding across a group of keys, in the new look only (Joey, Dec 30, 2026: "Similar to Apple's Liquid Glass design, add an ability
// to drag across the new unified UI buttons"). Hold a key and slide: a piece of glass goes with the pointer, the key under it is
// lit and grows, and letting go presses it. Letting go beside the group, or on a key that can do nothing now, presses
// nothing, and neither does the one that is on already: the queue would shut. A plain click or tap stays what it was.
//
// How the glass looks is at the end of refresh/look.css. The Mac, the iPhone and the iPad do the same (swift/), by the same numbers.
"use strict";

// The groups, which of their keys count, and whether one of them stays on.
const SLIDE_GROUPS = [
  [".top nav", "button", true], [".bar-side", ".ma-icon:not(#toggle-pop)", true], [".wish-tabs", ".past-view", true], [".set-among", ".set-key", true],
  ["#view > .release-actions:has([data-sign=listAdd])", ".ma-icon", false],
];
// How far the pointer goes before it is a slide and no click, how long a hold is one without that, and how far beside the group still counts.
const SLIDE_FROM = 5, SLIDE_HOLD = 220, SLIDE_BESIDE = 24;
// How the glass stands out around the largest key, how long it takes to be where the pointer is, and to land, in px and ms.
const SLIDE_WIDER = 20, SLIDE_HIGHER = 14, SLIDE_LAG = 45, SLIDE_LANDS = 160;

let sliding = null;
// Until when a click is what the web view makes of a slide that just ended, and so none. In ms, as performance.now has them.
let slideSpent = 0;

// A key is on in one of three ways, and off in all of them.
const slideIsOn = (key) => key.classList.contains("is-on") || key.getAttribute("aria-pressed") === "true" || key.getAttribute("aria-expanded") === "true";
const slideKeys = ({ group, keys }) => [...group.querySelectorAll(keys)].filter((key) => key.checkVisibility());
const slideStill = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

// The glass bends what is under its rim towards the middle, and leaves the key in it as it is. The picture says for each point by how much: red to the side,
// green up and down. Only Chromium, which Windows' web view is made of, bends what is behind something.
const slideBends = /Chrome\//.test(navigator.userAgent);
function slideBend(width, height) {
  const canvas = document.createElement("canvas"), rim = Math.min(width, height) * 0.2, round = Math.min(width, height) / 2;
  canvas.width = width;
  canvas.height = height;
  const pen = canvas.getContext("2d"), map = pen.createImageData(width, height);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      // From the line in the middle of the pill: how far, and which way.
      const middle = Math.min(Math.max(x + 0.5, round), width - round), dx = x + 0.5 - middle, dy = y + 0.5 - height / 2, far = Math.hypot(dx, dy);
      const by = Math.min(1, Math.max(0, 1 - (round - far) / rim)) ** 2, at = (y * width + x) * 4;
      map.data[at] = 128 - (far ? dx / far : 0) * by * 127;
      map.data[at + 1] = 128 - (far ? dy / far : 0) * by * 127;
      map.data[at + 2] = 128;
      map.data[at + 3] = 255;
    }
  }
  pen.putImageData(map, 0, 0);
  return canvas.toDataURL();
}

const slideGlass = document.createElement("div");
slideGlass.id = "slide-glass";
slideGlass.setAttribute("aria-hidden", "true");
let slideSize = "";
function slideCut(width, height) {
  slideGlass.style.width = `${width}px`;
  slideGlass.style.height = `${height}px`;
  if (!slideBends || slideSize === `${width} ${height}`) return;
  slideSize = `${width} ${height}`;
  slideGlass.innerHTML = `<svg width="0" height="0"><filter id="slide-bend" x="0" y="0" width="${width}" height="${height}" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB">
    <feImage href="${slideBend(width, height)}" x="0" y="0" width="${width}" height="${height}" preserveAspectRatio="none" result="rim"/>
    <feDisplacementMap in="SourceGraphic" in2="rim" scale="18" xChannelSelector="R" yChannelSelector="G"/></filter></svg>`;
  slideGlass.style.backdropFilter = "url(#slide-bend) brightness(1.1)";
}

function slideStart(slide) {
  const keys = slideKeys(slide), boxes = keys.map((key) => key.getBoundingClientRect());
  if (keys.length < 2) return slideEnd();
  clearTimeout(slide.hold);
  slide.goes = true;
  // A landing that is still under way makes room.
  slideDrop?.();
  slideCut(Math.round(Math.max(...boxes.map((one) => one.width)) + SLIDE_WIDER), Math.round(Math.max(...boxes.map((one) => one.height)) + SLIDE_HIGHER));
  if (!slideGlass.isConnected) document.body.append(slideGlass);
  slide.group.classList.add("is-slid");
  document.documentElement.classList.add("is-sliding");
  const from = slide.first.getBoundingClientRect();
  slide.at = [from.left + from.width / 2, from.top + from.height / 2];
  slide.when = performance.now();
  slideTo(slide, slide.pointer);
  slide.frame = requestAnimationFrame(() => slideStep(slide));
}

// Where the pointer is now, and so which key is meant. Rows of keys break where there is no room, so the nearest one counts.
function slideTo(slide, [x, y]) {
  slide.pointer = [x, y];
  const all = slideKeys(slide).map((key) => {
    const { left, right, top, bottom } = key.getBoundingClientRect();
    return { key, x: (left + right) / 2, y: (top + bottom) / 2, away: Math.hypot(Math.max(left - x, 0, x - right), Math.max(top - y, 0, y - bottom)) };
  });
  const group = slide.group.getBoundingClientRect();
  const beside = !all.length || x < group.left - SLIDE_BESIDE || x > group.right + SLIDE_BESIDE || y < group.top - SLIDE_BESIDE || y > group.bottom + SLIDE_BESIDE;
  const near = all.reduce((best, one) => (!best || one.away < best.away ? one : best), null);
  slide.all = all;
  slide.under = beside || near.key.disabled ? null : near.key;
  if (near) {
    const row = all.filter((one) => Math.abs(one.y - near.y) < 4).map((one) => one.x);
    slide.to = [slideStill() ? near.x : Math.min(Math.max(x, Math.min(...row)), Math.max(...row)), near.y];
  }
  slideGlass.classList.toggle("is-there", Boolean(slide.under));
}

function slideStep(slide, now = performance.now()) {
  if (!slide.group.isConnected) return slideEnd();
  const still = slideStill(), share = still ? 1 : 1 - Math.exp(-(now - slide.when) / SLIDE_LAG);
  slide.when = now;
  const [x, y] = slide.at, by = (slide.to[0] - x) * share;
  slide.at = [x + by, y + (slide.to[1] - y) * share];
  // It is a little longer while it is fast.
  const longer = still ? 0 : Math.min(0.12, Math.abs(by) / 90);
  slideGlass.style.transform = `translate(${slide.at[0]}px, ${slide.at[1]}px) translate(-50%, -50%) scale(${1 + longer}, ${1 - longer / 2})`;
  slideLight(slide, still);
  slide.frame = requestAnimationFrame((now) => slideStep(slide, now));
}

// How much of the light each key has: all of it under the middle of the glass, none a key further.
function slideLight({ all, at, under }, still) {
  for (const { key, x, y } of all) {
    const wide = Math.max(key.offsetWidth, 1), near = still ? Number(key === under) : under && Math.abs(y - at[1]) < key.offsetHeight ? Math.max(0, 1 - Math.abs(x - at[0]) / wide) : 0;
    key.style.setProperty("--near", key.disabled ? 0 : near.toFixed(3));
  }
}

// The glass rests on the key until the group says that it is on, so that its own light does not fly there from the last one.
let slideDrop = null;
function slideLand({ group, frame, all, stays }, key) {
  cancelAnimationFrame(frame);
  const goes = () => {
    slideDrop = null;
    clearTimeout(late);
    clearInterval(looks);
    slideGlass.classList.remove("is-there", "lands");
    group.classList.remove("is-slid");
    for (const one of all) one.key.style.removeProperty("--near");
  };
  if (key?.isConnected && group.isConnected) {
    const { left, right, top, bottom } = key.getBoundingClientRect();
    slideGlass.classList.add("lands");
    slideGlass.style.transform = `translate(${(left + right) / 2}px, ${(top + bottom) / 2}px) translate(-50%, -50%)`;
    for (const one of all) one.key.style.setProperty("--near", Number(one.key === key));
  }
  const since = performance.now();
  const late = setTimeout(goes, !key ? 0 : stays ? 3 * SLIDE_LANDS : SLIDE_LANDS);
  const looks = setInterval(() => {
    if (!group.isConnected || !key?.isConnected || (stays && slideIsOn(key) && performance.now() - since >= SLIDE_LANDS)) goes();
  }, 30);
  slideDrop = goes;
}

// It is over. `key` is what is pressed, if anything. With `held`, the pointer is still down: when it comes up that is no click.
function slideEnd(key = null, held = false) {
  const slide = sliding;
  sliding = held && slide?.goes ? { ...slide, over: true } : null;
  if (!slide || slide.over) return;
  clearTimeout(slide.hold);
  if (!slide.goes) return;
  document.documentElement.classList.remove("is-sliding");
  if (key && !(slide.stays && slideIsOn(key))) {
    key.focus({ preventScroll: true });
    key.click();
  }
  slideLand(slide, key);
}

if (refreshOn) {
  document.addEventListener("pointerdown", (event) => {
    slideSpent = 0;
    slideEnd();
    if (event.button || !event.isPrimary || event.ctrlKey) return;
    for (const [groups, keys, stays] of SLIDE_GROUPS) {
      const first = event.target.closest?.(keys), group = first?.closest(groups);
      if (!group) continue;
      const slide = { group, keys, stays, first, from: [event.clientX, event.clientY], pointer: [event.clientX, event.clientY], id: event.pointerId };
      slide.hold = setTimeout(() => sliding === slide && slideStart(slide), SLIDE_HOLD);
      sliding = slide;
      return;
    }
  }, true);
  addEventListener("pointermove", (event) => {
    if (!sliding || sliding.over || event.pointerId !== sliding.id) return;
    // The button was let go where the window did not hear of it.
    if (event.pointerType === "mouse" && !event.buttons) return slideEnd();
    const to = [event.clientX, event.clientY], by = to.map((one, n) => Math.abs(one - sliding.from[n]));
    sliding.pointer = to;
    if (Math.max(...by) > SLIDE_FROM) sliding.wanders = true;
    if (!sliding.goes) {
      if (by[0] > SLIDE_FROM && by[0] > by[1]) slideStart(sliding);
      return;
    }
    slideTo(sliding, to);
  });
  addEventListener("pointerup", (event) => {
    if (!sliding || event.pointerId !== sliding.id) return;
    const { goes, wanders, over, under, first } = sliding;
    // A key that was only held is a click like any other, which comes by itself.
    if (!over && (!goes || !wanders)) {
      if (goes) slideLand(sliding, first);
      document.documentElement.classList.remove("is-sliding");
      clearTimeout(sliding.hold);
      sliding = null;
      return;
    }
    slideSpent = performance.now() + 60;
    slideEnd(over ? null : under);
  });
  addEventListener("click", (event) => {
    if (!event.isTrusted || performance.now() > slideSpent) return;
    event.stopPropagation();
    event.preventDefault();
  }, true);
  addEventListener("pointercancel", () => slideEnd());
  addEventListener("blur", () => slideEnd(null, true));
  addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !sliding?.goes || sliding.over) return;
    event.stopImmediatePropagation();
    event.preventDefault();
    slideEnd(null, true);
  }, true);
  // A finger that rests on a key asks for the menu of the web view, and a picture in a key would be dragged off.
  for (const kind of ["contextmenu", "dragstart"]) addEventListener(kind, (event) => sliding && event.preventDefault(), true);
}
