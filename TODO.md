# Open work (as of Dec 4, 2026)

In order. Each item: read-only check first if it depends on the NAS, then a release.

0. **Done Dec 4 (fine1): installed.** Carries 3 and 3b below, plus the tidy (`dupes2` was never installed; fine1
   replaced it). Joey: press It's fine on Kid A and Whales once more. Notes: `docs/history/fine1-NOTES.md`.

1. **Done Dec 3 (dupes1): first release through this repo.** Doctor's Duplicate albums page says why Merge isn't
   offered across different editions. App 0.6.10.

2. **Done Dec 3 (flaskcopy1): beets-flask starts again.** beets' import is copy: yes / move: no again; beets-flask
   restarted with no config errors. The Inbox still moves (atlas_beets.py forces it); beets-flask's own imports copy.
   Joey to confirm its Inbox page loads at `:8443`. Notes: `docs/history/flaskcopy1-NOTES.md`.

3. **Done Dec 4 (fine1): Doctor's pick between duplicate albums** (Doctor 2.10). Keeps the copy that has the other's
   songs, and leaves different editions for Joey. Music for Menus' 6-song edition (album 280, has "Data") is in
   Doctor's trash from Dec 3, 11:43, if Joey wants it back.

3b. **Done Dec 4 (fine1): It's fine sticks, and the wishlist tells the truth** (Doctor 2.11, Atlas server 0.6.8, app
   0.6.12). It's fine closes the album's report and takes its clean copy off the wishlist (deepcrate stops). The
   wishlist ignores deepcrate's old downloads of the same name and follows each download through Doctor and the
   Inbox.

4. **Atlas should rebuild after Inbox imports.** The Library only catches up at 10:10 UTC, so imported albums look
   missing until then (the wishlist now says "Imported" right away). Doctor can `POST http://127.0.0.1:8030/api/rebuild`
   (same network namespace; Atlas allows requests with no Origin) a minute or two after the last import in a burst.

5. **Genres on Inbox imports came out lowercase** (Computer Controlled Acoustic Instruments, Part 2 shows
   "electronic, electroacoustic, breakbeat" in Feishin). genrecap should title-case and cap them. Check whether
   genrecap loads in Doctor's helper and whether its change reaches the files.

6. **Damaged FLACs.** 49 files in `/config/beets/damaged.txt`. Joey to say how many albums Atlas → Doctor →
   Broken files lists; if many, add "Get clean copies of all of them".

7. **Downloads stuck in `slskd/complete` (looked into Dec 4, read-only).** Two bugs together:
   - slskd runs `to-beets.sh` only on `DownloadDirectoryComplete`, which fires only when every file in the folder
     succeeded. A partial download never reaches Doctor's check; its files sit in `slskd/complete`.
   - deepcrate 0.1.29 (`services/downloads/transferSync.js`, `deriveTransferStatus`) counts any slskd state containing
     "Completed" as success, and slskd writes failures as "Completed, Errored / Rejected / Cancelled". So refused or
     half-failed downloads show as completed.
   What it did: BEAT TAPE 34 (22 of 34 files; 11 cancelled Dec 3 14:03, not by deepcrate's job, 1 errored), The Big
   Come Up (5 of 13; 1 errored, 7 still queued at the peer since Dec 2), Xylem Tube EP (all 4 refused: "Overwhelmed
   with requests"; nothing downloaded). All three are off the wishlist and not in the library. Kid A's clean copy:
   all 11 files refused at 05:02 UTC Dec 4, shown as completed. `Depression Cherry (2015)` in slskd/complete is one
   leftover file from a duplicate download cancelled on Nov 29; the album is in the library.
   Plan (needs Joey's go-ahead): Atlas checks `slskd/complete` against deepcrate's fileCount and says "only 22 of 34
   files came through" or "nothing came through"; Doctor's Downloads page lists folders stuck in `slskd/complete` with
   Move to the Inbox / Trash; then clean up the four folders. Possibly report the deepcrate bug upstream.

7b. **slskd's hook misses a bare "Disc" folder.** Its disc-folder rule needs a number (`Disc 1`), so The Weeknd's
   "I Feel It Coming" (from `Starboy\Disc\`) arrived in the Inbox as a folder named "Disc". Fix in `to-beets.sh` (a
   one-off package; it isn't in this repo yet).

8. **slskd/incomplete has 184 leftover folders** (181 on Dec 3). Look (read-only), then clean up.

9. **Bring the other beets scripts into the repo** (`plugins/genrecap.py`, credits, top songs, nd_history,
   animated covers) from the NAS, so they're versioned too. Then tidy the NAS `scripts/` folder (a one-off package):
   `*.prev` and `*.bak-512` copies, `patch_020.py`, `patch_032.py`, `patch_cover.py`, and the rollback scripts of
   releases too old to roll back to.

Later: delete the `before-lyrics` snapshot once lyrics look right; re-check Dan Auerbach's photo after a build;
deepcrate's Weekly Exploration fallback; the optional jury fixes; Jellyfin music videos (back burner).
