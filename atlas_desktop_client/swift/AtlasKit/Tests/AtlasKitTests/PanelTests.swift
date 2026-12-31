import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// What stands beside the page: nothing dark sticks out behind its round corners, and over the map there is one grey (Joey, Dec 30,
/// 2026: "Two different greys are overlapping?", "the borders are not respective of the new rounded ones").
@MainActor @Suite(.serialized)
struct PanelTests {
    @Test func itsGroundIsAsRoundAsItIs() async throws {
        let server = try Server(), bench = Bench(), size = CGSize(width: 1280, height: 760)
        #expect(try await bench.signIn(server).signed_in)
        for isNew in [true, false] {
            let app = AppModel(engine: bench.engine)
            app.turnRefresh(isNew, keeps: false)
            defer { app.turnRefresh(Bench.isNewLook, keeps: false) }
            let stage = Stage(app, size: size)
            await app.start()
            app.map.view.drawsCovered()
            let left = size.width - size.edge - 340, head = clamp(64, 0.091 * size.height, 90), foot = size.height - BarSizes(size).deck

            app.library.go(.orbits)
            app.press(.devices)
            try await Task.sleep(for: .seconds(5))
            var dots = try Dots(stage.picture(), size)
            // In the header, left of the panel and beside it; and in the strip under it.
            for spot in [CGPoint(x: left - 60, y: 30), CGPoint(x: left - 6, y: head + 100), CGPoint(x: left + 170, y: foot - 7), CGPoint(x: left + 170, y: head + 40), CGPoint(x: size.width - 10, y: 300)] {
                #expect(dots.at(spot).allSatisfy { (7...14).contains($0) }, "\(isNew ? "new" : "today's") map, \(spot): \(dots.at(spot))")
            }

            app.library.go(.artist("ar-13"))
            try await until("the picture") { app.staged != nil }
            try await Task.sleep(for: .seconds(2))
            dots = try Dots(stage.picture(), size)
            // Two dots beside each other, one left of the panel and one under it: no edge between them.
            let out = dots.at(CGPoint(x: left - 3, y: foot - 6)), under = dots.at(CGPoint(x: left + 3, y: foot - 6)), inside = dots.at(CGPoint(x: left + 3, y: foot - 60))
            #expect(far(out, under) <= 8, "\(isNew ? "new" : "today's") artist, under the panel: \(out) \(under)")
            #expect(far(out, inside) > 15, "nothing dark behind the panel: \(out) \(inside)")
            if isNew { #expect(far(dots.at(CGPoint(x: left - 2, y: head + 17)), dots.at(CGPoint(x: left + 1.5, y: head + 17.5))) <= 8, "a square corner") }
        }
    }

    private func far(_ one: [Int], _ two: [Int]) -> Int { zip(one, two).map { abs($0 - $1) }.max()! }

    /// The dots of a picture, by the points of the window.
    private struct Dots {
        let all: [UInt8], wide: Int, scale: Double
        init(_ picture: CGImage, _ size: CGSize) throws {
            (wide, scale) = (picture.width, Double(picture.width) / size.width)
            var dots = [UInt8](repeating: 0, count: picture.width * picture.height * 4)
            let space = try #require(CGColorSpace(name: CGColorSpace.sRGB))
            dots.withUnsafeMutableBytes {
                CGContext(data: $0.baseAddress, width: picture.width, height: picture.height, bitsPerComponent: 8, bytesPerRow: picture.width * 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)?
                    .draw(picture, in: CGRect(x: 0, y: 0, width: picture.width, height: picture.height))
            }
            all = dots
        }
        func at(_ point: CGPoint) -> [Int] { let from = (Int(point.y * scale) * wide + Int(point.x * scale)) * 4; return (0..<3).map { Int(all[from + $0]) } }
    }
}
