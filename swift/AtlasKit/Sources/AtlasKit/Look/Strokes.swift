import SwiftUI

/// Behind the box of an update: an even grid of short thin strokes on black. Each turns with a slow flow that moves across the grid,
/// and is longer and brighter where the flow is strong (Joey's reference, Dec 29, 2026; drawn from a formula of ATLAS's own, which
/// Windows has too: `app/ui/update-note.js`). Nothing moves under Reduce Motion, and nothing is drawn once the box is gone.
struct Strokes: View {
    /// Between two strokes, and how long the longest is.
    static let step = 13.0, most = 24.0
    @Environment(\.accessibilityReduceMotion) private var calm
    @State private var began = Date.now

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: calm)) { time in
            Canvas(opaque: false) { pen, size in Self.draw(pen, size, calm ? 6 : 6 + time.date.timeIntervalSince(began)) }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// Which way it flows at a place and a time, and how strongly, from 0 to 1.
    static func flow(_ x: Double, _ y: Double, _ t: Double) -> (angle: Double, strength: Double) {
        let u = x / 120, v = y / 120
        let angle = 1.5 * sin(0.9 * u + 0.23 * t) + 1.3 * sin(1.1 * v - 0.19 * t + 1.7) + 0.8 * sin(0.7 * (u + v) + 0.15 * t + 4.1) + 0.08 * t
        let wave = 0.5 + 0.28 * sin(1.2 * u - 0.7 * v + 0.31 * t + 0.6) + 0.22 * sin(0.8 * u + 1.4 * v - 0.26 * t + 2.9)
        let part = min(max((wave - 0.22) / 0.68, 0), 1)
        return (angle, part * part * (3 - 2 * part))
    }

    private static func draw(_ pen: GraphicsContext, _ size: CGSize, _ t: Double) {
        // Strokes of about one brightness are drawn in one go.
        let steps = 10
        var lines = Array(repeating: Path(), count: steps), dots = lines
        for y in stride(from: step / 2, to: size.height, by: step) {
            for x in stride(from: step / 2, to: size.width, by: step) {
                let (angle, strength) = flow(x, y, t)
                guard strength > 0.02 else { continue }
                let long = 2 + (most - 2) * strength, to = CGPoint(x: x + cos(angle) * long, y: y + sin(angle) * long), nth = min(steps - 1, Int(strength * Double(steps)))
                lines[nth].move(to: CGPoint(x: x, y: y))
                lines[nth].addLine(to: to)
                dots[nth].addEllipse(in: CGRect(x: to.x - 0.6, y: to.y - 0.6, width: 1.2, height: 1.2))
            }
        }
        for nth in 0..<steps {
            let light = (Double(nth) + 0.5) / Double(steps)
            pen.stroke(lines[nth], with: .color(.white.opacity(0.06 + 0.5 * light)), lineWidth: 0.7)
            pen.fill(dots[nth], with: .color(.white.opacity(0.08 + 0.72 * light)))
        }
    }
}
