#if os(macOS)
import AVKit
import SwiftUI

/// AirPlay on the Mac, for ATLAS alone: the other sounds of the Mac stay where they are. Apple lets a speaker be picked only for
/// a player of its own, so the song goes over to that one (`OtherPlayer`), and Apple's list says to which speaker.
///
/// Opening the list changes nothing. Once a speaker is picked, Apple's player begins beside the engine, at the same place, and the
/// engine stops when it runs. The way back is the same the other way round. The place, how loud it is, and whether it plays or is
/// paused stay as they are. A song begins anew with each, so there can be a moment between two of them, and neither a mix nor a
/// headphone correction: those are the engine's.
@MainActor @Observable
final class AirPlay {
    private let player: Player
    @ObservationIgnored fileprivate let other: OtherPlayer
    private var wanted = false
    /// The speaker's name, where Apple's player says it.
    private(set) var speaker: String?
    /// Another key for each time: a key remembers the speaker that was picked, and the next list is to begin with none.
    fileprivate private(set) var round = 0
    /// Apple's key for its list. It is never seen: the row in Devices is pressed for it.
    @ObservationIgnored fileprivate weak var key: AVRoutePickerView?
    @ObservationIgnored private var listIsOpen = false
    @ObservationIgnored private var turns = false
    @ObservationIgnored private var looks: Task<Void, Never>?
    /// What the bar said of the engine's way before, for the moment until the engine says it again.
    @ObservationIgnored private var before: (song: String, signal: Shown.Signal)?
    /// Where the sound of Apple's player goes: none is this Mac. A test says it by itself.
    @ObservationIgnored var route: @MainActor (AVPlayer) -> Route? = AirPlay.route

    struct Route: Equatable { var name: String? }

    init(player: Player, other: OtherPlayer) {
        (self.player, self.other) = (player, other)
        player.goesBy = { [weak self] in self?.signal($0) ?? $0 }
    }
    isolated deinit { looks?.cancel() }

    /// The song goes the way that AirPlay can take. Not any more once the engine was chosen again, wherever that was.
    var isOn: Bool { wanted && !player.shown.engine }

    /// Opens Apple's list. What plays goes on as it is until a speaker is picked.
    func pick() {
        (key?.subviews.first as? NSButton)?.performClick(nil)
        opened()
    }

    /// The song is made ready meanwhile, so that it goes over quickly.
    func opened() {
        listIsOpen = true
        if !isOn, let song = player.song?.id { other.ready(song) }
        look()
    }

    func shut() { listIsOpen = false }

    /// Looks where the sound goes, as long as the list is open or a speaker plays.
    private func look() {
        guard looks == nil else { return }
        looks = Task { [weak self] in
            var last = 0
            while !Task.isCancelled, let self {
                // Shut, it may take a moment until the speaker has answered.
                last = listIsOpen || isOn || turns ? 0 : last + 1
                if last > 25 { break }
                await follow()
                try? await Task.sleep(for: .milliseconds(listIsOpen || !isOn ? 200 : 1000), tolerance: .milliseconds(100))
            }
            self?.looks = nil
            if self?.isOn == false { self?.other.drop() }
        }
    }

    private func follow() async {
        guard !turns else { return }
        // The engine was chosen in Settings: the speaker is let go of, or the song would go straight back to it.
        if wanted, player.shown.engine { return await letGo() }
        let to = route(other.sound)
        if let to, !isOn {
            speaker = to.name
            await goOver()
        } else if let to, to.name != speaker { speaker = to.name } else if to == nil, isOn {
            // This Mac was picked in the list: it goes on here. A speaker that went away is as headphones that are pulled out.
            if !listIsOpen, player.shown.goes { await player.ask("player_press", ["what": "pause"]) }
            await comeBack()
        }
    }

    /// The song goes over to Apple's player.
    func goOver() async {
        guard !turns, player.shown.engine else { return wanted = true }
        turns = true
        defer { turns = false }
        if let song = player.song?.id { before = (song, player.shown.signal) }
        let there = await other.runs(along: player.song?.id ?? "", hushed: route(other.sound) == nil)
        wanted = true
        await player.ask("player_switch", ["engine": false, "at": .number(there ?? player.at)])
    }

    /// Back to the engine and the sound of this Mac.
    func leave() { Task { await comeBack() } }

    func comeBack() async {
        guard isOn, !turns else { return }
        turns = true
        defer { turns = false }
        // It is heard until the engine is.
        let at = other.stays()
        await player.ask("player_switch", ["engine": true, "at": .number(at ?? player.at)])
        await letGo()
    }

    private func letGo() async {
        await other.goes()
        (wanted, speaker) = (false, nil)
        round += 1
    }

    /// What the bar says of the sound's way.
    private func signal(_ was: Shown.Signal) -> Shown.Signal {
        if isOn { return .init(format: was.format, mode: "AirPlay", tone: "", more: "Apple's player sends it to \(speaker ?? "the speaker you picked"). Not bit-perfect.") }
        // The engine has the song again and has not said yet what it does with it: the same as before.
        if player.shown.engine, was.mode == "Source", let before, before.song == player.song?.id { return before.signal }
        return was
    }

    /// Apple's player has a route once a speaker was picked for it, and this Mac is a device among them. No header has it; the web
    /// view of the system reads it the same way. Where it is not there any more, only a film would be seen to go over.
    static func route(of sound: AVPlayer) -> Route? {
        func said(_ by: NSObject, _ what: String) -> Any? { by.responds(to: NSSelectorFromString(what)) ? by.value(forKey: what) : nil }
        let local = (NSClassFromString("AVOutputDevice") as? NSObject.Type).flatMap { kind -> NSObject? in
            let shared = NSSelectorFromString("sharedLocalDevice")
            return kind.responds(to: shared) ? kind.perform(shared)?.takeUnretainedValue() as? NSObject : nil
        }
        let here = local.flatMap { said($0, "deviceType") as? Int }
        let context = said(sound, "outputContext") as? NSObject
        let devices = context.flatMap { said($0, "outputDevices") as? [NSObject] ?? (said($0, "outputDevice") as? NSObject).map { [$0] } } ?? []
        if let away = devices.first(where: { said($0, "deviceType") as? Int != here }) { return Route(name: said(away, "name") as? String) }
        return sound.isExternalPlaybackActive ? Route(name: nil) : nil
    }

    struct Key: View {
        let airPlay: AirPlay
        var body: some View { Picker(airPlay: airPlay).id(airPlay.round) }
    }

    private struct Picker: NSViewRepresentable {
        let airPlay: AirPlay
        @MainActor final class Tells: NSObject, @preconcurrency AVRoutePickerViewDelegate {
            weak var airPlay: AirPlay?
            func routePickerViewWillBeginPresentingRoutes(_ view: AVRoutePickerView) { airPlay?.opened() }
            func routePickerViewDidEndPresentingRoutes(_ view: AVRoutePickerView) { airPlay?.shut() }
        }
        func makeCoordinator() -> Tells { Tells() }
        func makeNSView(context: Context) -> AVRoutePickerView {
            let key = AVRoutePickerView()
            context.coordinator.airPlay = airPlay
            (key.player, key.isRoutePickerButtonBordered, key.delegate) = (airPlay.other.sound, false, context.coordinator)
            airPlay.key = key
            return key
        }
        func updateNSView(_ key: AVRoutePickerView, context: Context) {}
    }
}
#endif
