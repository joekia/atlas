"""Test only (album_*.sh): writes down every event that beets' plugins for covers, words, tempo and genres wait for, and each one it is told of."""
import os

from beets.plugins import BeetsPlugin


class AlbumEarsPlugin(BeetsPlugin):
    def __init__(self):
        super().__init__()
        for event in ("import_begin", "import_task_start", "import_task_apply", "import_task_files", "album_imported", "item_imported", "write", "after_write", "art_set"):
            self.register_listener(event, lambda event=event, **_: self.heard(event))

    def heard(self, event):
        with open(os.environ["T"] + "/heard", "a") as f:
            f.write(event + "\n")
