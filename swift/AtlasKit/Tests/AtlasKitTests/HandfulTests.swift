import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// Several songs of a list at once (Joey, Dec 30, 2026).
@MainActor @Suite(.serialized) struct HandfulTests {
    private func open(_ place: Place) async throws -> AppModel {
        let server = try Server(), bench = Bench()
        #expect(try await bench.signIn(server).signed_in)
        bench.engine.report(true)
        let app = AppModel(engine: bench.engine)
        (kept.server, kept.bench) = (server, bench)
        await app.start()
        _ = try await bench.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
        app.library.go(place)
        try await until("the page") { app.library.here?.place == place && app.library.here?.isDrawn == true }
        return app
    }
    private final class Kept { var server: Server?, bench: Bench? }
    private let kept = Kept()

    private func shelf(_ many: Int) -> SongShelf {
        let shelf = SongShelf()
        shelf.fill((0..<many).map { Song(id: "s\($0)", title: "Song \($0)") })
        return shelf
    }

    @Test func clicksPickAndLift() {
        let handful = Handful(), shelf = shelf(8)
        handful.sees(shelf)
        func at(_ nth: Int) -> Handful.One { .init(shelf: shelf.id, at: nth) }
        func places() -> [Int] { handful.picked.keys.map(\.at).sorted() }
        // A plain one plays while nothing is picked.
        #expect(!handful.takes(at(1), []) && !handful.isOn)
        #expect(handful.takes(at(1), .command) && handful.takes(at(4), .shift) && places() == [1, 2, 3, 4])
        #expect(handful.takes(at(2), []) && places() == [1, 3, 4])
        #expect(handful.takes(at(0), .shift) && places() == [0, 1, 2, 3, 4])
        // They come in the order of the page.
        #expect(handful.songs.all.map(\.id) == ["s0", "s1", "s2", "s3", "s4"])
        // What is folded away is not picked with the rest.
        shelf.folded = [0: [5, 6]]
        #expect(handful.takeAll() && places() == [0, 1, 2, 3, 4, 7])
        // Where another song stands now it is let go.
        shelf.fill((0..<8).map { Song(id: $0 == 3 ? "new" : "s\($0)", title: "") })
        handful.sees(shelf)
        #expect(places() == [0, 1, 2, 4, 7])
        handful.leaves(shelf)
        #expect(!handful.isOn && handful.out == nil)
    }

    /// The lists of the history are taken away while they are out of sight, and drawn anew.
    @Test func aListThatComesBackHasItsSongsStillPicked() {
        let handful = Handful(), songs = (0..<4).map { Song(id: "s\($0)", title: "") }
        func drawn() -> SongShelf { let shelf = SongShelf("most"); shelf.fill(songs, isShort: true); handful.sees(shelf); return shelf }
        let first = drawn(), one = Handful.One(shelf: first.id, at: 2)
        handful.turn(one)
        handful.leaves(first)
        #expect(handful.isOn && handful.songs.all.map(\.id) == ["s2"])
        // The new one may be there before the old one is gone.
        let second = drawn(), third = drawn()
        handful.leaves(second)
        #expect(handful.has(one) && handful.takes(one, []) && !handful.isOn)
        handful.leaves(third)
        #expect(!handful.takeAll())
    }

    @Test func aPullPicksFromTheFirstToTheOneUnderIt() {
        let handful = Handful(), shelf = shelf(8)
        handful.sees(shelf)
        func places() -> [Int] { handful.picked.keys.map(\.at).sorted() }
        func pull(_ from: Int, _ to: Double) {
            handful.pulls(shelf, from: CGPoint(x: 50, y: Double(from) * 50 + 25), to: CGPoint(x: 50, y: to * 50 + 25))
            for nth in 0..<8 { handful.spots[.song(.init(shelf: shelf.id, at: nth))] = CGRect(x: 0, y: nth * 50, width: 300, height: 50) }
            handful.pulls(shelf, from: CGPoint(x: 50, y: Double(from) * 50 + 25), to: CGPoint(x: 50, y: to * 50 + 25))
        }
        pull(2, 5)
        #expect(places() == [2, 3, 4, 5])
        // Back over them they are let go again, and past the first it goes the other way.
        pull(2, 3)
        #expect(places() == [2, 3])
        pull(2, 0)
        #expect(places() == [0, 1, 2])
        handful.ends()
        #expect(places() == [0, 1, 2] && !handful.isPulled && handful.spots.isEmpty)
        // More of them, and Escape: that pull counts for nothing, also what the hand still does.
        pull(6, 7)
        #expect(places() == [0, 1, 2, 6, 7])
        #expect(handful.cancel() && places() == [0, 1, 2])
        pull(6, 7)
        #expect(places() == [0, 1, 2] && !handful.cancel())
        handful.ends()
        // Begun on one that is picked, it lifts.
        pull(1, 7)
        #expect(places() == [0])
        handful.ends()
    }

    @Test(.mouse) func withTheMouseInAPlaylist() async throws {
        let app = try await open(.playlist("p-1")), stage = Stage(app, front: true), handful = app.library.handful
        try await until("the rows") { app.library.pulls?.rows.count ?? 0 >= 6 }
        try await Task.sleep(for: .milliseconds(600))
        let pulls = try #require(app.library.pulls)
        func y(_ row: Int) -> Double { let box = pulls.rows[row]!; return pulls.top + (box.lowerBound + box.upperBound) / 2 }
        func mouse(_ kind: NSEvent.EventType, _ row: Int, x: Double = 300, _ flags: NSEvent.ModifierFlags = []) async throws {
            let event = try #require(NSEvent.mouseEvent(with: kind, location: CGPoint(x: x, y: 828 - y(row)), modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: stage.window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
            // The other button is heard by the app, before the window.
            if kind == .rightMouseDown || flags.contains(.control) { NSApp.sendEvent(event) } else { stage.window.sendEvent(event) }
            try await Task.sleep(for: .milliseconds(40))
            stage.settle()
        }
        func click(_ row: Int, x: Double = 300, _ flags: NSEvent.ModifierFlags = []) async throws { try await mouse(.leftMouseDown, row, x: x, flags); try await mouse(.leftMouseUp, row, x: x, flags) }
        func places() -> [Int] { handful.picked.keys.map(\.at).sorted() }

        try stage.keep("handful-none")
        try await mouse(.leftMouseDown, 1)
        for row in [1, 2, 3] { try await mouse(.leftMouseDragged, row, x: 310) }
        try await until("the pull") { places() == [1, 2, 3] }
        try await mouse(.leftMouseUp, 3)
        try await until("the end of it") { !handful.isPulled }
        #expect(places() == [1, 2, 3] && app.player.song == nil)
        try await click(4, .command)
        try await click(2)
        #expect(places() == [1, 3, 4] && app.player.song == nil)
        // The number still moves a song, and a press on it picks.
        try await click(0, x: 64)
        #expect(places() == [0, 1, 3, 4])
        try await click(2, .shift)
        #expect(places() == [0, 1, 2, 3, 4])
        try await Task.sleep(for: .milliseconds(500))
        try stage.keep("handful")
        #expect(app.handfulDoes.map(\.sign) == ["playNext", "playLast", "listAdd", "bin"])

        // On the bar the other button is not for the song under it.
        let bar = try #require(app.floating["handful"])
        #expect(!app.isOnTop(CGPoint(x: bar.midX, y: bar.midY)) && app.isOnTop(CGPoint(x: 300, y: y(1))) && app.handfulIsHigh == 66)

        // The other button: for all of them on one that is picked, and for that one alone elsewhere.
        try await mouse(.rightMouseDown, 1)
        try await until("the menu") { app.menu.key != nil }
        #expect(app.menu.rows.map(\.words) == ["Play", "Play next", "Add to queue", "Add to a playlist", "Take out of the playlist", "Let them go"])
        app.menu.close()
        try await Task.sleep(for: .milliseconds(300))
        try await click(4)
        #expect(places() == [0, 1, 2, 3])
        try await mouse(.rightMouseDown, 4)
        try await until("the menu") { app.menu.key != nil }
        #expect(app.menu.rows.map(\.words).prefix(5) == ["Play", "Play next", "Add to queue", "Add to a playlist", "Take out of the playlist"])
        #expect(app.menu.rows.map(\.words).contains("Go to the album") && app.menu.rows.last?.words == "Pick several")
        try await Task.sleep(for: .milliseconds(300))
        try stage.keep("handful-menu")
        app.menu.close()

        // A click with Control is the same.
        try await Task.sleep(for: .milliseconds(300))
        try await mouse(.leftMouseDown, 4, .control)
        try await until("the menu") { app.menu.key != nil }
        #expect(places() == [0, 1, 2, 3])
        app.menu.close()

        #expect(app.shortcut(.leave) && !handful.isOn && app.shortcut(.all) && handful.picked.count == 14)
        app.handfulDoes[1].act()
        try await until("the queue") { app.queue.lineup.songs.count == 14 && !handful.isOn }
        // Another page has none of them.
        _ = app.shortcut(.all)
        app.library.go(.album("al-1"))
        try await until("the album") { app.library.here?.place == .album("al-1") && !handful.isOn }
    }

    /// Against the pretend server: out of the playlist, and back to where they were.
    @Test func takenOutAndPutBack() async throws {
        let app = try await open(.playlist("p-1")), stage = Stage(app), handful = app.library.handful
        func ids() -> [String] { if case .list(let told)? = app.library.here?.content { told.tracks.map(\.id) } else { [] } }
        let was = ids()
        #expect(app.shortcut(.all) && handful.picked.count == was.count)
        for one in handful.picked.keys where ![1, 4, 5].contains(one.at) { handful.turn(one) }
        #expect(app.shortcut(.takeOut))
        try await until("three less") { ids().count == was.count - 3 && !handful.isOn }
        #expect(ids() == was.enumerated().filter { ![1, 4, 5].contains($0.offset) }.map(\.element))
        #expect(handful.note?.words == "3 songs taken out")
        try await Task.sleep(for: .milliseconds(500))
        try stage.keep("handful-out")
        #expect(app.shortcut(.undo) && handful.note == nil)
        try await until("all of them") { ids() == was }
    }

    @Test func theDockHasThePlayersKeys() async throws {
        let app = try await open(.album("al-1")), bench = try #require(kept.bench)
        #expect(app.dockMenu().items.map(\.title) == ["Previous", "Play", "Next"] && app.dockMenu().items.allSatisfy { !$0.isEnabled })
        #expect(await app.player.play(try await bench.songs(["s-1", "s-2"]), at: 0))
        try await until("the song") { app.player.song != nil && app.player.shown.keys.play.sign == "pause" }
        func press(_ one: NSMenuItem) { _ = one.target?.perform(one.action, with: one) }
        let menu = app.dockMenu(), song = try #require(app.player.song)
        #expect(menu.items.first?.title == song.title && menu.items.suffix(3).map(\.title) == ["Previous", "Pause", "Next"])
        press(menu.items[menu.items.count - 2])
        try await until("it to stand") { app.dockMenu().items.contains { $0.title == "Play" } }
        let next = app.dockMenu()
        press(next.items[next.items.count - 1])
        try await until("the next") { app.player.song?.id != song.id }
    }
}
