# LyricLine

Synced lyrics on now playing, lit word by word.

- Lines in the `lyric` style. Past and future lines: `ink-muted` at 0.5 opacity. The current line: full opacity.
- In the current line, sung words turn `ink`; the word being sung gets a soft glow. The text above is placeholder, not real lyrics.
- Word timing comes from nd-lyrics' TTML through Navidrome; line-only lyrics light the whole line.
- Sits on the art backdrop under `scrim`, left-aligned, max 18 words a line.
