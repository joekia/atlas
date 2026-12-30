import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// Keys on one ground that a finger or the mouse can slide along.
@MainActor @Suite(.serialized) struct RailTests {
    @Observable final class Pressed { var at: Int? = 0; var all: [Int] = [] }

    private struct Keys: View {
        let pressed: Pressed
        var body: some View {
            Rail(at: pressed.at, wide: 60, gap: 0) {
                ForEach(0..<4, id: \.self) { nth in
                    Button { press(nth) } label: { Color.white.frame(width: 60, height: 40).contentShape(.rect) }.buttonStyle(KeyStyle()).slidTo(nth != 2) { press(nth) }
                }
            }
            .frame(width: 400, height: 200)
        }
        private func press(_ nth: Int) { pressed.at = nth; pressed.all.append(nth) }
    }

    /// The keys begin at 76, 60 wide each, and stand in the middle of 200.
    private func x(_ nth: Int) -> Double { 76 + 4 + 60 * Double(nth) + 30 }

    private func mouse(_ stage: Stage, _ kind: NSEvent.EventType, _ x: Double, _ y: Double = 100) async throws {
        stage.window.sendEvent(try #require(NSEvent.mouseEvent(with: kind, location: CGPoint(x: x, y: y), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: stage.window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)))
        try await Task.sleep(for: .milliseconds(20))
        stage.settle()
    }

    private func slides(_ stage: Stage, from: Double, to: Double, y: Double = 100) async throws {
        try await mouse(stage, .leftMouseDown, from)
        for step in 1...6 { try await mouse(stage, .leftMouseDragged, from + (to - from) * Double(step) / 6, 100 + (y - 100) * Double(step) / 6) }
        try await mouse(stage, .leftMouseUp, to, y)
        try await Task.sleep(for: .milliseconds(60))
    }

    @Test(.mouse) func whereItIsLetGoIsPressed() async throws {
        let pressed = Pressed(), stage = Stage(NSHostingView(rootView: Keys(pressed: pressed)), size: CGSize(width: 400, height: 200), front: true)
        try await Task.sleep(for: .milliseconds(100))
        // A press as anywhere.
        try await mouse(stage, .leftMouseDown, x(1)); try await mouse(stage, .leftMouseUp, x(1))
        #expect(pressed.all == [1])
        // Along the keys, once and not twice: the key it began on is not pressed.
        try await slides(stage, from: x(1), to: x(3))
        #expect(pressed.all == [1, 3])
        // Off the keys, on one that can do nothing now, and on the one that is on: nothing is pressed.
        try await slides(stage, from: x(3), to: x(0), y: 190)
        try await slides(stage, from: x(0), to: x(2))
        try await slides(stage, from: x(0), to: x(3))
        #expect(pressed.all == [1, 3])
        try await slides(stage, from: x(3), to: x(0))
        #expect(pressed.all == [1, 3, 0])
    }

    /// The player's keys and the tools of Playlists in the whole window, held halfway: to be looked at, and let go.
    @Test(.mouse, .enabled(if: Bench.isNewLook)) func inTheApp() async throws {
        let server = try Server(), bench = Bench()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app, front: true)
        await app.start()
        app.library.go(.playlists)
        try await until("the playlists") { app.library.here?.place == .playlists && app.library.here?.isDrawn == true }
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        try await Task.sleep(for: .milliseconds(900))
        func held(_ name: String, _ all: [Double], y: Double) async throws {
            try await mouse(stage, .leftMouseDown, all[0], 828 - y)
            for x in all.dropFirst() { try await mouse(stage, .leftMouseDragged, x, 828 - y) }
            try await Task.sleep(for: .milliseconds(400))
            try stage.keep("slide-\(name)")
        }
        let queue = app.isOn(.queue)
        try await held("bar", [1176, 1160, 1122], y: 778)
        try await held("bar-at", [1122, 1068], y: 778)
        try await mouse(stage, .leftMouseUp, 1068, 50)
        try await Task.sleep(for: .milliseconds(600))
        try stage.keep("slide-bar-done")
        #expect(app.isOn(.lyrics) && !(queue && app.isOn(.queue)))
        app.press(.lyrics)
        try await Task.sleep(for: .milliseconds(600))
        try await held("tools", [62, 75, 102, 124], y: 217)
        try await mouse(stage, .leftMouseUp, 124, 500)
    }

    @Test func theLightGoesWithTheFinger() {
        var slide = Slide()
        for nth in 0..<3 { slide.keys.places[nth] = CGRect(x: 4 + 50 * Double(nth), y: 4, width: 50, height: 40) }
        let can = [true, true, false]
        slide.moves(to: CGPoint(x: 29, y: 20), over: can)
        #expect(slide.isNew && slide.over == 0 && slide.light?.midX == 29 && slide.grows(0) > 1.13 && slide.grows(1) == 1)
        slide.moves(to: CGPoint(x: 50, y: 20), over: can)
        #expect(!slide.isNew && slide.over == 0 && slide.light?.midX == 50 && slide.grows(0) > slide.grows(1) && slide.grows(1) > 1)
        // Past the end it gives a little.
        slide.moves(to: CGPoint(x: 9, y: 20), over: can)
        #expect(slide.over == 0 && abs((slide.light?.midX ?? 0) - 26.6) < 0.01)
        slide.moves(to: CGPoint(x: 130, y: 20), over: can)
        #expect(slide.over == nil)
        slide.moves(to: CGPoint(x: 70, y: 20), over: can, isCalm: true)
        #expect(slide.over == 1 && slide.light?.midX == 79)
        slide.moves(to: CGPoint(x: 70, y: 120), over: can)
        #expect(slide.over == nil)
        slide.ends()
        #expect(slide.x == nil && slide.over == nil)
    }
}
