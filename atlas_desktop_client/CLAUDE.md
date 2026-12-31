# Atlas desktop client (working name)

A Mac and Windows desktop music player for Joey's Navidrome server, closely tied to Atlas (Joey's own music companion web app). Tauri 2: a Rust backend that holds the audio engine and talks to Navidrome, Atlas and slskd; a front end in plain HTML, CSS and JavaScript that starts from Atlas's front end code.

Read first: `docs/PLAN.md` (direction, features, roadmap), `TODO.md` (what's next), `design/README.md` (the design system).

## Working with Joey

- Go step by step. When a step is done, say what the next thing to tackle is.
- Write plainly: say what happened and what he should do, in short sentences.
- He wants consistency, not firefighting: small tested steps, each one committed.
- Don't assume, check. When an answer depends on the NAS, Navidrome or the Scarlett, ask him to run a read-only check and paste the output.
- No paid services and nothing that sells or mines his data.
- Never print or commit secrets: Navidrome password, slskd API key, ListenBrainz token, Apple Music token. Credentials go in the OS keychain (or env vars while prototyping), never in the repo.
- Addresses: the tailnet name `music.tail37e969.ts.net` or `100.100.152.72`. Never LAN IPs.
- It must be an original design. Take features from Feishin and Cider as a list, never their code, layout or styling.

## The stack

- **Tauri 2** (Rust backend, system web view: WKWebView on Mac, WebView2 on Windows). Test visual effects (blur, animated backdrops) on both.
- **Front end:** plain JavaScript, no framework, like Atlas. Keep dependencies minimal so the UI ages well. Styles use the design system's tokens (`design/tokens.json`) as CSS custom properties and the `ma-` classes in `design/components/bundle.css`.
- **Audio engine (Rust):** Symphonia for decoding; streams from Navidrome's `stream` endpoint with `format=raw` (never transcoded). Mac: set the output device's nominal sample rate to the file's rate per track through CoreAudio, no hog mode by default, no software volume in bit-perfect mode. Windows: WASAPI exclusive (cpal is shared-mode only; use a WASAPI crate that supports exclusive), shared mode as fallback.
- **Two listening modes:** bit-perfect (untouched) and Audio Lab (EQ, headphone correction, spatial, crossfade, key/BPM mixing). Turning on any Audio Lab feature switches modes; the UI always shows which one is on.
- **Navidrome:** Subsonic / OpenSubsonic API (token auth). Lyrics come from nd-lyrics through the OpenSubsonic lyrics call (word-timed TTML). Release types from MusicBrainz tags.
- **Atlas:** `https://music.tail37e969.ts.net/atlas/`, served from the NAS; URL focus links `?artist= ?album= ?person=`. Data the app needs from Atlas (playlist folders, custom artist fonts, missing-song placeholders, slskd calls) gets small Atlas APIs, released through the Atlas repo's own loop (`~/Code/atlas`, see its CLAUDE.md). Never change Atlas from this repo.

## Atlas next door

- Atlas's repo is the sibling folder `../atlas` (both live in `/mnt/Main/documents/code/atlas_app/` on the NAS). Its `CLAUDE.md` covers Atlas, Library Doctor and their release loop to the NAS.
- Atlas's front end is `../atlas/app/`, its server `../atlas/server/atlas.py`. Copy front end code you reuse into this repo.
- When the client needs something from Atlas (a new API, a data field), change it in `../atlas` and release it exactly as Atlas's CLAUDE.md says. One Atlas release at a time. Commit each repo separately.

## Design

Follow `design/README.md`. Short version: black `ground`, bone `ink`, square corners, 1px hairlines, mono labels; colour only from album art plus three state colours (`bitperfect` cyan, `lab` olive, `signal` red). The floating player is the one rounded, shadowed element. Display face Agency FB (file in `../atlas/app/fonts/`), text IBM Plex Sans, data IBM Plex Mono. The first sessions keep the look clean and plain; the polished pass is Phase 3.

## Where things live

- Code lives on the NAS at `/mnt/Main/documents/code/atlas_app/atlas_desktop_client` (its own git repo). Claude Code runs on the NAS as user `agent`.
- The NAS can write and test the Rust and front end code, but it cannot build the Mac app or reach the Scarlett. Mac builds and the Phase 0 audio test happen on Joey's Mac from a pulled copy; when that step comes, give Joey exact commands and ask before assuming anything about the Mac.
- Don't guess paths: check with `ls` or ask Joey.
- Tests: `cargo test` in `engine/`. On the NAS cargo runs in a container: `tools/nas-cargo.sh test`. The code for the Mac and for Windows can't be built there, only type-checked: `tools/nas-check-targets.sh`. Run both before a commit that touches `engine/`.
- The app is `app/` (Tauri shell in `app/src/`, pages in `app/ui/`). What the pages ask is answered in `shared/`, for the Swift app too: its tests are `cargo test` there. The NAS can only type-check it, for the Mac: `tools/nas-check-app.sh`. Run it before a commit that touches `app/`, and `tools/check-pages.py` too: that script looks for slips in the pages (unpaired brackets, ids and commands that do not exist, missing files). Then `tools/nas-show-pages.sh`: it draws the pages in WebKit with a pretend Rust side, checks what they do (`tools/pages/steps.js`) and leaves pictures to look at. Add a step there for each new screen, and its answer in `tools/pages/fake.js`. How it looks and works on the Mac itself is still seen on the Mac only. Rust code that needs no window goes where `cargo test` can reach it, not into `app/`. The steps for running the app on Joey's Mac are in `docs/MAC-APP.md`.
- The steps for Joey's Mac are in `docs/MAC-TEST.md`. Keep them in step with the tool.
- **Updates are drops** (Joey, Dec 25, 2026): what is done is gathered and goes out as one update, Friday releases too. None goes out without its entry in the changelog, `app/ui/changes.js`: update number, version number and what changed. Settings shows it at the top.

## Agent skills

Set up Dec 12, 2026 for Matt Pocock's engineering skills (the `mattpocock-skills` plugin).

### Issue tracker

Issues and specs are markdown files under `.scratch/<feature>/` in this repo. The repo has no remote, so nothing goes to GitHub. `TODO.md` stays the list of open work. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default labels, written as a `Status:` line in each issue file: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root, made when first needed. See `docs/agents/domain.md`.
