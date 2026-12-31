import AppKit
import Testing
@testable import AtlasKit

/// Playlists and their folders, as `docs/swift/screens.md` section 13 has them.
struct ListWordsTests {
    private func list(_ id: String, _ name: String) -> ListCard { .init(id: id, name: name, songs: 1, counted: "1 song") }
    private func folder(_ id: String, _ parent: String?, _ depth: Int) -> Folder { .init(id: id, name: id, parent: parent, depth: depth, holds: [], counted: "") }

    @Test func enterTakesTheOnlyOneOrTheOneOfThatName() {
        let lists = [list("1", "Night"), list("2", "Night drive"), list("3", "Coast")]
        #expect(Asks.found(lists, " NIGHT ").map(\.id) == ["1", "2"])
        #expect(Asks.found(lists, " ").count == 3)
        #expect(Asks.one(lists, "night")?.id == "1", "Two have the word, one has just that name.")
        #expect(Asks.one(lists, "coa")?.id == "3")
        #expect(Asks.one(lists, "nig") == nil && Asks.one(lists, "") == nil && Asks.one([lists[0]], " ") == nil)
    }

    @Test func aFolderCantGoIntoItself() {
        let folders = [folder("a", nil, 0), folder("b", "a", 1), folder("c", "b", 2), folder("d", "a", 1), folder("e", nil, 0)]
        #expect(ListsPage.without("b", folders).map(\.id) == ["a", "d", "e"])
        #expect(ListsPage.without("a", folders).map(\.id) == ["e"])
        #expect(ListsPage.without(nil, folders).count == 5)
        let page = ListsPage(lists: [], folders: folders, pinned: [])
        #expect(page.way(to: folders[2]).map(\.id) == ["a", "b"] && page.way(to: folders[0]).isEmpty)
    }

    @Test func whatWasAddedIsSaid() {
        #expect(Added(added: 2, had: 0).words(to: "X") == "2 songs added to X.")
        #expect(Added(added: 1, had: 1).words(to: "X") == "1 song added to X. 1 was in it already.")
        #expect(Added(added: 0, had: 3).words(to: "X") == "Nothing new for X: 3 were in it already.")
    }

    @Test func placesKnowTheirTab() {
        #expect(Place.playlist("p").tab == .playlists && Place.folder("f").tab == .playlists)
        #expect(QueuePlan.place(list("p", "X").from) == .playlist("p"))
        #expect(Covers.path("pl-1", turn: "7") == "/cover/pl-1/400/v7" && Covers.path("pl-1", turn: "") == "/cover/pl-1/400")
    }
}

@MainActor
struct PullTests {
    /// Five rows of 50, the list 100 down the window.
    private func pulls(_ moved: @escaping (Int, Int) -> Void) -> Pulls {
        let pulls = Pulls()
        for at in 0..<5 { pulls.rows[at] = Double(at) * 50...Double(at + 1) * 50 }
        (pulls.top, pulls.room, pulls.moves) = (100, 0...1000, { moved($0[0], $1) })
        return pulls
    }

    @Test func aSongGoesWhereTheLineIs() {
        var moved: [[Int]] = []
        let pulls = pulls { moved.append([$0, $1]) }
        pulls.pulls(1, to: 100 + 160)
        #expect(pulls.held == 1 && pulls.line == .init(row: 3))
        pulls.ends()
        pulls.pulls(1, to: 100 + 240)
        #expect(pulls.line == .init(row: 4, isUnder: true))
        pulls.ends()
        pulls.pulls(3, to: 100 + 10)
        #expect(pulls.line == .init(row: 0))
        pulls.ends()
        // Let go where it was: nothing.
        pulls.pulls(2, to: 100 + 130)
        #expect(pulls.line == nil)
        pulls.ends()
        #expect(moved == [[1, 2], [1, 4], [3, 0]] && pulls.held == nil)
    }

    /// Pulled by one of them, all that are picked go, next to each other or not.
    @Test func aPileGoesWhereTheLineIs() {
        var moved: [([Int], Int)] = []
        let pulls = pulls { _, _ in }
        pulls.moves = { moved.append(($0, $1)) }
        func pull(_ row: Int, _ pile: [Int], _ y: Double) -> Pulls.Line? { pulls.pulls(row, pile: pile, to: 100 + y); defer { pulls.ends() }; return pulls.line }
        #expect(pull(1, [1, 3], 240) == .init(row: 4, isUnder: true))
        #expect(pull(3, [1, 3], 10) == .init(row: 0))
        // Between the two, which brings them together.
        #expect(pull(3, [1, 3], 120) == .init(row: 2))
        // Where they are already, and one that is not picked goes alone.
        #expect(pull(2, [1, 2], 80) == nil && pull(0, [1, 3], 240) == .init(row: 4, isUnder: true))
        #expect(moved.map(\.0) == [[1, 3], [1, 3], [1, 3], [0]] && moved.map(\.1) == [3, 0, 1, 4])
    }

    @Test func escStopsAPullUntilTheHandLetsGo() {
        var moved = 0
        let pulls = pulls { _, _ in moved += 1 }
        pulls.pulls(0, to: 100 + 240)
        pulls.cancel()
        pulls.pulls(0, to: 100 + 230)
        #expect(pulls.held == nil)
        pulls.ends()
        #expect(moved == 0)
        pulls.pulls(0, to: 100 + 240)
        pulls.ends()
        #expect(moved == 1)
    }

    @Test func theArrowsMoveTheNumberThatHasTheKeyboard() {
        var moved: [[Int]] = []
        let pulls = pulls { moved.append([$0, $1]) }
        #expect(!pulls.moveFocused(by: 1))
        pulls.focused = 4
        #expect(pulls.moveFocused(by: 1) && moved.isEmpty, "There is nothing under the last.")
        #expect(pulls.moveFocused(by: -1) && moved == [[4, 3]])
    }

    @Test func aCardIsDroppedOnAFolderInSight() {
        let carry = Carry()
        carry.room = CGRect(x: 0, y: 100, width: 500, height: 500)
        carry.spots = ["f": CGRect(x: 0, y: 50, width: 100, height: 100), "g": CGRect(x: 200, y: 200, width: 100, height: 100)]
        carry.moves("p", to: CGPoint(x: 250, y: 250))
        #expect(carry.over == "g" && carry.ends() == "g" && carry.held == nil)
        carry.moves("p", to: CGPoint(x: 50, y: 60))
        #expect(carry.over == nil, "It is scrolled out of sight there.")
        #expect(carry.ends() == nil)
        carry.moves("g", to: CGPoint(x: 250, y: 250))
        #expect(carry.over == nil, "Not on itself.")
        carry.cancel()
        carry.moves("g", to: CGPoint(x: 50, y: 120))
        #expect(carry.held == nil && carry.ends() == nil)
    }

    @Test func whatIsOutOfSightIsOfferedAtTheFoot() {
        func folder(_ id: String, _ parent: String? = nil, _ depth: Int = 0) -> Folder { .init(id: id, name: id.uppercased(), parent: parent, depth: depth, holds: [], counted: "") }
        var list = ListCard(id: "p", name: "P", songs: 1, counted: "")
        var told = ListsPage(lists: [list], folders: [folder("a"), folder("b", "a", 1), folder("c")], pinned: [])
        let carry = Carry()
        carry.room = CGRect(x: 0, y: 100, width: 500, height: 500)
        carry.spots = ["a": CGRect(x: 0, y: -200, width: 100, height: 100), "c": CGRect(x: 200, y: 200, width: 100, height: 100)]
        carry.moves("p", to: CGPoint(x: 400, y: 400))
        #expect(carry.seen == ["c"] && carry.at == CGPoint(x: 400, y: 400))
        #expect(told.offers(for: "p", besides: carry.seen).map(\.id) == ["a", "b"])
        carry.offers = ["a": CGRect(x: 380, y: 500, width: 100, height: 44)]
        carry.moves("p", to: CGPoint(x: 400, y: 510))
        #expect(carry.over == "a" && carry.ends() == "a")
        // A folder goes into none of its own, and not where it is. What is in a folder can go to the top.
        #expect(told.offers(for: "a", besides: []).map(\.id) == ["c"])
        #expect(told.offers(for: "b", besides: []).map(\.id) == ["", "c"])
        list.folder = "c"
        told.lists = [list]
        #expect(told.offers(for: "p", besides: [""]).map(\.id) == ["a", "b"])
    }
}

@MainActor @Suite(.serialized)
struct ListsTests {
    let server = try! Server()
    let bench = Bench()

    /// The pretend server's playlists may be changed. Joey's never are, by a test.
    private func open(_ place: Place, changes: Bool = true) async throws -> AppModel {
        #expect(try await bench.signIn(server).signed_in)
        if changes { bench.engine.report(true) }
        let app = AppModel(engine: bench.engine)
        await app.start()
        _ = try await bench.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
        try await show(place, app)
        return app
    }

    private func list(_ app: AppModel) -> ListPage? { if case .list(let told)? = app.library.here?.content { told } else { nil } }

    /// Does something that asks, and gives this answer.
    private func does(_ app: AppModel, _ answer: Asks.Answer?, _ what: @escaping @MainActor () async -> Void) async throws {
        let doing = Task { await what() }
        try await until("the box") { app.library.asks.now != nil }
        app.library.asks.answer(answer)
        await doing.value
    }

    private func press(_ rows: [PopMenu.Row], _ words: String) throws { try #require(rows.first { $0.words == words }).act() }

    @Test func theOneAddedToLastComesFirst() throws {
        func card(_ id: String, _ turn: String?, _ more: String = "") throws -> ListCard {
            try JSONDecoder().decode(ListCard.self, from: Data(#"{"id":"\#(id)","name":"\#(id)","songs":1,"counted":"1 song","turn":\#(turn.map { "\"\($0)\"" } ?? "null")\#(more)}"#.utf8))
        }
        let all = [try card("a", "20261201T100000Z"), try card("muse", "20261229T030000Z", #","audiomuse":true"#), try card("b", nil), try card("c", "20261229T100000512Z"), try card("d", "20261201T100000Z")]
        #expect(ListCard.lastAddedFirst(all).map(\.id) == ["c", "a", "d", "b", "muse"])
    }

    @Test func whatWasAddedToStandsAtTheTopOfTheBox() async throws {
        let app = try await open(.playlist("p-1")), library = app.library, song = try #require(list(app)?.tracks.first)
        func shown() async throws -> [ListCard] {
            var cards: [ListCard] = []
            let doing = Task { await library.add([song]) }
            try await until("the box") { if case .songs(_, let lists)? = library.asks.now { cards = lists }; return !cards.isEmpty }
            library.asks.answer(nil)
            await doing.value
            return cards
        }
        let before = try await shown(), last = try #require(before.last { $0.audiomuse != true })
        #expect(before[0].id != last.id && before.allSatisfy { $0.fixed != true })
        try await does(app, .list(id: last.id, name: last.name)) { await library.add([song]) }
        let after = try await shown()
        #expect(after[0].id == last.id && after[0].turn != last.turn && Set(after.map(\.id)) == Set(before.map(\.id)))
    }

    @Test func aPlaylistIsMadeInAFolderFilledAndDeleted() async throws {
        let app = try await open(.folder("f-1")), library = app.library
        try await does(app, .name("Rainy days")) { await library.newList(in: "f-1") }
        try await until("its page") { list(app)?.card.name == "Rainy days" }
        let id = try #require(list(app)?.card.id), songs: [Song] = try await bench.songs(["s-1", "s-2"])
        #expect(library.here?.empty == "Nothing in it yet. Songs and albums have a key that adds them here.")
        try await does(app, .list(id: id, name: "Rainy days")) { await library.add(songs) }
        #expect(library.said.words == "2 songs added to Rainy days.")
        try await does(app, .list(id: id, name: "Rainy days")) { await library.add([songs[0]]) }
        #expect(library.said.words == "Nothing new for Rainy days: 1 was in it already.")
        library.refresh()
        try await until("its songs") { list(app)?.tracks.map(\.id) == ["s-1", "s-2"] }
        let told = try #require(list(app))
        // Put away, the box changes nothing.
        try await does(app, nil) { await library.delete(told) }
        #expect(library.here?.place == .playlist(id))
        try await does(app, .yes) { await library.delete(told) }
        try await until("the folder again") { library.here?.place == .folder("f-1") && lists(app)?.lists.contains { $0.id == id } == false }
    }

    @Test func songsAreMovedAndTakenOut() async throws {
        let app = try await open(.playlist("p-1")), told = try #require(list(app)), ids = told.tracks.map(\.id), pulls = Pulls()
        #expect(ids.count == 14 && told.tracks.map(\.at) == (1...14).map(Optional.some))
        await app.library.move(in: told, 1, to: 3, pulls)
        #expect(list(app)?.tracks.map(\.id).prefix(5) == [ids[0], ids[2], ids[3], ids[1], ids[4]])
        #expect(pulls.wants == nil)
        // With the keyboard on its number, that goes along.
        pulls.focused = 3
        await app.library.move(in: try #require(list(app)), 3, to: 1, pulls)
        #expect(list(app)?.tracks.map(\.id) == ids && pulls.wants == 1)
        await app.library.move(in: try #require(list(app)), 0, to: 13, pulls)
        #expect(list(app)?.tracks.last?.id == ids[0])
        // Taken back one by one, to how it was.
        #expect(app.library.moved.count == 3)
        for left in [2, 1, 0] {
            #expect(app.shortcut(.undo) && app.library.moved.count == left)
            try await until("it to be taken back") { !app.library.takesBack }
            await app.library.refreshed()
        }
        #expect(list(app)?.tracks.map(\.id) == ids && !app.shortcut(.undo))
        await app.library.takeOut(of: try #require(list(app)), [0])
        try await until("one less") { list(app)?.tracks.map(\.id) == Array(ids.dropFirst()) }
    }

    @Test func aPileIsMovedAndTakenBack() async throws {
        let app = try await open(.playlist("p-1")), told = try #require(list(app)), ids = told.tracks.map(\.id)
        await app.library.move(in: told, [1, 4, 5], to: 0, Pulls())
        #expect(list(app)?.tracks.map(\.id) == [1, 4, 5, 0, 2, 3].map { ids[$0] } + ids.dropFirst(6))
        #expect(app.shortcut(.undo))
        try await until("the order again") { list(app)?.tracks.map(\.id) == ids }
    }

    @Test func thePencilChangesNamePlaceAndCover() async throws {
        let app = try await open(.playlists), library = app.library
        try await show(.playlist("p-2"), app)
        let card = try #require(list(app)?.card)
        #expect(library.edits(card).map(\.words) == ["Rename", "New cover", "Remove cover", "Move to folder"])
        try press(library.edits(card), "Rename")
        try await until("the box") { library.asks.now != nil }
        library.asks.answer(.name("Late coffee"))
        try await until("the new name") { list(app)?.card.name == "Late coffee" }
        try press(library.edits(card), "Rename")
        try await until("the box") { library.asks.now != nil }
        library.asks.answer(.name("Not this"))
        try await until("why not") { library.said.wrong }
        #expect(list(app)?.card.name == "Late coffee")
        try press(library.edits(card), "Move to folder")
        try await until("the box") { library.asks.now != nil }
        library.asks.answer(.folder("f-3"))
        try await until("the words") { library.said.words == "Morning coffee is in Old ones now." }

        let picture = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1600, pixelsHigh: 800, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        let file = bench.folder.appending(path: "mine.png"), before = try #require(list(app)?.card.turn)
        try #require(picture.representation(using: .png, properties: [:])).write(to: file)
        await library.send(cover: file, for: "p-2")
        try await until("another turn") { list(app)?.card.turn != before }
        let sent = await app.covers.picture(try #require(Covers.path(list(app)?.card.cover, "whole", turn: list(app)?.card.turn)), most: 4000)
        #expect(sent?.width == 1200 && sent?.height == 600)
        await library.send(cover: URL(filePath: "/etc/hosts"), for: "p-2")
        #expect(library.said.words == "That file could not be read as a picture.")

        // What lay under it for Back has it all too.
        library.back()
        try await until("the page of all") { library.here?.place == .playlists && lists(app)?.lists.first { $0.id == "p-2" }?.folder == "f-3" }
        #expect(lists(app)?.lists.first { $0.id == "p-2" }?.name == "Late coffee")
    }

    /// With a hand on the mouse, as Joey does it: a playlist is picked up, Escape puts it back, and a move is taken back.
    @Test(.mouse) func escapeLetsGoAndUndoPutsBack() async throws {
        let app = try await open(.folder("f-1")), library = app.library, stage = Stage(app)
        let id = try #require(lists(app)?.lists.first { $0.folder == "f-1" }?.id), window = stage.window
        try await until("the way up") { library.carry.spots[""] != nil }
        try await Task.sleep(for: .milliseconds(400))
        func place(_ list: String) -> String?? { lists(app)?.lists.first { $0.id == list }.map(\.folder) }
        func mouse(_ kind: NSEvent.EventType, _ at: CGPoint) throws {
            let high = window.contentView!.bounds.height
            window.sendEvent(try #require(NSEvent.mouseEvent(with: kind, location: CGPoint(x: at.x, y: high - at.y), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)))
        }
        func key(_ code: UInt16, _ letter: String, _ flags: NSEvent.ModifierFlags = []) throws -> Bool {
            KeyWatch.took(try #require(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: window.windowNumber, context: nil, characters: letter, charactersIgnoringModifiers: letter, isARepeat: false, keyCode: code)), app)
        }
        // The first playlist stands beside the folder.
        let top = try #require(library.carry.spots[""]), beside = try #require(library.carry.spots["f-2"])
        let from = CGPoint(x: beside.maxX + 110, y: beside.minY + 90), to = CGPoint(x: top.midX, y: top.midY)
        func drag(_ then: () throws -> Void) async throws {
            try mouse(.leftMouseDown, from)
            for step in 1...8 {
                try mouse(.leftMouseDragged, CGPoint(x: from.x + (to.x - from.x) * Double(step) / 8, y: from.y + (to.y - from.y) * Double(step) / 8))
                try await Task.sleep(for: .milliseconds(20))
            }
            try then()
            try await Task.sleep(for: .milliseconds(60))
            try mouse(.leftMouseDragged, CGPoint(x: to.x + 1, y: to.y))
            try await Task.sleep(for: .milliseconds(30))
            try mouse(.leftMouseUp, to)
            try await Task.sleep(for: .milliseconds(300))
        }
        // The cursor stands in the search field, where the Mac may put it by itself.
        _ = app.shortcut(.search)
        try await until("the search field") { window.firstResponder is NSText }
        try await drag { #expect(library.carry.held != nil); let took = try key(53, "\u{1b}"); #expect(took) }
        #expect(library.carry.held == nil && library.moved.isEmpty && place(id) == .some("f-1"))
        #expect(library.here?.place == .folder("f-1"))
        try await drag { #expect(library.carry.over == "") }
        try await until("the move") { library.moved.count == 1 }
        let gone = library.moved[0].id
        try await until("it is out") { place(gone) == .some(nil) }
        #expect(window.firstResponder is NSText)
        let took = try key(6, "z", .command)
        #expect(took, "typing \(window.firstResponder is NSText), typed \((window.firstResponder as? NSText)?.undoManager?.canUndo as Any), up \(library.line.up), now \(app.nowIsOpen), settings \(app.settings.isOpen), at \(library.here?.place as Any), held \(library.carry.held as Any), moved \(library.moved)")
        try await until("it is back") { place(gone) == .some("f-1") }
        let more = try key(6, "z", .command)
        #expect(!more, "There is nothing more to take back.")
    }

    @Test func foldersAndPins() async throws {
        let app = try await open(.playlists), library = app.library
        #expect(library.here?.title == "Playlists · 14" && lists(app)?.pins.isEmpty == true)
        library.pin(try #require(lists(app)?.lists.first { $0.id == "p-4" }), true)
        try await until("the pin") { lists(app)?.pins.map(\.id) == ["p-4"] }
        try await does(app, .name("Winter")) { await library.newFolder(in: nil) }
        try await until("the folder") { lists(app)?.folders.contains { $0.name == "Winter" } == true }
        let winter = try #require(lists(app)?.folders.first { $0.name == "Winter" })
        library.put(list: "p-1", in: winter.id)
        try await until("the playlist in it") { lists(app)?.lists.first { $0.id == "p-1" }?.folder == winter.id }
        library.put(folder: winter.id, in: "f-1")
        try await until("it in another") { lists(app)?.folders.first { $0.id == winter.id }?.parent == "f-1" }
        try await show(.folder(winter.id), app)
        try await does(app, .yes) { await library.delete(try! #require(lists(app)?.folders.first { $0.id == winter.id })) }
        try await until("the one above") { library.here?.place == .folder("f-1") && lists(app)?.lists.first { $0.id == "p-1" }?.folder == "f-1" }
        app.library.go(.folder(winter.id))
        try await until("why not") { library.said.words == "That folder isn't there any more." }
    }

    /// The page itself, with a mouse that only this window hears of.
    @Test(.mouse) func aSongIsPulledByItsNumberOnThePage() async throws {
        let app = try await open(.playlist("p-1")), stage = Stage(app), window = stage.window
        try await until("the rows") { app.library.pulls?.rows.count ?? 0 >= 6 }
        let pulls = try #require(app.library.pulls), ids = try #require(list(app)).tracks.map(\.id)
        func mouse(_ type: NSEvent.EventType, _ row: Int, _ part: Double) throws {
            let box = try #require(pulls.rows[row]), y = pulls.top + box.lowerBound + (box.upperBound - box.lowerBound) * part
            window.sendEvent(try #require(NSEvent.mouseEvent(with: type, location: CGPoint(x: 64, y: 828 - y), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)))
        }
        func pull(_ from: Int, _ to: Int, _ part: Double) async throws {
            try mouse(.leftMouseDown, from, 0.5)
            for step in [0.6, 0.9] { try mouse(.leftMouseDragged, from, step); try await Task.sleep(for: .milliseconds(20)) }
            try mouse(.leftMouseDragged, to, part)
            try await until("the hold") { pulls.held == from }
            try await Task.sleep(for: .milliseconds(60))
            try stage.keep("list-pull")
            try mouse(.leftMouseUp, to, part)
        }
        try await pull(0, 3, 0.25)
        try await until("the new order") { list(app)?.tracks.map(\.id).prefix(4) == [ids[1], ids[2], ids[0], ids[3]] }
        // The rows are still known when there is one less.
        await app.library.takeOut(of: try #require(list(app)), [0])
        try await until("one less") { list(app)?.tracks.count == 13 }
        try await Task.sleep(for: .milliseconds(100))
        #expect(pulls.rows.count >= 6)
        try await pull(2, 0, 0.25)
        try await until("the order again") { list(app)?.tracks.map(\.id).prefix(3) == [ids[3], ids[2], ids[0]] }
    }

    /// Until Joey tries the app as a player, nothing in the library is changed.
    @Test func nothingIsChangedWhileTheVersionIsTried() async throws {
        let app = try await open(.playlist("p-1"), changes: false), told = try #require(list(app))
        await app.library.takeOut(of: told, [0])
        #expect(app.library.said.wrong && app.library.said.words.contains("changes nothing in your library yet"))
        app.library.refresh(anew: true)
        try await Task.sleep(for: .milliseconds(300))
        #expect(list(app)?.tracks.count == 14)
        // What Navidrome fills by itself has no keys for its songs.
        try await show(.playlist("p-8"), app)
        #expect(list(app)?.card.fixed == true && list(app)?.card.rules?.parts.count == 2)
        #expect(app.library.edits(try #require(list(app)?.card)).first?.words == "Change the rules")
    }

    @Test func aBoxHasTheKeyboardToItself() async throws {
        let app = try await open(.playlists)
        let asked = Task { await app.library.asks.name("New playlist", words: "Make it") }
        try await until("the box") { app.library.asks.now != nil }
        #expect(app.shortcut(.play))
        #expect(app.library.asks.now != nil)
        #expect(app.shortcut(.leave))
        #expect(await asked.value == nil && app.library.asks.now == nil)
    }
}
