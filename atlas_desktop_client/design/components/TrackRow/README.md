# TrackRow

A square, hairline-ruled row for album tracks, playlists and the queue.

- Grid: number (mono, `ink-faint`), 40px art, title over artist, mono metadata (BPM and key when known), duration.
- Rows are divided by 1px `line` rules, never cards. Hover fills `surface-2`.
- The playing row marks its number in `signal` with a dot; nothing else changes colour.
- Missing songs (owned by nobody yet) use the same row at 0.4 opacity with a bracket button "Get it".
