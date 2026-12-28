import SwiftUI

/// What each release brought. The list is today's own (`app/ui/news.js`), of which this app has a copy.
struct NewRelease: Decodable, Identifiable, Equatable, Sendable {
    let release: Int
    let date: String?
    /// The new thing in a few words, what it does, and where to find it.
    let name: String, line: String, `where`: String
    /// Where Show me goes, and the picture of it.
    let go: String, drawing: String
    /// The small things that were put right.
    let fixed: [String]
    var id: Int { release }

    static let all: [NewRelease] = Change.words(of: "news.js", from: "const NEWS = ").flatMap { try? JSONDecoder().decode([NewRelease].self, from: $0) } ?? []
}

/// What is loved, for the drawings: covers and songs.
struct Loved: Sendable {
    var covers: [String] = [], songs: [Song] = []

    /// Another few first for each release, so that no two are lit alike.
    func of(_ release: Int) -> Loved {
        guard !covers.isEmpty else { return self }
        let from = release * 5 % covers.count
        return Loved(covers: Array(covers[from...] + covers[..<from]), songs: songs)
    }
    func cover(_ at: Int) -> String? { covers.isEmpty ? nil : covers[at % covers.count] }

    static func ask(_ engine: Engine) async -> Loved {
        guard let told = try? await engine.ask("favorites", ["have": nil], as: Marked<FavoritesPage>.self), let page = told.page else { return Loved() }
        var covers: [String] = []
        for case let cover? in page.songs.map(\.cover) + page.albums.map(\.cover) where !cover.isEmpty && !covers.contains(cover) { covers.append(cover) }
        return Loved(covers: covers, songs: page.songs)
    }
}

/// The screen after an update: what the release brought, over everything but the player bar. It opens by itself once for each
/// release, and only while nothing plays, is typed, dragged or asked. While a song plays the bar says that the release is
/// in, and a square stays on the Settings key. It is counted as seen the moment it opens (`app/ui/news-screen.js`).
@MainActor @Observable
final class NewsModel {
    struct Leaf: Identifiable {
        let release: NewRelease, loved: Loved, shades: Colours.Shades?
        var id: Int { release.release }
    }

    /// How long things take, in seconds.
    struct Times {
        /// How often it looks whether the moment is there, and how often in a row it has to be.
        var looks = 0.3, calm = 3
        /// How long what is loved, and its colours, are waited for: longer where nobody pressed for it.
        var pressed = 1.5, byItself = 6.0
        /// How long the bar says that a release is in.
        var said = 8
    }

    private(set) var leaves: [Leaf] = []
    private(set) var at = 0
    private(set) var isOpen = false
    /// Something is still to be seen: a square on the Settings key.
    private(set) var isWaiting = false
    /// The release that the bar says is in.
    private(set) var says: NewRelease?
    /// One of the keys of the bar's line is pointed at.
    @ObservationIgnored var isPointed = false

    @ObservationIgnored var all = NewRelease.all
    @ObservationIgnored var times = Times()
    /// The highest release that was shown.
    @ObservationIgnored var seen: Int? = UserDefaults.standard.object(forKey: "news-seen") as? Int
    @ObservationIgnored var keeps: (Int) -> Void = { UserDefaults.standard.set($0, forKey: "news-seen") }
    @ObservationIgnored var tells: (String) -> Void = { _ in }
    /// It would be in the way of something. And nobody would mind it opening by itself.
    @ObservationIgnored var isInTheWay: () -> Bool = { false }
    @ObservationIgnored var mayOpen: () -> Bool = { true }
    /// A song plays, and whether the bar is on show and has nothing of its own to say.
    @ObservationIgnored var plays: () -> Bool = { false }
    @ObservationIgnored var barIsSeen: () -> Bool = { true }
    @ObservationIgnored var barIsFree: () -> Bool = { true }
    /// What it would open over.
    @ObservationIgnored var under: () -> String = { "" }
    @ObservationIgnored var turned: (Bool) -> Void = { _ in }
    @ObservationIgnored var goes: (String) -> Void = { _ in }
    @ObservationIgnored var doneTyping: () -> Void = {}

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let covers: Covers
    @ObservationIgnored private(set) var coming = 0
    @ObservationIgnored private var waits: Task<Void, Never>?
    @ObservationIgnored private var saying: Task<Void, Never>?

    init(engine: Engine, covers: Covers) { (self.engine, self.covers) = (engine, covers) }

    var unseen: [NewRelease] { all.filter { $0.release > seen ?? (all.first?.release ?? 0) - 1 } }
    func has(_ release: Int) -> Bool { all.contains { $0.release == release } }

    // MARK: Opening and shutting

    /// From the list. Behind one that is new come the older ones that were missed too.
    func open(release: Int) {
        guard let one = all.first(where: { $0.release == release }) else { return }
        let list = unseen.contains(one) ? unseen.filter { $0.release <= release } : [one]
        Task { await open(list) }
    }
    func openUnseen() { let list = unseen; Task { await open(list) } }

    /// It is on show only once its colours are there, so it looks again then. False when it would be in the way by now.
    @discardableResult
    func open(_ list: [NewRelease], byItself: Bool = false) async -> Bool {
        guard !isOpen, !list.isEmpty else { return true }
        // Whoever presses for it is done with what they typed.
        if !byItself { doneTyping() }
        coming += 1
        let mine = coming, over = under(), until = Date.now.addingTimeInterval(byItself ? times.byItself : times.pressed)
        final class Box { var loved: Loved?; var shades: [Int: Colours.Shades] = [:]; var left = 0 }
        let box = Box()
        Task {
            let loved = await Loved.ask(engine)
            box.left = list.count
            box.loved = loved
            for one in list {
                Task {
                    let mine = loved.of(one.release)
                    box.shades[one.release] = await covers.shades(Array(mine.covers.prefix(4)))
                    box.left -= 1
                }
            }
        }
        while box.loved == nil || box.left > 0, Date.now < until { try? await Task.sleep(for: .milliseconds(20)) }
        guard mine == coming else { return true }
        if byItself, !mayOpen() { return false }
        if !byItself, isInTheWay() || under() != over {
            if !unseen.isEmpty, waits == nil { isWaiting = true }
            return false
        }
        leaves = list.map { Leaf(release: $0, loved: (box.loved ?? Loved()).of($0.release), shades: box.shades[$0.release]) }
        at = 0
        saw(list[0].release)
        // An older one from the list leaves the square for the newest.
        if unseen.isEmpty { isWaiting = false }
        hush()
        tells("news: shown, release \(list.map { "\($0.release)" }.joined(separator: ", "))")
        isOpen = true
        turned(true)
        return true
    }

    /// True when it was open.
    @discardableResult
    func shut() -> Bool {
        guard isOpen else { return false }
        isOpen = false
        turned(false)
        return true
    }

    func turn(to: Int) { if isOpen { at = max(0, min(leaves.count - 1, to)) } }
    func next() { if at == leaves.count - 1 { shut() } else { turn(to: at + 1) } }
    func show(_ release: NewRelease) {
        shut()
        goes(release.go)
    }

    private func saw(_ release: Int) {
        guard seen.map({ release > $0 }) ?? true else { return }
        seen = release
        keeps(release)
    }

    // MARK: By itself

    func begins() {
        guard let oldest = unseen.last else { return }
        // The first time only the newest is new. From here on none is left out.
        saw(oldest.release - 1)
        waits = Task { [weak self] in
            var calm = 0
            while !Task.isCancelled {
                guard let looks = self?.times.looks else { return }
                try? await Task.sleep(for: .seconds(looks))
                guard let self else { return }
                calm = mayOpen() ? calm + 1 : 0
                if plays() ? !barIsSeen() : calm < times.calm { continue }
                if unseen.isEmpty || isOpen { break }
                if plays() {
                    say()
                    break
                }
                if await open(unseen, byItself: true) { break }
                calm = 0
            }
            self?.waits = nil
        }
    }

    private func say() {
        guard let newest = all.first else { return }
        isWaiting = true
        tells("news: release \(newest.release) is in. A song plays, so only the bar says so")
        says = newest
        saying?.cancel()
        saying = Task { [weak self] in
            // Only the time in which it can be read counts, and it stays while one of its keys is pointed at.
            var left = self?.times.said ?? 0
            while left > 0 {
                try? await Task.sleep(for: .seconds(1))
                guard !Task.isCancelled, let self else { return }
                if barIsSeen(), barIsFree(), !isPointed { left -= 1 }
            }
            self?.says = nil
        }
    }

    func hush() {
        saying?.cancel()
        says = nil
    }
}
