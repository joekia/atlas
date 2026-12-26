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

    static func took(_ event: NSEvent, _ app: AppModel) -> Bool {
        // The mini player has only the keys that make sense there. What is in the large window does not hear them.
        if let small = app.mini.window, event.window === small { return app.mini.took(event) }
        if app.watch.on != nil { return watchTook(event, app.watch) }
        if app.room.wanted { return roomTook(event, app) }
        app.room.touched = .now
        if app.news.isOpen, app.library.asks.now == nil, let took = newsTook(event, app) { return took }
        // An open menu has the arrows, Space, Return and Esc to itself. They mean something else to the page under it.
        if app.menu.key != nil, let step = menuStep(event.keyCode), event.modifierFlags.isDisjoint(with: [.command, .control, .option]) {
            app.menu.step(step)
            return true
        }
        let typing = event.window?.firstResponder is NSText
        if typing {
            if event.keyCode == 53 {
                if app.library.asks.now != nil { return app.shortcut(.leave) }
                // In the Settings only the words go. The next press leaves the field.
                if app.settings.types, !app.settings.typed.isEmpty {
                    app.settings.type("")
                    return true
                }
                event.window?.makeFirstResponder(nil)
                return true
            }
            let key = shortcut(event.keyCode, event.charactersIgnoringModifiers?.lowercased(), event.modifierFlags)
            guard event.modifierFlags.contains(.command) || event.modifierFlags.contains(.control), key == .search || key == .refresh else { return false }
            return app.shortcut(key!)
        }
        if app.mapIsOn, app.library.asks.now == nil, let took = mapTook(event, app) { return took }
        guard let key = shortcut(event.keyCode, event.charactersIgnoringModifiers?.lowercased(), event.modifierFlags) else { return false }
        if event.isARepeat {
            switch key { case .louder, .seek, .scroll: break; default: return true }
        }
        return app.shortcut(key)
    }

    /// The screen after an update: Space and the keys that steer the song go on to the player. The rest are for that screen, or
    /// for nothing: what is under it does not hear them.
    private static func newsTook(_ event: NSEvent, _ app: AppModel) -> Bool? {
        let flags = event.modifierFlags, main = flags.contains(.command) || flags.contains(.control), shift = flags.contains(.shift), bare = !main && !shift && !flags.contains(.option)
        let letter = event.charactersIgnoringModifiers?.lowercased() ?? ""
        if event.keyCode == 48 || (event.keyCode == 49 && bare) || (event.keyCode == 53 && app.signalIsOpen) { return nil }
        // Search and Settings are under it: it makes way for them.
        if (main && ["f", "k", ","].contains(letter)) || (bare && letter == "/") {
            app.news.shut()
            return nil
        }
        if (bare && event.keyCode == 53) || (main && letter == "[") || (flags.contains(.option) && event.keyCode == 123) {
            app.news.shut()
            return true
        }
        if main || (shift && [123, 124].contains(event.keyCode)) { return nil }
        guard !event.isARepeat, bare else { return true }
        switch event.keyCode {
        case 124: app.news.turn(to: app.news.at + 1)
        case 123: app.news.turn(to: app.news.at - 1)
        case 36, 76: app.news.next()
        default: break
        }
        return true
    }

    /// A video has all keys to itself, but Tab and Return, which go through its own, and what the Mac does with Command.
    private static func watchTook(_ event: NSEvent, _ watch: WatchModel) -> Bool {
        let main = event.modifierFlags.contains(.command) || event.modifierFlags.contains(.control), letter = event.charactersIgnoringModifiers?.lowercased() ?? ""
        if [48, 36, 76].contains(event.keyCode) { return false }
        let key: WatchModel.Key? = switch event.keyCode {
        case 53: .leave
        case _ where event.modifierFlags.contains(.option): nil
        case 126: .louder(5)
        case 125: .louder(-5)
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
        if event.isARepeat {
            switch key { case .louder, .seek: break; default: return true }
        }
        watch.key(key)
        return true
    }

    /// Across the room: the keys that steer the player do so and the picture stays. Any other ends it, and does nothing else.
    private static func roomTook(_ event: NSEvent, _ app: AppModel) -> Bool {
        let letter = event.charactersIgnoringModifiers?.lowercased(), command = event.modifierFlags.contains(.command)
        switch shortcut(event.keyCode, letter, event.modifierFlags) {
        case .play, .next, .previous, .love: return event.isARepeat || app.shortcut(shortcut(event.keyCode, letter, event.modifierFlags)!)
        case .louder(let by): return app.shortcut(.louder(by))
        case .seek(let by): return app.shortcut(.seek(by))
        default:
            // The key that called it may still be held down.
            if !event.isARepeat { app.room.want(false) }
            // With Command it is the Mac's own menus'.
            return !command || ["r", "f", "k", "l", ",", "["].contains(letter ?? "")
        }
    }

    /// What the map does with a key, or none when the key is not the map's. While the map has the keyboard it gets the arrows
    /// and the like itself. Its letters work wherever the keyboard is.
    private static func mapTook(_ event: NSEvent, _ app: AppModel) -> Bool? {
        guard event.modifierFlags.isDisjoint(with: [.command, .control, .option]) else { return nil }
        let has = app.map.hasKeyboard
        if event.keyCode == 53 { return app.map.isAlone ? has ? false : app.map.press("Escape") : nil }
        if let letter = event.charactersIgnoringModifiers?.lowercased(), ["h", "g", "r", "y"].contains(letter), !event.modifierFlags.contains(.shift) { return has ? false : event.isARepeat || app.map.press(letter) }
        // Space, F and the slash are the app's.
        guard has, ![49, 48].contains(event.keyCode) else { return nil }
        return switch shortcut(event.keyCode, event.charactersIgnoringModifiers?.lowercased(), event.modifierFlags) {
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

    nonisolated static func shortcut(_ code: UInt16, _ letter: String?, _ flags: NSEvent.ModifierFlags) -> Shortcut? {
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
            default: nil
            }
        }
    }
}
#endif
