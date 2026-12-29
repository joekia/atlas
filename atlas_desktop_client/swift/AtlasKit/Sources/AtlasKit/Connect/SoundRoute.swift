#if os(iOS)
import AVFAudio
import AVKit
import SwiftUI

/// Where the sound of this iPhone or iPad comes out. iOS lets no app list or pick speakers by itself: it opens its own list, and says
/// afterwards what was picked.
@MainActor @Observable
final class SoundRoute {
    static let shared = SoundRoute()
    /// What was picked, by the name iOS has for it. None for the device's own speaker.
    private(set) var name: String?
    private(set) var isAirPlay = false

    private init() {
        look()
        // Told on a thread of its own.
        NotificationCenter.default.addObserver(forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.look() } }
    }

    private func look() {
        let out = AVAudioSession.sharedInstance().currentRoute.outputs.first { ![.builtInSpeaker, .builtInReceiver].contains($0.portType) }
        let now = (out?.portName, out?.portType == .airPlay)
        if now.0 != name { name = now.0 }
        if now.1 != isAirPlay { isAirPlay = now.1 }
    }
}

/// Apple's own key for that list, seen through: what it lies on says what it does.
struct RouteKey: UIViewRepresentable {
    func makeUIView(context: Context) -> AVRoutePickerView {
        let key = AVRoutePickerView()
        (key.tintColor, key.activeTintColor, key.backgroundColor) = (.clear, .clear, .clear)
        key.prioritizesVideoDevices = false
        return key
    }
    func updateUIView(_ key: AVRoutePickerView, context: Context) {}
}
#endif
