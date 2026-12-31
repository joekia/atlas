import SwiftUI
#if os(macOS)
import AppKit
#else
import UIKit
#endif

/// A key that was pressed, told the same way on the Mac and on an iPad. The numbers are the Mac's.
struct Struck {
    var code: UInt16
    /// What it writes without the keys that are held with it, in small letters.
    var letter: String?
    var flags: EventModifiers = []
    /// It is still held down.
    var repeats = false
    /// Words are being typed, and how to end that.
    var typing = false
    /// There are words in the field, so that taking back is about those.
    var typed = false
    var endTyping: @MainActor () -> Void = {}
}

/// The keys that work anywhere in the window (`docs/swift/player-bar.md`, section 9). Command and Control count alike.
@MainActor
final class KeyWatch {
    #if os(macOS)
    private var watch: Any?

    init(app: AppModel) {
        watch = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak app] event in
            nonisolated(unsafe) let event = event
            let took = MainActor.assumeIsolated { app.map { Self.took(event, $0) } ?? false }
            return took ? nil : event
        }
    }

    static func took(_ event: NSEvent, _ app: AppModel) -> Bool {
        // The mini player has only the keys that make sense there. What is in the large window does not hear them.
        if let small = app.mini.window, event.window === small { return app.mini.took(event) }
        return took(Struck(code: event.keyCode, letter: event.charactersIgnoringModifiers?.lowercased(), flags: held(event.modifierFlags), repeats: event.isARepeat,
                           typing: event.window?.firstResponder is NSText, typed: (event.window?.firstResponder as? NSText)?.string.isEmpty == false, endTyping: { event.window?.makeFirstResponder(nil) }), app)
    }

    nonisolated static func held(_ flags: NSEvent.ModifierFlags) -> EventModifiers {
        var held = EventModifiers()
        for (one, same) in [(.command, .command), (.control, .control), (.option, .option), (.shift, .shift)] as [(NSEvent.ModifierFlags, EventModifiers)] where flags.contains(one) { held.insert(same) }
        return held
    }
    #endif

    static func took(_ event: Struck, _ app: AppModel) -> Bool {
        // What is in the hand goes back first, wherever the keyboard is.
        if event.code == 53, app.sliding.leaves() || app.letsGo() { return true }
        if app.watch.on != nil { return watchTook(event, app.watch) }
        if app.room.wanted { return roomTook(event, app) }
        app.room.touched = .now
        if app.news.isOpen, app.library.asks.now == nil, let took = newsTook(event, app) { return took }
        // An open menu has the arrows, Space, Return and Esc to itself. They mean something else to the page under it.
        if app.menu.key != nil, let step = menuStep(event.code), event.flags.isDisjoint(with: [.command, .control, .option]) {
            app.menu.step(step)
            return true
        }
        if event.typing {
            if event.code == 53 {
                if app.library.asks.now != nil { return app.shortcut(.leave) }
                // In the Settings only the words go. The next press leaves the field.
                if app.settings.types, !app.settings.typed.isEmpty {
                    app.settings.type("")
                    return true
                }
                event.endTyping()
                return true
            }
            let key = shortcut(event.code, event.letter, event.flags)
            guard event.flags.contains(.command) || event.flags.contains(.control), key == .search || key == .settings || key == .refresh || (key == .undo && !event.typed) else { return false }
            return app.shortcut(key!)
        }
        if app.mapIsOn, app.library.asks.now == nil, let took = mapTook(event, app) { return took }
        // Return is the box's one key.
        if [36, 76].contains(event.code), !event.repeats, case .update(_, _, _, _, let can)? = app.library.asks.now {
            app.library.asks.answer(can ? .yes : nil)
            return true
        }
        guard let key = shortcut(event.code, event.letter, event.flags) else { return false }
        if event.repeats {
            switch key { case .louder, .seek, .scroll: break; default: return true }
        }
        return app.shortcut(key)
    }

    /// The screen after an update: Space and the keys that steer the song go on to the player. The rest are for that screen, or
    /// for nothing: what is under it does not hear them.
    private static func newsTook(_ event: Struck, _ app: AppModel) -> Bool? {
        let flags = event.flags, main = flags.contains(.command) || flags.contains(.control), shift = flags.contains(.shift), bare = !main && !shift && !flags.contains(.option)
        let letter = event.letter ?? ""
        if event.code == 48 || (event.code == 49 && bare) || (event.code == 53 && app.signalIsOpen) { return nil }
        // Search and Settings are under it: it makes way for them.
        if (main && ["f", "k", ","].contains(letter)) || (bare && letter == "/") {
            app.news.shut()
            return nil
        }
        if (bare && event.code == 53) || (main && letter == "[") || (flags.contains(.option) && event.code == 123) {
            app.news.shut()
            return true
        }
        if main || (shift && [123, 124].contains(event.code)) { return nil }
        guard !event.repeats, bare else { return true }
        switch event.code {
        case 124: app.news.turn(to: app.news.at + 1)
        case 123: app.news.turn(to: app.news.at - 1)
        case 36, 76: app.news.next()
        default: break
        }
        return true
    }

    /// A video has all keys to itself, but Tab and Return, which go through its own, and what the Mac does with Command.
    private static func watchTook(_ event: Struck, _ watch: WatchModel) -> Bool {
        let main = event.flags.contains(.command) || event.flags.contains(.control), letter = event.letter ?? ""
        if [48, 36, 76].contains(event.code) { return false }
        let key: WatchModel.Key? = switch event.code {
        case 53: .leave
        case _ where event.flags.contains(.option): nil
        // On an iPad that would be ATLAS's own volume, for the songs after it too, and nothing there shows it or turns it back.
        #if os(macOS)
        case 126: .louder(5)
        case 125: .louder(-5)
        #else
        case 126, 125: .other
        #endif
        case 124: main ? .next : .seek(5)
        case 123: main ? .previous : .seek(-5)
        // These would do something to the page.
        case _ where main: ["r", "f", "k", "l", ",", "["].contains(letter) ? .other : nil
        case 49: .toggle
        default: letter == "f" ? .whole : .other
        }
        guard let key else {
            watch.wake()
            return false
        }
        if event.repeats {
            switch key { case .louder, .seek: break; default: return true }
        }
        watch.key(key)
        return true
    }

    /// Across the room: the keys that steer the player do so and the picture stays. Any other ends it, and does nothing else.
    private static func roomTook(_ event: Struck, _ app: AppModel) -> Bool {
        let letter = event.letter, command = event.flags.contains(.command)
        switch shortcut(event.code, letter, event.flags) {
        case .play, .next, .previous, .love: return event.repeats || app.shortcut(shortcut(event.code, letter, event.flags)!)
        case .louder(let by): return app.shortcut(.louder(by))
        case .seek(let by): return app.shortcut(.seek(by))
        default:
            // The key that called it may still be held down.
            if !event.repeats { app.room.want(false) }
            // With Command it is the Mac's own menus'.
            return !command || ["r", "f", "k", "l", ",", "["].contains(letter ?? "")
        }
    }

    /// What the map does with a key, or none when the key is not the map's. While the map has the keyboard it gets the arrows
    /// and the like itself. Its letters work wherever the keyboard is.
    private static func mapTook(_ event: Struck, _ app: AppModel) -> Bool? {
        guard event.flags.isDisjoint(with: [.command, .control, .option]) else { return nil }
        let has = app.map.hasKeyboard
        if event.code == 53 { return app.map.isAlone ? has ? false : app.map.press("Escape") : nil }
        if let letter = event.letter, ["h", "g", "r", "y"].contains(letter), !event.flags.contains(.shift) { return has ? false : event.repeats || app.map.press(letter) }
        // Space, F and the slash are the app's.
        guard has, ![49, 48].contains(event.code) else { return nil }
        return switch shortcut(event.code, event.letter, event.flags) {
        case .scroll, .seek, nil: false
        default: nil
        }
    }

    nonisolated static func menuStep(_ code: UInt16) -> PopMenu.Step? {
        switch code {
        case 126: .up
        case 125: .down
        case 115: .first
        case 119: .last
        case 49, 36, 76: .press
        case 53, 48: .leave
        default: nil
        }
    }

    nonisolated static func shortcut(_ code: UInt16, _ letter: String?, _ flags: EventModifiers) -> Shortcut? {
        let main = flags.contains(.command) || flags.contains(.control), shift = flags.contains(.shift), other = flags.contains(.option)
        guard !other else { return code == 123 && !main && !shift ? .back : nil }
        return switch (code, main, shift) {
        case (49, false, false): .play
        case (124, true, false): .next
        case (123, true, false): .previous
        case (126, true, false): .louder(5)
        case (125, true, false): .louder(-5)
        case (124, false, true): .seek(5)
        case (123, false, true): .seek(-5)
        case (53, false, false): .leave
        case (51, false, false), (117, false, false): .takeOut
        case (126, false, false): .scroll(.lines(-40))
        case (125, false, false): .scroll(.lines(40))
        case (116, false, false): .scroll(.pages(-1))
        case (121, false, false): .scroll(.pages(1))
        case (115, false, false): .scroll(.top)
        case (119, false, false): .scroll(.bottom)
        default:
            switch (letter, main, shift) {
            case ("l", true, false): .love
            case ("f", false, false): .room
            case ("f", true, false), ("k", true, false), ("/", false, _): .search
            case ("[", true, false): .back
            case ("r", true, false): .refresh
            case ("z", true, false): .undo
            case ("a", true, false): .all
            // The Mac has it in its menu.
            #if os(iOS)
            case (",", true, false): .settings
            #endif
            default: nil
            }
        }
    }
}
