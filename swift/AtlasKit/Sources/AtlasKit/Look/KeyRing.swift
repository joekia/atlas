import SwiftUI

/// Whether the keyboard or the mouse was used last. The frame that says where the keyboard is, is for whoever got there with
/// the keyboard: a click also takes the keyboard to the waveform or the dial, and has no use for a frame round it.
@MainActor
final class LastUsed {
    static let shared = LastUsed()
    #if os(macOS)
    private(set) var isKeyboard = false
    private var watch: Any?

    /// From the start of the app on. Hearing of it twice does nothing.
    func listen() {
        guard watch == nil else { return }
        watch = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown, .rightMouseDown, .otherMouseDown]) { event in
            MainActor.assumeIsolated { LastUsed.shared.isKeyboard = event.type == .keyDown }
            return event
        }
    }
    #else
    // A touch takes the keyboard nowhere there.
    let isKeyboard = true
    func listen() {}
    #endif
}

private struct KeyRing<Ring: View>: ViewModifier {
    let focused: Bool
    let ring: Ring
    @State private var shows = false

    func body(content: Content) -> some View {
        content
            .overlay { if focused, shows { ring } }
            .onChange(of: focused, initial: true) { shows = focused && LastUsed.shared.isKeyboard }
    }
}

extension View {
    /// The frame round what has the keyboard, when the keyboard brought it there. As `:focus-visible` in today's app.
    func keyRing(_ focused: Bool, @ViewBuilder _ ring: () -> some View) -> some View { modifier(KeyRing(focused: focused, ring: ring())) }
}
