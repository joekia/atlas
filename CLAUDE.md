# Atlas workspace

The GitHub checkout contains both projects in one Git repository. On the NAS they live in two
separate repositories, imported here with `git subtree`.

- `atlas/` contains Atlas and Library Doctor. Read `atlas/CLAUDE.md` before touching it.
- `atlas_desktop_client/` contains the Mac and Windows music player. Read `atlas_desktop_client/CLAUDE.md`.

Each folder's rules apply inside it. Check paths and the Git root before working. Keep changes to
each project in separate commits. The NAS release instructions refer to the standalone Atlas checkout.
