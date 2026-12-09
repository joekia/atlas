# english1 (Dec 8): English names Doctor finds by itself

Joey asked whether English names could fill in without an agent's help, then chose "Also ask Apple". Until now a name
came from MusicBrainz's English edition on import (rare) or was typed in the Rename sheet.

Doctor 2.18.0, app 0.6.39. The Atlas server is unchanged.

## What happens now

1. After the nightly check, Doctor asks beets which albums still lack an English name, for the album or for a song
   whose title isn't in Latin letters. That question never leaves the NAS.
2. For each of those it looks, per name, and keeps the first answer:
   - MusicBrainz's English edition of the release (what an import already uses)
   - MusicBrainz's alternate names for the album and for each recording (English ones first)
   - Apple's US catalogue: the album is searched for by artist and album name and must have the same name there; a
     song is matched by its place on the album and must be about as long
   - a reading in Latin letters: pinyin for Chinese, romanised Cyrillic, Greek or Korean. It is marked as a reading,
     not a translation. Japanese gets none, because its kanji would come out in their Chinese reading.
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

## Not done

- The hand-made draft of names for the current 130 songs and 16 albums is not part of this. It still waits for
  Joey's approval.
- The sample (claude.ai) copy shows the tab empty.

## Undo

    sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-english1.sh
