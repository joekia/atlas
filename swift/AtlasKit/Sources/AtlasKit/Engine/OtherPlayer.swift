import AVFoundation
import UniformTypeIdentifiers

/// The second player, with Apple's own: for the files the engine does not play, and when there is no sound device it can
/// use. What it is to do stands in the news (`docs/PLAYER.md`, "The second player"); how it stands it says back. What comes
/// of that, and what Navidrome is told, is the engine's to decide.
@MainActor
final class OtherPlayer {
    private let player: Player
    private let sound = AVPlayer()
    private var parts: Parts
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

    /// `silent` is for tests.
    init(player: Player, silent: Bool = false) {
        (self.player, parts) = (player, Parts(player.engine))
        sound.isMuted = silent
        player.follows.append { [weak self] _ in self?.steer() }
    }

    private func steer() {
        let loud = Float(player.shown.volume.percent / 100)
        if sound.volume != loud { sound.volume = loud }
        guard let to = player.shown.other else { return stop() }
        if to.number != number {
            let same = to.song == song && ready
            (number, song, on, jumps, over) = (to.number, to.song, to.on, to.jumps, false)
            if same {
                starts = 0
                go(to: player.at, says: false)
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

    private func stop() {
        guard number != 0 else { return }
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
        guard let name = id.addingPercentEncoding(withAllowedCharacters: .alphanumerics), let address = URL(string: "\(Parts.scheme)://localhost/song/\(name)") else { return say("failed", "the song has no address") }
        let asset = AVURLAsset(url: address), mine = loaded
        asset.resourceLoader.setDelegate(parts, queue: parts.queue)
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

/// Hands the song to Apple's player piece by piece, from the engine: it knows the sign-in, the player does not.
private final class Parts: NSObject, AVAssetResourceLoaderDelegate, Sendable {
    static let scheme = "atlas-song"
    let queue = DispatchQueue(label: "local.atlas.swift.other")
    private let engine: Engine

    init(_ engine: Engine) { self.engine = engine }

    func resourceLoader(_ loader: AVAssetResourceLoader, shouldWaitForLoadingOfRequestedResource request: AVAssetResourceLoadingRequest) -> Bool {
        guard let path = request.request.url?.path(percentEncoded: true) else { return false }
        nonisolated(unsafe) let request = request
        Task { await serve(request, path) }
        return true
    }

    private func serve(_ request: AVAssetResourceLoadingRequest, _ path: String) async {
        nonisolated(unsafe) let request = request
        do {
            if let facts = request.contentInformationRequest {
                let answer = try await engine.media(path, range: "bytes=0-1")
                facts.contentType = answer.headers["Content-Type"].flatMap { UTType(mimeType: $0)?.identifier }
                facts.isByteRangeAccessSupported = answer.status == 206
                facts.contentLength = answer.headers["Content-Range"]?.split(separator: "/").last.flatMap { Int64($0) } ?? 0
            }
            if let wanted = request.dataRequest {
                var from = wanted.requestedOffset
                let end = wanted.requestsAllDataToEndOfResource ? Int64.max : from + Int64(wanted.requestedLength)
                while from < end, !request.isCancelled {
                    let answer = try await engine.media(path, range: end == .max ? "bytes=\(from)-" : "bytes=\(from)-\(end - 1)")
                    guard !answer.body.isEmpty else { break }
                    wanted.respond(with: answer.body)
                    from += Int64(answer.body.count)
                    if let whole = answer.headers["Content-Range"]?.split(separator: "/").last.flatMap({ Int64($0) }), from >= whole { break }
                }
            }
            if !request.isCancelled { request.finishLoading() }
        } catch {
            if !request.isCancelled { request.finishLoading(with: error) }
        }
    }
}
