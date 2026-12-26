#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// The Settings, the Log, the Roadmap and the screen after an update, in a window that nobody sees
/// (`tools/pages/settings-steps.js`, `news-steps.js`).
@MainActor @Suite(.serialized)
struct SettingsTests {
    let server = try! Server()
    let bench = Bench()
    private static let two = [NewRelease(release: 3, date: "2027-01-08", name: "Playlists with a memory", line: "Kept.", where: "There.", go: "playlists", drawing: "yours", fixed: ["One thing"]),
                              NewRelease(release: 2, date: "2027-01-01", name: "On this day", line: "Again.", where: "On Explore.", go: "explore", drawing: "yours", fixed: [])]

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            guard Date.now.timeIntervalSince(began) < within else { throw Because(why: "\(what) did not come") }
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func open(plays: Bool = false) async throws -> (AppModel, Stage) {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        (app.tabLook, app.tabsLeave, app.library.trays.showsBadge) = (.both, true, true)
        app.news.keeps = { _ in }
        app.news.times.looks = 0.05
        await app.start()
        let song: Song = try await bench.engine.ask("song", ["id": "s-1"])
        #expect(await app.player.play([song], at: 0))
        if !plays {
            app.player.press("play")
            try await until("the pause") { !app.player.shown.goes }
        }
        app.library.go(.explore)
        try await until("the page") { app.library.here?.content != nil }
        return (app, stage)
    }
    private func press(_ app: AppModel, _ code: UInt16, _ letters: String = "", _ flags: NSEvent.ModifierFlags = []) -> Bool {
        KeyWatch.took(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: letters, charactersIgnoringModifiers: letters, isARepeat: false, keyCode: code)!, app)
    }

    /// The words are today's own: its files are read, not remembered.
    @Test func theWordsAreTodays() throws {
        for file in ["changes.js", "news.js"] {
            let mine = try #require(Bundle.module.url(forResource: file, withExtension: nil, subdirectory: "Words"))
            #expect(try Data(contentsOf: mine) == Data(contentsOf: SameTests.pages.appending(path: file)), "Copy app/ui/\(file) into Resources/Words.")
        }
        #expect(Change.all.count > 20 && Change.all[0].update >= 67 && !NewRelease.all.isEmpty)
        let app = AppModel(engine: bench.engine)
        let settings = try String(contentsOf: SameTests.pages.appending(path: "settings.js"), encoding: .utf8), rows = app.allSettings.flatMap(\.rows)
        #expect(rows.count == settings.components(separatedBy: "{ id: \"").count - 1)
        for part in app.allSettings { #expect(settings.contains("{ name: \"\(part.name)\", rows: [")) }
        for row in rows {
            #expect(settings.contains("{ id: \"\(row.id)\", name: \"\(row.name)\""), "\(row.name)")
            #expect(settings.contains("words: \"\(row.words)\""), "\(row.name)")
            #expect(row.id == "sound-out" || settings.contains("\"\(row.what())\""), "\(row.name)")
        }
        #expect(Set(rows.map(\.name)).count == rows.count)
        let road = try String(contentsOf: SameTests.pages.appending(path: "roadmap.js"), encoding: .utf8)
        #expect(RoadmapView.ideas.count == road.components(separatedBy: "{ release: ").count - 1)
        for idea in RoadmapView.ideas { #expect(road.contains("release: \(idea.release), name: \"\(idea.name)\"") && road.contains("\"\(idea.what)\""), "\(idea.name)") }
        for one in RoadmapView.later { for words in [one.name, one.what] + one.ideas + [one.needs].compactMap(\.self) { #expect(road.contains("\"\(words)\""), "\(words)") } }
    }

    @Test func theySearchAndSet() async throws {
        let (app, stage) = try await open(), settings = app.settings
        app.openSettings()
        #expect(settings.tab == .settings && app.canGoBack && !app.mapIsOn)
        try await until("the sound") { !settings.sound.said.isEmpty && !settings.sound.wrong }
        func found(_ words: String) -> [String] {
            settings.type(words)
            return app.allSettings.flatMap { part in part.rows.filter { $0.fits(settings.wanted, in: part.name) }.map(\.name) }
        }
        for (words, name) in [("crossfade", "Mix songs into each other"), ("romaji", "How they sound"), ("speakers", "Plays through"), ("screensaver", "Comes by itself"), ("TOKEN", "GitHub key"), ("bpm list", "Songs show"), ("sample rate", "Mix songs into each other")] {
            #expect(found(words).contains(name), "\(words)")
        }
        #expect(found("undertow").isEmpty && found("(*[").isEmpty && found("logo") == ["The artist's logo"] && found("translation") == ["In English"])
        // Esc empties the words first, then leaves the Settings.
        #expect(press(app, 53) && settings.isOpen && settings.typed.isEmpty)
        let keep = try #require(app.allSettings[0].rows.first), was = app.queue.autoplay.on
        guard case .on(_, let set) = keep.kind else { return #expect(Bool(false)) }
        set(!was)
        try await until("the queue to have it") { app.queue.autoplay.on == !was }
        set(was)
        try await until("it back") { app.queue.autoplay.on == was }
        settings.turn(to: .log)
        #expect(app.record.words.contains("sound out"))
        settings.type("logo")
        #expect(settings.tab == .settings, "A search from the Log leads to the settings.")
        #expect(press(app, 53) && press(app, 53) && !settings.isOpen && app.library.here?.place == .explore)
        // Now playing and the Settings make way for each other, and so do the tabs.
        app.openNow()
        app.openSettings()
        #expect(settings.isOpen && !app.nowIsOpen)
        app.openNow()
        #expect(!settings.isOpen && app.nowIsOpen)
        app.openSettings()
        app.library.go(.favorites)
        #expect(!settings.isOpen && !app.nowIsOpen)
        stage.settle()
    }

    /// What the engine and the parts of the app write down stands in the Log, each song under a line of its own.
    @Test func theLogHasWhatHappened() async throws {
        let (app, stage) = try await open(plays: true)
        try await until("the song") { app.record.words.contains("---- song") }
        app.room.note("called")
try await until("the note") { app.record.words.contains("across the room: called") }
        for at in 0..<500 { app.record.note("line \(at)") }
        try await until("the last line") { app.record.words.contains("line 499") }
        #expect(app.record.lines.count <= Record.most)
        stage.settle()
    }

    @Test func aReleaseOpensByItselfWhenNobodyMinds() async throws {
        let (app, stage) = try await open(), news = app.news
        var kept: [Int] = []
        news.keeps = { kept.append($0) }
        (news.all, news.seen) = (Self.two, 1)
        var minds = true
        news.mayOpen = { !minds }
        news.begins()
        try await Task.sleep(for: .milliseconds(400))
        #expect(!news.isOpen)
        minds = false
        try await until("the release") { news.isOpen }
        #expect(news.leaves.map(\.release.release) == [3, 2] && news.at == 0 && kept == [3] && !news.isWaiting)
        // Its keys: on, not past the end, back, and none reach what is under it.
        #expect(press(app, 124) && news.at == 1)
        #expect(press(app, 124) && news.at == 1 && news.isOpen)
        #expect(press(app, 123) && news.at == 0)
        #expect(press(app, 3, "f") && !app.room.wanted && news.isOpen)
        #expect(press(app, 49, " ") && news.isOpen)
        try await until("the music") { app.player.shown.goes }
        #expect(press(app, 36, "\r") && news.at == 1 && press(app, 36, "\r") && !news.isOpen)
        // Again from the list, over a song too. Seen by now, it comes alone.
        news.open(release: 3)
        try await until("it again") { news.isOpen }
        #expect(news.leaves.count == 1 && press(app, 53) && !news.isOpen && app.library.here?.place == .explore)
        news.open(release: 3)
        try await until("it once more") { news.isOpen }
        news.show(news.leaves[0].release)
        #expect(!news.isOpen && app.library.here?.place == .playlists)
        stage.settle()
    }

    @Test func whileASongPlaysOnlyTheBarSaysSo() async throws {
        let (app, stage) = try await open(plays: true), news = app.news
        (news.all, news.seen, news.times.said) = (Self.two, nil, 1)
        news.barIsSeen = { true }
        news.mayOpen = { false }
        news.begins()
        try await until("the line") { news.says?.release == 3 }
        #expect(!news.isOpen && news.isWaiting && news.seen == 2, "The first time, only the newest is new, and it is not seen yet.")
        try await until("the line to go") { news.says == nil }
        #expect(news.isWaiting)
        news.openUnseen()
        try await until("the release") { news.isOpen }
        #expect(news.leaves.count == 1 && !news.isWaiting && news.seen == 3)
        // The bar's keys that bring something up: it makes way.
        app.toggleNow()
        #expect(!news.isOpen && app.nowIsOpen)
        stage.settle()
    }

    /// One that is slow to come does not open over what has come meanwhile.
    @Test func aLateOneStaysAway() async throws {
        let (app, stage) = try await open(), news = app.news
        (news.all, news.seen) = (Self.two, 1)
        async let opened = news.open(news.all)
        try await until("it to be on its way") { news.coming == 1 }
        app.openSettings()
        let did = await opened
        #expect(!did && !news.isOpen && news.isWaiting && news.seen == 1)
        stage.settle()
    }
}
#endif
