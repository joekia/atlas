import AVFoundation

/// The second player, with Apple's own: for the files the engine does not play, and when there is no sound device it can
/// use. What it is to do stands in the news (`docs/PLAYER.md`, "The second player"); how it stands it says back. What comes
/// of that, and what Navidrome is told, is the engine's to decide.
@MainActor
final class OtherPlayer {
    private let player: Player
    private(set) var sound = AVPlayer()
    private let silent: Bool
    private let parts: Parts
    private var number = 0, song = "", on = false, jumps = 0
    /// Where the song is to start, until the player knows it.
    private var starts = 0.0
    private var ready = false, over = false
    /// Goes up with each song that is loaded, so that word of one that is gone is left aside. `number` will not do: the
    /// same song once more has another, and is not loaded again.
    private var loaded = 0
    private var watch: [NSKeyValueObservation] = []
    private var ends: [any NSObjectProtocol] = []
    private var ticks: Any?
    /// The engine takes the song back: this one is heard until the engine is.
    private var lingers = false
    /// Where the engine's song was, and when it said so.
    private var engineAt: (at: Double, when: ContinuousClock.Instant)?

    /// `silent` is for tests.
    init(player: Player, silent: Bool = false) {
        (self.player, parts, self.silent) = (player, Parts(player.engine), silent)
        sound.isMuted = silent
        player.follows.append { [weak self] _ in self?.steer() }
    }

    private func steer() {
        // By the cube, as the engine's (`play::decibels`): the dial is as loud in both.
        let loud = Float(pow(player.shown.volume.percent / 100, 3))
        if sound.volume != loud { sound.volume = loud }
        if player.shown.by == "engine", player.shown.moves, player.at != engineAt?.at { engineAt = (player.at, .now) }
        guard let to = player.shown.other else {
            if !lingers || !player.shown.goes || player.shown.moves { stop() }
            return
        }
        lingers = false
        if to.number != number {
            let same = to.song == song && ready
            // It runs beside the engine already, or waits there: only what is far off has to be put right.
            let isThere = number == 0 && same && abs(sound.currentTime().seconds - player.at) < 0.4
            sound.isMuted = silent
            (number, song, on, jumps, over) = (to.number, to.song, to.on, to.jumps, false)
            if same {
                starts = 0
                if !isThere { go(to: player.at, says: false) }
            } else {
                starts = player.at
                load(to.song)
            }
            to.on ? sound.play() : sound.pause()
            return
        }
        if to.jumps != jumps {
            jumps = to.jumps
            if ready { go(to: to.to ?? 0, says: true) } else { starts = to.to ?? 0 }
        }
        if to.on != on {
            on = to.on
            on ? sound.play() : sound.pause()
        }
    }

    // MARK: Beside the engine

    /// Has a song ready, paused, while the engine plays it.
    func ready(_ id: String) {
        guard number == 0, song != id || !(ready || loadsNow) else { return }
        (song, on, starts) = (id, false, 0)
        load(id)
    }

    /// It is not wanted after all.
    func drop() { if number == 0, !song.isEmpty { clear() } }

    /// Plays the song along with the engine, at the same place, until the engine lets go of it. `hushed`: nobody is to hear it
    /// yet, as both would come out of this Mac. Gives the place it is at, or nothing when it could not in time. A song that is
    /// paused is only put in its place.
    func runs(along id: String, hushed: Bool) async -> Double? {
        guard number == 0, !id.isEmpty else { return nil }
        ready(id)
        guard await until(5, { self.ready }), song == id, number == 0 else { return nil }
        guard player.shown.goes else {
            let at = player.at
            await sound.seek(to: CMTime(seconds: at, preferredTimescale: 1000), toleranceBefore: .zero, toleranceAfter: .zero)
            return at
        }
        sound.isMuted = silent || hushed
        var ahead = 0.15
        for _ in 0..<3 {
            await sound.seek(to: CMTime(seconds: engineIsAt + ahead, preferredTimescale: 1000), toleranceBefore: .zero, toleranceAfter: .zero)
            guard song == id, number == 0 else { return nil }
            sound.play()
            guard await until(6, { self.sound.timeControlStatus == .playing }), song == id, number == 0 else { return nil }
            try? await Task.sleep(for: .milliseconds(150))
            let off = sound.currentTime().seconds - engineIsAt
            if abs(off) < 0.08 { break }
            ahead = min(max(0, ahead - off), 4)
        }
        return sound.currentTime().seconds
    }

    /// Where the engine's song is by now.
    private var engineIsAt: Double {
        guard let engineAt, player.shown.moves else { return player.at }
        let gone = ContinuousClock.now - engineAt.when
        return engineAt.at + Double(gone.components.seconds) + Double(gone.components.attoseconds) / 1e18
    }

    /// The engine is about to take the song back. Gives the place where it is to begin.
    func stays() -> Double? {
        guard number != 0, ready else { return nil }
        lingers = on
        let at = sound.currentTime().seconds
        return at.isFinite && starts == 0 ? at + (on ? 0.1 : 0) : nil
    }

    /// Waits until the engine is heard, and lets go of the song and of the speaker.
    func goes() async {
        _ = await until(4) { self.number == 0 }
        lingers = false
        if number != 0, player.shown.other == nil { clear() }
        guard number == 0 else { return }
        clear()
        let next = AVPlayer()
        (next.isMuted, next.volume) = (silent, sound.volume)
        sound = next
    }

    private func until(_ seconds: Double, _ isSo: () -> Bool) async -> Bool {
        let ends = ContinuousClock.now + .seconds(seconds)
        while !isSo() {
            if ContinuousClock.now > ends || Task.isCancelled { return false }
            try? await Task.sleep(for: .milliseconds(10))
        }
        return true
    }

    private var loadsNow: Bool { sound.currentItem?.status == .unknown }

    private func stop() {
        guard number != 0 else { return }
        clear()
    }

    private func clear() {
        (number, song, on, starts, ready) = (0, "", false, 0, false)
        loaded += 1
        letGo()
        sound.pause()
        sound.replaceCurrentItem(with: nil)
    }

    private func letGo() {
        watch.removeAll()
        ends.forEach(NotificationCenter.default.removeObserver)
        ends.removeAll()
        if let ticks { sound.removeTimeObserver(ticks) }
        ticks = nil
    }

    private func load(_ id: String) {
        letGo()
        ready = false
        loaded += 1
        guard let name = id.addingPercentEncoding(withAllowedCharacters: .alphanumerics), let asset = parts.asset("/song/\(name)") else { return say("failed", "the song has no address") }
        let mine = loaded
        let item = AVPlayerItem(asset: asset)
        // Each of these can come late, when another song has taken the place.
        func on(_ does: @escaping @MainActor (OtherPlayer) -> Void) -> @Sendable () -> Void {
            { [weak self] in Task { @MainActor in if let self, self.loaded == mine { does(self) } } }
        }
        let stood = on { $0.stood() }, turned = on { $0.turned() }, ended = on { $0.over = true; $0.say("ended") }
        watch = [item.observe(\.status) { _, _ in stood() }, sound.observe(\.timeControlStatus) { _, _ in turned() }]
        ends = [
            NotificationCenter.default.addObserver(forName: AVPlayerItem.didPlayToEndTimeNotification, object: item, queue: nil) { _ in ended() },
            NotificationCenter.default.addObserver(forName: AVPlayerItem.failedToPlayToEndTimeNotification, object: item, queue: nil) { note in
                let why = (note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? any Error)?.localizedDescription ?? "it broke off"
                on { $0.failed(why) }()
            },
        ]
        ticks = sound.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 4), queue: .main) { _ in on { $0.goes() }() }
        sound.replaceCurrentItem(with: item)
    }

    private func stood() {
        switch sound.currentItem?.status {
        case .readyToPlay where !ready:
            ready = true
            // Until it is there, its place is where it goes to and not where it stands.
            if starts > 0 { go(to: starts, says: false) }
            say("waits")
        case .failed: failed(sound.currentItem?.error?.localizedDescription ?? "no reason given")
        default: break
        }
    }

    /// What failed can't be played again. The same song is loaded anew.
    private func failed(_ why: String) {
        ready = false
        say("failed", why)
    }

    private func turned() {
        // A pause that was asked for is not said.
        if sound.timeControlStatus == .paused, on, ready, !over { say("paused") } else { goes() }
    }

    private func goes() {
        guard !over, on, sound.timeControlStatus != .paused else { return }
        say(sound.timeControlStatus == .playing ? "plays" : "waits")
    }

    private func go(to seconds: Double, says: Bool) {
        let mine = number
        over = false
        sound.seek(to: CMTime(seconds: max(0, seconds), preferredTimescale: 1000), toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] done in
            Task { @MainActor in
                guard done, let self, self.number == mine else { return }
                self.starts = 0
                if says { self.say("jumped") }
            }
        }
    }

    private func say(_ stands: String, _ why: String? = nil) {
        guard number != 0 else { return }
        let length = sound.currentItem?.duration.seconds ?? .nan, at = sound.currentTime().seconds
        let said: Json = [
            "number": .number(Double(number)), "stands": .text(stands), "at": .number(starts > 0 ? starts : at.isFinite ? at : 0),
            "length": length.isFinite && length > 0 ? .number(length) : .none, "why": why.map(Json.text) ?? .none,
        ]
        Task { await player.ask("player_other", ["said": said]) }
    }
}
