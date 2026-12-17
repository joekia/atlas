# dupes3: the same album in two alphabets isn't "different editions" (Dec 9, 2026)

Doctor 2.19.0 → 2.19.1, app 0.6.43 → 0.6.44. The Atlas server is unchanged.

## What Joey asked

A screenshot of Doctor's duplicate card for Молчат Дома's Монумент and Monument (albums 353 and 360), with
"why cant i merge". Each side said "Doesn't have 1 song the other copy has" (Zvezdy / Звезды), the card said they
were different editions, and there was no Merge button.

## What was found (read-only)

- Both copies have all nine songs, at the same track numbers, with the same lengths, FLAC 24/96, in the same release
  group. One is the release with Cyrillic titles, the other the one with the titles written in Latin letters.
- Eight tracks share a MusicBrainz recording id. Track 6 doesn't: MusicBrainz has Звезды and Zvezdy as two
  recordings (226.0 s each). `has_song` lets recording ids decide when both sides have one, so each copy "lacked"
  the other's track 6, the group counted as different editions, and "Do all" would have skipped it.
- There was never anything to merge. Merge only moves a song into a track number the kept copy doesn't have
  (`fill_ins`), and both copies have 1 to 9. The right button was Keep this one; the card just said the wrong thing.
- The card's other text was wrong for plain duplicates too: with nothing lost and nothing to merge it always said
  "These are different editions (9 and 9 songs)".

## What changed

- `has_song` (doctor/library_doctor.py): when the ids and titles don't match, a song still counts as there if the
  copy has a file at the same disc and track number, with the same length within a second, and the two titles are
  in different alphabets (`title_scripts`: no writing system in common, so they can't be compared). Titles in the
  same alphabet are compared as before, so a clean and an explicit edition, or a re-recording, stay two songs.
- The card (app/js/doctor.js) says "Both copies have the same songs, so there's nothing to merge. Keep the one
  you'd rather have." when no copy lacks anything.
- tests/test_dupes.py: 8 new checks (the Монумент case, a different length, a different track number, no ids on one
  side, same alphabet, a mixed-alphabet title, no lengths).

## Checked before installing

With the new rule run against the library's database (read-only): one duplicate group exists, 353-360, and it is the
only one whose answer changes (each copy lacked one song, now neither does).

## Checked after installing

Doctor 2.19.1 answers for group 353-360: nothing lacking on either side, nothing lost, nothing to merge. The
Duplicates tab (headless, installed app 0.6.44) shows one card with "Both copies have the same songs, so there's
nothing to merge", Keep this one on each side, and no warning lines.
