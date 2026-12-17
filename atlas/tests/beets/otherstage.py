"""Test only: an import stage that does nothing, like fetchart, autobpm or lyrics on the NAS. beets reloads every
track from the library after each plugin stage, which is how MusicBrainz's lowercase genres got back into the files."""
from beets.plugins import BeetsPlugin


class OtherStagePlugin(BeetsPlugin):
    def __init__(self):
        super().__init__()
        self.import_stages = [lambda session, task: None]
