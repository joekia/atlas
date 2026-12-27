import SwiftUI

/// How far a row is pulled aside, and what that does: to the right the song goes to the end of the queue, and pulled further it
/// is the next one. To the left it gets a heart, or gives it back.
struct Swipe: Equatable {
    enum Does: Equatable { case queue, next, love }
    /// From here on it counts once the finger is lifted, and from the other on it is the next song.
    static let counts = 72.0, next = 150.0
    var far = 0.0

    var does: Does? { far == 0 ? nil : far < 0 ? .love : far < Self.next ? .queue : .next }
    var isEnough: Bool { abs(far) >= Self.counts }

    /// Where the row stands under a finger that is this far: with it at first, and past the last place where it counts more and
    /// more slowly.
    static func far(_ finger: Double) -> Double {
        let last = finger < 0 ? counts : next, over = abs(finger) - last
        return over <= 0 ? finger : (finger < 0 ? -1 : 1) * (last + 40 * (1 - exp(-over / 90)))
    }

    /// Sideways, and not from the very edge, where iOS has its own.
    static func isMeant(_ speed: CGPoint, from x: Double, in wide: Double) -> Bool { abs(speed.x) > 1.4 * abs(speed.y) && x > 20 && x < wide - 20 }
}

extension View {
    /// A finger pulls the row aside. The Mac has the same keys on the row.
    @ViewBuilder func swiped(can: Bool, isLoved: Bool, queue: @escaping (_ next: Bool) -> Void, love: @escaping () -> Void) -> some View {
        #if os(iOS)
        modifier(Swiped(can: can, isLoved: isLoved, queue: queue, love: love))
        #else
        self
        #endif
    }
}

#if os(iOS)
private struct Swiped: ViewModifier {
    let can: Bool, isLoved: Bool
    let queue: (Bool) -> Void, love: () -> Void
    @State private var swipe = Swipe()
    /// The heart is what it was until the row is back, or it would turn round under the finger.
    @State private var wasLoved = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        content
            .offset(x: swipe.far)
            .background { if let does = swipe.does { sign(does) } }
            .clipped()
            .gesture(SidePull(on: can, moves: { finger in
                if swipe.far == 0 { wasLoved = isLoved }
                swipe.far = Swipe.far(finger)
            }, ends: { counts in
                let does = swipe.isEnough && counts ? swipe.does : nil
                withAnimation(calm ? nil : .spring(duration: 0.32, bounce: 0.12)) { swipe.far = 0 }
                switch does { case .queue: queue(false); case .next: queue(true); case .love: love(); case nil: break }
            }))
            .sensoryFeedback(.impact(weight: .light), trigger: swipe.isEnough ? swipe.does : nil) { $1 != nil }
    }

    /// It lies where the row was, and is lit once it counts.
    private func sign(_ does: Swipe.Does) -> some View {
        HStack {
            if does == .love { Spacer() }
            SignView(name: does == .queue ? "playLast" : does == .next ? "playNext" : wasLoved ? "love" : "loved", size: 20)
                .id(does)
                .foregroundStyle(swipe.isEnough ? palette.ink : palette.inkFaint)
                .scaleEffect(swipe.isEnough && !calm ? 1.18 : 1)
                .animation(calm ? nil : .spring(duration: 0.22, bounce: 0.35), value: swipe.isEnough)
                .frame(width: Swipe.counts)
            if does != .love { Spacer() }
        }
        .frame(maxHeight: .infinity)
        .background(palette.surface2)
        .accessibilityHidden(true)
    }
}

/// A finger that goes sideways. One that goes up or down is the list's.
private struct SidePull: UIGestureRecognizerRepresentable {
    var on: Bool
    let moves: (Double) -> Void
    /// False when iOS took the finger away.
    let ends: (Bool) -> Void

    final class Hand: NSObject, UIGestureRecognizerDelegate {
        func gestureRecognizerShouldBegin(_ pull: UIGestureRecognizer) -> Bool {
            guard let pull = pull as? UIPanGestureRecognizer, let window = pull.view?.window else { return false }
            return Swipe.isMeant(pull.velocity(in: window), from: pull.location(in: window).x, in: window.bounds.width)
        }
    }
    func makeCoordinator(converter: CoordinateSpaceConverter) -> Hand { Hand() }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pull = UIPanGestureRecognizer()
        (pull.maximumNumberOfTouches, pull.isEnabled, pull.delegate) = (1, on, context.coordinator)
        return pull
    }

    func updateUIGestureRecognizer(_ pull: UIPanGestureRecognizer, context: Context) { if pull.isEnabled != on { pull.isEnabled = on } }

    func handleUIGestureRecognizerAction(_ pull: UIPanGestureRecognizer, context: Context) {
        switch pull.state {
        case .began, .changed: moves(pull.translation(in: pull.view).x)
        case .ended: ends(true)
        case .cancelled, .failed: ends(false)
        default: break
        }
    }
}
#endif
