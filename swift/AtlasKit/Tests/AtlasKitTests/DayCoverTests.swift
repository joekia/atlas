import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// The covers of Daily mix and On this day (`Look/DayCover.swift`), and where they stand.
@MainActor @Suite(.serialized) struct DayCoverTests {
    let bench = Bench()

    private func open() async throws -> AppModel {
        let server = try Server()
        kept.server = server
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        return app
    }
    private final class Kept { var server: Server? }
    private let kept = Kept()

    @Test func theDots() async throws {
        let app = try await open()
        try await show(.explore, app)
        let mix = try #require(app.library.mixOfDay), dial = mix.dial
        // The first albums of the mix, each once, and never more than the icon has dots.
        var albums: [String] = []
        for song in mix.mix { if let album = song.album_id, !albums.contains(album) { albums.append(album) } }
        #expect(dial.dots.count == min(11, albums.count) && dial.stops.count == dial.dots.count && dial.dots.first?.words == "01 / \(dial.dots.count)")
        #expect(mix.dots?.map(\.album) == albums.prefix(11).map(Optional.some))
        try await until("the years") { app.library.thisDay.isShown }
        let told = try #require(app.library.thisDay.told), years = told.dial, year = Calendar.current.component(.year, from: .now)
        // Every year up to the last one. Those with nothing are hollow, and the pointer passes them and one that is not in the library.
        #expect(years.dots.last?.words == String(year - 1) && years.dots.map { Int($0.words)! } == Array(Int(years.dots[0].words)!...year - 1))
        #expect(years.dots.filter(\.isFull).map(\.words) == told.years.map { String($0.year) }.reversed())
        #expect(years.stops.map { years.dots[$0].words } == told.years.filter { !$0.covers.isEmpty }.map { String($0.year) }.reversed() && years.stops.count == 4)
        #expect(told.facts.last == "5 years")
    }

    /// The dates of the cover, where a dot stands, and one dot alone.
    @Test func theMeasures() {
        let dial = DayDial(title: "", day: "2027-01-02", dots: (0..<11).map { .init(cover: "c\($0)") })
        #expect(dial.date == "2 JAN" && ThisDay.short("2027-01-02") == "2 Jan")
        #expect(dial.angle(0) == 214 && dial.angle(10) == -34 && dial.wide == 56)
        let one = DayDial(title: "", day: "2027-01-02", dots: [.init(cover: "c")])
        #expect(abs(one.place(0).x - 440) < 0.01 && one.place(0).y < DayDial.middle.y)
        #expect(DayDial(title: "", day: "", dots: Array(repeating: .init(cover: "c"), count: 30)).wide < 24)
        #expect(DayDial(title: "", day: "2027-01-02", dots: [.init(cover: nil), .init(cover: "", isFull: false)]).stops.isEmpty)
    }

    @Test func thePageHasEachSongOnce() async throws {
        let app = try await open(), thisDay = app.library.thisDay
        try await show(.thisDay, app)
        try await until("the songs") { thisDay.isAll }
        let years = thisDay.told!.years
        for one in years {
            let ids = thisDay.songs[one.day]!.map(\.id)
            #expect(Set(ids).count == ids.count && ids.count == one.songs)
        }
        #expect(thisDay.songs[years[4].day]?.count == 1, "one song three times stands there once")
        #expect(app.library.here?.songs.map(\.id) == thisDay.allSongs.map(\.id))
        // Played from there, the queue says so and leads back.
        #expect(await app.player.play(thisDay.allSongs, at: 1, from: thisDay.from))
        #expect(app.player.lineup.from?.kind == "thisday" && QueuePlan.place(app.player.lineup.from) == .thisDay && DayStamp.at(app.player.lineup) != nil)
        // The key of a year plays that day as it was heard.
        try await Task.sleep(for: .milliseconds(600))
        await thisDay.press(.play, years[4])
        #expect(app.player.lineup.songs.count == 3 && DayStamp.at(app.player.lineup) == nil)
    }

    @Test func aDateWithNothing() async throws {
        let server = try Server(thisDay: false)
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        try await show(.thisDay, app)
        #expect(!app.library.thisDay.isShown && app.library.said.words.hasPrefix("You played nothing on"))
        try await show(.playlists, app)
        try await until("the mix") { app.library.mixOfDay != nil }
    }

    /// How far the pointer of the small one is.
    @Test func theStamp() {
        func song(_ id: String, auto: Bool? = nil, added: Bool? = nil) -> Song { var one = Song(id: id, title: id); (one.auto, one.added) = (auto, added); return one }
        var lineup = Lineup()
        (lineup.songs, lineup.from, lineup.at) = ((0..<30).map { song("s\($0)") }, .init(kind: "mix"), 0)
        #expect(DayStamp.at(lineup) == 0)
        lineup.at = 29
        #expect(DayStamp.at(lineup) == 10)
        lineup.songs.insert(song("mine", added: true), at: 15)
        lineup.at = 15
        #expect(DayStamp.at(lineup) == nil && DayStamp.far(lineup) == 5)
        lineup.at = 16
        #expect(DayStamp.at(lineup) == 5)
        lineup.from = .init(kind: "album", id: "al-1")
        #expect(DayStamp.at(lineup) == nil)
    }

    /// Where less motion is asked for, or nobody can see it, it stands still. Otherwise it goes on to the next dot.
    @Test(.mouse) func itMovesOnlyWhereItMay() async throws {
        let was = MovingFilm.movesCovered
        MovingFilm.movesCovered = true
        defer { MovingFilm.movesCovered = was }
        let app = try await open()
        try await show(.mix, app)
        var dial = try #require(app.library.mixOfDay?.dial)
        (dial.rests, dial.moves) = (0.1, 0.1)
        let view = TurningView(app.covers), stage = Stage(view, size: CGSize(width: 300, height: 300))
        view.shows(dial, goes: false)
        try await Task.sleep(for: .milliseconds(600))
        #expect(view.at == 0)
        view.shows(dial, goes: true)
        try await until("the next") { view.at == 2 }
        view.shows(dial, goes: false)
        try await Task.sleep(for: .milliseconds(300))
        let at = view.at
        try await Task.sleep(for: .milliseconds(500))
        #expect(view.at == at)
        // Round once, and at the first again.
        view.shows(dial, goes: true)
        try await until("the first again") { view.at == 0 }
        dial.standsOnLast = true
        view.shows(dial, goes: false)
        #expect(view.at == dial.stops.last)
        _ = stage
    }

    /// Each step of a move, to be looked at side by side: `day-way-mix` and `day-way-thisday`.
    @Test(.mouse, .enabled(if: ProcessInfo.processInfo.environment["ATLAS_WAY"] != nil)) func theWay() async throws {
        let was = MovingFilm.movesCovered
        MovingFilm.movesCovered = true
        defer { MovingFilm.movesCovered = was }
        let app = try await open()
        for (name, place) in [("mix", Place.mix), ("thisday", .thisDay)] {
            app.library.go(place)
            try await until("the page") { app.library.here?.place == place && app.library.here?.isDrawn == true }
            let dial = try #require(place == .mix ? app.library.mixOfDay?.dial : app.library.thisDay.told?.dial)
            let stage = Stage(NSHostingView(rootView: ScrollView { DayCover(app: app, dial: dial) }.frame(width: 300, height: 300).background(.black)), size: CGSize(width: 300, height: 300))
            let start = ContinuousClock.now
            var many = 0
            while ContinuousClock.now - start < .seconds(5) {
                if many < 60 { try stage.keep("day-way-\(name)-\(String(format: "%02d", many))") }
                many += 1
                try await Task.sleep(for: .milliseconds(80))
            }
        }
    }

    @Test(.mouse) func pictures() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        for (name, place) in [("lists", Place.playlists), ("explore", .explore), ("mix", .mix), ("thisday", .thisDay)] {
            app.library.go(place)
            try await until("the page") { app.library.here?.place == place && app.library.here?.isDrawn == true }
            try await Task.sleep(for: .milliseconds(1100))
            try stage.keep("day-\(name)")
        }
        try await until("the songs") { app.library.thisDay.isAll }
        #expect(await app.player.play(app.library.thisDay.allSongs, at: 9, from: app.library.thisDay.from))
        if !app.sideIsOpen { app.press(.queue) }
        for step in 0..<6 {
            try await Task.sleep(for: .milliseconds(350))
            try stage.keep("day-turn-\(step)")
        }
    }
}
