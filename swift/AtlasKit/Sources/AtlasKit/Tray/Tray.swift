import Foundation

// What the engine tells for the Inbox (`engine/src/inbox.rs`, `wishes.rs`).

struct TrayTold: Decodable, Sendable {
    /// An album in Doctor's Inbox.
    struct Folder: Decodable, Hashable, Sendable, Identifiable {
        var key: String
        var title: String?, artist: String?, folder: String?, sleeve: String?
        /// "ready", "dupe", "look", "nomatch", "error", "waiting", "empty" or "coming", and what that comes down to.
        var state: String?
        var words: String?, facts: String?
        /// In a bundle: the album the song goes into, as a line that is ready to be read ("Into Low Orbit · 2019").
        var into: String?
        var percent: Int?
        /// What Doctor is doing with it, and what it could not do.
        var doing: String?, failed: String?
        var id: String { key }
        var isBusy: Bool { !(doing ?? "").isEmpty }
        /// A download that Doctor has not checked yet. It can't be opened, imported or thrown out.
        var isEarly: Bool { state == "coming" }
        var stands: String { isBusy ? doing! : [words ?? "", percent.map { "\($0)%" } ?? ""].filter { !$0.isEmpty }.joined(separator: " · ") }
    }
    /// What "Get all" of a playlist asked for, until all of it is in. Its folders stand under it, and not by themselves.
    struct Bundle: Decodable, Hashable, Sendable, Identifiable {
        var id: String
        /// The playlist's name, and Navidrome's id of it while it is there.
        var name: String?, list: String?
        /// `failed`: how many of its songs did not go in. Why, stands at the song itself.
        var words: String?, doing: String?, failed: String?
        /// The folders of it that wait, and those of them that can go in now.
        var folders: [String], keys: [String]
        var isBusy: Bool { !(doing ?? "").isEmpty }
        /// As Navidrome names the cover of a playlist.
        var cover: String? { list.map { "pl-\($0)" } }
    }
    /// A folder that comes from somebody on Soulseek.
    struct Load: Decodable, Hashable, Sendable, Identifiable {
        struct File: Decodable, Hashable, Sendable { var name: String?; var size: String?; var state: String?; var words: String? }
        var user: String, dir: String
        var title: String?, artist: String?, sleeve: String?
        /// Its place on the wishlist, when it is for something there.
        var want: String?
        /// "active", "queued", "partial", "failed" or "done".
        var state: String
        var words: String?, facts: String?
        var percent: Double?
        var files: [File]
        var id: String { "\(user)/\(dir)" }
        var moves: Bool { state == "active" || state == "queued" }
    }
    struct Came: Decodable, Hashable, Sendable, Identifiable {
        var id: String
        var title: String?, artist: String?, album: String?, words: String?, day: String?
        var undo: Bool?
        var doing: String?, failed: String?
    }
    struct Out: Decodable, Hashable, Sendable, Identifiable {
        var id: String
        var title: String?, words: String?, doing: String?, failed: String?
    }
    struct Search: Decodable, Hashable, Sendable, Identifiable { var id: String; var words: String?; var line: String?; var running: Bool? }
    struct Count: Decodable, Hashable, Sendable { var waiting: Int; var ready: Int }
    struct Soulseek: Decodable, Hashable, Sendable { var on: Bool; var words: String?; var gone: Bool }

    var waiting: [Folder]
    /// Those that need no look, and how many there are of each kind.
    var ready: [String]
    var about: [String]
    /// None when Atlas did not tell of any.
    var bundles: [Bundle]?
    var count: Count?
    var moving: [Load]
    var came: [Came]
    var out: [Out]
    var days: Int?
    /// None when Atlas did not tell them.
    var searches: [Search]?
    var soulseek: Soulseek
    /// Why Doctor did not answer. Then nothing is known of what waits, which is not the same as nothing.
    var inbox_why: String?
    var busy: Bool?

    /// The folders of a bundle, as they stand in the list.
    func folders(of one: Bundle) -> [Folder] { waiting.filter { one.folders.contains($0.key) } }
    /// Those that are in none.
    var alone: [Folder] {
        let bundled = Set((bundles ?? []).flatMap(\.folders))
        return waiting.filter { !bundled.contains($0.key) }
    }
}

/// Something an artist put out, or is about to.
struct Release: Decodable, Hashable, Sendable {
    var id: String?
    var title: String?, artist: String?, artist_id: String?, kind: String?, type: String?, year: String?, day: String?, far: String?
    /// Navidrome's id when it is in the library, and its place on the wishlist.
    var album: String?, wanted: String?
    /// The name of the album a song is on.
    var of: String?
    var key: String { id ?? "\(artist ?? "")/\(title ?? "")" }

    /// What a song goes by that no other place has a name of its own for.
    var names: String { Self.names(artist, title) }
    static func names(_ artist: String?, _ title: String?) -> String { "\(artist ?? "")\n\(title ?? "")".lowercased() }

    func asWanted(_ source: String) -> Json {
        var all: [String: Json] = ["source": .text(source)]
        for (name, value) in [("id", id), ("title", title), ("artist", artist), ("type", type), ("year", year)] { if let value { all[name] = .text(value) } }
        // Without it the engine takes it for an album.
        if kind == "song" {
            all["kind"] = .text("song")
            if let of, !of.isEmpty { all["album"] = .text(of) }
        }
        return .object(all)
    }
}

struct Want: Decodable, Hashable, Sendable, Identifiable {
    var id: String
    var kind: String?, title: String?, artist: String?
    var year: Json?
    /// Whose it is to find: "theirs", "mine" or "clean".
    var list: String
    /// How it stands in words, and "here", "moving", "wrong" or nothing. It is quiet when the words say no more than since when.
    var line: String?
    var quiet: Bool?
    var stands: String
    var far: Double?
    var retry: Bool?
    var sleeve: String?, album: String?
    /// What puts it back once it is taken off.
    var again: Json

    /// It opens the album whose clean copy it is.
    var opens: String? { if case .object(let again) = again, again["why"] == .text("replace") { album } else { nil } }
    var about: String {
        let year: String? = switch year { case .number(let year)?: "\(Int(year))"; case .text(let year)?: year; default: nil }
        return [artist, kind == "song" ? "Song" : year].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")
    }
}

struct WishesTold: Decodable, Sendable {
    struct Arrived: Decodable, Hashable, Sendable, Identifiable { var id: String; var title: String?; var artist: String?; var album: String; var day: String?; var came: Double; var when: String }
    struct Count: Decodable, Hashable, Sendable { var wanted: Int; var releases: Int; var arrived: Int }
    var count: Count
    var coming: [Release], fresh: [Release], guests: [Release], singles: [Release], ignored: [Release]
    var wants: [Want]
    var arrived: [Arrived]
    var hunting: Bool
    var looked: String?
    var looking: Bool
}
