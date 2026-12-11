# Open work (as of Dec 11, 2026)

In order.

1. **Done Dec 10: set up.** The repo is made and the starter files are committed. The NAS has no Rust and no C compiler of its own, so cargo runs in a container: `tools/nas-cargo.sh test` (`docs/PROJECT.md`, section 9). `docs/PROJECT.md` is the knowledge base from the Dec 10 review: both repos, what the app talks to, Phase 0 in detail, the problems found (none fixed yet), and the open questions.
2. **Phase 0: audio test.** See `docs/PHASE0.md` and `docs/PROJECT.md` section 8. Decides the engine design. Nothing else gets built until it passes on the Mac.
   - **Done Dec 11:** `engine/` decodes FLAC and proves the decode exact (`audio-probe verify`), and has the Navidrome client (`audio-probe ping`, and `verify <song id>`). 121 tests pass on the NAS, against a pretend Navidrome. `verify` was run on all 4,521 FLAC files in the library and agrees with the reference decoder on every one (`docs/PROJECT.md` section 8).
   - **Not tested yet:** a real Navidrome, HTTPS, and anything on the Mac.
   - **Next:** the Mac output code (cpal 0.18.2) and the `devices` and `play` commands.
   - **Then, on the Mac:** install Rust, get the code there, run `ping`, `verify`, `devices`, and the listening test. Needs Joey's answers on the Mac and the Scarlett (`docs/PROJECT.md` section 11, questions 2 and 9).
3. **Phase 1: base app.** Tauri 2 app, Atlas-style front end, Navidrome sign-in (password in the keychain), browse, search, queue; playback through the web view for now. Plain look using the design tokens.
4. **Phase 2: the engine in the app.** Rust engine replaces web playback; bit-perfect, gapless, the FormatReadout. Release types (EP, album, mixtape, single) on artist pages.
5. Phases 3 to 6: see `docs/PLAN.md`.

Open questions for Joey: the app's name; Windows from day one or later; confirm the now-playing background is the moodboard's top-left (full-window blurred art).
