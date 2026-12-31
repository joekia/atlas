import Foundation
import Observation

// Everything that was listened to, by any names, dates and times: the numbers, a year of days, what was played most, and
// every session. The engine reads the words and makes every count (`engine/src/history.rs`, `engine/src/when.rs`); today's
// page is `app/ui/history.js` (`docs/swift/screens.md`, section 20).

/// A song that was heard. Without an id it is not in the library.
struct PastSong: Decodable, Hashable, Sendable {
    var id: String?
    var title: String?
    var artist: String?
    var album_id: String?, album: String?
    /// How often, in what was played most.
    var times: Int?
    /// When, in a session, and whether it is what was asked for.
    var time: String?
    var hit: Bool?

    /// As the wishlist takes it, when it is not in the library.
    var missing: Release? { id == nil && title?.isEmpty == false && artist?.isEmpty == false ? Release(title: title, artist: artist, kind: "song", of: album) : nil }
}

struct PastPage: Decodable, Sendable {
    /// What was understood of the words from one place in them to another. `lead` is where the words before it begin that
    /// go with it: "in 2019".
    struct Read: Decodable, Hashable, Sendable { var kind: String; var label: String; var lead: Int; var from: Int; var to: Int }
    struct Year: Decodable, Equatable, Sendable {
        var year: Int
        /// The first and the last there is something of.
        var years: [Int]
        /// The weekday of its first day, Sunday 0.
        var first: Int
        var days: [Int]
        var shades: [Int]
        /// The days that are asked for.
        var from: Int
        var to: Int
        var today: Int?
        var listens: Int
        var on: Int
    }
    struct Somebody: Decodable, Hashable, Sendable { var id: String?; var name: String?; var cover: String?; var times: Int; var first: String? }
    struct Record: Decodable, Hashable, Sendable { var id: String?; var title: String?; var artist: String?; var year: Int?; var times: Int }
    struct Top: Decodable, Sendable { var artists: [Somebody]; var albums: [Record]; var songs: [PastSong] }
    struct Fresh: Decodable, Sendable { var count: Int; var some: [Somebody] }
    struct Family: Decodable, Hashable, Sendable { var name: String; var listens: Int; var own: Double }
    struct Session: Decodable, Hashable, Sendable {
        var at: Double
        var day: String
        /// Its day as it is typed, and what a queue calls it.
        var date: String
        var name: String
        var time: String
        var listens: Int
        var found: Int
        var seconds: Double
        var songs: [PastSong]
    }
    struct Sessions: Decodable, Sendable { var count: Int; var some: [Session] }

    var mark: String
    var read: [Read]
    var since: String?
    var all: Int
    var listens: Int
    var seconds: Double
    var days: Int
    var artists: Int
    var songs: Int
    /// How many in as long a time before.
    var before: Int?
    var calendar: Year
    var top: Top
    var new: Fresh
    var hours: [Int]
    var week: [Int]
    var families: [Family]
    var sittings: Sessions
}

/// One History page: what is asked for, and what came of it.
@MainActor @Observable
final class History {
    enum View: String, CaseIterable { case most, days; var words: String { self == .most ? "Most played" : "Day by day" } }
    /// The longest text that is read.
    static let letters = 120

    /// What is asked for, and what is in the field now.
    fileprivate(set) var words: String
    var typed: String
    /// The year whose days are drawn, when it is another one than goes with the words.
    fileprivate(set) var year: Int?
    /// Typed, and not pressed: that may have meant something else than was read.
    fileprivate(set) var byHand = false
    fileprivate(set) var page: PastPage?
    /// The sessions that are on show. More come as the end comes near.
    fileprivate(set) var sessions: [PastPage.Session] = []
    fileprivate(set) var why = ""
    /// Goes up when the lower part is another one.
    fileprivate(set) var turn = 0
    /// Goes up when the field should be typed in.
    private(set) var wants = 0
    @ObservationIgnored fileprivate var asked = 0
    @ObservationIgnored fileprivate var waits: Task<Void, Never>?
    @ObservationIgnored fileprivate var asksMore = false
    @ObservationIgnored private var drawn = ""

    init(words: String) { (self.words, typed) = (words, words) }

    var hasMore: Bool { page.map { sessions.count < $0.sittings.count } ?? false }
    var songs: [Song] { ((page?.top.songs ?? []) + sessions.flatMap(\.songs)).compactMap { one in one.id.map { Song(id: $0, title: one.title) } } }

    fileprivate func draw(_ page: PastPage) {
        self.page = page
        why = ""
        // Another year of the calendar changes nothing under it.
        let what = "\(page.mark) \(words) \(ExplorePage.today())"
        guard what != drawn else { return }
        (drawn, sessions) = (what, page.sittings.some)
        turn += 1
    }

    /// The same for a page of its own, when nothing was asked for but all of it.
    func whole() -> History? {
        guard words.isEmpty, year == nil, let page else { return nil }
        let next = History(words: "")
        next.draw(page)
        return next
    }

    fileprivate func add(_ more: PastPage.Sessions) { sessions += more.some }

    /// What is on show, in words: "Radiohead, last summer, at night", and the days of it for the line under it.
    var name: (name: String, days: String) {
        guard let page else { return ("", "") }
        let rest = Self.words(words, without: page.read).replacing("\"", with: " ").split(whereSeparator: \.isWhitespace).joined(separator: " ")
        let labels = page.read.map { $0.label.components(separatedBy: " · ") }
        var days = labels.compactMap { $0.count > 1 && !$0[1].isEmpty ? $0[1] : nil }
        if !page.read.contains(where: { $0.kind == "date" }), let since = page.since { days.append("Since \(since)") }
        let name = ([rest] + labels.map { $0[0] }).filter { !$0.isEmpty }.joined(separator: ", ")
        return (name.isEmpty ? "All time" : name, days.joined(separator: " // "))
    }

    /// The date that is asked for as it was typed. None when there are more than one, which no key stands for.
    var date: String? {
        let dates = page?.read.filter { $0.kind == "date" } ?? []
        return dates.count > 1 ? nil : dates.first.map { Self.part(words, $0.from, $0.to).lowercased() } ?? ""
    }

    /// The words without what was read in them.
    nonisolated static func words(_ words: String, without read: [PastPage.Read]) -> String {
        var rest = "", at = 0
        for one in read {
            rest += part(words, at, one.lead)
            at = one.to
        }
        return rest + part(words, at, words.utf16.count)
    }

    /// The words with this in the place of what is of its kind in them. A weekday or a time that is there already goes.
    nonisolated static func words(_ words: String, _ read: [PastPage.Read], with stretch: String, _ kind: String) -> String {
        let mine = read.filter { $0.kind == kind }, was = mine.contains { part(words, $0.from, $0.to).lowercased() == stretch }
        return oneLine("\(Self.words(words, without: mine)) \(was && kind != "date" ? "" : stretch)")
    }

    /// The words with one of the things that were read in them in quotes: then its words are looked for.
    nonisolated static func quoted(_ words: String, _ one: PastPage.Read) -> String {
        "\(part(words, 0, one.from))\"\(part(words, one.from, one.to).replacing("\"", with: ""))\"\(part(words, one.to, words.utf16.count))"
    }

    /// The places are the engine's, which counts them as a page does.
    nonisolated static func part(_ words: String, _ from: Int, _ to: Int) -> String {
        let all = Array(words.utf16), from = min(max(0, from), all.count)
        return String(decoding: all[from..<min(max(from, to), all.count)], as: UTF16.self)
    }

    fileprivate func set(_ words: String, byHand: Bool = false) { (self.words, year, self.byHand) = (words, nil, byHand) }
    fileprivate func turn(to year: Int) { self.year = year }
    fileprivate func type() { wants += 1 }
}

extension LibraryModel {
    /// Asks for what the words say now. A late answer never takes the place of a newer one.
    func ask(_ history: History) async {
        history.waits?.cancel()
        history.asked += 1
        let mine = history.asked
        for page in trail + [here].compactMap(\.self) { if case .history(let its)? = page.content, its === history { page.place = .history(history.words) } }
        do throws(Because) {
            let told = try await fetched(history)
            guard mine == history.asked else { return }
            history.draw(told)
            if case .history(let on)? = here?.content, on === history { say("") }
            markFiles()
        } catch { if mine == history.asked { say(error.why, wrong: true) } }
    }

    private func question(_ history: History) -> [String: Json] { ["typed": .text(history.words), "now": .number(Date.now.timeIntervalSince1970.rounded(.down)), "zone": Zone.ahead()] }

    private func fetched(_ history: History) async throws(Because) -> PastPage {
        var asks = question(history)
        asks["year"] = history.year.map { .number(Double($0)) } ?? Json.none
        return try await engine.ask("history", .object(asks))
    }

    /// The first answer, which the page waits for.
    func open(_ history: History) async throws(Because) { history.draw(try await fetched(history)) }

    func typed(_ history: History) {
        history.waits?.cancel()
        history.waits = Task {
            try? await Task.sleep(for: .milliseconds(140))
            let words = history.typed.trimmingCharacters(in: .whitespaces)
            guard !Task.isCancelled, words != history.words else { return }
            history.set(words, byHand: true)
            await ask(history)
        }
    }

    /// Puts a date, a day of the week or a time in place of the one there is. The same once more takes it out.
    func write(_ stretch: String, _ kind: String = "date", in history: History) {
        history.set(History.words(history.words, history.page?.read ?? [], with: stretch, kind))
        history.typed = history.words
        Task { await ask(history) }
    }

    func empty(_ history: History) {
        history.set("")
        history.typed = ""
        Task { await ask(history) }
    }

    func unread(_ one: PastPage.Read, in history: History) {
        history.set(History.quoted(history.words, one), byHand: true)
        history.typed = history.words
        history.type()
        Task { await ask(history) }
    }

    /// Another year of the calendar. What is asked for stays as it is.
    func turn(_ history: History, to year: Int) {
        history.turn(to: year)
        Task { await ask(history) }
    }

    func more(_ history: History) async {
        guard history.hasMore, !history.asksMore else { return }
        history.asksMore = true
        let mine = history.turn
        var asks = question(history)
        asks["from"] = .number(Double(history.sessions.count))
        do throws(Because) {
            let told: PastPage.Sessions = try await engine.ask("history_more", .object(asks))
            if mine == history.turn {
                history.add(told)
                markFiles()
            }
        } catch { if mine == history.turn { history.why = error.why } }
        history.asksMore = false
    }

    // MARK: Playing them

    /// A song whole, and which of a session's it is.
    private struct Whole: Decodable, Sendable {
        var song: Song
        var nth: Int
        private enum Keys: String, CodingKey { case nth }
        init(from decoder: any Decoder) throws {
            song = try Song(from: decoder)
            nth = try decoder.container(keyedBy: Keys.self).decode(Int.self, forKey: .nth)
        }
    }

    private func whole(at: Double? = nil, ids: [String]? = nil) async -> [Whole] {
        do throws(Because) {
            let songs: [Whole] = try await engine.ask("history_songs", ["at": at.map(Json.number) ?? .none, "ids": ids.map { .list($0.map(Json.text)) } ?? .none])
            if songs.isEmpty { say("None of these are in your library any more.") }
            return songs
        } catch {
            say(error.why, wrong: true)
            return []
        }
    }

    /// Plays what was played most, from one of them on.
    func playMost(_ history: History, from id: String) async {
        let ids = history.page?.top.songs.compactMap(\.id) ?? [], name = history.name.name
        let songs = await whole(ids: ids).map(\.song)
        guard !songs.isEmpty else { return }
        play(songs, at: songs.firstIndex { $0.id == id } ?? 0, from: .init(kind: "history", id: history.words, name: "Most played, \(name == "All time" ? "all time" : name)", cover: nil))
    }

    /// Plays a session again, from one of its songs on.
    func play(_ session: PastPage.Session, from nth: Int) async {
        let songs = await whole(at: session.at)
        guard !songs.isEmpty else { return }
        let at = songs.firstIndex { $0.nth >= nth } ?? 0
        play(songs.map(\.song), at: at, from: .init(kind: "history", id: session.date, name: session.name, cover: songs[at].song.cover))
    }

    /// All of these of which only the ids are known, in their order.
    func whole(songs: [Song]) async -> [Song] {
        let known = Dictionary(await whole(ids: Array(Set(songs.map(\.id)))).map { ($0.song.id, $0.song) }) { one, _ in one }
        return songs.compactMap { known[$0.id] }
    }

    func lineUp(_ id: String, next: Bool) async {
        let songs = await whole(ids: [id]).map(\.song)
        if !songs.isEmpty { add(songs, next: next) }
    }
}
