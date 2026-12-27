#if os(macOS)
import AppKit
import Testing
@testable import AtlasKit

/// Smart playlists and Talk a vibe: `docs/swift/screens.md` section 15.
@MainActor
struct SmartWordsTests {
    @Test func aVibeIsNamedAfterItsWords() {
        #expect(Vibe.name("sad, slow, like Panchiko. ") == "Sad, slow, like Panchiko" && Vibe.name("") == "" && Vibe.name(String(repeating: "a", count: 300)).count == 100)
        #expect(oneLine("  one \n two\t three ") == "one two three")
        #expect(QueuePlan.place(.init(kind: "vibe", id: "driving", name: "Driving", cover: nil)) == .vibe("driving"))
    }

    /// What was made elsewhere goes back just as it came.
    @Test func aRuleOfAnotherPlayerIsKept() throws {
        let rule = try JSONDecoder().decode(Rule.self, from: Data(#"{"kept":{"is":{"rating":5}},"words":"rating is 5"}"#.utf8))
        #expect(rule.told == "rating is 5" && rule.json == ["kept": ["is": ["rating": .number(5)]], "words": "rating is 5"])
        let own = try JSONDecoder().decode(Rule.self, from: Data(#"{"field":"genre","way":"is","values":["Folk"],"words":["Folk"]}"#.utf8))
        #expect(own.kept == nil && own.json == ["field": "genre", "way": "is", "values": ["Folk"], "words": ["Folk"]])
    }
}

@MainActor @Suite(.serialized)
struct SmartTests {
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
        await app.start()
        _ = try await bench.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
        try await show(place, app)
        return app
    }

    private func show(_ place: Place, _ app: AppModel) async throws {
        app.library.go(place)
        try await until("the page") { app.library.here?.place == place && app.library.here?.isDrawn == true }
    }

    private func editor(_ app: AppModel) throws -> RuleEditor {
        guard case .smart(let editor)? = app.library.here?.content else { throw Because(why: "no editor") }
        return editor
    }

    private func vibe(_ app: AppModel) throws -> Vibe {
        guard case .vibe(let vibe)? = app.library.here?.content else { throw Because(why: "no vibe") }
        return vibe
    }

    private func field(_ id: String, _ editor: RuleEditor) throws -> Offered.Field { try #require(editor.offered.groups.flatMap(\.fields).first { $0.id == id }) }

    @Test func rulesAreFilledInAndTried() async throws {
        let app = try await open(.smart(nil)), library = app.library, editor = try editor(app), page = try #require(library.here)
        #expect(editor.offered.groups.map(\.words) == ["The song", "Your listening", "The library", "The file"] && editor.offered.groups.flatMap(\.fields).count == 20)
        #expect(editor.rules.isEmpty && editor.count == nil && editor.facts == "" && app.litBy == nil)
        await library.save(editor, on: page)
        #expect(library.said.words == "Give it a name first." && library.here === page)
        editor.name = "Mine"
        await library.save(editor, on: page)
        #expect(library.said.words == "Add a rule first." && library.here === page)
        editor.name = ""

        // A genre, out of those there are.
        let genre = editor.add(try field("genre", editor)).id
        library.openOffers(genre, in: editor)
        try await until("the genres") { editor.offers?.count == 5 }
        editor.typed[genre] = "tri"
        await library.offer(genre, in: editor)
        #expect(editor.offers?.map(\.words) == ["Trip Hop"])
        #expect(editor.take(genre, "Trip Hop", "Trip Hop") && !editor.take(genre, "Trip Hop", "Trip Hop") && editor.typed[genre] == nil)
        await library.offer(genre, in: editor)
        #expect(editor.offers?.count == 4 && editor.menu == .offers(genre), "It stays for another one, without the one that was taken.")
        await library.ask(editor)
        let one = try #require(editor.count)
        #expect(one > 100 && editor.songs.count == 100 && editor.head == "The first 100 of \(one) songs that fit now" && editor.called == "Genre is Trip Hop", "\(editor.called)")
        #expect(app.litBy != nil && page.songs.count == 100)

        // One that is still empty does not count, and one that is wrong says so.
        let year = editor.add(try field("year", editor)).id
        #expect(editor.menu == .offers(genre))
        editor.go(year, by: "intherange")
        await library.ask(editor)
        #expect(editor.count == one && editor.open == [year])
        editor.set(year, 0, "1990")
        editor.set(year, 1, "nine")
        await library.ask(editor)
        #expect(editor.wrong[year] == "That isn't a number it can go by.")
        // Another way to say it keeps the number.
        editor.go(year, by: "gt")
        #expect(editor.rules[1].values == ["1990"])
        await library.ask(editor)
        #expect(editor.wrong.isEmpty)
        // A stretch of time has a unit from the start, and what is said another way begins anew.
        let played = editor.add(try field("lastplayed", editor)).id
        editor.go(played, by: "notinthelast")
        #expect(editor.rules[2].values == ["", "months"])
        // It is pointed at when somebody wants to save.
        await library.save(editor, on: page)
        #expect(library.said.words == "Rule 3 isn't finished. Fill it in or take it out." && editor.isTold && editor.rules.count == 3 && library.here === page)
        editor.remove(played)
        // Words are taken when the field is left.
        let title = editor.add(try field("title", editor)).id
        #expect(!editor.isTold)
        editor.typed[title] = "  nothing   is called this "
        #expect(editor.takeTyped(title) && editor.rules[2].values == ["nothing is called this"])
        await library.ask(editor)
        #expect(editor.facts == "0 songs" && editor.told == "No song fits right now. It fills once one does." && editor.songs.isEmpty && app.litBy == nil, "\(editor.facts) \(editor.told)")
        editor.drop(title, 0)
        #expect(editor.rules[2].values.isEmpty && editor.rules[2].words.isEmpty)
    }

    @Test func onlyTheLastChangeIsAnswered() async throws {
        let app = try await open(.smart(nil, folder: "f-1")), library = app.library, editor = try editor(app)
        editor.start(from: 3)
        #expect(editor.rules.count == 1 && editor.sort == "-playcount" && editor.limit == "50")
        library.changed(editor)
        try await until("the fifty") { editor.songs.count == 50 && !editor.asks }
        for limit in ["4", "40", "7"] {
            editor.limit = limit
            library.changed(editor)
        }
        try await until("seven") { editor.songs.count == 7 }
        #expect(editor.head == "The songs that fit now" && editor.from == nil)
        // Back finds the rules as they were.
        try await show(.favorites, app)
        library.back()
        try await until("the editor") { library.here?.place == .smart(nil, folder: "f-1") }
        #expect(try self.editor(app) === editor && editor.limit == "7")
        // Every example is one the engine takes.
        for at in RuleEditor.tries.indices {
            editor.start(from: at)
            await library.ask(editor)
            #expect(editor.open.isEmpty && editor.wrong.isEmpty && !editor.isWrong, "\(RuleEditor.tries[at].words): \(editor.told)")
        }
    }

    @Test func itIsMadeAndChanged() async throws {
        let app = try await open(.playlists), library = app.library
        try await show(.smart(nil), app)
        let first = try editor(app)
        first.start(from: 3)
        first.name = "Not this"
        await library.save(first, on: try #require(library.here))
        #expect(library.said.wrong && !first.saves && library.here?.place == .smart(nil), "Why not is said, and the rules stay.")
        first.name = "Most  of all "
        await library.save(first, on: try #require(library.here))
        try await until("its page") { if case .playlist? = library.here?.place { library.here?.isDrawn == true } else { false } }
        guard case .list(let told)? = library.here?.content, case .playlist(let id)? = library.here?.place else { throw Because(why: "no playlist") }
        #expect(told.card.name == "Most of all" && told.card.fixed == true)
        // Its rules are there again, and Back does not go through the editor.
        try await show(.smart(id), app)
        let again = try editor(app)
        #expect(again.name == "Most of all" && again.rules.map(\.field) == ["playcount"] && again.sort == "-playcount" && again.limit == "50")
        try await until("its songs") { !again.songs.isEmpty }
        #expect(again.from?.id == id && again.from?.kind == "playlist")
        again.limit = "20"
        await library.save(again, on: try #require(library.here))
        try await until("its page again") { library.here?.place == .playlist(id) && library.here?.isDrawn == true }
        library.back()
        #expect(library.here?.place == .playlists)
        try await show(.smart(id), app)
        #expect(try editor(app).limit == "20")
    }

    @Test func aVibeIsAskedForAndChanged() async throws {
        let app = try await open(.explore), library = app.library
        #expect(await library.warmVibe() == "")
        try await show(.vibe("Sad, slow, like Panchiko"), app)
        let vibe = try vibe(app)
        #expect(!vibe.hasTries && vibe.typed == "Sad, slow, like Panchiko")
        try await until("the songs") { vibe.ones.count == 25 && !vibe.asks }
        #expect(vibe.parts.map(\.label) == ["Sad", "Slow", "Like Panchiko"] && vibe.left == 35 && vibe.facts.hasPrefix("25 songs // "))
        #expect(app.litBy != nil && library.here?.songs.count == 25 && vibe.from.name == "Sad, slow, like Panchiko")
        vibe.pointed = 0
        #expect(vibe.lit == ["Sad", "Like Panchiko"])
        // More go under them, until there are no more.
        await library.ask(vibe, more: true)
        #expect(vibe.ones.count == 50 && vibe.left == 10)
        await library.ask(vibe, more: true)
        #expect(vibe.ones.count == 60 && vibe.left == 0 && !vibe.hasOthers && Set(vibe.songs.map(\.id)).count == 60)
        // A part is left out, and counted again.
        await library.turn(vibe.parts[1], in: vibe)
        #expect(vibe.parts.map(\.off) == [false, true, false] && vibe.ones.count == 25)
        await library.turn(vibe.parts[1], in: vibe)
        #expect(vibe.off.isEmpty && !vibe.parts[1].off)
        // Others take their place, and after the last ones it starts anew.
        let first = vibe.songs[0].id
        await library.others(vibe)
        #expect(vibe.ones.count == 25 && vibe.songs[0].id != first && vibe.before.count == 25)
        await library.others(vibe)
        #expect(vibe.ones.count == 10 && vibe.left == 0 && vibe.hasOthers)
        await library.others(vibe)
        #expect(vibe.songs[0].id == first && vibe.before.isEmpty)
        // Other words begin anew too. None do nothing.
        await library.turn(vibe.parts[0], in: vibe)
        vibe.typed = " "
        let asked = vibe.asked
        await library.send(vibe)
        #expect(vibe.asked == asked)
        vibe.typed = "Sad,  like The Smiths"
        await library.send(vibe)
        #expect(vibe.words == "Sad, like The Smiths" && vibe.off.isEmpty && vibe.told.count == 1 && vibe.told[0].contains("Smiths") && !vibe.isWrong)
        // Back finds it as it was.
        try await show(.favorites, app)
        library.back()
        #expect(try self.vibe(app) === vibe && vibe.ones.count == 25)
        // It is kept under its words.
        let ids = vibe.songs.map(\.id), keeps = Task { await library.keep(vibe) }
        try await until("the box") { library.asks.now != nil }
        guard case .name(_, let value, _)? = library.asks.now else { throw Because(why: "no box") }
        #expect(value == "Sad, like The Smiths")
        library.asks.answer(.name(value))
        await keeps.value
        try await until("the playlist") { if case .playlist? = library.here?.place { library.here?.isDrawn == true } else { false } }
        #expect(library.here?.songs.map(\.id) == ids)
    }

    @Test func whyNotIsSaidAndItIsAskedAgain() async throws {
        let app = try await open(.vibe("")), library = app.library, vibe = try vibe(app)
        #expect(vibe.hasTries && vibe.asked == 0)
        vibe.typed = "nobody"
        await library.send(vibe)
        #expect(vibe.isWrong && vibe.told.count == 1 && vibe.ones.isEmpty && vibe.waits && !vibe.hasTries)
        let asked = vibe.asked
        library.refresh(anew: true)
        try await until("it to be asked again") { vibe.asked > asked }
        // Without a line both say so, and what there is stays.
        try await show(.smart(nil), app)
        let editor = try editor(app)
        editor.start(from: 3)
        await library.ask(editor)
        #expect(editor.songs.count == 50 && !editor.waits)
        server.stop()
        try await until("the line to be gone", within: 30) { !library.line.up }
        editor.limit = "9"
        await library.ask(editor)
        #expect(editor.told == "Navidrome can't be reached. The songs come once it can." && editor.waits && editor.songs.count == 50)
        await library.ask(vibe)
        #expect(vibe.told == ["Atlas picks the songs, and it can't be reached. They come once it can."])
    }

    /// The large line: it grows, keeps small letters small, takes no more than it may, and Enter sends it.
    @Test func theLargeLineIsTypedOn() async throws {
        let app = try await open(.vibe("")), vibe = try vibe(app), stage = Stage(app)
        try await Task.sleep(for: .milliseconds(500))
        func find(_ view: NSView) -> NSTextView? { (view as? NSTextView).flatMap { $0.isFieldEditor ? nil : $0 } ?? view.subviews.lazy.compactMap(find).first }
        let line = try #require(stage.window.contentView.flatMap(find)), high = line.frame.height
        #expect(stage.window.firstResponder === line, "It is ready to type.")
        line.insertText("Sad, slow, like Panchiko,\nfor a very long walk home through the rain after the last train", replacementRange: line.selectedRange())
        try await until("it to grow") { line.frame.height > high }
        #expect(vibe.typed == "Sad, slow, like Panchiko, for a very long walk home through the rain after the last train")
        #expect(line.frame.height.truncatingRemainder(dividingBy: high / 2) < 1, "Only whole lines.")
        line.insertText(String(repeating: "a", count: 500), replacementRange: line.selectedRange())
        #expect(vibe.typed.count == Vibe.letters)
        line.selectAll(nil)
        line.insertText("Driving at night", replacementRange: line.selectedRange())
        line.doCommand(by: #selector(NSResponder.insertNewline(_:)))
        try await until("the songs") { vibe.ones.count == 25 }
        #expect(vibe.words == "Driving at night" && vibe.typed == "Driving at night")
    }
}
#endif
