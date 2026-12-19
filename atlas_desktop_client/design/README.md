# Music app design system

The look of the new desktop music player for Navidrome and Atlas: a quiet black instrument panel where the album art is the only thing in colour. Built from Joey's moodboard (in Assets) and Atlas's existing rules (dark by default, a condensed display face for headings and big numbers, IBM Plex for text).

## Try the desktop studies

Open the [interactive playground](playground/index.html) to try the new desktop direction. **ATLAS** appears in plain capitals. Orbits opens on a stationary record of 4,348 sample songs, one dot per song, with closed decade rings and IBM Plex Mono labels. Drag to rotate, Shift-drag to pan and scroll to zoom. Try the same gestures in Genres. Switch artists, choose Loved, click the player's cover for timed lyrics or drag the volume and EQ dials horizontally.

**Moodboard → Feature map** connects all 13 web destinations to proposed desktop workflows. The [review guide](playground/README.md) explains the sample data, saved designs, offline file and desktop handoff.

The playground uses its own typography, dark surfaces and navigation. The design rules below describe the earlier system used by the desktop client. They remain in place for that client during design review.

## The idea in one line

**The chrome is an instrument; the art is the light.** Everything the app draws itself is black, bone white and grey, square, ruled with hairlines and labelled in mono. Colour enters only through the music: the album art, the blurred art backdrop on now playing, and three small state colours.

## Visual foundations

- **Ground.** `ground` (#050505) everywhere. Panels step up to `surface-1`, hovers and the player to `surface-2`. No gradients in the chrome.
- **Ink.** `ink` is bone white, not pure white. Secondary text is `ink-muted`; mono labels and coordinates are `ink-faint`, on `ground` or `surface-1` only.
- **Lines, not boxes.** Structure comes from 1px `line` hairlines: frames around panels, rules between rows, corner ticks. No cards with fills, no left-border cards. Controls that must be seen use `line-strong`.
- **Square by default.** `radius-0` for frames, rows and art in lists. Two exceptions: the floating player (`radius-player`) and pill buttons (`radius-pill`).
- **One shadow.** `shadow-float`, on the floating player and the mini player only.
- **State colours.** `bitperfect` (cyan) means untouched audio. `lab` (olive) means Audio Lab is changing the sound. `signal` (red) means live: now playing, recording, errors. They appear as dots, 1px marks and short mono words, never as large fills, and never as button colours.

## The art layer

Now playing fills the window with the current cover, blurred heavily (about 80px) and slowly drifting, with `scrim` over it so text stays readable. When the album has an animated `cover.webp`, the backdrop and the art both use it. This is the one place the app is lush; every other screen stays black and lets the art sit in its square.

## Type

- **Display** (`display-xl`, `display-l`, `display-m`): Agency FB Bold, as in Atlas, uppercase, tight leading. Artist names, album titles, big numbers. An artist can carry its own display font (custom artist fonts, stored in Atlas); it replaces the display face on that artist's pages and on now playing.
- **Text** (`title`, `body`, `small`, `lyric`): IBM Plex Sans.
- **Mono** (`label`, `data`, `data-l`): IBM Plex Mono. Labels are uppercase with 0.12em tracking and often framed by `//` or brackets: `NOW PLAYING // 03 OF 12`, `[ SHUFFLE ]`. Data (times, formats, BPM, key) is always mono.
- Agency FB is not a free web font: its file needs copying from Atlas's `app/fonts/` into `fonts/`. Until then the display face falls back to Barlow Condensed.

## Motion

Slow and smooth, never bouncy: 240ms ease-out for panels and hovers, 600ms for page-to-page transitions where the art moves from grid to album to now playing as one shared element, 20 to 40 seconds for one drift of the backdrop. Lyrics change words on the beat with a 120ms fade. Respect the OS "reduce motion" setting: no drift, cross-fades only.

## Iconography and imagery

Thin, square-ended line icons at 1.5px, in `ink`. Decorative graphics come from the moodboard's language: wireframe globes, point clouds, contour lines and dither, drawn in `line` and `ink-faint`, used sparingly (empty states, the Atlas panel, loading). No photos in the chrome except artist photos from Atlas.

## Voice

Short and plain. Labels are nouns in caps (`QUEUE`, `PLAYING NEXT`); messages are full sentences in sentence case ("Scarlett not found. Playing through the Mac's speakers.").

## Themes of the moodboard

`themes/` holds the moodboard cut into eleven numbered themes, each picture with a code (`3a`). Joey names a theme or a picture when a part of the app is to be redesigned. Atlas web's own look is there too, as themes A1 to A9, from pictures of its pages. See `themes/README.md`.

## Components

- **PlayerBar**: the floating player.
- **FormatReadout**: bit-perfect or Audio Lab, the format and the device rate.
- **TrackRow**: album, playlist and queue rows.
- **Button**: bracket button and pill.
- **LyricLine**: word-by-word lyrics.

The components are CSS classes in `components/bundle.css` (prefix `ma-`), written for the app's plain-JavaScript front end; there is no React bundle.

## Open

- The app's name (this system is titled for now).
- The Agency FB file (above).
