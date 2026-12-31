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
    case orbits, explore, library, playlists, favorites, inbox, mix
    /// What was played on today's date in other years, as a list.
    case thisDay
    /// Every song that is loved, as a list. On the iPhone and the iPad the band of Favorites opens it.
    case loved
    /// What was listened to, for these words.
    case history(String = "")
    /// A folder of playlists, and one playlist.
    case folder(String), playlist(String)
    /// What waits from Apple Music, and one of those.
    case imports, imported(String)
    /// The rules of a smart playlist, or of a new one in this folder. And songs for a few words.
    case smart(String?, folder: String? = nil), vibe(String)
    case albums(String), songs(String), artists, album(String), artist(String), person(String), search(String)
    /// How two artists are connected, "ar-1 ar-2". One that is left out is drawn, or picked first.
    case chain(String, picks: Bool = false)
    /// What a search on Soulseek found, and a folder of the Inbox that needs a look.
    case soulseek(String), review(String)

    var tab: Tab? {
        switch self {
        case .orbits: .orbits
        case .explore, .mix, .thisDay, .vibe, .chain: .explore
        case .library, .albums, .songs, .artists, .album, .artist, .person: .library
        case .playlists, .folder, .playlist, .imports, .imported, .smart: .playlists
        case .favorites, .loved: .favorites
        case .inbox, .soulseek, .review: .inbox
        case .history, .search: nil
        }
    }

    /// Whether it is kept as it was last on show, for when one comes back to it.
    var stays: Bool {
        switch self {
        case .explore, .library, .playlists, .favorites, .inbox, .artists, .albums, .songs, .history(""): true
        default: false
        }
    }

    /// Whether this device can have a copy of it that is shown at once, the first time it is opened since the start.
    var isAtHand: Bool { switch self { case .explore, .library, .playlists, .folder, .favorites: true; default: false } }

    var isHistory: Bool { if case .history = self { true } else { false } }

    enum Kind { case playlists, folder, playlist, imports, other }
    var kind: Kind { switch self { case .playlists: .playlists; case .folder: .folder; case .playlist: .playlist; case .imports: .imports; default: .other } }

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
        case .history, .thisDay: "Getting what you listened to…"
        case .inbox, .imported: "Asking Atlas."
        case .soulseek: "Asking Soulseek."
        case .review: "Opening the folder."
        default: "Asking Navidrome."
        }
    }

    /// Whose show can be chosen in the menu under the cog.
    var lists: [Shows.Kind] {
        switch self {
        case .artists: [.artists]
        case .songs, .loved, .album, .mix, .thisDay, .playlist, .smart, .vibe, .person, .chain: [.songs]
        case .playlists, .folder: [.playlists]
        case .albums, .artist, .explore, .favorites: [.albums]
        case .search: [.songs, .albums]
        default: []
        }
    }
}

/// What a list can show beside a name. The words are kept as today's app keeps them.
enum Shows {
    enum Kind: String, Sendable { case songs = "Songs", albums = "Albums", artists = "Artists", playlists = "Playlists", missing = "Missing" }
    static let songs = [("song-genres", "Genres"), ("song-tempo", "BPM and key"), ("song-rate", "Sample rate and bitrate"), ("song-plays", "Plays"), ("song-loved", "Loved"), ("song-size", "Download size"), ("song-year", "Year")]
    static let albums = [("album-genres", "Genres"), ("album-plays", "Plays"), ("album-songs", "How many songs"), ("album-loved", "Loved")]
    static let atFirst: Set = ["song-rate", "song-loved", "album-loved"]
}

// MARK: What the engine answers

/// An answer with its mark. With the mark of what is on show sent along, the engine says "the same" when nothing changed.
struct Marked<Page: Decodable & Sendable>: Decodable, Sendable {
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
    /// How many songs are on it.
    var songs: Int?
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

/// An artist and all their albums, which stand in groups by kind.
struct ArtistPage: Decodable, Sendable {
    enum Order: String, CaseIterable, Sendable {
        case newest, oldest, name
        var words: String { switch self { case .newest: "Newest first"; case .oldest: "Oldest first"; case .name: "A to Z" } }
    }
    /// The orders are places in the list of albums.
    struct Group: Decodable, Sendable { var kind: String?; var label: String?; var at: [Int]; var newest: [Int]?; var oldest: [Int]?; var name: [Int]? }
    struct Kind: Sendable { var label: String; var albums: [Album] }

    var id: String
    var name: String?
    var loved: Bool?
    var albums: [Album]
    var groups: [Group]?

    func kinds(_ order: Order) -> [Kind] {
        (groups ?? []).map { group in
            let places = switch order { case .newest: group.newest; case .oldest: group.oldest; case .name: group.name }
            return Kind(label: group.label ?? "", albums: (places ?? group.at).filter(albums.indices.contains).map { albums[$0] })
        }
    }

    /// "4 releases // 31 songs // 2 h 4 min // 1978–2019"
    var facts: String { facts() }
    func facts(withHours: Bool = true) -> String {
        let songs = albums.reduce(0) { $0 + ($1.songs ?? 0) }, seconds = albums.reduce(0) { $0 + ($1.seconds ?? 0) }, years = albums.compactMap(\.year).filter { $0 > 0 }
        var all = [plural(albums.count, "release", "releases")]
        if songs > 0 { all.append(plural(songs, "song", "songs")) }
        if withHours, seconds > 0 { all.append(longClock(seconds)) }
        if let first = years.min(), let last = years.max() { all.append(first == last ? "\(first)" : "\(first)–\(last)") }
        return all.joined(separator: " // ")
    }

    /// The release of the last year. Of several, the one that the page has first.
    var newest: Album? {
        let years = albums.compactMap(\.year)
        guard let last = years.max(), last > 0 else { return nil }
        return kinds(.newest).flatMap(\.albums).first { $0.year == last }
    }

    /// The genre that most of the releases have.
    var genre: String? {
        let all = albums.compactMap { $0.facts?["genres"]?.split(separator: ",").first.map { $0.trimmingCharacters(in: .whitespaces) } }.filter { !$0.isEmpty }
        let many = Dictionary(all.map { ($0, 1) }, uniquingKeysWith: +)
        return all.max { many[$0]! < many[$1]! }
    }
}

/// What an artist's page is dressed in, with what was picked by hand over what Atlas found.
struct Look: Decodable, Hashable, Sendable {
    /// A picture, a video, a logo, or a cover in a picture's place.
    struct Part: Decodable, Hashable, Sendable {
        var f: String?
        var w: Double?
        var h: Double?
        var kind: String?
        var own: Bool?
        var white: Bool?
        var cover: String?
        var path: String? { cover.flatMap { Covers.path($0, "1200") } ?? f.map { "/\(own == true ? "pick" : "look")/\($0)" } }
    }
    struct Light: Decodable, Hashable, Sendable { var cover: String?; var own: String? }
    struct Theirs: Decodable, Hashable, Sendable { var video: Bool?; var still: Bool?; var logo: Bool? }

    var video: Part?
    var still: Part?
    var logo: Part?
    var font: Pick.Font?
    var caps: Bool?
    var light: Light?
    var theirs: Theirs?
    var pick: Pick?

    /// The covers a page takes its colours from. A picture that was added by hand is one too.
    func lights(_ albums: [Album]) -> [String] {
        if let own = light?.own { return ["pick:\(own)"] }
        if let cover = light?.cover { return [cover] }
        return Covers.forLight(albums.map(\.cover))
    }
}

/// What somebody picked for an artist's page. What is not there is as Atlas has it.
struct Pick: Codable, Hashable, Sendable {
    /// One that was added, or one the computer has.
    struct Font: Codable, Hashable, Sendable { var f: String?; var face: String? }
    struct File: Codable, Hashable, Sendable { var f: String; var w: Int; var h: Int; var white: Bool? }
    var font: Font?
    var caps: Bool?
    var logo: String?
    var own_logo: File?
    var back: String?
    var own_back: File?
    var cover: String?
    var isEmpty: Bool { self == Pick() }
}

/// What a search found in the lyrics: songs that have the words, and songs that mean them in another language.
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
        /// What it means in English, when that is what was found.
        var english: [Piece]?
        /// Where the song starts, in seconds: a moment before the line. None where nobody knows when it is sung.
        var from: Double?
    }
    struct List: Decodable, Sendable {
        var total = 0
        var more = false
        var songs: [One] = []
    }
    enum Which: String, CaseIterable, Sendable {
        case sung, english
        var name: String { self == .sung ? "Lyrics" : "In other languages" }
    }
    var words = ""
    /// Why nobody could look.
    var why = ""
    /// None where only the rest of the other one was asked for.
    var sung: List?
    var english: List?

    subscript(which: Which) -> List? {
        get { which == .sung ? sung : english }
        set { if which == .sung { sung = newValue } else { english = newValue } }
    }
    /// The lists that have something in them.
    var lists: [Which] { Which.allCases.filter { self[$0]?.songs.isEmpty == false } }
    var total: Int { lists.reduce(0) { $0 + (self[$1]?.total ?? 0) } }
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
    /// Since when there is this artist, and where they are from.
    struct Facts: Decodable, Hashable, Sendable {
        var since: Json?
        var group: Bool?
        var from: String?
        var begins: String { switch since { case .text(let words)?: words; case .number(let year)?: String(Int(year)); default: "" } }
        var words: String {
            let since = begins
            return [since.isEmpty ? "" : "\(group == true ? "Formed" : "Born") \(since)", from ?? ""].filter { !$0.isEmpty }.joined(separator: " // ")
        }
    }
    var facts: Facts?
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
