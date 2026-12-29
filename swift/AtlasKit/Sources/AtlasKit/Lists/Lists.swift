import Foundation

// What the engine answers about playlists (`docs/swift/screens.md`, section 13).

/// A playlist, as a list of playlists shows one.
struct ListCard: Decodable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String
    var songs: Int
    /// "14 songs".
    var counted: String
    var seconds: Double?
    var cover: String?
    /// Another one each time it was changed. It goes in the cover's address.
    var turn: String?
    /// Its songs can't be changed.
    var fixed: Bool?
    /// The month it is for: "2026-12".
    var month: String?
    var folder: String?
    /// It is filled by rules.
    var rules: Rules?
    /// AudioMuse made it, and makes it anew each week.
    var audiomuse: Bool?

    struct Rules: Decodable, Hashable, Sendable { var any: Bool?; var parts: [String]; var order: String? }

    var from: Lineup.From { .init(kind: "playlist", id: id, name: name, cover: cover) }

    /// The one that was added to last comes first. Navidrome says when each was changed, which a new name or a song taken out is
    /// too; when the last song came it does not say. AudioMuse's come after all others: nobody adds to those by hand.
    static func lastAddedFirst(_ lists: [ListCard]) -> [ListCard] {
        lists.enumerated().sorted { a, b in
            let (one, other) = (a.element, b.element), mine = one.audiomuse != true
            if mine != (other.audiomuse != true) { return mine }
            let (when, than) = (one.turn ?? "", other.turn ?? "")
            return when == than ? a.offset < b.offset : when > than
        }.map(\.element)
    }
}

struct Folder: Decodable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String
    var parent: String?
    /// How many folders it stands in.
    var depth: Int
    /// The first playlists in it, for their covers.
    var holds: [String]
    var counted: String
}

/// All playlists with their folders. Each folder is followed by the ones in it.
struct ListsPage: Decodable, Sendable {
    var lists: [ListCard]
    var folders: [Folder]
    var pinned: [String]
    /// Why the folders are not here.
    var why: String?
    /// How many wait to be brought in from Apple Music.
    var imports: Int?
    /// The songs of this month's playlist. They are asked for with the page.
    var monthSongs: [Song]?

    var pins: [ListCard] { pinned.compactMap { id in lists.first { $0.id == id } } }

    struct Offer: Hashable, Identifiable { let id: String, name: String }

    /// Where a playlist or a folder can go, but for where it is, a folder's own inside, and what is in sight already. The top of it
    /// all has no id.
    func offers(for id: String, besides seen: Set<String>) -> [Offer] {
        let own = folders.first { $0.id == id }, now = own.map(\.parent) ?? lists.first { $0.id == id }?.folder
        let all = (now == nil ? [] : [Offer(id: "", name: "No folder")]) + (own == nil ? folders : Self.without(id, folders)).map { Offer(id: $0.id, name: $0.name) }
        return all.filter { $0.id != now && !seen.contains($0.id) }
    }

    /// The folders above this one, the outermost first.
    func way(to folder: Folder) -> [Folder] {
        var all: [Folder] = [], at = folder.parent
        while let id = at, let above = folders.first(where: { $0.id == id }), !all.contains(above) {
            all.insert(above, at: 0)
            at = above.parent
        }
        return all
    }

    /// Every folder but this one and those in it.
    static func without(_ id: String?, _ folders: [Folder]) -> [Folder] {
        var under: Int?, all: [Folder] = []
        for folder in folders {
            if let deep = under, folder.depth > deep { continue }
            under = folder.id == id ? folder.depth : nil
            if under == nil { all.append(folder) }
        }
        return all
    }
}

/// One playlist with its songs.
struct ListPage: Decodable, Sendable {
    var card: ListCard
    var pinned: Bool
    var tracks: [Song]
    /// The songs that are not here yet.
    var absent: Missing?

    private enum Keys: String, CodingKey { case pinned, tracks, absent }
    init(from decoder: any Decoder) throws {
        card = try ListCard(from: decoder)
        let all = try decoder.container(keyedBy: Keys.self)
        (pinned, tracks) = (try all.decodeIfPresent(Bool.self, forKey: .pinned) ?? false, try all.decode([Song].self, forKey: .tracks))
        absent = try all.decodeIfPresent(Missing.self, forKey: .absent).flatMap { $0.songs.isEmpty ? nil : $0 }
    }

    var facts: String { [card.counted, card.seconds.flatMap { $0 > 0 ? longClock($0) : nil } ?? "", absent.map { "\($0.songs.count) not here yet" } ?? ""].filter { !$0.isEmpty }.joined(separator: " // ") }
}

/// What came of adding songs.
struct Added: Decodable, Sendable {
    var added: Int, had: Int
    func words(to name: String) -> String {
        let new = added > 0 ? "\(plural(added, "song", "songs")) added to \(name)." : "Nothing new for \(name):"
        return had > 0 ? "\(new) \(plural(had, "was", "were")) in it already." : new
    }
}

struct Made: Decodable, Sendable { var id: String; var name: String? }
