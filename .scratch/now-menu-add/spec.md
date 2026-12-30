# "Add to playlist" in the menu of Now playing

Status: ready-for-agent (after the codebase review, Dec 29, 23:00)

Joey, Dec 29, with a picture of that menu on the iPhone (`hub/refs/now-playing-menu-dec-29/iphone-menu.png`): "Add to playlist
should be in this submenu." Mac, iPhone and iPad, the same sheet with covers. Canary only.

- iPhone and iPad: `SongMore` in `Look/Popouts.swift`. Mac: `openNowMenu` in `Shell/AppModel.swift`. Both get "Add to playlist"
  (sign `listAdd`) after the album's rows and before Song credits, calling `library.addToPlaylist([song])`.
- Only while there is a connection (`library.line.up`), as on an album's page.
- To look at: the sheet stands over Now playing, on the iPhone, on the iPad both ways up and on the Mac, and closing it leads back
  to Now playing. The song that was playing when the menu was pressed is the one added, also when the next one has begun.
- A test for the Mac's rows; pictures of the menu and the sheet over Now playing. A line in the changelog.
