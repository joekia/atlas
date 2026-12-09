# merge1: merging an Inbox folder into an album you have (Dec 9, 2026)

Doctor 2.19.1 → 2.19.2, Inbox 2.8.4 → 2.9.0, app 0.6.44 → 0.6.45. The Atlas server is unchanged.

## What Joey asked

A screenshot of two Inbox rows, "M83 — Hurry Up, We're Dreaming" (1 file, 21 tracks missing) and "The Neighbourhood —
I Love You." (2 files, 9 tracks missing), both with "Couldn't import …: nothing was imported: it duplicates an album
you already have and you chose to skip it", and: "Give me an option to merge on import".

## What was found (read-only)

- The Inbox already had the choice (replace, keep both, merge, skip), in a panel that shows when the lookup says you
  have the album. The lookup's answer was saved with it. Both folders were looked up (Dec 8 20:49, Dec 9 01:16)
  before their albums came into the library (358 at Dec 9 10:32, 371 at 10:51), so the saved answer was "no copies",
  the panel never showed, the page sent "skip", and beets skipped. He never chose to skip anything.
- The Neighbourhood folder holds tracks 4 (Sweater Weather) and 8 (Flawless) at 24/192. Album 371 is the 15-track
  10th Anniversary edition and lacks exactly tracks 4 and 8. That release isn't among the folder's six matches (they
  are the 11- and 12-track editions).
- The M83 folder holds track 12 (My Tears Are Becoming a Sea) at 24/96. Album 358 has all 22 songs at 24/44.1.
- beets' own merge wouldn't have done the right thing: it re-tags the old and new files together as the release
  picked for the folder (for The Neighbourhood an 11-track edition, dropping four songs of the album he has), and
  with two files for one track one of them is left behind in an album of its own.

## What changed

- `have_already` and `lookup_of` (doctor/doctor_inbox.py): the copies you already have are asked of the library every
  time a lookup is read, for each match and for "as it is". The helper's lookup no longer reports them.
- Merge is Doctor's now (`run_import`, `merge_songs`): the folder is imported next to the album as that album's own
  release, then the songs the album lacks move into it (`fill_ins`, `merge_into`, the same as Doctor's Duplicates
  page) and what is left of the new copy goes to the library trash for 14 days. If a song the album lacks can't be
  placed, nothing is trashed and both copies stay for the Duplicates page. More than one copy already: it asks you
  to settle those first.
- `--same-titles` (doctor/atlas_beets.py): on a merge the helper refuses a file whose title isn't the title of the
  track beets put it on. Without it beets renames any file to fit the forced release, and the merge then takes it
  for a song you already have and bins it (found by the new test). beets' own merge handling is gone from the helper.
- The page (app/js/inbox.js): when the folder has fewer songs than the copy you have, the choice starts on "Merge
  into the album you have" and not on "Replace the copy you have". The merge text says what it does.
- The history marks a merged import (`merged`), names the album the songs went into, and offers no Undo for it.
- "…and you chose to skip it" now reads "you already have this album, so it was skipped".

## Tests

- tests/beets/inbox_merge.sh (new, 16 checks, real beets in Doctor's image with a made-up source of two editions):
  the live check for copies, the skip without a choice, a merge that fills the gap and tags it as the release you
  have, a merge with nothing new, the refusal by title, two copies already. tools/nas-check.sh runs it.
- tests/test_dupes.py: 6 new checks (same_title, and that the pieces are wired as above).

## Checked after installing

Doctor 2.19.2, Inbox 2.9.0, app 0.6.45. The Inbox lists all three folders as "Already in your library" (the two above,
and "12 Vinyl 01", 8 files against a 6-song Modal Soul). In the installed app (headless) the Review page of the M83
and The Neighbourhood folders shows the panel with "Merge into the album you have" chosen; "12 Vinyl 01" starts on
"Replace the copy you have", as it has more songs than the copy. No merge was run on the real library: that is
Joey's to press.
