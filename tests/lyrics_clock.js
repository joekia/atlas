// The Lyrics page's clock (app/js/lyrics.js, makeClock) on a made-up timer: node tests/lyrics_clock.js app/js/lyrics.js
// Run by tools/nas-check.sh with the node in deepcrate's image. It keeps the song's place between Doctor's answers:
// small differences are eased in without ever going backwards, big ones (a seek) jump, a pause holds still.
const fs = require('fs');
const src = fs.readFileSync(process.argv[2] || 'app/js/lyrics.js', 'utf8');
const body = src.match(/function makeClock\(\) \{[\s\S]*?\n  \}\n/);
const JUMP = +src.match(/\bJUMP = (\d+)/)[1];
let now = 1000, bad = 0, n = 0;
const makeClock = new Function('performance', 'JUMP', body[0] + '; return makeClock;')({ now: () => now }, JUMP);
const check = (name, ok, detail) => { n++; if (!ok) bad++; console.log((ok ? '  ok   ' : '  FAIL ') + name + (ok || detail === undefined ? '' : '  -> ' + detail)); };
const near = (a, b, by = 1) => Math.abs(a - b) <= by;

let c = makeClock();
c.set(10000, now, true, 1); now += 1000;
check('a playing song moves with the clock between answers', near(c.read(), 11000), c.read());
c.set(11000 + 80, now - 80, true, 1);
check('an answer is timed from when it was asked for, not from when it arrived', near(c.read(), 11000), c.read());

// 120 ms behind: catch up at no more than a fifth faster, never jump
c.set(11120, now, true, 1);
let last = c.read(), back = false, fast = false;
for (let i = 0; i < 10; i++) { now += 100; const r = c.read(); if (r < last) back = true; if (r - last > 121) fast = true; last = r; }
check('a little behind: it catches up smoothly, at most a fifth faster', !back && !fast && near(last, 12120), last);
// 120 ms ahead: slow down, never go backwards
c.set(12000, now, true, 1);
last = c.read(); back = false; let slow = false;
for (let i = 0; i < 10; i++) { now += 100; const r = c.read(); if (r < last) back = true; if (r - last < 79) slow = true; last = r; }
check('a little ahead: it slows down and never runs backwards', !back && !slow && near(last, 13000), last);

c.set(60000, now, true, 1);
check('a big difference is a seek: it jumps there at once', near(c.read(), 60000), c.read());
c.set(5000, now, true, 1);
check('a seek backwards jumps too', near(c.read(), 5000), c.read());
c.set(5200, now, false, 1); now += 3000;
check('paused: it holds still', near(c.read(), 5200), c.read());
c.set(5200, now, true, 1); now += 500;
check('played again: it carries on from there', near(c.read(), 5700), c.read());
c.set(5700, now, true, 1.5); now += 1000;
check('a faster playback speed moves it faster', near(c.read(), 7200), c.read());
c = makeClock(); c.set(0, now, false, 1); now += 2000;
check('a new clock starts still', c.read() === 0, c.read());

console.log('  node ' + process.version + ': the lyrics clock, ' + (n - bad) + ' of ' + n + ' checks passed');
process.exit(bad ? 1 : 0);
