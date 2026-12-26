# english-lyrics: English under foreign lyrics (Dec 26, 2026; Atlas 0.6.71)

Joey, Dec 25: "can we bundle the Lyric search with adding english translation in the lyrics?" On Dec 26, asked about Gemma on the NAS
as its own app: "Yes, install it". The yes covers that app, its model and the English for the foreign songs, nothing else on the NAS.

- The trial, with its counts: `docs/english-lyrics-trial.md`. Languages: Japanese, Chinese (Mandarin), Russian, Swedish, Spanish, French.
- About 200 different lyrics need it, some only for the foreign lines in them. 15 to 25 s a song on 6 threads.
- The app: `/mnt/Main/apps/atlas-english/` with `model/` (4.6 GB) and `run/english.py`. No network, no port, every capability dropped,
  the lowest share of the processor. It reads and writes `atlas/english/` and nothing else.
- To stop it: Stop on the app `atlas-english` in TrueNAS. What is made stays and is still shown. To take it away: delete the app and
  the folder `/mnt/Main/apps/atlas-english`. Atlas then says "waiting" for songs that have none yet.
- To undo Atlas's part: the rollback script of englyrics1.
- The first form for the answers left out the space after a colon, and every line began with a comma. The helper now refuses such an answer.

## englist1 (Atlas 0.6.73)

Joey, Dec 26, in the main chat, about finding a foreign song by its English words: "Yes, build it". With `&english=1` the search gives
the English finds in a list of their own, `"english": {"total", "results"}`. Before, they stood among what is sung, 40 at most: "love"
is sung in some 1,100 songs, so an English find never got in. No player had asked for them yet. Without `&english=1` nothing changed.
A translation rarely has somebody's exact words in a row, so the words near each other count too, last. To undo: `rollback-englist1.sh`.
