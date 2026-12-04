# albumdel1: Delete album on Atlas's album page (Dec 4, 2026)

App 0.6.14 → 0.6.15. Nothing else changed: Doctor already had everything behind it.

## What Joey asked

"can you set it up to delete albums in library"

## What changed

Atlas's album page (Library → an album) has a **Delete album** button next to Report a problem. It asks first
("Its N songs go to the trash and leave beets, Navidrome and the Library…"), then sends Doctor's existing
`trash_album` action:

- the album's files move into the library trash (`.doctor-trash/<time> <artist> - <album>/`, hidden from Navidrome
  by `.ndignore`), files another album shares stay put, and an emptied folder is tidied away;
- beets forgets the album (`remove(delete=False)`), Doctor tells Navidrome, Atlas's rebuild watcher rebuilds about
  two minutes later;
- the Library drops it at once and the toast offers **Open the trash**.

Putting it back: Inbox → Trash → Restore (`restore_library_batch`) moves the files back where they were and adds
them to beets again from their tags. The trash keeps a batch 14 days, then deletes it for good. There's no Undo in the
toast, the same as every other action that moves files.

## Checks

- `tests/beets/trash_restore.sh` (run by `tools/nas-check.sh`, real beets in Doctor's image): delete an album through
  `do_action`, it's out of beets, its files left the library, the other album is untouched, Inbox → Trash lists it
  (2 songs, 14 days), restore puts both songs back in beets and the files where they were, the batch is gone, and an
  album that's already gone gets a plain answer. 11 checks pass.
- `tests/run.py` 35 pass; node parses all 12 app scripts.
- Live: the installed `pages.js?v=0.6.15` has the button and calls `trash_album`. Not clicked on a real album.

## Package

`albumdel1.tgz` sha256 `5484c23d4998ce56f200d64edde2d4ab98d432bb94e84ad1987d007bcbd9472f`. Installed Dec 4, 2026 by
Claude Code: `Done: albumdel1`, Atlas app 0.6.15 answered.

Undo:

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-albumdel1.sh
```
