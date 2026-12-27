import Foundation

/// The colours that flow behind Now playing: the cover itself, laid over itself four times, each layer turning at its own
/// pace, then wound up like a whirl and made soft. The same sums as `app/ui/dressed.js`; the tests hold the two against
/// each other.
struct Flow {
    static let wide = 96, high = 60
    /// The cover is this many dots wide and high here.
    static let side = 24
    /// How long one song's colours take to become the next's, and how long it takes to come to rest, in seconds.
    static let change = 1.4, rest = 1.6, pace = 0.8

    typealias Dots = [SIMD4<Float>]

    /// How far it has flowed, in seconds, and how fast it does now, 0 to 1.
    var at = 40.0
    var speed = 0.0
    private(set) var was: Dots = []
    private(set) var next: Dots = []
    private(set) var mix = 1.0
    /// What was worked out last: light, a and b for each dot of the grid.
    private(set) var grid = Dots(repeating: .zero, count: wide * high)
    private var spare = Dots(repeating: .zero, count: wide * high)

    /// The colours of another cover. They come out of the ones on show now, also when those were still on their way.
    mutating func turn(to cover: Dots, atOnce: Bool = false) {
        if next.isEmpty || atOnce {
            (was, next, mix) = (cover, cover, 1)
        } else {
            (was, next, mix) = (shown, cover, 0)
        }
    }

    private var shown: Dots { mix == 1 ? next : zip(was, next).map { $0 + ($1 - $0) * Float(mix) } }

    /// Goes on by `passed` seconds. False once it has come to rest: nothing will change until the music goes again.
    mutating func step(_ passed: Double, goes: Bool, calm: Bool) -> Bool {
        let goal = goes && !calm ? 1.0 : 0
        speed += max(-passed / Self.rest, min(passed / Self.rest, goal - speed))
        mix = calm ? 1 : min(1, mix + passed / Self.change)
        at += passed * Self.pace * speed
        return !(speed == 0 && goal == 0 && mix == 1)
    }

    private static func soft(_ part: Float) -> Float {
        let at = min(1, max(0, part))
        return at * at * (3 - 2 * at)
    }

    private struct Layer { var x, y, cos, sin: Float; var under: Bool }

    /// Works the grid out for a window `tall` times as high as it is wide.
    mutating func draw(tall: Double) {
        let cover = shown, turn = 2 * Double.pi, t = at
        guard cover.count == Self.side * Self.side else { return }
        let ways: [(half: Double, spin: Double, away: Double, round: Double, start: Double)] = [(0.66, 0.013, 0, 0, 0.05), (0.44, -0.027, 0.13, 0.017, 0.3), (0.32, -0.021, 0.29, -0.026, 0.62), (0.22, 0.031, 0.34, 0.033, 0.1)]
        let layers = ways.map { way in
            let angle = turn * (way.spin * t + way.start), path = turn * (way.round * t + way.start)
            return Layer(x: Float(way.away * cos(path)), y: Float(way.away * tall * 1.3 * sin(path)), cos: Float(cos(angle) / way.half), sin: Float(sin(angle) / way.half), under: way.away == 0)
        }
        let wound = Float(turn * 0.46 * (1 + 0.3 * sin(0.11 * t)))
        let middle = SIMD2(Float(0.1 * sin(0.07 * t + 1)), Float(0.1 * tall * sin(0.09 * t)))
        let side = Self.side, dots = Float(side)
        cover.withUnsafeBufferPointer { cover in
            layers.withUnsafeBufferPointer { layers in
                grid.withUnsafeMutableBufferPointer { grid in
                    for row in 0..<Self.high {
                        let down = ((Float(row) + 0.5) / Float(Self.high) - 0.5) * Float(tall) - middle.y
                        for column in 0..<Self.wide {
                            let across = (Float(column) + 0.5) / Float(Self.wide) - 0.5 - middle.x
                            let near = max(0, 1 - (across * across + down * down).squareRoot() / 0.72)
                            let angle = wound * near * near, c = cosf(angle), s = sinf(angle)
                            let x = across * c - down * s + middle.x, y = across * s + down * c + middle.y
                            var colour = SIMD4<Float>.zero
                            for one in layers {
                                let left = x - one.x, top = y - one.y
                                let u = left * one.cos + top * one.sin, v = top * one.cos - left * one.sin
                                let much = one.under ? 1 : 1 - Self.soft(((u * u + v * v).squareRoot() - 0.5) / 0.6)
                                if much == 0 { continue }
                                let h = min(dots - 1.001, max(0, (u * 0.5 + 0.5) * dots - 0.5)), k = min(dots - 1.001, max(0, (v * 0.5 + 0.5) * dots - 0.5))
                                let (hi, ki) = (Int(h), Int(k)), right = h - Float(hi), low = k - Float(ki), at = ki * side + hi
                                let upper = cover[at] + (cover[at + 1] - cover[at]) * right
                                let lower = cover[at + side] + (cover[at + side + 1] - cover[at + side]) * right
                                colour += (upper + (lower - upper) * low - colour) * much
                            }
                            grid[row * Self.wide + column] = colour
                        }
                    }
                }
            }
        }
        for _ in 0..<2 {
            Self.soften(grid, &spare, count: Self.high, length: Self.wide, step: 1, next: Self.wide)
            Self.soften(spare, &grid, count: Self.wide, length: Self.high, step: Self.wide, next: 1)
        }
    }

    private static func soften(_ from: Dots, _ to: inout Dots, count: Int, length: Int, step: Int, next: Int) {
        let reach = 4, part = 1 / Float(2 * reach + 1)
        from.withUnsafeBufferPointer { from in
            to.withUnsafeMutableBufferPointer { to in
                for row in 0..<count {
                    let first = row * next, last = first + (length - 1) * step
                    var sum = SIMD4<Float>.zero
                    for at in -reach...reach { sum += from[first + max(0, at) * step] }
                    for at in 0..<length {
                        to[first + at * step] = sum * part
                        sum += from[min(last, first + (at + reach + 1) * step)] - from[max(first, first + (at - reach) * step)]
                    }
                }
            }
        }
    }

    /// A cover made fit to lie behind words: dark, and stronger in colour than it was printed. `dots` are 48 by 48.
    static func wearable(_ dots: [UInt8], main: SIMD3<UInt8>) -> Dots {
        let warm = Colours.oklab(main.x, main.y, main.z)
        var made = [SIMD3<Double>](repeating: .zero, count: side * side)
        for at in 0..<made.count {
            for (y, x) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let dot = 4 * ((at / side * 2 + y) * 48 + at % side * 2 + x)
                made[at] += Colours.oklab(dots[dot], dots[dot + 1], dots[dot + 2]) / 4
            }
        }
        func soft(_ part: Double) -> Double { let at = min(1, max(0, part)); return at * at * (3 - 2 * at) }
        let all = Double(made.count), lights = made.map(\.x).sorted(), strengths = made.map { hypot($0.y, $0.z) }.sorted()
        let darkest = lights[Int(all * 0.08)], range = max(0.25, lights[Int(all * 0.94)] - darkest), mood = 0.05 * lights[made.count / 2]
        let strong = strengths[Int(all * 0.9)], gain = min(2.6, max(1.35, 0.15 / (strong == 0 ? 1 : strong)))
        return made.map { lab in
            let strength = hypot(lab.y, lab.z), hue = (atan2(lab.z, lab.y) / (2 * .pi) + 1).truncatingRemainder(dividingBy: 1)
            let much = soft(strength / 0.07), more = strength > 0 ? min(0.19, strength * gain) / strength : 0
            // Yellow made dark is brown, so it stays lighter.
            let yellow = 0.06 * much * max(0, 1 - abs(hue - 0.28) / 0.08)
            let light = 0.17 + mood + min(1, max(0, (lab.x - darkest) / range)) * (0.21 + 0.1 * much) + yellow
            return SIMD4(Float(light), Float(lab.y * more * much + warm.y * 0.6 * (1 - much)), Float(lab.z * more * much + warm.z * 0.6 * (1 - much)), 0)
        }
    }
}
