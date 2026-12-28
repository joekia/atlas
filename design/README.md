# ATLAS desktop design system

Start with the [desktop handoff](playground/handoff/README.md) for the current review. It includes measured screens, camera formulas, keyboard behaviour, motion tests and the mapping to the existing client. The [Orbits brief](briefs/orbits/README.md) defines the drawing.

## Try the desktop studies

Open the [interactive playground](playground/index.html). Under **Adjust**, choose **Desktop · 4,348** or **Home · 883**. Switch between Rings and Genres, drag to rotate, Shift-drag to pan and scroll to zoom. Use **Songs** to search the whole library. Hover or focus an album track for **Next** and **Add to queue**. The player's cover opens timed lyrics. Volume and EQ use horizontal drags.

**Moodboard → Feature map** connects 13 web destinations to proposed desktop workflows. The [review guide](playground/README.md) covers sample files, saved views and the offline build.

## Existing client baseline

The following rules and [tokens](tokens.json) describe the earlier desktop client system. For the v6 prototype's exact colours, spacing and exceptions, use the handoff above. The client and web pages have no changes in this design review.

## The idea in one line

**The chrome is an instrument; the art is the light.** Everything the app draws itself is black, bone white and grey, square, ruled with hairlines and labelled in mono. Colour enters only through the music: the album art, the blurred art backdrop on now playing, and three small state colours.

## Visual foundations

- **Ground.** `ground` (#050505) everywhere. Panels step up to `surface-1`, hovers and the player to `surface-2`. No gradients in the chrome.
- **Ink.** `ink` is bone white, not pure white. Secondary text is `ink-muted`; mono labels and coordinates are `ink-faint`, on `ground` or `surface-1` only.
- **Lines, not boxes.** Structure comes from 1px `line` hairlines: frames around panels, rules between rows, corner ticks. No cards with fills, no left-border cards. Controls that must be seen use `line-strong`.
- **Square by default.** `radius-0` for frames, rows and art in lists. Three exceptions: the floating player (`radius-player`), pill buttons (`radius-pill`) and the large cover on Now playing (`radius-cover`, 6 px, on every device: Joey, Dec 28, 2026, "can we round the album covers in now playing just a small amount?").
- **One shadow.** `shadow-float`, on the floating player and the mini player only.
- **State colours.** `bitperfect` (cyan) means untouched audio. `lab` (olive) means Audio Lab is changing the sound. `signal` (red) means live: now playing, recording, errors. They appear as dots, 1px marks and short mono words, never as large fills, and never as button colours.

## The art layer

Now playing fills the window with the current cover, blurred heavily (about 80px) and slowly drifting, with `scrim` over it so text stays readable. When the album has an animated `cover.webp`, the backdrop and the art both use it. This is the one place the app is lush; every other screen stays black and lets the art sit in its square.

## Type

- **Display** (`display-xl`, `display-l`, `display-m`): Agency FB Bold, as in Atlas, uppercase, tight leading. Artist names, album titles, big numbers. An artist can carry its own display font (custom artist fonts, stored in Atlas); it replaces the display face on that artist's pages and on now playing.
- **Text** (`title`, `body`, `small`, `lyric`): IBM Plex Sans.
- **Mono** (`label`, `data`, `data-l`): IBM Plex Mono. Labels are uppercase with 0.12em tracking and often framed by `//` or brackets: `NOW PLAYING // 03 OF 12`, `[ SHUFFLE ]`. Data (times, formats, BPM, key) is always mono.
- [The desktop font sheet](../app/ui/fonts.css) already declares Agency FB Bold and IBM Plex locally. Keep the supplied Agency file within its licensed use.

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

## Open decisions

The [implementation plan](../docs/REDESIGN.md) records the proposed rollout. Review each screen with Joey before porting it. The current reference uses ATLAS in capitals and the original three font families.
