#if os(macOS)
import AppKit
import Testing
@testable import AtlasKit

/// The Inbox: what waits, what is wanted, what came out and what arrived (`docs/swift/screens.md`, sections 21 to 24).
@MainActor @Suite(.serialized) struct InboxTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    /// Signed in with the Inbox open on a tab. The test may change things: it is the pretend server.
    private func inbox(_ tab: TrayPage.Tab, reports: Bool = true) async throws -> (LibraryModel, TrayPage) {
        for key in ["inbox-tab", "wish-seen"] { UserDefaults.standard.removeObject(forKey: key) }
        #expect(try await bench.signIn(server).signed_in)
        if reports { bench.engine.report(true) }
        let app = AppModel(engine: bench.engine)
        await app.start()
        app.library.openInbox(tab)
        try await until("the Inbox") { app.library.trayPage != nil }
        let page = app.library.trayPage!
        await page.looks(bench.engine)
        try await until("its answers") { page.tab.from.allSatisfy { $0 == .tray ? page.tray != nil : page.wishes != nil } }
        return (app.library, page)
    }

    private func again(_ page: TrayPage, _ source: TrayPage.Source = .tray) async {
        page.soon(source)
        await page.ask(source, bench.engine)
    }

    @Test func whatWaitsIsCountedOnTheTab() async throws {
        let (library, page) = try await inbox(.waiting), told = page.tray!
        #expect(told.waiting.count == 7 && told.ready.count == 2 && page.count(.waiting) == library.trays.waits)
        #expect(library.trays.waits == told.count?.waiting && library.trays.says.hasPrefix("Inbox. \(library.trays.waits) albums wait"))
        #expect(page.why.isEmpty && told.waiting.contains { $0.state == "waiting" })
    }

    @Test func whileItIsTriedNothingIsChanged() async throws {
        let (library, page) = try await inbox(.waiting, reports: false), one = page.tray!.waiting[0]
        await library.importReady(page, [one.key], row: "waiting \(one.id)")
        #expect(page.notes["waiting \(one.id)"]?.isWrong == true && page.notes["waiting \(one.id)"]?.words.contains("changes nothing in your library yet") == true)
        await again(page)
        #expect(page.tray!.waiting.contains { $0.key == one.key })
    }

    @Test func whatIsReadyIsImported() async throws {
        let (library, page) = try await inbox(.waiting), ready = page.tray!.ready
        await library.importReady(page, ready, row: "ready")
        #expect(page.notes["ready"]?.isWrong != true)
        let began = Date.now
        while page.tray!.waiting.contains(where: { ready.contains($0.key) }), Date.now.timeIntervalSince(began) < 15 {
            try await Task.sleep(for: .milliseconds(200))
            await again(page)
        }
        #expect(!page.tray!.waiting.contains { ready.contains($0.key) })
        #expect(page.tray!.came.count > 4)
    }

    @Test func whatIsThrownOutIsAskedFirstAndCanBePutBack() async throws {
        let (library, page) = try await inbox(.waiting), one = page.tray!.waiting.first { $0.state == "nomatch" }!
        func press(_ yes: Bool) async throws {
            let doing = Task { await library.throwOut(page, one) }
            try await until("the question") { library.asks.now != nil }
            library.asks.answer(yes ? .yes : nil)
            await doing.value
        }
        try await press(false)
        #expect(page.tray!.waiting.contains { $0.key == one.key })
        try await press(true)
        try await until("the bin") { !page.tray!.waiting.contains { $0.key == one.key } }
        let out = try #require(page.tray!.out.first { !["i:1", "i:2"].contains($0.id) })
        await library.putBack(page, out)
        await again(page)
        #expect(!page.tray!.out.contains { $0.id == out.id })
    }

    @Test func anImportThatCannotBeUndoneSaysWhy() async throws {
        let (library, page) = try await inbox(.arrived), one = page.tray!.came.first { $0.id.contains("h-2") }!
        let doing = Task { await library.undo(page, one) }
        try await until("the question") { library.asks.now != nil }
        library.asks.answer(.yes)
        await doing.value
        let began = Date.now
        while page.notes["came \(one.id)"] == nil, Date.now.timeIntervalSince(began) < 10 {
            try await Task.sleep(for: .milliseconds(200))
            await again(page)
        }
        #expect(page.notes["came \(one.id)"]?.isWrong == true)
    }

    @Test func rowsKeepTheirPlacesUnderThePointer() {
        struct One: Identifiable { var id: String }
        func all(_ words: String) -> [One] { words.map { One(id: String($0)) } }
        #expect(TrayPage.steady(all("xcab"), all("abc")).map(\.id).joined() == "abcx")
        #expect(TrayPage.steady(all("cy"), all("abc")).map(\.id).joined() == "cy")
    }

    @Test func anOldAnswerCountsForNothing() async throws {
        let (_, page) = try await inbox(.waiting), was = page.tray!.waiting.count
        let slow = Task { await page.ask(.tray, bench.engine) }
        await Task.yield()
        page.soon()
        await slow.value
        #expect(page.tray!.waiting.count == was)
        // It is due again at once, not after fifteen seconds.
        await page.looks(bench.engine)
        #expect(page.tray != nil && page.why.isEmpty)
    }

    @Test func newsIsWhatCameSinceTheLastLook() async throws {
        let (library, page) = try await inbox(.releases), trays = library.trays, arrived = page.wishes!.arrived
        #expect(arrived.count == 3 && trays.news.isEmpty && trays.newsWaits == 0)
        UserDefaults.standard.set(arrived[1].came, forKey: "wish-seen")
        trays.took(arrived, isOpen: false)
        #expect(trays.newsWaits == 1 && trays.news == [arrived[0].id] && trays.says.contains("1 album you wanted came"))
        #expect(page.open(.arrived))
        #expect(trays.newsWaits == 0 && trays.news == [arrived[0].id])
        #expect(UserDefaults.standard.double(forKey: "wish-seen") == arrived[0].came)
        #expect(UserDefaults.standard.string(forKey: "inbox-tab") == "arrived")
    }

    @Test func whatIsWantedIsTakenOffAndPutBack() async throws {
        let (library, page) = try await inbox(.wanted), row = page.rows.first { $0.one.stands.isEmpty && $0.one.list == "theirs" }!, count = page.count(.wanted)
        await library.turn(row, page)
        #expect(page.rows.first { $0.id == row.id }?.place == nil && page.rests && page.count(.wanted) == count - 1)
        await library.turn(page.rows.first { $0.id == row.id }!, page)
        // Put back it has a new place, and is one of the list again.
        let back = try #require(page.rows.first { $0.one.title == row.one.title })
        #expect(back.place != nil && !page.rests && page.count(.wanted) == count)
        // Left alone, one that was taken off is gone with the next tab.
        await library.turn(back, page)
        #expect(page.open(.waiting))
        #expect(!page.rows.contains { $0.one.title == row.one.title })
    }

    @Test func whatIsWantedGoesToAnotherList() async throws {
        let (library, page) = try await inbox(.wanted), row = page.rows.first { $0.one.stands.isEmpty && $0.one.list == "theirs" }!
        await library.handOver(row, page)
        #expect(page.rows.first { $0.one.title == row.one.title }?.one.list == "mine")
    }

    @Test func whatIsOnItsWayStandsOnce() async throws {
        let (library, page) = try await inbox(.wanted), done = page.tray!.moving.first { $0.state == "done" }!
        #expect(page.onTheirWay == 2 && !page.away.isEmpty && page.away.isSubset(of: Set(page.rows.map(\.id))))
        await library.clear(page, "done")
        #expect(!page.tray!.moving.contains { $0.id == done.id })
        let moves = page.tray!.moving.first(where: \.moves)!
        await library.change(page, moves, "stop")
        #expect(page.tray!.moving.first { $0.id == moves.id }?.moves != true)
    }

    @Test func aReleaseIsWantedAndLeftOut() async throws {
        let (library, page) = try await inbox(.releases), one = page.shown!.fresh.first { $0.album == nil && $0.wanted == nil }!
        await library.want(one, source: "releases")
        #expect(library.place(of: one) != nil)
        try await until("the count") { page.wishes?.wants.contains { $0.sleeve == one.id } == true }
        await library.want(one, source: "releases")
        #expect(library.place(of: one) == nil)
        await library.leave(out: one, true, page)
        #expect(page.leftOut == [one.key] && page.rests)
        await again(page, .wishes)
        #expect(page.shown!.fresh.contains { $0.key == one.key } && !page.wishes!.fresh.contains { $0.key == one.key })
        page.settle()
        #expect(!page.shown!.fresh.contains { $0.key == one.key } && page.shown!.ignored.contains { $0.key == one.key })
    }

    @Test func searchesAreForgotten() async throws {
        let (library, page) = try await inbox(.waiting), all = page.tray!.searches!
        #expect(all.count == 2)
        await library.clear(page, all[0].id)
        #expect(page.tray!.searches?.map(\.id) == [all[1].id])
    }

    // MARK: A search

    private func search(_ library: LibraryModel, _ words: String) async throws -> SeekPage {
        await library.seek(["words": .text(words)])
        var found: SeekPage?
        try await until("the search") { if case .seek(let page)? = library.here?.content { found = page }; return found != nil }
        return found!
    }

    @Test func aSearchOpensAndIsSorted() async throws {
        let (library, _) = try await inbox(.waiting), page = try await search(library, "mira vale high water")
        #expect(library.here?.place.tab == .inbox && library.here?.title == "Inbox · Soulseek")
        #expect(page.told.lossless.count > 20 && !page.told.lossy.isEmpty && !page.showsLossy)
        page.sort = .speed
        #expect(page.all(true).map(\.order.speed) == page.all(true).map(\.order.speed).sorted())
        page.sort = .best
        #expect(page.all(true) == page.told.lossless)
        page.fold()
        #expect(page.showsLossy)
        page.showMore(true)
        #expect(page.many[true] == 60)
    }

    @Test func whatComesWaitsWhileThePointerIsAmongTheRows() async throws {
        let (library, _) = try await inbox(.waiting), page = try await search(library, "mira vale high water")
        var less = page.told
        less.lossless.removeLast(5)
        page.took(less)
        #expect(page.told.lossless.count == less.lossless.count)
        page.isPointed = true
        await library.ask(page)
        page.mark = nil
        await library.ask(page)
        #expect(page.more == 5 && page.told.lossless.count == less.lossless.count)
        page.isPointed = false
        #expect(page.more == 0 && page.told.lossless.count == less.lossless.count + 5)
    }

    @Test func aCopyIsAskedFor() async throws {
        let (library, _) = try await inbox(.waiting), page = try await search(library, "mira vale high water"), one = page.told.lossless[1]
        await library.seeAll(one, page)
        #expect((page.whole[one.key]?.list.count ?? 0) >= one.list.count)
        await library.take(one, page)
        #expect(page.state(one) == "queued" && page.notes.notes[one.key]?.isWrong != true)
    }

    // MARK: A folder

    private func review(_ library: LibraryModel, _ key: String) async throws -> ReviewPage {
        library.go(.review(key))
        var found: ReviewPage?
        try await until("the folder") { if case .review(let page)? = library.here?.content { found = page }; return found != nil }
        return found!
    }

    @Test func aFolderSaysWhatIsBestDone() async throws {
        let (library, _) = try await inbox(.waiting), page = try await review(library, "k3"), album = page.album!
        #expect(page.have.count == 1 && page.chosen == .merge && page.ways.count == 3)
        page.pick(.replace)
        #expect(page.chosen == .replace)
        // The files as they are may have another copy here, or none: then what was picked for the copies is over.
        let other = album.options.first { $0.have.map(\.key) != page.have.map(\.key) }
        if let other {
            page.pick(other, for: album)
            #expect(page.option(album)?.id == other.id && page.chosen.rawValue == (other.have.isEmpty ? "keep" : other.dup))
        }
    }

    @Test func twoCopiesAreNotAddedTo() throws {
        func option(_ id: String, have: Int, dup: String) -> String {
            let copies = (0..<have).map { #"{"id":\#($0),"title":"A","artist":"B","facts":"","more":false}"# }.joined(separator: ",")
            return #"{"id":"\#(id)","title":"A","artist":"B","notes":[],"tracks":[],"others":[],"have":[\#(copies)],"dup":"\#(dup)"}"#
        }
        let words = #"{"key":"k","waits":false,"files":[],"albums":[{"n":0,"options":[\#(option("a", have: 2, dup: "keep")),\#(option("b", have: 1, dup: "replace"))],"first":"a"}]}"#
        let page = ReviewPage("k", try JSONDecoder().decode(ReviewTold.self, from: Data(words.utf8)), mark: nil)
        #expect(page.have.count == 2 && page.ways == [.replace, .keep] && page.chosen == .keep)
        page.pick(page.album!.options[1], for: page.album!)
        #expect(page.have.count == 1 && page.ways.count == 3 && page.chosen == .replace)
    }

    @Test func anImportedFolderLeadsBackToTheInbox() async throws {
        let (library, _) = try await inbox(.waiting), page = try await review(library, "k1")
        #expect(page.have.isEmpty)
        await library.imports(page)
        #expect(page.notes.notes["folder"]?.isWrong != true)
        let began = Date.now
        while library.here?.place != .inbox, Date.now.timeIntervalSince(began) < 15 {
            try await Task.sleep(for: .milliseconds(200))
            await library.ask(page)
        }
        #expect(library.here?.place == .inbox)
    }

    @Test func aFolderIsLookedUpByOtherWords() async throws {
        let (library, _) = try await inbox(.waiting), page = try await review(library, "k5")
        page.words = "nobody"
        await library.lookUp(page)
        #expect(page.notes.notes["folder"]?.isWrong == true)
        page.words = "Cold Atlas - Attic Tapes"
        await library.lookUp(page)
        #expect(page.notes.notes["folder"]?.isWrong != true)
    }

    // MARK: What an artist made that is not here

    @Test func whatIsNotHereOfAnArtist() async throws {
        let (library, _) = try await inbox(.waiting)
        let told: NotHere? = try await bench.engine.ask("artist_missing", ["id": "ar-x", "name": "Fathom", "albums": .list(["al-11"])], as: NotHere?.self)
        let all = try #require(told)
        #expect(all.albums.count == 14 && all.singles.count == 4 && all.others.count == 2)
        await library.want(all.albums[0], source: "discography")
        #expect(library.place(of: all.albums[0]) != nil)
    }
}
#endif
