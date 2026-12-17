# Atlas desktop client

Read `CLAUDE.md` in this folder before changing anything: it holds the project's rules for every agent. Before
touching how the app looks, read `design/README.md` too.

The `tools/nas-*` scripts run on the NAS only. Anywhere else, a change is finished when
`python3 tools/check-pages.py` and `cargo test --locked` (in `engine/`) pass and the pull request is open. Say in the
pull request which checks were skipped.
