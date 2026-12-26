import SwiftUI
import Testing
@testable import AtlasKit

/// What moves with the song is moved beside SwiftUI (`SongSteps`).
@MainActor @Suite struct SongStepsTests {
    let bench: Bench
    init() throws { bench = try Bench() }

    private func tell(_ player: Player, _ turn: Int, at: Double, length: Double = 200) throws {
        var shown = Shown()
        (shown.turn, shown.at, shown.length) = (turn, at, length)
        player.took(try JSONDecoder().decode(News.self, from: Data("{\"player\":\(String(decoding: JSONEncoder().encode(shown), as: UTF8.self))}".utf8)))
    }

    /// As it was drawn before: a bar counts as heard from the moment that the mark has reached its middle, and the line after
    /// the bars up to the mark.
    @Test func theCutIsWhereTheBarsWereCut() {
        for bars in [0, 1, 7, 40] {
            for half in 0...260 {
                let here = Double(half) / 2, heard = (0..<bars).filter { Double($0) * 3 + 1 <= here }.count, rest = Double(bars) * 3
                #expect(WaveBars.cut(here, bars: bars) == (here > rest ? here : Double(heard) * 3), "\(bars) bars, the mark at \(here)")
            }
        }
    }

    @Test func eachStepIsHeardUntilItIsStopped() async throws {
        let player = Player(engine: bench.engine), steps = SongSteps()
        var heard: [Double] = []
        steps.follow(player) { heard.append(player.stands) }
        for (turn, at) in [(1, 1.5), (2, 2.5), (3, 7)] {
            try tell(player, turn, at: at)
            let until = ContinuousClock.now + .seconds(5)
            while heard.last != at, ContinuousClock.now < until { try await Task.sleep(for: .milliseconds(5)) }
        }
        #expect(heard == [1.5, 2.5, 7])
        steps.stop()
        try tell(player, 4, at: 9)
        try await Task.sleep(for: .milliseconds(100))
        #expect(heard == [1.5, 2.5, 7])
    }

    /// The line on the queue's card and on the iPhone's row, with no view made anew.
    @Test func theLineGoesOnWithTheSong() async throws {
        let player = Player(engine: bench.engine)
        try tell(player, 1, at: 50)
        let line = HowFar.Host(frame: CGRect(x: 0, y: 0, width: 300, height: 2))
        line.player = player
        line.steps.follow(player) { [weak line] in line?.draw() }
        line.draw()
        #expect(line.root.sublayers?.first?.frame.width == 75)
        try tell(player, 2, at: 100)
        let until = ContinuousClock.now + .seconds(5)
        while line.root.sublayers?.first?.frame.width != 150, ContinuousClock.now < until { try await Task.sleep(for: .milliseconds(5)) }
        #expect(line.root.sublayers?.first?.frame.width == 150)
    }

    /// The bars are layers in a view of their own now, which must not take the presses that are for the slider. In the whole
    /// window, with a mouse that only it hears of.
    @Test func aPullOnTheWaveformStillJumps() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        let song: Song = try await bench.engine.ask("song", ["id": "s-1"])
        #expect(await app.player.play([song], at: 0))
        func until(_ what: String, _ isSo: () -> Bool) async throws {
            let end = ContinuousClock.now + .seconds(10)
            while !isSo() { try #require(ContinuousClock.now < end, "waited for \(what)"); try await Task.sleep(for: .milliseconds(10)) }
        }
        try await until("the sound") { app.player.shown.moves && app.player.shown.can_jump }
        let stage = Stage(app), window = stage.window
        func find(_ view: NSView) -> WaveBars.Host? { view as? WaveBars.Host ?? view.subviews.lazy.compactMap(find).first }
        try await until("the waveform") { window.contentView.flatMap(find).map { $0.bounds.width > 0 } ?? false }
        let bars = try #require(window.contentView.flatMap(find)), place = bars.convert(bars.bounds, to: nil)
        func mouse(_ type: NSEvent.EventType, _ part: Double) async throws {
            window.sendEvent(try #require(NSEvent.mouseEvent(with: type, location: CGPoint(x: place.minX + 1 + part * (place.width - 2), y: place.midY), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)))
            try await Task.sleep(for: .milliseconds(30))
        }
        let length = app.player.shown.length
        try await mouse(.leftMouseDown, 0.2)
        try await mouse(.leftMouseDragged, 0.4)
        try await mouse(.leftMouseDragged, 0.6)
        // The mark is under the hand while the song goes on where it was.
        #expect(abs((bars.held ?? 0) - 0.6 * length) < 2 && app.player.jumped == 0)
        try await mouse(.leftMouseUp, 0.6)
        try await until("the jump") { app.player.jumped == 1 }
        #expect(abs(app.player.stands - 0.6 * length) < 3)
        try await until("the mark on its own again") { bars.held == nil }
    }
}
