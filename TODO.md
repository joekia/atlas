# Open work (as of Dec 3, 2026)

In order. Each item: read-only check first if it depends on the NAS, then a release.

1. **First release through this repo: `dupes1`.** Already committed: Doctor's Duplicate albums page says why
   Merge isn't offered when two copies are different editions (it used to promise a merge that wasn't there).
   App 0.6.9 → 0.6.10. Proves the whole loop: make_release, install, mark_installed, push.

2. **Done Dec 3 (flaskcopy1): beets-flask starts again.** beets' import is copy: yes / move: no again; beets-flask
   restarted with no config errors. The Inbox still moves (atlas_beets.py forces it); beets-flask's own imports copy.
   Joey to confirm its Inbox page loads at `:8443`. Notes: `docs/history/flaskcopy1-NOTES.md`.

3. **Doctor's pick between duplicate albums.** `keep_score` in `doctor/library_doctor.py` ranks "complete" first,
   so for Blank Banshee "Music for Menus" it would keep the 6-song 16/44.1 copy and trash the 12-song 24/48 one.
   Across different editions that's wrong. Joey hasn't run the track-by-track check yet (in the chat; it reads
   library.db read-only for both copies). Then: prefer the copy that contains the other's songs (MusicBrainz
   recording ids, then titles), then quality. Joey shouldn't tap Keep on that card until this is settled.

4. **Atlas should rebuild after Inbox imports.** Today the Library and the wishlist only catch up at 10:10 UTC, so
   imported albums looked missing (Dec 3). Doctor can `POST http://127.0.0.1:8030/api/rebuild` (same network
   namespace; Atlas allows requests with no Origin) a minute or two after the last import in a burst. Also: the
   wishlist's "Downloaded. Doctor checks it, then it's in Review" should say Inbox.

5. **Genres on Inbox imports came out lowercase** (Computer Controlled Acoustic Instruments, Part 2 shows
   "electronic, electroacoustic, breakbeat" in Feishin). genrecap should title-case and cap them. Check whether
   genrecap loads in Doctor's helper and whether its change reaches the files.

6. **Damaged FLACs.** 49 files in `/config/beets/damaged.txt`. Joey to say how many albums Atlas → Doctor →
   Broken files lists; if many, add "Get clean copies of all of them".

7. **Xylem Tube EP** shows Downloaded on the wishlist but never reached the intake check. Look at deepcrate and
   slskd (read-only).

8. **slskd/incomplete has 181 leftover folders.** Look (read-only), then clean up.

9. **Bring the other beets scripts into the repo** (`plugins/genrecap.py`, credits, top songs, nd_history,
   animated covers) from the NAS, so they're versioned too.

Later: delete the `before-lyrics` snapshot once lyrics look right; re-check Dan Auerbach's photo after a build;
deepcrate's Weekly Exploration fallback; the optional jury fixes; Jellyfin music videos (back burner).
