"""The redesign: the home page (app/js/lab.js) and the same two greys on every other page (Joey, Dec 8: "push the
new format to ATLAS", then "less bloat": the home before it, the five page colours and the switch are gone).

  python3 tests/test_lab.py

What has to stay true:
- lab.js is loaded everywhere the other scripts are (the page, the build's list, the NAS loader's list);
- the plain address, #home and #lab all open the home, for everyone; the home before it is gone;
- the loading splash is the new home's black ground and wordmark, so the page does not jump when it arrives;
- the new home is one page from the constellation to the listening calendar, with the system behind all of it;
- its colours are grey (music is the only colour), from black at the top to paper white at the end;
- the system is laid out, and plays counted, in the ways a real library needs (docs/history/lab1-NOTES.md);
- every page wears the design, with no switch: a page is black ('void') or paper white ('paper');
- nothing is loaded from the internet.
Standard library only.
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PASSED, FAILED = [], []


def check(name, ok, detail=""):
    (PASSED if ok else FAILED).append(name)
    print(("  ok   " if ok else "  FAIL ") + name + ("" if ok or not detail else "  -> " + str(detail)))


def read(*parts):
    return open(os.path.join(ROOT, *parts), encoding="utf-8").read()


lab, core, real = read("app", "js", "lab.js"), read("app", "js", "core.js"), read("app", "js", "real.js")
JS = os.path.join(ROOT, "app", "js")
scripts = {f: read("app", "js", f) for f in sorted(os.listdir(JS)) if f.endswith(".js") and f != "sample.js"}
page, css, build = read("app", "index.html"), read("app", "css", "atlas.css"), read("tools", "build.py")

print("\n== The new home's script is loaded wherever the others are")
tags = re.findall(r'<script src="js/(\w+)\.js"></script>', page)
check("the page loads lab.js after wish.js and stats.js's helpers are there before a page is drawn", "lab" in tags and tags.index("wish") < tags.index("lab") < tags.index("stats") < tags.index("main"), tags)
own = [x.strip().strip("'") for x in re.search(r"OWN_JS = \[([^\]]+)\]", build).group(1).split(",")]
nas = [x.strip().strip("'") for x in re.search(r"const SCRIPTS = \[([^\]]+)\]", real).group(1).split(",")]
check("the build copies it", "lab" in own, own)
check("the NAS loader's list matches the build's", nas == [n for n in own if n != "sample"], nas)
check("the page's own list matches the build's", tags == own, (tags, own))

print("\n== Addresses")
m = re.search(r"\[(/\^\(\?:home\|lab[^,]+), 'lab'\]", core)
check("core.js has one route for the home page", bool(m))
route = re.compile(m.group(1).strip("/").replace("\\\\", "\\")) if m else None
check("the plain address and #home open it", route is not None and all(route.match(p) for p in ("", "home")))
check("#lab opens it too", route is not None and bool(route.match("lab")))
check("#lab-d, #label and #home-old do not", route is not None and not any(route.match(p) for p in ("lab-d", "label", "home-old", "homes")))
check("an address nobody knows opens it as well", "return { name: 'lab', params: [], path: '', key: 'home' };" in core)
check("the home before it is gone: no file, no page, no address", not os.path.exists(os.path.join(JS, "home.js"))
      and not any("A.pages.home" in t or "home-old" in t for t in scripts.values()) and "home.js" not in page)
check("what it shared has a home: the quick add and a wanted cover (wish.js), the calendar and the year's facts (stats.js)",
      all(x in scripts["wish.js"] for x in ("A.quickAdd = function", "A.wantCover = ", "A.flyCover = function"))
      and all(x in scripts["stats.js"] for x in ("A.calendar = function", "A.bindCalTips = function", "A.historyTiles = function", "A.listenRange = ")))
check("a MusicBrainz ID or link in the quick add is looked up as itself: no 'as typed' row, the tab follows what it is",
      "const isId = () => A.live &&" in scripts["wish.js"] and "const typedRow = () => (isId() ? '' :" in scripts["wish.js"]
      and "if (rs.is && rs.is !== kind) { setMode(rs.is); return; }" in scripts["wish.js"] and "if (j.is) rows.is = j.is;" in scripts["api.js"]
      and "MusicBrainz has no album, song or artist with that ID." in scripts["wish.js"])
doctor_js, pages_js, real_js = scripts["doctor.js"], scripts["pages.js"], scripts["real.js"]
check("English names Doctor found: a tab on Doctor's page, counted on Home, offered only where a name is still empty",
      "['english', 'English names']" in doctor_js and "['english', c.english, 'English names to check']" in doctor_js
      and "const name = !a.en && x.name ?" in doctor_js and "filter((t) => t && !t.en && x.tracks[t.key])" in doctor_js
      and "D.english = { running: !!en.running" in real_js)
check("using a suggestion saves through the Rename sheet's own call, skipping is Doctor's ignore key, both with Undo",
      "A.setEnglish(x.album, x.name ? x.name.name : null, songs)" in doctor_js and "key = 'english:' + aidOf(k)" in doctor_js
      and "call('ignore', { key }), undo: () => A.api.doctor('unignore', { keys: [key] })" in doctor_js
      and "A.renameAlbum = renameAlbum; A.setEnglish = setEnglish;" in pages_js)
check("the Rename sheet fills suggestions into empty fields only, says where each came from, and saves nothing by itself",
      "value=\"${esc(was.en || sug?.name?.name || '')}\"" in pages_js and "value=\"${esc(t.en || sugSong[t.key]?.name || '')}\"" in pages_js
      and "· suggested, ${esc(A.doc.from(x.src))}" in pages_js and "nothing is saved until you press Save" in pages_js
      and "reading: 'a reading, not a translation'" in doctor_js)
check("the new home registers itself as a page", "A.pages.lab = {" in lab and "theme: 'void'" in lab)
check("it needs the listening history, and its tab is plain Atlas", re.search(r"A\.pages\.lab = \{\s+theme: 'void',\s+title: '',\s+needs: 'listens',", lab) is not None)
check("nothing on it calls it a draft any more", not re.search(r"[Dd]raft", lab.split("(function () {", 1)[1]))
check("Home in the menu is lit on it, and not on the previous home", "(a.dataset.nav === 'home' ? r.name === 'lab' : a.dataset.nav === r.name)" in core)
check("live mode asks for the listening history straight away on it", "if (['home', 'lab', 'stats', 'history'].includes(firstPage)) askListens();" in real)

hist = scripts.get("history.js", "")
check("History is a page of its own: an address, a tile in the menu among the black pages, a heading while it loads, and it waits for the listens",
      "[/^history$/, 'history']" in core and "['history', 'History', '#history'," in core and core.index("['history', 'History'") < core.index("['library', 'Library'")
      and "history: ['void', 'History']" in page and re.search(r"A\.pages\.history = \{\s+theme: 'void', title: 'History', needs: 'listens',", hist) is not None)
asks = hist.replace("A.api.plays(", "")
check("its search and its sessions are worked out in the browser: only the switch for old plays (ndhistory1) asks the NAS anything", "fetch(" not in asks and "A.api" not in asks and "getJSON" not in asks)

slk = scripts.get("soulseek.js", "")
check("Soulseek lives in the Inbox (slskmerge1): no tile of its own, the old addresses lead to the Inbox's Downloads and Search",
      "[/^soulseek(?:-(search))?$/, 'soulseek']" in core and "['soulseek', 'Soulseek'" not in core
      and "['inbox', 'Inbox', '#inbox', 'New downloads, Soulseek search']," in core and "soulseek: 'inbox'" in core
      and re.search(r"A\.pages\.soulseek = \{\s+theme: 'paper',", slk) is not None and "'#inbox-search' : '#inbox-downloads'" in slk
      and "A.slsk.mount(body, view)" in scripts.get("inbox.js", "") and "A.slsk.stats(" in scripts.get("inbox.js", ""))
check("it talks to Atlas only: no key, no port and no address of slskd's in the browser",
      "'api/slskd'" in slk and not re.search(r"X-API-Key|5030|https?://|slskd\.json'", slk))
check("the Wishlist's own finds and Doctor's stuck downloads open its search",
      "A.slsk.find(`${w.artist} ${w.title}`)" in pages_js and "data-w=\"find\"" in pages_js
      and "'stuck-find'(el) { A.slsk.find(el.dataset.q); }," in doctor_js and doctor_js.count("'stuck-find'(el)") == 2)

pl_js, ibx_js = scripts.get("playlists.js", ""), scripts.get("inbox.js", "")
check("Playlists takes a Spotify playlist link (spotplay1): a paste box that reads it, then Import",
      'id="plSp"' in pl_js and "action: 'spotify', url" in pl_js and "action: 'import', id: p.id" in pl_js
      and 'data-import' in pl_js and 'id="plImport"' in pl_js)
check("  it says what couldn't be read: past the first 100, and what was left out",
      "lists only the first 100 songs, so the last" in pl_js and "left out" in pl_js and "readLine(p)" in pl_js)
check("  Spotify is reached by Atlas on the NAS, never by the browser: only links for you to open",
      not re.search(r"fetch\(|XMLHttpRequest|api\.spotify", pl_js) and "A.api.playlistAction" in pl_js
      and "target=\"_blank\" rel=\"noopener\"" in pl_js)
check("  the Navidrome playlist's state comes from Doctor, through Atlas; Navidrome is only linked to",
      "const ndLine = (nd) =>" in pl_js and "`/app/#/playlist/${encodeURIComponent(nd.id)}/show`" in pl_js)
check("every playlist has Import, Apple Music's too (plimport1), and Wishlist alone stays beside it",
      "importing = p.n && (!nd.on || nd.gone);" in pl_js and "if (importing) out.push(`<button class=\"btn\" type=\"button\" id=\"plImport\">" in pl_js
      and "if (p.missing) out.push(`<button class=\"btn${importing || p.spotify ? ' btn--soft' : ''}\" type=\"button\" id=\"plWish\">" in pl_js
      and "if (nd.on && !nd.gone) out.push(`<button class=\"btn btn--soft\" type=\"button\" id=\"plNdOff\">" in pl_js
      and "p.nd && p.nd.on ? ' · in Navidrome' : ''" in pl_js)
api_js = scripts.get("api.js", "")
print("\n== New releases on the home page (releases1)")
check("a New releases section sits between Wanted and the albums that need a fix",
      lab.index('id="labWish"') < lab.index('id="labNew"') < lab.index('id="labIssues"') and 'aria-labelledby="labNewT"' in lab)
check("  its data comes from Atlas (api/releases), never from MusicBrainz in the browser",
      "ask('releases')" in api_js and "musicbrainz.org" not in lab + api_js and "A.api.releases()" in lab)
check("  three tabs: albums and EPs, singles, and what's announced; the last three months",
      "['albums', 'Albums & EPs'], ['singles', 'Singles'], ['coming', 'Coming']" in lab and "relNow() - 90 * DAY" in lab)
check("  Want it puts the release on the wishlist with Undo, marked as from New releases",
      "source: 'releases'" in lab and "A.want.add({ kind: 'album', artist: g.artist, title: g.title" in lab and "run: () => A.want.remove(w.id)" in lab)
check("  one you have links to its album, one on the wishlist says so",
      '`<a href="#album-${esc(g.owned)}">In your library</a>`' in lab and "'<em>On the wishlist</em>'" in lab)
check("  pointing at one lights up its artists' songs in the system", "cos.setSpot(li ? relSpot(li.dataset.arids.split(' ')) : null)" in lab)
check("  Look again now asks Atlas for a pass; the page checks back while it runs",
      "A.api.releasesCheck()" in lab and "ask('releases', { action: 'check' }" in api_js and "relT = setTimeout(loadNew" in lab and "clearTimeout(relT)" in lab)
check("  artists without a MusicBrainz ID are named, not hidden", "no MusicBrainz ID, so Atlas can’t ask about" in lab)
check("  the prototype makes a few up from its own catalogue and says so", "S.catalog.filter(" in lab and "made up for the prototype" in lab)
check("  its rows have no Doctor dot and aren't in Doctor's amber", ".lab__rows--rel li { grid-template-columns: 44px minmax(0, 1fr) auto;" in css
      and ".lab__rows--rel .lab__why { color: var(--muted); }" in css)
check("a playlist link pasted in the Inbox's search goes to the Playlists page instead of to Doctor",
      "if (A.spotifyPlaylist && A.spotifyPlaylist.test(q)) { A.spotifyPlaylist.read(q); return; }" in ibx_js
      and ibx_js.index("A.spotifyPlaylist.test(q)") < ibx_js.index("if (MBID.test(q) || SPOTIFY_LINK.test(q)) fields.id = q;"))

print("\n== The loading splash")
check("it is the home's black ground", '<html lang="en" data-time="void">' in page and '<meta name="theme-color" content="#0A0A0A">' in page)
check("and its wordmark, with the loading line beneath", '<section class="lab lab--boot boot" aria-hidden="true"><div class="lab__mark"><p class="lab__wm">Atlas</p>' in page
      and ".lab__mark h1, .lab__wm {" in css and ".lab--boot .sky__proto { position: static;" in css)
check("the line the build turns into the loading message is still there", '<p class="sky__proto proto">Prototype · sample library</p>' in page)
check("the home is not faded in over it", "(r.name === 'lab' || !!main().querySelector('.boot--page'))" in core)

print("\n== One page, the system behind all of it")
chapters = re.search(r"const CHAPTERS = \[([^\]]+)\]", lab)
check("eight chapters, from the constellation to the listening calendar (New since releases1)",
      bool(chapters) and [c.strip().strip("'") for c in chapters.group(1).split(",")] == ["Constellation", "System", "Album", "Wanted", "New", "Issues", "People", "Listening"])
check("one shape only: the system", "function pSys(" in lab and "pGlobe" not in lab and "pField" not in lab and "lab__switch" not in lab + css)
order = [lab.find(x) for x in ('class="lab__sky"', 'class="lab__hud"', 'class="lab__turn"', 'class="lab__flow"', 'id="labAct"', 'id="labWish"', 'id="labNew"', 'id="labIssues"', 'id="labPeople"', 'id="labListen"', 'id="labHist"')]
check("the sky comes first and every chapter scrolls over it, in order", -1 not in order and order == sorted(order), order)
check("the sky stays put (sticky) while the chapters pass", re.search(r"\.lab__sky \{ position: sticky; top: 0; height: 100svh;", css) is not None
      and re.search(r"\.lab__flow \{[^}]*margin-top: -100svh;", css) is not None)
check("the albums that need a fix can be dealt with where they come up", all(x in lab for x in ("A.doc.fine(k)", "A.doc.wantClean(k)", 'href="#doctor-album-${esc(k)}"', "cos.setMarks(")))
check("with Doctor out of reach it says so instead of 'nothing needs a fix'", "D.offline ? 'Doctor is not answering'" in lab)
check("an album can be added to the wishlist from the page", "A.quickAdd(wishCol" in lab)
check("pointing at a person lights their songs in the system", "cos.setSpot(w ? w.albums.flatMap(" in lab)
check("every song drops onto the day it was last played", "const lastCell = new Int32Array(cos.count).fill(-1);" in lab and "others: 'fade'" in lab)
check("a day or a week can be opened: songs, artists, genres, hours", all(x in lab for x in ("function stretch(from, to)", 'data-mode="day"', 'data-mode="week"', "st.fams", "st.hours", "st.songs")))
check("the calendar can be driven from the keyboard", "ArrowLeft: -7, ArrowRight: 7, ArrowUp: -1, ArrowDown: 1" in lab and 'id="labCal" tabindex="0"' in lab)
check("the page turns white from the followed song's day outward", "circle(${(R * turn).toFixed(1)}px at" in lab
      and re.search(r"\.lab__turn \{[^}]*mix-blend-mode: difference;", css) is not None)
check("the followed song's colour is hidden while the disc inverts it", "lab.style.setProperty('--sw', turn > 0.001 && !white ? '0' : '1')" in lab and ".lab__starnote i { opacity: var(--sw, 1); }" in css)
check("reduced motion skips the opening and the drift", "intro = still ? 1 : 0" in lab and "if (A.reduced)" in lab)

print("\n== Grey, black to paper")
start = css.index("lab: the home page")
block = css[start:]
check("the night and paper colour sets exist", "[data-time='void'] {" in css and "[data-time='paper'] {" in css)
tinted = []
for line in block.splitlines():
    if any(k in line for k in ("--bad", "--warn", "--ok")):
        continue                                    # the three status colours are allowed to be colours
    for h in re.findall(r"#([0-9A-Fa-f]{6})\b", line):
        r, g, b = int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)
        if max(r, g, b) - min(r, g, b) > 12:
            tinted.append("#" + h)
check("every colour in the drafts' styles is a grey", not tinted, tinted)
ink = re.search(r"const INK = \[(\d+), (\d+), (\d+)\], GROUND = '#([0-9A-Fa-f]{6})'", lab)
check("the canvas ink and ground are greys", bool(ink) and len({ink.group(1), ink.group(2), ink.group(3)}) == 1 and len({ink.group(4)[0:2], ink.group(4)[2:4], ink.group(4)[4:6]}) == 1)
check("songs keep their genre colours", "const famPal = db.families.map(([, hex]) => hexRgb(hex));" in lab)
check("genre shares in the listening detail use the genres' own colours", "background:${db.fam(f)[1]}" in lab)

print("\n== Holds up with a real library (lab2)")
# A real sound map is long, thin and bunched up, most songs are recent, and Navidrome's play count is mostly zero.
check("songs sit round their decade by the map's two widest directions, spread out",
      "const spread = (vals) =>" in lab and "Math.atan2(mv[i], mu[i])" in lab and "Math.atan2(gz[i], gx[i])" not in lab)
check("a busy decade gets a wider band", "inRing.map((r) => Math.sqrt(r.length))" in lab)
check("plays come from the listening history where it knows more", "plays: playsOf," in lab
      and "Math.max(t.plays || 0, heard.by.get(t) || 0)" in lab)
check("brightness goes by the logarithm of plays", "Math.log1p(pl[i]) / Math.log1p(maxPlays)" in lab
      and "tracks[i].plays / maxPlays" not in lab)
check("the week is counted back from the newest listen, for the pick and for the song's facts",
      lab.count("from = weekStart()") == 2 and "S.now - 7 * DAY" not in lab)
check("the calendar ends on the newest listen, not on the library's build time", "cal = A.calendar(latest())" in lab)
check("the log says so when Doctor can't be reached", "if (D && D.offline) p('doctor', 'not answering');" in lab)

print("\n== The songs land on the album's rows")
check("the rows are measured where they come to rest, not while they slide into place",
      "const at = atRest(albumEl.querySelector('.lab__albody'), () => sockets(albumEl.querySelectorAll('.lab__tracks li')" in lab
      and "body.style.transform = `translateY(${(1 - alb) * 22}px)`" in lab
      and "const atRest = (el, fn) => { if (!el) return fn(); const was = el.style.transform; el.style.transform = 'none';" in lab)
check("and measured again each time the album starts to open", "if (o <= 0) albumFresh = false; else if (!albumFresh) { albumFresh = true; dockAlbum(); }" in lab)
check("so are the cover and the count's box", "atRest(cov, () => cov.getBoundingClientRect())" in lab and "atRest(countEl, () => countEl.getBoundingClientRect())" in lab)

print("\n== The followed song's tag stays off the page's own words")
check("the page says which words are showing (the headline, then the count) and how big the tag is",
      "tagRoom: () => { const k = heroOn ? heroBox : countOn ? countBox : null; return k ? { keep: k, w: tagW, h: tagH, floor: tagFloor } : null; }," in lab
      and "countOn = count > 0.05; heroOn = hero > 0.05;" in lab and "keepOut: () => (countOn ? countBox : null)," in lab
      and "heroBox = [b.left - c.left, b.top - c.top, b.right - c.left, b.bottom - c.top];" in lab
      and lab.count("tagH = tagEl.offsetHeight") == 2)
check("the tag moves up or down clear of them, whichever is nearer and still on the screen",
      "const up = k[1] - m - room.h - top, down = k[3] + m - top;" in lab
      and "liftTo = upOk && (!downOk || -up <= down) ? up : downOk ? down : up;" in lab)
check("going down, it stays on the screen",
      "const upOk = top + up > 96, downOk = top + down + room.h < Math.min(H - 8, room.floor ?? H);" in lab
      and "tagFloor = c.height - 8;" in lab)
check("it is tested where the page puts it, kept on the screen sideways",
      "const X0 = Math.max(10, Math.min(W - room.w - 10, flipX ? ax0 - room.w : ax0));" in lab
      and "const tx = Math.max(10, Math.min(stageW - tagW - 10, s.flipX ? s.ax - tagW : s.ax));" in lab)
check("it slides there, and is simply there when unseen or with motion off",
      "if (still || introK * lead * tagK < 0.03 || Math.abs(liftTo - lift) < 0.5) lift = liftTo;" in lab
      and "else { lift += (liftTo - lift) * (1 - Math.exp(-dtF * 9)); dirty = true; }" in lab)
check("the leader is drawn to wherever the tag went, and the page puts the tag there",
      "c.lineTo(tx + dx * (r + 20), tagY); c.lineTo(tx + dx * (r + 52), tagY);" in lab and "ay: tagY, flipX, flipY," in lab)

print("\n== The log is scaled to a phone")
narrow = css[css.index("@media (max-width: 900px), (orientation: portrait) {"):]
check("on a narrow screen the log's type scales with the width, so whole lines fit",
      ".lab__log { font-size: clamp(.5625rem, 2.4vw, .75rem); }" in narrow and ".lab__log b { width: 9ch; }" in narrow)
check("upright, it ends above where the wordmark forms",
      "@media (orientation: portrait) {\n  .lab__term { height: max(88px, calc(var(--lab-word, 47svh - 12vw) - max(16px, env(safe-area-inset-top)) - 122px)); }" in css)
check("the page tells the CSS where the wordmark's letters begin, and again once the letters are measured",
      "termEl.style.setProperty('--lab-word', `${Math.round(cos.wordTop())}px`);" in lab
      and "wordTop() { return cyW + wTop * WW; }" in lab and "wTop = (top - w.ch / 2) / w.cw;" in lab
      and "cos.setWord(sampleWord()); measure();" in lab)
check("the desktop log is as it was", ".lab__log { font: 400 .75rem/1.62 var(--mono); color: var(--ink); }" in css
      and "width: min(48vw, 640px); height: min(40svh, 380px);" in css)

print("\n== Following another song is a move, not a cut")
check("the system keeps the angle it is at and turns the short way round to the new song",
      "+ drag * 0.5 + swingNow;" in lab and "swing0 = ((d + Math.PI) % TAU + TAU) % TAU - Math.PI;" in lab
      and "const d = (aa[i] - aa[star]) + time * 0.012 * (aw[i] - aw[star]) + swingNow;" in lab)
check("a longer way round takes longer, and it eases in and out", "swapDur = lerp(0.7, 1.4, Math.abs(swing0) / Math.PI)" in lab
      and "swing0 * (1 - easeIO(swapT / swapDur))" in lab)
check("the bracket glides where the map stays, and closes on the song where the system turns to it",
      "glide = retSeen && inSystem < 0.5;" in lab and "lerp(fromX, px[sp], eR)" in lab and "14 * (1 - eR)" in lab)
check("the old bracket fades where it was", "bracket(px[star0], py[star0], r, introK * (1 - smooth(0, 0.45, tR)));" in lab)
check("the tag changes its words while it is faded out", "if (tagNext !== null && s.swapped) { tagEl.innerHTML = tagNext;" in lab
      and "tagEl.style.opacity = s.seen ? tagA * s.tagK : 0;" in lab and "swapped: tR >= TEXT" in lab)
check("and picks the side it will end on, so it does not change sides on the way", "else if (swapping) { settled(sp); flipX = oX > W - Math.min(360, W * 0.6); flipY = oY < 170; }" in lab)
check("with reduced motion it is still a plain cut", re.search(r"setStar\(i\) \{\s+if \(i < 0 \|\| i >= N \|\| i === star\) return;\s+if \(!still\) \{", lab) is not None
      and "if (moving && !A.reduced) tagNext = tagHTML; else { tagNext = null; tagEl.innerHTML = tagHTML; }" in lab)

print("\n== Every page wears the new design")
themes = sorted(set(re.findall(r"theme: '(\w+)'", "".join(scripts.values()))))
check("a page is black or paper white, nothing else", themes == ["paper", "void"], themes)
check("the stylesheet knows those two and no others", sorted(set(re.findall(r"data-(?:time|hour)='(\w+)'", css))) == ["paper", "void"]
      and css.index("[data-time='void'] {") < css.index("--ground: #0A0A0A") and css.index("[data-time='paper'] {") < css.index("--ground: #F2F2F0"))
check("there is no switch, and no skin to switch", not any(x in page + css + "".join(scripts.values()) for x in ("data-skin", "dataset.skin", "atlas-skin", "skinsw", "setSkin")))
check("a page opened by its own link starts in its grey", "library: ['paper', 'Library']" in page and "wishlist: ['void', 'Wishlist']" in page
      and sorted(set(re.findall(r"\['(\w+)', '", page[page.index("var P = {"):page.index("var p = P[name]")]))) == ["paper", "void"])
check("the night-to-morning scale is gone with the five colours", not any(x in css + "".join(scripts.values()) for x in ("dawn-stops", "menu__scale", "HOUR_ORDER", "A.hour(")))
check("page changes between two pages of the same grey skip the curtain", "tone(prevTheme).ground !== tone(theme).ground" in core)

print("\n== Live lyrics")
lyr, build = scripts["lyrics.js"], read("tools", "build.py")
check("the Lyrics page has an address, a place in the menu and its grey from the first paint",
      "[/^lyrics$/, 'lyrics']" in core and "['lyrics', 'Lyrics', '#lyrics'," in core and "lyrics: ['void', 'Lyrics']" in page
      and "A.pages.lyrics = {" in lyr and "title: 'Lyrics', theme: 'void'" in lyr)
check("it asks Doctor where the song is and for the words, and nothing else",
      sorted(set(re.findall(r"R\.DOC \+ '(/api/[a-z]+)", lyr))) == ["/api/lyrics", "/api/playing"] and "fetch(" not in lyr)
check("the component is handed the words as TTML and nothing about the song to look up",
      "c.ttml = d.ttml" in lyr and "c.setAttribute('no-auto-alternates', '')" in lyr
      and not re.search(r"song-title|song-artist|song-album|music-id|spotify-id|isrc|\.query\b|'query'", lyr))
check("the component is loaded only when the page opens, from the NAS, never by a tag in the page",
      "import(new URL('js/vendor/am-lyrics.js'" in lyr and "am-lyrics" not in page)
check("a player that reports no position is said so in plain words, with a way to line the words up",
      "doesn’t report its place in the song" in lyr and "a pause or a seek won’t be followed" in lyr
      and "setNudge(Math.round(at - clock.read()))" in lyr and 'data-nudge="${STEP}">Earlier' in lyr and 'data-nudge="${-STEP}">Later' in lyr)
import base64, hashlib
vendored = open(os.path.join(JS, "vendor", "am-lyrics.js"), "rb").read()
sri = "sha384-" + base64.b64encode(hashlib.sha384(vendored).digest()).decode()
check("the component in the repo is the published file, byte for byte", ("AM_LYRICS = ('js/vendor/am-lyrics.js', '%s')" % sri) in build, sri)
check("the NAS build takes its fetch away and keeps its licence notice beside it",
      "AM_GUARD = \"const fetch = () => Promise.reject(" in build and "write_bytes(AM_GUARD.encode() + am)" in build
      and "am-lyrics.NOTICE.txt" in build and b"window.fetch" not in vendored and b"globalThis.fetch" not in vendored
      and "Mozilla Public License 2.0" in read("app", "js", "vendor", "am-lyrics.NOTICE.txt"))
built = os.path.join(ROOT, "dist-nas", "js", "vendor", "am-lyrics.js")
if os.path.exists(built):
    got = open(built, "rb").read()
    check("the built copy starts with that line and is otherwise the same file",
          got.startswith(b"const fetch = () => Promise.reject(") and got.split(b"\n", 1)[1] == vendored)
check("the claude.ai copy has no component and says it has no player", not os.path.exists(os.path.join(ROOT, "dist-artifact", "js", "vendor"))
      and "if (!A.live) {" in lyr and "no player" in lyr)

check("every cover drawn for an album with an animated cover is marked, from one place",
      "live: r[17] || 0" in real_js and "${A.liveAttr(item)} alt=" in core and 'return ` data-live="${esc(album.key)}"`;' in core)
check("and the covers the pages draw by hand are marked too",
      [scripts[f].count("A.liveAttr(") for f in ("pages.js", "lab.js", "wish.js")] == [1, 2, 2], [scripts[f].count("A.liveAttr(") for f in ("pages.js", "lab.js", "wish.js")])
check("not with reduced motion or when the browser saves data; the sample copy has no album with one",
      "const LIVE_OK = !A.reduced && !(navigator.connection && navigator.connection.saveData) && 'IntersectionObserver' in window;" in core
      and "if (!album || !album.live || !LIVE_OK) return '';" in core and "live:" not in read("app", "js", "sample.js"))
check("the album's own file only for the big cover on the album and Lyrics pages, the small copy everywhere else",
      "const big = img.clientWidth >= 200 && img.closest('.ahero__art, .live__cover');" in core and "'.webp' + (big ? '' : '?s=1')" in core)
check("the Lyrics page repaints its cover when the album changes, not the song, and loads nothing itself",
      "if (k === coverFor) return;" in lyr and "new Image" not in lyr and "live/" not in lyr)
check("the app's animated-cover test is run by the NAS check", "node_test live_cover.js core.js" in read("tools", "nas-check.sh"))

print("\n== Nothing from the internet")
outside = [u for u in re.findall(r"https?://[^\s\"'<)]+", lab) if not u.startswith("https://music.tail37e969.ts.net/")]
check("lab.js names no address but the NAS's own", not outside, outside)
check("the drafts' styles name no outside address", not re.search(r"https?://|url\(", block))

print()
print("%d passed, %d failed" % (len(PASSED), len(FAILED)))
sys.exit(1 if FAILED else 0)
