# Atlas 0.6.7 + Library Doctor 2.8: the Inbox (Dec 2, 2026)

> **Install with atlas067b.tgz** (sha256 `5c272a2960d568d71ba8051b132f53e526342e38a70f12b2b33a3ea1abd80098`). The first package (atlas067.tgz) stopped on the NAS at 22:26: `chmod: changing permissions of '/mnt/Main/media/Music/.inbox-trash': Operation not permitted`. The Music dataset root refuses chmod like review and library do. It put everything back; the only trace is an empty `/mnt/Main/media/Music/.inbox-trash` folder, which atlas067b uses. atlas067b: no chmod anywhere under Music; instead Doctor itself writes `.inbox-trash/.ndignore`, which proves its user can write there (STOP and put back otherwise; a folder the install made is removed again). Library restores use a contents-only move across datasets (`doctor_inbox.py` `deb1fbfb3255`). The fake NAS now refuses chmod under Music, and repeats Joey's exact state; 38/38 pass, API 41/41.
>
> What the first run printed before stopping: beets 2.14.0, 176 albums; plugins loaded: duplicates, embedart, fetchart, fromfilename, genrecap, hook, inline, lastgenre, mbsync, musicbrainz, spotify; **autobpm can't load inside Doctor** (needs librosa, which beets-flask installs at its own start from requirements.txt); **beets-flask is set to copy**, so every album it imported is still sitting in /music/review (they'll show as "Already have" in the Inbox).

Replaces beets-flask's job inside Atlas. One install over Doctor 2.7 and Atlas 0.6.4 or 0.6.5.

## What Joey asked (Dec 2, 19:15–19:42)

- Review inbox folders he deleted in beets-flask kept coming back. Deleting there only cleared beets-flask's session, so he removed them with a direct `rm` loop.
- "How do I fix this to allow me to deal elsewhere. Add it to Atlas, when trashed keep for 14 days with the ability to restore. Can we port the functionality of beets into Atlas?"
- His answers:
  - **Scope: replace beets-flask.** Candidates with a track-by-track comparison, tag edits before import, undo of past imports, MusicBrainz link search, duplicate handling.
  - **Trash: the same 14-day trash for Doctor's library deletes too,** restorable, then deleted for good.
  - **Placement: its own Inbox tab.**

## How it works

### Engine (inside Doctor)

- Doctor already runs on the beets-flask image (beets 2.14.0, Python 3.12, same /config and /music), so beets runs there.
- **`atlas_beets.py`** is a small helper Doctor runs as a separate process for each job.
  - Commands: `lookup`, `import`, `unimport`, `readd`, `check`.
  - The last line of its output is JSON.
  - It loads beets' own config and plugins. Plugins that can't load are skipped and reported.
- **`doctor_inbox.py`** (Doctor 2.8 module):
  - Watches /music/review. A folder must sit still for 45 s before it's looked up; folders are looked up one at a time, 3 s apart, and the results are cached until the folder changes.
  - States: ready (best match 90% or better), already in your library, needs a look, no match, still looking.
  - Runs jobs in order: import, trash, undo, restore, delete.
  - History of imports lives in `library-doctor/inbox/history.json`.
- **`library_doctor.py` 2.8** is 2.7 plus nine exact edits made by `claude/scripts/patch_doctor_2_8.py` (sha `c19f1d0d2cc4`). New routes:
  - GET `/api/inbox`, `/api/inbox/item/<key>`, `/api/inbox/history`, `/api/bin`.
  - Actions: `inbox_lookup`, `inbox_import`, `inbox_import_best`, `inbox_trash`, `inbox_undo`, `bin_restore`, `bin_delete`.
  - `/api/state` carries an inbox summary, which feeds the menu count.

### Imports

- An Inbox import always **moves** files out of /music/review, whatever beets-flask is set to.
- A chosen release is applied by its MusicBrainz id. "As it is" keeps the files' own tags.
- **Tag edits:** album, album artist, year, genre, label and a few more. beets 2.14 keeps genre and composer as the list fields `genres` and `composers`; the helper maps them so edits are written into the files. `$` and `%` are escaped so a typed value is never read as a beets template.
- **Duplicates:**
  - Replace (default): the old copy goes to the library trash, restorable for 14 days, and comes back automatically if the import fails.
  - Keep both, Merge, or Skip.
- **After an import:** an emptied folder is removed. Leftovers (cover, log) go to the Inbox trash.
- **Undo:** the album leaves beets, its files go back to the Inbox with their leftovers, and a replaced copy is restored.

### Trash

- Inbox trash lives at `/music/.inbox-trash`, which the installer makes with the Review folder's owner and a `.ndignore`. The library trash stays at `/music/library/.doctor-trash`.
- Every batch has a `.batch.json` recording when it was trashed, where it came from and why.
- Anything already in Doctor's trash at install gets 14 days from the first start.
- An hourly purge deletes batches older than 14 days.
- **Restore:**
  - Inbox batches go back to /music/review.
  - Library batches go back to their old paths and are added to beets again from their tags. Files whose old place is taken go to the Inbox instead.

### Atlas Inbox tab

- **Route:** `#inbox`. It's in the menu after Library, with the count.
- **List:**
  - Filters: All, Ready, Already have, Needs a look, No match, Looking up.
  - Checkboxes with a selection bar (Import ready / Trash), plus "Import all N ready".
  - Each row shows its last result ("Import undone: back in the Inbox", "Back from the trash").
- **Folder page:**
  - Cover, then the candidates with their match percentage and an "As it is" card.
  - Search by MusicBrainz link or "Artist - Album".
  - Track-by-track table with missing tracks, extra files, title differences and length differences.
  - The duplicate choice, "Edit tags before importing", then Import or Trash.
  - The folder's full file list.
- **Trash page:** days left on each batch, Restore, and Delete now (with a confirm).
- **History page:** Undo.
- The "beets-flask ↗" link stays in the header until Joey retires beets-flask.

## Tests

- **API, against a fake world** (real beets 2.14, FLACs made with ffmpeg, a fake MusicBrainz): 41 checks, all pass. Covers:
  - Lookups, search and bulk import.
  - Import with a chosen release and tag edits, including the genre written into the files.
  - Replace with restore, leftovers, trash, restore and undo.
  - Refusals and the stale token.
- **Copy-mode beets config:** the import still moves files out of Review.
- **Live UI** (Atlas 0.6.7 front end through a /atlas + /doctor proxy to Doctor 2.8): 22 checks, all pass. Covers:
  - The list.
  - Woodstock with the deluxe candidate, a genre edit and an import.
  - Cosmo with Replace.
  - The trash shows the replaced copy and the leftovers.
  - Undo from History, which updates the row message.
  - Bulk trash, then restore with its row message.
  - The menu count.
  - axe (WCAG A/AA) clean on #inbox, #inbox-trash, #inbox-history and a folder page.
  - Phone: no sideways scroll; no page errors on desktop or phone.
- **Fake-NAS install** (docker shim running real Doctor and Atlas processes): 33 checks, all pass.
  - Over Doctor 2.7 + Atlas 0.6.4: installs, the check output is correct, the trash folder has the right owner and `.ndignore`, a reinstall is refused, and trash works after the install.
  - Rollback: everything back to 2.7 / 0.6.4, both new files removed, the trashed folder kept and reported.
  - A reinstall after rollback sees the old trash again.
  - Over Atlas 0.6.5 (atlas066): installs, and rolls back to 0.6.5 with the 0.6.6 app.
  - Each of these refuses and changes nothing: wrong Doctor, wrong intake, wrong Atlas, Doctor down, Atlas down, a broken beets helper, no Review folder, a tampered package.

## Package

- `atlas067b.tgz`, sha256 `5c272a2960d568d71ba8051b132f53e526342e38a70f12b2b33a3ea1abd80098` (replaces `atlas067.tgz` `4f90b4a6…`, which stopped on the chmod).
- **Guards:** `library_doctor.py` 2.7 `963448862b25`; `doctor_intake.py` 2.3 `d53033e5aeec`; `atlas.py` 0.6.4 `b84626cf4072` or 0.6.5 `cd9dcd288493`; app6 present; /music/review present; both containers running.
- **Before changing anything,** it parse-checks the new files in each container and runs the beets helper's `check` from a staging folder.
- **New files:** `library_doctor.py` 2.8 `c19f1d0d2cc4`, `doctor_inbox.py` `deb1fbfb3255`, `atlas_beets.py` `ea5ac9fe0394`, `atlas.py` 0.6.5 `cd9dcd288493`, app 0.6.7.
- **Install:** `sudo mv /mnt/Main/media/atlas067b.tgz /tmp/ && echo "5c272a2960d568d71ba8051b132f53e526342e38a70f12b2b33a3ea1abd80098  /tmp/atlas067b.tgz" | sudo sha256sum -c && sudo rm -rf /tmp/atlas067b && sudo tar xzf /tmp/atlas067b.tgz -C /tmp && sudo bash /tmp/atlas067b/install.sh`
- **Rollback:** `sudo bash /mnt/Main/apps/beets/config/beets/scripts/rollback-atlas067.sh`. It deletes nothing from either trash.

## Still to do

- Run it on the NAS. Check which beets plugins (if any) Doctor can't load; the install prints them.
- Once Joey has imported a few albums through the Inbox, retire beets-flask: remove its app and the 8443 Serve route, and drop the header link.
