// The album page's link to the ID beets matched the album to (app/js/pages.js, idLink; mbidlink1): node tests/album_id.js app/js/pages.js
// Run by tests/run.py and tools/nas-check.sh. A MusicBrainz release links to musicbrainz.org, a Spotify album (beets'
// Spotify plugin puts its 22-letter ID in the same field) to Spotify, and anything else gets no link at all.
const fs = require('fs');
const src = fs.readFileSync(process.argv[2] || 'app/js/pages.js', 'utf8');
const from = src.indexOf('  const MB_RELEASE ='), to = src.indexOf('  A.albumIdLink = idLink;');
let bad = 0;
const check = (name, ok, detail) => { if (!ok) bad++; console.log((ok ? '  ok   ' : '  FAIL ') + name + (ok || detail === undefined ? '' : '  -> ' + JSON.stringify(detail))); };
check('the link code is where the test looks', from > 0 && to > from);
const idLink = new Function(src.slice(from, to) + '\nreturn idLink;')();
const MB = '632db411-6199-4033-aea7-7e75fdd9c65f';
let h = idLink(MB);
check('a MusicBrainz release: its page, with the ID to read', h.includes(`href="https://musicbrainz.org/release/${MB}"`) && h.includes(`<code>${MB}</code>`), h);
check('  in a new tab, telling nobody where from', h.includes('target="_blank"') && h.includes('rel="noopener noreferrer"'), h);
h = idLink(MB.toUpperCase());
check('  an ID in capitals is linked in small letters', h.includes(`/release/${MB}"`), h);
h = idLink('6biZ0pplUcBm0kKxqxagmp');
check('a Spotify album: Spotify\'s page, its ID kept as it is', h.includes('href="https://open.spotify.com/album/6biZ0pplUcBm0kKxqxagmp"') && h.startsWith('<a') && h.includes('Spotify'), h);
for (const odd of ['', null, undefined, 'not-an-id', MB + '"><script>', '"><img src=x onerror=alert(1)>', MB.slice(0, 35)]) {
  check('no link for ' + JSON.stringify(odd), idLink(odd) === '', idLink(odd));
}
console.log(bad ? `\n${bad} failed` : '\nall passed');
process.exit(bad ? 1 : 0);
