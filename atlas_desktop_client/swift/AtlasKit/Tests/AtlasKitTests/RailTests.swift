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

    /// Held on a key for long it is a press like any other, also on the one that is on. From there it can be slid without going far first.
    @Test(.mouse) func aLongHoldIsAPress() async throws {
        let sliding = Sliding(), pressed = Pressed(), stage = Stage(NSHostingView(rootView: Keys(pressed: pressed).environment(\.sliding, sliding)), size: CGSize(width: 400, height: 200), front: true)
        try await Task.sleep(for: .milliseconds(100))
        for nth in [1, 1] {
            try await mouse(stage, .leftMouseDown, x(nth))
            try await Task.sleep(for: .milliseconds(400))
            try await mouse(stage, .leftMouseUp, x(nth))
            try await Task.sleep(for: .milliseconds(60))
        }
        #expect(pressed.all == [1, 1])
        // Up and down it stays on its key, and then it goes along them.
        try await mouse(stage, .leftMouseDown, x(0)); try await mouse(stage, .leftMouseDragged, x(0), 110)
        try await Task.sleep(for: .milliseconds(400))
        try await mouse(stage, .leftMouseDragged, x(3), 110); try await mouse(stage, .leftMouseUp, x(3), 110)
        #expect(pressed.all == [1, 1, 3])
        // Escape ends it, and the next one is as ever.
        try await mouse(stage, .leftMouseDown, x(3)); try await mouse(stage, .leftMouseDragged, x(1))
        #expect(sliding.leaves() && !sliding.leaves())
        try await mouse(stage, .leftMouseDragged, x(0)); try await mouse(stage, .leftMouseUp, x(0))
        #expect(pressed.all == [1, 1, 3] && !sliding.leaves())
        try await slides(stage, from: x(3), to: x(0))
        #expect(pressed.all == [1, 1, 3, 0])
    }

    /// The tabs of the header, and a setting with several keys: the light is only there while somebody slides.
    @Test(.mouse, .enabled(if: Bench.isNewLook)) func theTabsAndASetting() async throws {
        let server = try Server(), bench = Bench()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app, front: true), was = stage.window.frame
        await app.start()
        app.library.go(.playlists)
        try await until("the playlists") { app.library.here?.place == .playlists && app.library.here?.isDrawn == true }
        try await Task.sleep(for: .milliseconds(900))
        for x in [682.0, 670, 600, 513] { try await mouse(stage, x == 682 ? .leftMouseDown : .leftMouseDragged, x, 828 - 38) }
        try await Task.sleep(for: .milliseconds(400))
        try stage.keep("slide-tabs")
        try await mouse(stage, .leftMouseUp, 513, 828 - 38)
        try await Task.sleep(for: .milliseconds(300))
        #expect(app.library.here?.place == Tab.explore.place)
        app.settings.open(.settings)
        try await Task.sleep(for: .milliseconds(600))
        for kind in [NSEvent.EventType.leftMouseDown, .leftMouseUp] { try await mouse(stage, kind, 91, 828 - 408) }
        try await Task.sleep(for: .milliseconds(900))
        let look = app.tabLook
        for x in [680.0, 690, 740, 775] { try await mouse(stage, x == 680 ? .leftMouseDown : .leftMouseDragged, x, 828 - 177) }
        try await Task.sleep(for: .milliseconds(400))
        try stage.keep("slide-setting")
        try await mouse(stage, .leftMouseUp, 775, 828 - 177)
        try await Task.sleep(for: .milliseconds(300))
        #expect(app.tabLook == .icons)
        app.tabLook = look
        #expect(stage.window.frame == was)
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
        let slide = Slide(), ids = [UUID(), UUID(), UUID()], keys: [SlidKey] = [.init(id: ids[0], act: {}), .init(id: ids[1], act: {}), .init(id: ids[2], act: nil)]
        for nth in 0..<3 { slide.places[ids[nth]] = CGRect(x: 4 + 50 * Double(nth), y: 4, width: 50, height: 40) }
        func to(_ x: Double, _ y: Double = 20, isCalm: Bool = false) { slide.moves(to: CGPoint(x: x, y: y), over: keys, isCalm: isCalm) }
        to(29)
        #expect(slide.isNew && slide.over == ids[0] && slide.light?.midX == 29 && slide.grows(ids[0]) > 1.13 && slide.grows(ids[1]) == 1)
        to(50)
        #expect(!slide.isNew && slide.over == ids[0] && slide.light?.midX == 50 && slide.grows(ids[0]) > slide.grows(ids[1]) && slide.grows(ids[1]) > 1)
        // Past the end it gives a little.
        to(9)
        #expect(slide.over == ids[0] && abs((slide.light?.midX ?? 0) - 26.6) < 0.01)
        // On one that can do nothing now, and off the keys.
        to(130)
        #expect(slide.over == nil && slide.isOn)
        to(70, isCalm: true)
        #expect(slide.over == ids[1] && slide.light?.midX == 79)
        to(70, 120)
        #expect(slide.over == nil && slide.grows(ids[1]) == 1)
        slide.ends(stays: true)
        #expect(!slide.isOn && slide.light != nil)
        slide.ends(stays: false)
        #expect(slide.light == nil)
    }

    /// The key under the mouse goes while it is held: neither the one that has its place now is pressed, nor one that is not there.
    @Test(.mouse) func aKeyThatGoesIsNotPressed() async throws {
        let some = Some(), stage = Stage(NSHostingView(rootView: Fewer(some: some)), size: CGSize(width: 400, height: 200), front: true)
        try await Task.sleep(for: .milliseconds(100))
        try await mouse(stage, .leftMouseDown, x(0)); try await mouse(stage, .leftMouseDragged, x(2)); try await mouse(stage, .leftMouseDragged, x(3))
        some.all = [0, 1]
        try await Task.sleep(for: .milliseconds(200))
        try await mouse(stage, .leftMouseUp, x(3))
        #expect(some.pressed.isEmpty)
        // Slid to, the gap before a key is not part of it, and its menu's place stands still.
        some.all = [0, 1, 2]
        try await Task.sleep(for: .milliseconds(200))
        try await slides(stage, from: 160, to: 280)
        #expect(some.pressed == [2])
    }

    @Observable final class Some { var all = [0, 1, 2, 3]; var pressed: [Int] = [] }
    private struct Fewer: View {
        let some: Some
        var body: some View {
            Rail(at: nil, wide: 60) {
                ForEach(some.all, id: \.self) { nth in Color.white.frame(width: 60, height: 40).slidTo { some.pressed.append(nth) } }
            }
            .frame(width: 400, height: 200)
        }
    }

    /// The Edit key of a folder opens a menu at its place. That place is not to grow, or the menu goes at once.
    @Test(.mouse, .enabled(if: Bench.isNewLook)) func aMenuOpensUnderTheGlass() async throws {
        let server = try Server(), bench = Bench()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app, front: true)
        await app.start()
        app.library.go(.folder("f-1"))
        try await until("the folder") { app.library.here?.place == .folder("f-1") && app.library.here?.isDrawn == true }
        try await Task.sleep(for: .milliseconds(900))
        for (kind, x) in [(NSEvent.EventType.leftMouseDown, 62.0), (.leftMouseDragged, 90), (.leftMouseDragged, 150), (.leftMouseDragged, 193)] { try await mouse(stage, kind, x, 828 - 247) }
        try await Task.sleep(for: .milliseconds(400))
        try stage.keep("slide-folder")
        try await mouse(stage, .leftMouseUp, 193, 828 - 247)
        try await Task.sleep(for: .milliseconds(600))
        #expect(app.menu.key == "folder" && app.menu.box != nil)
    }
}
