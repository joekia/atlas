import Foundation

/// One of an artist's top songs: here, or not in the library yet. That one can be put on the wishlist.
enum TopSong: Hashable, Sendable, Identifiable {
    case here(Song), missing(Release)
    var id: String { switch self { case .here(let song): "here \(song.id)"; case .missing(let one): "missing \(one.key)" } }
    var song: Song? { if case .here(let song) = self { song } else { nil } }
}

/// The artist's best known songs, as Atlas tells them. Where it can't, the ones that were played most here.
struct TopSongs: Sendable {
    var all: [TopSong]
    /// What More brings, where that is known already.
    var rest: [TopSong] = []
    var areKnownBest = false
    /// There may be more than were asked for.
    var hasMore = false

    /// What Atlas tells: null while it has no token for ListenBrainz.
    struct Told: Decodable, Sendable {
        struct One: Decodable, Sendable { var song: Song?; var release: Release? }
        var songs: [One]
        var top: TopSongs? {
            let all = songs.compactMap { one in one.song.map(TopSong.here) ?? one.release.map(TopSong.missing) }, first = LibraryModel.topFirst
            return all.isEmpty ? nil : TopSongs(all: Array(all.prefix(first)), rest: Array(all.dropFirst(first)), areKnownBest: true, hasMore: all.count > first)
        }
    }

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

    /// How many rows to keep free while they are asked for: none where nothing was played yet.
    static func room(for artist: ArtistPage) -> Int {
        let played = artist.albums.filter { plays($0.facts?["plays"]) > 0 }
        return min(LibraryModel.topFirst, played.reduce(0) { $0 + ($1.songs ?? 0) })
    }

    /// Whether no album that was not looked at can have one that belongs among the first `many`: each play of a song is one of
    /// its album too.
    static func areSure(_ found: [Song], _ many: Int, next: Int?) -> Bool {
        guard let next, next > 0 else { return true }
        return found.count >= many && plays(of: found[many - 1]) >= next
    }
}

extension LibraryModel {
    nonisolated static let topFirst = 5, topMost = 20

    /// The best known songs. The first time an artist is asked for that may take seconds: the ones played most stand there
    /// until then, as many of them, so nothing moves.
    func bringTop(_ artist: ArtistPage, on page: OpenPage) async {
        let known = Later<TopSongs?>()
        let late = Task {
            let told = await engine.tried("artist_top", artist.whose, as: TopSongs.Told?.self, or: "An artist's best known songs:")
            let top = (told ?? nil)?.top
            known.is(top)
            guard var top, !Task.isCancelled else { return }
            // More was pressed while these were on their way.
            if (page.top?.all.count ?? 0) > Self.topFirst { (top.all, top.rest, top.hasMore) = (top.all + top.rest, [], false) }
            show(top, on: page)
        }
        if (await known.within(.milliseconds(900)) ?? nil) == nil { await askMost(artist, on: page) }
        await withTaskCancellationHandler { await late.value } onCancel: { late.cancel() }
    }

    /// What More does.
    func moreTop(_ artist: ArtistPage, on page: OpenPage) async {
        guard var top = page.top, top.areKnownBest else { return await askMost(artist, on: page, many: Self.topMost) }
        (top.all, top.rest, top.hasMore) = (top.all + top.rest, [], false)
        show(top, on: page)
    }

    private func show(_ top: TopSongs, on page: OpenPage) {
        page.top = top
        if page === here { markFiles() }
    }

    /// Asks for the songs of the albums that were played most, until no other can have a better one.
    private func askMost(_ artist: ArtistPage, on page: OpenPage, many: Int = LibraryModel.topFirst) async {
        let albums = artist.albums.map { (album: $0, plays: TopSongs.plays($0.facts?["plays"])) }.filter { $0.plays > 0 }.sorted { $0.plays > $1.plays }
        var songs: [Song] = [], found: [Song] = [], at = 0
        while at < albums.count, !TopSongs.areSure(found, many, next: albums[at].plays) {
            let next = min(at + 3, albums.count)
            guard let more = try? await self.songs(of: albums[at..<next].map(\.album)), !Task.isCancelled else {
                // They can't be had now: no room is kept for them.
                if !Task.isCancelled, page.top == nil { page.top = TopSongs(all: []) }
                return
            }
            songs += more
            (found, at) = (TopSongs.most(songs, by: artist.id), next)
        }
        // The best known ones came first.
        guard page.top?.areKnownBest != true else { return }
        show(TopSongs(all: found.prefix(many).map(TopSong.here), hasMore: many < Self.topMost && (found.count > many || (found.count == many && at < albums.count))), on: page)
    }
}
