// What the Inbox asks before Replace puts more than one album in the trash (app/js/inbox.js, replaceAsk; samename1):
// node tests/inbox_replace.js app/js/inbox.js. Run by tests/run.py and tools/nas-check.sh.
const fs = require('fs');
const src = fs.readFileSync(process.argv[2] || 'app/js/inbox.js', 'utf8');
const from = src.indexOf('  const allDups ='), to = src.indexOf('  // (end of replaceAsk');
let bad = 0;
const check = (name, ok, detail) => { if (!ok) bad++; console.log((ok ? '  ok   ' : '  FAIL ') + name + (ok || detail === undefined ? '' : '  -> ' + JSON.stringify(detail))); };
check('the code is where the test looks', from > 0 && to > from);
const { allDups, replaceAsk } = new Function(src.slice(from, to) + '\nreturn { allDups, replaceAsk };')();
const green = { id: 413, albumartist: 'Weezer', album: 'Weezer', year: 2001, tracks: 1 }, blue = { id: 139, albumartist: 'Weezer', album: 'Weezer', year: 1994, tracks: 10 };
check('one album to replace: the page names it already, no question', replaceAsk([green], 14) === '' && replaceAsk([], 14) === '');
const q = replaceAsk([green, blue], 14);
check('two: each with its year and number of songs', q.includes('Weezer — Weezer (2001, 1 song)') && q.includes('Weezer — Weezer (1994, 10 songs)'), q);
check('  how many, and how long the trash keeps them', q.startsWith('This puts 2 albums you have in the trash (kept 14 days)') && q.endsWith('Replace them all?'), q);
check('an album without a year says so', replaceAsk([Object.assign({}, blue, { year: 0 }), green], 14).includes('(no year, 10 songs)'));
check('every album in the folder counts, and one named twice counts once', allDups([[green, blue], [], [blue]]).map((d) => d.id).join() === '413,139', allDups([[green, blue], [], [blue]]));
const imp = src.slice(src.indexOf("if (a === 'import') {"), src.indexOf("if (a === 'restore')"));
check('Import asks before it sends, stops on a no, and tells Doctor which albums were named',
  /if \(ask && !confirm\(ask\)\) return;[\s\S]*act\('inbox_import'/.test(imp) && imp.includes('replace: old.map((d) => d.id)'), imp);
console.log(bad ? `\n${bad} failed` : '\nall passed');
process.exit(bad ? 1 : 0);
