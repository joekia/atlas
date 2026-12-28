#if os(iOS)
import UIKit

/// Whether ATLAS can be seen. While music plays iOS keeps the app awake with the screen off or another app in front, and then
/// nothing is drawn: it would cost battery for nobody, and the graphics chip is not to be used there.
@MainActor
final class Sight {
    static let shared = Sight()
    /// Said after `isOut` has changed.
    static let changed = Notification.Name("local.atlas.swift.sight")
    private(set) var isOut = UIApplication.shared.applicationState == .background

    private init() {
        let center = NotificationCenter.default
        for (name, out) in [(UIApplication.didEnterBackgroundNotification, true), (UIApplication.willEnterForegroundNotification, false)] {
            center.addObserver(forName: name, object: nil, queue: nil) { _ in MainActor.assumeIsolated { self.turn(out) } }
        }
    }

    private func turn(_ out: Bool) {
        guard out != isOut else { return }
        isOut = out
        NotificationCenter.default.post(name: Self.changed, object: nil)
    }
}
#endif
