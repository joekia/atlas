# Open work (as of Dec 10, 2026)

In order.

1. **Done Dec 10: set up.** The repo is made and the starter files are committed. The NAS has no Rust and no C compiler, so `cargo` can't run on the bare host yet (`docs/PROJECT.md`, section 9). `docs/PROJECT.md` is the knowledge base from the Dec 10 review: both repos, what the app talks to, Phase 0 in detail, the problems found (none fixed yet), and the open questions.
2. **Phase 0: audio test.** See `docs/PHASE0.md` and `docs/PROJECT.md` section 8. Decides the engine design. Nothing else gets built until it passes on the Mac. First: Joey says where Rust builds and tests on the NAS (`docs/PROJECT.md` section 11, question 1).
3. **Phase 1: base app.** Tauri 2 app, Atlas-style front end, Navidrome sign-in (password in the keychain), browse, search, queue; playback through the web view for now. Plain look using the design tokens.
4. **Phase 2: the engine in the app.** Rust engine replaces web playback; bit-perfect, gapless, the FormatReadout. Release types (EP, album, mixtape, single) on artist pages.
5. Phases 3 to 6: see `docs/PLAN.md`.

Open questions for Joey: the app's name; Windows from day one or later; confirm the now-playing background is the moodboard's top-left (full-window blurred art).
