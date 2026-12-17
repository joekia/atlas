# split1: titles that carry their English name (Dec 8, 2026)

## What Joey saw

His player showed 告五人's 我肯定在幾百年前就說過愛你 as "爱人错过 Somewhere In Time", "红 Love" and so on: the English run on
after the title, no brackets. He asked what state the "original (English)" names were in, then said "both, and draft":
split these, and draft English names for everything that has none.

## The state on Dec 8, before this

- 151 songs have a non-Latin title. 11 had an English name (all on 醜奴兒, from MusicBrainz's English tracklist).
- Of 17 albums with a non-Latin title, 1 had an English name (醜奴兒, The Servile).
- 26 titles mix scripts. Only 10 of those are an original followed by its English name, all on this one album:
  MusicBrainz lists that release's titles that way, so beets tagged them that way. The other 16 are names that mix
  scripts on purpose (シナジーUNLIMITED, ECCOと悪寒ダイビング, Java Clouds / مجسمه سازی مهتاب). I had told Joey 26 before
  looking at each one; the answer was corrected to 10.
- Nothing fills English names in by itself except a MusicBrainz English tracklist (plugins/engtitles.py).

## The split

`docs/examples/split1-titles.py`, run in Doctor's container on stdin like genre1-tidy. The title keeps the original,
the English goes to the song's English name (subtitle), which Navidrome shows in brackets. It writes only those two
tags, renames the file in its folder to what beets itself would call it, and reads everything back. Track 11 keeps
"(Bonus track)" on the title, once: "披星戴月的想你(Bonus track)" with the English name "Missing You Over Night And
Night". Track 3, 跳海, has no English in its title and is in the draft list instead.

It stops with nothing changed unless all ten songs are exactly as expected (title in beets and in the file, no
English name yet, FLAC, named after its title, the new name free and equal to beets' own). It refuses to run twice.

Checks before: read-only preview on the real library, 10 songs, nothing in the way, no import running. All ten have
MusicBrainz track IDs, no stars, no playlist entries, three had one play each in Navidrome. Atlas matches their
listens by recording ID, so the title change can't unhook them.
`tests/beets/split_titles.sh` (28 checks, real beets in Doctor's image, now part of tools/nas-check.sh): preview,
a file in the way, a title changed by hand, apply, a refused second apply, rollback (names, every tag, the sound's
checksum and beets back as they were), apply again.

Applied Dec 8, 17:34 UTC:

- `Split 10 song(s)`, `Read back 10 song(s): all as meant, every other tag and the sound untouched.`
- Navidrome's watcher scanned the folder at 17:34:57: "Found moved files total=10". All 11 rows keep their IDs, the
  album keeps its ID, none missing, the three plays kept, subtitle set on the ten.
- Atlas rebuilt by itself at 17:37 UTC, no error: the album page data has the ten English names, all linked to
  Navidrome, and the listen matcher knows all ten by recording ID.
- Backup: `backups/split1-titles/` (library.db, before.json with every tag of the ten files).
- Not checked: how Narjo or Feishin draws it.

A MusicBrainz retag of this album (mbsync, or importing it again) would put MusicBrainz's titles back.

Undo, from the TrueNAS shell:

```
cd /mnt/Main/documents/code/atlas && sudo docker exec -i -e BEETSDIR=/config/beets ix-navidrome-doctor-1 /venv/bin/python - --rollback < docs/examples/split1-titles.py
```

## The draft of English names

`/mnt/Main/home/agent/agent/english-names/english-names-draft.md` (and `.json` with beets' item and album IDs): 130
songs and 16 albums, numbered, each marked official, usual, reading, mine, and ? where unsure. From Claude's own
knowledge: nothing was looked up online (that would send Joey's song list to a search service). Nothing is written
until Joey approves. To apply: `atlas_beets.py english ALBUM_ID --english=... --track=ITEM_ID=...` per album, the
Rename sheet's own path. Four albums have no MusicBrainz ID (Монолит, Мальчики Умерли, 如夢石, 得到平靜): an album
English name there restarts the album's play count in Navidrome (1, 7, 15 and 1 today; none starred); their songs
keep stars and plays.
