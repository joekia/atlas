# English under the romanized line of foreign songs

Status: ready-for-human (the apps are done, Dec 30; the check of the translator is the app session's)

Joey, Dec 29: "Add to the refresh- a check for active translation of foreign songs and write up report on if it's working. Also
English lyrics below the romanji/english phoneticized lyrics of foreign songs"

The app session checks the NAS translator and writes the report. This branch: Mac, iPhone, iPad. Canary only.

## Read in the code on Dec 29, 21:30 (nothing run or looked at yet)

- It is built: `RowSheet` (timed) puts the line, how it sounds, then the English; `Untimed` has the English too.
- Now playing (Mac, iPhone, iPad) and Across the room both pass `withSound` and `withEnglish`. Both are on unless switched off
  (key at the top of the lyrics, and Settings). Each key only shows when the song has such lines.
- The English is Navidrome's own `translation` set, else Atlas's `POST /api/english`, which only answers with what is made already
  (`engine/src/english.rs`, 3 s patience).
- The lyric search shows one of the two under a found line, `found.sound ?? found.english` (`Library/Cards.swift`).

## To check and settle

- Pictures with all three lines: timed and untimed, Mac, iPhone, iPad, old and new look, Across the room.
- A song whose English is not made yet: do the lyrics get it later without the song being started anew? The same after a failed or
  slow answer (`no_english`), and for lyrics kept for offline.
- Lyric search: show both lines, if it stays readable.
- Lines partly in English, a background voice, a long English line on a narrow iPhone.
- What Joey's Canary has for the two switches (`now-sound`, `now-english`; read only).
