import Foundation
import Observation
import SwiftUI

/// What the app knows of the Inbox wherever it is: how many wait, and what came that nobody has looked at.
@MainActor @Observable
final class TrayModel {
    @ObservationIgnored private let engine: Engine
    /// How many albums wait, and how many that were wanted came since the tab with them was last open.
    private(set) var waits = 0
    private(set) var newsWaits = 0
    /// What came, by its place on the wishlist. It is marked until the app is closed.
    private(set) var news: Set<String> = []
    /// The place on the wishlist of a release whose bookmark was pressed, on every page that shows it. Empty when it was
    /// taken off.
    var wanted: [String: String] = [:]
    /// The same for a song that is known by nothing but its names (`Release.names`).
    var wantedByName: [String: String] = [:]
    /// How long what is thrown out can be put back, in days.
    @ObservationIgnored var days = 14
    /// The number on the app's own icon.
    @ObservationIgnored var badge: (Int) -> Void = { _ in }
    var showsBadge = UserDefaults.standard.string(forKey: "inbox-badge") != "off" {
        didSet {
            UserDefaults.standard.set(showsBadge ? "on" : "off", forKey: "inbox-badge")
            badge(showsBadge ? waits : 0)
        }
    }
    /// Whether anybody can see the window's pages.
    @ObservationIgnored var isSeen: () -> Bool = { true }
    @ObservationIgnored private var countedAt: ContinuousClock.Instant?
    @ObservationIgnored private var newsAt: ContinuousClock.Instant?
    /// The tab the Inbox opens with, when something leads to one.
    @ObservationIgnored var opensAt: TrayPage.Tab?
    /// Soulseek is being asked for a search. And what one of its pages could not be asked is what is said above it.
    @ObservationIgnored var seeks = false
    @ObservationIgnored var isWrong = false

    init(engine: Engine) { self.engine = engine }

    /// When a page asks, for what is told as "an hour ago".
    static func clock(_ have: String? = nil) -> Json {
        ["now": .number(Date.now.timeIntervalSince1970.rounded(.down)), "ahead": .number(Double(TimeZone.current.secondsFromGMT() / 60)), "have": have.map(Json.text) ?? .none]
    }

    func took(_ count: TrayTold.Count) {
        countedAt = .now
        if waits != count.waiting { waits = count.waiting }
        badge(showsBadge ? waits : 0)
    }

    /// How many wait is asked for now and then, wherever the app is. Nothing is said when it is not known.
    func count(after: Duration = .seconds(180)) async {
        guard countedAt.map({ .now - $0 >= after }) ?? true else { return }
        countedAt = .now
        if let count = await engine.tried("inbox_count", as: TrayTold.Count.self, or: "inbox: how many wait is not known.") { took(count) }
    }

    /// Finds what came since the tab with it was last looked at. `isOpen` is true while it is looked at.
    func took(_ arrived: [WishesTold.Arrived], isOpen: Bool) {
        newsAt = .now
        let kept = UserDefaults.standard, newest = arrived.first?.came ?? 0, seen = kept.double(forKey: "wish-seen")
        // The first time, all that came until now is nothing new.
        if seen == 0 { kept.set(newest > 0 ? newest : 1, forKey: "wish-seen") }
        let new = seen > 0 ? arrived.filter { $0.came > seen } : []
        news.formUnion(new.map(\.id))
        if isOpen, newest > seen { kept.set(newest, forKey: "wish-seen") }
        newsWaits = isOpen ? 0 : new.count
    }

    /// Looks whether something came, now and then.
    func lookForNews(after: Duration = .seconds(900)) async {
        guard newsAt.map({ .now - $0 >= after }) ?? true else { return }
        newsAt = .now
        if let told = await engine.tried("wishes", Self.clock(), as: Marked<WishesTold>.self, or: "wishlist: whether something came is not known."), let page = told.page { took(page.arrived, isOpen: false) }
    }

    /// What is said of the tab.
    var says: String {
        (["Inbox"] + [waits > 0 ? plural(waits, "album waits", "albums wait") : "", newsWaits > 0 ? "\(plural(newsWaits, "album", "albums")) you wanted came" : ""].filter { !$0.isEmpty }).joined(separator: ". ")
    }
}

/// What became of the last press on a row, and the rows that wait for an answer, each by its name.
@MainActor @Observable
final class RowNotes {
    struct Note: Equatable { var words: String; var isWrong: Bool }
    fileprivate(set) var notes: [String: Note] = [:]
    private(set) var asks: Set<String> = []

    func says(_ row: String, _ words: String?, isWrong: Bool = false) { notes[row] = (words ?? "").isEmpty ? nil : Note(words: words!, isWrong: isWrong) }

    /// Does something for a row, which rests meanwhile. True when it was done.
    @discardableResult
    func does(_ row: String, _ act: () async throws(Because) -> String?) async -> Bool {
        guard !asks.contains(row) else { return false }
        asks.insert(row)
        defer { asks.remove(row) }
        do throws(Because) {
            says(row, try await act())
            return true
        } catch {
            says(row, error.why, isWrong: true)
            return false
        }
    }
}

/// The Inbox as it is on show: all that is new, under five names.
@MainActor @Observable
final class TrayPage {
    enum Tab: String, CaseIterable, Sendable {
        case waiting, fixes, wanted, releases, arrived
        var name: String { rawValue.capitalized }
        /// What it shows comes from these. The first is waited for when the page opens.
        var from: [Source] {
            switch self {
            case .waiting: [.tray]
            case .fixes: [.fixes]
            case .wanted: [.wishes, .tray]
            case .releases: [.wishes]
            case .arrived: [.wishes, .tray]
            }
        }
    }
    enum Source: Hashable, Sendable { case tray, fixes, wishes }
    /// A row of the wishlist. Taken off, it stays where it is until the tab is left, and has no place there.
    struct Row: Identifiable, Equatable { var one: Want; var place: String?; var id: String { one.id } }
    private struct Asked { var mark: String?; var at: ContinuousClock.Instant?; var nth = 0; var isAsking = false }

    var tab: Tab
    private(set) var tray: TrayTold?
    private(set) var wishes: WishesTold?
    /// What stands on the lists. It rests while something on them is taken off or left out.
    private(set) var rows: [Row] = []
    private(set) var shown: WishesTold?
    /// Releases that were left out since they were drawn.
    private(set) var leftOut: Set<String> = []
    private(set) var wrong: [Source: String] = [:]
    let said = RowNotes()
    /// What needs a fix, and how many albums do.
    let ill = FixesPage()
    private(set) var illCount = 0
    @ObservationIgnored private var illCountedAt: ContinuousClock.Instant?
    var notes: [String: RowNotes.Note] { said.notes }
    var asks: Set<String> { said.asks }
    /// Which of the new releases are on show, and how many cards.
    var picked = "fresh"
    /// What is opened to its files, and the trash.
    var opened: Set<String> = []
    var showsTrash = false
    /// The list the pointer is among. What is on it keeps its place, so that a key never becomes another row's.
    @ObservationIgnored var pointed: String?
    @ObservationIgnored private var went: [String: String] = [:]
    @ObservationIgnored private var asked: [Source: Asked] = [:]
    @ObservationIgnored let model: TrayModel

    init(_ tab: Tab, model: TrayModel) { (self.tab, self.model) = (tab, model) }

    /// As it is when one comes to the Inbox anew: with nothing opened to its files. Without a tab it stays on the last one.
    func fresh(at tab: Tab?) {
        (picked, opened, showsTrash) = ("fresh", [], false)
        // What waits comes first by itself. That is not the tab somebody chose.
        if tab == .waiting { self.tab = .waiting } else if let tab { _ = open(tab) }
        settle()
    }

    // MARK: Asking

    /// Asks for one of them. What it could not answer is said on the tab, and what is on show stays. An answer that was
    /// asked for before another one, or before a press, counts for nothing.
    func ask(_ source: Source, _ engine: Engine) async {
        var mine = asked[source, default: Asked()]
        mine.nth += 1
        mine.isAsking = true
        asked[source] = mine
        do throws(Because) {
            switch source {
            case .tray:
                let got: Marked<TrayTold> = try await engine.ask("inbox", TrayModel.clock(mine.mark))
                guard asked[source]?.nth == mine.nth else { return }
                if let mark = got.mark { asked[source]?.mark = mark }
                if let page = got.page { take(page) }
            case .fixes:
                let got: Marked<FixesTold> = try await engine.ask("fixes", TrayModel.clock(mine.mark))
                guard asked[source]?.nth == mine.nth else { return }
                if let mark = got.mark { asked[source]?.mark = mark }
                if let page = got.page {
                    ill.take(page)
                    (illCount, illCountedAt) = (page.count, .now)
                }
            case .wishes:
                let got: Marked<WishesTold> = try await engine.ask("wishes", TrayModel.clock(mine.mark))
                guard asked[source]?.nth == mine.nth else { return }
                if let mark = got.mark { asked[source]?.mark = mark }
                if let page = got.page { take(page) }
            }
            if wrong[source] != nil { wrong[source] = nil }
        } catch {
            guard asked[source]?.nth == mine.nth else { return }
            wrong[source] = error.why
            engine.note("inbox: \(source) did not answer. \(error.why)")
        }
        asked[source]?.isAsking = false
        asked[source]?.at = .now
    }

    /// Something was pressed: what is on its way from before counts for nothing, and all of it is asked for again.
    func soon(_ source: Source = .tray) {
        asked[source]?.nth += 1
        asked[source]?.at = nil
        asked[source]?.isAsking = false
    }

    /// Asks for what is due, all at once.
    func looks(_ engine: Engine) async {
        let due = Set(tab.from + [.wishes]).filter { source in
            guard let one = asked[source] else { return true }
            return !one.isAsking && (one.at.map { .now - $0 > hold(source) } ?? true)
        }
        await withTaskGroup { all in
            for source in due { all.addTask { await self.ask(source, engine) } }
            if !tab.from.contains(.tray) { all.addTask { await self.model.count() } }
            if tab != .fixes { all.addTask { await self.countIll(engine) } }
        }
    }

    /// How many albums need a fix is counted on while another tab is open. Nothing is said when it is not known.
    private func countIll(_ engine: Engine) async {
        guard illCountedAt.map({ .now - $0 >= .seconds(180) }) ?? true else { return }
        illCountedAt = .now
        struct Count: Decodable, Sendable { var count: Int }
        if let told = await engine.tried("fixes_count", as: Count.self, or: "fixes: how many albums need one is not known.") { illCount = told.count }
    }

    /// For how long the last answer is good.
    func hold(_ source: Source) -> Duration {
        switch source {
        case .tray: return tray?.busy == true ? .seconds(2) : .seconds(15)
        case .fixes: return ill.told?.busy == true ? .seconds(2) : .seconds(15)
        case .wishes:
            guard let wishes, wrong[.wishes] == nil else { return .seconds(15) }
            if wishes.looking, tab == .releases { return .seconds(12) }
            let moves = wishes.wants.contains { $0.stands == "moving" } || tray?.moving.contains(where: \.moves) == true
            return tab == .wanted && moves && !rests ? .seconds(30) : .seconds(900)
        }
    }

    func take(_ page: TrayTold) {
        var page = page
        if pointed == "waiting", let was = tray { (page.waiting, page.bundles) = (Self.steady(page.waiting, was.waiting), page.bundles.map { Self.steady($0, was.bundles ?? []) }) }
        if pointed == "moving", let was = tray { page.moving = Self.steady(page.moving, was.moving) }
        if pointed == "came", let was = tray { page.came = Self.steady(page.came, was.came) }
        if pointed == "out", let was = tray { page.out = Self.steady(page.out, was.out) }
        // When one of the two does not answer, what it said last stays.
        if let was = tray {
            if page.inbox_why != nil { (page.waiting, page.ready, page.about, page.came, page.out, page.bundles) = (was.waiting, was.ready, was.about, was.came, was.out, was.bundles) }
            if page.bundles == nil { page.bundles = was.bundles }
            if page.soulseek.gone { page.moving = was.moving }
            if page.searches == nil { page.searches = was.searches }
        }
        for (row, doing, failed) in page.waiting.map({ ("waiting \($0.id)", $0.doing, $0.failed) }) + page.came.map({ ("came \($0.id)", $0.doing, $0.failed) }) + page.out.map({ ("out \($0.id)", $0.doing, $0.failed) }) {
            if !(doing ?? "").isEmpty { said.notes[row] = nil }
            // It is told of for some minutes, and must not take the place of an answer that came after it.
            guard went[row, default: ""] != failed ?? "" else { continue }
            went[row] = failed ?? ""
            said.says(row, failed, isWrong: true)
        }
        // "Importing 2" stands on the card by then. What Doctor left, and why, stays until the next press.
        for one in page.bundles ?? [] where one.isBusy {
            guard let note = said.notes["bundle \(one.id)"], !note.isWrong else { continue }
            said.says("bundle \(one.id)", note.words.range(of: "Left: ").map { String(note.words[$0.lowerBound...]) })
        }
        tray = page
        if page.inbox_why == nil {
            if let days = page.days { model.days = days }
            if let count = page.count { model.took(count) }
        }
    }

    /// The new ones in the places of the old, and what was not there before after them.
    static func steady<One: Identifiable>(_ all: [One], _ was: [One]) -> [One] {
        let places = Dictionary(was.enumerated().map { ($1.id, $0) }) { first, _ in first }
        return all.enumerated().sorted { (places[$0.element.id] ?? was.count, $0.offset) < (places[$1.element.id] ?? was.count, $1.offset) }.map(\.element)
    }

    func take(_ page: WishesTold) {
        wishes = page
        model.took(page.arrived, isOpen: tab == .arrived)
        if !rests { draw() }
    }

    /// Something on show was taken off or left out, and can be put back where it was.
    var rests: Bool { !leftOut.isEmpty || rows.contains { $0.place == nil } }

    private func draw() {
        guard let wishes else { return }
        for one in wishes.coming + wishes.fresh + wishes.guests + wishes.singles + wishes.ignored {
            // Other pages that show it know it from here too.
            if let id = one.id, model.wanted[id] != one.wanted ?? "" { model.wanted[id] = one.wanted ?? "" }
        }
        shown = wishes
        let new = wishes.wants.map { Row(one: $0, place: $0.id) }
        // A row that is on another list than before glides there.
        if new != rows { withAnimation(rows.isEmpty ? nil : .timingCurve(0.2, 0.7, 0.2, 1, duration: 0.32)) { rows = new } }
    }

    /// Opens another tab. True when it was another.
    func open(_ to: Tab) -> Bool {
        guard tab != to else { return false }
        tab = to
        UserDefaults.standard.set(to.rawValue, forKey: "inbox-tab")
        settle()
        if to == .arrived, let wishes { model.took(wishes.arrived, isOpen: true) }
        return true
    }

    /// The page is left, or another tab is open: what was taken off is gone.
    func settle() {
        leftOut = []
        rows.removeAll { $0.place == nil }
        pointed = nil
        draw()
    }

    // MARK: What a press does

    func leave(out release: Release, _ on: Bool) { if on { leftOut.insert(release.key) } else { leftOut.remove(release.key) } }
    func place(_ row: String, _ place: String?) { if let at = rows.firstIndex(where: { $0.id == row }) { rows[at].place = place } }

    // MARK: What it says

    /// How many downloads are on their way.
    var onTheirWay: Int { tray.flatMap { $0.soulseek.gone ? nil : $0.moving.count(where: \.moves) } ?? 0 }
    /// The places on the wishlist of what is shown as on its way.
    var away: Set<String> { Set(tray?.moving.compactMap(\.want) ?? []) }

    func count(_ tab: Tab) -> Int {
        switch tab {
        case .waiting: model.waits
        case .fixes: illCount
        // What is on its way counts too when it was never on the wishlist.
        case .wanted: wishes.map { $0.count.wanted + (tray?.moving.count { $0.want == nil && $0.state != "done" } ?? 0) } ?? 0
        case .releases: wishes?.count.releases ?? 0
        case .arrived: wishes?.count.arrived ?? 0
        }
    }

    /// What could not be asked, said on the open tab.
    var why: String {
        var all = tab.from.compactMap { wrong[$0] }
        if [.waiting, .arrived].contains(tab), let why = tray?.inbox_why, !why.isEmpty, !all.contains(why) { all.append(why) }
        return all.joined(separator: " ")
    }
}

// MARK: Presses

extension LibraryModel {
    struct Said: Decodable, Sendable { var said: String? }
    private struct Placed: Decodable, Sendable { var id: String }

    /// The Inbox that is on show.
    var trayPage: TrayPage? { if case .tray(let page)? = here?.content { page } else { nil } }

    /// Has something done for a row of the Inbox, says there what became of it, and asks for all of it again at once.
    @discardableResult
    func tray(_ page: TrayPage, _ row: String, _ command: String, _ with: Json) async -> Bool {
        let done = await page.said.does(row) { () async throws(Because) -> String? in try await engine.ask(command, with, as: Said?.self)?.said }
        guard done else { return false }
        page.soon()
        page.soon(.fixes)
        await page.ask(.tray, engine)
        if page.tab == .fixes { await page.ask(.fixes, engine) }
        return true
    }

    func importReady(_ page: TrayPage, _ keys: [String], row: String) async { await tray(page, row, "inbox_tell", ["what": ["act": "ready", "keys": .list(keys.map(Json.text))]]) }

    /// Has all of a bundle that needs no look go in, or one song of it. Doctor says what it left.
    func importBundle(_ page: TrayPage, _ keys: [String], row: String) async { await tray(page, row, "inbox_tell", ["what": ["act": "bundle", "keys": .list(keys.map(Json.text))]]) }

    func sureToThrowOut(_ what: String?) async -> Bool {
        await asks.sure("\(name(what)) goes to the trash and stays there for \(trays.days) days. Until then it can be put back.", words: "Throw it out", warning: "Throw it out?")
    }

    func throwOut(_ page: TrayPage, _ one: TrayTold.Folder) async {
        guard !one.isEarly, await sureToThrowOut(one.title) else { return }
        await tray(page, "waiting \(one.id)", "inbox_tell", ["what": ["act": "out", "keys": .list([.text(one.key)])]])
    }

    func undo(_ page: TrayPage, _ one: TrayTold.Came) async {
        guard await asks.sure("\(name(one.title)) goes back to the Inbox, out of your library.", words: "Undo it") else { return }
        await tray(page, "came \(one.id)", "inbox_tell", ["what": ["act": "undo", "id": .text(one.id)]])
    }

    func putBack(_ page: TrayPage, _ one: TrayTold.Out) async { await tray(page, "out \(one.id)", "inbox_tell", ["what": ["act": "restore", "id": .text(one.id)]]) }
    func change(_ page: TrayPage, _ one: TrayTold.Load, _ act: String) async { await tray(page, "moving \(one.id)", "soulseek_change", ["act": .text(act), "user": .text(one.user), "dir": .text(one.dir)]) }
    /// "done" for what came, "searches", or one search by its id.
    func clear(_ page: TrayPage, _ what: String) async { await tray(page, "clear \(what)", "soulseek_clear", ["what": .text(what)]) }

    // MARK: The wishlist

    /// The Inbox that is kept for Back is asked for again once it is back.
    private func wishesChanged() async {
        stale { $0.tab == .inbox }
        guard let page = trayPage else { return }
        page.soon(.wishes)
        await page.ask(.wishes, engine)
    }

    /// Puts a release on the wishlist, or takes it off.
    func want(_ one: Release, source: String) async {
        do throws(Because) {
            if let place = place(of: one) {
                _ = try await engine.ask("want_remove", ["id": .text(place)], as: Json.self)
                keep("", of: one)
            } else {
                let placed: Placed = try await engine.ask("want_add", ["what": one.asWanted(source)])
                keep(placed.id, of: one)
            }
            await wishesChanged()
        } catch { say(error.why, wrong: true) }
    }

    /// Its place on the wishlist, as every page knows it now.
    func place(of one: Release) -> String? {
        let place = (one.id.map { trays.wanted[$0] } ?? trays.wantedByName[one.names]) ?? one.wanted
        return place.flatMap { $0.isEmpty ? nil : $0 }
    }

    private func keep(_ place: String, of one: Release) {
        if let id = one.id { trays.wanted[id] = place }
        if one.kind == "song" { trays.wantedByName[one.names] = place }
    }

    /// Asks which of these songs are on the wishlist. They are on show already.
    @discardableResult func askWanted(_ songs: [Release]) async -> Bool {
        guard !songs.isEmpty, let told: [String?] = await engine.tried("wanted_songs", ["songs": .list(songs.map { ["artist": .text($0.artist ?? ""), "title": .text($0.title ?? "")] })], or: "history: which songs are on the wishlist is not known."), told.count == songs.count else { return false }
        for (one, place) in zip(songs, told) { trays.wantedByName[one.names] = place ?? "" }
        return true
    }

    /// Leaves a release out from now on, or no longer, and tells whether that was done. Its card stays until the tab is left.
    @discardableResult func leave(out one: Release, _ on: Bool, _ page: TrayPage) async -> Bool {
        let what: Json = ["id": one.id.map(Json.text) ?? .none, "artist": .text(one.artist ?? ""), "title": .text(one.title ?? "")]
        do throws(Because) {
            _ = try await engine.ask("release_ignore", ["what": what, "on": .yes(on)], as: Json.self)
            withAnimation(.easeOut(duration: 0.16)) { page.leave(out: one, on) }
            return true
        } catch {
            say(error.why, wrong: true)
            return false
        }
    }

    func lookForReleases(_ page: TrayPage) async {
        await wish(page, "look") { () async throws(Because) in _ = try await engine.ask("releases_look", as: Json.self) }
    }

    /// Takes something off the wishlist, or puts it back where it was.
    func turn(_ row: TrayPage.Row, _ page: TrayPage) async {
        await wish(page, "want \(row.id)") { () async throws(Because) in
            if let place = row.place {
                _ = try await engine.ask("want_remove", ["id": .text(place)], as: Json.self)
                page.place(row.id, nil)
                if let id = row.one.sleeve { trays.wanted[id] = "" }
                if row.one.kind == "song" { trays.wantedByName[Release.names(row.one.artist, row.one.title)] = "" }
            } else {
                let placed: Placed = try await engine.ask("want_add", ["what": row.one.again])
                page.place(row.id, placed.id)
                if let id = row.one.sleeve { trays.wanted[id] = placed.id }
                if row.one.kind == "song" { trays.wantedByName[Release.names(row.one.artist, row.one.title)] = placed.id }
            }
        }
    }

    func handOver(_ row: TrayPage.Row, _ page: TrayPage) async {
        guard let id = row.place else { return }
        await wish(page, "want \(row.id)") { () async throws(Because) in _ = try await engine.ask("want_hand_over", ["id": .text(id), "mine": .yes(row.one.list != "mine")], as: Json.self) }
    }

    func lookOnceMore(_ row: TrayPage.Row, _ page: TrayPage) async {
        guard let id = row.place else { return }
        await wish(page, "want \(row.id)") { () async throws(Because) in say(try await engine.ask("want_again", ["id": .text(id)], as: Said?.self)?.said ?? "") }
    }

    /// One change to the wishlist. A refusal is said above the page, and nothing changes.
    private func wish(_ page: TrayPage, _ row: String, _ act: () async throws(Because) -> Void) async {
        var why: String?
        let done = await page.said.does(row) { () async throws(Because) -> String? in
            do throws(Because) { try await act() } catch { why = error.why }
            return nil
        }
        if let why { return say(why, wrong: true) }
        if done { await wishesChanged() }
    }

}
