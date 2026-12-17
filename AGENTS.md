# Atlas workspace

Two projects, each with its own rules. Before changing a file, read the `CLAUDE.md` of its folder: `atlas/CLAUDE.md`
or `atlas_desktop_client/CLAUDE.md`. They apply to every agent, whatever the file is called.

## How work gets in

Joey works with two agents: Claude Code on the NAS, and Codex here on GitHub. The NAS holds the real repositories.
This one is a copy, and Claude Code carries changes both ways.

1. Start a new branch from the latest `main`, named `codex/<what-it-does>`.
2. Keep it to one job, and each commit to one project (`atlas/` or `atlas_desktop_client/`).
3. Run the checks named in that folder's `AGENTS.md`.
4. Open a pull request that says what changes for Joey, what was checked, and what was not.
5. Leave it open. Claude Code tests it on the NAS, brings it into the real repositories and updates `main`, which
   closes it. Merged from GitHub, it would not reach the NAS.

Releases, and anything that needs the NAS, Navidrome or the music library, are Claude Code's part: describe what is
needed in the pull request.

## Code review rules

- Flag any secret, LAN address or contact email in code, docs or logs.
- Flag anything that could write, move or delete files in the music library outside Atlas's release path.
- Flag a changed deployed file in `atlas/` whose version string was not raised (see `atlas/CLAUDE.md`).
- Flag logic in the desktop app's pages (`app/ui/`) that belongs in Rust, where it can be tested.
