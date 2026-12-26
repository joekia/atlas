# lyricfind1: finding a song by a line of its words (Dec 25, 2026; Atlas 0.6.69)

Joey, Dec 25: "When is the lyric search going to happen?" The desktop app shows it (Update 66), Atlas finds.

- New: `server/atlas_words.py` and `GET /api/lyrics/search?q=...&by=nd`. The search without `by=nd` answers as before.
- It reads the lyrics Navidrome keeps from the files: 3,407 of 4,849 songs, most with times. Lyrics that only a plugin in
  Navidrome brings are not in there.
- The phrase first; songs whose words have times before those without; words out of order only when they are close together.
- By sound too, for the 200 songs in Russian, Chinese and Japanese. The readings are kept in `atlas/lyric-sounds.json`;
  the first time they take 13 s in the background.
- Two signs are enough in Japanese, Chinese and Korean, three letters elsewhere.
- Measured on the real library: 0.1 to 20 ms a search, 100 MB for the process that held only this.
- Not covered: simplified and traditional Chinese are different signs (by sound they are found alike); Cantonese has no sound.
- To undo: the rollback script of lyricfind1.
