# Open work (as of Dec 4, 2026)

In order. Each item: read-only check first if it depends on the NAS, then a release.

0. **Release `fine1`, waiting for Joey's install.** Carries 3 and the It's fine / wishlist fixes below, plus the tidy.
   (`dupes2` was built but never installed; fine1 replaces it.) Notes: `docs/history/fine1-NOTES.md`. After
   `Done: fine1`: mark_installed, commit, then press It's fine on Kid A and Whales again if they're still there.

1. **Done Dec 3 (dupes1): first release through this repo.** Doctor's Duplicate albums page says why Merge isn't
   offered across different editions. App 0.6.10.

2. **Done Dec 3 (flaskcopy1): beets-flask starts again.** beets' import is copy: yes / move: no again; beets-flask
   restarted with no config errors. The Inbox still moves (atlas_beets.py forces it); beets-flask's own imports copy.
   Joey to confirm its Inbox page loads at `:8443`. Notes: `docs/history/flaskcopy1-NOTES.md`.

3. **Fixed in fine1: Doctor's pick between duplicate albums** (Doctor 2.10). Keeps the copy that has the other's
   songs, and leaves different editions for Joey. Music for Menus' 6-song edition (album 280, has "Data") is in
   Doctor's trash from Dec 3, 11:43, if Joey wants it back.

3b. **Fixed in fine1: It's fine sticks, and the wishlist tells the truth** (Doctor 2.11, Atlas server 0.6.8, app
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

7. **Downloads stuck in `slskd/complete`.** Xylem Tube EP never reached the intake check, and on Dec 4
   `slskd/complete` held three folders slskd's hook never handed over: "[2020] BEAT TAPE 34", "Depression Cherry
   (2015)", "The Big Come Up (2002)". After fine1 the wishlist shows these as "never reached Doctor's check". Look at
   slskd's hook (`/mnt/Main/apps/slskd/data/scripts/to-beets.sh`) and its log, read-only, then fix.

8. **slskd/incomplete has 181 leftover folders.** Look (read-only), then clean up.

9. **Bring the other beets scripts into the repo** (`plugins/genrecap.py`, credits, top songs, nd_history,
   animated covers) from the NAS, so they're versioned too. Then tidy the NAS `scripts/` folder (a one-off package):
   `*.prev` and `*.bak-512` copies, `patch_020.py`, `patch_032.py`, `patch_cover.py`, and the rollback scripts of
   releases too old to roll back to.

Later: delete the `before-lyrics` snapshot once lyrics look right; re-check Dan Auerbach's photo after a build;
deepcrate's Weekly Exploration fallback; the optional jury fixes; Jellyfin music videos (back burner).
