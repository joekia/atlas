#if os(macOS)
import SwiftUI
import Testing
@testable import AtlasKit

/// A line of text is as high as the design says, however many there are, and stands in the middle of its height as CSS has it.
@MainActor
struct TypeTests {
    @Test(arguments: [(Face.sans, 14.0, 20.0), (.sans, 12, 16), (.sans, 15, 24.3), (.sans, 17, 22.1), (.sansMedium, 14, 20), (.sansMedium, 13, 18), (.mono, 12, 16), (.mono, 11, 14), (.mono, 11, 16), (.display, 22, 23.1), (.display, 26, 26), (.display, 28, 28), (.display, 21, 23.1), (.display, 72, 66)])
    func linesAreAsHighAsTheyAreTold(_ face: Face, _ size: Double, _ line: Double) throws {
        guard #available(macOS 26, *) else { return }
        for count in [1, 2, 5] {
            let words = Array(repeating: "HH", count: count).joined(separator: "\n")
            let drawing = ImageRenderer(content: Text(words).type(face, size, line: line).fixedSize().foregroundStyle(.black).background(.white))
            drawing.scale = 2
            let picture = try #require(drawing.cgImage), high = Double(picture.height) / 2
            // The system puts each line on a whole pixel.
            #expect(abs(high - line * Double(count)) <= 0.5 + 0.25 * Double(count), "\(face) \(size)/\(line), \(count) lines: \(high)")

            let first = try #require(firstInk(picture)) / 2
            let font = face.ct(size), above = (line - face.high(size)) / 2 + CTFontGetAscent(font).rounded() - CTFontGetCapHeight(font)
            #expect(abs(first - above) <= 1, "\(face) \(size)/\(line), \(count) lines: letters begin at \(first), not \(above)")
        }
    }

    /// The first row of the picture with a letter in it.
    private func firstInk(_ picture: CGImage) -> Double? {
        let wide = picture.width, high = picture.height
        var dots = [UInt8](repeating: 255, count: wide * high * 4)
        guard let pen = CGContext(data: &dots, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide * 4, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        pen.draw(picture, in: CGRect(x: 0, y: 0, width: wide, height: high))
        return (0..<high).first { row in (0..<wide).contains { dots[(row * wide + $0) * 4] < 128 } }.map(Double.init)
    }
}
#endif
