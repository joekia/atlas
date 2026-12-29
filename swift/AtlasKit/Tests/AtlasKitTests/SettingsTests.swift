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

    /// Today's file as the Mac reads it: where it says one thing on Windows and another here, only what it says here.
    private static func onTheMac(_ file: String) -> String {
        file.split(separator: "\n", omittingEmptySubsequences: false).map { String($0).replacing(#/\$\{ON_WINDOWS \? "[^"]*" : "([^"]*)"\}/#) { $0.1 }.replacing(#/ON_WINDOWS \? ("[^"]*") : ("[^"]*")/#) { $0.2 }.replacing("${KEPT_IN}", with: "this computer's keychain").replacing("`", with: "\"") }
            .joined(separator: "\n").replacing(#/\.\.\.\(ON_WINDOWS \? \[(?s:.*?)\] : \[\]\),/#, with: "")
    }

    @Test func aPhoneHasOnlyWhatItCanDo() async throws {
    let bench = Bench()
        let app = AppModel(engine: bench.engine), all = app.everySetting, phone = all.fold(onPhone: true), pad = all.fold(onPhone: false)
        func ids(_ parts: [SettingsPart]) -> Set<String> { Set(parts.flatMap(\.rows).map(\.id)) }
        #expect(ids(all).subtracting(ids(phone)) == ["inbox-badge", "update-change", "phones-update", "tabs-look", "tabs-now"])
        #expect(ids(all).subtracting(ids(pad)) == ["inbox-badge", "update-change", "phones-update"])
        #expect(!phone.contains { $0.rows.isEmpty })
        let out = phone.flatMap(\.rows).first { $0.id == "sound-out" }
        if case .says = out?.kind {} else { Issue.record("There is a choice where iOS leaves none.") }
        for id in ["room-comes", "room-now"] {
            let row = try #require(phone.flatMap(\.rows).first { $0.id == id }), mac = try #require(all.flatMap(\.rows).first { $0.id == id })
            #expect(row.what() != mac.what() && row.name == mac.name && !row.what().contains("mouse"))
        }
    }

    /// The words are today's own: its files are read, not remembered.
    @Test func theWordsAreTodays() throws {
        for file in ["changes.js", "news.js"] {
            let mine = try #require(Bundle.module.url(forResource: file, withExtension: nil, subdirectory: "Words"))
            #expect(try Data(contentsOf: mine) == Data(contentsOf: SameTests.pages.appending(path: file)), "Copy app/ui/\(file) into Resources/Words.")
        }
        #expect(try Data(contentsOf: #require(Bundle.module.url(forResource: "mac-changes.js", withExtension: nil, subdirectory: "Words"))) == Data(contentsOf: SameTests.pages.appending(path: "../../swift/changes.js")), "Copy swift/changes.js to Resources/Words/mac-changes.js.")
        #expect(Change.all.count > 20 && Change.all[0].update >= 67 && !NewRelease.all.isEmpty)
        let app = AppModel(engine: bench.engine)
        let settings = Self.onTheMac(try String(contentsOf: SameTests.pages.appending(path: "settings.js"), encoding: .utf8))
        // Only a Mac brings a phone its ATLAS.
        let rows = app.allSettings.flatMap(\.rows).filter { $0.id != "phones-update" }
        // "The new look" is only in a Canary, there as here.
        #expect(rows.count + 1 == settings.components(separatedBy: "{ id: \"").count - 1 && settings.contains("{ id: \"design-refresh\", name: \"The new look\""))
        for part in app.allSettings { #expect(settings.contains("{ name: \"\(part.name)\", rows: [")) }
        for row in rows {
            #expect(settings.contains("{ id: \"\(row.id)\", name: \"\(row.name)\""), "\(row.name)")
            #expect(settings.contains("words: \"\(row.words)\""), "\(row.name)")
            #expect(["sound-out", "headphones"].contains(row.id) || settings.contains("\"\(row.what())\""), "\(row.name)")
        }
        #expect(Set(rows.map(\.name)).count == rows.count)
        let road = try String(contentsOf: SameTests.pages.appending(path: "roadmap.js"), encoding: .utf8)
        #expect(road.contains("const FRIDAYS = \(RoadmapView.fridays);"))
        #expect(["\n  name: \"", "\n    name: \"", "{ name: \""].map { road.components(separatedBy: $0).count - 1 }.reduce(0, +) == 1 + RoadmapView.next.count + RoadmapView.later.count)
        // Fridays until eleven in the morning, and none at the end of a month from January 29 on (the cases of tools/pages/steps.js).
        let days = { (year: Int, month: Int, day: Int, hour: Int) in RoadmapView.ideaFridays(6, from: Calendar.current.date(from: DateComponents(year: year, month: month, day: day, hour: hour))!) }
        #expect(days(2026, 12, 28, 9) == ["January 1", "January 8", "January 15", "January 22", "February 5", "February 12"])
        #expect(days(2027, 1, 1, 10).first == "January 1" && days(2027, 1, 1, 11).first == "January 8" && days(2026, 12, 25, 9).first == "December 25")
        #expect(RoadmapView.ideas.count == road.components(separatedBy: "{ release: ").count - 1)
        for idea in RoadmapView.ideas { #expect(road.contains("release: \(idea.release), name: \"\(idea.name)\"") && road.contains("\"\(idea.what)\""), "\(idea.name)") }
        for one in [RoadmapView.now] + RoadmapView.next + RoadmapView.later { for words in [one.name, one.what] + one.ideas + [one.list, one.needs].compactMap(\.self) { #expect(road.contains("\"\(words)\""), "\(words)") } }
    }

    @Test func theSoundIsCorrectedForTheHeadphonesThatAreChosen() async throws {
        let (app, stage) = try await open(), settings = app.settings
        app.openSettings()
        try await until("the headphones") { settings.headphones.can.count == 2 }
        #expect(settings.headphones.on == nil && !settings.headphones.said.isEmpty)
        let row = try #require(app.allSettings.flatMap(\.rows).first { $0.id == "headphones" })
        guard case .from(let all, let now, let press) = row.kind else { return #expect(Bool(false), "a list") }
        #expect(all().map(\.words) == ["Off", "AirPods Max", "DT 770 Pro X"] && now() == "")
        for words in ["eq", "airpods max", "correction"] { #expect(row.fits([words], in: "Sound"), "\(words)") }
        // A machine without any sound output has nothing to correct.
        if settings.headphones.output != nil {
            press("dt-770-pro-x")
            try await until("the choice") { now() == "dt-770-pro-x" }
            #expect(row.what().contains("DT 770 Pro X") && row.what().contains("not bit-perfect"))
            press("")
            try await until("off again") { now() == "" }
        }
        stage.settle()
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

    /// The first letter typed on the Log leads to the settings, and the field keeps the keyboard for the next.
    @Test func typingGoesOnFromTheLog() async throws {
        let (app, stage) = try await open(), settings = app.settings
        app.openSettings()
        settings.turn(to: .log)
        try await Task.sleep(for: .milliseconds(300))
        stage.settle()
        func fields(_ view: NSView) -> [NSTextField] { ((view as? NSTextField).flatMap { $0.isEditable ? [$0] : nil } ?? []) + view.subviews.flatMap(fields) }
        let field = try #require(fields(stage.window.contentView!).first { $0.placeholderString == "Find a setting" || $0.placeholderAttributedString?.string == "Find a setting" })
        #expect(stage.window.makeFirstResponder(field))
        for letter in ["i", "f"] {
            let typed = try #require(stage.window.firstResponder as? NSTextView, "The keyboard is somewhere else.")
            typed.insertText(letter, replacementRange: NSRange(location: NSNotFound, length: 0))
            try await Task.sleep(for: .milliseconds(200))
        }
        #expect(settings.typed == "if" && settings.tab == .settings)
        stage.settle()
    }

    /// A line that is gone is in the Log, and so is what could not be had without it.
    @Test func theLogSaysWhatFailed() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        try await until("the keys") { app.record.words.contains("keys of songs: ") }
        server.stop()
        try await until("the line to be gone", within: 30) { app.record.words.contains("line: NO CONNECTION. ") }
        app.library.askPhotos()
        try await until("the photos") { app.record.words.contains("artists: the photos could not be asked for. ") || !app.library.photos.isEmpty }
        stage.settle()
    }

    /// A switch for the playlists leaves a long list under the Settings as it is, and one comes back to playlists that are whole.
    @Test func aSwitchForPlaylistsLeavesOtherPagesAlone() async throws {
        let (app, stage) = try await open(), library = app.library, was = library.showsMonths
        defer { library.showsMonths = was }
        library.showsMonths = false
        library.go(.playlists)
        func lists() -> ListsPage? { if case .lists(let told)? = library.here?.content { told } else { nil } }
        try await until("the playlists") { lists() != nil }
        #expect(lists()?.monthSongs == nil)
        library.go(.albums("newest"))
        try await until("the albums") { library.here?.place == .albums("newest") && library.here?.isDrawn == true }
        let page = try #require(library.here), marks = page.marks
        #expect(!marks.isEmpty)
        library.showsMonths = true
        #expect(page.marks == marks, "It is not asked for from its start.")
        library.back()
        try await until("the months") { lists()?.monthSongs != nil }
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
