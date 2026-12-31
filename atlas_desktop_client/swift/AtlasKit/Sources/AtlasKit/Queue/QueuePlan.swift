import Foundation

/// What stands in the queue's list, from top to foot, and how high: the headings, the songs, and a line at the end. Worked out
/// ahead, so that a pulled song, the scrolling and the tests all know where a row is. As `drawQueue` in `app/ui/queue.js`.
struct QueuePlan: Equatable {
    enum Part: Equatable { case from, added, auto, mixed, before }
    struct Head: Equatable {
        var part: Part, many = 0
        /// This source has its heading further up already.
        var again = false
    }
    enum Kind: Equatable { case head(Head), row(Int, Song, serial: Int), rest(String) }
    struct Item: Equatable, Identifiable {
        let id: String, kind: Kind, top: Double, high: Double
        var nth: Int? { if case .row(let nth, _, _) = kind { nth } else { nil } }
    }

    private(set) var items: [Item] = []
    private(set) var high = 0.0
    /// The first song that is still to come.
    private(set) var first = 0

    /// In the new look the rows are higher, and the headings a little lower.
    private(set) var isRefreshed = false
    /// How high the row of a song is.
    var row: Double { isRefreshed ? 56 : 52 }
    /// With more parts than this the songs are all mixed up, and one heading stands for all.
    static let mostParts = 6

    static func part(of song: Song) -> Part { song.auto == true ? .auto : song.added == true ? .added : .from }

    init() {}

    init(_ lineup: Lineup, shown: Int, beforeOpen: Bool, autoplay: Bool, isRefreshed: Bool = false) {
        self.isRefreshed = isRefreshed
        let songs = lineup.songs, before = lineup.at ?? 0
        first = lineup.at.map { $0 + 1 } ?? 0
        func put(_ id: String, _ kind: Kind, _ high: Double) {
            items.append(Item(id: id, kind: kind, top: self.high, high: high))
            self.high += high
        }
        func put(_ nth: Int) {
            let serial = lineup.serials.indices.contains(nth) ? lineup.serials[nth] : -nth
            put("s\(serial)", .row(nth, songs[nth], serial: serial), row)
        }

        if beforeOpen, before > 0 {
            put("before", .head(Head(part: .before)), isRefreshed ? 34 : 36)
            for nth in max(0, before - shown)..<before { put(nth) }
        }
        // A heading wherever the songs come from somewhere else than the one before.
        var runs: [(part: Part, at: Int, many: Int)] = []
        for nth in first..<max(first, songs.count) {
            let part = Self.part(of: songs[nth])
            if runs.last?.part != part { runs.append((part, nth, 0)) }
            runs[runs.count - 1].many += 1
        }
        if runs.count > Self.mostParts { runs = [(.mixed, first, songs.count - first)] }
        let last = min(songs.count, first + shown)
        var seen: [Part] = [], turn = 0
        for nth in first..<max(first, last) {
            if turn < runs.count, runs[turn].at == nth {
                let run = runs[turn], head = Head(part: run.part, many: run.many, again: seen.contains(run.part))
                put("\(run.part) \(seen.count { $0 == run.part })", .head(head), heading(head, lineup.from))
                seen.append(run.part)
                turn += 1
            }
            put(nth)
        }
        if lineup.current != nil, first >= songs.count {
            put("rest", .rest(lineup.repeat == "all" ? "Then the queue starts over." : lineup.repeat == "one" ? "This song repeats." : autoplay ? "Autoplay lines up songs that fit before this one ends." : "Nothing comes after this song."), 40)
        }
        if last < songs.count { put("more", .rest("and \(plural(songs.count - last, "more song", "more songs"))"), 40) }
    }

    /// How high a heading is.
    private func heading(_ head: Head, _ from: Lineup.From?) -> Double {
        switch head.part {
        case .mixed, .added: isRefreshed ? 36 : 38
        case .auto: isRefreshed ? 54 : 55
        case .before: isRefreshed ? 34 : 36
        case .from:
            if head.again || Self.name(from) == nil { isRefreshed ? 34 : 36 } else if (from?.cover ?? "").isEmpty { isRefreshed ? 59 : 60 } else { isRefreshed ? 60 : 62 }
        }
    }

    func top(of id: String) -> Double? { items.first { $0.id == id }?.top }
    func item(at y: Double) -> Item? { items.first { y >= $0.top && y < $0.top + $0.high } }

    // MARK: Where the songs come from

    static func name(_ from: Lineup.From?) -> String? {
        if let name = from?.name, !name.isEmpty { return name }
        return ["mix": "Daily mix", "thisday": "On this day", "favorites": "Favorites", "songs": "Songs", "history": "History", "vibe": "Talk a vibe", "chain": "How are these two connected?"][from?.kind ?? ""]
    }

    /// The page it names, where this version has that page.
    static func place(_ from: Lineup.From?) -> Place? {
        guard let from else { return nil }
        let id = from.id.flatMap { $0.isEmpty ? nil : $0 }
        return switch from.kind {
        case "album": id.map(Place.album)
        case "artist": id.map(Place.artist)
        case "person": id.map(Place.person)
        case "month": .playlists
        case "favorites": .favorites
        case "songs": .songs(id ?? "title")
        case "history": .history(id ?? "")
        case "mix": .mix
        case "thisday": .thisDay
        case "vibe": .vibe(id ?? "")
        case "chain": .chain(id ?? "")
        // Song Radio comes from no page of its own.
        case "radio": nil
        case "playlist": id.map(Place.playlist)
        default: nil
        }
    }

    // MARK: A song that is pulled

    /// Where a pulled song would go, and how far each thing moves to make room. The headings between the rows make room too.
    struct Pull: Equatable {
        let id: String
        var by = 0.0

        /// The place among the songs to come that it is nearest to.
        func to(_ plan: QueuePlan) -> (from: Int, to: Int)? {
            let rows = plan.rowsToCome
            guard let mine = rows.firstIndex(where: { $0.id == id }) else { return nil }
            let top = rows[mine].top + by
            var to = mine
            while to + 1 < rows.count, top > (rows[to].top + rows[to + 1].top) / 2 { to += 1 }
            while to > 0, top < (rows[to].top + rows[to - 1].top) / 2 { to -= 1 }
            return (mine, to)
        }

        func moves(_ plan: QueuePlan) -> [String: Double] {
            guard let (mine, to) = to(plan) else { return [:] }
            let rows = plan.rowsToCome, from = rows[mine].top, goal = rows[to].top
            var all = [id: by]
            for item in plan.items where item.id != id && (item.nth ?? plan.first) >= plan.first {
                if case .rest = item.kind { continue }
                if item.nth == nil {
                    if item.top > from, item.top < goal { all[item.id] = -plan.row } else if item.top < from, item.top > goal { all[item.id] = plan.row }
                } else if item.top > from, item.top <= goal { all[item.id] = -plan.row } else if item.top < from, item.top >= goal { all[item.id] = plan.row }
            }
            return all
        }
    }

    var rowsToCome: [Item] { items.filter { ($0.nth ?? -1) >= first } }
}

/// What the foot of the queue says: how long is left, and when that is over.
struct QueueTime: Equatable {
    let left: String, until: String

    init(_ lineup: Lineup, at: Double, length: Double, now: Date = .now) {
        let first = lineup.at.map { $0 + 1 } ?? 0
        func sum(_ songs: some Sequence<Song>) -> Double { songs.reduce(0) { $0 + ($1.seconds ?? 0) } }
        let left = max(0, length - at)
        switch lineup.sleep {
        case .afterSong?: (self.left, until) = ("Stops after this song", Self.day(now + left))
        case .at(let time)?: (self.left, until) = ("Stops in \(Self.hours(time - now.timeIntervalSince1970))", "about \(Self.day(Date(timeIntervalSince1970: time)))")
        case nil:
            if lineup.repeat != "off" { (self.left, until) = (lineup.repeat == "one" ? "This song repeats" : "\(Self.hours(sum(lineup.songs))), over and over", "") } else {
                let all = left + sum(lineup.songs.dropFirst(first))
                (self.left, until) = ("\(Self.hours(all)) left", "until \(Self.day(now + all))")
            }
        }
    }

    static func hours(_ seconds: Double) -> String {
        let minutes = max(1, Int((seconds / 60).rounded())), whole = minutes / 60
        return [whole > 0 ? "\(whole) h" : nil, minutes % 60 > 0 ? "\(minutes % 60) min" : nil].compactMap(\.self).joined(separator: " ")
    }

    static func day(_ time: Date) -> String {
        time.formatted(Date.FormatStyle(date: .omitted, time: .shortened, locale: Locale(identifier: "en_US"))).replacing("\u{202F}", with: " ")
    }
}
