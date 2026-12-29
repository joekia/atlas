import SwiftUI

/// The new look (Joey, Dec 29, 2026: "I want to start moving into rounded corners as a design refresh"). It is a switch in the
/// Settings of ATLAS Canary, off by default, and everything it changes is said in this file: with it off, all is drawn as before.
/// Windows has the same sizes at the top of `app/ui/refresh/look.css`, where Astra draws; they are taken over from there by hand.
/// Left alone: Orbits, the words on Now playing, Across the room and the tabs.
@MainActor
enum Refresh {
    enum Size: CaseIterable {
        /// Keys, fields, rows, and covers in a list.
        case key
        /// Covers, cards, menus, notes, and photos of artists.
        case card
        /// Large boxes, and the panels over the window.
        case box
    }
    static func round(_ size: Size) -> Double { switch size { case .key: 6; case .card: 10; case .box: 16 } }
    /// A cover up to this wide is one in a list.
    nonisolated static let small = 90.0

    /// The window is made anew when this changes (`AppModel.isRefreshed`).
    fileprivate(set) static var isOn = UserDefaults.standard.string(forKey: "design-refresh") == "on"

    /// How round something is that has a small corner in today's look too.
    static func corner(_ today: Double, _ size: Size = .key) -> Double { isOn ? round(size) : today }
}

extension AppModel {
    func turnRefresh(_ on: Bool, keeps: Bool = true) {
        Refresh.isOn = on
        if keeps { UserDefaults.standard.set(on ? "on" : "off", forKey: "design-refresh") }
        isRefreshed = on
    }
}

extension View {
    /// A line round it, and in the new look round corners for it and what it lies on.
    @ViewBuilder func edged(_ size: Refresh.Size, _ line: Color) -> some View {
        if Refresh.isOn {
            let shape = RoundedRectangle(cornerRadius: Refresh.round(size), style: .continuous)
            clipShape(shape).overlay { shape.strokeBorder(line).allowsHitTesting(false) }
        } else { overlay { Rectangle().strokeBorder(line).allowsHitTesting(false) } }
    }

    /// A cover or a photo, cut to its place: rounder where it is large.
    @ViewBuilder func cutAsPicture() -> some View {
        if Refresh.isOn { clipShape(PictureShape(key: Refresh.round(.key), card: Refresh.round(.card))) } else { clipped() }
    }
}

private struct PictureShape: Shape {
    let key: Double, card: Double
    func path(in place: CGRect) -> Path { Path(roundedRect: place, cornerRadius: min(place.width, place.height) <= Refresh.small ? key : card, style: .continuous) }
}
