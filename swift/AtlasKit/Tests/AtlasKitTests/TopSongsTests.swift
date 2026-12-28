import Foundation
import Testing
@testable import AtlasKit

@MainActor @Suite
struct TopSongsTests {
    private func song(_ id: String, _ title: String, _ plays: Int, by artist: String = "ar-1") -> Song {
        var one = Song(id: id, title: title)
        (one.artist_id, one.facts) = (artist, .object(["plays": .text(plays == 0 ? "" : "\(plays.formatted(.number.locale(Locale(identifier: "en_US")))) plays")]))
        return one
    }

    @Test func theMostPlayedComeFirstAndOnce() {
        let all = [song("a", "One", 3), song("b", "Two", 1204), song("c", "Never", 0), song("d", "Of a guest", 90, by: "ar-2"), song("e", "one", 7), song("f", "Three", 7)]
        #expect(TopSongs.most(all, by: "ar-1").map(\.id) == ["b", "e", "f"])
    }

    /// Albums are asked for from the most played on, and no more of them than it takes.
    @Test func noMoreAlbumsAreAskedForThanItTakes() {
        let found = [song("a", "One", 9), song("b", "Two", 5)]
        #expect(!TopSongs.areSure(found, 2, next: 6) && TopSongs.areSure(found, 2, next: 5) && !TopSongs.areSure(found, 3, next: 1) && TopSongs.areSure(found, 3, next: nil) && TopSongs.areSure([], 5, next: 0))
    }

    /// The bookmark on a song asks for the song. Without its kind the engine takes it for an album.
    @Test func aSongIsWantedAsASong() {
        let one = Release(id: "mb-1", title: "Saltwater Radio", artist: "Mira Vale", kind: "song")
        #expect(one.asWanted("top-songs") == .object(["id": .text("mb-1"), "title": .text("Saltwater Radio"), "artist": .text("Mira Vale"), "kind": .text("song"), "source": .text("top-songs")]))
        #expect(Release(id: "mb-2", title: "Low Tide", artist: "Mira Vale", kind: "Album").asWanted("discography") == .object(["id": .text("mb-2"), "title": .text("Low Tide"), "artist": .text("Mira Vale"), "source": .text("discography")]))
    }

    @Test func thePageKnowsItsNewestAndItsGenre() {
        func album(_ id: String, _ year: Int?, _ genres: String) -> Album { Album(id: id, name: id, year: year, seconds: 3600, songs: 9, facts: ["genres": genres]) }
        var page = ArtistPage(id: "ar-1", name: "Mira Vale", albums: [album("a", 2018, "Folk"), album("b", 2024, "Dream Pop, Folk"), album("c", nil, "Dream Pop")])
        page.groups = [.init(kind: nil, label: "Albums", at: [0, 1, 2], newest: [1, 0, 2])]
        #expect(page.newest?.id == "b" && page.genre == "Dream Pop")
        #expect(page.facts == "3 releases // 27 songs // \(longClock(3 * 3600)) // 2018–2024" && page.facts(withHours: false) == "3 releases // 27 songs // 2018–2024")
        page.albums = []
        #expect(page.newest == nil && page.genre == nil)
    }
}
