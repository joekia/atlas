import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// The queue's panel, as `docs/swift/screens.md` section 10 has it.
struct QueuePlanTests {
    private func lineup(_ parts: [(String, Int)], at: Int? = 0, from: Lineup.From? = .init(kind: "album", id: "al-1", name: "Low Tide", cover: "c-1")) -> Lineup {
        var all = Lineup()
        for (part, many) in parts { for _ in 0..<many {
            var song = Song(id: "s\(all.songs.count)", title: "Song \(all.songs.count)")
            song.seconds = 180
            if part == "auto" { song.auto = true }
            if part == "added" { song.added = true }
            all.songs.append(song)
        } }
        (all.serials, all.at, all.from) = (Array(100..<100 + all.songs.count), at, from)
        return all
    }
    private func heads(_ plan: QueuePlan) -> [QueuePlan.Head] { plan.items.compactMap { if case .head(let head) = $0.kind { head } else { nil } } }

    @Test func aHeadingStandsWhereSongsComeFromElsewhere() {
        let plan = QueuePlan(lineup([("from", 3), ("added", 2), ("from", 4), ("auto", 5)]), shown: 100, beforeOpen: false, autoplay: true)
        #expect(heads(plan) == [.init(part: .from, many: 2), .init(part: .added, many: 2), .init(part: .from, many: 4, again: true), .init(part: .auto, many: 5)])
        #expect(plan.items.first?.top == 0)
        for (one, next) in zip(plan.items, plan.items.dropFirst()) { #expect(one.top + one.high == next.top) }
    }

    @Test func manyPartsAreOneMix() {
        let plan = QueuePlan(lineup((0..<8).map { ($0 % 2 == 0 ? "from" : "added", 2) }), shown: 100, beforeOpen: false, autoplay: true)
        #expect(heads(plan) == [.init(part: .mixed, many: 15)])
    }

    @Test func theSongsBeforeComeWhenAskedFor() {
        let all = lineup([("from", 10)], at: 4)
        #expect(QueuePlan(all, shown: 100, beforeOpen: false, autoplay: true).items.compactMap(\.nth) == Array(5..<10))
        #expect(QueuePlan(all, shown: 100, beforeOpen: true, autoplay: true).items.compactMap(\.nth) == [0, 1, 2, 3, 5, 6, 7, 8, 9])
    }

    @Test(arguments: [("off", true, "Autoplay lines up songs that fit before this one ends."), ("off", false, "Nothing comes after this song."), ("all", true, "Then the queue starts over."), ("one", true, "This song repeats.")])
    func theEndSaysWhatComes(_ again: String, _ autoplay: Bool, _ words: String) {
        var all = lineup([("from", 2)], at: 1)
        all.repeat = again
        #expect(QueuePlan(all, shown: 100, beforeOpen: false, autoplay: autoplay).items.last?.kind == .rest(words))
    }

    @Test func aHundredAtATime() {
        let plan = QueuePlan(lineup([("from", 300)]), shown: 100, beforeOpen: false, autoplay: true)
        #expect(plan.items.count { $0.nth != nil } == 100)
        #expect(plan.items.last?.kind == .rest("and 199 more songs"))
    }

    /// A pulled song goes to the place it is nearest to, and all between make room, the headings too.
    @Test func aPulledSongMakesRoom() throws {
        let plan = QueuePlan(lineup([("from", 3), ("added", 3)]), shown: 100, beforeOpen: false, autoplay: true), rows = plan.rowsToCome
        func pull(_ row: Int, _ by: Double) throws -> (from: Int, to: Int) { try #require(QueuePlan.Pull(id: rows[row].id, by: by).to(plan)) }
        #expect(try pull(0, 25) == (0, 0))
        #expect(try pull(0, 27) == (0, 1))
        #expect(try pull(0, 5000) == (0, 4))
        #expect(try pull(4, -5000) == (4, 0))
        let moves = QueuePlan.Pull(id: rows[0].id, by: rows[3].top - rows[0].top).moves(plan)
        #expect(moves[rows[1].id] == -52 && moves[rows[2].id] == -52 && moves[rows[3].id] == -52 && moves[rows[4].id] == nil)
        #expect(moves["added 0"] == -52)
        #expect(moves["from 0"] == nil)
    }

    @Test func theFootSaysHowLong() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        var all = lineup([("from", 21)])
        #expect(QueueTime(all, at: 60, length: 180, now: now).left == "1 h 2 min left")
        all.repeat = "all"
        #expect(QueueTime(all, at: 60, length: 180, now: now) .left == "1 h 3 min, over and over")
        all.sleep = .afterSong
        #expect(QueueTime(all, at: 60, length: 180, now: now).left == "Stops after this song")
        all.sleep = .at(1_800_000_000 + 1800)
        #expect(QueueTime(all, at: 60, length: 180, now: now).left == "Stops in 30 min")
    }

    @Test func theMenuStaysInTheWindow() {
        let size = CGSize(width: 204, height: 214)
        #expect(AtKey.place(size, at: CGRect(x: 100, y: 100, width: 27, height: 32), in: 1280, foot: 730) == CGPoint(x: 100, y: 138))
        #expect(AtKey.place(size, at: CGRect(x: 1200, y: 600, width: 27, height: 32), in: 1280, foot: 730) == CGPoint(x: 1068, y: 380))
        #expect(AtKey.place(size, at: CGRect(x: 100, y: 100, width: 200, height: 200), in: 1280, foot: 730) == CGPoint(x: 98, y: 93))
        // No room over or under the key: as far down as it goes, and never under the clock.
        #expect(AtKey.place(CGSize(width: 190, height: 410), at: CGRect(x: 320, y: 220, width: 40, height: 44), in: 361, head: 70, foot: 640) == CGPoint(x: 163, y: 230))
        #expect(AtKey.place(CGSize(width: 190, height: 600), at: CGRect(x: 320, y: 220, width: 40, height: 44), in: 361, head: 70, foot: 640).y == 70)
    }
}

/// The same, with the engine and in a window.
@MainActor @Suite(.serialized)
struct QueueTests {
    let server = try! Server()
    let bench = Bench()

    private func app() async throws -> AppModel {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        let album: Marked<AlbumPage> = try await bench.engine.ask("album", ["id": "al-11"])
        #expect(await app.player.play(try #require(album.page?.songs), at: 0, from: .init(kind: "album", id: "al-11", name: "Orchard Letters")))
        app.player.press("play")
        _ = try await bench.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
        try await until("the queue") { app.queue.lineup.songs.count == 10 }
        return app
    }

    private func titles(_ app: AppModel) -> [String] { app.queue.plan.rowsToCome.compactMap { if case .row(_, let song, _) = $0.kind { song.title } else { nil } } }

    @Test func aSongIsPulledToAnotherPlace() async throws {
        let app = try await app(), stage = Stage(app), were = titles(app), playing = app.player.song?.id
        try await Task.sleep(for: .milliseconds(300))
        let rows = app.queue.plan.rowsToCome
        // The first to the third place.
        app.queue.pulls(from: rows[0].top + 20, to: rows[0].top + 30)
        app.queue.pulls(from: rows[0].top + 20, to: rows[2].top + 20)
        #expect(app.queue.room.count == 2)
        app.queue.letsGo()
        try await until("the move") { titles(app) != were }
        #expect(titles(app).prefix(3) == [were[1], were[2], were[0]])
        #expect(app.queue.pull == nil && app.queue.room.isEmpty)
        #expect(app.player.song?.id == playing, "Pulling plays nothing.")
        // Esc puts it back, and what the hand still does counts for nothing.
        let now = titles(app)
        app.queue.pulls(from: 100, to: 260)
        #expect(app.queue.pull != nil)
        #expect(app.shortcut(.leave))
        app.queue.pulls(from: 100, to: 300)
        #expect(app.queue.pull == nil)
        app.queue.letsGo()
        try await Task.sleep(for: .milliseconds(200))
        #expect(titles(app) == now)
        _ = stage
    }

    @Test func arrowsMoveTheSongTheKeyboardIsOn() async throws {
        let app = try await app(), were = titles(app)
        app.queue.focused = app.queue.lineup.serials[2]
        #expect(app.shortcut(.scroll(.lines(40))))
        try await until("the move") { titles(app) != were }
        #expect(titles(app).prefix(3) == [were[0], were[2], were[1]])
    }

    /// Song Radio of the song that plays: it plays on, and others follow it.
    @Test func songRadioLinesUpSongsLikeIt() async throws {
        let app = try await app()
        let song = try #require(app.player.song), serial = app.queue.lineup.serials.first
        app.player.jump(to: 5)
        app.library.radio(song)
        try await until("the radio") { app.queue.lineup.from?.kind == "radio" }
        let songs = app.queue.lineup.songs
        #expect(songs.first?.id == song.id && songs.count > 3 && app.player.song?.id == song.id && app.queue.lineup.serials.first == serial && app.player.at >= 4)
        #expect(QueuePlan.name(app.queue.lineup.from) == "\(song.title ?? "") radio" && QueuePlan.place(app.queue.lineup.from) == nil)
    }

    @Test func clearingCanBeTakenBack() async throws {
        let app = try await app(), were = titles(app)
        app.queue.clear()
        try await until("the clearing") { app.queue.lineup.songs.count == 1 && app.queue.regrets }
        #expect(app.queue.lineup.cleared == 9)
        app.queue.undoClear()
        try await until("the way back") { app.queue.lineup.songs.count == 10 }
        #expect(titles(app) == were)
        #expect(!app.queue.regrets)
    }

    /// Joey, Dec 29, 2026: "Add to playlist should be in this submenu."
    @Test func theMenuOfNowPlayingAddsToAPlaylist() async throws {
        let app = try await app()
        app.openNow()
        app.openNowMenu()
        #expect(app.menu.rows.map(\.words) == ["Go to the artist", "Go to the album", "Add to playlist", "Song credits"])
        app.menu.rows[2].act()
        try await until("the playlists") { if case .songs(1, let lists)? = app.library.asks.now { !lists.isEmpty } else { false } }
        app.library.asks.answer(nil)
        #expect(app.nowIsOpen)
    }

    @Test func theMenuPutsASongFirstAndTakesOneOut() async throws {
        let app = try await app(), were = titles(app), row = app.queue.plan.rowsToCome[4]
        app.openSongMenu(try #require(row.nth), at: row.id)
        #expect(app.menu.rows.map(\.words) == ["Play next", "Add to a playlist", "Go to the album", "Go to the artist", "Song radio", "Take out of the queue"])
        app.menu.step(.press)
        try await until("the move") { titles(app).first == were[4] }
        app.queue.takeOut(1)
        try await until("the song to go") { app.queue.lineup.songs.count == 9 }
        #expect(!titles(app).contains(were[4]))
    }

    @Test func theSleepTimerIsSet() async throws {
        let app = try await app()
        app.queue.sleep(0)
        try await until("the timer") { app.queue.lineup.sleep == .afterSong }
        app.queue.sleep(nil)
        try await until("no timer") { app.queue.lineup.sleep == nil }
    }
}
