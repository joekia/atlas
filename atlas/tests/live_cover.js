// Animated covers in the app (app/js/core.js, A.liveAttr and liveWatch) on a made-up page: node tests/live_cover.js app/js/core.js
// Run by tools/nas-check.sh with the node in deepcrate's image. A cover on screen swaps to the animated one only once
// that has all arrived, goes back to the still one off screen, and nothing is asked for with reduced motion or data saving.
const fs = require('fs');
const src = fs.readFileSync(process.argv[2] || 'app/js/core.js', 'utf8');
const from = src.indexOf('  const LIVE_OK ='), to = src.indexOf('\n  }\n', src.indexOf('  function liveWatch() {')) + 5;
const body = src.slice(from, to);
let bad = 0, n = 0;
const check = (name, ok, detail) => { n++; if (!ok) bad++; console.log((ok ? '  ok   ' : '  FAIL ') + name + (ok || detail === undefined ? '' : '  -> ' + JSON.stringify(detail))); };

function page({ reduced = false, saveData = false } = {}) {
  const p = { seen: [], images: [], io: null, mo: null };
  class IntersectionObserver { constructor(cb, opt) { p.io = cb; p.opt = opt; } observe(el) { p.seen.push(el); } }
  class MutationObserver { constructor(cb) { p.mo = cb; } observe() {} }
  class Image { constructor() { p.images.push(this); } removeAttribute(k) { delete this[k]; this.dropped = true; } }
  const A = { reduced };
  new Function('A', 'navigator', 'window', 'document', 'esc', 'IntersectionObserver', 'MutationObserver', 'Image', body)(
    A, { connection: saveData ? { saveData: true } : undefined }, { IntersectionObserver }, { documentElement: {} }, (s) => String(s),
    IntersectionObserver, MutationObserver, Image);
  p.attr = A.liveAttr;
  p.img = (key, width, big) => ({ nodeType: 1, dataset: { live: key }, clientWidth: width, src: 'covers/' + key + '-720.webp', isConnected: true,
    matches: () => true, closest: () => (big ? {} : null), getAttribute(k) { return this[k]; } });
  p.add = (...els) => p.mo([{ addedNodes: els }]);
  p.cross = (el, on) => p.io([{ target: el, isIntersecting: on }]);
  return p;
}

let p = page();
check('an album without an animated cover gets no mark, and nothing is watched', p.attr({ key: 'a1' }) === '' && p.attr(null) === '' && !p.io);
check('an album with one is marked with its key', p.attr({ key: 'a1', live: 1 }) === ' data-live="a1"' && !!p.io && !!p.mo);
const first = p.io; p.attr({ key: 'a2', live: 1 });
check('the page is watched once, however many covers there are', p.io === first);

const small = p.img('a1', 150, false), text = { nodeType: 3 }, box = { nodeType: 1, matches: () => false, querySelectorAll: () => [small] };
p.add(text, box);
check('a cover added to the page, even inside something else, is watched', p.seen.length === 1 && p.seen[0] === small);
p.cross(small, true);
check('on screen: the small copy is asked for, and the still cover stays while it loads',
  p.images.length === 1 && p.images[0].src === 'live/a1.webp?s=1' && small.src === 'covers/a1-720.webp', p.images.map((i) => i.src));
p.images[0].onload();
check('once it has all arrived, the cover is the animated one', small.src === 'live/a1.webp?s=1', small.src);
p.cross(small, true);
check('still on screen: nothing more is asked for', p.images.length === 1);
p.cross(small, false);
check('off screen: back to the still cover', small.src === 'covers/a1-720.webp', small.src);
p.cross(small, true); p.images[1].onload();
check('and animated again when it comes back', p.images.length === 2 && small.src === 'live/a1.webp?s=1');

const hero = p.img('a23', 300, true), heroSmall = p.img('a23', 64, true), card = p.img('a23', 300, false);
[hero, heroSmall, card].forEach((el) => p.cross(el, true));
check('the big cover on the album and Lyrics pages gets the album’s own file; a small one there, or a big one elsewhere, the small copy',
  p.images.slice(2).map((i) => i.src).join() === 'live/a23.webp,live/a23.webp?s=1,live/a23.webp?s=1', p.images.slice(2).map((i) => i.src));

const gone = p.img('a5', 150, false);
p.cross(gone, true); const im = p.images[p.images.length - 1], onload = im.onload;
p.cross(gone, false);
check('scrolled away before it arrived: the download is dropped', im.dropped && !im.src && im.onload === null);
onload && onload();
check('and a late arrival changes nothing', gone.src === 'covers/a5-720.webp', gone.src);

const none = p.img('a6', 150, false);
p.cross(none, true); p.images[p.images.length - 1].onerror();
check('no small copy yet (404): the still cover stays', none.src === 'covers/a6-720.webp');
const before = p.images.length;
p.cross(none, false); p.cross(none, true);
check('and it is asked for again the next time the cover comes on screen', p.images.length === before + 1);

const left = p.img('a7', 150, false);
p.cross(left, true); left.isConnected = false; p.images[p.images.length - 1].onload();
check('a cover that left the page while loading is not touched', left.src === 'covers/a7-720.webp');

p = page({ reduced: true });
check('with reduced motion nothing is marked or watched', p.attr({ key: 'a1', live: 1 }) === '' && !p.io);
p = page({ saveData: true });
check('nor when the browser asks to save data', p.attr({ key: 'a1', live: 1 }) === '' && !p.io);

console.log('  node ' + process.version + ': animated covers, ' + (n - bad) + ' of ' + n + ' checks passed');
process.exit(bad ? 1 : 0);
