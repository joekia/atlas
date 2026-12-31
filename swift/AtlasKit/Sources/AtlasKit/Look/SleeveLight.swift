import QuartzCore
import SwiftUI

/// The light behind an album's page or an artist's: the colours that stand out on the covers, five soft lights that drift
/// past each other (`app/ui/artist.css`). The system moves them, and this app does nothing for it.
struct SleeveLight: View {
    let covers: Covers
    /// Covers, by their ids.
    let of: [String]
    @Binding var tint: Color?
    @State private var shades: Colours.Shades?
    @State private var lit = 0

    var body: some View {
        // In the new look the first light comes up sooner. `lit` counts them.
        let first = Refresh.now(0.7, 0.32)
        ZStack {
            // Other colours come over the old ones, which go once they are covered.
            if let shades { Lights(shades: shades).id(lit).transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: lit <= 1 ? first : 0.7)), removal: .opacity.animation(.linear(duration: 0.1).delay(0.7)))) }
            LinearGradient(stops: [(0x9e, 0), (0x5e, 0.14), (0x40, 0.26), (0x40, 0.45), (0x80, 0.75), (0xb8, 1)].map { .init(color: Color(0x050505, Double($0.0) / 255), location: $0.1) }, startPoint: .top, endPoint: .bottom)
                .opacity(shades == nil ? 0 : 1)
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .task(id: of) {
            guard let found = await covers.shades(of), !Task.isCancelled else { return }
            withAnimation(.easeOut(duration: lit == 0 ? first : 0.7)) { (shades, lit) = (found, lit + 1) }
            tint = found.tint.map { Color(dots: $0) }
        }
    }
}

extension Color {
    init(dots: SIMD3<UInt8>) { self.init(UInt32(dots.x) << 16 | UInt32(dots.y) << 8 | UInt32(dots.z)) }
}

extension Covers {
    /// The colours of some covers, by their ids or their addresses. One that can't be had is left out.
    func shades(_ ids: [String]) async -> Colours.Shades? {
        var pictures: [CGImage] = []
        for id in ids { if let path = id.hasPrefix("/") ? id : id.hasPrefix("pick:") ? "/pick/\(id.dropFirst(5))" : Self.path(id), let picture = await picture(path) { pictures.append(picture) } }
        return pictures.isEmpty ? nil : await Self.shades(pictures)
    }

    @concurrent private static func shades(_ pictures: [CGImage]) async -> Colours.Shades? {
        let dots = pictures.compactMap(Colours.dots(of:))
        return dots.isEmpty ? nil : Colours.shades(of: dots)
    }

    /// Covers from all over the years: the first and the last, and some in between.
    nonisolated static func forLight(_ covers: [String?]) -> [String] {
        var all: [String] = []
        for case let cover? in covers where !cover.isEmpty && !all.contains(cover) { all.append(cover) }
        let count = min(8, all.count)
        return (0..<count).map { all[count == 1 ? 0 : Int((Double($0 * (all.count - 1)) / Double(count - 1)).rounded())] }
    }
}

final class LightsView: PlatformView {
    /// Where each stands and how large it is, in parts of the window, and how it drifts.
    private static let spots: [(x: Double, y: Double, wide: Double, high: Double, back: Bool, long: Double)] = [
        (-0.45, -0.55, 1.2, 1.5, false, 38), (0.3, -0.75, 1.2, 1.5, true, 31), (-0.6, 0.25, 1.2, 1.5, false, 38), (0.35, 0.2, 1.2, 1.5, true, 31), (-0.05, -0.3, 0.8, 1, false, 23),
    ]
    private var lights: [CAGradientLayer] = []
    var isCalm = false { didSet { if isCalm != oldValue { drift() } } }
    private var room = CGSize.zero

    override init(frame: CGRect) {
        super.init(frame: frame)
        #if os(macOS)
        wantsLayer = true
        #endif
        root.masksToBounds = true
        for _ in Self.spots {
            let light = CAGradientLayer()
            light.type = .radial
            (light.startPoint, light.endPoint) = (CGPoint(x: 0.5, y: 0.5), CGPoint(x: 1, y: 1))
            light.locations = (0...8).map { NSNumber(value: Double($0) / 8) }
            root.addSublayer(light)
            lights.append(light)
        }
    }

    required init?(coder: NSCoder) { nil }

    #if os(macOS)
    override var isFlipped: Bool { true }
    private var root: CALayer { layer! }
    override func layout() { super.layout(); place() }
    override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); drift() }
    #else
    private var root: CALayer { layer }
    override func layoutSubviews() { super.layoutSubviews(); place() }
    override func didMoveToWindow() { super.didMoveToWindow(); drift() }
    #endif

    func shine(_ shades: Colours.Shades) {
        withoutActions {
            root.backgroundColor = Color(dots: shades.ground).cgColor
            for (light, colour) in zip(lights, shades.shines) {
                light.colors = (0...8).map { CGColor(srgbRed: Double(colour.x) / 255, green: Double(colour.y) / 255, blue: Double(colour.z) / 255, alpha: (1 + cos(.pi * Double($0) / 8)) / 2) }
            }
        }
    }

    private func place() {
        guard bounds.size != room else { return }
        room = bounds.size
        withoutActions {
            for (light, spot) in zip(lights, Self.spots) {
                light.bounds = CGRect(x: 0, y: 0, width: spot.wide * room.width, height: spot.high * room.height)
                light.position = CGPoint(x: (spot.x + spot.wide / 2) * room.width, y: (spot.y + spot.high / 2) * room.height)
            }
        }
        drift()
    }

    private func drift() {
        for (light, spot) in zip(lights, Self.spots) {
            light.removeAnimation(forKey: "drift")
            guard !isCalm, window != nil, room.width > 0 else { continue }
            func at(_ x: Double, _ y: Double, _ size: Double) -> CATransform3D { CATransform3DScale(CATransform3DMakeTranslation(x * light.bounds.width, y * light.bounds.height, 0), size, size, 1) }
            let moves = CABasicAnimation(keyPath: "transform")
            (moves.fromValue, moves.toValue) = spot.back ? (at(0.1, 0.08, 1.1), at(-0.12, -0.09, 1)) : (at(-0.09, -0.07, 1), at(0.12, 0.1, 1.12))
            (moves.duration, moves.autoreverses, moves.repeatCount) = (spot.long, true, .infinity)
            moves.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
            // iOS takes it away otherwise when the app is put aside.
            moves.isRemovedOnCompletion = false
            // Light this soft needs no more, and the chip rests in between.
            moves.preferredFrameRateRange = CAFrameRateRange(minimum: 10, maximum: 30, preferred: 30)
            light.add(moves, forKey: "drift")
        }
    }
}

private extension Color {
    var cgColor: CGColor { PlatformColor(self).cgColor }
}

private struct Lights {
    let shades: Colours.Shades
    @MainActor func update(_ view: LightsView, _ isCalm: Bool) {
        view.shine(shades)
        view.isCalm = isCalm
    }
}

#if os(macOS)
extension Lights: NSViewRepresentable {
    func makeNSView(context: Context) -> LightsView { LightsView(frame: .zero) }
    func updateNSView(_ view: LightsView, context: Context) { update(view, context.environment.accessibilityReduceMotion) }
}
#else
extension Lights: UIViewRepresentable {
    func makeUIView(context: Context) -> LightsView { LightsView(frame: .zero) }
    func updateUIView(_ view: LightsView, context: Context) { update(view, context.environment.accessibilityReduceMotion) }
}
#endif
