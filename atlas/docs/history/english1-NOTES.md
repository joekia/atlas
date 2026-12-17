# english1, english2 and english3 (Dec 8): English names Doctor finds by itself

Joey asked whether English names could fill in without an agent's help, then chose "Also ask Apple". Until now a name
came from MusicBrainz's English edition on import (rare) or was typed in the Rename sheet.

english1: Doctor 2.18.0, app 0.6.39. english2 (the two fixes at the end): Doctor 2.18.1, app 0.6.40. english3 (one
more): Doctor 2.18.2. The Atlas server is unchanged.

## What happens now

1. After the nightly check, Doctor asks beets which albums still lack an English name, for the album or for a song
   whose title isn't in Latin letters. That question never leaves the NAS.
2. For each of those it looks, per name, and keeps the first answer:
   - MusicBrainz's English edition of the release (what an import already uses)
   - MusicBrainz's alternate names for the album and for each recording (English ones first)
   - Apple's US catalogue: the album is searched for by artist and album name and must have the same name there,
     and its songs must line up with the library's by length (english2)
   - a reading in Latin letters, for Cyrillic, Greek and Korean. It is marked as a reading, not a translation.
     Chinese and Japanese get none (english2).
3. What it finds waits in Doctor's data (`english.json`). Nothing is written to beets or to a file.
4. Atlas shows it on Doctor's page under "English names" and counts it on Home. Per album: "Use them" saves the names
   as they are, "Change first" opens the Rename sheet with them filled in, "Skip" stops Doctor suggesting for that
   album. Each has Undo. "Look again" starts a look at once.
5. An album is asked about again after 30 days, or the next night when a source didn't answer. Albums whose names
   are all set drop out by themselves.

## What leaves the NAS

- MusicBrainz: the release's MusicBrainz ID, as before.
- Apple: the artist and the album name, once per album per look, from a User-Agent with no contact in it. Nothing
  about listening, nothing personal. No account, no key, no cost.

## What a dry run on four real albums gave (nothing written)

- 瓦合: Apple's English titles for all 11 songs; for the album only a reading ("Wa He")
- 冀西南林路行: "Inside the Cable Temple" from MusicBrainz; readings for the songs
- ワールドイズユアーズ: "World Is Yours" and romanised song names from MusicBrainz
- С крыш наших домов: romanised names from MusicBrainz

So the quality differs by album: official English titles for some, a reading for others. That is why they are
suggestions.

## Where

- `plugins/engtitles.py`: `suggest`, `english_alias`, `apple_names`, `reading`
- `doctor/atlas_beets.py`: `english-find`
- `doctor/library_doctor.py`: `run_english`, `api_english`, the `english_find` action, `state.english`
- `app/js/doctor.js`: `englishFor`, the `english` tab and its `en-*` actions; `app/js/pages.js`: the Rename sheet
  fills suggestions in; `app/js/real.js`: `D.english`
- Tests: `tests/beets/english_find.sh` (21 checks, stand-ins for MusicBrainz and Apple, no network),
  three checks in `tests/test_lab.py`

## english2: two things the first real look got wrong

Doctor's first look (21 albums, 105 names) was read through before telling Joey to use it. Two problems:

- Apple by track number. Apple's Summer Paradise has 10 songs where the library has 11 (no intro), so every name
  was one song off, and one of them slipped through the "about as long" check: トロピカルBEACH was offered "Surf ~
  Forever". Now the two tracklists are lined up by song length, like a diff (`line_up`): four in five of the shorter
  one must match in order, each within 3 seconds, or Apple gives nothing for that album. Up to three albums of the
  same name are tried. Summer Paradise now gets the right seven names.
- Chinese readings. They came from a table of each character's first reading. 4 of 24 were wrong: 万 as "Mo" (it is
  "Wan") in three titles, and the Japanese name 芸能山城組 read as Chinese. Joey can't check a reading, so a wrong
  one is worse than none. Readings are now only made for alphabets that spell a word out (Cyrillic, Greek, Korean).

Doctor keeps a version with what it found (`ENGLISH_V`); english2 bumps it, so the first look's results are dropped
and every album is looked up again.

## english3: no reading for a title that only borrows a letter

Blank Banshee's "D ☰ ☰ P $ P Λ C E" was offered the reading "D P $ P L C E" because of its one Greek letter. A
reading is now made only when most of a title's letters are in that alphabet.

## Not done

- Chinese and Japanese titles that neither MusicBrainz nor Apple has a name for get no suggestion. For the albums in
  the library today those are in the hand-made draft.

- The hand-made draft of names for the current 130 songs and 16 albums is not part of this. It still waits for
  Joey's approval.
- The sample (claude.ai) copy shows the tab empty.

## Undo

    sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-english3.sh
    sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-english2.sh
    sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-english1.sh
