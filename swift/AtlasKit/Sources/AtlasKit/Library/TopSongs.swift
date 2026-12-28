import Foundation

/// One of an artist's top songs: here, or not in the library yet. That one can be put on the wishlist.
enum TopSong: Hashable, Sendable, Identifiable {
    case here(Song), missing(Release)
    var id: String { switch self { case .here(let song): "here \(song.id)"; case .missing(let one): "missing \(one.key)" } }
    var song: Song? { if case .here(let song) = self { song } else { nil } }
}

/// Until Atlas tells which songs of an artist are known best, these are the ones that were played most here.
struct TopSongs: Sendable {
    var all: [TopSong]
    /// The artist's best known songs, whoever has them. Otherwise the ones played most here.
    var areKnownBest = false
    /// There may be more than were asked for.
    var hasMore = false

    /// "1,204 plays"
    static func plays(_ words: String?) -> Int { Int((words ?? "").filter(\.isASCII).filter(\.isNumber)) ?? 0 }
    static func plays(of song: Song) -> Int {
        guard case .object(let facts)? = song.facts, case .text(let words)? = facts["plays"] else { return plays(song.heard) }
        return plays(words)
    }

    /// The most played ones by this artist. The same song on an album and a single stands there once.
    static func most(_ songs: [Song], by artist: String) -> [Song] {
        var seen: Set<String> = []
        return songs.enumerated().filter { ($0.element.artist_id ?? artist) == artist && plays(of: $0.element) > 0 }
            .sorted { (plays(of: $1.element), $0.offset) < (plays(of: $0.element), $1.offset) }.map(\.element)
            .filter { seen.insert(($0.title ?? $0.id).lowercased()).inserted }
    }

    /// Whether no album that was not looked at can have one that belongs among the first `many`: each play of a song is one of
    /// its album too.
    static func areSure(_ found: [Song], _ many: Int, next: Int?) -> Bool {
        guard let next, next > 0 else { return true }
        return found.count >= many && plays(of: found[many - 1]) >= next
    }
}

extension LibraryModel {
    static let topFirst = 5, topMost = 20

    /// Asks for the songs of the albums that were played most, until no other can have a better one.
    func askTop(_ artist: ArtistPage, on page: OpenPage, many: Int = LibraryModel.topFirst) async {
        let albums = artist.albums.map { (album: $0, plays: TopSongs.plays($0.facts?["plays"])) }.filter { $0.plays > 0 }.sorted { $0.plays > $1.plays }
        var songs: [Song] = [], found: [Song] = [], at = 0
        while at < albums.count, !TopSongs.areSure(found, many, next: albums[at].plays) {
            let next = min(at + 3, albums.count)
            guard let more = try? await self.songs(of: albums[at..<next].map(\.album)), !Task.isCancelled else { return }
            songs += more
            (found, at) = (TopSongs.most(songs, by: artist.id), next)
        }
        page.top = TopSongs(all: found.prefix(many).map(TopSong.here), hasMore: many < Self.topMost && (found.count > many || (found.count == many && at < albums.count)))
        if page === here { markFiles() }
    }
}
