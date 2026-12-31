#if os(macOS)
import AppKit

/// Under ATLAS in the Dock: the song, and the player's three keys. Windows has them under the picture in its taskbar (Joey, Dec 30,
/// 2026: "Can we add this feature that's on windows?").
extension AppModel {
    /// Asked for each time it opens.
    public func dockMenu() -> NSMenu {
        let menu = NSMenu(), player = barPlayer, keys = player.shown.keys, video = watch.on != nil
        menu.autoenablesItems = false
        guard stage == .signedIn else { return menu }
        if !video, let song = player.song {
            for words in [name(song.title, or: "No title"), song.artist ?? ""] where !words.isEmpty {
                let line = NSMenuItem(title: words.count > 60 ? words.prefix(59) + "…" : words, action: nil, keyEquivalent: "")
                line.isEnabled = false
                menu.addItem(line)
            }
            menu.addItem(.separator())
        }
        menu.addItem(DockKey("Previous", can: video || keys.previous.can) { [self] in if !watch.pressed(.previous) { barPlayer.press("previous") } })
        menu.addItem(DockKey((video ? watch.film.goes : keys.play.sign == "pause") ? "Pause" : "Play", can: video || keys.play.can) { [self] in if !watch.pressed(.toggle) { barPlayer.press("play") } })
        menu.addItem(DockKey("Next", can: video || keys.next.can) { [self] in if !watch.pressed(.next) { barPlayer.press("next") } })
        return menu
    }
}

private final class DockKey: NSMenuItem {
    private let does: () -> Void
    init(_ words: String, can: Bool, _ does: @escaping () -> Void) {
        self.does = does
        super.init(title: words, action: #selector(press), keyEquivalent: "")
        (target, isEnabled) = (self, can)
    }
    required init(coder: NSCoder) { fatalError("It is never read from a file.") }
    @objc private func press() { does() }
}
#endif
