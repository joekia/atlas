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

    /// For what is so only where there is a finger.
    var andTouch: Bool {
        #if os(iOS)
        self
        #else
        false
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
    /// What it lies on, a button or a list, waits until it is clear that the finger is not held. It is as soon as it moves or lifts.
    var isFirst = false
    let space: Space
    /// Places where a hold is somebody else's.
    var skips: ((CGPoint) -> Bool)?
    let moves: (_ from: CGPoint, _ to: CGPoint) -> Void
    /// Also when iOS takes the finger away.
    let ends: () -> Void

    final class Hand: NSObject, UIGestureRecognizerDelegate {
        var from: CGPoint?, isOff = false, isFirst = false
        /// Whether a finger that comes down there is somebody else's.
        var skips: ((CGPoint) -> Bool)?
        func gestureRecognizer(_ press: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool { skips?(touch.location(in: nil)) != true }
        func gestureRecognizer(_ press: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool { isFirst && !(other is UIPanGestureRecognizer) }
    }
    func makeCoordinator(converter: CoordinateSpaceConverter) -> Hand { Hand() }

    func makeUIGestureRecognizer(context: Context) -> UILongPressGestureRecognizer {
        let press = UILongPressGestureRecognizer()
        press.minimumPressDuration = after
        press.isEnabled = on
        context.coordinator.isFirst = isFirst
        keep(context)
        press.delegate = context.coordinator
        return press
    }

    func updateUIGestureRecognizer(_ press: UILongPressGestureRecognizer, context: Context) {
        keep(context)
        if press.isEnabled != on { press.isEnabled = on }
    }
    private func keep(_ context: Context) {
        let converter = context.converter, space = space
        context.coordinator.skips = skips.map { skips in { skips(converter.convert(globalPoint: $0, to: space)) } }
    }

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

/// The other button of a mouse or a trackpad on an iPad.
struct OtherTap: UIGestureRecognizerRepresentable {
    let press: (_ inWindow: CGPoint, _ inIt: CGPoint) -> Void
    func makeUIGestureRecognizer(context: Context) -> UITapGestureRecognizer {
        let tap = UITapGestureRecognizer()
        tap.buttonMaskRequired = .secondary
        // A finger has no buttons, and would count.
        tap.allowedTouchTypes = [NSNumber(value: UITouch.TouchType.indirectPointer.rawValue)]
        return tap
    }
    func handleUIGestureRecognizerAction(_ tap: UITapGestureRecognizer, context: Context) { if tap.state == .ended { press(context.converter.location(in: .named("window")), context.converter.location(in: .local)) } }
}

extension View {
    /// A finger that is held and then moved draws over it: a page that is only scrolled is left alone. `ends` comes once it
    /// is lifted.
    func drawnOver(_ moves: @escaping (_ from: CGPoint, _ to: CGPoint) -> Void, ends: @escaping () -> Void) -> some View {
        gesture(HeldDrag(after: 0.22, least: 0, space: .local, moves: moves, ends: ends))
    }
}
#endif
