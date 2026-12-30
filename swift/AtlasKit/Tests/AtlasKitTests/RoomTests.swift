#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// Across the room, in a window that nobody sees. The rule itself is the engine's and has its own tests; here it says what
/// the test wants.
@MainActor @Suite(.serialized)
struct RoomTests {
    let bench = Bench()
    /// What the rule answers, and what it was told.
    private final class Rule { var says = "stay"; var told: [String: Json] = [:] }
    private let rule = Rule()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            guard Date.now.timeIntervalSince(began) < within else { throw Because(why: "\(what) did not come") }
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func song(_ id: String) async throws -> Song { try await bench.engine.ask("song", ["id": .text(id)]) }

    private func open(_ server: Server, _ songs: [String], size: CGSize = CGSize(width: 1280, height: 828)) async throws -> (AppModel, Stage) {
        MovingFilm.movesCovered = true
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app, size: size)
        app.screen.window = stage.window
        // The rule is only asked when a test does it.
        (app.room.times.asks, app.room.times.comes, app.room.times.light, app.room.times.grace) = (3600, 0.5, 0.2, 0)
        app.room.rule = { [rule] told in
            if case .object(let told) = told { rule.told = told }
            return rule.says
        }
        await app.start()
        var all: [Song] = []
        for id in songs { all.append(try await song(id)) }
        #expect(await app.player.play(all, at: 0))
        try await until("the music") { app.player.shown.goes }
        return (app, stage)
    }

    private func isHere(_ app: AppModel, _ song: String) -> Bool { app.room.isOpen && app.room.isLit && app.room.scene?.song.id == song && app.screen.dark == 0 }
    private func isGone(_ app: AppModel) -> Bool { !app.room.isOver && !app.room.isOpen && app.screen.dark == 0 }
    private func press(_ app: AppModel, _ code: UInt16, _ letters: String = "", _ flags: NSEvent.ModifierFlags = [], again: Bool = false) -> Bool {
        KeyWatch.took(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: letters, charactersIgnoringModifiers: letters, isARepeat: again, keyCode: code)!, app)
    }
    private func views<Kind: NSView>(_ kind: Kind.Type, in view: NSView?) -> [Kind] { (view as? Kind).map { [$0] } ?? [] + (view?.subviews.flatMap { views(kind, in: $0) } ?? []) }

    /// Who has just watched a video to its end was here all the while. And it does not come over the screen after an update.
    @Test func itStaysAwayAfterAVideoAndFromWhatsNew() async throws {
        let server = try Server(), (app, stage) = try await open(server, ["s-1"]), room = app.room
        room.touched = .now.addingTimeInterval(-900)
        app.watch.covered(false)
        await room.ask()
        #expect(rule.told["still"].map { if case .number(let ms) = $0 { ms < 5000 } else { false } } == true, "\(rule.told)")
        app.news.keeps = { _ in }
        app.news.open(release: try #require(app.news.all.first?.release))
        try await until("the release") { app.news.isOpen }
        rule.says = "come"
        room.touched = .now.addingTimeInterval(-900)
        await room.ask()
        #expect(!room.wanted && rule.told["busy"] == .yes(true))
        stage.settle()
    }

    @Test func itComesWhenTheRuleSaysSoAndTheMouseBringsThePageBack() async throws {
        let server = try Server(), (app, stage) = try await open(server, ["s-1", "s-2"]), room = app.room
        app.library.go(.library)
        try await until("the page") { app.library.here?.content != nil }
        try await Task.sleep(for: .milliseconds(500))
        app.library.here?.scroll.scrollTo(edge: .bottom)
        try await until("its foot") { (app.library.here?.scrolled ?? 0) > 200 }
        try await Task.sleep(for: .milliseconds(300))
        let foot = app.library.here!.scrolled, frame = stage.window.frame
        await room.ask()
        #expect(rule.told["music"] == true && rule.told["shown"] == false && rule.told["by_hand"] == false && rule.told["busy"] == false && rule.told["sleeps"] == false && !room.isOver)
        #expect(room.setting == .init(on: true, minutes: 3, shows: "both", choices: [1, 3, 5, 10]))
        rule.says = "come"
        await room.ask()
        try await Task.sleep(for: .milliseconds(150))
        #expect(room.isOver && !room.isOpen && app.screen.dark == 1, "The page goes dark first.")
        try await until("the picture") { isHere(app, "s-1") }
        #expect(stage.window.frame == stage.window.screen!.frame && app.isCovered && app.map.isCovered && app.moving.allIsCovered)
        #expect(room.scene?.sings == true && room.cover != nil && room.scene?.title == "Paper Boats" && room.scene?.by == "Mira Vale" && room.scene?.film == nil && app.dots != nil)
        rule.says = "stay"
        // A mouse that only shook, and one that is moved.
        // (its own place, and not that of the mouse somebody may be using)
        let lay = CGPoint(x: 400, y: 300)
        room.at = lay
        room.points(lay)
        room.points(CGPoint(x: lay.x + 3, y: lay.y + 2))
        #expect(room.wanted)
        room.points(CGPoint(x: lay.x + 9, y: lay.y))
        #expect(!room.wanted)
        try await until("the page") { isGone(app) }
        #expect(stage.window.frame == frame && !app.isCovered && !app.moving.allIsCovered && room.isNear && !app.lyrics.isOnShow)
        #expect(abs((app.library.here?.scrolled ?? 0) - foot) < 1, "The page is where it was.")
        stage.settle()
    }

    @Test func thePlayersKeysSteerItAndAnyOtherEndsIt() async throws {
        let server = try Server(), (app, stage) = try await open(server, ["s-1", "s-2"]), room = app.room
        room.times.grace = 0.8
        #expect(press(app, 3, "f"))
        #expect(room.wanted && room.byHand)
        #expect(press(app, 3, "f", again: true) && room.wanted, "It is still held down.")
        room.points(CGPoint(x: 0, y: 0))
        #expect(room.wanted, "The hand is still on the mouse.")
        try await until("the picture") { isHere(app, "s-1") }
        let volume = app.player.shown.volume.percent, turned = room.isTurned
        #expect(press(app, 125, "", .command))
        try await until("the volume") { app.player.shown.volume.percent == volume - 5 }
        #expect(press(app, 49, " "))
        try await until("the pause") { !app.player.shown.goes }
        #expect(press(app, 49, " "))
        try await until("the music") { app.player.shown.goes }
        #expect(press(app, 124, "", .command) && room.wanted)
        try await until("the next song, the other way round") { isHere(app, "s-2") && room.isTurned != turned }
        #expect(press(app, 44, "/"))
        #expect(!room.wanted && app.searches == 0, "It ends, and nothing else is done.")
        try await until("the page") { isGone(app) }
        // A change of mind on the way, before the window was changed.
        // Were it not cut short, it would take 3 seconds more. Cut, it is a third of one, and what a busy Mac adds.
        room.times.called = 3
        app.openRoom()
        try await Task.sleep(for: .milliseconds(200))
        let began = Date.now
        room.want(false)
        try await until("the page") { isGone(app) }
        let took = Date.now.timeIntervalSince(began)
        #expect(took < 2 && !app.screen.isOn, "took \(took)")
        // It stays away from a video.
        #expect(!app.isCovered)
        stage.settle()
    }

    @Test func songsWithNoWordsAndOnesThatGoOnAndOn() async throws {
        let server = try Server(), (app, stage) = try await open(server, ["s-4", "s-3", "s-1"]), room = app.room
        room.times.waits = 0.6
        app.openRoom()
        try await until("the first") { isHere(app, "s-4") }
        #expect(room.scene?.sings == false)
        app.player.press("next")
        try await until("words without times") { isHere(app, "s-3") }
        #expect(app.lyrics.words?.lines.isEmpty == false && room.scene?.sings == false)
        app.player.press("next")
        try await until("the third") { isHere(app, "s-1") }
        #expect(room.scene?.sings == true)
        let turned = room.isTurned
        room.stood = .distantPast
        await room.ask()
        try await until("it to go before it is turned round") { !room.isLit && room.isTurned == turned }
        try await until("it turned round") { isHere(app, "s-1") && room.isTurned != turned }
        rule.says = "go"
        await room.ask()
        #expect(!room.wanted && rule.told["shown"] == true && rule.told["by_hand"] == true)
        try await until("the page") { isGone(app) }
        stage.settle()
    }

    @Test func theCoverThatMovesGoesThereAndComesBack() async throws {
        let server = try Server(moves: "al-1"), (app, stage) = try await open(server, ["s-1"])
        app.openNow()
        try await until("the cover that moves") { app.moving.films.contains { $0.place == .now && $0.isPlaying } }
        let film = try #require(app.moving.picture)
        app.openRoom()
        try await until("the picture") { isHere(app, "s-1") }
        try await until("the same video in it") { film.place == .room && film.isPlaying && app.moving.films.count == 1 }
        stage.settle()
        #expect(views(MovingHost.self, in: stage.window.contentView).filter { $0.film === film && film.layer.superlayer === $0.layer }.count == 1)
        app.room.want(false)
        try await until("the page") { isGone(app) }
        try await until("the video back on it") { film.place == .now && film.isPlaying && app.moving.picture === film && app.nowIsOpen }
        stage.settle()
    }

    @Test func theArtistsVideoAndTheCoverHaveTheirTurns() async throws {
        let server = try Server(moves: "al-14"), (app, stage) = try await open(server, ["s-14-0", "s-14-1", "s-14-2"]), room = app.room
        app.openNow()
        room.times.waits = 3
        try await until("which covers move") { app.moving.has("al-14") }
        app.openRoom()
        try await until("the first") { isHere(app, "s-14-0") }
        let first = try #require(room.scene?.kind)
        #expect(room.scene?.logo != nil && room.scene?.by == nil && room.scene?.film == (first == .artist ? room.film?.part : nil))
        app.player.press("next")
        try await until("the second") { isHere(app, "s-14-1") }
        #expect(room.scene?.kind != first, "Each has its turn.")
        if room.scene?.kind == .cover {
            app.player.press("next")
            try await until("the third") { isHere(app, "s-14-2") }
        }
        try await until("the video") { room.film != nil && room.filmPlays && room.filmIsLit }
        #expect(room.cover == nil && room.album == nil)
        stage.settle()
        // Covers only, from now on.
        await room.set { $0.shows = "covers" }
        #expect(room.setting?.shows == "covers")
        app.player.press("previous")
        try await until("the cover") { room.isLit && room.scene?.kind == .cover && room.film == nil }
        room.want(false)
        try await until("the page") { isGone(app) }
        stage.settle()
    }

    @Test func aVideoThatWillNotComeLeavesItToTheCover() async throws {
        let rook = try #require(await { () -> String? in
            let server = try Server()
            #expect(try await bench.signIn(server).signed_in)
            for at in 10..<27 { if let one = try? await song("s-\(at)-0"), one.artist == "Rook" { return one.id } }
            return nil
        }())
        let server = try Server(), (app, stage) = try await open(server, [rook]), room = app.room
        app.openRoom()
        try await until("the cover") { isHere(app, rook) && room.scene?.kind == .cover && room.cover != nil }
        try await until("the line in the record") { app.record.lines.contains { $0.contains("across the room") && $0.contains("could not be fetched") } }
        #expect(room.film == nil && room.scene?.by == "Rook")
        // With less motion asked for nothing drifts.
        room.want(false)
        try await until("the page") { isGone(app) }
        stage.settle()
    }

    /// The song's own video, without its sound and in step with it. When it is over the cover or the artist has its place.
    @Test func theSongsOwnVideoIsBehindItWhenItIsWanted() async throws {
        let server = try Server(videos: "s-1"), (app, stage) = try await open(server, ["s-1", "s-2"]), room = app.room
        try await until("who has one") { !app.watch.songs.isEmpty }
        #expect(!room.withVideos)
        app.openRoom()
        try await until("it without the video") { isHere(app, "s-1") }
        #expect(room.clip == nil && room.scene?.clip == nil)
        room.touch()
        try await until("the page") { isGone(app) }
        await room.set { $0.shows = "videos" }
        #expect(room.withVideos)
        app.player.jump(to: 3)
        try await until("the jump") { app.player.at >= 3 }
        app.openRoom()
        try await until("the video") { isHere(app, "s-1") && room.scene?.kind == .video && room.filmPlays }
        let clip = try #require(room.clip)
        #expect(room.film == nil && room.album == nil && clip.layer.player?.isMuted == true && !app.watch.covers)
        try await until("the same place") { clip.goes && abs(clip.at - app.player.at) < 0.7 }
        #expect(app.player.shown.goes)
        try await Task.sleep(for: .milliseconds(1700))
        try stage.keep("72 a video across the room")
        // It stands when the song stands, and goes where the song goes.
        app.player.press("stand")
        try await until("it to stand") { !clip.goes }
        app.player.press("go")
        app.player.jump(to: 8)
        try await until("it to follow") { clip.goes && clip.at >= 7.9 && abs(clip.at - app.player.at) < 0.7 }
        // It is over after 12 seconds, and the song goes on.
        app.player.jump(to: 20)
        try await until("what comes after it") { isHere(app, "s-1") && room.scene?.kind != .video }
        #expect(room.clip == nil && app.player.shown.goes)
        room.touch()
        try await until("the page again") { isGone(app) }
        stage.settle()
    }

    @Test func itDriftsAndFitsAnyScreen() throws {
        for size in [CGSize(width: 3840, height: 2160), CGSize(width: 2560, height: 1440), CGSize(width: 1512, height: 982), CGSize(width: 1280, height: 720), CGSize(width: 900, height: 600)] {
            for turned in [false, true] {
                let words = RoomStage.Places(size, sings: true, isFilm: false, turned: turned), none = RoomStage.Places(size, sings: false, isFilm: false, turned: turned)
                #expect(words.words.maxX <= words.song.minX || words.song.maxX <= words.words.minX)
                #expect(none.song.maxX <= none.cover.minX || none.cover.maxX <= none.song.minX)
                #expect(none.cover.width > words.cover.width && words.words.width > 0.3 * size.width)
                for box in [words.words, words.song, none.cover, none.song] { #expect(box.minX > 0.05 * size.width && box.maxX < 0.95 * size.width) }
            }
        }
        // A tall one has them under each other.
        for size in [CGSize(width: 375, height: 667), CGSize(width: 402, height: 874), CGSize(width: 834, height: 1194)] {
            for (turned, isFilm) in [(false, false), (true, false), (false, true)] {
                let words = RoomStage.Places(size, sings: true, isFilm: isFilm, turned: turned), none = RoomStage.Places(size, sings: false, isFilm: false, turned: turned)
                #expect(isFilm || turned ? words.words.maxY <= words.song.minY + 0.01 : words.song.maxY <= words.words.minY + 0.01)
                #expect(none.cover.width > words.cover.width && words.words.width > 0.8 * size.width && words.cover.height < 0.6 * words.song.height)
                for box in [words.words, words.song, none.song] { #expect(box.minX > 0.05 * size.width && box.maxX < 0.95 * size.width && box.minY >= 0 && box.maxY <= size.height) }
            }
        }
        let layer = CALayer()
        Drift.put(on: layer, size: CGSize(width: 1280, height: 720), calm: false)
        #expect(layer.animation(forKey: "drifts")?.duration == 230)
        Drift.put(on: layer, size: CGSize(width: 1280, height: 720), calm: true)
        #expect(layer.animation(forKey: "drifts") == nil)
    }

    /// An iPhone that is laid on its side while music plays shows the song across the room, until it stands again.
    @Test func layingItDownCallsIt() async throws {
        let server = try Server(), (app, _) = try await open(server, ["s-1"]), room = app.room
        try await until("the song goes") { app.player.shown.goes }
        #expect(app.mayLie && !app.isLaid)
        app.lays(true)
        #expect(app.isLaid && room.wanted && room.byHand)
        try await until("it is there") { isHere(app, "s-1") }
        app.lays(false)
        #expect(!room.wanted)
        try await until("it is gone") { isGone(app) }
        #expect(app.mayLie, "It may be laid down again.")
        // Sent away where it lies: the pages are upright, and stay so until the iPhone is.
        app.lays(true)
        try await until("it is there again") { isHere(app, "s-1") }
        room.touch()
        try await until("it is gone again") { isGone(app) }
        app.screenIsFree()
        #expect(app.staysUpright && !app.mayLie)
        app.lays(false)
        #expect(!app.mayLie && !room.wanted)
        app.stands()
        #expect(app.mayLie)
    }
}
#endif
