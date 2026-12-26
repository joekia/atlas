# repair1: repairing one song (Dec 25, 2026; Atlas 0.6.70, Doctor 2.24.0, Inbox 2.16.0, Intake 2.6)

Joey said yes to the draft (`atlas_app/fixes-draft/REPAIR.md`, `repair.jpg`) on Dec 25. The desktop app has the card.

- Doctor listens to the end of every song that is too short: "breaks" or "quiet" (louder or softer than -42 dB in the last
  quarter of a second). The four songs on Fixes that day are all quiet, as the draft found by ear.
- Atlas searches Soulseek for one song and lists the copies of the right length (within 3 s), in the same kind of file. One
  file is asked for. Doctor takes it by its exact size, so it never reaches the Inbox.
- Doctor plays the new file through and compares its sound with the old one's: pitches ten times a second, six pieces of 20 s,
  at speeds from -6% to +6% (vinyl). Measured on the library: 28 pairs of one recording in two editions 0.96 to 1.0; 14 songs
  played 1.5 to 3% off 0.88 to 0.96; other takes and live versions up to 0.84; 70 pairs from one album up to 0.69. From 0.87 it
  is the same song, under 0.72 another one, in between Doctor can't tell and says so.
- The swap: all tags and pictures of the old file on the new one (its own loudness tags stay), the old one gets a second name
  in the trash, the new one is renamed over it. beets is told the length and the format, nothing else.
- Proven with a throwaway Navidrome 0.65 (`tests/navidrome/repair.sh`): the same id, heart, stars, plays and both places in a
  playlist after the swap, after Undo, and for an MP3.
- Not done: another kind of file (an MP3 for a FLAC). It would have another name.
- The times in timed lyrics stay those of the old file. If the new copy starts a moment later, so do they.
- To undo one repair: Undo, or Restore in the trash, for 14 days. To undo the release: rollback-repair1.sh. Undo open repairs first
  if they should come back by themselves; the files are in the trash either way.
