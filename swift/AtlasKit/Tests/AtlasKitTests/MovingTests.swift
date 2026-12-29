#if os(macOS)
import AppKit
import AVFoundation
import SwiftUI
import Testing
@testable import AtlasKit

/// Covers that move, in a window that nobody sees.
@MainActor @Suite(.serialized)
struct MovingTests {
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws(Because) {
        let began = Date.now
        while !isSo() {
            guard Date.now.timeIntervalSince(began) < within else { throw Because(why: "\(what) did not come") }
            try? await Task.sleep(for: .milliseconds(10))
        }
    }

    private func open(_ server: Server) async throws -> (AppModel, Stage) {
        MovingFilm.movesCovered = true
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        return (app, stage)
    }

    /// Nothing goes on moving after a test: it would take from the ones that come after.
    private func over(_ app: AppModel, _ stage: Stage) async {
        app.moving.follow(nil)
        try? await until("nothing") { app.moving.films.isEmpty }
        stage.settle()
    }

    private func song(_ id: String) async throws -> Song { try await bench.engine.ask("song", ["id": .text(id)]) }
    /// The one large video that moves, all of it to be seen.
    private func only(_ app: AppModel, _ place: MovingFilm.Place) -> MovingFilm? {
        guard app.moving.films.count == 1, let film = app.moving.films.first, film.place == place, film.isIn, film.isPlaying, film === app.moving.picture else { return nil }
        return film
    }
    private func smalls(_ stage: Stage) -> [MovingFilm] {
        func hosts(_ view: NSView) -> [MovingHost] { (view as? MovingHost).map { [$0] } ?? view.subviews.flatMap(hosts) }
        return hosts(stage.window.contentView!).compactMap(\.film).filter { $0.name.hasPrefix("small/") && $0.place == nil }
    }

    @Test func anAlbumsCoverMovesOnItsPage() async throws {
        let server = try Server(moves: "al-1"), (app, stage) = try await open(server)
        app.library.go(.album("al-1"))
        try await until("the cover to move") { only(app, .page) != nil }
        let film = try #require(only(app, .page))
        #expect(film.name == "a-al-1.1-1.mp4" && film.of == "al-1")
        let at = film.at
        try await until("the next pictures") { film.at > at + 0.3 }
        app.library.go(.album("al-2"))
        try await until("only the still one") { app.moving.films.isEmpty && app.moving.picture == nil }
        app.library.back()
        try await until("Back to have it move again") { only(app, .page) != nil }
        app.library.go(.library)
        try await until("nothing") { app.moving.films.isEmpty }
        #expect(app.moving.record.isEmpty, "\(app.moving.record)")
        await over(app, stage)
    }

    /// The lock screen's copy is 3:4 and shows the middle of the same pictures.
    @Test func theLockScreenHasTheMiddleOfIt() async throws {
        let server = try Server(moves: "al-1"), (app, stage) = try await open(server)
        #expect(await app.moving.knows("al-1"))
        #expect(await !app.moving.knows("al-2"))
        #expect(await app.moving.tall(of: "al-2", large: true) == nil)
        for large in [true, false] {
            let file = try #require(await app.moving.tall(of: "al-1", large: large))
            let film = AVURLAsset(url: file), whole = AVURLAsset(url: bench.engine.cache.appending(path: large ? "moving-v2" : "moving-v2/small").appending(path: file.lastPathComponent))
            let track = try #require(try await film.loadTracks(withMediaType: .video).first), other = try #require(try await whole.loadTracks(withMediaType: .video).first)
            let size = try await track.load(.naturalSize), was = try await other.load(.naturalSize)
            #expect(size.width / size.height == 0.75 && size.height == was.height && was.width == was.height)
            nonisolated func picture(_ file: URL) async throws -> CGImage {
                let maker = AVAssetImageGenerator(asset: AVURLAsset(url: file))
                (maker.requestedTimeToleranceBefore, maker.requestedTimeToleranceAfter) = (.zero, .zero)
                return try await maker.image(at: CMTime(seconds: 0.5, preferredTimescale: 600)).image
            }
            let mine = try await picture(film.url), theirs = try #require(Tall.middle(try await picture(whole.url)))
            #expect(mine.width == theirs.width && mine.height == theirs.height)
            #expect(NSBitmapImageRep(cgImage: mine).colorAt(x: 20, y: 40) == NSBitmapImageRep(cgImage: theirs).colorAt(x: 20, y: 40))
        }
        #expect(Tall.cut(Data("no video at all, only words".utf8)) == nil && Tall.cut(Data()) == nil)
        await over(app, stage)
    }

    @Test func onNowPlayingItGoesWithTheMusic() async throws {
        let server = try Server(moves: "al-1 al-3"), (app, stage) = try await open(server)
        app.library.go(.album("al-1"))
        try await until("the cover to move") { only(app, .page) != nil }
        #expect(await app.player.play([try await song("s-3"), try await song("s-1"), try await song("s-2"), try await song("s-5")], at: 0))
        app.player.press("play")
        try await until("the pause") { !app.player.shown.goes }
        // Nothing begins while the music is paused, and the page under it rests too.
        app.openNow()
        try await until("it to stand still") { app.moving.films.isEmpty }
        #expect(await app.player.play(app.player.lineup.songs, at: 1))
        try await until("it to move with the music") { only(app, .now) != nil }
        let film = try #require(only(app, .now))
        // The next song of the album lets it move on.
        app.player.press("next")
        try await until("the next song") { app.player.song?.id == "s-2" }
        try await Task.sleep(for: .milliseconds(900))
        #expect(only(app, .now) === film)
        app.player.press("play")
        try await until("the pause") { !film.isPlaying }
        let at = film.at
        try await Task.sleep(for: .milliseconds(700))
        #expect(film.at == at && film.isIn && app.moving.films.count == 1, "Paused, it stops where it is and stays.")
        app.player.press("play")
        try await until("it to go on from there") { film.isPlaying && film.at > at }
        // The same cover has another place: the video goes there as it is.
        app.closeNow()
        try await until("it on the page") { only(app, .page) === film }
        app.openNow()
        try await until("it on Now playing") { only(app, .now) === film }
        app.player.press("next")
        try await until("the other album's") { only(app, .now)?.of == "al-3" }
        #expect(!film.isPlaying)
        await over(app, stage)
    }

    /// Without a window: on a busy Mac that says what is on show only after the test has, and nothing is wished for then.
    @Test func songsThatAreSkippedThroughAskForNothing() async throws {
        let server = try Server(moves: "al-1 al-2 al-3")
        #expect(try await bench.signIn(server).signed_in)
        MovingFilm.movesCovered = true
        let moving = MovingModel(engine: bench.engine)
        for of in ["al-1", "al-2", "al-1", "al-3"] { moving.follow(.init(place: .now, of: of, goes: true)) }
        do { try await until("the last one") { moving.films.contains { $0.isIn && $0.name == "a-al-3.1-1.mp4" } } } catch {
            Issue.record("\(error.why) \(moving.stands)")
            return
        }
        #expect(Set(moving.films.map(\.of)) == ["al-3"])
        #expect(try FileManager.default.contentsOfDirectory(atPath: bench.engine.cache.appending(path: "moving-v2").path()).filter { $0.hasSuffix(".mp4") } == ["a-al-3.1-1.mp4"])
        moving.follow(nil)
        try await until("nothing") { moving.films.isEmpty }
        withExtendedLifetime(server) {}
    }

    @Test func aLateOneHasTheSmallOneStandInAndMeetsIt() async throws {
        let server = try Server(moves: "al-1:late"), (app, stage) = try await open(server)
        app.library.go(.album("al-1"))
        try await until("the small one") { only(app, .page)?.name.hasPrefix("small/") == true }
        let small = try #require(only(app, .page))
        try await until("the large one") { app.moving.films.count == 2 }
        let large = try #require(app.moving.films.last)
        try await until("it to go") { large.isPlaying }
        let off = abs(large.at - small.at)
        #expect(min(off, large.length - off) < 0.2, "It takes over where the small one has come to: \(large.at) and \(small.at)")
        try await until("it alone") { only(app, .page) === large }
        #expect(large.name == "a-al-1.1-1.mp4" && !small.isPlaying)
        await over(app, stage)
    }

    @Test func oneThatDoesNotComeIsAskedForAgain() async throws {
        let server = try Server(moves: "al-1:refused"), (app, stage) = try await open(server)
        app.moving.times.again = 1.5
        app.library.go(.album("al-1"))
        try await until("the small one") { only(app, .page)?.name.hasPrefix("small/") == true }
        #expect(app.moving.record.count == 1 && app.moving.record[0].hasPrefix("moving cover: "), "\(app.moving.record)")
        try await until("the large one") { only(app, .page)?.name == "a-al-1.1-1.mp4" && !app.moving.comes }
        await over(app, stage)
    }

    @Test func aDamagedOneIsFetchedAnewOnce() async throws {
        let server = try Server(moves: "al-1:damaged al-2:broken"), (app, stage) = try await open(server)
        app.library.go(.album("al-1"))
        try await until("the new copy") { only(app, .page)?.name == "a-al-1.1-1.mp4" && !app.moving.comes }
        #expect(app.moving.record.contains("moving cover: a-al-1.1-1.mp4 is fetched anew."), "\(app.moving.record)")
        app.library.go(.album("al-2"))
        try await until("the small one instead") { only(app, .page)?.name == "small/a-al-2.1-1.mp4" && !app.moving.comes }
        await over(app, stage)
    }

    @Test func withLessMotionNothingMoves() async throws {
        let server = try Server(moves: "al-1 al-2"), (app, stage) = try await open(server)
        app.library.go(.album("al-1"))
        try await until("the cover to move") { only(app, .page) != nil }
        app.moving.isCalm = true
        try await until("nothing") { app.moving.films.isEmpty }
        app.library.go(.albums("name"))
        try await Task.sleep(for: .milliseconds(800))
        #expect(smalls(stage).isEmpty && app.moving.record == ["moving covers: they stand still, because this computer asks for less motion."])
    }

    @Test func inAGridOnlyTheOnesInSightMove() async throws {
        let server = try Server(moves: "al-1 al-2 al-3 al-60"), (app, stage) = try await open(server)
        app.library.go(.albums("newest"))
        try await until("the grid") { if case .albums(let all, _)? = app.library.here?.content { all.count >= 60 } else { false } }
        guard case .albums(let all, _)? = app.library.here?.content else { return }
        let first = Set(all.prefix(12).map(\.id)), far = all.firstIndex { $0.id == "al-60" }
        #expect(first.isSuperset(of: ["al-1", "al-2", "al-3"]) && far! > 40, "The made-up library changed.")
        try await until("the three in sight") { Set(smalls(stage).map(\.of)) == ["al-1", "al-2", "al-3"] && smalls(stage).allSatisfy(\.isPlaying) }
        #expect(!FileManager.default.fileExists(atPath: bench.engine.cache.appending(path: "moving-v2/small/a-al-60.1-1.mp4").path()))
        app.library.here?.scroll.scrollTo(edge: .bottom)
        try await until("the one further down, and it alone") { smalls(stage).map(\.of) == ["al-60"] && smalls(stage)[0].isPlaying }
        // On the bar too. Under Now playing the page's rest.
        #expect(await app.player.play([try await song("s-3")], at: 0))
        // (and in the queue, whose songs autoplay adds)
        try await until("the bar's") { smalls(stage).contains { $0.of == "al-2" && $0.isPlaying && (45..<56).contains($0.layer.bounds.width) } }
        func inSight(_ view: NSView) -> Bool { (view as? MovingHost).map { stage.window.contentView!.bounds.intersects($0.convert($0.bounds, to: nil)) } ?? view.subviews.allSatisfy(inSight) }
        #expect(inSight(stage.window.contentView!), "None moves where nobody can see it.")
        app.openNow()
        try await until("only the ones that can be seen") { !smalls(stage).contains { $0.of == "al-60" && $0.isPlaying } && smalls(stage).contains(where: \.isPlaying) }
    }
}
#endif
