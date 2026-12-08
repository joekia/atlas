# lab1, lab2: three drafts of the new home (Dec 7, 2026)

Joey asked for a rework of the landing page. In short:

- Keep the dark-to-white change down the page. Lose the blue: about 90% greyscale, "like a command prompt". The
  colours of the music stay.
- One dot, one song: tiny in the galaxy, followed as you scroll, opening into its album, still recognisably the
  star it was. It leaves on the working pages (downloads, an album) and stays on the landing page.
- Agency FB stays large, with small type built beneath it, slashes and brackets, not italic (Anduril).
- Keep the opening constellation. No more planet with a moon: something grander. He wanted ideas.
- A very faint terminal behind it, about a quarter of the screen, showing the services coming together.
- The Atlas name more present, perhaps as the thing the constellation comes out of.
- Later sections (not built yet): the system stays in the background and gets more ordered; the albums that need a
  fix rise out of it and can be fixed by clicking; then the wishlist; then the people behind the records; then every
  dot drops into the listening calendar, and listening history gets richer (click a day or week: songs, counts,
  genres).
- References: neverjustabuilding.org (dots to a galaxy to the full stop of the motto, then graphs), anduril.com
  (dotted globe that moves like sound, marked sites with leader lines, bracketed sub-headers).

Asked which big shape and which song. Answers: "Draft all three", and the song is the most played this week.

## Decisions

- The drafts live on their own page, `#lab`, with the real library. The daily home is untouched until he picks.
- One canvas, one set of dots, three end shapes on a switch (A, B, C at the bottom of the screen; also `#lab-a`,
  `#lab-b`, `#lab-c`; the pick is remembered in the browser):
  - A, ordered system: every song on an orbit for its decade, oldest in the middle, turning slowly.
  - B, giant globe: the top of a dotted globe, the sound map laid over it, songs raised by how much they're played.
  - C, field: the sound map as ground running to a horizon, plays as height.
- The opening: the word ATLAS made of the library's own dots, which let go into the constellation. First visit in a
  browser session takes 3.8 s, later ones 2 s, and scrolling speeds it up.
- The followed song: most played this week, else the last played, else the most played ever. It carries a bracket,
  a leader line and a small tag through every stage. Clicking any dot follows that one instead.
- Scrolling: constellation, then the shape (song count and library totals), then the song (its real listen facts),
  then its album: the cover grows out of the song's dot and the album's other dots land on the track rows.
- The terminal behind is made of true lines only: library counts, map status, last month's imports, Doctor's last
  check, the wishlist, then the last 48 listens one by one. Nothing invented.
- Grey everywhere but the songs: `[data-time='void']` (#0A0A0A, #EDEDED) and `[data-time='paper']` (#F2F2F0,
  #0B0B0B). They are CSS only, not in `HOURS`, so the menu's hour list is unchanged.
- No small label above a heading: detail goes beneath or beside (Impeccable's rule, and Joey's Anduril reference).
- The page ends black to white with "Which one?" and the three choices.

## What shipped

- app/js/lab.js (new), the Lab block at the end of app/css/atlas.css, the route in core.js, the script in
  index.html, real.js and tools/build.py (app 0.6.26), a link in the home page footer ("The new home, three
  drafts").
- tests/test_lab.py: 23 checks (loaded in the same order in all three places, the routes, the plain address still
  the old home, every Lab colour grey, songs keep genre colours, nothing loaded from outside).
- deploy/make_release.py refuses to build while Impeccable's live mode has its lines in app/ (from earlier the same
  day), with tests/test_release_guard.py.

## lab2: what the real library showed (same day)

The sample library hid four things. Looking at the installed page with the real library (a read-only pass-through
to Atlas in a throwaway container, see below) showed them:

- The real sound map is long and thin (widest along y, almost flat along z) and bunched up. The shapes laid songs
  out by x and z, so the system was one clump, the field one thin band. Now the shapes use the map's two widest
  directions, each spread out half by rank and half by position (`spread` in lab.js).
- Most songs are from the 2010s and 2020s. Equal-width decade bands pushed them off the screen. Now a decade's band
  is as wide as the square root of its songs (with a floor), songs sit evenly round their band in the order of
  their direction on the map, and the whole system fits the screen.
- Navidrome's play count is zero for three songs in four; the listening history (181,596 listens) knows better.
  Sizes, heights, the marked sites and "plays" now use whichever is larger, on a log scale (`playsOf`, `heat`).
- "Most played this week" used the library's build time as now, so it missed listens since the last build and
  disagreed with the song's own facts. The Lab counts the week back from the newest listen (`weekStart`).
- Also: the terminal says "doctor not answering" when Doctor can't be reached instead of an empty line, shows no
  time of day for imports (beets keeps the day only), the song's tag has a plate behind it, and on a tall screen
  the followed song is held nearer the top so it stays on screen.

How to look at the installed page without a browser on the NAS: a GET-only pass-through to 127.0.0.1:8030 run with
Atlas's image and `--network container:ix-navidrome-ts-1`, plus gotenberg's Chromium with the same network. Doctor's
API isn't behind it, so the page says Doctor isn't answering. Two traps: headless Chrome resizes the window just
before the screenshot (svh heights change, so a scrolled page lands short), and with reduced motion forced the
app's 0.01 ms transitions never finish under virtual time (a panel made visible stays hidden in the picture).

## Checked, and not

- Looked at in a headless browser against the sample library: opening wordmark, all three shapes at 1440x900 and
  390 wide, the album stage, switching drafts, picking another song, the white ending.
- With the real library (lab2): the opening, all three shapes at 1440x900, the album stage, and 390 wide.
- A headless quirk worth knowing: Chrome resizes the window just before the screenshot, which wipes a canvas. The
  renderer now redraws on resize, which real resizes need too.
- Not checked: a real phone or a real desktop browser, the timed opening with the real library, and how smooth it
  all is. Up to 6,000 songs are drawn
  (3,000 on small screens) plus dust.

## Next, once he picks

Move the pick onto the home page; build the rest of the journey from the brief above; take the blue themes out of
the whole app; remove the old planet and the Lab switch.
