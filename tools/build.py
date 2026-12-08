"""Build Atlas 0.6 front end variants from app/.
   artifact: for the claude.ai prototype (libraries from jsDelivr with integrity hashes, Plex from Google Fonts,
             Agency FB copied in from the Joey Design System).
   nas:      for the NAS (everything local, nothing from the internet)."""
import re, shutil, sys, pathlib
ROOT = pathlib.Path(__file__).resolve().parent.parent
APP = ROOT / 'app'
VENDOR = [
    ('js/vendor/gsap.min.js', 'https://cdn.jsdelivr.net/npm/gsap@3.15.1/dist/gsap.min.js', 'sha384-3vCAhD+a3BOliP3QqjQINn6ZWiZxoqu0WFxX5ZQZgqekDZuSb1mJBrrLMmu94H8f'),
    ('js/vendor/ScrollTrigger.min.js', 'https://cdn.jsdelivr.net/npm/gsap@3.15.1/dist/ScrollTrigger.min.js', 'sha384-H2WL1iy/jKQQ7MTHU2hskZKNHTYWWD/KgKE1vCNnaWY8An2ESTh23KN/fTp8XS3j'),
    ('js/vendor/lenis.min.js', 'https://cdn.jsdelivr.net/npm/lenis@1.3.29/dist/lenis.min.js', 'sha384-OHGPFWKcc+jP8Q7LpOJtmcyBSz6L1L/nH2wKWNQ456cvisoFPacxtBsDQPmwEjLu'),
]
OWN_JS = ['sample', 'core', 'api', 'doctor', 'sky', 'home', 'lab', 'pages', 'stats', 'connections', 'inbox', 'playlists', 'main']
VERSION = '0.6.32'
SITE = 'https://music.tail37e969.ts.net/atlas/'

def build(kind):
    out = ROOT / ('dist-' + kind)
    if out.exists(): shutil.rmtree(out)
    (out / 'js').mkdir(parents=True); (out / 'css').mkdir()
    html = (APP / 'index.html').read_text()
    css = (APP / 'css/atlas.css').read_text()
    for n in OWN_JS + (['real'] if kind == 'nas' else []):
        if kind == 'nas' and n == 'sample': continue
        shutil.copy(APP / f'js/{n}.js', out / f'js/{n}.js')
    if kind == 'artifact':
        for local, url, sri in VENDOR:
            html = html.replace(f'<script src="{local}"></script>', f'<script src="{url}" integrity="{sri}" crossorigin="anonymous"></script>')
        html = html.replace('<link rel="preload" href="fonts/AgencyFB-Bold.woff2" as="font" type="font/woff2" crossorigin>',
            '<link rel="preload" href="fonts/AgencyFB-Bold.ttf" as="font" type="font/ttf" crossorigin>\n'
            '<link rel="preconnect" href="https://fonts.googleapis.com">\n<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>\n'
            '<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono&family=IBM+Plex+Sans:ital,wght@0,400;0,500;0,600;1,400&display=swap">')
        html = html.replace('<link rel="preload" href="fonts/IBMPlexSans-Regular.woff2" as="font" type="font/woff2" crossorigin>\n', '')
        css = re.sub(r"@font-face \{ font-family: 'IBM Plex (Sans|Mono)';[^\n]*\n", '', css)
        css = css.replace("src: url(../fonts/AgencyFB-Bold.woff2) format('woff2'), url(../fonts/AgencyFB-Bold.ttf) format('truetype');", "src: url(../fonts/AgencyFB-Bold.ttf) format('truetype');")
        assert 'js/vendor' not in html and 'IBM Plex Sans\'; src' not in css
    else:
        (out / 'js/vendor').mkdir(); (out / 'fonts').mkdir()
        block = re.search(r'<script src="js/sample.js"></script>\n(<script src="js/\w+.js"></script>\n)+', html)
        assert block and 'js/main.js' in block.group(0)
        html = html.replace(block.group(0), f'<script src="js/real.js?v={VERSION}"></script>\n')
        # On the NAS real.js loads the other scripts itself, from its own list: it has to match OWN_JS (playlists1 missed this).
        listed = re.search(r"const SCRIPTS = \[([^\]]+)\]", (APP / 'js/real.js').read_text())
        want = [n for n in OWN_JS if n != 'sample']
        got = [x.strip().strip("'") for x in listed.group(1).split(',')] if listed else None
        assert got == want, f'app/js/real.js loads {got}; it has to load {want} (tools/build.py OWN_JS without sample)'
        html = html.replace('<p class="sky__proto proto">Prototype · sample library</p>', '<p class="sky__proto boot__msg" role="status">Loading your library…</p>')
        html = html.replace('<link rel="stylesheet" href="css/atlas.css">', f'<link rel="stylesheet" href="css/atlas.css?v={VERSION}">')
        # link previews (tailnet only: the address is the NAS's own) and the canonical address
        html = html.replace('<title>Atlas</title>', '<title>Atlas</title>\n' + '\n'.join([
            f'<link rel="canonical" href="{SITE}">',
            '<meta property="og:type" content="website">', '<meta property="og:site_name" content="Atlas">',
            '<meta property="og:title" content="Atlas: your music library as a sky of songs">',
            '<meta property="og:description" content="Every song in the library as a star, with the wishlist, Doctor\'s fixes, the people behind the records and every listen.">',
            f'<meta property="og:image" content="{SITE}img/og.png">', '<meta property="og:image:width" content="1200">', '<meta property="og:image:height" content="630">',
            '<meta property="og:image:alt" content="Atlas: the library as a planet of songs on a night sky">',
            '<meta name="twitter:card" content="summary_large_image">']))
        assert 'sample.js' not in html and 'boot__msg' in html and 'og:image' in html
        for local, _, _ in VENDOR: shutil.copy(APP / local, out / local)
        for f in (APP / 'fonts').iterdir(): shutil.copy(f, out / 'fonts' / f.name)
        shutil.copy(APP / '404.html', out / '404.html')
        (out / 'img').mkdir(); shutil.copy(APP / 'img/og.png', out / 'img/og.png')
    (out / 'index.html').write_text(html); (out / 'css/atlas.css').write_text(css)
    print(kind, sorted(str(p.relative_to(out)) for p in out.rglob('*') if p.is_file()))

for k in (sys.argv[1:] or ['artifact', 'nas']): build(k)
