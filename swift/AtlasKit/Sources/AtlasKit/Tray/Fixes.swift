import Foundation
import Observation
import SwiftUI

// What Library Doctor found wrong with the music that is here, as the engine tells it (`engine/src/fixes.rs`, `repair.rs`).
// What can be done comes with its words, and with what is sent back when it is pressed.

struct FixKey: Decodable, Hashable, Sendable {
    struct Sure: Decodable, Hashable, Sendable { var question: String; var yes: String; var warning: String? }
    var words: String
    var what: Json
    var main: Bool?, danger: Bool?
    var sign: String?
    /// What is asked first.
    var sure: Sure?
}

struct FixSong: Decodable, Hashable, Sendable {
    /// Repairing it, and how far that is.
    struct Repair: Decodable, Hashable, Sendable {
        struct Copy: Decodable, Hashable, Sendable { var id: Json?; var time: String?; var title: String?; var words: String?; var keys: [FixKey] }
        /// Yours or the new one, to be heard from the same moment.
        struct Heard: Decodable, Hashable, Sendable { var name: String; var time: String?; var far: Double; var from: Double?; var new: Json? }
        /// "none" when nobody asked for it.
        var state: String
        var words: String?, note: String?
        var far: Double?
        var copies: [Copy]
        var hear: [Heard]
        var keys: [FixKey]
    }
    var id: Json?, disc: Json?, track: Json?
    var title: String?, words: String?
    /// Where in it something is wrong, from 0 to 1, and whether nothing comes after that.
    var spot: Double?
    var ends: Bool
    /// The second to hear it from.
    var from: Double?
    var repair: Repair?
}

struct FixWrong: Decodable, Hashable, Sendable {
    var kind: String, words: String
    var note: String?, quote: String?
    var songs: [FixSong]?
    /// Each song of the album, true where it is here, when that is known, and how much of it is here.
    var squares: [Bool]?
    var far: Double?
    var names: [String]?
    var keys: [FixKey]
    var fine: FixKey?
    var isBad: Bool { kind == "decode" || kind == "short" }
}

/// Something that can be dealt with: an album, an album that is here more than once, or a row of the other things.
struct FixThing: Decodable, Hashable, Sendable, Identifiable {
    struct Copy: Decodable, Hashable, Sendable { var album: String?; var cover: String?; var pick: Bool; var folder: String?; var facts: String?; var note: String?; var keys: [FixKey] }
    struct Line: Decodable, Hashable, Sendable { var words: String; var keys: [FixKey] }
    var key: String
    var title: String?, artist: String?
    var keys: [FixKey]
    var album: String?, cover: String?, facts: String?
    var wanted: Bool?
    var wrongs: [FixWrong]?
    var copies: [Copy]?
    var words: String?
    var lines: [Line]?
    var id: String { key }
}

struct FixesTold: Decodable, Sendable {
    struct Part: Decodable, Hashable, Sendable { var name: String; var title: String; var about: String; var count: Int; var keys: [FixKey]; var rows: [FixThing] }
    var count: Int
    var about: [String]
    /// How far Doctor is while it looks.
    var checking: String?
    var wrong: String?
    var check: FixKey
    var albums: [FixThing]
    var copies: [FixThing]
    var parts: [Part]
    var out: [TrayTold.Out]
    var busy: Bool?
}

/// The Fixes tab as it is on show. What was dealt with stays where it was, faded, with the way back, for as long as the
/// page is open.
@MainActor @Observable
final class FixesPage {
    struct Went { var said = ""; var undo: Json?; var isWrong = false; var isBack = false; var one: FixThing }
    struct Line: Identifiable { var one: FixThing; var went: Went?; var isGone = false; var id: String { one.key } }
    struct Part: Identifiable { var name: String; var title: String; var about: String; var count: Int; var keys: [FixKey]; var lines: [Line]; var id: String { name } }

    private(set) var told: FixesTold?
    private(set) var albums: [Line] = []
    private(set) var copies: [Line] = []
    private(set) var parts: [Part] = []
    /// Keys that wait for an answer, by what they ask for.
    private(set) var asks: Set<Json> = []
    /// What could not be done, by the thing it was to be done with, and what became of a whole part.
    private(set) var wrongs: [String: String] = [:]
    let said = RowNotes()
    /// Songs whose copies are all shown, and lists of names that are.
    var unfolded: Set<String> = []
    var showsOut = false
    private var went: [String: Went] = [:]
    @ObservationIgnored private var orders: [String: [String]] = [:]

    func take(_ page: FixesTold) {
        told = page
        went = went.filter { !$0.value.isBack }
        wrongs = [:]
        draw()
    }

    var isEmpty: Bool { told.map { $0.albums.isEmpty && $0.copies.isEmpty && $0.parts.isEmpty && went.isEmpty } ?? false }

    func does(_ what: Json, for one: String, _ act: () async throws(Because) -> Void) async {
        guard asks.insert(what).inserted else { return }
        defer { asks.remove(what) }
        wrongs[one] = nil
        do throws(Because) { try await act() } catch { wrongs[one] = error.why }
    }

    /// What a press came to.
    func did(_ one: FixThing, said: String, undo: Json?) {
        went[one.key] = Went(said: said, undo: undo, one: one)
        draw()
    }

    func undo(of key: String) -> Json? { went[key].flatMap { $0.isBack ? nil : $0.undo } }

    /// It is as it was, and shown as it was until Doctor tells of it again. With a word on why, it is not.
    func undid(_ key: String, why: String? = nil) {
        guard var was = went[key] else { return }
        if let why { (was.said, was.isWrong) = (why, true) } else { was = Went(isBack: true, one: was.one) }
        went[key] = was
        draw()
    }

    private func draw() {
        guard let told else { return }
        albums = inOrder("albums", told.albums)
        copies = inOrder("copies", told.copies)
        var all = parts
        for one in told.parts where !all.contains(where: { $0.name == one.name }) { all.append(Part(name: one.name, title: one.title, about: one.about, count: 0, keys: [], lines: [])) }
        parts = all.map { was in
            var part = was
            let now = told.parts.first { $0.name == was.name }
            (part.count, part.keys, part.lines) = (now?.count ?? 0, now?.keys ?? [], inOrder(was.name, now?.rows ?? []))
            return part
        }
    }

    /// The things of one list, in the order they had, with those that were dealt with where they were.
    private func inOrder(_ name: String, _ all: [FixThing]) -> [Line] {
        let order = orders[name, default: []], here = Set(all.map(\.key))
        var lines = all.map { Line(one: $0, went: went[$0.key]) }
        lines += order.filter { !here.contains($0) }.compactMap { key in went[key].map { Line(one: $0.one, went: $0, isGone: !$0.isBack) } }
        let places = Dictionary(order.enumerated().map { ($1, $0) }) { first, _ in first }
        lines = lines.enumerated().sorted { (places[$0.element.id] ?? order.count, $0.offset) < (places[$1.element.id] ?? order.count, $1.offset) }.map(\.element)
        orders[name] = lines.map(\.id)
        return lines
    }
}

extension LibraryModel {
    private struct FixSaid: Decodable, Sendable { var said: String?; var undo: Json? }

    private func sure(_ key: FixKey) async -> Bool {
        guard let sure = key.sure else { return true }
        return await asks.sure(sure.question, words: sure.yes, warning: sure.warning)
    }

    private func fixTell(_ what: Json) async throws(Because) -> FixSaid { try await engine.ask("fixes_tell", ["what": what]) }

    /// Both are asked for again after a press: what Doctor did may have come in, or gone out.
    private func fixesAgain(_ page: TrayPage) async {
        page.soon(.tray)
        page.soon(.fixes)
        await page.ask(.fixes, engine)
        await page.looks(engine)
    }

    /// Presses a key on something that needs a fix.
    func fix(_ page: TrayPage, _ one: FixThing, _ key: FixKey) async {
        guard await sure(key) else { return }
        var isDone = false
        await page.ill.does(key.what, for: one.key) { () async throws(Because) in
            let answer = try await fixTell(key.what)
            page.ill.did(one, said: answer.said ?? "", undo: answer.undo.flatMap { $0 == .none ? nil : $0 })
            isDone = true
        }
        if isDone { await fixesAgain(page) }
    }

    func unfix(_ page: TrayPage, _ key: String) async {
        guard let undo = page.ill.undo(of: key), !page.ill.asks.contains(undo) else { return }
        await page.ill.does(undo, for: key) { () async throws(Because) in
            do throws(Because) {
                _ = try await fixTell(undo)
                page.ill.undid(key)
            } catch { page.ill.undid(key, why: error.why) }
        }
        await fixesAgain(page)
    }

    /// A key for a whole part of the page.
    func fixAll(_ page: TrayPage, _ part: String, _ key: FixKey) async {
        guard await sure(key) else { return }
        if await page.ill.said.does(part, { () async throws(Because) -> String? in try await fixTell(key.what).said }) { await fixesAgain(page) }
    }

    /// Has Doctor look through everything now.
    func lookNow(_ page: TrayPage) async {
        let what = page.ill.told?.check.what ?? ["act": "check"]
        await page.ill.does(what, for: "check") { () async throws(Because) in _ = try await fixTell(what) }
        if page.ill.wrongs["check"] == nil { await fixesAgain(page) }
    }

    /// Plays a song of an album from a moment in it, or the new file that may take its place.
    func hear(_ page: TrayPage, _ one: FixThing, _ song: FixSong, from: Double, new: Json? = nil) async {
        var its: [String: Json] = ["album": one.album.map(Json.text) ?? .none, "disc": song.disc ?? .none, "track": song.track ?? .none, "title": .text(song.title ?? "")]
        if let new { its["new"] = new }
        let what = Json.object(its)
        await page.ill.does(what, for: one.key) { () async throws(Because) in
            let found: Json = try await engine.ask("fixes_song", ["song": what])
            player.took(try await engine.ask("queue_hear", ["song": found, "seconds": .number(from)]))
            player.began()
        }
    }
}
