#if !os(macOS)
import ObjectiveC
import SwiftUI
import UIKit

extension UIView {
    /// What has the keyboard, among this and all that is in it.
    var first: UIView? { isFirstResponder ? self : subviews.lazy.compactMap(\.first).first }
}

/// A real keyboard on an iPad. SwiftUI hears of a key only where something has the keyboard, and mostly nothing has. The
/// window hears of all of them first: the app's own keys are taken there, as on the Mac, and the rest go on as they would.
@MainActor
enum WindowKeys {
    static var hears: (Struck) -> Bool = { _ in false }
    /// The keys that were taken, until they are let go. One that is held down repeats, which iOS leaves to the app.
    private static var held: [UIKeyboardHIDUsage: Task<Void, Never>?] = [:]
    private static var listens = false
    /// Command, Shift and the like, as they were with the last touch or click.
    private(set) static var with: EventModifiers = []

    static func listen() {
        guard !listens, let way = class_getInstanceMethod(UIWindow.self, #selector(UIWindow.sendEvent(_:))) else { return }
        listens = true
        typealias Sends = @convention(c) (UIWindow, Selector, UIEvent) -> Void
        let before = unsafeBitCast(method_getImplementation(way), to: Sends.self)
        let mine: @convention(block) (UIWindow, UIEvent) -> Void = { window, event in
            MainActor.assumeIsolated { with = flags(event.modifierFlags) }
            if let event = event as? UIPressesEvent, MainActor.assumeIsolated({ took(event, window) }) { return }
            before(window, #selector(UIWindow.sendEvent(_:)), event)
        }
        method_setImplementation(way, imp_implementationWithBlock(mine))
    }

    /// Whether all that it tells of was the app's.
    private static func took(_ event: UIPressesEvent, _ window: UIWindow) -> Bool {
        var others = false
        for press in event.allPresses {
            guard let key = press.key else { others = true; continue }
            switch press.phase {
            case .began:
                let struck = struck(key, window)
                guard let struck, hears(struck) else { others = true; continue }
                held.updateValue(repeats(struck), forKey: key.keyCode)
            case .ended, .cancelled:
                guard let was = held.removeValue(forKey: key.keyCode) else { others = true; continue }
                was?.cancel()
            default: if held[key.keyCode] == nil { others = true }
            }
        }
        return !others
    }

    private static func repeats(_ struck: Struck) -> Task<Void, Never>? {
        switch KeyWatch.shortcut(struck.code, struck.letter, struck.flags) { case .scroll, .seek: break; default: return nil }
        var struck = struck
        struck.repeats = true
        return Task { [struck] in
            try? await Task.sleep(for: .milliseconds(400))
            // Not for ever, should the end of it never be told.
            for _ in 0..<600 {
                guard !Task.isCancelled else { return }
                _ = hears(struck)
                try? await Task.sleep(for: .milliseconds(60))
            }
        }
    }

    private static func flags(_ held: UIKeyModifierFlags) -> EventModifiers {
        var flags = EventModifiers()
        for (one, same) in [(.command, .command), (.control, .control), (.alternate, .option), (.shift, .shift)] as [(UIKeyModifierFlags, EventModifiers)] where held.contains(one) { flags.insert(same) }
        return flags
    }

    private static func struck(_ key: UIKey, _ window: UIWindow) -> Struck? {
        let flags = flags(key.modifierFlags)
        let code = code(key.keyCode), first = window.first
        // The volume is the iPad's own there, and there is no dial to turn it back with.
        if [126, 125].contains(code), flags.contains(.command) || flags.contains(.control) { return nil }
        return Struck(code: code, letter: key.charactersIgnoringModifiers.lowercased(), flags: flags, typing: first is UITextField || first is UITextView, typed: (first as? any UIKeyInput)?.hasText ?? false, endTyping: { window.endEditing(true) })
    }

    /// The Mac's number for a key. Letters go by what they write.
    static func code(_ key: UIKeyboardHIDUsage) -> UInt16 {
        switch key {
        case .keyboardSpacebar: 49
        case .keyboardTab: 48
        case .keyboardReturnOrEnter: 36
        case .keypadEnter: 76
        case .keyboardEscape: 53
        case .keyboardDeleteOrBackspace: 51
        case .keyboardDeleteForward: 117
        case .keyboardUpArrow: 126
        case .keyboardDownArrow: 125
        case .keyboardRightArrow: 124
        case .keyboardLeftArrow: 123
        case .keyboardPageUp: 116
        case .keyboardPageDown: 121
        case .keyboardHome: 115
        case .keyboardEnd: 119
        default: .max
        }
    }
}
#endif
