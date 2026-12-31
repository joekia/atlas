# Atlas desktop client

Read `CLAUDE.md` in this folder before changing anything: it holds the project's rules for every agent. Before
touching how the app looks, read `design/README.md` too. For the new look (`app/ui/refresh/`) read `docs/REFRESH.md` first: it says which
branch to start from and where the pull request goes, and it goes before the general rules where they differ.

The `tools/nas-*` scripts run on the NAS only. Anywhere else, a change is finished when
`python3 tools/check-pages.py` and `cargo test --locked` (in `engine/`) pass and the pull request is open. Say in the
pull request which checks were skipped.
