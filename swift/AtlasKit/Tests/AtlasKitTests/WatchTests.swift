#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// Music videos, in a window that nobody sees and without a sound.
@MainActor @Suite(.serialized)
struct WatchTests {
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            guard Date.now.timeIntervalSince(began) < within else { throw Because(why: "\(what) did not come") }
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func open(_ server: Server, _ songs: [String], report: Bool = false) async throws -> (AppModel, Stage) {
        WatchFilm.isSilent = true
        #expect(try await bench.signIn(server).signed_in)
        if report { bench.engine.report(true) }
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        try await until("who has one") { !app.watch.songs.isEmpty }
        if !songs.isEmpty {
            var all: [Song] = []
            for id in songs { all.append(try await song(id)) }
            #expect(await app.player.play(all, at: 0))
            try await until("the music") { app.player.shown.goes }
        }
        return (app, stage)
    }

    private func song(_ id: String) async throws -> Song { try await bench.engine.ask("song", ["id": .text(id)]) }
    private func plays(_ app: AppModel) -> Bool { app.watch.covers && app.watch.film.goes && app.watch.film.isLit && app.watch.film.at > 0.2 }
    private func press(_ app: AppModel, _ code: UInt16, _ letters: String = "", _ flags: NSEvent.ModifierFlags = [], again: Bool = false) -> Bool {
        KeyWatch.took(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: letters, charactersIgnoringModifiers: letters, isARepeat: again, keyCode: code)!, app)
    }

    @Test func itGrowsOutOfTheCoverAndGoesBackIntoIt() async throws {
        let server = try Server(videos: "s-1 s-3"), (app, stage) = try await open(server, ["s-1", "s-2"])
        #expect(app.watch.songs == ["s-1", "s-3"])
        let other = try await song("s-2")
        #expect(app.watch.has(app.player.song) && !app.watch.has(other))
        app.openNow()
        try await Task.sleep(for: .milliseconds(400))
        stage.settle()
        let cover = try #require(app.watch.spots.place("now"))
        #expect(cover.width > 300 && abs(cover.width - cover.height) < 1 && cover.minX > 0)
        let opens = Task { await app.watch.open(app.player.song!, from: "now") }
        try await until("it to come") { app.watch.on != nil }
        #expect(app.watch.from == cover && !app.watch.covers)
        await opens.value
        try await until("the video to play, and the song to stand still") { plays(app) && !app.player.shown.goes }
        #expect(app.moving.allIsCovered && app.map.isCovered)
        try await until("how long it is") { abs(app.watch.film.length - 12) < 0.2 }
        #expect(app.watch.wait == nil && app.watch.says == nil)
        // It is left in the middle, and goes on there.
        app.watch.jump(to: 6)
        try await until("the jump") { app.watch.film.at > 6 && app.watch.film.at < 8 }
        // The song is there before the video is quiet, and before its picture is back in the cover: no gap between the two.
        let pressed = Date.now, leaves = Task { await app.watch.close() }
        try await until("the song") { app.player.shown.goes }
        #expect(app.watch.on != nil && app.watch.film.goes)
        #expect(Date.now.timeIntervalSince(pressed) < 0.3)
        await leaves.value
        #expect(app.watch.on == nil && !app.watch.covers && !app.moving.allIsCovered && app.watch.film.length >= 0 && !app.watch.film.goes)
        try await until("the song to go on where the video was") { app.player.shown.goes && app.player.song?.id == "s-1" && app.player.at >= 5.9 && app.player.at < 9 }
        await app.watch.open(app.player.song!, from: "now")
        try await until("it to go on where it was") { plays(app) && app.watch.film.at >= 5.9 }
        await app.watch.close()
        stage.settle()
    }

    @Test func seenToItsEndItIsTheSongsEnd() async throws {
        let server = try Server(videos: "s-1 s-2"), (app, stage) = try await open(server, ["s-1", "s-2", "s-3"])
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        app.watch.jump(to: 11.7)
        try await until("it to close at its end") { app.watch.on == nil }
        try await until("the next song") { app.player.song?.id == "s-2" && app.player.shown.goes }
        // Another song's video leaves this one where it is.
        await app.watch.open(try await song("s-1"), from: nil)
        #expect(app.watch.from == nil)
        try await until("the video") { plays(app) }
        #expect(app.watch.film.at < 5, "one seen to its end begins anew")
        app.watch.jump(to: 11.7)
        try await until("it to close") { app.watch.on == nil }
        try await until("the same song to go on") { app.player.shown.goes }
        #expect(app.player.song?.id == "s-2")
        // Music that stood still stays quiet.
        app.player.press("stand")
        try await until("the pause") { !app.player.shown.goes }
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        await app.watch.close()
        try await Task.sleep(for: .milliseconds(500))
        #expect(!app.player.shown.goes)
        stage.settle()
    }

    /// Many a video has an opening of its own, and some go on after the song.
    @Test func theSongAndItsVideoKeepTheirPlace() {
        func video(_ at: [[Double]]?, _ seconds: Double = 260) -> Video { .init(name: "a.mp4", seconds: seconds, at: at) }
        let into = { WatchModel.place(ofSong: $0, in: $1, fresh: 3) }, back = { WatchModel.place(ofVideo: $0, $1, in: 200) }
        let same = video([[0, 0]]), opens = video([[0, 31.5]]), late = video([[4, 0]])
        #expect(into(60, same) == 60 && into(60, opens) == 91.5 && into(60, late) == 56)
        #expect(into(1, opens) == nil, "One that has just begun has the opening too.")
        #expect(into(3.5, late) == 0 && into(199, video([[0, 0]], 150)) == nil, "There is no such place in it.")
        #expect(back(91.5, opens) == 60 && back(60, same) == 60)
        #expect(back(12, opens) == 0, "The song had not begun.")
        #expect(back(240, opens) == .infinity && back(230, opens) == 198.5)
        // Another cut, or not compared yet: the video from where it was left, or its beginning, and the song where it was.
        for one in [video([]), video(nil)] { #expect(into(60, one) == nil && back(60, one) == nil && !one.follows) }
        // In the middle the video has 20 seconds of its own, and later it leaves out 10 of the song.
        let story = video([[0, 0], [50, 70], [110, 120]])
        #expect(into(40, story) == 40 && into(60, story) == 80 && into(105, story) == 120 && into(120, story) == 130)
        #expect(back(60, story) == 50 && back(80, story) == 60 && back(130, story) == 120)
    }

    /// Joey, Dec 29: "Music Video then back to song keeps song place but not music video place".
    @Test func aVideoThatIsAnotherCutGoesOnWhereItWasLeft() async throws {
        let server = try Server(videos: "s-1:cut"), (app, stage) = try await open(server, ["s-1", "s-2"])
        app.player.jump(to: 40)
        try await until("the jump") { app.player.at >= 40 && app.player.shown.goes }
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        #expect(app.watch.film.at < 5)
        app.watch.jump(to: 7)
        try await until("the place") { app.watch.film.at > 7 }
        await app.watch.close()
        try await until("the song, where it was") { app.player.shown.goes && app.player.at >= 40 && app.player.at < 50 }
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video, where it was") { plays(app) && app.watch.film.at >= 7 }
        await app.watch.close()
        stage.settle()
    }

    @Test func atlasMayCompareThemWhileTheVideoRuns() async throws {
        let server = try Server(videos: "s-1:soon"), (app, stage) = try await open(server, ["s-1", "s-2"])
        app.watch.times.learns = 0.1
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        try await until("where the song is in it") { app.watch.on?.video.follows == true }
        app.watch.jump(to: 8)
        try await until("the place") { app.watch.film.at > 8 }
        await app.watch.close()
        try await until("the song where the video was") { app.player.shown.goes && app.player.at >= 8 && app.player.at < 11 }
        stage.settle()
    }

    @Test func theVideoBeginsWhereTheSongIs() async throws {
        let server = try Server(videos: "s-1"), (app, stage) = try await open(server, ["s-1", "s-2"])
        app.player.jump(to: 5)
        try await until("the jump") { app.player.at >= 5 && app.player.shown.goes }
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        #expect(app.watch.film.at >= 5 && app.watch.film.at < 8)
        // A song that stands still goes to the place too, and stays quiet.
        await app.watch.close()
        try await until("the song") { app.player.shown.goes }
        app.player.press("stand")
        try await until("the pause") { !app.player.shown.goes }
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        app.watch.jump(to: 9)
        try await until("the place") { app.watch.film.at > 9 }
        await app.watch.close()
        try await until("the place in the song") { app.player.at >= 9 && app.player.at < 12 }
        try await Task.sleep(for: .milliseconds(400))
        #expect(!app.player.shown.goes && app.player.song?.id == "s-1")
        stage.settle()
    }

    @Test func theKeyboardIsItsOwn() async throws {
        let server = try Server(videos: "s-1"), (app, stage) = try await open(server, ["s-1", "s-2"])
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        #expect(press(app, 49, " ") && !app.watch.film.goes && !app.player.shown.goes)
        #expect(press(app, 49, " ", again: true) && !app.watch.film.goes, "held, it is one press")
        #expect(app.watch.pressed(.play) && app.watch.film.goes)
        #expect(app.watch.pressed(.play) && app.watch.film.goes)
        #expect(app.watch.pressed(.toggle) && !app.watch.film.goes)
        let at = app.watch.film.at
        #expect(press(app, 124))
        try await until("five seconds on") { abs(app.watch.film.at - at - 5) < 0.3 }
        #expect(press(app, 123))
        try await until("and back") { abs(app.watch.film.at - at) < 0.3 }
        #expect(press(app, 125) && app.player.shown.volume.percent == 95 && abs(app.watch.film.volume - pow(0.95, 3)) < 0.001)
        #expect(press(app, 126) && app.player.shown.volume.percent == 100 && abs(app.watch.film.volume - 1) < 0.001)
        // What would do something to the page does nothing. The Mac's own and Tab go their way.
        let searches = app.searches
        #expect(press(app, 3, "f", .command) && press(app, 37, "l", .command) && app.searches == searches)
        #expect(!press(app, 12, "q", .command) && !press(app, 48, "\t"))
        // Back in it, and then its beginning again.
        app.watch.jump(to: 6)
        #expect(press(app, 123, "", .command))
        try await until("its beginning") { app.watch.film.at < 0.3 }
        #expect(app.watch.on != nil && press(app, 53))
        try await until("Esc to close it") { app.watch.on == nil }
        #expect(!app.watch.pressed(.toggle), "with none on show the keys are the song's")
        stage.settle()
    }

    @Test func theKeysGoWhenNobodyMoves() async throws {
        let server = try Server(videos: "s-1"), (app, stage) = try await open(server, ["s-1"])
        app.watch.times.rests = 0.5
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the keys to go") { app.watch.isResting }
        app.watch.wake()
        #expect(!app.watch.isResting)
        app.watch.toggle()
        try await Task.sleep(for: .milliseconds(900))
        #expect(!app.watch.isResting, "held, its keys stay")
        app.watch.toggle()
        app.watch.hold(3)
        #expect(app.watch.held == 3)
        try await Task.sleep(for: .milliseconds(900))
        #expect(!app.watch.isResting, "and while the line is held")
        app.watch.letGo()
        try await until("them to go again") { app.watch.isResting && app.watch.held == nil && app.watch.film.at >= 3 }
        await app.watch.close()
        stage.settle()
    }

    @Test func theWrongOneGoesAndCanComeBack() async throws {
        let server = try Server(videos: "s-1 s-3:another"), (app, stage) = try await open(server, ["s-1"], report: true)
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        let name = app.watch.on!.video.name
        app.watch.notThisVideo()
        try await until("the words") { app.watch.says != nil }
        #expect(app.watch.says?.words == "\"Paper Boats\" won't show this video any more." && app.watch.says?.keys.map(\.words) == ["Undo", "Close"] && !app.watch.film.goes)
        try await until("its key to go") { !app.watch.has(app.player.song) }
        app.watch.toggle()
        #expect(!app.watch.film.goes, "there is nothing to play now")
        app.watch.says?.keys[0].press()
        try await until("Undo to play it again") { app.watch.says == nil && plays(app) && app.watch.on?.video.name == name }
        try await until("its key") { app.watch.has(app.player.song) }
        await app.watch.close()
        // Where there is another one, that comes.
        await app.watch.open(try await song("s-3"), from: "bar")
        try await until("the video") { plays(app) }
        let first = app.watch.on!.video.name
        app.watch.notThisVideo()
        try await until("the other one") { app.watch.says != nil && app.watch.on?.video.name != first }
        #expect(app.watch.says?.words == "This is another video of the song." && app.watch.says?.keys.map(\.words) == ["Keep it", "Undo"])
        app.watch.says?.keys[0].press()
        try await until("it to play") { app.watch.says == nil && plays(app) }
        await app.watch.close()
        stage.settle()
    }

    /// As long as this version is being tried, nothing is told to Atlas.
    @Test func nothingIsToldWhileItIsTried() async throws {
        let server = try Server(videos: "s-1"), (app, stage) = try await open(server, ["s-1"])
        await app.watch.open(app.player.song!, from: "bar")
        try await until("the video") { plays(app) }
        app.watch.notThisVideo()
        try await until("the words") { app.watch.says != nil }
        #expect(app.watch.says?.words == "This version is being tried, and changes nothing in your library yet.")
        app.watch.says?.keys[0].press()
        #expect(app.watch.says == nil && app.watch.has(app.player.song))
        await app.watch.close()
        stage.settle()
    }

    @Test func oneThatDoesNotComeSaysWhy() async throws {
        let server = try Server(videos: "s-1:gone s-2:broken s-3:late"), (app, stage) = try await open(server, ["s-1"])
        await app.watch.open(app.player.song!, from: "bar")
        try await until("why") { app.watch.says != nil }
        #expect(app.watch.says?.words == "Atlas doesn't have this video any more." && app.watch.says?.keys.map(\.words) == ["Try again", "Close"])
        app.watch.says?.keys[0].press()
        #expect(app.watch.says == nil)
        try await until("the same again") { app.watch.says != nil }
        app.watch.says?.keys[1].press()
        try await until("it to close") { app.watch.on == nil }
        await app.watch.open(try await song("s-2"), from: "bar")
        try await until("why") { app.watch.says != nil }
        #expect(app.watch.says?.words == "This video can't be played here.")
        await app.watch.close()
        // One that takes long says that it is on its way.
        await app.watch.open(try await song("s-3"), from: "bar")
        try await until("the wait") { app.watch.wait == "Loading" }
        try await until("the video") { plays(app) && app.watch.wait == nil }
        await app.watch.close()
        // One without a video: its key is a moment old.
        await app.watch.open(try await song("s-5"), from: "bar")
        #expect(app.watch.on == nil && app.player.said.words == "This song's video isn't on the NAS any more.")
        stage.settle()
    }

    @Test func anArtistsStandInARow() async throws {
        let server = try Server(videos: "s-1 s-2:bare s-3 s-5"), (app, stage) = try await open(server, [])
        let artist = try #require(try await song("s-1").artist_id)
        app.library.go(.artist(artist))
        try await until("the row") { app.library.here?.clips.isEmpty == false }
        let row = app.library.here!.clips
        #expect(row.count >= 2 && Set(row.map(\.song.artist_id)) == [artist], "\(row.map(\.song.id))")
        try await Task.sleep(for: .milliseconds(700))
        stage.settle()
        // The key under the name plays them all.
        await app.watch.open(row[0].song, from: "clips", video: row[0].video, row: row)
        try await until("the first") { plays(app) }
        #expect(app.watch.on!.isFirst && !app.watch.on!.isLast)
        app.watch.step(1)
        try await until("the next one") { app.watch.on?.song.id == row[1].song.id && plays(app) }
        #expect(app.watch.on?.from == row[1].spot && app.watch.spots.place(row[1].spot) != nil, "it goes back into its own picture")
        app.watch.previous()
        try await until("the one before") { app.watch.on?.song.id == row[0].song.id && plays(app) }
        for at in 1..<row.count {
            app.watch.jump(to: 11.7)
            try await until("the one after, by itself") { app.watch.on?.at == at && plays(app) }
        }
        app.watch.jump(to: 11.7)
        try await until("it to close after the last") { app.watch.on == nil }
        #expect(!app.player.shown.goes)
        stage.settle()
    }

    /// The window takes the whole screen in the dark, and goes back to what it was. This one lies behind the wallpaper.
    @Test func theWholeScreen() async throws {
        let server = try Server(videos: "s-1")
        WatchFilm.isSilent = true
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app, buttons: true)
        await app.start()
        // Far down on a page that is shorter in a larger window.
        app.library.go(.library)
        try await until("the page") { app.library.here?.content != nil }
        try await Task.sleep(for: .milliseconds(500))
        app.library.here?.scroll.scrollTo(edge: .bottom)
        try await until("its foot") { (app.library.here?.scrolled ?? 0) > 200 }
        try await Task.sleep(for: .milliseconds(300))
        let foot = app.library.here!.scrolled
        let (frame, style, shows) = (stage.window.frame, stage.window.styleMask, NSApplication.shared.presentationOptions), screen = try #require(stage.window.screen)
        await app.watch.open(try await song("s-1"), from: nil)
        try await until("the video") { plays(app) }
        #expect(press(app, 3, "f"))
        try await until("the dark") { app.screen.dark == 1 }
        try await until("the whole screen") { app.screen.isOn && app.screen.dark == 0 }
        #expect(stage.window.frame == screen.frame && stage.window.canBecomeKey && !stage.window.styleMask.contains(.titled))
        // Esc leaves that first, and then closes it.
        try await Task.sleep(for: .milliseconds(500))
        #expect(press(app, 53))
        try await until("the window") { !app.screen.isOn && app.screen.dark == 0 }
        #expect(stage.window.frame == frame && stage.window.styleMask == style && app.watch.on != nil)
        try await until("the page to be where it was") { abs((app.library.here?.scrolled ?? 0) - foot) < 2 }
        try await Task.sleep(for: .milliseconds(500))
        // At its end the dark does not stay either.
        app.watch.whole()
        await app.watch.close(over: true)
        try await until("the light") { app.watch.on == nil && app.screen.dark == 0 && !app.screen.isOn }
        #expect(stage.window.frame == frame)
        #expect(NSApplication.shared.presentationOptions == shows)
        stage.settle()
    }
}
#endif
