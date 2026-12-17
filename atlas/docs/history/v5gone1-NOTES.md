# v5gone1: the 0.5 app's leftovers are off the NAS (Dec 9, 2026)

A one-off, not a release: nothing was installed and nothing restarted. It goes with onefile1 (Atlas 0.6.24), which
stopped Atlas reading or writing any of this.

## What Joey asked

"Yes, clean up", to "Should I clear out the old 0.5 app's leftovers next?"

## What it removed, from `/mnt/Main/apps/beets/config/beets/atlas`

- `app/` and `app.prev/`: the 0.5 app's pages (v5off1 stopped serving them on Dec 8).
- `data/`: the old build's output, 2,078 files and folders.
- `mb/rg-*.json`: 129 discography lookups kept for the 0.5 artist page.

2,231 files and folders, 16 MB; Atlas's folder without its Python packages went from 209 MB to 194 MB. Covers,
photos, the listening history, settings and the wishlist were not touched.

## How

`docs/examples/v5gone1-install.sh` and `v5gone1-rollback.sh`. Before changing anything it asks Atlas for its version
(0.6.24 or newer) and checks that the library Atlas serves is the one in `lib.json`; it refuses a link where a
folder should be. Everything goes into one archive first, `backups/v5gone1/removed.tgz` (4.9 MB), and the archive's
entries are counted against what is about to go.

Tested on a fake first (16 checks): an older Atlas, no `lib.json`, Atlas serving a different library, Atlas not
running, a link in place of a folder and a package without its undo script all stop with nothing changed; the real
run; running it twice; the undo, compared file by file with the original; the undo when `data/` exists again.

## Checked after running (Dec 9)

- The three folders and the `rg-` files are gone; the archive reads back with 2,231 entries.
- A rebuild afterwards took 12.5 s with no error; `api/lib` answers with 318 albums, 4,128 songs, 274 artists and
  1,476 people, and the sound map is on.

## What it leaves

- About 150 thumbnails in `covers/` that nothing points at any more (missing songs' covers, albums since removed):
  4 MB of 61. Not worth the risk of a wrong guess.
- `rollback-v5off1.sh` would bring back a server that serves `/atlas/v5/` from `atlas/app`, which is now in the
  archive. Undo this first if that is ever wanted.

## Undo

```
sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-v5gone1.sh
```
