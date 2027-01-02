"""Test only (album_*.sh): the releases an album could be, as a metadata source of beets. The one the album has, the same songs on another
label in another order with one more, one with a song less, and one with other songs; and an album that only a search by name finds."""
from beets.autotag.hooks import AlbumInfo, TrackInfo
from beets.metadata_plugins import MetadataSourcePlugin


def release(key, album, songs, year, label, country, artist="Kites", seconds=1.0, **more):
    tracks = [TrackInfo(title=t, index=n, medium=1, medium_index=n, medium_total=len(songs), length=seconds, track_id="%s%d" % (key[5], n), artist=artist, artist_id="artist-1", artist_sort=artist)
              for n, t in enumerate(songs, 1)]
    return AlbumInfo(tracks, album=album, album_id=key, artist=artist, artist_id="artist-1", artist_sort=artist, genres=["art rock"], mediums=1, year=year, label=label, country=country, media="CD",
                     albumtype="album", albumtypes=["album"], data_source="FakeSource", **more)


ALL = [release("fake-old", "Low Tide", ["Alpha", "Bravo", "Charlie", "Delta"], 1999, "Old Water", "US", barcode="0123456789012", catalognum="OW 1"),
       release("fake-new", "Low Tide (Remastered)", ["Alpha (2009)", "Charlie (2009)", "Bravo (2009)", "Delta (2009)", "Echo"], 2009, "Deep Water", "JP", albumdisambig="2009 remaster"),
       release("fake-short", "Low Tide", ["Alpha", "Bravo", "Charlie"], 2001, "Shallow Water", "DE"),
       release("fake-other", "Low Tide", ["Zulu", "Yankee", "Xray", "Whiskey"], 2002, "Other Water", "FR", seconds=42.0)]
FAR = [release("fake-far", "Far Away", ["Alpha", "Bravo", "Charlie", "Delta"], 2011, "Far Water", "GB", artist="Other Kites")]


class AlbumSourcePlugin(MetadataSourcePlugin):
    def candidates(self, items, artist, album, va_likely):
        return FAR if artist == "Other Kites" and album == "Far Away" else ALL if album == "Low Tide" else []

    def item_candidates(self, item, artist, title):
        return []

    def album_for_id(self, album_id):
        return next((r for r in ALL + FAR if r.album_id == album_id), None)

    def track_for_id(self, track_id):
        return None
