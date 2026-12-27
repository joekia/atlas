import SwiftUI

/// The dark that comes over the window, and the window that takes the whole screen in it: for music videos and for across
/// the room. On the Mac this is the way from before full screen had a desktop of its own: the window covers the menu bar and
/// the Dock where it is, at once, with nothing sliding by.
@MainActor @Observable
final class WholeScreen {
    /// How dark it is, from 0 to 1.
    private(set) var dark = 0.0
    private(set) var isOn = false
    /// How large the window was before. The page under it keeps that size, so nothing in it is laid out anew or loses its place.
    private(set) var kept: CGSize?

    /// Goes to a darkness, and comes back when it is there.
    func dark(_ to: Double, _ seconds: Double) async {
        let takes = seconds * abs(to - dark)
        withAnimation(.easeInOut(duration: takes)) { dark = to }
        try? await Task.sleep(for: .seconds(takes))
    }

    #if os(macOS)
    @ObservationIgnored weak var window: NSWindow?
    @ObservationIgnored private var was: (frame: NSRect, style: NSWindow.StyleMask, shows: NSApplication.PresentationOptions)?

    /// Gives the window the whole screen, or puts it back as it was. One that has a desktop of its own keeps it.
    func take(_ on: Bool) {
        guard on != isOn else { return }
        isOn = on
        guard let window else { return }
        if on {
            guard !window.styleMask.contains(.fullScreen), let screen = window.screen else { return }
            kept = window.contentView?.frame.size
            was = (window.frame, window.styleMask, NSApplication.shared.presentationOptions)
            NSApplication.shared.presentationOptions = [.autoHideDock, .autoHideMenuBar]
            // With a title it would have round corners, and end under the menu bar.
            KeepsKeyboard.shared.of(window)
            window.styleMask.subtract([.titled, .miniaturizable, .resizable])
            window.setFrame(screen.frame, display: true)
            window.isMovable = false
        } else if let was {
            self.was = nil
            NSApplication.shared.presentationOptions = was.shows
            window.setFrame(was.frame, display: true)
            window.isMovable = true
            window.styleMask = was.style
            // The title comes back on the inside of the frame or on its outside.
            if window.frame != was.frame { window.setFrame(was.frame, display: true) }
            KeepsKeyboard.shared.of(nil)
            kept = nil
        }
        window.makeFirstResponder(nil)
    }
    #else
    /// There the app has it already.
    func take(_ on: Bool) { isOn = on }
    #endif
}

#if os(macOS)
/// A window with no title can't have the keyboard, unless its class says so. SwiftUI makes the app's window, of a class of
/// its own, so that class is given another answer for the one window that has the whole screen.
@MainActor
private final class KeepsKeyboard {
    static let shared = KeepsKeyboard()
    private weak var window: NSWindow?
    private var taught: Set<ObjectIdentifier> = []

    func of(_ window: NSWindow?) {
        self.window = window
        guard let window, let kind = object_getClass(window), taught.insert(ObjectIdentifier(kind)).inserted else { return }
        for question in [#selector(getter: NSWindow.canBecomeKey), #selector(getter: NSWindow.canBecomeMain)] {
            guard let method = class_getInstanceMethod(kind, question) else { continue }
            typealias Asks = @convention(c) (NSWindow, Selector) -> Bool
            let before = unsafeBitCast(method_getImplementation(method), to: Asks.self)
            let answer: @convention(block) (NSWindow) -> Bool = { one in MainActor.assumeIsolated { KeepsKeyboard.shared.window === one } || before(one, question) }
            // Added to the class itself when it only has it from the one above.
            class_replaceMethod(kind, question, imp_implementationWithBlock(answer), method_getTypeEncoding(method))
        }
    }
}
#endif

/// Black over everything, as far as it is dark.
struct Veil: View {
    let screen: WholeScreen
    var body: some View { if screen.dark > 0 { Color.black.opacity(screen.dark).contentShape(.rect).accessibilityHidden(true) } }
}
