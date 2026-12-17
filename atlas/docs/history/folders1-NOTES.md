# folders1: folders for playlists (Dec 16, 2026; Atlas 0.6.30)

Joey wants folders for his playlists, made with a real button and not by slashes in names. Navidrome has no folders,
so the desktop app makes them and Atlas keeps them, where every device can read the same set. He chose Atlas for this
on Dec 16 ("Playlists. On Atlas.").

- New: `GET` and `POST /api/playlist-folders`, and the file `atlas/playlist-folders.json` it makes with the first save.
- Nothing else in Atlas changes. No page uses it yet. Doctor and the music are not touched.
- To undo: the rollback script. The file stays and does no harm.
