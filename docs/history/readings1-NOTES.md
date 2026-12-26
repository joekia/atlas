# readings1: how lyrics in another script sound (Dec 25, 2026; Atlas 0.6.68)

Joey, Dec 25: "Can we add romanji lyrics under Japanese lyrics like in Apple Music? Same with Chinese/Russian?" The desktop
app shows it, Atlas works it out. Dictionaries and rules, no AI, nothing leaves the NAS.

- New: `server/atlas_readings.py`, its dictionary `server/atlas_readings.dat` (3.5 MB) and `GET` and `POST /api/readings`:
  the lines of one song in, for each line the pieces of its sound and which letters each stands for. Nothing is kept or
  written, and the lines are never in the log. The app keeps the answer with the song's lyrics.
- Japanese (kana, signs and the little words between), Mandarin (without tone marks), Russian and the other Cyrillic
  languages, Korean, Greek. None for Cantonese, Arabic, Hebrew and Thai. The whole song says whether it is Japanese or
  Chinese, so a Japanese line made of signs only is still read as Japanese. Navidrome's own `lang` is often wrong and is
  not used.
- The dictionary is made by `tools/build_readings.py` from IPADIC (Japanese), CC-CEDICT and Unicode's `kMandarin`
  (Chinese). Their licences are in the file, and `NOTES` in the tool says them. It is read at the first question (0.25 s);
  a song then takes 1 to 5 ms.
- Measured on the 255 songs that may have foreign words. 156 have them: 72 in Cyrillic, 62 Chinese, 22 Japanese. Navidrome
  brings the sound for 23 of those; 133 need this. Against Navidrome's own:

  | | first run | after the fixes |
  |---|---|---|
  | Chinese, syllables | 2,325 of 2,363 (98.4%) | 2,355 of 2,363 (99.7%) |
  | Japanese, different lines | 51 of 53 | 53 of 53 |

  The first column is the honest one: the fixes were made on these same songs. Of the 18 Japanese songs nobody else has a
  reading of, 8 of 220 lines were wrong on the first run. Of 94 Chinese lines picked by chance, 2 were.
- Known misses: a word the dictionary has that is two words here ("潇洒地道别" gives "di dao"), sounds sung without a
  meaning, and Russian vowels are written as they are spelled, not as they are said when unstressed.
- To put a word right: `OWN` (Japanese), `NOT` and `PLACES` (Chinese) in the tool, then build the file again; `SUNG`,
  `MUST`, `ENOUGH` and `GROUND` in the module for signs that go by what stands beside them.
- The installer parsed every file as Python, and would have stopped at the dictionary. It now does that for `*.py` only.
- To undo: the rollback script of readings1. The app then shows only what Navidrome has.
