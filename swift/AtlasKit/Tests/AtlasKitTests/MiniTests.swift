#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// The mini player: where it stands (the cases of `engine/tests/mini.rs`), and its window, behind the wallpaper where
/// nobody sees it (`tools/pages/mini-steps.js`).
@MainActor @Suite(.serialized)
struct MiniTests {
    let server = try! Server(moves: "al-1")
    let bench = Bench()
    /// A Mac's own screen, under its menu bar and above its Dock, and a second one to the left of it and higher up.
    private let own = CGRect(x: 0, y: 25, width: 1440, height: 800), second = CGRect(x: -1920, y: -400, width: 1920, height: 1055)
    private let strip = MiniPlace.Shape.strip.size, cover = MiniPlace.Shape.cover.size

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            guard Date.now.timeIntervalSince(began) < within else { throw Because(why: "\(what) did not come") }
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    @Test func itOpensWhereItWasLeftAndOnAScreen() {
        let both = [own, second], gap = MiniPlace.gap
        #expect(MiniPlace().opens(both, beside: own) == CGPoint(x: 1440 - strip.width - gap, y: 825 - strip.height - gap))
        #expect(MiniPlace().opens(both, beside: second) == CGPoint(x: -strip.width - gap, y: 655 - strip.height - gap))
        #expect(MiniPlace().opens(both, beside: nil) == MiniPlace().opens(both, beside: own) && MiniPlace().opens([], beside: nil) == nil)
        #expect(MiniPlace(at: CGPoint(x: 40, y: 60)).opens(both, beside: second) == CGPoint(x: 40, y: 60))
        #expect(MiniPlace(shape: .cover, at: CGPoint(x: -900, y: -300)).opens(both, beside: own) == CGPoint(x: -900, y: -300))
        // A part of it that was off the screen comes back onto it, and to the screen that has more of it.
        #expect(MiniPlace(at: CGPoint(x: 1400, y: 100)).opens([own], beside: own) == CGPoint(x: 1440 - strip.width, y: 100))
        #expect(MiniPlace(at: CGPoint(x: -200, y: 0)).opens([own], beside: own) == CGPoint(x: 0, y: 25))
        #expect(MiniPlace(shape: .cover, at: CGPoint(x: 100, y: 700)).opens([own], beside: own) == CGPoint(x: 100, y: 825 - cover.height))
        #expect(MiniPlace(at: CGPoint(x: -300, y: 100)).opens(both, beside: own) == CGPoint(x: -strip.width, y: 100))
        // Its screen is gone.
        #expect(MiniPlace(at: CGPoint(x: -900, y: -300)).opens([own], beside: own) == MiniPlace().opens([own], beside: own))
    }

    @Test func itGrowsAwayFromTheEdges() {
        let both = [own, second], gap = MiniPlace.gap, corner = CGPoint(x: 1440 - strip.width - gap, y: 825 - strip.height - gap)
        var mini = MiniPlace(at: corner, pinned: true)
        let grown = mini.turns(from: corner, both)
        #expect(grown == CGPoint(x: 1440 - cover.width - gap, y: 825 - cover.height - gap) && mini == MiniPlace(shape: .cover, at: grown, pinned: true))
        #expect(mini.turns(from: grown, both) == corner && mini.shape == .strip)
        func turned(_ x: Double, _ y: Double, _ screens: [CGRect]) -> CGPoint {
            var mini = MiniPlace(at: CGPoint(x: x, y: y))
            return mini.turns(from: CGPoint(x: x, y: y), screens)
        }
        #expect(turned(10, 40, both) == CGPoint(x: 10, y: 40))
        #expect(turned(300, 200, [CGRect(x: 0, y: 0, width: 800, height: 430)]) == CGPoint(x: 380, y: 0))
        #expect(turned(20, 20, [CGRect(x: 5, y: 7, width: 200, height: 200)]) == CGPoint(x: 5, y: 7))
        #expect(turned(20, 20, []) == CGPoint(x: 20, y: 20))
    }

    @Test func howItWasLeftIsKept() {
        for mini in [MiniPlace(), MiniPlace(shape: .cover, at: CGPoint(x: -12.5, y: 300)), MiniPlace(at: CGPoint(x: 4, y: 5), pinned: true)] { #expect(MiniPlace.read(mini.kept) == mini) }
        for broken in [nil, "", "no", "[]", #"{"shape":"round","x":"1"}"#] { #expect(MiniPlace.read(broken) == MiniPlace()) }
    }

    private func open(_ songs: [String] = ["s-1", "s-2"]) async throws -> (AppModel, Stage) {
        MovingFilm.movesCovered = true
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        app.screen.window = stage.window
        app.mini.level = stage.window.level
        app.mini.keeps = { _ in }
        await app.start()
        var all: [Song] = []
        for id in songs { all.append(try await bench.engine.ask("song", ["id": .text(id)])) }
        #expect(await app.player.play(all, at: 0))
        try await until("the music") { app.player.shown.goes }
        return (app, stage)
    }

    @Test func itsKeysAreThePlayers() async throws {
        let (app, stage) = try await open(), mini = app.mini
        #expect(!mini.isOpen)
        app.toggleMini()
        let window = try #require(mini.window)
        #expect(mini.isOpen && window.frame.size == mini.place.shape.size && !window.canBecomeMain && window.canBecomeKey)
        #expect(window.styleMask.contains(.nonactivatingPanel) && !window.hidesOnDeactivate && window.level == stage.window.level)
        func key(_ code: UInt16, _ flags: NSEvent.ModifierFlags = []) -> Bool {
            KeyWatch.took(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: window.windowNumber, context: nil, characters: " ", charactersIgnoringModifiers: " ", isARepeat: false, keyCode: code)!, app)
        }
        #expect(mini.song?.id == "s-1" && mini.goes && mini.can.play && mini.can.next)
        #expect(key(49))
        try await until("the pause") { !mini.goes }
        mini.press(.play)
        try await until("the music") { mini.goes }
        #expect(key(124, .command))
        try await until("the next song") { mini.song?.id == "s-2" }
        #expect(!key(3) && !app.room.wanted, "The large window's own keys do nothing here.")
        try await until("the sound") { mini.jumps && mini.length > 40 }
        mini.jump(to: 30)
        #expect(mini.at == 30)
        // Its pin, which has the Mac leave it where it is when ATLAS is hidden.
        #expect(window.canHide)
        mini.pin()
        #expect(!window.canHide && mini.place.pinned)
        mini.pin()
        #expect(window.canHide)
        app.toggleMini()
        #expect(!mini.isOpen && mini.window == nil && !window.isVisible)
        stage.settle()
    }

    @Test func itTakesItsOtherFormInPlace() async throws {
        let (app, stage) = try await open(), mini = app.mini
        app.toggleMini()
        let window = try #require(mini.window), before = window.frame, first = mini.place.shape
        mini.turn(calm: false)
        #expect(mini.isTurning)
        try await until("the other form") { !mini.isTurning }
        #expect(mini.place.shape == first.other && window.frame.size == first.other.size && window.screen?.visibleFrame.contains(window.frame) == true)
        mini.turn(calm: true)
        try await until("the first form") { !mini.isTurning }
        #expect(window.frame == before)
        mini.close()
        stage.settle()
    }

    /// With it open, closing the large window only puts it out of sight. The music goes on, and closing the small one brings
    /// it back.
    @Test func theLargeWindowOnlyGoesOutOfSight() async throws {
        let (app, stage) = try await open(), mini = app.mini, large = stage.window
        let own = Own()
        large.delegate = own
        app.toggleMini()
        #expect(large.delegate !== own && large.delegate?.windowShouldClose?(large) == false && !large.isVisible && app.player.shown.goes)
        // What it does not know itself goes on to the window's own delegate.
        large.delegate?.windowDidResize?(Notification(name: NSWindow.didResizeNotification))
        #expect(own.heard == 1)
        mini.back()
        #expect(large.isVisible && !mini.isOpen && large.delegate === own)
        #expect(large.delegate?.windowShouldClose?(large) == true)
        app.toggleMini()
        _ = large.delegate?.windowShouldClose?(large)
        #expect(!large.isVisible)
        mini.close()
        #expect(large.isVisible)
        stage.settle()
    }

    /// A press on the Dock's icon finds the large window, also when it is out of sight.
    @Test func theDockBringsItBack() async throws {
        let (app, stage) = try await open(), mini = app.mini, large = stage.window
        #expect(!mini.reopens())
        app.toggleMini()
        _ = large.delegate?.windowShouldClose?(large)
        #expect(!large.isVisible && mini.reopens() && large.isVisible && mini.isOpen && !mini.reopens())
        mini.close()
        stage.settle()
    }

    /// The moving cover on it stands still with the music.
    @Test func itsCoverRestsWithTheMusic() async throws {
        let (app, stage) = try await open(), mini = app.mini
        app.toggleMini()
        let window = try #require(mini.window)
        func films(_ view: NSView) -> [MovingFilm] { ((view as? MovingHost)?.film.map { [$0] } ?? []) + view.subviews.flatMap(films) }
        try await until("the cover to move") { films(window.contentView!).first?.isPlaying == true }
        let film = try #require(films(window.contentView!).first)
        app.player.press("play")
        try await until("it to stand still") { !film.isPlaying }
        #expect(films(window.contentView!).first === film, "It stays, and only stops.")
        app.player.press("play")
        try await until("it to go on") { film.isPlaying }
        mini.close()
        stage.settle()
    }

    /// The rest of a pull counts for nothing once another song has come under it.
    @Test func aHandThatHeldTheSongBeforeHoldsNothing() {
        var hand = LineHand()
        func lost(_ at: CGPoint) -> Bool { hand.isLost(at) }
        let here = CGPoint(x: 90, y: 4), there = CGPoint(x: 20, y: 5)
        #expect(!lost(here) && !lost(here))
        hand.loses()
        #expect(lost(here) && lost(here))
        #expect(!lost(there), "Another pull counts, also when the one before never ended.")
        hand.loses()
        hand.ends()
        #expect(!lost(there))
    }

    private final class Own: NSObject, NSWindowDelegate {
        var heard = 0
        func windowShouldClose(_ window: NSWindow) -> Bool { true }
        func windowDidResize(_ note: Notification) { heard += 1 }
    }
}
#endif
