# Atlas

This private repository brings together two projects with separate histories.

- [Atlas and Library Doctor](atlas/README.md) run on the NAS and manage the music library.
- [Atlas desktop client](atlas_desktop_client/KICKOFF.md) is the Mac and Windows music player for Navidrome.

Each project links to its local checks. The NAS holds the two standalone repositories.
Their changes come into this checkout through `git subtree`. Changes merged here also need
to reach the corresponding NAS repository before the next release.
