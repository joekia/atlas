# PlayerBar

The floating player: a rounded slab that hovers 24px above the bottom of the window, the one soft shape in a square system.

- `surface-2` body, 1px `line` edge, `radius-player`, `shadow-float`. Nothing else in the app is rounded this much or casts a shadow.
- Left: art (album colour shows here), title and artist. Right: the FormatReadout, then controls; play/pause is the only filled control.
- Scrubber: a 2px `line` track with an `ink` fill and mono times.
- The mini player window reuses it at 360px wide, art on top.
- The page provides the art (still `cover.jpg` or animated `cover.webp`).
