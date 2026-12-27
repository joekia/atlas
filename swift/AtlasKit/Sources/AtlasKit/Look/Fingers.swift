import SwiftUI

// What a mouse does by lying still, and a finger can't.

extension Bool {
    /// For keys that come when the mouse is over them. Where there is a finger they are always there.
    var orTouch: Bool {
        #if os(iOS)
        true
        #else
        self
        #endif
    }
}

#if os(iOS)
/// A finger that is held a moment and then moves. One that moves at once is the list's, which scrolls: a LongPressGesture with
/// a DragGesture after it takes every finger that comes down, and a list under it stands still.
struct HeldDrag<Space: CoordinateSpaceProtocol>: UIGestureRecognizerRepresentable {
    var on = true
    var after = 0.35
    /// How far it has to go before it counts.
    var least = 4.0
    let space: Space
    let moves: (_ from: CGPoint, _ to: CGPoint) -> Void
    /// Also when iOS takes the finger away.
    let ends: () -> Void

    final class Hand { var from: CGPoint?; var isOff = false }
    func makeCoordinator(converter: CoordinateSpaceConverter) -> Hand { Hand() }

    func makeUIGestureRecognizer(context: Context) -> UILongPressGestureRecognizer {
        let press = UILongPressGestureRecognizer()
        press.minimumPressDuration = after
        press.isEnabled = on
        return press
    }

    func updateUIGestureRecognizer(_ press: UILongPressGestureRecognizer, context: Context) { if press.isEnabled != on { press.isEnabled = on } }

    func handleUIGestureRecognizerAction(_ press: UILongPressGestureRecognizer, context: Context) {
        let hand = context.coordinator, at = context.converter.location(in: space)
        switch press.state {
        case .began, .changed:
            let from = hand.from ?? at
            hand.from = from
            guard hand.isOff || hypot(at.x - from.x, at.y - from.y) >= least else { return }
            hand.isOff = true
            moves(from, at)
        case .ended, .cancelled, .failed:
            let wasOff = hand.isOff
            (hand.from, hand.isOff) = (nil, false)
            if wasOff { ends() }
        default: break
        }
    }
}

extension View {
    /// A finger that is held and then moved draws over it: a page that is only scrolled is left alone. `ends` comes once it
    /// is lifted.
    func drawnOver(_ moves: @escaping (_ from: CGPoint, _ to: CGPoint) -> Void, ends: @escaping () -> Void) -> some View {
        gesture(HeldDrag(after: 0.22, least: 0, space: .local, moves: moves, ends: ends))
    }
}
#endif
