#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// The app as an iPhone has it: as narrow, with the clock at the top and the line to swipe at the foot.
@MainActor @Suite(.serialized)
struct SmallTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 15, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func open() async throws -> (AppModel, Stage) {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), view = NSHostingView(rootView: RootView(app: app, edges: EdgeInsets(top: 62, leading: 0, bottom: 34, trailing: 0)))
        view.sizingOptions = []
        let stage = Stage(view, size: CGSize(width: 402, height: 874))
        (app.tabLook, app.isDressed) = (.both, true)
        app.news.keeps = { _ in }
        await app.start()
        var songs: [Song] = []
        for id in ["s-1", "s-2", "s-5"] { songs.append(try await bench.engine.ask("song", ["id": .text(id)])) }
        #expect(await app.player.play(songs, at: 0))
        try await until("the sound") { app.player.shown.moves }
        return (app, stage)
    }

    @Test func everyPageHasRoom() async throws {
        let (app, stage) = try await open()
        let places: [(String, Place)] = [("explore", .explore), ("library", .library), ("albums", .albums("newest")), ("songs", .songs("title")), ("artists", .artists), ("album", .album("al-1")), ("artist", .artist("ar-1")), ("playlists", .playlists), ("list", .playlist("p-2")), ("favorites", .favorites), ("inbox", .inbox), ("history", .history())]
        for (name, place) in places {
            app.library.go(place)
            try await until(name) { app.library.here?.place == place && app.library.here?.isDrawn == true }
            try await Task.sleep(for: .milliseconds(900))
            try stage.keep("small-\(name)")
        }
        app.openSettings()
        try await Task.sleep(for: .milliseconds(500))
        try stage.keep("small-settings")
    }

    /// The cover first. Each of the four keys puts its own in the place of the cover, and gives it back.
    @Test func nowPlayingHasOneThingAtATime() async throws {
        let (app, stage) = try await open()
        app.library.go(.library)
        try await until("the page") { app.library.here?.content != nil }
        app.openNow()
        #expect(app.smallSide == nil)
        app.player.jump(to: 21)
        try await until("the words") { app.lyrics.words != nil && app.player.at > 21 }
        try await Task.sleep(for: .milliseconds(1500))
        try stage.keep("small-now")
        for side in [Side.lyrics, .queue, .credits, .yours] {
            app.pressSmall(side)
            #expect(app.smallSide == side && app.side == side && app.nowIsOpen)
            try await Task.sleep(for: .milliseconds(900))
            try stage.keep("small-now-\(side.rawValue)")
        }
        app.pressSmall(.yours)
        #expect(app.smallSide == nil)
        // The credits come from the song's menu, and go again by it.
        // Only an iPhone says by itself that it is small.
        app.isSmall = true
        #expect(app.creditsWords == "Song credits")
        app.pressCredits()
        #expect(app.smallSide == .credits && app.creditsWords == "Close Song credits")
        app.pressCredits()
        #expect(app.smallSide == nil)
        app.isSmall = false
        app.back()
        #expect(!app.nowIsOpen && app.library.here?.place == .library)
        stage.settle()
    }

    /// Back leaves the search: only that while nothing was found, and what was found together with it. A touch beside it leaves what was found.
    @Test func theSearchIsLeftInOnePress() async throws {
        let (app, stage) = try await open()
        app.library.go(.library)
        try await until("the page") { app.library.here?.content != nil }
        app.library.go(.albums("newest"))
        try await until("the albums") { app.library.here?.place == .albums("newest") && app.library.here?.isDrawn == true }
        app.searchIsTyped = true
        app.library.typed = "b"
        app.back()
        #expect(!app.searchIsTyped && app.library.typed.isEmpty && app.library.here?.place == .albums("newest"), "only the search is left")
        try await Task.sleep(for: .milliseconds(600))
        #expect(app.library.here?.place == .albums("newest"), "and nothing is searched for afterwards")

        app.searchIsTyped = true
        app.library.typed = "boats"
        try await until("what was found") { app.resultsAreOn && app.library.here?.isDrawn == true }
        app.endSearch()
        #expect(!app.searchIsTyped && app.resultsAreOn && app.library.typed == "boats")
        app.searchIsTyped = true
        app.back()
        #expect(!app.searchIsTyped && !app.resultsAreOn && app.library.typed.isEmpty && app.library.here?.place == .albums("newest"))
        // Without the search, Back is what it was.
        app.back()
        #expect(app.library.here?.place == .library)
        stage.settle()
    }

    /// What lies over the queue is pressed with the queue open too: the soft cover in its card is larger than the card, and once
    /// took the presses all round. And a pull down on the cover shuts the page, and is no press on the cover.
    @Test(.mouse) func pressesAndPullsGoWhereTheyAreMeant() async throws {
        let (app, stage) = try await open(), window = stage.window
        func send(_ type: NSEvent.EventType, _ x: Double, _ y: Double) throws {
            window.sendEvent(try #require(NSEvent.mouseEvent(with: type, location: CGPoint(x: x, y: 874 - y), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)))
        }
        app.library.go(.library)
        try await until("the page") { app.library.here?.content != nil }
        app.openNow()
        app.pressSmall(.queue)
        try await Task.sleep(for: .milliseconds(800))
        stage.settle()
        try send(.leftMouseDown, 200, 134)
        try send(.leftMouseUp, 200, 134)
        try await until("the cover") { app.smallSide == nil }
        try await Task.sleep(for: .milliseconds(500))
        stage.settle()
        try send(.leftMouseDown, 200, 280)
        for y in stride(from: 300.0, through: 480, by: 20) {
            try send(.leftMouseDragged, 200, y)
            try await Task.sleep(for: .milliseconds(16))
        }
        try send(.leftMouseUp, 200, 480)
        try await until("the page again") { !app.nowIsOpen }
        try await Task.sleep(for: .milliseconds(300))
        #expect(app.library.here?.place == .library, "The cover was not pressed.")
    }

    /// Now playing goes with the finger, and the page is there under it. Thrown or pulled far it goes, else it is back.
    @Test func nowPlayingIsPulledDownAndUp() async throws {
        let (app, stage) = try await open()
        app.library.go(.library)
        try await until("the page") { app.library.here?.content != nil }
        app.isSmall = true
        app.openNow()
        #expect(app.nowIsOpen && !app.nowCovers, "The page is seen until it is up.")
        try await until("it is up") { app.nowCovers && app.sheet.far == 0 }
        app.pullNow(200, of: 800)
        #expect(app.sheet.far == 0.25 && !app.nowCovers)
        try await Task.sleep(for: .milliseconds(400))
        try stage.keep("small-now-pulled")
        app.letNowGo(200, bound: 210, of: 800)
        try await until("it is back") { app.nowCovers && app.sheet.far == 0 }
        #expect(app.nowIsOpen)
        app.pullNow(100, of: 800)
        app.letNowGo(100, bound: 600, of: 800)
        try await until("it was thrown down") { !app.nowIsOpen && !app.sheet.moves }
        app.pullNow(-300, of: 800)
        #expect(app.nowIsOpen && app.sheet.far == 0.625)
        app.letNowGo(-300, bound: -320, of: 800)
        try await until("it was pulled up") { app.nowCovers }
        // What is pressed while it goes counts.
        app.closeNow()
        app.openNow()
        try await until("up after all") { app.nowCovers && app.sheet.far == 0 }
        app.library.go(.playlists)
        try await until("the other page") { !app.nowIsOpen && app.library.here?.place == .playlists }
        stage.settle()
    }
}
#endif
