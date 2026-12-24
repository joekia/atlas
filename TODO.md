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

4. **Done Dec 4 (rebuild1): Atlas builds again after the library changes** (Atlas 0.6.10, app 0.6.14). It watches
   beets' library file and builds two minutes after the last change, at most every ten minutes, so Inbox imports
   reach the Library in a few minutes. Found on the way: Doctor's BPM and lyrics fill-in (05:15 EST = 10:15 UTC)
   writes to beets right after Atlas's 10:10 UTC nightly build, so the Library had been a day behind on those; now
   Atlas builds once more after it, about 10:30 UTC.

5. **Done Dec 4 (genre1, genre2, then the library tidy).** genrecap ran too early (beets' `import_task_apply`), so
   MusicBrainz's lowercase, uncapped genres ended up in the files. It's now an import stage, keeps genres typed at
   import, and writes the genre tag for as-is imports. The 105 albums already in the library (1,886 tracks) were tidied
   on Joey's go-ahead with `docs/examples/genre1-tidy.py --apply`; backup in `backups/genre1-library/` (see
   `docs/history/genre1-NOTES.md`).

6. **Damaged FLACs.** 49 files in `/config/beets/damaged.txt`. Joey to say how many albums Atlas → Doctor →
   Broken files lists; if many, add "Get clean copies of all of them".

7. **Done Dec 4 (stuck1): downloads stuck in `slskd/complete`** (Doctor 2.12, intake 2.5, Atlas 0.6.9, app
   0.6.13). The wishlist says "Only n of m files came through" / "No files came through"; Doctor's Downloads page has
   a "Stuck in slskd" list with Send on and Move to trash. Left for Joey: decide on the three folders there (The Big
   Come Up 5 of 13, Depression Cherry 1 of 9, BEAT TAPE 34 22 songs) and whether to re-add BEAT TAPE 34, The Big Come
   Up and Xylem Tube EP to the wishlist. Still open: report the deepcrate bug upstream. What was found:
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

7b. **Done Dec 4 (stuck1), in Doctor instead of slskd: a bare "Disc" folder.** `to-beets.sh`'s disc rule needs a
   number (`Disc 1`), so The Weeknd's "I Feel It Coming" (from `Starboy\Disc\`) arrived in the Inbox as "Disc". Doctor's
   intake now moves a disc-named folder under its album's name (from the tags) before checking it, so `to-beets.sh`
   stays as it is. The "Disc" folder already in the Inbox is still importable as it is.

8. **slskd/incomplete has 184 leftover folders** (181 on Dec 3). Look (read-only), then clean up.

9. **Bring the other beets scripts into the repo** (genrecap is in since genre1, animated_cover.py since amcover2;
   still credits, top songs, nd_history, am_hunt, am_hls_fix) from the NAS, so they're versioned too. Then tidy the NAS `scripts/` folder (a one-off package):
   `*.prev` and `*.bak-512` copies, `patch_020.py`, `patch_032.py`, `patch_cover.py`, and the rollback scripts of
   releases too old to roll back to. Since covercmd1 (Dec 12) nothing runs `static_cover.py` and `cover_check.py`
   any more (`fixcover.py` does their work), but covercmd1's rollback needs them: tidy them only once that
   rollback is no longer wanted. `cover_upgrade.py` is in the repo since coverpick1.

Later: delete the `before-lyrics` snapshot once lyrics look right; re-check Dan Auerbach's photo after a build;
deepcrate's Weekly Exploration fallback; the optional jury fixes; Jellyfin music videos (back burner).
Music videos (musicvid1, Dec 23) are in Atlas. Waiting for Joey: whether `media/Music/videos` may be made, YouTube's player
when there is no file, and what fills the folder (`docs/music-videos.md`, steps 1 and 5 to 7).

10. **Spotify export (Dec 4): preview made, waiting for Joey's all clear.** `tools/spotify_import.py`; preview next to
    the export in `documents/code/`. Stars 416 liked songs, makes 1 playlist now (4 are empty until songs arrive),
    skips the listening history (already in ListenBrainz). The wishlist part (90 albums, 2,476 songs) is his call.
    See `docs/history/spotify1-NOTES.md`.

11. **Apple Music export (Dec 6): dry run made, waiting for Joey's go-ahead.** `tools/apple_import.py`; preview next to
    the export in `documents/code/`. Stars 433 loved songs (3 albums, 16 artists), makes the 73 playlists that have
    songs here ("import all"), and the missing loves (41 albums + 935 songs) go on the wishlist only as he picks.
    Atlas's Playlists page is installed (playlists2) with all 126 playlists and a mass wishlist button.
    Since plimport1 (Dec 14) each playlist there also has Import: a Navidrome playlist Doctor keeps filled, plus
    the missing songs on the wishlist. That's the per-playlist way in; the dry run's "import all 73" isn't built.
    See `docs/history/apple1-NOTES.md`.

12. **AudioMuse's playlists stay (Joey, Dec 22).** First "disable AudioMuse playlists (too much bloat)", then, asked
    whether to delete them and stop the weekly job: "option to hide them". The desktop app has that option (Show >
    AudioMuse playlists). It goes by the note Doctor writes with each one (`MOOD_NOTE`) and the words its name begins
    with (`MOOD_FEEL`, `MOOD_TEMPO`): change those in Doctor and `by_audiomuse` in the app's `engine/src/playlists.rs`
    has to follow. Nothing changed on the NAS.
    Dec 23: "im also sick of the genre playlists made by audiomuse. can we disable them please": the weekly clustering
    is switched off in AudioMuse (its `cron` table). No new sets come. The last 10 were deleted from Navidrome the same
    day, with Joey's yes.
