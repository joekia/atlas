# Atlas desktop client

Start in the folder containing this file. Read [the project notes](CLAUDE.md), [open work](TODO.md)
and [the design system](design/README.md) before making changes.

## Quick checks

With Python 3 and rustup installed, run the following from the desktop project directory.

```sh
tools/check-pages.py
(cd engine && cargo test --locked)
```

The engine tests use local fixtures and a simulated Navidrome server. To verify decoding without
an audio device, run `cargo run --locked -- verify tests/fixtures/tone-16-44.flac` from `engine/`.

On the NAS, use `tools/nas-cargo.sh test --locked` for engine tests, `tools/nas-check-targets.sh`
for the Mac and Windows engine checks, and `tools/nas-check-app.sh` for the Mac app check.
The Docker image tag comes from the matching Rust versions in `engine/` and `app/`.

For the native player and audio hardware, see [Mac app checks](docs/MAC-APP.md) and
[Mac audio tests](docs/MAC-TEST.md).
