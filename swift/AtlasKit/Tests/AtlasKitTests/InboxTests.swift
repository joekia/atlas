import AppKit
import Testing
@testable import AtlasKit

/// The Inbox: what waits, what is wanted, what came out and what arrived (`docs/swift/screens.md`, sections 21 to 24).
@MainActor @Suite(.serialized) struct InboxTests {
    let server = try! Server()
    let bench = Bench()

    /// Signed in with the Inbox open on a tab. The test may change things: it is the pretend server.
    private func inbox(_ tab: TrayPage.Tab, reports: Bool = true, at other: Server? = nil) async throws -> (LibraryModel, TrayPage) {
        UserDefaults.standard.removeObject(forKey: "inbox-tab")
        // All was seen. Without that mark the apps of other tests, which run beside this one, would set it by their own servers.
        UserDefaults.standard.set(Date.now.timeIntervalSince1970, forKey: "wish-seen")
        #expect(try await bench.signIn(other ?? server).signed_in)
        if reports { bench.engine.report(true) }
        let app = AppModel(engine: bench.engine)
        await app.start()
        app.library.openInbox(tab)
        try await until("the Inbox") { app.library.trayPage != nil }
        let page = app.library.trayPage!
        await page.looks(bench.engine)
        try await until("its answers") { page.tab.from.allSatisfy { $0 == .tray ? page.tray != nil : $0 == .fixes ? page.ill.told != nil : page.wishes != nil } }
        return (app.library, page)
    }

    private func again(_ page: TrayPage, _ source: TrayPage.Source = .tray) async {
        page.soon(source)
        await page.ask(source, bench.engine)
    }

    @Test func whatWaitsIsCountedOnTheTab() async throws {
        let (library, page) = try await inbox(.waiting), told = page.tray!
        #expect(told.waiting.count == 8 && told.ready.count == 2 && page.count(.waiting) == library.trays.waits)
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

    /// Two folders out and a third one in, each pressed while Doctor has not answered the one before.
    @Test func nothingPressedWaitsForAnother() async throws {
        let slow = try Server(waits: 700)
        defer { slow.stop() }
        let (library, page) = try await inbox(.waiting, at: slow), told = page.tray!.waiting
        let out = ["k5", "k7"].map { key in told.first { $0.key == key }! }, into = told.first { $0.key == "k1" }!
        var doing: [Task<Void, Never>] = []
        for one in out {
            doing.append(Task { await library.throwOut(page, one) })
            try await until("the question") { library.asks.now != nil }
            library.asks.answer(.yes)
            try await until("the press") { page.asks.contains("waiting \(one.id)") }
        }
        doing.append(Task { await library.importReady(page, [into.key], row: "waiting \(into.id)") })
        try await until("all three on their way", within: 0.6) { page.asks.count == 3 }
        for one in doing { await one.value }
        #expect(page.asks.isEmpty && !page.notes.values.contains { $0.isWrong })
        await again(page)
        #expect(!page.tray!.waiting.contains { ["k1", "k5", "k7"].contains($0.key) })
    }

    @Test func nothingCanBeDoneWithOneThatIsNotCheckedYet() async throws {
        let (library, page) = try await inbox(.waiting)
        // As the engine tells it (`engine/tests/inbox.rs`), with the word for one that Doctor could not check.
        let told = #"{"key": "coming/Odd", "title": "Odd", "artist": null, "folder": "Odd", "sleeve": null, "state": "coming", "words": "Doctor could not check it", "facts": "1 song", "percent": null, "doing": "", "failed": ""}"#
        let one = try JSONDecoder().decode(TrayTold.Folder.self, from: Data(told.utf8))
        #expect(one.isEarly && !one.isBusy && one.stands == "Doctor could not check it")
        #expect(!page.tray!.waiting.contains { $0.isEarly })
        await library.throwOut(page, one)
        #expect(library.asks.now == nil && page.asks.isEmpty)
    }

    @Test func canaryKeepsToItsOwn() {
        #expect(Start.name(of: "local.atlas.swift.canary") == "local.atlas.swift.canary")
        for other in ["local.atlas.swift", "local.atlas.desktop", nil] { #expect(Start.name(of: other) == "local.atlas.swift") }
    }

    /// Joey's word: the Mac on Dec 26, the iPhone and the iPad on Dec 27. A trial changes nothing by itself.
    @Test func itChangesTheLibrary() { #expect(Start.changesTheLibrary) }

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
        // The first time ever, all that came until now is nothing new.
        UserDefaults.standard.removeObject(forKey: "wish-seen")
        trays.took(arrived, isOpen: false)
        #expect(trays.news.isEmpty && trays.newsWaits == 0 && UserDefaults.standard.double(forKey: "wish-seen") == arrived[0].came)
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

    /// The album that a download matches opens from the folder, and Back leads to the folder, with the release that was picked.
    @Test func theAlbumThatIsHereOpens() async throws {
        let (library, tray) = try await inbox(.waiting)
        var opened: (page: ReviewPage, album: String)?
        for one in tray.tray!.waiting where one.state == "dupe" && opened == nil {
            let page = try await review(library, one.key)
            if let album = page.have.lazy.compactMap(\.album).first { opened = (page, album) } else { library.back() }
        }
        let (page, album) = try #require(opened, "none of them is in the library"), folder = library.here
        let release = try #require(page.album), other = try #require(release.options.first { $0.id != page.option(release)?.id && !$0.have.isEmpty })
        page.pick(other, for: release)
        page.pick(.keep)
        library.go(.album(album))
        try await until("the album") { if case .album(let there)? = library.here?.content { there.name == page.have.first?.title } else { false } }
        library.back()
        #expect(library.here === folder && page.option(release)?.id == other.id && page.chosen == .keep)
    }

    /// The album has the song already, under a title in signs: nothing is there to add, and the folder can go.
    @Test func nothingInTheFolderIsNew() async throws {
        let server = try Server(bundles: 3), (library, _) = try await inbox(.waiting, at: server), page = try await review(library, "k404")
        let have = try #require(page.have.first)
        #expect(have.has?.hasPrefix("It has this song already: 8 · L☰W T1DE") == true && have.whole == true)
        #expect(page.isHere && page.ways == [.replace, .keep] && page.asks.isEmpty)
        page.pick(.keep)
        #expect(!page.isHere && page.chosen == .keep)
    }

    /// Doctor could not tell whether it is a song the album has. A yes adds it, with which file was asked about.
    @Test func aYesIsTheSameSong() async throws {
        let server = try Server(bundles: 3), (library, _) = try await inbox(.waiting, at: server), page = try await review(library, "k402")
        let ask = try #require(page.asks.first)
        #expect(page.asks.count == 1 && ask.says?.contains("is as long as track 3, “Flood Season”") == true && ask.id == .text("01 Song 1.flac"))
        await library.imports(page, same: page.asks.map(\.id))
        #expect(page.notes.notes["folder"]?.isWrong != true)
        #expect(page.waits ? page.asks.isEmpty : page.told.gone == true || library.here?.place != .review("k402"))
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

    /// Joey, Dec 29, 2026: "the songs/searches will hold a trigger that will bundle them all under one import button."
    @Test func whatAPlaylistAskedForGoesInWithOnePress() async throws {
        let server = try Server(bundles: 3), (library, page) = try await inbox(.waiting, at: server)
        let told = try #require(page.tray), night = try #require(told.bundles?.first)
        #expect(told.bundles?.map(\.id) == ["pl-1", "pl-2"] && night.name == "Night drive" && night.list == "p-1")
        #expect(night.words == "7 of 12 here · 4 on their way · 2 need a look · 1 not found" && night.keys == ["k401", "k402"])
        let stands = told.folders(of: night).map(\.stands)
        #expect(stands == ["Ready", "Joins the album you have", "Needs a look", "In your library already", "Being looked up"])
        // Where Doctor puts a song, and where that is not settled, what fits best.
        #expect(told.folders(of: night).map(\.into) == ["Into Night Harbour · 2019", "Into First Light · 2019", "Best match: The Long Way Round · 2019", "On Harbour · 2019", "Best match: First Light · 2019"])
        #expect(told.alone.allSatisfy { $0.into == nil })
        // They do not stand by themselves as well, and the badge counts each bundle once.
        #expect(Set(told.alone.map(\.key)) == Set((1...8).map { "k\($0)" }) && told.ready == ["k1", "k2"])
        #expect(library.trays.waits == told.alone.count { $0.state != "waiting" && $0.state != "empty" } + 2)
        // One of them was thrown out meanwhile, on another device: the others go in, and it is said why that one did not.
        await library.importBundle(page, ["k401", "k402", "k403", "k499"], row: "bundle pl-1")
        #expect(page.notes["bundle pl-1"]?.words == "Importing 2 songs. · Left: 1 needs a look, 1 is not in the Inbox any more")
        try await until("the rest") { page.tray?.bundles?.first?.folders == ["k403", "k404", "k405"] }
        #expect(page.tray?.bundles?.first?.keys == [])
        // Nothing can go in any more: Doctor refuses, and says so on the card.
        await library.importBundle(page, ["k403"], row: "bundle pl-1")
        #expect(page.notes["bundle pl-1"] == .init(words: "Nothing in it can go in without a look.", isWrong: true))
        // The second one is there until all of it is in.
        await library.importBundle(page, ["k500"], row: "waiting k500")
        try await until("the first song") { page.tray?.bundles?.last?.keys.count == 2 }
        await library.importBundle(page, ["k501", "k502"], row: "bundle pl-2")
        try await until("it to go") { page.tray?.bundles?.map(\.id) == ["pl-1"] }
    }

    /// Doctor lines an import up, so the next answer says "Importing 2" already. What it left has to be read all the same.
    @Test func whatWasLeftOfABundleStaysToBeRead() async throws {
        let server = try Server(bundles: 1), (_, page) = try await inbox(.waiting, at: server)
        var told = try #require(page.tray)
        page.said.says("bundle pl-1", "Importing 2 songs. · Left: 1 needs a look")
        told.bundles?[0].doing = "Importing 2"
        for _ in 0..<2 {
            page.take(told)
            #expect(page.notes["bundle pl-1"]?.words == "Left: 1 needs a look")
        }
        page.said.says("bundle pl-1", "Importing 3 songs.")
        page.take(told)
        #expect(page.notes["bundle pl-1"] == nil)
    }

    /// When one of the two does not answer, the bundles stay as they were, and none falls apart into its folders.
    @Test func aBundleStaysWhenAtlasDoesNotAnswerOnce() async throws {
        let server = try Server(bundles: 1), (_, page) = try await inbox(.waiting, at: server), told = try #require(page.tray), alone = told.alone.count
        var gone = told
        gone.bundles = nil
        page.take(gone)
        #expect(page.tray?.bundles == told.bundles && page.tray?.alone.count == alone)
        gone.bundles = []
        page.take(gone)
        #expect(page.tray?.bundles == [] && page.tray?.alone.count == alone + 6)
    }

    /// Joey, December 29: "I can only delete one item and it blocks me out".
    @Test func filesAreThrownOutOneAfterAnother() async throws {
        let (library, inbox) = try await inbox(.waiting), page = try await review(library, "k1")
        var files: [String] { page.album.flatMap(page.option)!.tracks.filter { $0.gone != true }.compactMap(\.id) }
        let all = files
        func out(_ file: String) async throws {
            #expect(page.canThrowOut(file: file))
            let doing = Task { await library.throwOut(file: file, file, page) }
            try await until("the question") { library.asks.now != nil }
            library.asks.answer(.yes)
            await doing.value
            #expect(page.notes.notes["folder"]?.isWrong != true && !page.isBusy)
        }
        try await out(all[0])
        // Doctor looks it up again. It cannot be imported until then, and the next file can go.
        #expect(page.waits && page.canThrowOut && files == Array(all.dropFirst()))
        try await out(all[1])
        try await out(all[2])
        #expect(page.waits && files == Array(all.dropFirst(3)))
        // Another folder, meanwhile, goes and comes in as ever.
        let other = inbox.tray!.waiting.first { $0.key == "k2" }!
        await library.importReady(inbox, [other.key], row: "waiting \(other.id)")
        #expect(inbox.notes["waiting \(other.id)"]?.isWrong != true)
        let began = Date.now
        while page.waits, Date.now.timeIntervalSince(began) < 15 {
            try await Task.sleep(for: .milliseconds(200))
            await library.ask(page)
        }
        #expect(!page.waits)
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

    // MARK: Fixes

    private func one(_ title: String, _ page: TrayPage) throws -> FixThing { try #require(page.ill.albums.first { $0.one.title == title }).one }
    private func key(_ words: String, _ keys: [FixKey]) throws -> FixKey { try #require(keys.first { $0.words == words }, "\(words)") }

    @Test func theTabCountsWhatNeedsAFixAndSaysWhatIsWrong() async throws {
        let (library, page) = try await inbox(.waiting)
        try await until("the number") { page.count(.fixes) == 7 }
        #expect(page.ill.told == nil && library.trays.says.contains("albums wait"))
        #expect(page.open(.fixes))
        await page.looks(bench.engine)
        let albums = page.ill.albums.map(\.one)
        #expect(albums.count == 7 && albums.last?.wanted == true && albums.last?.title == "Station Weather" && page.ill.told?.about.first == "4,776 songs played through")
        let first = try one("Low Tide", page), songs = try #require(first.wrongs?.first?.songs)
        #expect(first.album == "al-1" && first.cover != nil && first.wrongs?.map(\.words) == ["2 songs skip or cut out", "1 of 11 songs is missing"])
        #expect(songs[0].ends == false && songs[0].spot != nil && songs[1].spot == nil && songs[1].from == nil && first.wrongs?[1].squares?.count(where: { !$0 }) == 1)
        #expect(page.ill.copies.count == 1 && page.ill.parts.map(\.name).contains("ghosts") && page.ill.told?.out.count == 1)
    }

    @Test func whatIsFineStaysFadedWithUndo() async throws {
        let (library, page) = try await inbox(.fixes), before = page.ill.albums.map(\.id), low = try one("Low Tide", page)
        // One thing on an album: the album stays, with Undo under it.
        await library.fix(page, low, try #require(low.wrongs?[1].fine))
        #expect(try one("Low Tide", page).wrongs?.count == 1 && page.ill.albums.first { $0.id == low.key }?.isGone == false && page.ill.undo(of: low.key) != nil)
        await library.fix(page, try one("Low Tide", page), try key("It's fine", low.keys))
        let gone = try #require(page.ill.albums.first { $0.id == low.key })
        #expect(gone.isGone && gone.went?.said == "Marked as fine." && page.ill.albums.map(\.id) == before && page.count(.fixes) == 6)
        await library.unfix(page, low.key)
        #expect(page.ill.albums.map(\.id) == before && page.ill.albums.allSatisfy { !$0.isGone } && page.ill.undo(of: low.key) == nil && page.count(.fixes) == 7)
    }

    @Test func aCleanCopyIsWantedAndTakenOffAgain() async throws {
        let (library, page) = try await inbox(.fixes), coast = try one("Signals from the Coast", page), before = page.ill.albums.map(\.id)
        await library.fix(page, coast, try key("Get a clean copy", coast.keys))
        let now = try one("Signals from the Coast", page)
        #expect(now.wanted == true && page.ill.albums.map(\.id) == before && page.count(.fixes) == 6)
        await library.fix(page, now, try key("Take it off the wishlist", now.keys))
        #expect(try one("Signals from the Coast", page).wanted == false)
        // What could not be done is said on that album, which stays.
        let letters = try one("Orchard Letters", page)
        await library.fix(page, letters, try key("Get the whole album", letters.keys))
        #expect(page.ill.wrongs[letters.key]?.isEmpty == false && page.ill.albums.contains { $0.id == letters.key && !$0.isGone })
    }

    @Test func whatGoesAsksFirst() async throws {
        let (library, page) = try await inbox(.fixes), twins = try #require(page.ill.copies.first?.one), keep = try #require(twins.copies?.first?.keys.first)
        #expect(twins.copies?.first?.pick == true && keep.words == "Keep it, with 2 more songs")
        let left = Task { await library.fix(page, twins, keep) }
        try await until("the question") { library.asks.now != nil }
        library.asks.answer(nil)
        await left.value
        #expect(page.ill.copies.first?.isGone == false && page.ill.told?.copies.count == 1)
        let done = Task { await library.fix(page, twins, keep) }
        try await until("the question") { library.asks.now != nil }
        library.asks.answer(.yes)
        await done.value
        #expect(page.ill.copies.first?.isGone == true && page.ill.copies.first?.went?.said.hasPrefix("Kept Juniper Static") == true)
        #expect(page.ill.told?.out.count == 2)
        // What one of Navidrome's songs could not be is said on its row, and one that went stays, faded.
        let ghosts = try #require(page.ill.parts.first { $0.name == "ghosts" })
        for line in ghosts.lines { await library.fix(page, line.one, line.one.keys[0]) }
        let after = try #require(page.ill.parts.first { $0.name == "ghosts" })
        #expect(after.lines.map(\.isGone) == [true, false] && after.count == 1 && page.ill.wrongs[after.lines[1].id] == "Couldn't reach Navidrome.")
    }

    @Test func aSongIsHeardFromALittleBeforeThePlace() async throws {
        let (library, page) = try await inbox(.fixes), coast = try one("Signals from the Coast", page), songs = try #require(coast.wrongs?.first?.songs)
        #expect(await library.player.play(try await bench.songs(["s-1"]), at: 0))
        await library.hear(page, coast, songs[0], from: try #require(songs[0].from))
        #expect(library.player.song?.id == "s-3" && page.ill.wrongs[coast.key] == nil)
        try await until("the place") { library.player.at >= 217 }
        // Both files of one that was got: the new one is a guest.
        let new = try #require(songs[1].repair?.hear.last)
        await library.hear(page, coast, songs[1], from: new.from ?? 0, new: new.new)
        #expect(library.player.song?.title == "Afterimage (the new file)")
        // One that Navidrome does not have says so on its album.
        let low = try one("Low Tide", page)
        await library.hear(page, low, try #require(low.wrongs?[0].songs?[1]), from: 0)
        #expect(page.ill.wrongs[low.key]?.isEmpty == false)
        library.player.press("stop")
    }

    @Test func aSongIsRepairedStepByStep() async throws {
        let (library, page) = try await inbox(.fixes)
        func glasshouse() throws -> FixSong.Repair { try #require(one("Signals from the Coast", page).wrongs?.first?.songs?.first?.repair) }
        func does(_ words: String, _ keys: [FixKey]) async throws { await library.fix(page, try one("Signals from the Coast", page), try key(words, keys)) }
        func becomes(_ state: String) async throws {
            let began = Date.now
            while try glasshouse().state != state, Date.now.timeIntervalSince(began) < 10 { await again(page, .fixes) }
            #expect(try glasshouse().state == state)
        }
        #expect(try glasshouse().state == "none")
        try await does("Repair this song", try glasshouse().keys)
        #expect(try glasshouse().state == "searching")
        try await becomes("found")
        // One that is not there any more: said on the card, and the others stay.
        try await does("Get it", try glasshouse().copies[2].keys)
        #expect(page.ill.wrongs["a2"]?.contains("That copy isn't there") == true)
        try await does("Get it", try glasshouse().copies[1].keys)
        #expect(try glasshouse().far != nil)
        try await becomes("here")
        #expect(try glasshouse().hear.map(\.name) == ["Yours", "New"])
        try await does("Put it in", try glasshouse().keys)
        #expect(try one("Signals from the Coast", page).wrongs?.first?.songs?.count == 1 && page.ill.albums.first { $0.id == "a2" }?.went?.said.hasPrefix("Glasshouse is whole again.") == true)
        await library.unfix(page, "a2")
        #expect(try one("Signals from the Coast", page).wrongs?.first?.songs?.count == 2)
    }

    @Test func doctorLooksNowAndWhatWasTakenOutComesBack() async throws {
        let (library, page) = try await inbox(.fixes)
        await library.lookNow(page)
        #expect(page.ill.told?.checking != nil)
        await library.putBack(page, try #require(page.ill.told?.out.first))
        #expect(page.ill.told?.out.isEmpty == true)
    }

    @Test func whileItIsTriedNothingIsFixed() async throws {
        let (library, page) = try await inbox(.fixes, reports: false), low = try one("Low Tide", page)
        await library.fix(page, low, try key("It's fine", low.keys))
        #expect(page.ill.wrongs[low.key]?.contains("changes nothing in your library yet") == true && page.ill.albums.allSatisfy { !$0.isGone })
    }
}
