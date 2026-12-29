#if os(macOS)
import AppKit
import SwiftUI

/// Where the window is held to move it, and pressed twice to make it larger, as by a title bar. It lies behind the keys of a
/// row and gets only what lands beside them. A gesture on the row itself would hold back every press on a key until the Mac
/// is sure that no second one follows: 0.4 seconds.
struct WindowPlace: NSViewRepresentable {
    /// Told in a test.
    var twice: @MainActor (NSWindow?) -> Void = WindowRow.pressedTwice

    func makeNSView(context: Context) -> Place { Place() }
    func updateNSView(_ place: Place, context: Context) { place.twice = twice }

    final class Place: NSView {
        var twice: @MainActor (NSWindow?) -> Void = { _ in }
        override var mouseDownCanMoveWindow: Bool { false }
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
        override func mouseDown(with event: NSEvent) {
            if event.clickCount == 2 { twice(window) } else if event.clickCount == 1 { window?.performDrag(with: event) }
        }
    }
}
#endif
