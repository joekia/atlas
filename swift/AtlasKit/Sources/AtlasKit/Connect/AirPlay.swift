#if os(macOS)
import AVKit
import SwiftUI

/// AirPlay on the Mac, for ATLAS alone: the other sounds of the Mac stay where they are. Apple lets a speaker be picked only for
/// a player of its own, so the song goes over to that one (`OtherPlayer`), at the same place, and Apple's list says to which
/// speaker. Which one that was no app is told. A song begins anew with each, so there can be a moment between two of them, and
/// neither a mix nor a headphone correction: those are the engine's.
@MainActor @Observable
final class AirPlay {
    private let player: Player
    @ObservationIgnored private let sound: AVPlayer
    private var wanted = false
    /// Apple's key for its list. It is never seen: the row in Devices is pressed for it.
    @ObservationIgnored fileprivate weak var key: AVRoutePickerView?

    init(player: Player, sound: AVPlayer) {
        (self.player, self.sound) = (player, sound)
        player.goesBy = { [weak self] in self?.signal($0) ?? $0 }
    }

    /// The song goes the way that AirPlay can take. Not any more once the engine was chosen again, wherever that was.
    var isOn: Bool { wanted && !player.shown.engine }

    /// Opens Apple's list, and goes over to its player first.
    func pick() {
        Task {
            await goOver()
            (key?.subviews.first as? NSButton)?.performClick(nil)
        }
    }

    /// Without the list: the tests open none on somebody's screen.
    func goOver() async {
        wanted = true
        await turn(toEngine: false)
    }

    /// Back to the engine and the sound of this Mac.
    func leave() {
        guard isOn else { return }
        wanted = false
        Task { await turn(toEngine: true) }
    }

    /// The other player begins the song anew, so it is told where it was. That holds for one that is paused too.
    private func turn(toEngine: Bool) async {
        guard player.shown.engine != toEngine else { return }
        let (at, song) = (player.at, player.song?.id)
        await player.ask("player_switch", ["engine": .yes(toEngine)])
        if at > 1, player.song?.id == song { player.jump(to: at) }
    }

    /// What the bar says of the sound's way meanwhile.
    private func signal(_ was: Shown.Signal) -> Shown.Signal {
        guard isOn else { return was }
        return .init(format: was.format, mode: "AirPlay", tone: "", more: "Apple's player sends it to the speaker you picked. Not bit-perfect.")
    }

    struct Key: NSViewRepresentable {
        let airPlay: AirPlay
        func makeNSView(context: Context) -> AVRoutePickerView {
            let key = AVRoutePickerView()
            (key.player, key.isRoutePickerButtonBordered) = (airPlay.sound, false)
            airPlay.key = key
            return key
        }
        func updateNSView(_ key: AVRoutePickerView, context: Context) {}
    }
}
#endif
