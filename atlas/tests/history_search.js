// The History page's search and its listening sessions (app/js/history.js): node tests/history_search.js app/js/history.js
// Run by tools/nas-check.sh with the node in deepcrate's image. "Now" is Thursday, Dec 10, 2026, 3 pm, wherever this runs.
const fs = require('fs');
const src = fs.readFileSync(process.argv[2] || 'app/js/history.js', 'utf8');
const body = src.slice(src.indexOf('  const MONTH_NAMES ='), src.indexOf('  /* ---------------------------------------------------------------- end of reading a search */'));
const { readQuery, sessionsOf } = new Function(body + '\nreturn { readQuery, sessionsOf };')();
let bad = 0, n = 0;
const check = (name, ok, detail) => { n++; if (!ok) bad++; console.log((ok ? '  ok   ' : '  FAIL ') + name + (ok || detail === undefined ? '' : '  -> ' + JSON.stringify(detail))); };
const sec = (y, m, d, h = 0, mi = 0) => new Date(y, m - 1, d, h, mi).getTime() / 1000;
const NOW = sec(2026, 12, 10, 15), fold = (s) => String(s).toLowerCase();
const read = (q) => readQuery(q, NOW, [2018, 2026], fold);
const labels = (q) => read(q).read.map((r) => r.label);
const span = (q) => { const f = read(q); return [f.from, f.to]; };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const inWin = (q, h, mi) => read(q).times.every((wins) => wins.some(([x, y]) => { const mn = h * 60 + mi; return x <= y ? mn >= x && mn < y : mn >= x || mn < y; })) && read(q).times.length > 0;

console.log('Names');
let f = read('ok computer');
check('plain words are words: each has to be in the song', same(f.words, ['ok', 'computer']) && !f.read.length && f.from === -Infinity && f.to === Infinity, f);
check('words in quotes stay together', same(read('"ok computer" radiohead').words, ['ok computer', 'radiohead']));
check('a number that is no year there are listens for is a word', same(read('1979').words, ['1979']) && same(read('2112 rush').words, ['2112', 'rush']) && !read('1979').read.length);
check('short month and day names alone are words (dec, sun, mon)', same(read('dec sun mon').words, ['dec', 'sun', 'mon']) && !read('dec sun mon').read.length);
check('"last" and "this" are words unless a week, month, year or weekday follows', same(read('last christmas').words, ['last', 'christmas']) && same(read('this charming man').words, ['this', 'charming', 'man']));
check('"to" between words is a word', same(read('how to disappear').words, ['how', 'to', 'disappear']));

console.log('Dates');
check('a day, written four ways', [['dec 9 2024'], ['december 9th, 2024'], ['9 dec 2024'], ['2024-12-09'], ['12/9/2024'], ['12/9/24']].every(([q]) => same(span(q), [sec(2024, 12, 9), sec(2024, 12, 10)]) && same(labels(q), ['Dec 9, 2024'])), labels('9 dec 2024'));
check('a month and a year', same(span('dec 2024'), [sec(2024, 12, 1), sec(2025, 1, 1)]) && same(span('2024-12'), span('december 2024')) && same(labels('dec 2024'), ['December 2024']));
check('a year there are listens for', same(span('2024'), [sec(2024, 1, 1), sec(2025, 1, 1)]) && same(labels('2024'), ['2024']) && !read('2024').words.length);
check('a day with no year is that day every year', same(read('dec 9').every, [{ m: 11, d: 9 }]) && same(read('12/9').every, [{ m: 11, d: 9 }]) && same(labels('9 dec'), ['Dec 9, every year']));
check('a month name alone is that month every year', same(read('december').every, [{ m: 11 }]) && same(read('may').every, [{ m: 4 }]) && same(labels('may'), ['May, every year']));
check('a weekday is every one of them', same(read('friday').every, [{ wd: 5 }]) && same(labels('friday'), ['Fridays']));
check('today and yesterday', same(span('today'), [sec(2026, 12, 10), sec(2026, 12, 11)]) && same(span('yesterday'), [sec(2026, 12, 9), sec(2026, 12, 10)]) && same(labels('yesterday'), ['Yesterday · Dec 9, 2026']));
check('last friday is the one before today, and last thursday is a week ago', same(span('last friday'), [sec(2026, 12, 4), sec(2026, 12, 5)]) && same(span('last thursday'), [sec(2026, 12, 3), sec(2026, 12, 4)]));
check('this week and last week run Sunday to Saturday', same(span('this week'), [sec(2026, 12, 6), sec(2026, 12, 13)]) && same(span('last week'), [sec(2026, 11, 29), sec(2026, 12, 6)]) && same(labels('last week'), ['Last week · Nov 29 – Dec 5']));
check('this month, last month, last year', same(span('this month'), [sec(2026, 12, 1), sec(2027, 1, 1)]) && same(span('last month'), [sec(2026, 11, 1), sec(2026, 12, 1)]) && same(span('last year'), [sec(2025, 1, 1), sec(2026, 1, 1)])
  && same(labels('last month'), ['Last month · November 2026']));
check('last month in January is December of the year before', same(readQuery('last month', sec(2026, 1, 15), [2018, 2026], fold).read.map((r) => r.label), ['Last month · December 2025']));
check('a date that does not exist is words', !read('feb 30').read.length && !read('2024-13-01').read.length && !read('13/40').read.length);
check('on and in before a date are dropped', same(read('radiohead in 2024').words, ['radiohead']) && same(read('on dec 9 2024').words, []) && same(read('in rainbows').words, ['in', 'rainbows']));
check('since, after, before, until', same(span('since june 2024'), [sec(2024, 6, 1), Infinity]) && same(span('after june 2024'), [sec(2024, 7, 1), Infinity])
  && same(span('before 2020'), [-Infinity, sec(2020, 1, 1)]) && same(span('until 2020'), [-Infinity, sec(2021, 1, 1)]) && same(labels('since june 2024'), ['Since June 2024']));
check('since a day with no year is since its last one', same(span('since dec 1'), [sec(2026, 12, 1), Infinity]) && same(span('since dec 20'), [sec(2025, 12, 20), Infinity]));
check('from one date to another', same(span('dec 1 2024 to dec 9 2024'), [sec(2024, 12, 1), sec(2024, 12, 10)]) && same(span('from 2023 to 2024'), [sec(2023, 1, 1), sec(2025, 1, 1)])
  && same(labels('dec 1 2024 to dec 9 2024'), ['Dec 1, 2024 – Dec 9, 2024']) && !read('from 2023 to 2024').words.length);
check('with no years: the latest such stretch, across New Year too', same(span('dec 1 to dec 9'), [sec(2026, 12, 1), sec(2026, 12, 10)]) && same(span('dec 1 to dec 20'), [sec(2026, 12, 1), sec(2026, 12, 21)])
  && same(span('november to january'), [sec(2026, 11, 1), sec(2027, 2, 1)]) && same(span('nov 2024 to january'), [sec(2024, 11, 1), sec(2025, 2, 1)]) && same(span('november to jan 2025'), [sec(2024, 11, 1), sec(2025, 2, 1)]));
check('two dates narrow each other', same(span('2024 december'), [sec(2024, 1, 1), sec(2025, 1, 1)]) && same(read('2024 december').every, [{ m: 11 }]) && same(read('friday december').every, [{ wd: 5 }, { m: 11 }]));

console.log('Times');
check('9pm is that hour', inWin('9pm', 21, 0) && inWin('9pm', 21, 59) && !inWin('9pm', 22, 0) && !inWin('9pm', 20, 59) && !inWin('9pm', 9, 30) && same(labels('9pm'), ['9 PM – 10 PM']) && same(labels('9 pm'), ['9 PM – 10 PM']));
check('12am and 12pm', inWin('12am', 0, 30) && !inWin('12am', 12, 30) && inWin('12pm', 12, 30) && inWin('11pm', 23, 59) && !inWin('11pm', 0, 0));
check('9:30pm is ten minutes either side', inWin('9:30pm', 21, 20) && inWin('9:30pm', 21, 40) && !inWin('9:30pm', 21, 41) && !inWin('9:30pm', 21, 19) && same(labels('9:30 pm'), ['Around 9:30 PM']));
check('21:30 is the same, and 9:30 with no am or pm is both', inWin('21:30', 21, 30) && !inWin('21:30', 9, 30) && inWin('9:30', 9, 30) && inWin('9:30', 21, 30) && same(labels('9:30'), ['Around 9:30, AM or PM']));
check('around midnight wraps', inWin('0:05', 23, 56) && inWin('0:05', 0, 15) && !inWin('0:05', 0, 16));
check('a stretch of the day, five ways', ['9pm to 11pm', '9pm-11pm', '9-11pm', '21:00-23:00', '9 to 11pm', 'from 9pm to 11pm'].every((q) => inWin(q, 21, 0) && inWin(q, 22, 59) && !inWin(q, 23, 0) && !inWin(q, 20, 59) && same(labels(q), ['9 PM – 11 PM']) && !read(q).words.length), labels('9 to 11pm'));
check('a stretch past midnight', inWin('10pm to 2am', 23, 30) && inWin('10pm to 2am', 1, 59) && !inWin('10pm to 2am', 2, 0) && !inWin('10pm to 2am', 12, 0));
check('after 9pm, before 6am', inWin('after 9pm', 23, 59) && inWin('after 9pm', 21, 0) && !inWin('after 9pm', 20, 59) && inWin('before 6am', 5, 59) && !inWin('before 6am', 6, 0) && same(labels('after 9pm'), ['After 9 PM']));
check('a bare number is no time, nor is 25:00', !read('9').read.length && !read('25:00').read.length && !read('9:75').read.length && !read('13pm').read.length);

console.log('Together');
f = read('radiohead dec 9 2024 at 9pm');
check('a name, a day and an hour', same(f.words, ['radiohead']) && same([f.from, f.to], [sec(2024, 12, 9), sec(2024, 12, 10)]) && f.times.length === 1 && same(f.read.map((r) => r.label), ['Dec 9, 2024', '9 PM – 10 PM']), f);
check('what it understood says where it was in the text', (() => { const q = 'creep last friday 9pm', r = read(q).read; return r.length === 2 && q.slice(r[0].a, r[0].b) === 'last friday' && q.slice(r[1].a, r[1].b) === '9pm'; })());
check('in quotes, a date is words', same(read('"may"').words, ['may']) && !read('"may"').read.length && same(read('"last friday" night').words, ['last friday', 'night']) && same(read('"2024"').words, ['2024']));
check('an open quote does not break it', same(read('"ok comp').words, ['ok comp']));
check('nothing typed asks for nothing', same(read('   '), { words: [], from: -Infinity, to: Infinity, every: [], times: [], read: [] }));

console.log('Sessions');
const ts = [0, 200, 400, 400 + 240 + 1800, 400 + 240 + 1800 + 240 + 1801, 9000, 9000];
let s = sessionsOf(ts, () => 240);
check('a new session starts after more than half an hour of silence, counted from the end of the song', same(s.first, [0, 4, 5]) && same([...s.of], [0, 0, 0, 0, 1, 2, 2]), [s.first, [...s.of]]);
s = sessionsOf([0, 3000, 6000], (i) => (i === 0 ? 2400 : 100));
check('a long song does not end a session', same(s.first, [0, 2]), s.first);
check('no listens, no sessions', same(sessionsOf([], () => 0).first, []));

console.log('\n' + (n - bad) + ' passed, ' + bad + ' failed');
process.exit(bad ? 1 : 0);
