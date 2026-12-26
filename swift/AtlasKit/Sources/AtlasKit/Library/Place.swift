import Foundation

/// The parts of the app that have a tab.
enum Tab: String, CaseIterable, Sendable {
    case orbits, explore, library, playlists, favorites, inbox
    var name: String { rawValue.capitalized }
    var sign: String {
        switch self {
        case .orbits: "rings"
        case .library: "albums"
        case .favorites: "love"
        case .inbox: "tray"
        default: rawValue
        }
    }
    var place: Place {
        switch self {
        case .orbits: .orbits
        case .explore: .explore
        case .library: .library
        case .playlists: .playlists
        case .favorites: .favorites
        case .inbox: .inbox
        }
    }
}

/// Somewhere to go to. Two that are equal are the same place.
enum Place: Hashable, Sendable {
    case orbits, explore, library, playlists, favorites, inbox, history
    case albums(String), songs(String), artists, album(String), artist(String), search(String)

    var tab: Tab? {
        switch self {
        case .orbits: .orbits
        case .explore: .explore
        case .library, .albums, .songs, .artists, .album, .artist: .library
        case .playlists: .playlists
        case .favorites: .favorites
        case .inbox: .inbox
        case .history, .search: nil
        }
    }

    /// Whether the two are the same kind of page, in another order or for other words.
    func isKin(_ other: Place) -> Bool {
        switch (self, other) {
        case (.albums, .albums), (.songs, .songs), (.search, .search): true
        default: self == other
        }
    }

    /// What is said while it is asked for.
    var waits: String {
        switch self {
        case .orbits: "Loading your library…"
        case .history: "Getting what you listened to…"
        case .inbox: "Asking Atlas."
        default: "Asking Navidrome."
        }
    }

    /// Whose show can be chosen in the menu under Show.
    var lists: [Shows.Kind] {
        switch self {
        case .artists: [.artists]
        case .songs, .album: [.songs]
        case .albums, .artist, .explore, .favorites: [.albums]
        case .search: [.songs, .albums]
        default: []
        }
    }
}

/// What a list can show beside a name. The words are kept as today's app keeps them.
enum Shows {
    enum Kind: String, Sendable { case songs = "Songs", albums = "Albums", artists = "Artists" }
    static let songs = [("song-genres", "Genres"), ("song-tempo", "BPM and key"), ("song-rate", "Sample rate and bitrate"), ("song-plays", "Plays"), ("song-loved", "Loved"), ("song-size", "Download size"), ("song-year", "Year")]
    static let albums = [("album-genres", "Genres"), ("album-plays", "Plays"), ("album-songs", "How many songs"), ("album-loved", "Loved")]
    static let atFirst: Set = ["song-rate", "song-loved", "album-loved"]
}

// MARK: What the engine answers

/// An answer with its mark. With the mark of what is on show sent along, the engine says "the same" when nothing changed.
struct Marked<Page: Decodable & Sendable>: Decodable, Sendable {
    var same: Bool?
    var mark: String?
    var page: Page?
}

/// What is known of a song or an album, each worded for the screen.
typealias Facts = [String: String]

struct Album: Decodable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String?
    var artist: String?
    var artist_id: String?
    var year: Int?
    var seconds: Double?
    var cover: String?
    var loved: Bool?
    var facts: Facts?
}

struct Artist: Decodable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String?
    var albums: Int?
}

struct Letter: Decodable, Hashable, Sendable {
    var letter: String
    var artists: [Artist]
}

struct LibraryPage: Decodable, Sendable {
    struct Albums: Decodable, Sendable { var count: Int?; var newest: [Album] }
    struct Artists: Decodable, Sendable { var count: Int?; var often: [Artist] }
    struct Songs: Decodable, Sendable { var count: Int?; var most: [Song] }
    var albums: Albums
    var artists: Artists
    var songs: Songs
}

struct AlbumsPage: Decodable, Sendable { var albums: [Album]; var next: Int? }
struct SongsPage: Decodable, Sendable { var songs: [Song]; var next: Int?; var total: Int? }

struct AlbumPage: Decodable, Sendable {
    var id: String
    var name: String?
    var artist: String?
    var artist_id: String?
    var year: Int?
    var seconds: Double?
    var cover: String?
    var loved: Bool?
    var discs: Int?
    var tracks: [Song]

    /// Its songs, each with the album's cover and name where it has none of its own.
    var songs: [Song] {
        tracks.map { track in
            var song = track
            if (song.cover ?? "").isEmpty { song.cover = cover }
            if (song.album ?? "").isEmpty { song.album = name }
            return song
        }
    }
}

struct SearchPage: Decodable, Sendable {
    struct More: Decodable, Sendable { var artists: Bool?; var albums: Bool?; var songs: Bool? }
    var words: String
    var artists: [Artist]
    var albums: [Album]
    var songs: [Song]
    var more: More
}

/// A picture that stands for an artist: a small photo, one that was added by hand, or a cover.
struct Photo: Decodable, Hashable, Sendable {
    var f: String?
    var own: Bool?
    var cover: String?
    var path: String? { cover.flatMap { Covers.path($0) } ?? f.map { "/\(own == true ? "pick" : "look")/\($0)" } }
}

/// What a search found in the lyrics.
struct FoundLines: Decodable, Sendable {
    /// A piece of a line, and whether it is what was looked for.
    struct Piece: Decodable, Hashable, Sendable {
        var words: String
        var isHit: Bool
        init(from decoder: any Decoder) throws {
            var parts = try decoder.unkeyedContainer()
            words = try parts.decode(String.self)
            isHit = try parts.decode(Bool.self)
        }
    }
    struct One: Decodable, Sendable {
        var song: Song
        var line: [Piece]
        /// How it sounds, when that is what was found.
        var sound: [Piece]?
        /// Where the song starts, in seconds: a moment before the line. None where nobody knows when it is sung.
        var from: Double?
    }
    var words = ""
    var total = 0
    var more = false
    var songs: [One] = []
    /// Why nobody could look.
    var why = ""
}

/// What there is to read about an album or an artist.
struct Story: Decodable, Hashable, Sendable {
    enum Run: Decodable, Hashable, Sendable {
        case plain(String), italic(String)
        init(from decoder: any Decoder) throws {
            if let words = try? decoder.singleValueContainer().decode(String.self) { self = .plain(words) } else { self = .italic(try decoder.singleValueContainer().decode([String: String].self)["i"] ?? "") }
        }
        var words: String { switch self { case .plain(let words), .italic(let words): words } }
    }
    struct Block: Decodable, Hashable, Sendable { var p: [Run]?; var li: [Run]?; var h2: String?; var h3: String? }
    struct Part: Decodable, Hashable, Sendable {
        var by: String?
        var page: String?
        var text: [Block]?
        /// Where the text is from. Wikipedia's may be shown by anyone who says so.
        var from: String { by == "Wikipedia" ? "From Wikipedia, “\(page ?? "")” // CC BY-SA 4.0" : "From \(by ?? "")" }
    }
    var parts: [Part]?
    var told: [Part] { (parts ?? []).filter { !($0.text ?? []).isEmpty } }
    /// A line or two is there whole, with nothing to press.
    var isShort: Bool {
        guard told.count == 1, let text = told[0].text, text.count == 1 else { return false }
        return (text[0].p ?? text[0].li ?? []).reduce(0) { $0 + $1.words.count } < 200
    }
}

/// Whether Navidrome can be reached.
struct Line: Decodable, Equatable, Sendable {
    var up = true
    var why: String?
    var seconds: Double?
}
