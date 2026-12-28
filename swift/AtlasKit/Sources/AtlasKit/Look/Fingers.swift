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
extension View {
    /// A finger that is held and then moved draws over it: a page that is only scrolled is left alone. `ends` comes once it
    /// is lifted.
    func drawnOver(_ moves: @escaping (_ from: CGPoint, _ to: CGPoint) -> Void, ends: @escaping () -> Void) -> some View {
        gesture(LongPressGesture(minimumDuration: 0.22).sequenced(before: DragGesture(minimumDistance: 0))
            .onChanged { if case .second(true, let drag?) = $0 { moves(drag.startLocation, drag.location) } }
            .onEnded { _ in ends() })
    }
}
#endif
