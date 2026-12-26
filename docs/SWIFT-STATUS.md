# ATLAS in Swift: how it stands

Branch `swift/first-run`. The plan is `docs/SWIFT.md`. Last brought up to date: Dec 26, 2026.

## Where it is

- **Step 1, the bridge: nearly done.** `shared/` holds what `app/src/main.rs` does for the pages, without a window. `swift/bridge/` hands it to Swift with UniFFI. It builds into a library for the Mac. Still missing: the Swift side of it, with its own tests.
- **Step 2, player bar and Now playing: not begun.** The exact measures of today's are written down and ready.
- No app to open yet. No numbers yet.

## For Joey

1. **Two things to install, for the iPhone.** Not needed until the Mac app is done, but they take a while. Both are free. Say yes and they are fetched together:
   - Apple's iPhone simulator, through Xcode (a download of several GB).
   - Rust for the iPhone and its simulator: `aarch64-apple-ios` and `aarch64-apple-ios-sim`.
2. **To know, nothing to do.** The app is not signed with an Apple certificate, as there is none on this Mac. So the Mac may ask again, after each new build, whether the app may use its own sign-in in the keychain.

## For the engine

Nothing in `engine/` was changed. To know:

- `app/src/main.rs` and `shared/` now say the same thing twice. That was chosen so that the two sessions do not get in each other's way. A test (`shared/tests/same_commands.rs`) fails when a command is added to one of them only, or takes other words. Today's app could use `shared/` later.
- `engine/src/output.rs` has a sound device for the Mac and Windows only. The iPhone will need one.

## Decided along the way

- The app is called "ATLAS Swift", with the identifier `local.atlas.swift` and folders and keychain entry of its own.
- It reports no plays, and refuses to change hearts and playlists, until that is switched on. A test holds it to that.
- It is tried against a pretend server with made-up songs (`swift/pretend/songs.sh`, `shared/examples/pretend.rs`) and a device that makes no sound (`shared/src/silent.rs`).

## Checks

| What | Result |
|---|---|
| Engine's own tests on this Mac (`cargo test` in `engine/`) | all pass; the one that needs a real Navidrome was not run |
| `cargo test` in `shared/` | 10 of 10 |
| Silent device against the clock, five runs of 3 s | at most 13 ms apart |
