#if os(macOS)
import AppKit

/// The keys that work anywhere in the window (`docs/swift/player-bar.md`, section 9). Command and Control count alike.
@MainActor
final class KeyWatch {
    private var watch: Any?

    init(app: AppModel) {
        watch = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak app] event in
            nonisolated(unsafe) let event = event
            let took = MainActor.assumeIsolated { app.map { Self.took(event, $0) } ?? false }
            return took ? nil : event
        }
    }

    private static func took(_ event: NSEvent, _ app: AppModel) -> Bool {
        let typing = event.window?.firstResponder is NSText
        if typing {
            guard event.keyCode == 53 else { return false }
            event.window?.makeFirstResponder(nil)
            return true
        }
        guard let key = shortcut(event.keyCode, event.charactersIgnoringModifiers?.lowercased(), event.modifierFlags) else { return false }
        if event.isARepeat {
            switch key { case .louder, .seek: break; default: return true }
        }
        return app.shortcut(key)
    }

    nonisolated static func shortcut(_ code: UInt16, _ letter: String?, _ flags: NSEvent.ModifierFlags) -> Shortcut? {
        let main = flags.contains(.command) || flags.contains(.control), shift = flags.contains(.shift), other = flags.contains(.option)
        guard !other else { return nil }
        return switch (code, main, shift) {
        case (49, false, false): .play
        case (124, true, false): .next
        case (123, true, false): .previous
        case (126, true, false): .louder(5)
        case (125, true, false): .louder(-5)
        case (124, false, true): .seek(5)
        case (123, false, true): .seek(-5)
        case (53, false, false): .leave
        default: letter == "l" && main && !shift ? .love : letter == "f" && !main && !shift ? .room : nil
        }
    }
}
#endif
