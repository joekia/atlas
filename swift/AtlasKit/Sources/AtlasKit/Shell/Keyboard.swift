import SwiftUI

extension EnvironmentValues {
    /// How much of the window the keyboard on the screen covers, from the foot up. Nothing on a Mac.
    @Entry var keyboard = 0.0
}

#if os(iOS)
/// The keyboard on the screen: what is in the way of it ends above it, and the field that is typed in is moved into sight.
@MainActor @Observable
final class Keyboard {
    private(set) var high = 0.0
    @ObservationIgnored private var hears: [any NSObjectProtocol] = []

    init() {
        let center = NotificationCenter.default
        hears = [
            center.addObserver(forName: UIResponder.keyboardWillChangeFrameNotification, object: nil, queue: .main) { [weak self] told in
                let end = (told.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect) ?? .zero
                let takes = (told.userInfo?[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double) ?? 0.25
                MainActor.assumeIsolated { self?.turn(end, takes) }
            },
            center.addObserver(forName: UIResponder.keyboardDidShowNotification, object: nil, queue: .main) { _ in MainActor.assumeIsolated { Self.showField() } },
        ]
    }

    isolated deinit { for one in hears { NotificationCenter.default.removeObserver(one) } }

    private func turn(_ end: CGRect, _ takes: Double) {
        guard let window = Self.window else { return }
        let covers = window.bounds.intersection(window.convert(end, from: nil))
        // One that floats over a corner of an iPad is in nobody's way.
        let now = covers.isNull || covers.width < window.bounds.width - 1 || covers.maxY < window.bounds.maxY - 1 ? 0 : covers.height
        if now != high { withAnimation(.easeOut(duration: takes)) { high = now } }
    }

    static var window: UIWindow? { UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first }

    /// A page that opens does not have the keyboard of the one before over it.
    static func endsTyping() { window?.endEditing(true) }
    static var types: Bool { let first = window?.first; return first is UITextField || first is UITextView }

    private static func showField() {
        guard let field = window.flatMap(typed) else { return }
        var over = field.superview
        while let one = over, !(one is UIScrollView) { over = one.superview }
        guard let page = over as? UIScrollView else { return }
        page.scrollRectToVisible(field.convert(field.bounds, to: page).insetBy(dx: 0, dy: -24), animated: true)
    }

    private static func typed(_ view: UIView) -> UIView? {
        if view.isFirstResponder { return view }
        for under in view.subviews { if let found = typed(under) { return found } }
        return nil
    }
}

/// Hears of each touch in the window that was a tap, and takes it from nobody.
struct TouchesBeside: UIViewRepresentable {
    let hears: (UITapGestureRecognizer) -> Void

    final class Joins: UIView, UIGestureRecognizerDelegate {
        var hears: (UITapGestureRecognizer) -> Void = { _ in }
        private lazy var tap = UITapGestureRecognizer(target: self, action: #selector(tapped))
        @objc private func tapped() { hears(tap) }
        func gestureRecognizer(_ one: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }
        /// Nobody types: the touch is not even looked at.
        func gestureRecognizer(_ one: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool { Keyboard.types }
        override func didMoveToWindow() {
            super.didMoveToWindow()
            tap.view?.removeGestureRecognizer(tap)
            (tap.cancelsTouchesInView, tap.delaysTouchesEnded, tap.delegate) = (false, false, self)
            window?.addGestureRecognizer(tap)
        }
    }
    func makeUIView(context: Context) -> Joins {
        let view = Joins()
        view.isUserInteractionEnabled = false
        return view
    }
    func updateUIView(_ view: Joins, context: Context) { view.hears = hears }
}

extension AppModel {
    /// A tap beside the field of the search, or of Settings' own, takes the keyboard away. The keys of the header do that themselves.
    func touched(beside tap: UITapGestureRecognizer) {
        guard searchIsTyped || settings.types, let window = tap.view as? UIWindow, let field = window.first as? UIView else { return }
        let at = tap.location(in: window), its = field.convert(field.bounds, to: window)
        guard at.y > (searchIsTyped ? its.maxY + 12 : 0), !its.insetBy(dx: -14, dy: -12).contains(at) else { return }
        endSearch()
    }
}

/// How the device may be held. An iPhone on its side is too low for the pages; a video and the picture across the room may lie
/// there, and while music plays that picture comes when the iPhone is laid down (`AppModel.mayLie`).
@MainActor
public enum Upright {
    private static var isFree = false
    public static var ways: UIInterfaceOrientationMask { UIDevice.current.userInterfaceIdiom == .pad ? .all : isFree ? .allButUpsideDown : .portrait }

    static func turns(free: Bool) {
        guard free != isFree else { return }
        isFree = free
        Keyboard.window?.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
    }
}
#endif
