#if os(macOS)
import AppKit
import SwiftUI

/// The top of the window. The Mac's own three buttons stand in the middle of the app's top row, before the Back key, and go
/// out of sight with it. The rule is `engine/src/window.rs`, and today's app does the same in `app/src/row.rs`.
struct WindowRow: NSViewRepresentable {
    let app: AppModel
    /// The row is out of sight, and the buttons with it.
    let away: Bool
    /// Somebody is signed in, and the player is there.
    let isIn: Bool

    func makeNSView(context: Context) -> Place { Place(app: app) }
    func updateNSView(_ view: Place, context: Context) {
        view.goes(away)
        view.comes(isIn)
    }

    /// How wide the buttons are, with the room beside them.
    static let take = 80.0

    static func high(_ window: CGSize) -> Double { clamp(64, 0.091 * window.height, 90).rounded() }
    static func edge(_ window: CGSize) -> Double { clamp(24, 0.031 * window.width, 66).rounded() }

    /// What a double click on the row does, by the Mac's setting under Desktop & Dock. It keeps no word until that was changed.
    enum Twice { case enlarge, shrink, nothing }
    static func twice(_ kept: String?) -> Twice {
        switch kept {
        case "Minimize": .shrink
        case "None": .nothing
        // "Maximize", and "Fill" on newer ones.
        default: .enlarge
        }
    }

    static func pressedTwice(_ window: NSWindow?) {
        guard let window, !window.styleMask.contains(.fullScreen) else { return }
        switch twice(UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick")) {
        case .enlarge: window.performZoom(nil)
        case .shrink: window.performMiniaturize(nil)
        case .nothing: break
        }
    }

    final class Place: NSView {
        private weak var app: AppModel?
        private var away = false
        /// The window has a desktop of its own, or is on its way there or back. The buttons are the Mac's then.
        private var full = false
        private var hears: [NSObjectProtocol] = []

        init(app: AppModel) {
            self.app = app
            super.init(frame: .zero)
        }

        required init?(coder: NSCoder) { nil }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            hears.forEach(NotificationCenter.default.removeObserver)
            hears = []
            app?.screen.window = window
            guard let window, parts != nil else { return }
            full = window.styleMask.contains(.fullScreen)
            tell(!full)
            func hear(_ name: Notification.Name, _ does: @escaping @MainActor (Place) -> Void) {
                hears.append(NotificationCenter.default.addObserver(forName: name, object: window, queue: nil) { [weak self] _ in MainActor.assumeIsolated { if let self { does(self) } } })
            }
            hear(NSWindow.didResizeNotification) { $0.place() }
            // After anything that was pressed or moved: also what is laid out anew with no word of it.
            hear(NSWindow.didUpdateNotification) { $0.place() }
            hear(NSWindow.willEnterFullScreenNotification) {
                // They come down with the menu bar there, over the row: with a bar behind them they can be read.
                $0.full = true
                $0.show(true, 0)
                $0.window?.titlebarAppearsTransparent = false
                $0.tell(false)
            }
            hear(NSWindow.willExitFullScreenNotification) {
                // They would be seen in their corner until the window is back.
                $0.window?.titlebarAppearsTransparent = true
                $0.show(false, 0)
                $0.tell(true)
            }
            hear(NSWindow.didExitFullScreenNotification) {
                $0.full = false
                $0.place()
                $0.show(!$0.away, 0.2)
            }
            place()
        }

        isolated deinit { hears.forEach(NotificationCenter.default.removeObserver) }

        /// Not at once: this comes while the window is being laid out.
        private func tell(_ inRow: Bool) { Task { [weak app] in withAnimation(.easeOut(duration: 0.3)) { app?.buttonsTake = inRow ? WindowRow.take : 0 } } }

        /// The strip that the three buttons lie on, and the buttons from left to right.
        private var parts: (strip: NSView, buttons: [NSButton])? {
            let buttons = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].compactMap { window?.standardWindowButton($0) }
            guard buttons.count == 3, let strip = buttons[0].superview?.superview else { return nil }
            return (strip, buttons)
        }

        /// The Mac puts them back in their corner whenever it lays the window out anew, so this is asked often. When all stands
        /// right it changes nothing.
        private func place() {
            guard !full, let window, let (strip, buttons) = parts else { return }
            let size = window.frame.size, high = WindowRow.high(size), step = buttons[1].frame.minX - buttons[0].frame.minX
            // Heights count from the foot here.
            let row = NSRect(x: strip.frame.minX, y: size.height - high, width: strip.frame.width, height: high)
            if strip.frame != row { strip.frame = row }
            for (nth, button) in buttons.enumerated() {
                let to = NSPoint(x: WindowRow.edge(size) + Double(nth) * step, y: ((high - button.frame.height) / 2).rounded())
                if button.frame.origin != to { button.setFrameOrigin(to) }
            }
        }

        private var isIn = false
        /// The system gives the keyboard to the first part that can have it, and that would be the volume. The arrows are to
        /// scroll the page until something is pressed.
        func comes(_ isIn: Bool) {
            guard isIn != self.isIn else { return }
            self.isIn = isIn
            guard isIn else { return }
            Task { [weak self] in
                // Once the player is laid out.
                try? await Task.sleep(for: .milliseconds(50))
                guard let window = self?.window, !(window.firstResponder is NSText) else { return }
                window.makeFirstResponder(nil)
            }
        }

        func goes(_ away: Bool) {
            guard away != self.away else { return }
            self.away = away
            // As long as the row itself takes.
            if !full { show(!away, 0.32) }
        }

        private func show(_ on: Bool, _ seconds: Double) {
            guard let strip = parts?.strip else { return }
            NSAnimationContext.runAnimationGroup {
                $0.duration = seconds
                strip.animator().alphaValue = on ? 1 : 0
            }
        }
    }
}
#endif
