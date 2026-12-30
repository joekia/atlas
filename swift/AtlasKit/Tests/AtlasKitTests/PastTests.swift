import AppKit
import Testing
@testable import AtlasKit

/// You and the song that plays, and everything that was listened to (`docs/swift/screens.md`, sections 19 and 20).
@MainActor @Suite(.serialized) struct PastTests {
    let server = try! Server()
    let bench = Bench()

    private func signedIn(playing ids: [String] = ["s-1", "s-2", "s-5"]) async throws -> AppModel {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        let songs = try await bench.songs(ids)
        if !songs.isEmpty { #expect(await app.player.play(songs, at: 0)) }
        return app
    }

    @Test func theClockGoesByItsZone() {
        let all = Zone.changes(from: 1_704_067_200, to: 1_735_689_600, in: TimeZone(identifier: "Europe/Amsterdam")!)
        #expect(all.map(\.minutes) == [60, 120, 60])
        // One in the morning UTC, on the last Sundays of March and October 2024.
        #expect(all.map(\.from) == [1_704_067_200, 1_711_846_800, 1_729_990_800])
        #expect(Zone.changes(from: 1_704_067_200, to: 1_735_689_600, in: TimeZone(identifier: "Asia/Kolkata")!).map(\.minutes) == [330])
    }

    @Test func nothingIsAskedBeforeSomebodyLooks() async throws {
        let app = try await signedIn(), yours = app.yours
        try await Task.sleep(for: .milliseconds(200))
        #expect(yours.asks == 0 && yours.shown.song == nil)
        app.press(.yours)
        try await until("the numbers") { yours.shown.past != nil }
        let past = yours.shown.past!
        #expect(yours.shown.song?.id == "s-1" && yours.shown.line.isEmpty)
        #expect(past.times > 100 && past.first != nil && past.week != nil && past.bars.count > 10 && past.bars.contains(where: \.best))
        #expect(!past.next.isEmpty && past.next.allSatisfy { $0.times > 1 })
        // Back to the queue: it asks for nothing any more.
        app.press(.yours)
        let asks = yours.asks
        #expect(await app.player.ask("queue_jump", ["at": 1]))
        try await Task.sleep(for: .milliseconds(200))
        #expect(yours.asks == asks)
    }

    @Test func aSongThatWasNeverPlayedSaysSo() async throws {
        let app = try await signedIn(playing: ["s-5"])
        app.press(.yours)
        try await until("the answer") { app.yours.shown.past != nil }
        #expect(app.yours.shown.past?.times == 0 && app.yours.shown.past?.lately == nil && app.yours.shown.past?.bars.isEmpty == true)
    }

    @Test func withNothingPlayingItSaysWhatItIsFor() async throws {
        let app = try await signedIn(playing: [])
        app.press(.yours)
        #expect(app.yours.shown.line.hasPrefix("Play a song to see since when you know it"))
        #expect(app.yours.shown.song == nil && app.yours.asks == 0)
    }

    @Test func theSongsAfterItAreLinedUpAndPlayed() async throws {
        let app = try await signedIn(), yours = app.yours, player = app.player
        app.press(.yours)
        try await until("the songs after it") { yours.shown.past?.next.first?.id != nil }
        let next = yours.shown.past!.next[0].id!, asks = yours.asks
        await yours.lineUp(next, next: false)
        #expect(player.lineup.songs.last?.id == next && yours.did[next]?.words == "At the end of the queue.")
        await yours.lineUp(next, next: true)
        #expect(player.lineup.songs[1].id == next && yours.did[next]?.words == "Plays next.")
        #expect(yours.asks == asks)
        // Two presses are one song.
        async let one: Void = yours.play(next)
        async let two: Void = yours.play(next)
        _ = await (one, two)
        #expect(player.song?.id == next && player.lineup.songs.count == 6)
        try await until("that song's past") { yours.shown.song?.id == next && yours.shown.past != nil }
        #expect(yours.did.isEmpty)
        // Right after the rows changed nothing is pressed.
        let many = player.lineup.songs.count
        if let id = yours.shown.past?.next.first?.id { await yours.lineUp(id, next: false) }
        #expect(player.lineup.songs.count == many)
    }

    @Test func skippingAsksForTheFirstAndTheLast() async throws {
        let app = try await signedIn(playing: (0..<8).map { "s-\($0 + 1)" }.filter { $0 != "s-5" }), yours = app.yours
        app.press(.yours)
        try await until("the first") { yours.shown.past != nil }
        for at in 1...5 { #expect(await app.player.ask("queue_jump", ["at": .number(Double(at))])) }
        let last = app.player.song?.id
        try await until("the last") { yours.shown.song?.id == last && yours.shown.past != nil }
        #expect(yours.asks <= 7)
    }

    // MARK: History

    private func history(_ words: String = "", playing: [String] = []) async throws -> (AppModel, History) {
        let app = try await signedIn(playing: playing)
        app.library.go(.history(words))
        try await until("the page") { app.library.here?.isDrawn == true }
        guard case .history(let history)? = app.library.here?.content else { throw Because(why: "no history: \(app.library.said.words)") }
        return (app, history)
    }

    private func answer(_ history: History, _ what: String = "the answer", _ isSo: () -> Bool) async throws { try await until(what) { history.page != nil && isSo() } }

    @Test func allTimeComesFirst() async throws {
        let (app, history) = try await history(), page = history.page!
        #expect(app.library.here?.title == "History" && history.name.name == "All time" && history.name.days.hasPrefix("Since "))
        #expect(page.listens == page.all && page.listens > 5000 && page.artists > 10 && page.top.songs.count == 50 && page.before == nil)
        #expect(page.top.songs.contains { $0.id == nil } || page.top.artists.contains { $0.id == nil }, "some are not in the library")
        #expect(page.calendar.days.count >= 365 && page.calendar.shades.count == 3 && page.hours.count == 24 && page.week.count == 7)
        #expect(history.date == "" && !history.byHand)
    }

    @Test func keysWriteIntoTheField() async throws {
        let (app, history) = try await history(), library = app.library
        library.write("this year", in: history)
        try await answer(history) { history.page!.read.first?.kind == "date" }
        #expect(history.typed == "this year" && history.date == "this year" && library.here?.place == .history("this year"))
        #expect(!history.byHand, "only what was typed is said to be read")
        library.write("friday", "weekday", in: history)
        try await answer(history) { history.page!.read.count == 2 }
        #expect(history.typed == "this year friday")
        // Another date goes in the place of the first, and the same weekday once more goes.
        library.write("last 7 days", in: history)
        try await answer(history) { history.date == "last 7 days" }
        library.write("friday", "weekday", in: history)
        try await answer(history) { history.page!.read.count == 1 }
        #expect(history.typed == "last 7 days")
        library.empty(history)
        try await answer(history) { history.name.name == "All time" }
    }

    @Test func whatIsTypedIsRead() async throws {
        let (app, history) = try await history(), library = app.library, all = history.page!.listens
        history.typed = "mira last year at night"
        library.typed(history)
        try await answer(history) { history.page!.read.count == 2 }
        #expect(history.byHand && history.page!.listens < all && history.name.name == "mira, Last year, At night")
        #expect(history.page!.top.artists.first?.name == "Mira Vale")
        // One that was meant as a name is looked for as words.
        library.unread(history.page!.read[0], in: history)
        try await answer(history) { history.page!.read.count == 1 }
        #expect(history.typed == "mira \"last year\" at night" && history.page!.listens == 0)
        // A late answer never takes the place of a newer one.
        async let slow: Void = library.ask(history)
        library.empty(history)
        await slow
        try await answer(history) { history.page!.listens == all }
        #expect(history.words.isEmpty)
    }

    @Test func anotherYearLeavesWhatIsUnderIt() async throws {
        let (app, history) = try await history(), turn = history.turn, year = history.page!.calendar.year
        app.library.turn(history, to: year - 1)
        try await answer(history) { history.page!.calendar.year == year - 1 }
        #expect(history.turn == turn && history.page!.listens == history.page!.all && history.page!.calendar.today == nil)
    }

    @Test func sessionsComeAsOneGoesDown() async throws {
        let (app, history) = try await history(), first = history.sessions
        #expect(first.count == 12 && history.hasMore && first.allSatisfy { $0.found == $0.listens })
        await app.library.more(history)
        #expect(history.sessions.count == 24 && Set(history.sessions.map(\.at)).count == 24)
    }

    @Test func itPlaysAgain() async throws {
        let (app, history) = try await history(), player = app.player
        let songs = history.page!.top.songs.compactMap(\.id)
        await app.library.playMost(history, from: songs[3])
        try await until("the song") { player.song?.id == songs[3] }
        #expect(player.lineup.songs.count == songs.count && player.lineup.from?.name == "Most played, all time")
        let session = history.sessions.first { $0.songs.filter { $0.id != nil }.count > 2 }!
        let nth = session.songs.lastIndex { $0.id != nil }!
        await app.library.play(session, from: nth)
        try await until("the session") { player.lineup.from?.name == session.name && player.song?.id == session.songs[nth].id }
        #expect(QueuePlan.place(player.lineup.from) == .history(session.date))
    }

    /// Joey, Dec 30, 2026: "Give an option to add the song (Bookmark glyph)".
    @Test func aSongThatIsNotHereGoesOnTheWishlist() async throws {
        bench.engine.report(true)
        let (app, history) = try await history(), library = app.library
        let songs = history.sessions.flatMap(\.songs), missing = songs.compactMap(\.missing)
        #expect(missing.count == songs.count { $0.id == nil } && missing.contains { $0.of?.isEmpty == false }, "the album goes along")
        // The pretend server has other songs by some of these names in a playlist.
        let one = try #require(missing.first { ["Half Light", "Weathervane", "Anchor", "Untitled"].contains($0.title) })
        let others = missing.filter { $0.names != one.names }
        #expect(await library.askWanted(missing) && library.place(of: one) == nil)
        await library.want(one, source: "stats")
        let place = try #require(library.place(of: one))
        // Another start knows nothing of it, and learns it for all of them with one question.
        let again = AppModel(engine: bench.engine).library
        #expect(again.place(of: one) == nil)
        #expect(await again.askWanted(missing) && again.place(of: one) == place && others.allSatisfy { again.place(of: $0) == nil })
        await again.want(one, source: "stats")
        #expect(again.place(of: one) == nil)
        #expect(await library.askWanted(missing) && library.place(of: one) == nil)
    }

    @Test func comingBackItIsAsItWas() async throws {
        let (app, history) = try await history("this year"), library = app.library
        library.write("last year", in: history)
        try await answer(history) { history.date == "last year" }
        library.go(.library)
        try await until("the library") { library.here?.place == .library && library.here?.isDrawn == true }
        library.back()
        guard case .history(let same)? = library.here?.content else { throw Because(why: "no history") }
        #expect(same === history && history.typed == "last year")
    }

    /// Its key goes to all of it, whatever was looked for there before, and no two pages change each other.
    @Test func itsKeyGoesToAllOfIt() async throws {
        let (app, first) = try await history(), library = app.library
        library.go(.library)
        try await until("the library") { library.here?.place == .library && library.here?.isDrawn == true }
        library.go(.history())
        guard case .history(let second)? = library.here?.content else { throw Because(why: "it is not there with the press") }
        #expect(second !== first && second.page?.listens == first.page?.listens && !second.sessions.isEmpty)
        await library.refreshed()
        library.write("this year", in: second)
        try await answer(second) { second.date == "this year" }
        #expect(first.words.isEmpty)
        library.go(.history())
        try await until("all of it") { library.here?.place == .history("") && library.here?.isDrawn == true }
        guard case .history(let third)? = library.here?.content else { throw Because(why: "no history") }
        #expect(third !== second && third.words.isEmpty && third.typed.isEmpty)
        library.back()
        #expect(library.here?.place == .history("this year"))
    }

    @Test func daysHaveTheirNames() {
        #expect(Days.typed(0, of: 2026) == "jan 1 2026" && Days.short(364, of: 2026) == "Dec 31" && Days.short(59, of: 2024) == "Feb 29" && Days.short(59, of: 2025) == "Mar 1")
        let read = [PastPage.Read(kind: "date", label: "", lead: 5, from: 8, to: 12), PastPage.Read(kind: "time", label: "", lead: 13, from: 13, to: 21)]
        #expect(History.words("mira in 2019 at night", without: read) == "mira  ")
        #expect(History.words("mira in 2019 at night", read, with: "2020", "date") == "mira at night 2020")
        #expect(History.words("mira in 2019 at night", read, with: "at night", "time") == "mira in 2019")
        #expect(History.quoted("夜 2019", .init(kind: "date", label: "", lead: 2, from: 2, to: 6)) == "夜 \"2019\"")
    }

    @Test func newListensComeInByThemselves() async throws {
        // Having Atlas look is a wish to it, and those are off until the app is tried as a player.
        bench.engine.report(true)
        let app = try await signedIn(playing: ["s-5"]), past = app.past
        app.press(.yours)
        try await until("the answer") { app.yours.shown.past != nil }
        var came = 0
        let old = past.came
        past.came = { came += 1; old() }
        await past.look(after: .zero)
        #expect(came == 0 && app.yours.shown.past?.times == 0)
        // The pretend Navidrome is told of a listen, as a player would.
        _ = try await URLSession.shared.data(from: URL(string: "\(server.address)/rest/scrobble?id=s-5&submission=true")!)
        await past.look()
        #expect(came == 0, "not so soon after the last time")
        await past.look(after: .zero)
        #expect(came == 1)
        try await until("the new number") { app.yours.shown.past?.times == 1 }
        #expect(app.yours.shown.past?.first == "Today")
    }
}
