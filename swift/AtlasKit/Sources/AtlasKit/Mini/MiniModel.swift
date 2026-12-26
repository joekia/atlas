import SwiftUI

/// The mini player: a small window of its own over all others, with the song that plays. It plays nothing itself. A press
/// on it goes the way of the player bar's, and while a music video is on it is the video's (`app/ui/pop.js`).
@MainActor @Observable
public final class MiniModel {
    private(set) var isOpen = false
    private(set) var place: MiniPlace
    /// It takes its other form: nothing is on it then but the colours.
    private(set) var isTurning = false

    @ObservationIgnored var keeps: (String) -> Void = { UserDefaults.standard.set($0, forKey: "mini") }
    @ObservationIgnored var tells: (String) -> Void = { _ in }
    @ObservationIgnored private let player: Player
    @ObservationIgnored private let watch: WatchModel
    @ObservationIgnored private let screen: WholeScreen

    init(player: Player, watch: WatchModel, screen: WholeScreen) {
        (self.player, self.watch, self.screen) = (player, watch, screen)
        place = .read(UserDefaults.standard.string(forKey: "mini"))
    }

    // MARK: What is on it

    private var film: WatchFilm? { watch.on == nil ? nil : watch.film }
    var song: Song? {
        guard let on = watch.on else { return player.song }
        // The video's is as it was when it opened. Whether it is loved the player knows.
        var song = on.song
        if on.theirs, let own = player.song, own.id == song.id { song.loved = own.loved }
        return song
    }
    /// What is on it, by a number or a name: a line that is held is let go of when that changes.
    var shown: String { watch.on.map { "video \($0.video.name)" } ?? "\(player.shown.serial)" }
    var goes: Bool { film?.goes ?? player.shown.goes }
    var at: Double { film?.at ?? player.at }
    var length: Double { film?.length ?? player.shown.length }
    var jumps: Bool { film != nil || player.shown.can_jump }
    var can: (previous: Bool, play: Bool, next: Bool, love: Bool) {
        let keys = player.shown.keys, on = watch.on
        return (on != nil || keys.previous.can, on != nil || keys.play.can, on != nil || keys.next.can, keys.love.can && on?.theirs != false)
    }

    enum Press: String { case previous, play, next, love }
    func press(_ what: Press) {
        tells("mini player: \(what.rawValue)")
        switch what {
        case .play: if !watch.pressed(.toggle) { player.press("play") }
        case .next: if !watch.pressed(.next) { player.press("next") }
        case .previous: if !watch.pressed(.previous) { player.press("previous") }
        case .love: player.pressLove()
        }
    }
    func jump(to seconds: Double) { if !watch.pressed(.jump(seconds)) { player.jump(to: seconds) } }

    #if os(macOS)
    // MARK: The window

    /// What stands in it. And how high it stands: the tests keep it behind the wallpaper.
    @ObservationIgnored var content: () -> NSView = { NSView() }
    @ObservationIgnored var level = NSWindow.Level.floating
    @ObservationIgnored private(set) var window: MiniWindow?
    @ObservationIgnored private var closes: CloseGuard?
    @ObservationIgnored private var hears: NSObjectProtocol?

    func toggle() { isOpen ? close() : open() }
    /// The app is about to end.
    func leaves() { if isOpen { keeps(place.kept) } }

    private static var screens: [CGRect] { NSScreen.screens.map { turned($0.visibleFrame) } }
    /// Between the Mac's own way to count, up from the foot of the first screen, and the rule's.
    private static func turned(_ frame: CGRect) -> CGRect { CGRect(x: frame.minX, y: (NSScreen.screens.first?.frame.maxY ?? 0) - frame.maxY, width: frame.width, height: frame.height) }
    private func frame(at: CGPoint) -> CGRect { Self.turned(CGRect(origin: at, size: place.shape.size)) }

    private func open() {
        guard window == nil, let at = place.opens(Self.screens, beside: screen.window?.screen.map { Self.turned($0.visibleFrame) }) else { return }
        let new = MiniWindow(frame(at: at), content())
        new.level = level
        new.canHide = !place.pinned
        window = new
        hears = NotificationCenter.default.addObserver(forName: NSWindow.didMoveNotification, object: new, queue: nil) { [weak self] _ in MainActor.assumeIsolated { self?.moved() } }
        // Closed, the large window is only out of sight while this is open: the way back leads to it.
        if let large = screen.window { closes = CloseGuard(large) }
        isOpen = true
        new.orderFrontRegardless()
        tells("mini player: open")
    }

    func close() {
        guard let window else { return }
        hears.map(NotificationCenter.default.removeObserver)
        (self.window, hears, isOpen, isTurning) = (nil, nil, false, false)
        window.orderOut(nil)
        window.close()
        closes?.leaves()
        closes = nil
        keeps(place.kept)
        tells("mini player: closed")
        // One that was put in the Dock by hand stays there.
        if let large = screen.window, !large.isVisible, !large.isMiniaturized { toFront() }
    }

    /// Back to the large window.
    func back() {
        toFront()
        close()
    }

    /// Brings the large window back, wherever it is: closed while this was open, in the Dock, or under others.
    public func toFront() {
        guard let large = screen.window else { return }
        closes?.stays()
        if NSApplication.shared.isHidden { NSApplication.shared.unhide(nil) }
        if large.isMiniaturized { large.deminiaturize(nil) }
        // To be the app in front is only a wish the Mac may refuse. The window is in sight all the same.
        large.orderFrontRegardless()
        NSApplication.shared.activate()
        large.makeKeyAndOrderFront(nil)
    }

    /// A press on the icon in the Dock. False when the large window was in sight already.
    public func reopens() -> Bool {
        guard let large = screen.window, !large.isVisible else { return false }
        toFront()
        return true
    }

    func pin() {
        place.pinned.toggle()
        window?.canHide = !place.pinned
        keeps(place.kept)
    }

    private func moved() { if let window, !isTurning { place.at = Self.turned(window.frame).origin } }

    /// The window changes at once, and everything on it stands elsewhere then: it goes before, and comes back after.
    func turn(calm: Bool) {
        guard let window, !isTurning else { return }
        isTurning = true
        Task {
            if !calm { try? await Task.sleep(for: .milliseconds(110)) }
            guard self.window === window else { return }
            let to = place.turns(from: Self.turned(window.frame).origin, Self.screens)
            window.setFrame(frame(at: to), display: true)
            // The shadow follows what is drawn, and is worked out anew only when it is asked for.
            window.invalidateShadow()
            keeps(place.kept)
            try? await Task.sleep(for: .milliseconds(20))
            isTurning = false
        }
    }

    /// The keys of the large window that make sense here.
    func took(_ event: NSEvent) -> Bool {
        let flags = event.modifierFlags.intersection([.command, .control, .option, .shift]), main = flags == .command || flags == .control
        let does: Press? = event.keyCode == 49 && flags.isEmpty ? .play : main && event.keyCode == 124 ? .next : main && event.keyCode == 123 ? .previous : nil
        guard let does else { return false }
        if !event.isARepeat { press(does) }
        return true
    }
    #else
    public func reopens() -> Bool { false }
    func toggle() {}
    func leaves() {}
    #endif
}

#if os(macOS)
/// A press on it counts at once and leaves the app in front where it is, and so the large window stays where it is too.
final class MiniWindow: NSPanel {
    init(_ frame: CGRect, _ content: NSView) {
        super.init(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        title = "ATLAS mini player"
        isReleasedWhenClosed = false
        hidesOnDeactivate = false
        collectionBehavior = [.canJoinAllSpaces]
        // Round corners: nothing is drawn where the square ones were.
        (isOpaque, backgroundColor, hasShadow) = (false, .clear, true)
        contentView = content
    }
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }
}

final class MiniHost<Content: View>: NSHostingView<Content> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

/// Stands before a window's own delegate for as long as the mini player is open, and has closing only put it out of sight.
/// All else goes on to that delegate.
@MainActor
private final class CloseGuard: NSObject, NSWindowDelegate {
    private weak var window: NSWindow?
    private var folds: Task<Void, Never>?
    nonisolated(unsafe) private weak var before: (any NSWindowDelegate)?

    init(_ window: NSWindow) {
        (self.window, before) = (window, window.delegate)
        super.init()
        window.delegate = self
    }

    func leaves() {
        stays()
        if window?.delegate === self { window?.delegate = before }
    }
    /// It was asked back while it was on its way out.
    func stays() { folds?.cancel() }

    func windowShouldClose(_ window: NSWindow) -> Bool {
        guard window.styleMask.contains(.fullScreen) else {
            window.orderOut(nil)
            return false
        }
        // Its desktop would stay behind, black. The Mac takes about a second to fold it up.
        window.toggleFullScreen(nil)
        folds?.cancel()
        folds = Task {
            try? await Task.sleep(for: .milliseconds(1200))
            if !Task.isCancelled { window.orderOut(nil) }
        }
        return false
    }

    nonisolated override func responds(to what: Selector!) -> Bool { super.responds(to: what) || before?.responds(to: what) == true }
    nonisolated override func forwardingTarget(for what: Selector!) -> Any? { before?.responds(to: what) == true ? before : super.forwardingTarget(for: what) }
}
#endif
