# FormatReadout

Shows what the audio engine is doing right now: the mode, the source format and what the output device runs at.

- Bit-perfect: `bitperfect` dot and word, then `FLAC 24/96 → SCARLETT 96 KHZ`.
- Audio Lab: `lab` dot and word, then the format and the active effects.
- Lives in the floating player (right side) and on now playing under the time. Mono `data` style, `line` frame.
- The engine provides the text; never show both modes at once.
