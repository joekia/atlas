import Foundation
#if os(iOS)
import AVFAudio
#endif

/// What becomes of the music when somebody else needs the sound, as for a call, and when the headphones are pulled out.
@MainActor
final class Breaks {
    private let goes: () -> Bool, stand: () -> Void, goOn: () -> Void
    /// The music stands because of a break, and not because somebody pressed Pause.
    private var waits = false
    private var went = false

    init(goes: @escaping () -> Bool, stand: @escaping () -> Void, goOn: @escaping () -> Void) { (self.goes, self.stand, self.goOn) = (goes, stand, goOn) }

    func began() {
        went = goes()
        waits = waits || went
        if went { stand() }
    }

    /// Looked at with each change. Once somebody has it go on by hand, the break is over: iOS does not always say so.
    func look() {
        let now = goes()
        if now, !went { waits = false }
        went = now
    }

    /// A video was closed. True when the music may go on now, if it is to at all. In a break it goes on after that.
    func mayGoOn(_ wanted: Bool) -> Bool {
        guard waits else { return true }
        waits = wanted
        return false
    }

    /// `may`: the system says that music that was heard before can go on now.
    func ended(may: Bool) {
        if waits, may, !goes() { goOn() }
        waits = false
    }

    /// Nobody wants to hear it from the speaker instead, nor after a call that comes meanwhile.
    func unplugged() {
        waits = false
        if goes() { stand() }
    }
}

#if os(iOS)
/// Says to iOS that ATLAS plays music: heard with the switch on silent and with the screen off. And hears from it when the
/// sound is taken away. The device itself is the engine's (`engine/src/phone.rs`).
@MainActor
final class PhoneSound {
    private let breaks: Breaks
    private var hears: [any NSObjectProtocol] = []

    init(player: Player, watch: WatchModel, note: @escaping @MainActor (String) -> Void) {
        let breaks = Breaks(
            goes: { watch.on == nil ? player.shown.goes || player.shown.opening : watch.film.goes },
            stand: { if !watch.pressed(.pause) { player.press("stand") } },
            goOn: { if !watch.pressed(.play) { player.press("go") } })
        self.breaks = breaks
        player.follows.append { _ in breaks.look() }
        watch.changed = { breaks.look() }
        watch.mayGoOn = { breaks.mayGoOn($0) }
        let isMusic: @MainActor () -> Void = {
            let session = AVAudioSession.sharedInstance()
            do { try session.setCategory(.playback, mode: .default, policy: .longFormAudio) } catch {
                note("sound: iOS refused it as music that is listened to for long. \(error.localizedDescription)")
                do { try session.setCategory(.playback) } catch { note("sound: FAILED, iOS refused it as music. \(error.localizedDescription)") }
            }
        }
        isMusic()
        // iOS's own sound fell over and came back: it has forgotten what ATLAS is.
        hears.append(NotificationCenter.default.addObserver(forName: AVAudioSession.mediaServicesWereResetNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated {
                note("sound: iOS started its sound anew.")
                isMusic()
            }
        })
        let unplugged: @MainActor () -> Void = {
            note("sound: what it was heard on is gone. The song stands.")
            watch.musicStays()
            breaks.unplugged()
        }
        func on(_ name: Notification.Name, _ keys: [String], _ does: @escaping @MainActor ([UInt?]) -> Void) {
            hears.append(NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { told in
                let told = keys.map { told.userInfo?[$0] as? UInt }
                MainActor.assumeIsolated { does(told) }
            })
        }
        on(AVAudioSession.interruptionNotification, [AVAudioSessionInterruptionTypeKey, AVAudioSessionInterruptionOptionKey, AVAudioSessionInterruptionReasonKey]) { told in
            if told[0] == AVAudioSession.InterruptionType.began.rawValue {
                // Headphones that are pulled out can be told as a break too.
                if told[2] == AVAudioSession.InterruptionReason.routeDisconnected.rawValue { return unplugged() }
                note("sound: iOS needs it for something else.")
                breaks.began()
            } else {
                let may = AVAudioSession.InterruptionOptions(rawValue: told[1] ?? 0).contains(.shouldResume)
                note("sound: it is free again\(may ? "" : ", and iOS does not say that music may go on").")
                breaks.ended(may: may)
            }
        }
        on(AVAudioSession.routeChangeNotification, [AVAudioSessionRouteChangeReasonKey]) { told in
            if told[0] == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue { unplugged() }
        }
    }

    isolated deinit { for one in hears { NotificationCenter.default.removeObserver(one) } }
}
#endif
