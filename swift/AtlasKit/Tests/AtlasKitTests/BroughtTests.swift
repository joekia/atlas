#if os(macOS)
import AppKit
import Testing
@testable import AtlasKit

/// The months, the songs that are not here yet and what comes from Apple Music: `docs/swift/screens.md` section 14.
@MainActor
struct BroughtWordsTests {
    @Test func monthsAreWrittenAsTheEngineWritesThem() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try #require(TimeZone(identifier: "America/New_York"))
        let day = try #require(calendar.date(from: DateComponents(year: 2026, month: 3, day: 31, hour: 23)))
        #expect(Month.now(day, calendar) == "2026-03" && Month.name("2026-03") == "March" && Month.year("2026-03") == "2026")
        #expect(Month.began(day, calendar) == calendar.date(from: DateComponents(year: 2026, month: 3, day: 1)))
        #expect(QueuePlan.place(Month.from) == .playlists)
    }

    @Test func missingSongsStandBehindTheOneTheyFollow() {
        func one(_ title: String, _ after: Int, line: String = "", stands: String = "", wanted: String? = nil) -> Missing.One { .init(after: after, title: title, wanted: wanted, line: line, stands: stands, again: .none) }
        func song(_ id: String, _ at: Int) -> Song {
            var song = Song(id: id)
            song.at = at
            return song
        }
        let missing = Missing(songs: [one("a", 0), one("b", 2), one("c", 2, line: "On its way", stands: "moving"), one("d", 9)])
        let behind = missing.behind([song("x", 1), song("y", 2), song("z", 3)])
        #expect(behind[-1]?.map(\.title) == ["a"] && behind[1]?.map(\.title) == ["b", "c"] && behind[2]?.map(\.title) == ["d"])
        #expect(missing.behind([])[-1]?.count == 4)
        #expect(missing.open == 3 && missing.moves)
        #expect(!Missing(songs: [one("a", 0), one("b", 1, line: "Waits in your Inbox", stands: "here", wanted: "w")]).moves)
        #expect(Missing(songs: [one("b", 1, line: "On your wishlist", wanted: "w")]).moves)
    }

    @Test func whatWasDeletedKeepsItsLine() {
        func card(_ id: String, copy: Bool = false, here: Int = 1) -> ImportCard { .init(id: id, here: here, line: [], faces: [], copy: copy, stands: "", said: "") }
        let imports = Imports()
        imports.take([card("a"), card("b", copy: true), card("c", here: 0)])
        #expect(imports.question == "Import all 3 playlists? They come in within a few minutes. 1 is a copy of another one. 1 starts out empty, as none of its songs are here yet.")
        imports.went(["b"])
        imports.take([card("a"), card("c")])
        #expect(imports.lists.map(\.id) == ["a", "b", "c"] && imports.shown.count == 3 && imports.there == 2)
        // An answer from just before that still has it.
        imports.take([card("a"), card("b"), card("c")])
        #expect(imports.lists[1].isGone && imports.open.map(\.id) == ["a", "c"])
        imports.back(["b"])
        #expect(imports.there == 3)
        // Many at once leave no lines.
        imports.went(["a", "c"])
        #expect(imports.shown.map(\.id) == ["b"] && imports.binned == ["a", "c"])
        imports.came(["b"])
        #expect(imports.moves && imports.open.isEmpty)
    }
}

@MainActor @Suite(.serialized)
struct BroughtTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func open(_ place: Place) async throws -> AppModel {
        #expect(try await bench.signIn(server).signed_in)
        bench.engine.report(true)
        let app = AppModel(engine: bench.engine)
        app.library.showsMonths = true
        app.library.showsMissing = true
        await app.start()
        _ = try await bench.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
        try await show(place, app)
        return app
    }

    private func show(_ place: Place, _ app: AppModel) async throws {
        app.library.go(place)
        try await until("the page") { app.library.here?.place == place && app.library.here?.isDrawn == true }
    }

    private func lists(_ app: AppModel) -> ListsPage? { if case .lists(let told)? = app.library.here?.content { told } else { nil } }
    private func missing(_ app: AppModel) -> Missing? { if case .list(let told)? = app.library.here?.content { told.absent } else { nil } }

    @Test func aMonthIsMadeWithTheSongThatWasPressed() async throws {
        let app = try await open(.playlists), library = app.library
        #expect(lists(app)?.thisMonth == nil && lists(app)?.monthSongs == [], "None is made before it is asked for.")
        #expect(lists(app)?.months.map(\.id) == ["p-m1", "p-m2", "p-m3", "p-m4"], "The newest first.")
        await library.askPlayed()
        let played = try #require(library.played.songs)
        #expect(played.count == 24 && played[0].id == "s-1" && played[0].heard == "41 plays" && library.played.isGood)
        await library.addToMonth(played[0], nil)
        let month = try #require(lists(app)?.thisMonth)
        #expect(lists(app)?.monthSongs?.map(\.id) == ["s-1"] && library.cameIn == "s-1")
        await library.addToMonth(played[1], month)
        #expect(lists(app)?.monthSongs?.map(\.id) == ["s-1", played[1].id])
        // Switched off, they are among the others.
        library.showsMonths = false
        try await until("no band") { lists(app)?.monthSongs == nil }
        library.showsMonths = true
        try await until("the band") { lists(app)?.monthSongs?.count == 2 }
    }

    /// The wheel over a row of songs that goes sideways still scrolls the page.
    @Test func thePageScrollsWithThePointerOverTheMonth() async throws {
        let app = try await open(.playlists), stage = Stage(app)
        await app.library.askPlayed()
        try await Task.sleep(for: .milliseconds(400))
        let page = try #require(app.library.here), wheel = try #require(CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: -120, wheel2: 0, wheel3: 0))
        // Where "Played most" stands.
        let frame = stage.window.frame, high = try #require(NSScreen.screens.first).frame.height
        wheel.location = CGPoint(x: frame.minX + 400, y: high - frame.maxY + 505)
        let turn = try #require(NSEvent(cgEvent: wheel))
        // Once more now and then: on a busy Mac the page may not be laid out yet at the first.
        var looks = 0
        try await until("the page to move") {
            if looks % 50 == 0 { stage.window.contentView?.hitTest(CGPoint(x: 400, y: 505))?.scrollWheel(with: turn) }
            looks += 1
            return page.scrolled > 20
        }
    }

    @Test func missingSongsGoOnTheWishlistAndOff() async throws {
        let app = try await open(.playlist("p-2")), library = app.library, page = try #require(library.here)
        #expect(missing(app)?.songs.map(\.after) == [0, 2, 2, 4, 5, 8] && missing(app)?.open == 3 && missing(app)?.moves == true)
        #expect(missing(app)?.songs.map(\.stands) == ["", "moving", "", "here", "wrong", ""] && missing(app)?.songs[1].far == 0.4)
        // They are in nothing that is played.
        #expect(page.songs.count == 8)
        await library.want(try #require(missing(app)?.songs[0]))
        #expect(missing(app)?.songs[0].wanted != nil && missing(app)?.open == 2)
        await library.unwant(try #require(missing(app)?.songs[0]))
        #expect(missing(app)?.songs[0].wanted == nil && missing(app)?.open == 3)
        // One that can't be taken off says why, and stays.
        await library.unwant(try #require(missing(app)?.songs[3]))
        #expect(library.said.wrong && library.said.words.contains("Inbox") && missing(app)?.songs[3].wanted == "w-2")
        await library.wantAgain(try #require(missing(app)?.songs[4]))
        #expect(library.said.words == "deepcrate looks once more." && missing(app)?.songs[4].stands == "moving")
        await library.wantAll(try #require(missing(app)), on: page)
        #expect(page.gotAll?.count == 3 && missing(app)?.open == 0)
        // Undo is for those only.
        await library.wantNone(on: page)
        #expect(page.gotAll == nil && missing(app)?.open == 3 && missing(app)?.songs[1].wanted == "w-1")
    }

    @Test func importsComeInOrGo() async throws {
        let app = try await open(.playlists), library = app.library
        #expect(lists(app)?.imports == 5)
        library.go(.imports, keep: false)
        try await until("the tab") { library.here?.imports != nil }
        let page = try #require(library.here), imports = try #require(page.imports)
        #expect(library.ownLists == 14 && imports.lists.map(\.id) == ["am4", "am3", "am1", "am2", "am5"] && imports.lists.map(\.copy) == [false, false, false, true, false])
        // Deleted, and back.
        await library.throwOut(["am3"], imports)
        #expect(imports.there == 4 && imports.shown.count == 5)
        await library.putBack(["am3"], imports)
        #expect(imports.there == 5)
        // One that can't be brought in stays as it was, and says why.
        #expect(await library.bring(["am5"], imports) == false)
        #expect(library.said.wrong && imports.open.count == 5)
        // The copies go at once. When the other one is gone, it is no copy any more.
        await library.throwOut(["am1"], imports)
        await library.throwOutCopies(imports)
        #expect(imports.open.contains { $0.id == "am2" })
        await library.putBack(["am1"], imports)
        await library.throwOutCopies(imports)
        #expect(!imports.open.contains { $0.id == "am2" })
        // From its own page: on its way, then made, and then it is a playlist.
        try await show(.imported("am1"), app)
        guard case .imported(let told)? = library.here?.content else { return #expect(Bool(false)) }
        #expect(told.songs.count == 24 && told.songs.count(where: \.here) == 12)
        await library.decide(told.card, bring: true)
        try await until("the tab again") { library.here === page }
        #expect(imports.lists.first { $0.id == "am1" }?.stands == "moving")
        let watch = Task { await library.watch(imports, on: page, every: .milliseconds(200), stays: .milliseconds(200)) }
        try await until("it to be made") { !imports.lists.contains { $0.id == "am1" } }
        await watch.value
        // With the last one the tab goes.
        await library.throwOut(imports.open.map(\.id), imports)
        #expect(imports.binned?.count == 3 && imports.there == 0)
        await library.watch(imports, on: page, every: .milliseconds(200), stays: .milliseconds(200))
        try await until("all playlists") { library.here?.place == .playlists && lists(app)?.lists.contains { $0.name == "Rainy windows" } == true }
        #expect(lists(app)?.imports ?? 0 == 0)
    }
}
#endif
