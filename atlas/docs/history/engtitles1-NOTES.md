# engtitles1: English names next to foreign titles (Dec 7, 2026)

Brief: Joey's english-titles brief, "Decided (Joey, Dec 7)": show foreign titles as "original (English)", e.g.
"ラブソング (Love Song)", keeping the real title, the folder names and the animated covers.

## What the checks found

- beets 2.14.0. beets already has a `subtitle` field (ID3 TIT3, Vorbis SUBTITLE, ASF), but no MP4 tag for it, and no
  `albumversion` field. beets writes every field it knows, so every FLAC already carries an empty SUBTITLE.
- Navidrome 0.65 reads `subtitle` from tit3 / subtitle / ----:com.apple.itunes:subtitle / wm/subtitle and
  `albumversion` from albumversion, then musicbrainz_albumcomment. AppendAlbumVersion is on: Subsonic getAlbum gives
  "スローモーションリプレイ (White)" and "GNX (explicit)" today.
- Navidrome's track IDs don't come from the PID, but album IDs do (PID.Album
  `musicbrainz_albumid|albumartistid,album,albumversion,releasedate`). An English name on an album with a
  MusicBrainz ID keeps its ID; one without (the Spotify-matched ones: Монолит, Мальчики Умерли, 如夢石, 得到平靜) gets a
  new album ID, so album stars and plays start over. The Rename sheet says so.
- 137 non-Latin song titles on 20 albums; 16 albums with a non-Latin title. Formats: all FLAC.
- MusicBrainz has an English pseudo-release for one of them: 醜奴兒 → "The Servile" (12 songs). Its script and
  language aren't set, so mbpseudo (`scripts: [Latn]`) would have skipped it. Lookups were plain release lookups
  with a generic user agent.

## Decisions

- Our own plugin (`plugins/engtitles.py`) instead of mbpseudo. mbpseudo raises if the musicbrainz plugin is loaded
  (it has to replace it for every import), takes the first Latin-script pseudo-release (romaji as readily as
  English), skips ones without a script, and writes album_transl/title_transl, which Navidrome doesn't read.
- No `import.languages: en`: the musicbrainz plugin would use English artist aliases on import (草東沒有派對 → No
  Party For Cao Dong), splitting artists and renaming folders.
- `albumversion` wins over the MusicBrainz comment in clients; albumdisambig stays in beets, Atlas and folder names.
- A name already set (typed in Atlas) is never replaced by MusicBrainz unless `beet engtitles -f`.
- Clearing an album's English name removes the field (not an empty string), so later beets writes leave the tag out.

## Steps

1. engtitles1 (release): plugin file, Doctor 2.16 (album_english, atlas_beets.py english), Atlas 0.6.15 (English
   names in the album files and GET /api/lib: album column 16, song column 11), app 0.6.23 (Rename sheet, album
   page, search).
2. engcfg1 (one-off, docs/examples/engcfg1-*.sh): adds `engtitles` to beets' plugins list, so imports and
   `beet engtitles` use it. Backup in backups/engcfg1, rollback in scripts/rollback-engcfg1.sh.
3. `beet engtitles -p` preview, then `beet engtitles` for what it found. The daily ZFS snapshot of
   Main/media/Music is the fallback.

## What happened

- engtitles1 installed (Atlas 0.6.15, Doctor 2.16, app 0.6.23). engcfg1 applied: beets in Doctor and in beets-flask's
  container load engtitles; every other plugin still loads.
- Preview over the whole library: one album. Written: 醜奴兒 (The Servile) and 11 song names (track 1 is "Intro").
  Navidrome after a rescan: "醜奴兒 (The Servile)", "醜 (Grisly Me)", found by searching "Servile" or "Wayfarer";
  same album ID, its 26 plays kept, no missing tracks.
- engtitles3 (engtitles2 was built, not installed): app 0.6.24, the sheet's song list on a phone (header wraps, song names not in capitals).
- Everything else (the other 15 albums, 126 songs) has no English names on MusicBrainz: Rename sheet.
