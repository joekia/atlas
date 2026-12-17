"""Test only: a metadata source that offers one album with MusicBrainz-style lowercase genres, like MusicBrainz would."""
from beets.autotag.hooks import AlbumInfo, TrackInfo
from beets.metadata_plugins import MetadataSourcePlugin


class FakeSourcePlugin(MetadataSourcePlugin):
    def _album(self):
        tracks = [TrackInfo(title="Song %d" % n, index=n, medium=1, medium_index=n, medium_total=2, length=1.0,
                            track_id="t%d" % n, artist="X") for n in (1, 2)]
        return AlbumInfo(tracks, album="Test", album_id="fake-album-1", artist="X", artist_id="fake-artist",
                         genres=["electronic", "idm", "breakbeat", "ambient"], mediums=1, data_source="FakeSource")

    def candidates(self, items, artist, album, va_likely):
        return [self._album()]

    def item_candidates(self, item, artist, title):
        return []

    def album_for_id(self, album_id):
        return self._album()

    def track_for_id(self, track_id):
        return None
