# Atlas 0.6 — design plan (prototype)

Skills: awwwards leads structure, scroll and the map moment. Taste is used only for sizing,
roundness, copy and hover polish (its page-kind rules are skipped: this is a personal app, not a
business site). Joey's own system wins on type: Agency FB Bold for headings, big numbers and
labels; IBM Plex Sans for body. Dark by default; Library, Doctor and Stats are the bright exceptions.

## Brief

- Subject: Atlas, Joey's self-hosted music companion on his NAS (sound map of every song,
  wishlist, library health, people and credits, listening history). Library Doctor moves inside it.
- Audience: one person, on an iPhone and a laptop, opening it often. It has to stay a pleasure on
  the hundredth visit: calm, deliberate, nothing that gets old.
- Job: see the library, fix what's broken, add what's missing, look back at the listening.
- Constraints: everything runs from the NAS, nothing loads from the internet, no cost. The
  prototype runs on a sample library so Joey can judge the feel before the NAS wiring.

## Concept

Three candidates:

| | Idea | Anchor | Signature | O/F/Fe/P |
|---|---|---|---|---|
| A. Name | Atlas is a sky chart of your music. You open it at night to the whole sky of your songs, scroll down through orbit to the ground where the work happens, and arrive at daybreak with your full stats | the name (an atlas of maps; the titan holding the sky), a map that is literally a globe of points, and Joey's own ask for some brighter pages | your songs gather into a moon | 4 / 5 / 4 / 2 |
| B. Material | The library as a record crate you dig through, liner notes as the detail pages | music | records flip as you scroll | 2 / 3 / 4 / 4 |
| C. Formal | Everything is drawn from the same dots: songs, the moon, calendar days, issues | the map is points | dots re-form between sections | 4 / 4 / 2 / 3 |

Pick A. It explains why some pages are bright (they are daylight: the places you work and read)
and gives every home section a place in the sky. One detail is taken from C: the moon is drawn in
dithered dots.

```
Idea:        Atlas is a sky chart of your music: night at the top, daylight where the work is.
Metaphor:    a celestial atlas over a landscape; scroll depth is altitude, page theme is time of day.
Signature:   the sound map (every song a coloured star, drag to spin) gathers into a pale dotted
             moon at the top middle as you scroll, and your counts rise under it.
Emotion:     first 3 seconds: your whole library glowing and slowly turning. Quiet, a little awe.
Motion verb: drift into orbit. Things travel on soft curves and settle; nothing snaps or bounces.
Screenshot:  the dotted moon at the top, the song count set huge beneath it.
```

How the concept reaches every part:
- Home: night sky (map), orbit (moon + counts), the wishlist, current issues as moths drifting in
  the dark (swat them), the people as a small constellation around a search box, the listening
  calendar as the last stars, and the page ends at dawn on "Full stats".
- Page transitions: going to a bright page, daylight rises from the horizon as a growing circle;
  going back to a dark page, night falls from the top the same way. Same-theme pages cross-fade
  with a short drift.
- Connections: a round island of faces seen through a slight sphere lens (2D), like a hemisphere
  of a star chart. Dark.
- Bright pages: Library is paper in daylight, Doctor is a clean clinic, Stats is a pale morning sky.

## Art direction

Palette (by role; the ground and ink switch through one set of variables on `<html data-time>`):

| Role | Night (default) | Paper (Library) | Clinic (Doctor) | Sky (Stats) |
|---|---|---|---|---|
| ground | #07090D | #EFECE6 | #F2F4F6 | #E7EEF5 |
| raised | #0D1118 | #F8F6F2 | #FFFFFF | #F4F8FB |
| card | #121821 | #FFFFFF | #FFFFFF | #FFFFFF |
| ink | #E9ECF0 | #17140F | #10151B | #0F1824 |
| muted | #8E97A3 | #635E55 | #5A6470 | #536273 |
| line | ink at 10% | ink at 12% | ink at 11% | ink at 11% |
| accent | #8EC3F2 (moonlight) | #2A64A3 | #1F5FA8 | #2A64A3 |

Status (Doctor): bad #C33A2E, warn #8C5C00, ok #1D7A52 (all AA on white). Genre families keep
Atlas's existing colours (they are data, not chrome).

Type (Joey's system):
- Agency FB Bold: display lines, every number, labels. Labels in capitals with light tracking,
  used only where they carry information (units, table heads), never as an eyebrow over every heading.
- IBM Plex Sans 400/500/600: everything people read. Body 17 px (16 on phones), line height 1.55.
- Scale: mega clamp(5.5rem, 2rem + 13vw, 14rem); xl clamp(3.25rem, 1.6rem + 5.4vw, 7rem);
  l clamp(2.25rem, 1.5rem + 2.4vw, 3.75rem); m 1.625rem; label 0.95rem.
- Numbers in tabular figures. No text under 13 px.

Shape: round, never chamfered. Radius 12 (controls), 20 (cards), 28 (panels), 40 (sheets),
pills for buttons and inputs, circles for faces. Buttons 52 px tall, inputs 64 px. Tap targets
44 px or more.

Space: 4, 8, 12, 16, 24, 32, 48, 64, 96, 128. Section rhythm varies on purpose (the sky is 2
screens, wishlist and people about 1.3, issues 1.5, the dawn 1).

Motion language: entrances `expo.out` 1.0–1.3 s; travel `expo.inOut` 0.9 s; hover 0.2–0.35 s
`power3.out`. One clock (GSAP ticker drives Lenis and ScrollTrigger). Idle motion is the concept
itself: the map turns, the moon turns, covers and faces drift. Everything rests under reduced
motion, and content is complete without script.

Hover polish (from Taste): buttons step 1 px up and their fill steps toward the ink, press sinks
and scales 0.985; linked cards lift 2 px; covers zoom 1.03 inside their frame; nav and footer
links draw an underline; the focus ring is 2 px in the accent and never animates. Hover only on
fine pointers; every state also on focus and touch.

## Home, screen by screen

```
SKY (2 screens, sticky stage)         WISHLIST (~1.3)                 ISSUES (~1.5)
+-----------------------------+       +-----------------------------+ +-----------------------------+
| atlas                       |       | On your wishlist   6 to get | |  .  [cover]     [cover]  .  |
|        * .  *  .  *         |       | [cov][cov][cov][cov][cov]   | |     17 albums need a fix    |
|     .  * GALAXY *  .        |  ->   |                             | | [Dupes 3][Damaged 9][Miss 4]|
|        *  .  * .            |       |  Have something you want    | | [No cover][Held][Reports]   |
|   drag to spin · scroll     |       |  to add?  ( pulsing input ) | |   Open the full list        |
+-----------------------------+       +-----------------------------+ +-----------------------------+
then: moon at top middle,              results drop under the input    covers drift; tap = squish,
1,034 SONGS huge beneath it            (MusicBrainz matches)           quick menu. Menu button
                                                                       appears top-left here.
PEOPLE (~1.3)                         LISTENING (~1.2)                DAWN (1)
+-----------------------------+       +-----------------------------+ +-----------------------------+
|  (o)     (o)        (o)     |       | Your listening              | |   ground warms to sky       |
|   The people behind your    |       | [calendar of 52 weeks]      | |        FULL STATS  (->)     |
|   records  ( Search... )    |       | busiest hour · top artist   | |  built 05:10 · doctor 04:30 |
|   or open the connections   |       |                             | |  links · rebuild · version  |
+-----------------------------+       +-----------------------------+ +-----------------------------+
```

## Inner pages

- Explore (night): the full map with layers (genre, plays, decade, tempo) and a find box.
- Library (paper): albums as large covers; genre chips, sort, find; album page with the tracklist,
  people and "Report a problem".
- People (night): artists and everyone credited in one list, role chips; person page.
- Connections (night): the island of faces; drag, pinch or scroll to zoom, tap to focus; list view.
- Wishlist (night): quick add, what you added (copy for slskd), top songs you're missing.
- Doctor (clinic): every Doctor page inside Atlas: overview and the plain list of everything to
  fix, your reports, intake, duplicates, duplicate tracks, incomplete, missing files, damaged
  audio, not in beets, Navidrome, trash, and the album fix page.
- Stats (sky): top artists and songs by period, every day, genre drift, listening clock, library
  vs listening, discovery.

Menu: a round button top-left whose three lines turn into an X. It drops a panel of large rounded
tiles (one per page, each with a small live preview). Full-screen sheet on phones. Focus is
trapped inside, Escape closes.

## Genericness test

- A generic build would put a dark hero with a gradient blob and stat cards. Here the hero is the
  library itself, and the stats are what the map turns into.
- A generic build would use one dark theme everywhere. Here the theme is time of day and it is
  motivated per page.
- A generic issues page is a table. Here problems drift like moths and you swat them, with the
  plain list one tap away for real work.

## Build notes (prototype 1, 2026-11-30)

- Prototype: https://claude.ai/artifact/CCPBFycbKGAoBFokyMwBTa (slug 5aab5fab-63a5-45d0-a587-ae18ed423fdd). Sample
  library: 71 real albums, 883 songs, 134 people, 19,211 made-up listens, made-up Doctor problems. Covers are drawn
  in code (shapes only).
- Source: app/ (index.html, css/atlas.css, js/{sample,core,doctor,sky,home,pages,stats,connections,main}.js).
  tools/build.py makes dist-artifact/ (claude.ai) and dist-nas/ (everything local).
- The claude.ai copy loads GSAP 3.15.1, ScrollTrigger and Lenis 1.3.29 from jsDelivr with integrity hashes (byte
  identical to the npm files) and IBM Plex from Google Fonts, because an artifact can only ship files written here.
  Agency FB is copied in from the Joey Design System. The NAS build serves all of it locally.
- Routes are plain hash names, so any view can be bookmarked: #home, #explore, #explore-t123, #library,
  #album-a4, #people, #person-pe-nigel-godrich, #connections, #connections-list, #connections-<id>, #wishlist,
  #doctor, #doctor-<tab>, #doctor-album-a4, #stats.
- The time of day lives on <html data-time="night|paper|clinic|sky"> (the claude.ai viewer may set data-theme).
- Doctor in Atlas: overview, the plain list of every fix, reports, downloads (intake), duplicates, duplicate
  songs, incomplete, no cover, damaged audio, missing files, not in beets, Navidrome, trash, and an album fix
  page. Every button changes the sample in memory and offers Undo; on the NAS each one calls Doctor's API.
- Swat: tap a floating cover, it squishes, then Fix it / It's fine / Get a clean copy. The plain list is always
  one tap away (Open the full list, and #doctor-list).

## QA (pass 2)

- awwwards shoot.mjs on home: 0 console errors, 0 failed requests, no horizontal overflow, no small tap targets,
  0 serious axe violations, skip link first, reduced motion: nothing hidden and nothing moving, idle motion on.
  Desktop LCP 0.1 s, 60 fps. Throttled phone LCP 2.2 s, CLS 0, scroll 48 fps.
- audit.mjs: 0 FAIL. The SEO warnings (canonical, og tags, robots, sitemap, JSON-LD) are skipped on purpose:
  this is a private app, marked noindex.
- copy-lint: 0 FAIL. Stat strips are the product (counts are what the page is for).
- Keyboard: menu traps focus, Escape closes menu, sheets and popovers, back button closes a sheet.
- Tested by hand in headless Chrome at 1440 and 390: every page, quick add (fly into the wishlist row), swat,
  report form, search, menu, day/night curtain, Connections focus, Doctor actions with Undo.
- Self-scored, not an outside reviewer (no subagent was asked for): Design 8, Usability 7.5, Creativity 8,
  Content 7.5, about 7.8 overall. Weakest spots: the people section's lower half is sparse on desktop; the
  Explore legend wraps to three lines on phones; phone scroll is 48 fps throttled, not 60.

## NAS stages (after Joey approves the look)

Each stage ships as a tested package with a sha guard, a backup, a check command and a rollback, one command.

1. Doctor JSON API at /doctor/api/* inside the Doctor container: GET state (run, counts, issues by album,
   intake, Navidrome, trash, reports, fixed) first, read-only. Then the actions the prototype shows, behind the
   same Origin check as the wants API. The old /doctor/ pages stay as a backup for a few weeks.
2. Atlas server: /api/mb/search (MusicBrainz release groups, server-side, 1 request a second, cached),
   /api/cover/<mbid> (Cover Art Archive, cached under /config/beets/atlas/covers), /api/art/<album> (the real
   cover.jpg from the album folder), and the wants API from 0.5.2 (wish-0.5.2 folds into this install).
3. Front end: loaders that replace sample.js with Atlas's own build files and Doctor's API in the same shapes;
   local GSAP, Lenis and fonts; install at /atlas/ on music.tail37e969.ts.net.
