import CoreGraphics
import Foundation

/// The colours of covers, worked out in OKLab, where equal steps look equal. The same sums as `app/ui/colours.js`, and the
/// tests hold the two against each other.
enum Colours {
    static let hues = 24
    /// How light a colour of the light is. White words are read on it with room to spare.
    static let lightLevel = 0.53

    struct Found: Equatable, Sendable { var hue, strength, share: Double }

    /// Skin, wood, paper and rust are on nearly every sleeve, so they have to be there for more to say as much.
    static func common(_ hue: Double) -> Double { 1 - 0.6 * max(0, 1 - abs(hue - 0.1) / 0.13) }

    private static let linear: [Double] = (0...255).map { $0 <= 10 ? Double($0) / 3294.6 : pow((Double($0) / 255 + 0.055) / 1.055, 2.4) }

    static func oklab(_ red: UInt8, _ green: UInt8, _ blue: UInt8) -> SIMD3<Double> {
        let (r, g, b) = (linear[Int(red)], linear[Int(green)], linear[Int(blue)])
        let l = cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
        let m = cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
        let s = cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
        return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s]
    }

    static func labDots(_ level: Double, _ a: Double, _ b: Double) -> SIMD3<Double> {
        func cube(_ part: Double) -> Double { part * part * part }
        let l = cube(level + 0.3963377774 * a + 0.2158037573 * b), m = cube(level - 0.1055613458 * a - 0.0638541728 * b), s = cube(level - 0.0894841775 * a - 1.291485548 * b)
        return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s]
    }

    static func dots(_ level: Double, _ strength: Double, _ hue: Double) -> SIMD3<Double> {
        labDots(level, strength * cos(hue * 2 * .pi), strength * sin(hue * 2 * .pi))
    }

    static func strongest(_ level: Double, _ strength: Double, _ hue: Double) -> Double {
        var much = strength
        while much > 0.004 {
            let lit = dots(level, much, hue)
            if lit.min() > -0.002 && lit.max() < 1.002 { break }
            much *= 0.94
        }
        return much
    }

    /// Red, green and blue up to 255. A colour the screen has no dots for is made weaker until it has.
    static func shade(_ level: Double, _ strength: Double, _ hue: Double) -> SIMD3<UInt8> {
        let lit = dots(level, strongest(level, strength, hue), hue)
        func on(_ part: Double) -> UInt8 {
            let shown = part <= 0.0031308 ? part * 12.92 : 1.055 * pow(part, 1 / 2.4) - 0.055
            return UInt8((255 * min(1, max(0, shown))).rounded(.toNearestOrAwayFromZero))
        }
        return [on(lit.x), on(lit.y), on(lit.z)]
    }

    /// The strongest each hue can be on a screen.
    private static let full: [Double] = (0..<hues).map { at in [0.5, 0.65, 0.8].map { strongest($0, 0.4, (Double(at) + 0.5) / Double(hues)) }.max()! }

    private static func turn(_ a: Double, _ b: Double) -> Double { (atan2(b, a) / (2 * .pi) + 1).truncatingRemainder(dividingBy: 1) }

    /// The few colours that stand out in some pictures, the one with the most of it first.
    static func standOut(_ pictures: [[UInt8]], most: Int = 4) -> [Found] {
        typealias Bin = SIMD3<Double> // how much, a, b
        var bins = [Bin](repeating: .zero, count: hues)
        for picture in pictures {
            var mine = [Bin](repeating: .zero, count: hues)
            var all = 0.0
            for at in stride(from: 0, to: picture.count, by: 4) {
                let lab = oklab(picture[at], picture[at + 1], picture[at + 2])
                let strength = hypot(lab.y, lab.z)
                if strength < 0.045 { continue }
                let hue = turn(lab.y, lab.z), which = Int(hue * Double(hues)) % hues
                let much = pow(min(1, strength / full[which]), 2) * common(hue)
                mine[which] += [much, lab.y * much, lab.z * much]
                all += much
            }
            let weight = 1 / (all + Double(picture.count) * 0.012)
            for at in 0..<hues { bins[at] += mine[at] * weight }
        }
        func near(_ at: Int, _ far: Int) -> [Int] { (0...(2 * far)).map { (at - far + $0 + hues) % hues } }
        var left = (0..<hues).map { at in near(at, 1).reduce(0) { $0 + bins[$1].x * ($1 == at ? 1 : 0.6) } }
        var found: [(hue: Double, strength: Double, much: Double)] = []
        while found.count < most {
            let much = left.max()!, at = left.firstIndex(of: much)!
            if much < 0.04 * Double(pictures.count) || (!found.isEmpty && much < 0.1 * found[0].much) { break }
            let sum = near(at, 1).reduce(Bin.zero) { $0 + bins[$1] }
            found.append((turn(sum.y, sum.z), hypot(sum.y, sum.z) / sum.x, much))
            for one in near(at, 2) { left[one] = 0 }
        }
        return found.map { Found(hue: $0.hue, strength: $0.strength, share: $0.much / found[0].much) }
    }

    /// The one soft colour that lies over whole pictures in which none stands out.
    static func cast(_ pictures: [[UInt8]]) -> Found? {
        var (a, b, all, count) = (0.0, 0.0, 0.0, 0.0)
        for picture in pictures {
            for at in stride(from: 0, to: picture.count, by: 4) {
                let lab = oklab(picture[at], picture[at + 1], picture[at + 2])
                a += lab.y
                b += lab.z
                all += hypot(lab.y, lab.z)
                count += 1
            }
        }
        let strength = hypot(a, b) / max(count, 1)
        return strength < 0.01 || hypot(a, b) < 0.8 * all ? nil : Found(hue: turn(a, b), strength: strength, share: 1)
    }

    /// How light some pictures are, from 0 to 1.
    static func lightness(_ pictures: [[UInt8]]) -> Double {
        var (sum, count) = (0.0, 0.0)
        for picture in pictures {
            for at in stride(from: 0, to: picture.count, by: 16) {
                sum += oklab(picture[at], picture[at + 1], picture[at + 2]).x
                count += 1
            }
        }
        return count > 0 ? sum / count : 0
    }

    /// What shines for the colours of some covers: the colour under it all, five lights over it, and one for keys, which is
    /// not there when the covers have no colour. As `shadesOf` in `app/ui/artist.js`.
    struct Shades: Equatable, Sendable { var ground: SIMD3<UInt8>, shines: [SIMD3<UInt8>], tint: SIMD3<UInt8>? }

    static func shades(of pictures: [[UInt8]]) -> Shades {
        let found = standOut(pictures), soft = cast(pictures), isPlain = found.isEmpty
        let colours = isPlain ? [soft ?? Found(hue: 0.72, strength: 0, share: 1)] : found
        let weak = soft.map { min(0.075, max(0.035, $0.strength * 3.2)) } ?? 0.012
        // Dark sleeves make a darker page than light ones.
        let mood = min(0.03, max(-0.1, (lightness(pictures) - 0.5) * 0.4))
        func shine(_ one: Found, _ lighter: Double) -> SIMD3<UInt8> {
            if isPlain { return shade(0.42 + mood + lighter, weak, one.hue) }
            // Yellow that dark is olive: it is kept lighter, and turned to gold.
            let yellow = max(0, 1 - abs(one.hue - 0.28) / 0.08)
            return shade(lightLevel + 0.1 * yellow + mood + lighter, min(0.2, max(0.09, one.strength * 1.35)), one.hue - 0.035 * yellow)
        }
        return Shades(
            ground: isPlain ? shade(0.2, weak * 0.8, colours[0].hue) : shade(0.33 + mood, 0.085, colours[0].hue),
            // With fewer colours than lights they come round again, a shade lighter or darker.
            shines: zip([0, 1, 2, 3, 0], [0, 0, -0.03, 0, 0.05]).map { shine(colours[$0 % colours.count], $1) },
            tint: isPlain && soft == nil ? nil : shade(0.84, min(0.13, max(0.07, colours[0].strength)), colours[0].hue))
    }

    /// The colour a cover shines in most.
    static func main(of dots: [UInt8]) -> SIMD3<UInt8> { shades(of: [dots]).shines[0] }

    /// A small picture of a cover, 48 by 48: red, green, blue and how solid, one dot after another.
    static func dots(of picture: CGImage) -> [UInt8]? {
        var dots = [UInt8](repeating: 0, count: 48 * 48 * 4)
        let drawn = dots.withUnsafeMutableBytes { room -> Bool in
            guard let pen = CGContext(data: room.baseAddress, width: 48, height: 48, bitsPerComponent: 8, bytesPerRow: 48 * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            pen.interpolationQuality = .high
            pen.draw(picture, in: CGRect(x: 0, y: 0, width: 48, height: 48))
            return true
        }
        return drawn ? dots : nil
    }
}
