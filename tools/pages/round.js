// What is round in the new look is round all the way: no box left square, no square ground behind a round box or in it, no
// square frame round one, and no line that curls up at its ends (Joey, Dec 30, 2026: "Two different greys are overlapping?", "These borders are
// also still being drawn"). Asked of every picture that is taken with the new look on (show.js).
"use strict";

module.exports = () => {
  const found = new Set(), all = new Map();
  const num = (value) => parseFloat(value) || 0;
  const seen = (colour) => {
    const parts = /rgba?\(([^)]+)\)/.exec(colour)?.[1].split(/[ ,/]+/);
    return parts ? (parts.length > 3 ? num(parts[3]) : 1) > 0.03 : colour.startsWith("color(");
  };
  const named = (el) => `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : ""}${[...el.classList].slice(0, 3).map((name) => `.${name}`).join("")}`;
  for (const el of document.querySelectorAll("body *")) {
    if (el instanceof SVGElement || !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    const style = getComputedStyle(el), box = el.getBoundingClientRect();
    all.set(el, {
      style, box,
      round: Math.min(num(style.borderTopLeftRadius), box.width / 2, box.height / 2),
      filled: seen(style.backgroundColor) || style.backgroundImage !== "none" || ["IMG", "CANVAS", "VIDEO"].includes(el.tagName),
      sides: ["Top", "Right", "Bottom", "Left"].filter((side) => num(style[`border${side}Width`]) && seen(style[`border${side}Color`])),
    });
  }
  for (const [el, { style, box, round, filled, sides }] of all) {
    if (box.bottom < 0 || box.top > innerHeight) continue;
    // A box of its own, with a line all the way round it, was left out of the look. What a release's screen draws keeps its shapes.
    if (!el.closest(".news-drawing") && round < 3 && sides.length === 4 && box.width >= 24 && box.height >= 24) found.add(`${named(el)} is a square box`);
    if (round < 3) continue;
    if (sides.length % 4 && style.borderImageSource === "none") found.add(`the line of ${named(el)} curls up`);
    if (round < 5 || box.width < 24 || box.height < 24) continue;
    if (!filled && !sides.length) continue;
    // Behind it, and hugging it.
    for (let behind = el.parentElement; behind !== document.body && all.has(behind); behind = behind.parentElement) {
      const its = all.get(behind), out = [box.left - its.box.left, box.top - its.box.top, its.box.right - box.right, its.box.bottom - box.bottom];
      if (Math.max(...out) > 40) break;
      if ((its.filled || its.sides.length > 1) && its.round < round - 3 && [...behind.children].filter((one) => all.has(one)).length < 4) found.add(`${named(behind)} is square behind ${named(el)}`);
    }
    if (style.overflowX !== "visible" || style.clipPath !== "none") continue;
    // In it, and over one of its corners.
    const by = round / 10, corners = [[box.left + by, box.top + by], [box.right - by, box.top + by], [box.left + by, box.bottom - by], [box.right - by, box.bottom - by]];
    for (const inner of el.querySelectorAll("*")) {
      const its = all.get(inner);
      if (!its?.filled || its.round > round / 2) continue;
      let { left, top, right, bottom } = its.box, cut = false;
      for (let one = inner.parentElement; one !== el; one = one.parentElement) {
        const over = all.get(one);
        if (!over || over.style.overflowX === "visible") continue;
        cut ||= over.round > round / 2;
        [left, top, right, bottom] = [Math.max(left, over.box.left), Math.max(top, over.box.top), Math.min(right, over.box.right), Math.min(bottom, over.box.bottom)];
      }
      if (!cut && corners.some(([x, y]) => x > left && x < right && y > top && y < bottom)) found.add(`${named(inner)} is square in ${named(el)}`);
    }
  }
  return [...found];
};
