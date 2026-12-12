# Open work (as of Dec 11, 2026)

In order.

1. **Done Dec 10: set up.** The repo is made and the starter files are committed. The NAS has no Rust and no C compiler of its own, so cargo runs in a container: `tools/nas-cargo.sh test` (`docs/PROJECT.md`, section 9). `docs/PROJECT.md` is the knowledge base from the Dec 10 review: both repos, what the app talks to, Phase 0 in detail, the problems found (none fixed yet), and the open questions.
2. **Phase 0: audio test.** See `docs/PHASE0.md` and `docs/PROJECT.md` section 8. Decides the engine design. It was to pass on the Mac before anything else was built; on Dec 11 Joey chose to start Phase 1 alongside it. It still has to pass before Phase 2.
   - **Done Dec 11:** `engine/` decodes FLAC and proves the decode exact (`audio-probe verify`), and has the Navidrome client (`audio-probe ping`, and `verify <song id>`). `verify` was run on all 4,521 FLAC files under the library folder (4,267 in the library, 254 in Doctor's trash) and agrees with the reference decoder on every one (`docs/PROJECT.md` section 8).
   - **Done Dec 11:** the code that plays to a sound device (`audio-probe devices` and `audio-probe play`, through cpal 0.18.2). Four reviewers read it and the Mac steps, and what they found is fixed. 291 tests pass on the NAS, against a pretend Navidrome and a pretend sound device. The Mac and Windows code is type-checked on the NAS (`tools/nas-check-targets.sh`).
   - **Dec 11, first sound:** `play` ran on Joey's Mac to AirPods Max, from the music share. It plays, and the readout says `bit-perfect` at 48 kHz. Songs from the share cut out now and then. From the Mac's own disk they played clean. The tool now says where a gap fell, how long it was, and why. And `play` now reads each song's bytes up to 32 MB ahead, so a share that stalls does not stop the music. Run on the Mac from the share: no gaps, while the share stalled for 7.5 and 15.2 seconds.
   - **Dec 11:** `ping` signed in to the real Navidrome from the Mac, over HTTPS. `verify` then took one song as a Navidrome stream and as its file on the share: the same bytes and md5 both ways, and the same as the file on the NAS. Navidrome sends the file untouched.
   - **Dec 11:** two songs played from Navidrome streams, bit-perfect, with 1.13 s of silence where they met: the second was opened too late. `play` now opens the next song 20 seconds early, and the same two songs then played with no gaps.
   - **Not tested yet:** a change of rate on a real device (needs the Scarlett). `cargo test` on the Mac: only the last of its eight result lines has been seen.
   - **Under way, on the Mac:** `docs/MAC-TEST.md`, step by step. Joey's Mac is an M5 on macOS 27.3 RC1. He started on Dec 11 with AirPods Max on USB-C, which run at 48 kHz only: the change of rate from song to song waits for the Scarlett. Still to say: which Scarlett Solo (`docs/PROJECT.md` section 11, question 2). Expect fixes after the first run.
3. **Phase 1: base app.** Tauri 2 app, Atlas-style front end, Navidrome sign-in (password in the keychain), browse, search, queue; playback through the web view for now. Plain look using the design tokens. **Started Dec 11,** before Phase 0 has passed on the Scarlett: Joey's choice. Its seven steps are in `docs/PROJECT.md`, section 6.
   - **Step 1, an app that opens: done Dec 11.** It ran on Joey's Mac.
   - **Step 2, how covers and sound reach the page:** written Dec 11. The page gets addresses only the app understands, and Rust answers them from Navidrome, a song in parts of 1 MB. Tested on the NAS against the pretend Navidrome. Not yet run on the Mac: `docs/MAC-APP.md`, step 2.
   - **Step 2 on the Mac, Dec 11:** the sound works, with jumps. The cover did not load, cause not known. The screen now records why a cover fails. Waiting for the next run.
   - **Step 3, sign-in with the password in the keychain:** written Dec 11. The name is settled (`Atlas`) and the identifier stays `local.atlas.desktop`. Tested on the NAS with a pretend keychain. Ran on the Mac, Dec 11.
   - **Wrong tries, Dec 11:** Navidrome turns every sign-in away for up to 20 seconds after five wrong ones, and answers as if the password were wrong. The app now says so. Joey ran the fix: "everything works".
   - **Step 4, browse (artists, albums, an album's songs):** written Dec 11. Not yet run on the Mac: `docs/MAC-APP.md`, step 4.
   - **Next:** step 5, search.
4. **Phase 2: the engine in the app.** Rust engine replaces web playback; bit-perfect, gapless, the FormatReadout. Release types (EP, album, mixtape, single) on artist pages.
5. Phases 3 to 6: see `docs/PLAN.md`.

Open questions for Joey: `docs/PROJECT.md` section 11 lists all eleven (the first is answered). The ones that block work soonest: which Scarlett and which Mac; how the Mac gets the code; Windows from day one or later; the app's name. Still to confirm too: the now-playing background is the moodboard's top-left (full-window blurred art).
