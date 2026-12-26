# ATLAS in Swift: the handoff

For the session on Joey's Mac. When this file is in `main` as `docs/SWIFT.md`, Update 66 is out and that is Joey's go. Written Dec 25, 2026.

Joey: "I want all the work they can do without my intervention done, so I can QA when needed." And: "focus on macOS first, and then when confident, begin on iOS and then iPadOS."

## The goal

ATLAS in SwiftUI (AppKit or UIKit where needed) on the Rust engine that is there. The same features, names, look and results as today's app: one to one, not negotiable. Only the layout may fold on a small screen. The map stays the one from today's app, shown inside, unless it is not smooth.

## Read first

`CLAUDE.md`, `docs/PLAYER.md` (how a version is joined to the engine, and what it does itself), `docs/PLAN.md` ("Down the road"), `design/README.md` and `design/tokens.json`, `app/ui/` for how each screen looks and acts, `app/src/main.rs` for what the pages ask of the engine. `tools/pages/steps.js` is the best list of what each screen must do.

## The order

1. **The bridge.** Swift talks to the engine through one small, tested layer (look at UniFFI first). What `app/src/main.rs` does for the pages and a Swift app needs too moves to where both can use it, and today's app keeps working.
2. **The player bar and Now playing on the Mac.** Then the test that decides: measure it and today's app with the same songs, for smoothness, energy and memory, and check that the sound is the same (the device's rate, bit-perfect, gapless). Write the numbers down. **Smoother, less battery and the same sound: go on by yourself. If not, after an honest try: stop, and tell Joey the numbers.**
3. **The rest of the Mac app,** screen by screen, everything today's app has, the settings and the changelog of Update 66 with it.
4. **iPhone, once the Mac is sure.** That means: every feature is in, its tests pass, each screen was compared with today's in pictures, and nothing you know of is broken. Joey's QA of the Mac is not needed to begin, but what Joey finds goes first. Then the iPhone in Apple's simulator, with what only it has: playing in the background, the lock screen, headphones pulled out, calls, a line that comes and goes.
5. **iPad,** after the iPhone.

Build each piece to fit the iPhone from the first day.

## Working by yourself

- Do not end a turn to ask whether to go on. Take the next step.
- An open question that does not have to be answered now: take the most sensible answer, the one today's app gives if there is one, write it down, and go on.
- A screen that looks like today's needs no draft. Something that must look different: draw it, put it on Joey's list, and go on with something else.
- Joey's library is not needed to build. Use a pretend server with a few test files, as the page checks do, until Joey has signed in.
- Small steps, each tested and committed. Take in `main` after every drop, so that nothing falls behind.
- One heavy job at a time. Joey uses this Mac: no window comes to the front by itself, no sound plays out loud while Joey is at it, and nothing is left running.
- When the usage limit stops you, go on where you were once it is back.

Keep `docs/SWIFT-STATUS.md` on your branch, short and current: what is done, what comes next, the numbers, and **For Joey**: what to try and what to decide, each in a line or two, the most important first. The main chat reads it. Gather things there and do not interrupt Joey for each one.

## Yours to do without asking

Everything on your branch `swift/first-run`. Pushing that branch, and only that one, to where the code came from, so that the main chat can read it. If that is refused, say so and do not work around it. Swift packages and Rust crates that are free and really needed, few of them. Building and opening your own app under its own name.

## Stop and ask Joey

- Passwords and accounts. Joey types the Navidrome sign-in into your app; it goes to the keychain. Never ask for it in the chat, print it or commit it.
- Anything that costs money, Apple's membership with it.
- Installing something on the Mac outside this project, such as Rust targets, Homebrew packages or Apple's simulator. Ask once for all of it, early, so that it is there when you need it.
- Deleting or changing anything that is not yours: music, playlists, hearts, history, the Atlas server.
- Publishing, replacing today's ATLAS, or putting an app on Joey's iPhone.
- A result that says the plan does not work.

## Never

- Write to today's app's folders (`~/Library/Application Support/local.atlas.desktop` and its cache), or use its identifier or its keychain entry.
- Report plays, hearts or playlist changes to Joey's Navidrome from a test. Plays count twice otherwise. Leave it switched off until Joey tries the app as a player.
- Change `main` or another branch, force-push, or change the `atlas` repository.
- Copy code, layout or styling from other players.
- Use LAN addresses. It is `music.tail37e969.ts.net` or `100.100.152.72`.

## The engine

The "app" session on the NAS owns it. A change you need: make it small on your branch, with a test, in a commit of its own that touches only the engine, and list it in the status file under "For the engine". The main chat passes it on. Today's app must work with it as before.

## Writing to Joey

Plain and short: what happened, what to do, one recommendation. When something is ready to try: how to open it, and three to six things to look at, with numbers.
