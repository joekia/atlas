import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// The colours behind a box come up where they stand. On Joey's iPhone they grew out of its middle, from nothing (Dec 31, 2026):
/// the round clip of the new look goes with the size of what is in it, and that was nothing until the colours were read.
@MainActor @Suite(.serialized) struct LightTests {
    @Test(.mouse) func aLightDoesNotGrow() async throws {
        let server = try Server(), bench = Bench()
        #expect(try await bench.signIn(server).signed_in)
        let covers = Covers(engine: bench.engine)
        // They come at once, then: what is looked at is how the light comes up.
        _ = await covers.shades(["al-1"])
        // The grey under it is there for the picture: a black one counts as none.
        let light = VStack(spacing: 0) { BoxLight(covers: covers, of: ["al-1"], isQuick: false).inBox().frame(width: 300, height: 200).background(.black); LinearGradient(colors: [.black, .white], startPoint: .leading, endPoint: .trailing) }
        let stage = Stage(NSHostingView(rootView: light), size: CGSize(width: 300, height: 260))
        var grows = 0, seen: [(Double, Double)] = []
        let start = ContinuousClock.now
        while ContinuousClock.now - start < .seconds(1.5) {
            let read = NSBitmapImageRep(cgImage: try stage.picture()), scale = read.pixelsWide / 300
            func bright(_ x: Int, _ y: Int) -> Double { read.colorAt(x: x * scale, y: y * scale).map { $0.redComponent + $0.greenComponent + $0.blueComponent } ?? 0 }
            // Near the edge, and in the middle.
            let edge = max(bright(12, 100), bright(288, 100), bright(150, 8), bright(150, 192)), middle = max(bright(150, 100), bright(130, 90), bright(170, 110))
            seen.append((edge, middle))
            if middle > 0.02, edge < 0.005 { grows += 1 }
            try await Task.sleep(for: .milliseconds(16))
        }
        #expect(seen.last!.0 > 0.02 && seen.last!.1 > 0.02, "no light came: \(seen.last!)")
        #expect(grows == 0, "it was in the middle only, \(grows) times of \(seen.count)")
    }
}
