'use strict';

/* What a picture of the map looks like: the songs, and the instrument that is laid over them.

   The songs are round dots in their album's colour. When the map moves each draws a streak behind it, as
   under a slow shutter; at rest it is a plain dot. Over them lies a thin frame with a year scale and a bearing
   scale, a boxed tag for the followed song, a crosshair with read-outs under the pointer, a small glass that
   spreads a crowd of songs apart, and a song that is pressed and held is lifted with its cover. The ground
   under the songs (orbit-ground.js) and the grain on it (orbit-grain.js) are files of their own; this one
   says what happens in a picture and in which order, and calls them.

   The map (orbit-map.js) calls a look at fixed places: `start` and `end` when the map comes onto the page and
   leaves it, `room` when the page has been measured, and in every picture `field` (move the songs), `ground`
   (draw the layers under the top canvas) and `draw` (the top canvas). It reads `pick`, `reach` and `drift`.

   OrbitLook() gives the look of one map. */
const OrbitLook = (() => {
  const { TAU, clamp, clamp01, smooth, easeIO, easeOut, lerp, INK, MONO } = OrbitMap.util;
  const { CHROME, SECONDS } = OrbitGrain;
  const PI = Math.PI;
  const mix3 = (p, q, t) => [0, 1, 2].map(k => p[k] + (q[k] - p[k]) * t);
  // A colour of OKLab (colours.js) as the screen has it: red, green and blue up to 255.
  const labRgb = (level, a, b) => labDots(level, a, b).map(lit => { const x = clamp01(lit); return Math.round(255 * (x <= 0.0031308 ? x * 12.92 : 1.055 * x ** (1 / 2.4) - 0.055)); });

  /* ---- The numbers, in one place. Lengths are page dots. ---- */
  const TAIL = 18, TAIL_SLOW = 26;  // a tail's greatest length, and the speed at which it has two thirds of it
  const QUIET = 0.7, LEAN = 0.2;    // how much of its colour a song wears, and how far it leans to bone white
  // No song is drawn fainter than this (a little less from far away, where the grain is fainter too). With the
  // grain's own ceiling (CALM in orbit-grain.js) it keeps every song brighter than any grain.
  const LEAST = .64;
  const LOUPE = 130;                 // the reticle's side, page dots
  const CELLS = 4;                   // the small square under the glass that is taken apart: this many cells each way from its middle
  const DWELL = .5, TOUCH = 5;      // how long the hand rests before the glass is laid; how near two songs are that touch, page dots
  const EDGE = 10;                   // beside the count's plates the songs go out over this many dots (see `shade`)
  const RULE = 282;                  // the hairline under the count's number is this long (as in the css)
  // The followed song's label hangs to the right of its song and over it. Right of the first line (counted from
  // the map's right edge) it hangs to the left, above the second line under it (`followed` in orbit-map.js).
  // The first is where the widest label (300), its leader (69) and the frame's margin (64) still fit.
  const TAG_X = 436, TAG_Y = 170;
  // The point about which the sound map is made smaller where the frame is too low for it (see `fit`): this
  // far from the map's right edge, and at the height of the label's second line.
  const FIT_X = 360;
  const LEVEL = .5;                  // the frame's floor lies at least this far under the sound map's middle, in radii of the map (see `fit`)
  // every step of the fine grid round a cell, the nearest first: a song whose cell is taken looks along this
  const ROUND = [];
  for (let b = -2 * CELLS; b <= 2 * CELLS; b++) for (let a = -2 * CELLS; a <= 2 * CELLS; a++) if (a || b) ROUND.push([a, b, a * a + b * b]);
  ROUND.sort((p, q) => p[2] - q[2]);
  // One round dot. One too small for the screen to show as round is a square of the same size: it looks the
  // same and is quicker.
  function head(c, x, y, r, dpr) {
    if (r * dpr < 1.45) c.fillRect(x - r * 0.886, y - r * 0.886, r * 1.772, r * 1.772);
    else { c.beginPath(); c.arc(x, y, r, 0, TAU); c.fill(); }
  }

  return () => {
    const ground = OrbitGround(), grain = OrbitGrain();
    let env = null;
    let ran = false;                  // field has run for this picture (with less motion it never does)
    /* What the songs keep between pictures (filled in `start`). */
    const kept = { tx: null, ty: null, lx: null, ly: null, seen: false, tails: false,
      tones: null, quiet: null, sort: null, loud: null, lights: null, styles: new Map(), key: null, idx: null, ord: null, bright: null, counts: null, table: null, fine: .62, pale: .2 };

    // No song is fainter than LEAST.
    function floorSongs(f) {
      const { pa, N } = f, low = LEAST * lerp(1, .85, f.far);
      for (let i = 0; i < N; i++) if (pa[i] > 0 && pa[i] < low) pa[i] = low;
    }

    /* How the songs are drawn in this picture. From far away they are finer and nearer to one colour. `table`
       holds their colours as they are now: `of` gives the colour of a sort (twice its number, and one more for
       the much played, who wear it in full). */
    function palette(f) {
      const pale = kept.pale = Math.round(lerp(LEAN, 0.45, f.far) * 20) / 20;
      kept.fine = lerp(0.62, 0.5, f.far);
      if (!kept.styles.has(pale)) kept.styles.set(pale, { rgb: [], css: [] });
      const table = kept.table = kept.styles.get(pale);
      table.of ||= q => table.rgb[q] ||= mix3(q & 1 ? kept.tones[q >> 1] : kept.quiet[q >> 1], INK, q & 1 ? pale * 0.4 : pale).map(Math.round);
    }
    /* The tails. A song that has moved since the last picture has a tail back along its way, longer the faster
       it goes and never longer than TAIL. It grows and goes softly, so that music that stops leaves no cut. From
       far away there are none. That is the map's own motion: turning, zooming, changing between Rings, Genres and
       the year order, the music's drift, and the songs' way home in the opening. A song that the glass has set
       apart or the hand holds (`apart`) has none, nor one that has only just come onto the map. */
    function trail(f, dt, apart) {
      const { N, px, py, pa } = f, { tx, ty, lx, ly } = kept;
      if (!kept.seen || !(dt > 0)) { lx.set(px); ly.set(py); kept.seen = true; return kept.tails; }
      const most = TAIL * (1 - smooth(0.15, 0.6, f.far)), k = 1 - Math.exp(-dt / 0.085);
      let any = false;
      for (let i = 0; i < N; i++) {
        const dx = px[i] - lx[i], dy = py[i] - ly[i], was = lx[i];
        lx[i] = px[i]; ly[i] = py[i];
        let gx = 0, gy = 0;
        if (pa[i] > 0.2 && (dx || dy) && most && was > -90 && !apart[i]) {
          const way = Math.hypot(dx, dy), long = most * (1 - Math.exp(-way / dt / TAIL_SLOW)) / way;
          gx = -dx * long; gy = -dy * long;
        } else if (!tx[i] && !ty[i]) continue;
        const X = tx[i] + (gx - tx[i]) * k, Y = ty[i] + (gy - ty[i]) * k;
        if (Math.abs(X) + Math.abs(Y) < 0.3 && !gx && !gy) tx[i] = ty[i] = 0;
        else { tx[i] = X; ty[i] = Y; any = true; }
      }
      kept.tails = any;
      return any;
    }
    /* The songs. Round; each in its album's colour, size and brightness by plays. Sorted by colour and brightness,
       so that the colour is set once for each sort. Under the dots: the soft
       light of the most played (not from far away), and the tails of those that move. */
    function dots(f, c) {
      const { N, px, py, pa, ps, heat, W, H, far, star } = f, { key, idx, ord, bright, tx, ty, sort, loud, fine, table } = kept, LEV = 5, KM = kept.tones.length * 2 * LEV;
      const counts = kept.counts.fill(0);
      let n = 0;
      for (let i = 0; i < N; i++) {
        const a = pa[i];
        if (a < 0.03) continue;
        const X = px[i], Y = py[i];
        if (X < -24 || Y < -24 || X > W + 24 || Y > H + 24) continue;
        bright[n] = a;
        const k = (sort[i] * 2 + (loud[i] || i === star)) * LEV + Math.max(0, Math.min(LEV - 1, Math.round(a * LEV) - 1));
        key[n] = k; idx[n] = i; counts[k + 1]++; n++;
      }
      for (let k = 1; k <= KM; k++) counts[k] += counts[k - 1];
      for (let j = 0; j < n; j++) ord[counts[key[j]]++] = j;
      const style = k => table.css[k] ||= `rgba(${table.of(Math.floor(k / LEV)).join(",")},${(k % LEV + 1) / LEV})`;
      // from far away no song has a light of its own (and in the opening the lights come on last)
      const lit = (1 - smooth(0.05, 0.4, far)) * smooth(0.8, 1, f.intro);
      if (lit > 0.02) {
        const lights = kept.lights, S0 = lights.cell;
        for (let j = 0; j < n; j++) {
          const i = idx[j], h = heat[i];
          if (h < 0.56) continue;
          const r = ps[i] * fine * 2.7 + 2.5, t = sort[i];
          c.globalAlpha = lit * bright[j] * smooth(0.54, 0.8, h);
          c.drawImage(lights.canvas, (t % 20) * S0, Math.floor(t / 20) * S0, S0, S0, px[i] - r, py[i] - r, 2 * r, 2 * r);
        }
        c.globalAlpha = 1;
      }
      // The tails first, under all the heads: a narrow bow from each head back along its way. One colour in one go.
      if (kept.tails) {
        c.globalAlpha = 0.36;
        for (let a = 0; a < n;) {
          const colour = Math.floor(key[ord[a]] / LEV);
          let b = a, some = false;
          c.beginPath();
          for (; b < n && Math.floor(key[ord[b]] / LEV) === colour; b++) {
            const i = idx[ord[b]], X = tx[i], Y = ty[i], long = Math.hypot(X, Y);
            if (long < 2) continue;   // (shorter, it is hidden behind its own head)
            const r = Math.max(0.6, ps[i] * fine) * 0.92 / long, nx = -Y * r, ny = X * r;
            c.moveTo(px[i] + nx, py[i] + ny); c.lineTo(px[i] + X, py[i] + Y); c.lineTo(px[i] - nx, py[i] - ny);
            some = true;
          }
          if (some) { c.fillStyle = style(colour * LEV + LEV - 1); c.fill(); }
          a = b;
        }
        c.globalAlpha = 1;
      }
      // The heads, one by one (many in one go cost the browser more, spread over the window as they are).
      for (let a = 0; a < n;) {
        const k = key[ord[a]];
        c.fillStyle = style(k);
        for (; a < n && key[ord[a]] === k; a++) { const i = idx[ord[a]]; head(c, px[i], py[i], Math.max(0.6, ps[i] * fine), f.dpr); }
      }
    }

    /* The first tails a browser fills cost it far more than any after them: it makes ready for that kind of
       drawing once. In the opening the first songs with tails come a few pictures in, and the opening stood
       still for a moment there. So a few tails are filled before the opening's clock starts (f.intro is 0
       until then: see `open` in orbits.js), and wiped off again in the same picture. Nothing else is on this
       canvas yet, so the work is done and nothing of it is ever seen. */
    function rehearse(f, c) {
      const x = f.W / 2, y = f.H / 2;
      c.globalAlpha = 0.36;
      c.fillStyle = "rgba(232,231,226,1)";
      c.beginPath();
      for (let k = 0; k < 6; k++) { c.moveTo(x + 9 * k + 1, y - 1); c.lineTo(x + 9 * k + 14, y + 6); c.lineTo(x + 9 * k - 1, y + 1); }
      c.fill();
      c.globalAlpha = 1;
      c.clearRect(x - 4, y - 4, 70, 14);
    }

    const look = {
      // How long the opening takes, and from which share of it the header, the bar and the map's own words come in.
      seconds: SECONDS, chromeFrom: CHROME,
      // How near the pointer has to be to a song to be on it, and how far out the followed song's bracket is.
      pick: 9, reach: 9,
      // The lines at which the followed song's label changes sides.
      sides: [TAG_X, TAG_Y],
      // How many points the grain's last picture was made of (the page writes down how fast the map drew: `clocked` in orbits.js).
      get grains() { return grain.sent; },
      // How much the music turns the map: none while the glass lies on it (see `lens`).
      drift: 1,
      // The followed song's cover as colours.js gives it: `of` the song, `dots` once they have come (see `cover`).
      art: { of: -1, dots: null },
      // Is the map over the whole window, without the frame and its scales? The page says so before it measures (see `room`).
      whole: false,
      // The pictures of covers that held songs have shown, by the cover's id (see `picture`).
      pictures: new Map(),

      start(f) {
        const N = f.N, F = () => new Float32Array(N);
        env = f.env;
        /* The layers, from the bottom: the ground, then the grain, which is clear where no grain is. Each has
           its own way without WebGL2. */
        ground.start(f);
        grain.start(f);
        // each song's tail, and where it was in the last picture
        kept.tx = F(); kept.ty = F(); kept.lx = F(); kept.ly = F();
        kept.seen = kept.tails = false;
        // The songs' colours: each album's own, none of them too dark to be seen on a dark ground. Colours that the
        // eye cannot tell apart on a dot this small are one sort, so that fewer sorts have to be drawn. `sort` is
        // each song's.
        const sorts = [], sortOf = f.tones.map(rgb => {
          const [l, a, b] = oklab(...rgb), lab = [Math.max(l, 0.66), a, b];
          const like = sorts.findIndex(one => Math.hypot(one[0] - lab[0], one[1] - lab[1], one[2] - lab[2]) < 0.028);
          return like < 0 ? sorts.push(lab) - 1 : like;
        });
        // Thousands of small dots in hundreds of strong colours are confetti. So most songs wear their colour
        // a little quieter, and leaning to bone white (see `palette`); the much played wear it in full.
        kept.tones = sorts.map(lab => labRgb(...lab));
        kept.quiet = sorts.map(([l, a, b]) => labRgb(l, a * QUIET, b * QUIET));
        kept.sort = Uint16Array.from(f.tone, t => sortOf[t]);
        kept.loud = Uint8Array.from(f.heat, h => h >= 0.56);
        kept.styles.clear();
        // the soft light of a much played song, one for each colour, drawn once
        const side = 48, sheet = document.createElement("canvas"), pen = sheet.getContext("2d");
        sheet.width = 20 * side; sheet.height = Math.ceil(kept.tones.length / 20) * side;
        kept.tones.forEach((rgb, t) => {
          const x = (t % 20 + 0.5) * side, y = (Math.floor(t / 20) + 0.5) * side, g = pen.createRadialGradient(x, y, 0, x, y, side / 2);
          for (const [at, a] of [[0, 0.5], [0.2, 0.3], [0.45, 0.12], [0.7, 0.035], [1, 0]]) g.addColorStop(at, `rgba(${rgb.join(",")},${a})`);
          pen.fillStyle = g; pen.fillRect(x - side / 2, y - side / 2, side, side);
        });
        kept.lights = { canvas: sheet, cell: side };
        kept.key = new Int32Array(N); kept.idx = new Int32Array(N); kept.ord = new Int32Array(N); kept.bright = F(); kept.counts = new Int32Array(kept.tones.length * 10 + 1);

        // The glass: how far each song stands from its home now (ox, oy) and where it is going (tx, ty).
        this.ox = F(); this.oy = F(); this.tx = F(); this.ty = F();
        this.live = new Int32Array(N); this.on = new Uint8Array(N); this.inLens = new Uint8Array(N); this.nLive = 0;
        // The glass while it lies on the map: the songs under it and where each stands, from its middle (ux, uy).
        this.inSong = new Int32Array(N); this.ux = F(); this.uy = F(); this.nIn = 0;
        this.under = new Int32Array(N); this.spill = new Int32Array(N);                       // (setDown's own lists)
        this.cells = new Int32Array((2 * CELLS + 1) ** 2); this.resid = new Float32Array(this.cells.length);
        this.set = false; this.C = [0, 0]; this.zone = [1, 2]; this.mid = -1; this.ref = -1; this.off = [0, 0]; this.grid = 8;
        this.laid = -9; this.laidAt = [0, 0];              // when it was laid, and where the pointer was then
        this.seen = 0; this.k = 0;                         // how far the reticle is out; how far the glass is laid down
        this.glass = [0, 0]; this.at = [0, 0];             // the reticle's middle; the point of the map the pointer is on
        this.restAt = null; this.restFor = 0; this.tried = false; this.starWas = -1; this.turnsFrom = 0; this.turnsUntil = 0;
        this.read = this.at;                               // the point the scales and read-outs are read at (see `draw`)
        this.countKey = null; this.count = { list: [], box: null };     // the count's plates (see `plates`)
        this.tagBox = null; this.tagOf = -1; this.cutTo = "";   // the followed song's label as it is drawn (see `label`)
        this.small = 0; this.sky = this.shrunk = null;     // how much smaller the sound map is drawn (0: not known yet), its camera then, and what was done to every song's home (see `fit`)
        this.heldI = -1; this.grab = [0, 0];                // the song that is held, and where it was taken hold of
        this.up = -1; this.lift = 0;                        // the song whose cover is out, and how far out it is
        this.row = null;                                   // the row the top scale is read along (null: no scales now)
        this.drift = 1;
        this.quick = false;
        this.last = -9;                                    // when the last picture was drawn (see `ground`)
        this.stage = f.top.parentElement;                  // the map's element, which holds the page's own words
        this.countEl = this.stage.querySelector(".orbit-count"); this.tagEl = this.stage.querySelector(".orbit-song");
        if (!this.box) this.box = [52, 96, 1388, 804];     // (until the page has said where its words are: `room`)
      },
      end() {
        grain.end();
        ground.end();
        this.tagEl.style.clipPath = ""; this.tagEl.style.removeProperty("--artist");
      },

      /* The frame (left, top, right, bottom, page dots): in from the map's sides, clear of the header, and ending
         above the buttons, which stand under it like a legend. The followed song's tag keeps inside it
         (room.left, room.right). The map's size is measured here, not read from `f`: this is called before
         the map knows a new size.
         Over the whole window (`whole`) the frame and its two scales lie just outside it. What went by the frame goes by what
         the header and the buttons leave free (`inside`) then: the label's place, and where the year, the bearing and the
         names are read. The sound map is as large as with the frame (`ends`: where that ended). */
      room(f, room) {
        const W = this.stage.clientWidth, H = this.stage.clientHeight, { ceiling, floor } = room;
        const side = Math.max(52, Math.round(W * .036)), top = room.bare ? 38 : ceiling + 14;
        this.box = [side, top, W - side, Math.max(top + 94, room.bare ? H - 38 : floor + 2)];
        this.ends = this.box[3]; this.inside = null;
        room.ceiling = top + 8; room.floor = this.box[3] - 8;
        room.left = side + 12; room.right = W - side - 12;
        if (this.whole) {
          const sky = room.bare ? 64 : ceiling;
          this.box = [-1, -1, W + 1, H + 1]; this.inside = [48, sky + 24, W, floor];
          Object.assign(room, { ceiling: sky, floor, left: 12, right: W - 12 });
        }
        // the page was measured anew: so are the count's plates and the label's words (their face may have come)
        this.countKey = null; this.tagOf = -1;
      },
      /* The count's dark plates (each left, top, right, bottom, page dots) and the box round all of them (null: no
         count on the page now). They are the page's own, so they are measured there: anew when the window or the
         count's words have changed. The number and SONGS share the first plate; each small line has its own;
         the last one is the strip between the number and the lines. */
      plates(f) {
        const el = this.countEl, key = `${f.W}|${f.H}|${!!f.room?.bare}|${el.textContent}`;
        if (key === this.countKey) return this.count;
        this.countKey = key;
        const list = [];
        if (el.offsetParent !== null) {
          const stage = f.top.getBoundingClientRect(), [number, noun, ...lines] = [...el.children].map(part => part.getBoundingClientRect());
          const first = { left: Math.min(number.left, noun.left), top: Math.min(number.top, noun.top), right: Math.max(number.right, noun.right), bottom: Math.max(number.bottom, noun.bottom) };
          for (const r of [first, ...lines]) if (r.right > r.left && r.bottom > r.top) list.push([r.left - stage.left, r.top - stage.top, r.right - stage.left, r.bottom - stage.top]);
          // (the slit between the number and the small lines, with the hairline in it, belongs to the count too:
          // a song there stood between its words)
          const line = lines[0];
          if (line && line.top > first.bottom) list.push([Math.min(first.left, line.left) - stage.left, first.bottom - stage.top, Math.max(first.right, line.left + 5 + RULE) - stage.left, line.top - stage.top]);
        }
        const most = (k, pick) => pick(...list.map(r => r[k]));
        return this.count = { list, box: list.length ? [most(0, Math.min), most(1, Math.min), most(2, Math.max), most(3, Math.max)] : null };
      },
      // Is this place under one of the count's plates (or within `m` dots of one)?
      onCount(x, y, m = 0) {
        const { list, box } = this.count;
        if (!box || x < box[0] - m || x >= box[2] + m || y < box[1] - m || y >= box[3] + m) return false;
        for (const r of list) if (x >= r[0] - m && x < r[2] + m && y >= r[1] - m && y < r[3] + m) return true;
        return false;
      },
      /* The sound map is laid out by the map's camera for the whole window. The frame is smaller than the
         window, by the header above it and by the buttons and the player bar under it, and those are as high
         in a small window as in a large one. So in a small window the frame cut off the foot of the sound map,
         and often the followed song with it. Here the sound map is drawn smaller where the frame is too low
         for it: by so much that the frame's floor lies half the map's radius under the map's middle (LEVEL),
         which is where it lies in a window of 1440 by 900 (there this changes next to nothing).
         It is done to every song's home, before anything else of the look reads one: so what is drawn, what is
         pointed at, and what the ground, the glass and the tag work with are one thing. The grain is given the
         same camera (`numbers`). And it is done as a camera would do it. The map is made smaller about one
         point of its own, which goes with the map's middle and with the zoom: that keeps the wheel's zoom on
         the song under the pointer, as orbit-map.js means it. At home that point lies FIT_X from the map's
         right edge and TAG_Y from its top. The map is told what was done (`shrunk`): it works out where a
         song that has just been followed will come to rest, to hang the label on the right side of it.
         On the way between the sound map and the rings it goes over into nothing, with the songs. Gives true
         while the size is still changing (the header and the bar were hidden or shown: the frame is another). */
      fit(f) {
        const { W, H, N, hx, hy, px, py } = f, z = f.zoom, RG0 = f.RG / z, y1 = this.whole ? this.ends : this.box[3];
        const to = clamp((y1 - TAG_Y) / (H / 2 + LEVEL * RG0 - TAG_Y), .7, 1), w = 1 - f.mE;
        // (it changes size softly, where that is seen: in the sound map, after the opening, with motion allowed)
        const eases = w > 0 && this.small > 0 && !f.still && f.intro >= 1 && Math.abs(to - this.small) > .0005;
        this.small = eases ? this.small + (to - this.small) * (1 - Math.exp(-f.dt * 10)) : to;
        const k = this.small;
        this.sky = this.shrunk = null;
        if (!(w > 0) || k >= 1) return eases;
        const [cx, cy] = f.centre.sky, ax = cx + z * (W / 2 - Math.min(FIT_X, W * .6)), ay = cy + z * (TAG_Y - H / 2);
        this.sky = [ax + (cx - ax) * k, ay + (cy - ay) * k, k];
        const by = 1 - w * (1 - k);
        this.shrunk = [ax, ay, by];
        for (let i = 0; i < N; i++) {
          if (hx[i] === -99 && hy[i] === -99) continue;      // (not on the map at all: orbit-map.js's own sign)
          hx[i] = px[i] = ax + (hx[i] - ax) * by; hy[i] = py[i] = ay + (hy[i] - ay) * by;
        }
        return eases;
      },
      /* A song whose home is outside the frame is not on the map: not drawn, not counted for the ground, not picked. */
      trim(f) {
        const [x0, y0, x1, y1] = this.box, { N, hx, hy, pa } = f;
        this.plates(f);
        for (let i = 0; i < N; i++) {
          const x = hx[i], y = hy[i];
          if (x < x0 || x >= x1 || y < y0 || y >= y1) pa[i] = 0;
        }
      },
      /* Nor is a song whose home lies under the count's plates, where it could not be seen and would still be
         pointed at. Beside the plates the songs go out softly, over EDGE dots: the music turns the map, and a
         song that comes up to a plate is gone when it gets there, not cut in half at the plate's edge. So no
         song stands right against the count's words either. (This comes after floorSongs: here alone a song
         may be fainter than the floor. The followed song is left: its tag hangs on it, and the map keeps that
         clear of the count.) */
      shade(f) {
        const { list, box } = this.count;
        if (!box) return;
        const { N, hx, hy, pa, star } = f, kx0 = box[0] - EDGE, ky0 = box[1] - EDGE, kx1 = box[2] + EDGE, ky1 = box[3] + EDGE;
        for (let i = 0; i < N; i++) {
          const x = hx[i], y = hy[i];
          if (x < kx0 || x >= kx1 || y < ky0 || y >= ky1 || !pa[i] || i === star) continue;
          let d = EDGE;
          for (const r of list) d = Math.min(d, Math.hypot(Math.max(r[0] - x, 0, x - r[2]), Math.max(r[1] - y, 0, y - r[3])));
          if (d < EDGE) pa[i] *= smooth(0, EDGE, d);
        }
      },

      /* The followed song's cover as dots, for the ground and for the opening's light: null until colours.js
         has it, and for a song with no cover or one that cannot be read now (offline). It is asked for once
         for each song followed, and another picture is asked for when it comes. */
      cover(f) {
        const s = f.star;
        if (this.art.of !== s) {
          const art = this.art = { of: s, dots: null }, id = f.tracks[s].song.cover;
          if (id) coverColours([id]).then(got => {
            if (this.art !== art || !got.dots) return;
            art.dots = got.dots;
            f.ask?.();
          }).catch(why => note(`map: the followed song's cover could not be read. ${why}`));
        }
        return this.art.dots;
      },

      /* ---- Every picture: what moves. Gives true while anything of the look's own is still on its way. */
      field(f) {
        ran = true;
        palette(f);
        const fits = this.fit(f), dots = this.cover(f);
        this.trim(f);
        floorSongs(f);
        this.shade(f);
        const opens = f.intro < 1;
        // (in the opening: where the songs are is told to the ground now, before they are moved)
        if (opens) { grain.ready(f, dots); ground.fog(f, ground.homes(f, this.box), 0); }
        let busy = grain.tick(f) || fits;
        if (grain.growing) busy = true;                     // more grain is to come with the next pictures
        if (opens) grain.ride(f);
        else { busy = this.lens(f) || busy; this.grown(f); }
        busy = trail(f, f.dt, this.on) || busy;
        busy = ground.clocks(f, f.dt, dots) || busy;
        return busy;
      },
      // Under the glass a song stands on a cell of its own and is drawn larger, never wider than the cell. A held
      // song is larger too.
      grown(f) {
        const { ps, hand } = f, { live, inLens } = this, g = this.grid, fine = kept.fine;
        for (let n = 0; n < this.nLive; n++) { const i = live[n]; if (inLens[i]) ps[i] = clamp(ps[i] * fine + 1, g / 4, (g - 2) / 2) / fine; }
        if (hand.held >= 0) ps[hand.held] = Math.max(ps[hand.held], 2.5 / fine);
      },

      /* The loupe. While the hand travels, the reticle goes with the pointer and every song stays at home. Only
         when the hand has come to rest on a crowd, and stayed there, is the glass laid down on the map (setDown).
         There it stays: the pointer moves freely over what it shows. It is taken up when the pointer leaves it,
         and at once when the hand was only passing and moves on just after it was laid. */
      lens(f) {
        const { hx, hy, px, py, hand } = f, { ox, oy, tx, ty, live, on, inLens } = this, held = hand.held, R = LOUPE / 2;
        const add = i => { if (!on[i]) { on[i] = 1; live[this.nLive++] = i; } };
        // A held song (orbit-map.js says which) keeps as far from the pointer as it was when it was taken. Let go, it steps home.
        if (held !== this.heldI) {
          if (this.heldI >= 0) tx[this.heldI] = ty[this.heldI] = 0;
          if (held >= 0) { this.grab = [hx[held] + ox[held] - hand.x, hy[held] + oy[held] - hand.y]; this.up = held; }
          this.heldI = held;
        }
        this.lift = clamp01(this.lift + (held >= 0 ? f.dt : -f.dt) / .12);
        /* Is the map itself on the move? The camera, a change of view, or the turn to another followed song
           (`turns`: the map swings round for 1.4 s at the most). In the first 0.3 s of that turn a
           second click may still come, which is about the same song (two quick clicks name its album): a glass
           that lies on the map stays down until then (`twice`), so that the song is still under the pointer. */
        if (f.star !== this.starWas) { if (this.starWas >= 0) { this.turnsFrom = env.now + .3; this.turnsUntil = env.now + 1.45; } this.starWas = f.star; }
        const turns = env.now < this.turnsUntil, shaping = f.dragging || f.gliding || f.morph % 1 !== 0 || f.order % 1 !== 0;
        const [x0, y0, x1, y1] = this.box, over = hand.in && hand.x >= x0 && hand.x < x1 && hand.y >= y0 && hand.y < y1;
        const lensOn = over && !turns && !shaping && held < 0, speed = Math.hypot(hand.vx, hand.vy);
        const twice = this.set && over && !shaping && held < 0 && env.now < this.turnsFrom;
        // for how long the hand has been still (a tremble of two dots does not count as a move)
        if (!this.restAt || Math.hypot(hand.x - this.restAt[0], hand.y - this.restAt[1]) > 2) { this.restAt = [hand.x, hand.y]; this.restFor = 0; this.tried = false; }
        else this.restFor += f.dt;
        if (!lensOn) this.tried = false;
        this.seen = clamp01(this.seen + (lensOn || twice ? f.dt : -f.dt) / .12);
        const away = Math.max(Math.abs(hand.x - this.C[0]), Math.abs(hand.y - this.C[1]));
        const passing = env.now - this.laid < .3 && Math.hypot(hand.x - this.laidAt[0], hand.y - this.laidAt[1]) > 12;
        if (this.set && (!(lensOn || twice) || away > R || passing)) this.takeUp();
        // (it is not laid down under a pressed button: what is pressed stays where it is)
        else if (!this.set && !this.tried && lensOn && !hand.down && !hand.loose && this.k === 0 && this.restFor >= DWELL && speed < 8) { this.tried = true; this.setDown(f); }
        this.k = clamp01(this.k + (this.set ? f.dt : -f.dt) / .25);
        if (this.set) this.hold(f, add);
        if (held >= 0) { ox[held] = tx[held] = hand.x + this.grab[0] - hx[held]; oy[held] = ty[held] = hand.y + this.grab[1] - hy[held]; add(held); }
        // While the glass lies on the map the music does not turn the map under it.
        const kE = easeIO(this.k), [cx, cy] = this.C, [inner, shown] = this.zone;
        this.drift = 1 - kE;
        // The reticle: on the pointer while it is carried, where it was laid down while it lies.
        this.glass = this.set ? [Math.round(lerp(hand.x, cx, kE)), Math.round(lerp(hand.y, cy, kE))] : [Math.round(hand.x), Math.round(hand.y)];
        // The point of the map the pointer is on. Under the glass that is not the pointer's own place: what is
        // seen there stands further from the middle than it lies (the sum of setDown, the other way round).
        const lies = away >= R ? 1 : away < shown ? inner / shown : (inner + (away - shown) * (R - inner) / (R - shown)) / away, back = lerp(1, lies, kE);
        this.at = [cx + (hand.x - cx) * back, cy + (hand.y - cy) * back];
        // They go there in about 150 ms and are drawn on whole pixels: steps, and no bounce.
        const part = 1 - Math.exp(-f.dt * 24);
        // the name of the song pointed at waits until the hand has slowed down: one more picture is asked for until then
        this.quick = lensOn && speed > 260;
        const waits = lensOn && !this.set && !this.tried && !hand.down;      // the glass may be about to be laid down
        // (`over && turns`: when the turn is over the reticle comes back at the pointer. The page must not rest before that.)
        let busy = waits || (over && turns) || (this.k > 0 && this.k < 1) || (this.seen > 0 && this.seen < 1) || (this.lift > 0 && this.lift < 1) || this.quick, m = 0;
        // On its way to its place no song comes nearer to the pointer than the song the pointer is on (the middle
        // of the glass): that one stays the song pointed at, and its name does not flicker. `keep`: how near that is.
        const mid = this.set ? this.mid : -1, to = mid >= 0 ? Math.hypot(hx[mid] - hand.x, hy[mid] - hand.y) : 99, keep = to < this.pick ? to + 1 : 0;
        for (let n = 0; n < this.nLive; n++) {
          const i = live[n], dx = tx[i] - ox[i], dy = ty[i] - oy[i], there = Math.abs(dx) < .5 && Math.abs(dy) < .5;
          if (there) { ox[i] = tx[i]; oy[i] = ty[i]; }
          else { ox[i] += dx * part; oy[i] += dy * part; busy = true; }
          if (ox[i] || oy[i] || tx[i] || ty[i] || inLens[i]) {
            live[m++] = i; px[i] = hx[i] + ox[i]; py[i] = hy[i] + oy[i];
            if (keep && !there && i !== mid) {
              const ex = px[i] - hand.x, ey = py[i] - hand.y, d = Math.hypot(ex, ey);
              if (d < keep && d > 0) { px[i] = hand.x + ex * keep / d; py[i] = hand.y + ey * keep / d; }
            }
          } else on[i] = 0;
        }
        this.nLive = m;
        return busy;
      },
      /* The glass is laid down, if there is a crowd to take apart: where the songs stand clear of each other it
         stays up, and nothing moves. Its middle is the song the pointer is on (the one the page already marks),
         and that song stays exactly where it is. The songs in a small square round the middle are taken apart:
         each will stand twice as far from the middle, on the cell of a fine grid nearest to that; if the cell is
         taken the nearer song keeps it and the other takes the nearest free one. The songs under the rest of the
         glass make room: they move out a little, less and less towards its edge, and at the edge not at all. None
         is put under the count's plates. So nothing is hidden and nothing outside the glass moves. All of it is settled here, once, and kept while the
         glass lies. The followed song is left where it is: its label hangs on it. */
      setDown(f) {
        const { N, hx, hy, pa, hand } = f, { under, spill, cells, resid, inSong, ux, uy, inLens } = this, [x0, y0, x1, y1] = this.box;
        const g = this.grid = f.far > .5 ? 6 : 8, q = g / 2, R = LOUPE / 2, M = CELLS, side = 2 * M + 1, inner = (M + .5) * q, shown = (M + .5) * g + 2;
        let near = f.hover >= 0 && pa[f.hover] ? f.hover : -1, best = 4.5 * 4.5;
        if (near < 0) for (let i = 0; i < N; i++) { if (!pa[i]) continue; const d = (hx[i] - hand.x) ** 2 + (hy[i] - hand.y) ** 2; if (d < best) { best = d; near = i; } }
        // The glass answers pointing at a song. A rest between songs changes nothing.
        if (near < 0) return;
        const cx = hx[near], cy = hy[near];
        // a crowd: two songs that touch within the pointer's reach, or six that touch in the small square
        let nUnder = 0, touch = 0, atHand = 0;
        for (let i = 0; i < N; i++) if (pa[i] && i !== f.star && Math.max(Math.abs(hx[i] - cx), Math.abs(hy[i] - cy)) < inner) under[nUnder++] = i;
        for (let a = 0; a < nUnder; a++) for (let b = 0; b < nUnder; b++) {
          const i = under[a], j = under[b];
          if (a === b || Math.abs(hx[i] - hx[j]) >= TOUCH || Math.abs(hy[i] - hy[j]) >= TOUCH) continue;
          touch++;
          if ((hx[i] - hand.x) ** 2 + (hy[i] - hand.y) ** 2 < 81) atHand++;
          break;
        }
        if (atHand < 2 && touch < 6) return;
        // The small square: a cell each. The middle one is the middle song's. Of the others, one that would lie
        // outside the frame or under the count is no cell, and none is nearer to the pointer than the middle song: that stays the one pointed at.
        const reach = near >= 0 ? (Math.hypot(cx - hand.x, cy - hand.y) + 1) ** 2 : 0;
        const free = (m, n) => {
          const X = cx + m * g, Y = cy + n * g;
          return !(m || n) || (X >= x0 + 4 && X < x1 - 4 && Y >= y0 + 4 && Y < y1 - 4 && (X - hand.x) ** 2 + (Y - hand.y) ** 2 >= reach && !this.onCount(X, Y, 4));
        };
        // A song that the glass moves without giving it a cell is not put under the count either: it goes as
        // far along its way as is clear of the plates (from its middle: uX, uY).
        let uX = 0, uY = 0;
        const clear = (i, X, Y) => {
          let t = 1;
          while (t > 0 && this.onCount(hx[i] + (X - hx[i]) * t, hy[i] + (Y - hy[i]) * t, 4)) t -= .25;
          uX = hx[i] + (X - hx[i]) * t - cx; uY = hy[i] + (Y - hy[i]) * t - cy;
        };
        cells.fill(-1);
        let spilt = 0, nIn = 0, ref = near, refD = 1e9;
        for (let a = 0; a < nUnder; a++) {
          const i = under[a], dx = hx[i] - cx, dy = hy[i] - cy, d = Math.max(Math.abs(dx), Math.abs(dy));
          if (near < 0 && d < refD) { refD = d; ref = i; }
          const m = Math.round(dx / q), n = Math.round(dy / q), at = (n + M) * side + m + M, off = (dx - m * q) ** 2 + (dy - n * q) ** 2;
          if (!free(m, n)) spill[spilt++] = i;
          else if (cells[at] < 0) { cells[at] = i; resid[at] = off; }
          else if (off < resid[at]) { spill[spilt++] = cells[at]; cells[at] = i; resid[at] = off; }
          else spill[spilt++] = i;
        }
        for (let a = 0; a < spilt; a++) {
          const i = spill[a], m = Math.round((hx[i] - cx) / q), n = Math.round((hy[i] - cy) / q);
          let placed = false;
          for (const [da, db] of ROUND) {
            const mm = m + da, nn = n + db;
            if (Math.abs(mm) > M || Math.abs(nn) > M || cells[(nn + M) * side + mm + M] >= 0 || !free(mm, nn)) continue;
            cells[(nn + M) * side + mm + M] = i; placed = true;
            break;
          }
          // no cell left for it: it stands at twice its distance all the same, between the others
          if (!placed) { clear(i, cx + 2 * (hx[i] - cx), cy + 2 * (hy[i] - cy)); inSong[nIn] = i; ux[nIn] = uX; uy[nIn] = uY; nIn++; }
        }
        for (let n = -M; n <= M; n++) for (let m = -M; m <= M; m++) {
          const i = cells[(n + M) * side + m + M];
          if (i >= 0) { inSong[nIn] = i; ux[nIn] = m * g; uy[nIn] = n * g; inLens[i] = 1; nIn++; }
        }
        // the rest of the glass: out of the small square's way, and never over the frame
        for (let i = 0; i < N; i++) {
          if (!pa[i] || i === f.star) continue;
          const dx = hx[i] - cx, dy = hy[i] - cy, d = Math.max(Math.abs(dx), Math.abs(dy));
          if (d < inner || d >= R) continue;
          const s = (shown + (d - inner) * (R - shown) / (R - inner)) / d;
          clear(i, clamp(cx + dx * s, x0 + 1, x1 - 2), clamp(cy + dy * s, y0 + 1, y1 - 2));
          inSong[nIn] = i; ux[nIn] = uX; uy[nIn] = uY; nIn++;
        }
        this.nIn = nIn; this.set = true; this.C = [cx, cy]; this.zone = [inner, shown]; this.mid = near;
        this.laid = env.now; this.laidAt = [hand.x, hand.y];
        // The glass lies on the map, not on the window: it is tied to one song's home and goes where that goes.
        this.ref = ref; this.off = ref >= 0 ? [cx - hx[ref], cy - hy[ref]] : [0, 0];
      },
      // While it lies: every song under it stands in its place there.
      hold(f, add) {
        const { hx, hy } = f, { tx, ty, inSong, ux, uy, ref } = this;
        if (ref >= 0) this.C = [hx[ref] + this.off[0], hy[ref] + this.off[1]];
        const [cx, cy] = this.C;
        for (let n = 0; n < this.nIn; n++) { const i = inSong[n]; tx[i] = cx + ux[n] - hx[i]; ty[i] = cy + uy[n] - hy[i]; add(i); }
      },
      // It is taken up: every song steps home.
      takeUp() {
        const { tx, ty, inLens, inSong } = this;
        for (let n = 0; n < this.nIn; n++) { const i = inSong[n]; tx[i] = ty[i] = 0; inLens[i] = 0; }
        this.nIn = 0; this.set = false; this.laid = -9;
      },

      /* ---- Every picture: the ground and the grain on it. */
      ground(f) {
        const dots = this.cover(f);
        if (!ran) {
          // With less motion asked for, field is not called: every song is at home, nothing eases, no song has
          // a tail, and the glass is never laid down.
          const hand = f.hand;
          palette(f);
          this.fit(f);
          this.trim(f);
          const [x0, y0, x1, y1] = this.box;
          this.seen = hand.in && !f.dragging && hand.x >= x0 && hand.x < x1 && hand.y >= y0 && hand.y < y1 ? 1 : 0;
          this.k = 0; this.quick = false; this.glass = [Math.round(hand.x), Math.round(hand.y)]; this.at = [hand.x, hand.y];
          grain.snap(f); floorSongs(f); ground.settle(f, dots);
          if (kept.tails) { kept.tx.fill(0); kept.ty.fill(0); kept.tails = false; }
          kept.seen = false;
          this.shade(f);
          // The map has picked before the sound map was fitted and the margin trimmed. Where the map was
          // fitted, the song under the pointer is looked for again, by the map's own rule; and a song that is
          // not inside the frame is not pointed at.
          if (this.sky && hand.in && !f.dragging && hand.held < 0 && f.intro >= 1) {
            const i = OrbitMap.pickSong(f, hand.x, hand.y, this.pick), now = !f.gliding && i !== f.v.tag ? i : -1;
            if (now !== f.hover) { f.hover = now; f.onHover?.(now); }
          }
          if (f.hover >= 0 && !f.pa[f.hover]) { f.hover = -1; f.onHover?.(-1); }
        }
        grain.guard(f);
        grain.grow(f);
        if (f.intro < 1) grain.ready(f, dots);
        // The map is inside the frame only. In the opening the river fills the window; what is outside the frame
        // goes as the frame comes in.
        const clip = smooth(CHROME, 1, f.intro), U = grain.numbers(f, this.box, clip);
        // Neither layer is drawn anew while nothing in it has changed, unless the page has rested: a layer that
        // was out of sight may have lost its picture.
        const now = env.now, fresh = now - this.last >= 0 && now - this.last < .25;
        this.last = now;
        ground.draw(f, this.box, clip, U, fresh, grain);
        grain.draw(f, U, fresh);
      },

      /* ---- Every picture: the top canvas. */
      draw(f, c) {
        const framed = f.intro >= CHROME;                  // (until the frame comes in, the songs ride in over the whole window)
        if (framed) this.inFrame(c);
        this.lines(f, c);
        dots(f, c);
        if (f.intro === 0) rehearse(f, c);
        if (framed) c.restore();
        /* The point of the map that the scales and the read-outs are read at: the one the pointer is on. Under
           the glass a song stands on a cell, a few dots from where it lies on the map: with a song pointed at
           there, it is that song's own place, so that the year read is the year of the song named. */
        const h = f.hover, kE = easeIO(this.k);
        this.read = kE > 0 && h >= 0 && this.on[h] ? [lerp(this.at[0], f.hx[h], kE), lerp(this.at[1], f.hy[h], kE)] : this.at;
        this.furniture(f, c);
        if (f.intro >= 1) this.loupe(f, c);
        this.tagBox = null;
        this.label(f, c);
        this.inFrame(c); this.marks(f, c); c.restore();
        if (f.intro >= 1) { this.hint(f, c); this.specimen(f, c); }
        ran = false;
      },
      // What is drawn from here to the next c.restore() shows inside the frame only.
      inFrame(c) { const [x0, y0, x1, y1] = this.box; c.save(); c.beginPath(); c.rect(x0, y0, x1 - x0, y1 - y0); c.clip(); },
      bar(f, c, x, y, w, h) { const d = f.dpr; c.fillRect(Math.round(x * d) / d, Math.round(y * d) / d, w, h); },

      /* The grid that belongs to the map: in Rings the decades' rings and twelve spokes, thirty degrees apart, which
         turn with the songs. They are what the two scales measure. The sound map has no scales, and no grid. */
      lines(f, c) {
        const mE = f.mE, oE = f.oE, { K, edge, yearR } = f, draws = smooth(CHROME, 1, f.intro), ink = f.ink;
        c.lineWidth = 1;
        const al = mE * mE * draws;
        if (al > .004) {
          c.strokeStyle = ink(.062 * al);
          for (let k = 0; k <= K; k++) f.ringPath(c, edge[k], 160);
          if (oE > .02) {
            c.strokeStyle = ink(.03 * oE * al);
            for (let k = 0; k < K; k++) for (let y = 0; y < 10; y++) f.ringPath(c, yearR(k, y), 96);
          }
          // Close up, where a decade's band fills the frame, the years have their lines too: where one year ends
          // and the next begins, as the ticks on the top scale. (In order by year each year has its orbit already.)
          // From here most of every such ring lies far outside the window. Only the pieces of it that reach into
          // the frame are drawn, and all of them as one line with one stroke. (They were 63 strokes of 240
          // pieces each in every picture from close by, and nearly all of those pieces could not be seen.)
          const close = smooth(4, 7, f.zoom) * (1 - oE);
          if (close > .02) {
            c.strokeStyle = ink(.035 * close * al);
            c.beginPath();
            for (let k = 0; k < K; k++) for (let y = 1; y < 10; y++) this.arcs(f, c, edge[k] + (edge[k + 1] - edge[k]) * (.08 + .84 * y / 10), 240);
            c.stroke();
          }
          c.strokeStyle = ink(.045 * al);
          c.beginPath();
          for (let n = 0; n < 12; n++) {
            const ang = n * TAU / 12 + f.turn.sysRot, a = f.ringPoint(edge[0], ang);
            if (!a) continue;
            const X = a[0], Y = a[1], b = f.ringPoint(1, ang);
            if (b) { c.moveTo(X, Y); c.lineTo(b[0], b[1]); }
          }
          c.stroke();
          const m = f.ringPoint(0, 0);
          if (m) { c.fillStyle = ink(.45 * al); this.bar(f, c, m[0] - 4, m[1], 9, 1); this.bar(f, c, m[0], m[1] - 4, 1, 9); }
        }
      },

      // A ring of the disc, added to the line that is being laid: only those of its pieces that reach into the
      // frame, which is all of it that can be seen. The pieces are the ones `ringPath` in orbit-map.js draws,
      // between the same points, so what is seen of the ring is the same line.
      arcs(f, c, r, steps) {
        const [x0, y0, x1, y1] = this.box, by = 2;
        let px = 0, py = 0, was = false, pen = false;
        for (let j = 0; j <= steps; j++) {
          const p = f.ringPoint(r, j / steps * TAU), x = p ? p[0] : 0, y = p ? p[1] : 0;
          if (p && was && Math.max(x, px) >= x0 - by && Math.min(x, px) <= x1 + by && Math.max(y, py) >= y0 - by && Math.min(y, py) <= y1 + by) {
            if (!pen) c.moveTo(px, py);
            c.lineTo(x, y);
            pen = true;
          } else pen = false;
          px = x; py = y; was = Boolean(p);
        }
      },

      // A point of the window on the disc: how far out (0 the middle, 1 the rim) and its angle on the screen.
      discAt(f, X, Y) {
        const [cx, cy] = f.centre.disc, { sin: sA, cos: cA, focal: FA } = f.tilt;
        const w = (Y - cy) / sA, den = FA + w * cA;
        if (den <= FA * .1) return null;
        const z = w * FA / den, s = FA / (FA - z * cA);
        return { r: Math.hypot((X - cx) / s, z) / f.RS, ang: Math.atan2(w, X - cx), z, s };
      },
      // The year that lies at that distance from the middle: "" outside the rings.
      yearAt(f, r) {
        const { K, edge, rings } = f;
        if (!(r >= edge[0]) || r >= edge[K]) return "";
        let k = 0; while (k < K - 1 && r >= edge[k + 1]) k++;
        const dec = parseInt(rings[k], 10);
        if (!(dec > 0)) return "N.D.";
        return String(dec + clamp(Math.floor(((r - edge[k]) / (edge[k + 1] - edge[k]) - .08) / .84 * 10), 0, 9));
      },

      /* The furniture: the frame and its two scales. The scales are sections through the disc.
         The top one: where the decades' rings cross one row of the window. The left one: where every thirtieth
         degree round the disc crosses one column. The row and the column are the pointer's; with the hand away, the row
         through the disc's middle and the frame's own left edge. */
      furniture(f, c) {
        const [x0, y0, x1, y1] = this.box, u = f.intro, ink = f.ink, d = f.dpr;
        const snap = v => Math.round(v * d) / d;
        // the frame draws in from its corners, as the header and the bar come in
        if (u <= CHROME) { this.row = null; return; }
        const e = easeOut(clamp01((u - CHROME) / .16)), hw = (x1 - x0) / 2 * e, hh = (y1 - y0) / 2 * e;
        c.fillStyle = ink(.3);
        for (const [x, w] of [[x0, hw], [x1 - hw, hw]]) { this.bar(f, c, x, y0, w, 1); this.bar(f, c, x, y1 - 1, w, 1); }
        for (const [y, h] of [[y0, hh], [y1 - hh, hh]]) { this.bar(f, c, x0, y, 1, h); this.bar(f, c, x1 - 1, y, 1, h); }

        const al = f.mE * f.mE * smooth(CHROME + .04, 1, u);
        if (al < .02) { this.row = null; return; }
        const [cx, cy] = f.centre.disc, { sin: sA, cos: cA, focal: FA } = f.tilt, RS = f.RS, { K, edge, rings } = f;
        // The row and the column the scales are read along: those of the point of the map the pointer is on.
        const reads = this.seen > 0 && f.intro >= 1, sE = reads ? easeIO(this.seen) : 0, [mx, my] = this.read;
        const row = this.row = lerp(clamp(cy, y0, y1), my, sE), col = lerp(x0, mx, sE);
        const tagged = reads && this.seen >= 1 && f.mE > .98;   // the read-outs are out: numerals under them are left out
        const ticked = smooth(CHROME, 1, u);     // in the opening the ticks come in from the left and from the top
        const quiet = al * (1 - .5 * sE);       // with the read-outs out the scales step back: the eye follows two numbers
        c.font = `9.5px ${MONO}`; c.textBaseline = "alphabetic";
        try { c.letterSpacing = "0.05em"; } catch (err) { /* unspaced */ }

        // years, along the top: a tick and a numeral where each decade's ring crosses the row
        const w = (row - cy) / sA, den = FA + w * cA;
        if (den > FA * .1) {
          const z = w * FA / den, sc = FA / (FA - z * cA);
          const reach = r => { const R = r * RS; return R > Math.abs(z) ? Math.sqrt(R * R - z * z) * sc : -1; };
          c.textAlign = "center";
          // (`named`: where each numeral stands. Above the disc's middle the row crosses a ring twice close
          // together: its name is not written a second time beside the first.)
          const named = [];
          for (const side of [-1, 1]) {
            let last = null, more = true;       // numerals from the rim inwards, and none after the first that has no room
            for (let k = K; k >= 0; k--) {
              const h = reach(edge[k]);
              if (h < 0) continue;
              const X = cx + side * h;
              if (X < x0 + 2 || X > x1 - 2 || (X - x0) / (x1 - x0) > ticked || (h < .5 && side > 0)) continue;
              c.fillStyle = ink(.5 * quiet); this.bar(f, c, X, y0 - 7, 1, 7);
              if (k === K || !more) continue;
              if (last !== null && Math.abs(last - X) < 36) { more = false; continue; }
              last = X;
              if (tagged && Math.abs(X - mx) < 42) continue;
              if (named.some(one => one[1] === k && Math.abs(one[0] - X) < 110)) continue;
              named.push([X, k]);
              c.fillStyle = ink(.52 * quiet); c.fillText(String(parseInt(rings[k], 10) || rings[k]), snap(X), y0 - 11);
            }
          }
          // the years within the decade: beside the read-out, as a rule to read it by; and close up, where one
          // decade is as wide as the frame, all along the scale (the lines of the map's own grid end in them)
          const close = .5 * smooth(4, 7, f.zoom) * (1 - f.oE);
          if (tagged || close > .01) for (const side of [-1, 1]) for (let k = 0; k < K; k++) for (let y = 1; y < 10; y++) {
            const hy = reach(edge[k] + (edge[k + 1] - edge[k]) * (.08 + .84 * y / 10)), X = cx + side * hy;
            if (!(hy > 0) || X < x0 + 2 || X > x1 - 2) continue;
            const by = Math.max(close, tagged && side * (mx - cx) >= 0 ? 1 - Math.abs(X - mx) / 60 : 0);
            if (by > .01) { c.fillStyle = ink(.3 * al * by); this.bar(f, c, X, y0 - 3, 1, 3); }
          }
        }
        // bearings, down the left: every thirty degrees, where it crosses the column
        const across = col - cx;
        if (Math.abs(across) > 3) {
          const list = [], rot = f.turn.sysRot;
          for (let b = 0; b < 360; b += 30) {
            const a = b * TAU / 360 + rot, ca = Math.cos(a);
            if (ca * across <= Math.abs(across) * .03) continue;
            const Y = cy + across * Math.tan(a) * sA;
            if (Y > y0 + 2 && Y < y1 - 2 && (Y - y0) / (y1 - y0) <= ticked) list.push([Y, b]);
          }
          list.sort((p, q) => p[0] - q[0]);
          // numerals at every tick, or if they are too close at every second or third: never an uneven row
          let each = 1;
          while (each < 3 && list.some((m, n) => n && m[1] % (30 * each) === 0 && list.slice(0, n).some(o => o[1] % (30 * each) === 0 && m[0] - o[0] < 22))) each++;
          c.textAlign = "right";
          for (const [Y, b] of list) {
            c.fillStyle = ink(.5 * quiet); this.bar(f, c, x0 - 7, Y, 7, 1);
            if (b % (30 * each) || (tagged && Math.abs(Y - my) < 18)) continue;
            c.fillStyle = ink(.52 * quiet); c.fillText(String(b).padStart(3, "0") + "°", x0 - 11, snap(Y) + 3.5);
          }
        }
        try { c.letterSpacing = "0px"; } catch (err) { /* as above */ }
      },
      /* ---- The marks: the followed song's bracket and the leader to its label, and the song pointed at. Square,
         on the pixel grid. (The much played are the brighter dots, and the reticle names any song: no names
         stand on the map itself.) */
      marks(f, c) {
        const t = f.followed(), { px, py, pa } = f;
        if (t.retA * t.inA > .01) this.bracket(f, c, t.sx, t.sy, t.r + t.spread, t.retA * t.inA);
        if (t.oldA > .01) this.bracket(f, c, t.old[0], t.old[1], t.r, t.oldA);
        if (t.seen && t.tagK > .01) this.leader(f, c, [[t.tx + t.dx * t.r, t.ty + t.ly * t.r], [t.tx + t.dx * (t.r + 20), t.tagY], [t.tx + t.dx * (t.r + 52), t.tagY]], t.tagK);
        const hover = f.hover;
        if (hover >= 0 && hover !== t.sp && pa[hover] > .05) this.hoverMark(f, c, px[hover], py[hover], hover);
      },
      // Four corner ticks round a point, `q` dots out, each `leg` long. `shut` (0 to 1) closes them to a whole square.
      corners(f, c, X, Y, q, leg, shut = 0) {
        const x = Math.round(X - q), y = Math.round(Y - q), s = Math.round(q * 2) + 1;
        leg = Math.round(lerp(leg, Math.ceil(s / 2), shut));
        for (const [px, py] of [[x, y], [x + s - leg, y], [x, y + s - 1], [x + s - leg, y + s - 1]]) this.bar(f, c, px, py, leg, 1);
        for (const [px, py] of [[x, y], [x, y + s - leg], [x + s - 1, y], [x + s - 1, y + s - leg]]) this.bar(f, c, px, py, 1, leg);
      },
      // A press on a song that waits to become a hold (orbit-map.js counts): its ticks close to a square meanwhile.
      waits(f, i) { return f.hand.maybe === i ? f.hand.wait : 0; },
      /* The followed song's tag is a boxed label: a dark box under the page's own words, as wide as they are.
         Where the tag is, is the page's sum (onTag in orbits.js), kept inside the frame by room.left and room.right. */
      label(f, c) {
        const t = f.followed(), room = f.room;
        if (!room || !t.seen || t.tagK < .02) return;
        const i = t.moving && t.tR < .3 ? t.star0 : t.sp;
        if (this.tagOf !== i) {
          const s = f.tracks[i], by = s.artist.toUpperCase(), rest = `  ·  ${clock(s.song.seconds || 0)} / ${plural(s.plays, "play", "plays")}`.toUpperCase();
          c.font = '700 25px "Agency FB", "Barlow Condensed", "Arial Narrow", sans-serif';
          const w1 = c.measureText(s.name.toUpperCase()).width + s.name.length * .5;
          c.font = `10px ${MONO}`;
          const wide = text => c.measureText(text).width + text.length * .8;        // (with the letters' spacing)
          // A long artist is cut short, not the time and the plays: the page is told how much room the artist has.
          const forBy = room.w - 22 - Math.ceil(wide(rest));
          this.tagEl.style.setProperty("--artist", forBy + "px");
          this.tagOf = i; this.tagWide = Math.max(w1, Math.min(wide(by), forBy) + wide(rest)) + 22;     // the words, and ten dots on each side
        }
        const w = Math.round(Math.min(room.w, this.tagWide)), h = 56, x = t.tx + t.dx * (t.r + 60);
        const left = Math.round(clamp(t.flipX ? x - room.w : x, room.left, room.right - room.w)), top = Math.round(clamp(t.tagY - 14, room.ceiling, room.floor - room.h));
        const bx = t.flipX ? left + room.w - w : left;
        this.tagEdge = t.flipX ? bx + w : bx;       // where the leader meets the label
        this.tagBox = [bx, top, bx + w, top + h];   // (the name of the song pointed at keeps clear of it: see `hint`)
        c.fillStyle = `rgba(10,10,10,${t.tagK})`; this.bar(f, c, bx, top, w, h);
        c.fillStyle = f.ink(.3 * t.tagK);
        this.bar(f, c, bx, top, w, 1); this.bar(f, c, bx, top + h - 1, w, 1); this.bar(f, c, bx, top, 1, h); this.bar(f, c, bx + w - 1, top, 1, h);
        // The tag on the page has room for the longest words. It is cut to the label here, so that what can be
        // pressed is what is seen, and the songs beside a short label stay free.
        const cutTo = `inset(0px ${left + room.w - bx - w}px ${Math.max(0, room.h - h)}px ${bx - left}px)`;
        if (cutTo !== this.cutTo) { this.cutTo = cutTo; this.tagEl.style.clipPath = cutTo; }
      },
      bracket(f, c, X, Y, q, al) { c.fillStyle = f.ink(.95 * al); this.corners(f, c, X, Y, q, 4, this.waits(f, f.star)); },
      // the leader to the tag turns a square corner
      leader(f, c, pts, al) {
        const [a, b, e] = pts, x = Math.round(a[0]), y0 = Math.min(a[1], b[1]), y1 = Math.max(a[1], b[1]);
        c.fillStyle = f.ink(.5 * al);
        this.bar(f, c, x, y0, 1, y1 - y0 + 1);
        const end = this.tagEdge ?? e[0];
        this.bar(f, c, Math.min(x, end), b[1], Math.abs(end - x), 1);
      },
      // The song pointed at. A held one has the specimen's marks instead. While the map is dragged, changes its
      // shape or turns to a song that has just been followed, nothing is pointed at: the songs streak past a
      // resting pointer, and the ticks would hop from one to the next.
      hoverMark(f, c, X, Y, i) {
        if (f.hand.held >= 0 || f.dragging || f.morph % 1 !== 0 || f.order % 1 !== 0 || env.now < this.turnsUntil) return;
        c.fillStyle = f.ink(.95); this.corners(f, c, X, Y, 6, 3, this.waits(f, i));
      },

      /* ---- The loupe: a square reticle with corner ticks, a hairline up to the years and one left to the bearings,
         and a read-out on each scale: the year and the bearing of the very point of the map the pointer is on.
         Where the glass lies it has a thin rim all round. Nothing of it is drawn outside the frame. */
      loupe(f, c) {
        const seen = this.seen;
        if (!(seen > 0) || this.glass[0] < -999) return;
        const [x0, y0, x1, y1] = this.inside || this.box, ink = f.ink, [X, Y] = this.glass, [mx, my] = this.read, R = LOUPE / 2, e = easeOut(seen), kE = easeIO(this.k);
        // One square: its corner ticks, and a thin rim all round. With fewer than two of its corners inside the frame
        // the ticks would not say what they are: the square's outline is drawn then instead.
        const square = (X, Y, ticks, rim) => {
          const on = [[-R, -R], [R, -R], [-R, R], [R, R]].filter(([a, b]) => X + a >= x0 && X + a < x1 && Y + b >= y0 && Y + b < y1).length;
          if (on < 2) rim = Math.max(rim, .26 * ticks);
          if (rim > 0) { c.fillStyle = ink(rim); this.bar(f, c, X - R, Y - R, 2 * R + 1, 1); this.bar(f, c, X - R, Y + R, 2 * R + 1, 1); this.bar(f, c, X - R, Y - R, 1, 2 * R + 1); this.bar(f, c, X + R, Y - R, 1, 2 * R + 1); }
          if (on >= 2) { c.fillStyle = ink(.9 * ticks); this.corners(f, c, X, Y, R, Math.round(10 * e)); }
        };
        this.inFrame(c);
        // A glass that is taken up fades where it lay, while the reticle comes back at the pointer: nothing flies across the map.
        if (this.set || !(kE > 0)) square(X, Y, 1, .26 * kE);
        else { square(Math.round(this.C[0]), Math.round(this.C[1]), kE, .26 * kE); square(X, Y, 1 - kE, 0); }
        c.restore();
        const rings = this.row !== null && f.mE > .98, sound = f.mE < .02 && f.hover >= 0 && !this.quick;
        if (!rings && !sound) return;
        c.fillStyle = ink(.3);
        if (Y - R > y0) { const len = (Y - R - y0) * e; this.bar(f, c, mx, Y - R - len, 1, len); }
        if (rings && X - R > x0) { const len = (X - R - x0) * e; this.bar(f, c, X - R - len, my, len, 1); }
        if (seen < 1) return;
        c.font = `10px ${MONO}`; c.textBaseline = "middle";
        try { c.letterSpacing = "0.05em"; } catch (err) { /* unspaced */ }
        const tag = (text, cx, cy, w) => {
          c.fillStyle = "#0a0a0a"; this.bar(f, c, cx - w / 2, cy - 8, w, 16);
          c.fillStyle = ink(.6); this.bar(f, c, cx - w / 2, cy - 8, w, 1); this.bar(f, c, cx - w / 2, cy + 7, w, 1); this.bar(f, c, cx - w / 2, cy - 8, 1, 16); this.bar(f, c, cx + w / 2 - 1, cy - 8, 1, 16);
          c.fillStyle = ink(.95); c.textAlign = "center"; c.fillText(text, Math.round(cx), Math.round(cy) + .5);
        };
        if (rings) {
          const at = this.discAt(f, mx, my), year = at ? this.yearAt(f, at.r) : "";
          // (beyond the disc's rim there is no map: no bearing is read there)
          const deg = at && at.r <= f.edge[f.K] ? String(Math.round(((at.ang - f.turn.sysRot) / TAU * 360 % 360 + 360) % 360) % 360).padStart(3, "0") + "°" : "";
          if (year) tag(year, clamp(mx, x0 + 20, x1 - 20), y0 - 12, 40);
          if (deg) tag(deg, x0 - 24, clamp(my, y0 + 8, y1 - 8), 40);
        } else {
          // the sound map has no years and no bearings: what is true of a place there is the family of sound it lies in
          const name = (f.model.groups[f.tracks[f.hover].genre]?.name || "").toUpperCase(), w = Math.ceil(c.measureText(name).width / 2) * 2 + 18;
          if (name) tag(name, clamp(mx, x0 + w / 2, x1 - w / 2), y0 - 12, w);
        }
        try { c.letterSpacing = "0px"; } catch (err) { /* as above */ }
      },
      /* The name of the song pointed at, under the reticle (over it near the foot of the frame). The count and
         the followed song's label are the page's words and lie over the map: a name that would run through one
         of them goes to the other side of the reticle; if that is taken too, it stands on the edge of what is
         in its way, above it or under it, whichever is nearer to the pointer; and if there is no room for that
         either, beside it. While the map turns to a song that has just been followed nothing is named: the
         songs pass under a resting pointer then (see `lens`). */
      hint(f, c) {
        const i = f.hover;
        if (!(i >= 0 && this.seen >= 1 && f.pa[i] > .03 && !this.quick) || env.now < this.turnsUntil) return;
        const [x0, y0, x1, y1] = this.inside || this.box, [X, Y] = this.glass, R = LOUPE / 2, t = f.tracks[i];
        c.font = `10px ${MONO}`; c.textBaseline = "middle"; c.textAlign = "left";
        try { c.letterSpacing = "0.08em"; } catch (err) { /* unspaced */ }
        const cut = (s, n) => s.length > n ? s.slice(0, n - 1) + "…" : s;
        const a = cut(t.name, 34).toUpperCase(), b = "  ·  " + cut(t.artist, 26).toUpperCase(), wa = c.measureText(a).width, wb = c.measureText(b).width;
        const wide = wa + wb + 16, left = x0 + 4, right = Math.max(left, x1 - wide - 4), lx0 = clamp(X - R, left, right);
        const keeps = [this.count.box, this.tagBox].filter(Boolean);
        const under = Y + R + 13, over = Y - R - 13, fits = y => y - 9 >= y0 + 2 && y + 9 <= y1 - 2;
        const crosses = (x, y) => keeps.some(k => x < k[2] + 4 && x + wide > k[0] - 4 && y - 9 < k[3] + 3 && y + 9 > k[1] - 3);
        const first = Y + R + 24 < y1 ? under : over, other = first === under ? over : under;
        let lx = lx0, ly = first;
        if (crosses(lx0, first)) {
          const edges = keeps.flatMap(k => [k[1] - 13, k[3] + 13]).sort((p, q) => Math.abs(p - Y) - Math.abs(q - Y));
          const y = [other, ...edges].find(y => fits(y) && !crosses(lx0, y));
          if (y !== undefined) ly = y;
          else {
            const sides = keeps.flatMap(k => [k[0] - 5 - wide, k[2] + 5]).filter(x => x >= left && x <= right).sort((p, q) => Math.abs(p - lx0) - Math.abs(q - lx0));
            const x = sides.find(x => !crosses(x, first));
            if (x !== undefined) lx = x;
          }
        }
        c.fillStyle = "#0a0a0a"; this.bar(f, c, lx, ly - 9, wide, 18);
        c.fillStyle = f.ink(.95); c.fillText(a, lx + 8, ly + .5);
        c.fillStyle = f.ink(.6); c.fillText(b, lx + 8 + wa, ly + .5);
        try { c.letterSpacing = "0px"; } catch (err) { /* as above */ }
      },

      /* A cover's picture, as the app's pages show it (the engine hands it over), or null while it has not
         come: another picture of the map is asked for when it has. The last few are kept. */
      picture(f, id) {
        if (!id || !mediaBase) return null;
        let image = this.pictures.get(id);
        if (!image) {
          image = new Image();
          image.onload = () => f.ask?.();
          image.src = mediaBase + coverAddress(id);
          this.pictures.set(id, image);
          if (this.pictures.size > 12) this.pictures.delete(this.pictures.keys().next().value);
        }
        return image.complete && image.naturalWidth ? image : null;
      },
      /* ---- A held song is lifted like a specimen: its cover beside it, and a hairline back to where it belongs.
         The cover comes out as the song is taken and goes back in as it steps home. */
      specimen(f, c) {
        const i = this.up;
        if (i < 0 || !(this.lift > 0)) return;
        const { hx, hy, px, py } = f, X = px[i], Y = py[i], ink = f.ink, S = 44;
        c.globalAlpha = easeIO(this.lift);
        // home, once the song is away from it: an empty bracket, and a hairline that turns one square corner
        const hx0 = Math.round(hx[i]), hy0 = Math.round(hy[i]);
        if (Math.abs(X - hx0) > 13 || Math.abs(Y - hy0) > 13) {
          c.fillStyle = ink(.7); this.corners(f, c, hx0, hy0, 5, 3);
          c.fillStyle = ink(.34);
          this.bar(f, c, Math.min(hx0, X), hy0, Math.abs(X - hx0), 1);
          this.bar(f, c, X, Math.min(hy0, Y), 1, Math.abs(Y - hy0));
        }
        // the song itself, here too: it is carried over the frame's edge, where the map's own songs are not drawn
        c.fillStyle = `rgb(${kept.table.of(kept.sort[i] * 2 + 1).join(",")})`; head(c, X, Y, Math.max(.6, f.ps[i] * kept.fine), f.dpr);
        /* The cover: beside the song, up and to the right where there is room. It keeps inside the frame, wherever
           the song is carried (the buttons, the header and the bar are the page's and lie over the map), and off
           the count: carried there, the cover stands on the count's top edge. */
        const [x0, y0, x1, y1] = this.inside || this.box, keep = this.count.box;
        const left = X + 14 + S > x1 - 6, up = Y - 14 - S > y0 + 6;
        const bx = Math.round(clamp(left ? X - 14 - S : X + 14, x0 + 6, x1 - S - 6));
        let by = Math.round(clamp(up ? Y - 14 - S : Y + 14, y0 + 6, y1 - S - 6));
        if (keep && bx < keep[2] + 5 && bx + S > keep[0] - 5 && by < keep[3] + 5 && by + S > keep[1] - 5) by = Math.round(Math.max(y0 + 6, keep[1] - S - 6));
        const cover = this.picture(f, f.tracks[i].song.cover);
        if (cover) {
          // Not every cover is square: what is over at the sides is left out, as everywhere else.
          const wide = cover.naturalWidth, tall = cover.naturalHeight, side = Math.min(wide, tall);
          c.drawImage(cover, (wide - side) / 2, (tall - side) / 2, side, side, bx, by, S, S);
        } else { c.fillStyle = "rgb(24,24,26)"; c.fillRect(bx, by, S, S); }
        c.fillStyle = ink(.9);
        this.bar(f, c, bx - 1, by - 1, S + 2, 1); this.bar(f, c, bx - 1, by + S, S + 2, 1); this.bar(f, c, bx - 1, by - 1, 1, S + 2); this.bar(f, c, bx + S, by - 1, 1, S + 2);
        this.corners(f, c, X, Y, 7, 3);
        c.globalAlpha = 1;
      },
    };
    return look;
  };
})();
