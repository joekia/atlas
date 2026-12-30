import SwiftUI

/// The light of some covers inside a box of a page, behind what stands in it (`app/ui/favorites.css`). Nothing in it moves.
struct BoxLight: View {
    let covers: Covers
    /// Covers, by their ids.
    let of: [String]
    /// What it is lit by when none of those can be had.
    var orElse: [String] = []
    var tint: Binding<Color?> = .constant(nil)
    /// Where each light stands in the box and how large it is, in parts of it.
    var spots = Self.wide
    /// In the new look the light of a card comes up sooner than that of a large part of a page.
    var isQuick = true
    @State private var shades: Colours.Shades?
    @Environment(\.accessibilityReduceMotion) private var calm

    static let wide = [CGRect(x: -0.38, y: -1.3, width: 0.95, height: 2.8), CGRect(x: 0.38, y: -1.5, width: 0.95, height: 2.8), CGRect(x: -0.12, y: 0, width: 0.95, height: 2.8), CGRect(x: 0.5, y: -0.2, width: 0.95, height: 2.8)]

    var body: some View {
        ZStack {
            if let shades {
                StillLights(shades: shades, spots: spots, isDark: true)
                .transition(.opacity)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .task(id: of) {
            var found = await covers.shades(of)
            if found == nil, !orElse.isEmpty, !Task.isCancelled { found = await covers.shades(orElse) }
            guard let found, !Task.isCancelled else { return }
            withAnimation(Refresh.isOn && isQuick ? calm ? nil : Refresh.settle : .easeOut(duration: 0.6)) { shades = found }
            tint.wrappedValue = found.tint.map { Color(dots: $0) }
        }
    }
}

/// Soft lights over a ground, which stand still. `isDark`: words stand on it.
struct StillLights: View {
    let shades: Colours.Shades
    let spots: [CGRect]
    var isDark = false

    var body: some View {
        Canvas { pen, room in
            pen.fill(Path(CGRect(origin: .zero, size: room)), with: .color(Color(dots: shades.ground)))
            for (spot, colour) in zip(spots, shades.shines) {
                var light = pen
                light.translateBy(x: spot.midX * room.width, y: spot.midY * room.height)
                light.scaleBy(x: spot.width * room.width / 2, y: spot.height * room.height / 2)
                let stops = (0...8).map { Gradient.Stop(color: Color(dots: colour).opacity((1 + cos(.pi * Double($0) / 8)) / 2), location: Double($0) / 8) }
                light.fill(Path(CGRect(x: -1, y: -1, width: 2, height: 2)), with: .radialGradient(Gradient(stops: stops), center: .zero, startRadius: 0, endRadius: 1))
            }
            if isDark { pen.fill(Path(CGRect(origin: .zero, size: room)), with: .linearGradient(Gradient(colors: [Color(0x050505, 0x4d / 255.0), Color(0x050505, 0x73 / 255.0)]), startPoint: .zero, endPoint: CGPoint(x: 0, y: room.height))) }
        }
    }
}
