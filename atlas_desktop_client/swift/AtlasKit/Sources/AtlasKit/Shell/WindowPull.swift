import SwiftUI

#if os(iOS)
/// What a finger does to the whole window, wherever it comes down: down, and Now playing goes; from the left edge inwards, and the
/// page before comes back. It lies on nothing, so that each press gets where it was meant to go.
struct WindowPull: UIGestureRecognizerRepresentable {
    let app: AppModel
    let window: CGSize
    /// The bar is not part of it: its line and its dial are pulled too.
    let deck: Double
    fileprivate enum Way { case down, back }

    final class Hand: NSObject, UIGestureRecognizerDelegate {
        fileprivate var app: AppModel?, high = 0.0, isSmall = false, way = Way.down

        /// Lists wait until it is clear that this is not meant.
        func gestureRecognizer(_ pull: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool {
            guard let app, other.view is UIScrollView, other is UIPanGestureRecognizer else { return false }
            return app.nowIsOpen || !isSmall && pull.location(in: nil).x <= Swipe.edge(isSmall)
        }

        func gestureRecognizerShouldBegin(_ pull: UIGestureRecognizer) -> Bool {
            guard let app, let pull = pull as? UIPanGestureRecognizer, let window = pull.view?.window, app.library.asks.now == nil, !app.isCovered else { return false }
            let speed = pull.velocity(in: window), moved = pull.translation(in: window), at = pull.location(in: window)
            let from = CGPoint(x: at.x - moved.x, y: at.y - moved.y)
            guard from.y < high else { return false }
            if speed.x > 1.4 * abs(speed.y) {
                way = .back
                return !isSmall && from.x <= Swipe.edge(isSmall) && !app.mapIsOn && (app.nowIsOpen || app.library.canGoBack || app.settings.isOpen)
            }
            guard app.nowIsOpen, speed.y > 1.2 * abs(speed.x) else { return false }
            way = .down
            // A list is scrolled up first. Once it is at its top, this is the way down.
            var over = window.hitTest(from, with: nil), isInList = false
            while let one = over {
                // The words go along with the song by themselves. Only once somebody has scrolled them are they a list: on an iPad they
                // have half the page, and it is to go down from anywhere (Joey, Dec 29).
                if !isSmall, let words = one as? WordsView, words.following { over = one.superview; continue }
                // One that goes sideways has the covers in it, and is none.
                if let list = one as? UIScrollView, list.contentSize.width <= list.bounds.width + 1 {
                    if list.contentSize.height > list.bounds.height + 1, list.contentOffset.y > 1 - list.adjustedContentInset.top { return false }
                    isInList = true
                }
                over = one.superview
            }
            // On a small screen everything but the lists has it already (`pullsNow`).
            return !isSmall || isInList
        }
    }
    func makeCoordinator(converter: CoordinateSpaceConverter) -> Hand { Hand() }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pull = UIPanGestureRecognizer()
        (pull.maximumNumberOfTouches, pull.delegate) = (1, context.coordinator)
        tell(context.coordinator)
        return pull
    }
    func updateUIGestureRecognizer(_ pull: UIPanGestureRecognizer, context: Context) { tell(context.coordinator) }
    private func tell(_ hand: Hand) { (hand.app, hand.high, hand.isSmall) = (app, window.isSmall ? window.height : window.height - deck, window.isSmall) }

    func handleUIGestureRecognizerAction(_ pull: UIPanGestureRecognizer, context: Context) {
        let far = pull.translation(in: nil), speed = pull.velocity(in: nil), isDown = context.coordinator.way == .down
        switch pull.state {
        case .began, .changed: if isDown { app.pullNow(far.y, of: window.height) } else { app.pulledBack = max(0, far.x) }
        case .ended:
            if isDown { app.letNowGo(far.y, bound: far.y + 0.25 * speed.y, of: window.height) } else if far.x > 80 { app.goesBack() } else { app.staysHere() }
        case .cancelled, .failed: if isDown { if app.sheet.isHeld { app.sheet.rises() } } else { app.staysHere() }
        default: break
        }
    }
}
#endif

extension AppModel {
    /// The finger went far enough: the page before, at once. Now playing was pulled aside then, and does not go down as well.
    func goesBack() {
        pulledBack = 0
        nowIsOpen ? shutNow() : back()
    }
    func staysHere() { withAnimation(moving.isCalm ? nil : .spring(duration: 0.3, bounce: 0)) { pulledBack = 0 } }
}

/// An iPad's Now playing: over the page, under the header and the bar, where the finger or its own motion has it.
struct WideNow<Song: View>: View {
    let app: AppModel
    let deck: Double
    @ViewBuilder let song: () -> Song
    @Environment(\.window) private var window

    var body: some View {
        let sheet = app.sheet, round = sheet.moves || app.pulledBack > 0 ? 24.0 : 0
        ZStack {
            Color.black.opacity(0.55 * (1 - sheet.far))
            ZStack { Color(0x050505); Backdrop(app: app) }
                .frame(width: window.width, height: window.height)
                .clipShape(.rect(topLeadingRadius: round, topTrailingRadius: round))
                .contentShape(.rect)
                .geometryGroup()
                .offset(x: app.pulledBack, y: sheet.far * window.height)
            // The bar has no ground of its own: what is pulled down ends over it.
            song()
                .frame(width: window.width, height: window.height)
                .geometryGroup()
                .offset(x: app.pulledBack, y: sheet.far * window.height)
                .clipShape(Above(deck: deck))
        }
        .allowsHitTesting(!sheet.isLeaving)
        .onAppear { sheet.isDrawn() }
    }

    private struct Above: Shape {
        let deck: Double
        func path(in place: CGRect) -> Path { Path(CGRect(x: place.minX, y: place.minY, width: place.width, height: max(0, place.height - deck))) }
    }
}
