import Foundation
import Testing
@testable import AtlasKit

/// What was played on today's date in other years (`Past/ThisDay.swift`). The pretend server has five such years, newest first:
/// mostly one artist, several, none that is here, an album, and one song three times (`shared/examples/parts/heard.rs`).
@MainActor @Suite(.serialized) struct ThisDayTests {
    let bench = Bench()

    private func open(_ server: Server, connected: Bool = true) async throws -> (AppModel, ThisDayModel) {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        return (app, app.library.thisDay)
    }

    private func onExplore(_ server: Server) async throws -> (AppModel, ThisDayModel) {
        let (app, thisDay) = try await open(server)
        try await show(.explore, app)
        try await until("the years") { thisDay.isShown }
        return (app, thisDay)
    }

    @Test func aRowForEachYear() async throws {
        let server = try Server(), (app, thisDay) = try await onExplore(server), all = thisDay.told!.years, year = Calendar.current.component(.year, from: .now)
        #expect(all.map(\.year) == (1...5).map { year - $0 } && thisDay.told?.behind == false)
        #expect(thisDay.years.count == 3 && thisDay.folded == 2)
        #expect(all[0].mostly && all[0].names.hasPrefix("Mostly ") && all[0].more.isEmpty && all[0].here == all[0].listens - 2)
        #expect(all[0].much == ["\(all[0].listens) listens", "\(all[0].here) in your library"])
        #expect(!all[1].mostly && all[1].who.count == 3 && all[1].more == " and \(all[1].others) more" && all[1].much == ["5 listens"] && all[1].covers.count == 4)
        #expect(all[2].here == 0 && all[2].much == ["3 listens", "none in your library"] && all[2].covers.isEmpty)
        #expect(all[4].listens == 3 && all[4].who.count == 1 && !all[4].mostly, "one song three times is three listens")
        thisDay.unfold()
        #expect(thisDay.years.count == 5 && thisDay.folded == 0 && !thisDay.mayPress, "a second press on More plays nothing")
        // History has the same day under that date.
        try await show(.history(all[0].date), app)
        guard case .history(let history)? = app.library.here?.content else { return #expect(Bool(false), "a history") }
        #expect(history.page?.listens == all[0].listens)
    }

    @Test func aDayPlaysInItsOrder() async throws {
        let server = try Server(), (app, thisDay) = try await onExplore(server), all = thisDay.told!.years, player = app.player
        async let one: Void = thisDay.press(.play, all[0])
        async let two: Void = thisDay.press(.play, all[0])
        _ = await (one, two)
        let songs = player.lineup.songs
        #expect(songs.count == all[0].here && player.lineup.at == 0 && songs.prefix(songs.count / 2).map(\.id) == songs.suffix(songs.count / 2).map(\.id))
        #expect(player.lineup.from?.kind == "history" && player.lineup.from?.id == all[0].date && player.lineup.from?.name == all[0].name)
        #expect(thisDay.did.isEmpty)
        await thisDay.press(.next, all[1])
        #expect(player.lineup.songs.count == songs.count + 5 && player.lineup.songs[6].id == songs[1].id && thisDay.did[all[1].day]?.words == "Plays next.")
        await thisDay.press(.last, all[1])
        #expect(player.lineup.songs.count == songs.count + 10 && thisDay.did[all[1].day]?.words == "At the end of the queue.")
        // The same key right after it is the same press.
        await thisDay.press(.last, all[1])
        #expect(player.lineup.songs.count == songs.count + 10)
        // Nothing of that day is here.
        await thisDay.press(.play, all[2])
        #expect(player.lineup.songs.count == songs.count + 10)
    }

    @Test func whatWasPressedLastPlays() async throws {
        let server = try Server(waits: 120), (app, thisDay) = try await onExplore(server), all = thisDay.told!.years, player = app.player
        // The first has ten songs of an album to ask for, the last one song.
        async let first: Void = thisDay.press(.play, all[1])
        try await Task.sleep(for: .milliseconds(20))
        await thisDay.press(.play, all[4])
        await first
        #expect(player.lineup.songs.count == 3 && Set(player.lineup.songs.map(\.id)).count == 1)
        // A song that is pressed while a day is on its way.
        try await Task.sleep(for: .milliseconds(600))
        let song = try await bench.song("s-2")
        async let day: Void = thisDay.press(.play, all[3])
        try await Task.sleep(for: .milliseconds(20))
        #expect(await player.play([song], at: 0))
        await day
        #expect(player.lineup.songs.map(\.id) == ["s-2"])
        // Another key in the same row is another wish, and only that one counts.
        try await Task.sleep(for: .milliseconds(600))
        async let plays: Void = thisDay.press(.play, all[1])
        try await Task.sleep(for: .milliseconds(20))
        await thisDay.press(.last, all[1])
        await plays
        // (Behind a song alone the queue goes on by itself.)
        #expect(player.song?.id == "s-2" && player.lineup.songs.suffix(5).map(\.id) == ["s-10-0", "s-12-0", "s-14-0", "s-16-0", "s-18-0"])
    }

    @Test func aDateWithNothingHasNoCard() async throws {
        let server = try Server(thisDay: false), (app, thisDay) = try await open(server)
        try await show(.explore, app)
        try await until("the answer") { thisDay.isToday }
        #expect(!thisDay.isShown && thisDay.years.isEmpty && app.library.here?.thisDayIsLast == true)
        await app.library.showThisDay()
        #expect(app.library.said.words == "You played nothing on \(ThisDay.name(of: .now)) in other years. On a day that has something, it stands here." && !app.library.said.wrong)
    }

    @Test func oneThatComesLateStandsAtTheEnd() async throws {
        let server = try Server(), (app, thisDay) = try await onExplore(server), library = app.library
        // It is not known when Explore is drawn, and comes after.
        thisDay.forget()
        library.go(.albums("newest"))
        library.stale { $0 == .explore }
        library.go(.explore)
        let page = try #require(library.here)
        #expect(page.thisDayIsLast)
        try await until("the years") { thisDay.isShown && page.isDrawn }
        library.go(.albums("newest"))
        library.back()
        #expect(library.here === page && !page.thisDayIsLast, "nobody saw the page, so it goes to its own place")
    }

    @Test func showMeWaitsForIt() async throws {
        let server = try Server(), (app, thisDay) = try await open(server)
        #expect(NewRelease.all.contains { $0.go == "thisday" && $0.drawing == "thisday" })
        await app.library.showThisDay()
        #expect(app.library.here?.place == .explore && app.library.here?.thisDayIsLast == false && thisDay.isShown && app.library.said.words.isEmpty)
    }

    @Test func anotherDayComesAtMidnight() async throws {
        let server = try Server(), (app, thisDay) = try await onExplore(server), library = app.library, page = try #require(library.here)
        library.go(.mix)
        try await until("the mix") { library.here?.place == .mix && library.here?.isDrawn == true }
        thisDay.clock = { .now + 86_400 }
        #expect(!thisDay.isShown && thisDay.told?.years.isEmpty == false)
        library.dayTurned()
        #expect(page.isStale)
        try await until("the mix of the new day") { library.here?.day == library.today }
        // Yesterday's is not shown first, and goes once the new day's is there.
        library.back()
        #expect(thisDay.isOld)
        try await until("the new day") { page.day == library.today && thisDay.isToday }
        #expect(thisDay.years.isEmpty && !thisDay.isOld)
        // On show, it turns by itself.
        thisDay.clock = { .now }
        library.dayTurned()
        try await until("the day before") { thisDay.isShown && page.day == library.today }
    }

    /// Explore was left under the mix's page overnight: the new day's card stands where the old one stood.
    @Test func itKeepsItsPlaceOverMidnight() async throws {
        let server = try Server(), (app, thisDay) = try await onExplore(server), library = app.library, page = try #require(library.here)
        page.thisDayIsLast = false
        library.go(.mix)
        try await until("the mix") { library.here?.place == .mix && library.here?.isDrawn == true }
        thisDay.clock = { Calendar.current.date(byAdding: .year, value: 1, to: .now)! }
        library.dayTurned()
        library.back()
        #expect(thisDay.isOld && !page.thisDayIsLast)
        try await until("the new day") { page.day == library.today && thisDay.isShown }
        #expect(!page.thisDayIsLast)
    }

    @Test func withoutAConnectionOnlyWhatIsHerePlays() async throws {
        let server = try Server(), (app, thisDay) = try await onExplore(server), one = thisDay.told!.years[1]
        thisDay.isUp = { false }
        await thisDay.press(.play, one)
        #expect(app.player.lineup.songs.isEmpty && thisDay.did[one.day] == .init(words: "These songs need a connection."))
        // The numbers come out of what is kept.
        server.stop()
        #expect(await thisDay.ask(anew: true) == "" && thisDay.isShown)
    }

    @Test func nobodySeesTheDaysOfWhoSignedOut() async throws {
        let server = try Server(waits: 100), (_, thisDay) = try await onExplore(server)
        async let late = thisDay.ask(anew: true)
        try await Task.sleep(for: .milliseconds(10))
        thisDay.forget()
        _ = await late
        #expect(thisDay.told == nil)
    }
}
