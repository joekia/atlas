#if os(macOS) && ATLAS_TRIAL
import AppKit

/// Presses the tabs and the key for the Settings as a hand does, and writes down how long each takes: until the press is
/// heard, until the page has something to show, and until the main thread has drawn it and rests. Only in a trial build.
@MainActor
enum Clicks {
    private static var rests = 0
    private static func ms(_ from: Double) -> Double { ((CACurrentMediaTime() - from) * 1000).rounded() }

    static func measure(_ app: AppModel, _ file: String) async {
        let watch = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, true, .max) { _, _ in MainActor.assumeIsolated { rests += 1 } }
        CFRunLoopAddObserver(CFRunLoopGetMain(), watch, .commonModes)
        NSApp.windows.first { $0.contentView != nil && $0.frame.width > 800 }?.setFrame(CGRect(x: 60, y: 60, width: 1280, height: 828), display: true)
        try? await Task.sleep(for: .milliseconds(500))
        var lines = ["press | heard | shows | drawn, in ms"]
        for round in 1...3 {
            for name in ["Orbits", "Explore", "Library", "Playlists", "Favorites", "Inbox", "Settings"] {
                guard let window = NSApp.windows.first(where: { $0.contentView != nil && $0.frame.width > 800 }), let at = place(name, in: window) else { lines.append("\(name): no such key"); continue }
                func send(_ kind: NSEvent.EventType) {
                    if let event = NSEvent.mouseEvent(with: kind, location: at, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1) { NSApp.postEvent(event, atStart: false) }
                }
                let isThere: () -> Bool = { name == "Settings" ? app.settings.isOpen : !app.settings.isOpen && app.library.here?.place.tab?.name == name }
                let from = CACurrentMediaTime()
                send(.leftMouseDown); send(.leftMouseUp)
                var heard: Double?, shows: Double?
                while ms(from) < 4000 {
                    if heard == nil, isThere() { heard = ms(from) }
                    if heard != nil, name == "Settings" || app.library.here?.content != nil { shows = ms(from); break }
                    try? await Task.sleep(for: .milliseconds(1))
                }
                let now = rests
                while rests < now + 2, ms(from) < 6000 { try? await Task.sleep(for: .milliseconds(1)) }
                lines.append("\(round) \(name) | \(heard.map { "\(Int($0))" } ?? "never") | \(shows.map { "\(Int($0))" } ?? "never") | \(Int(ms(from)))")
                try? await Task.sleep(for: .milliseconds(name == "Orbits" && round == 1 ? 3000 : 1200))
                if name == "Settings" { app.settings.shut(); try? await Task.sleep(for: .milliseconds(600)) }
            }
        }
        try? lines.joined(separator: "\n").write(toFile: file, atomically: true, encoding: .utf8)
    }

    /// The middle of the key that is called so, in a window of 1280 by 828. Asking the window for its keys only works while
    /// something like VoiceOver is on.
    private static func place(_ name: String, in window: NSWindow) -> CGPoint? {
        guard let high = window.contentView?.bounds.height else { return nil }
        let across = ["Orbits": 428.0, "Explore": 508, "Library": 591, "Playlists": 676, "Favorites": 768, "Inbox": 852, "Settings": 1223]
        return across[name].map { CGPoint(x: $0, y: high - (name == "Settings" ? 38 : 27)) }
    }
}
#endif
