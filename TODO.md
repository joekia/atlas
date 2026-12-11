# Open work (as of Dec 10, 2026)

In order.

1. **Set up.** `git init` in this folder and commit these starter files. Check what's installed on the NAS for Rust (`cargo --version`); rustup installs into agent's home without sudo.
2. **Phase 0: audio test.** See `docs/PHASE0.md`. Decides the engine design. Nothing else gets built until it passes on the Mac.
3. **Phase 1: base app.** Tauri 2 app, Atlas-style front end, Navidrome sign-in (password in the keychain), browse, search, queue; playback through the web view for now. Plain look using the design tokens.
4. **Phase 2: the engine in the app.** Rust engine replaces web playback; bit-perfect, gapless, the FormatReadout. Release types (EP, album, mixtape, single) on artist pages.
5. Phases 3 to 6: see `docs/PLAN.md`.

Open questions for Joey: the app's name; Windows from day one or later; confirm the now-playing background is the moodboard's top-left (full-window blurred art).
