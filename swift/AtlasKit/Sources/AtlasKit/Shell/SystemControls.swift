import MediaPlayer
import SwiftUI

/// The system's own controls: the media keys, the Now Playing panel, headphones, and on the iPhone the lock screen. They
/// are told when something about the song changes and not in between: the system counts the time on by itself. The rule for
/// what is shown is `engine/src/system.rs`.
@MainActor
final class SystemControls {
    private struct Told: Equatable {
        var id, title, artist, album: String
        var cover: String?
        var length: Double
        var goes: Bool
        var canNext, canJump, shuffle: Bool
        var `repeat`: String
        var isVideo = false
        /// The heart, for the lock screen. None where a song can have none.
        var loved: Bool?
    }

    private let player: Player
    private let covers: Covers
    private let watch: WatchModel
    private var told: Told?
    private var stood: (at: Double, when: Date) = (0, .distantPast)
    private var clears: Task<Void, Never>?
    private var picture: (path: String, art: MPMediaItemArtwork)?

    init(player: Player, covers: Covers, watch: WatchModel) {
        (self.player, self.covers, self.watch) = (player, covers, watch)
        let keys = MPRemoteCommandCenter.shared()
        func on(_ key: MPRemoteCommand, _ does: @escaping @MainActor (MPRemoteCommandEvent) -> Void) {
            key.addTarget { event in
                nonisolated(unsafe) let event = event
                MainActor.assumeIsolated { does(event) }
                return .success
            }
        }
        on(keys.playCommand) { [player, watch] _ in if !watch.pressed(.play) { player.press("go") } }
        on(keys.pauseCommand) { [player, watch] _ in if !watch.pressed(.pause) { player.press("stand") } }
        on(keys.stopCommand) { [player, watch] _ in if !watch.pressed(.pause) { player.press("stand") } }
        on(keys.togglePlayPauseCommand) { [player, watch] _ in if !watch.pressed(.toggle) { player.press("play") } }
        on(keys.nextTrackCommand) { [player, watch] _ in if !watch.pressed(.next) { player.press("next") } }
        on(keys.previousTrackCommand) { [player, watch] _ in if !watch.pressed(.previous) { player.press("previous") } }
        on(keys.changePlaybackPositionCommand) { [player, watch] event in
            if let event = event as? MPChangePlaybackPositionCommandEvent, !watch.pressed(.jump(event.positionTime)) { player.jump(to: event.positionTime) }
        }
        on(keys.changeShuffleModeCommand) { [player] event in
            guard let event = event as? MPChangeShuffleModeCommandEvent else { return }
            Task { await player.ask("player_shuffle", ["on": .yes(event.shuffleType != .off)]) }
        }
        on(keys.changeRepeatModeCommand) { [player] event in
            guard let event = event as? MPChangeRepeatModeCommandEvent else { return }
            let wanted = event.repeatType == .all ? "all" : event.repeatType == .one ? "one" : "off"
            // The key goes round: off, the whole queue, this song.
            Task { for _ in 0..<2 where player.lineup.repeat != wanted { await player.ask("player_press", ["what": "repeat"]) } }
        }
        #if os(iOS)
        // iOS draws it as it likes: a star or a heart. The Mac's panel has no place for it.
        on(keys.likeCommand) { [player, watch] _ in if watch.on == nil { player.pressLove() } }
        keys.likeCommand.localizedTitle = "Love"
        #endif
        player.follows.append { [weak self] _ in self?.look() }
        watch.tells = { [weak self] in self?.look() }
    }

    private func look() {
        // While a music video is on show the keys are its own, and it is what is told of.
        if let song = watch.on?.song {
            return shows(Told(id: song.id, title: name(song.title, or: "No title"), artist: song.artist ?? "", album: song.album ?? "", cover: Covers.path(song.cover), length: watch.film.length, goes: watch.film.goes, canNext: true, canJump: true, shuffle: false, repeat: "off", isVideo: true), at: watch.film.at)
        }
        let shown = player.shown
        // Whoever skips through ten songs has the last one shown, and one cover fetched.
        guard !shown.settles else { return }
        // A song that is over or has failed is no longer one.
        guard let song = player.song, shown.goes || shown.opening || shown.by == "other" || shown.by == "engine" && shown.can_jump else { return clear() }
        let text = { (words: String?) in words ?? "" }
        let now = Told(id: song.id, title: text(song.title).isEmpty ? "No title" : text(song.title), artist: text(song.artist), album: text(song.album), cover: Covers.path(song.cover), length: shown.length, goes: shown.goes, canNext: (player.lineup.at ?? 0) + 1 < player.lineup.songs.count || player.lineup.repeat == "all", canJump: shown.can_jump, shuffle: player.lineup.shuffle, repeat: player.lineup.repeat, loved: shown.keys.love.can ? shown.keys.love.sign == "loved" : nil)
        shows(now, at: player.at)
    }

    private func shows(_ now: Told, at: Double) {
        clears?.cancel()
        clears = nil
        // Where the system thinks the song is by now.
        let guess = stood.at + (told?.goes == true ? Date.now.timeIntervalSince(stood.when) : 0)
        guard now != told || abs(guess - at) > 1 else { return }
        let another = now.cover != told?.cover
        (told, stood) = (now, (at, .now))
        tell()
        guard another, let path = now.cover else { return }
        Task {
            guard let image = await covers.picture(path), told?.cover == path else { return }
            picture = (path, Self.art(image))
            stood = (watch.on == nil ? player.at : watch.film.at, .now)
            tell()
        }
    }

    private func tell() {
        guard let told else { return }
        var words: [String: Any] = [
            MPMediaItemPropertyTitle: told.title, MPMediaItemPropertyArtist: told.artist, MPMediaItemPropertyAlbumTitle: told.album,
            MPNowPlayingInfoPropertyMediaType: (told.isVideo ? MPNowPlayingInfoMediaType.video : .audio).rawValue,
            MPNowPlayingInfoPropertyElapsedPlaybackTime: stood.at, MPNowPlayingInfoPropertyPlaybackRate: told.goes ? 1.0 : 0.0, MPNowPlayingInfoPropertyDefaultPlaybackRate: 1.0,
        ]
        if told.length > 0 { words[MPMediaItemPropertyPlaybackDuration] = told.length }
        if let picture, picture.path == told.cover { words[MPMediaItemPropertyArtwork] = picture.art }
        let center = MPNowPlayingInfoCenter.default(), keys = MPRemoteCommandCenter.shared()
        center.nowPlayingInfo = words
        center.playbackState = told.goes ? .playing : .paused
        keys.nextTrackCommand.isEnabled = told.canNext
        #if os(iOS)
        keys.likeCommand.isEnabled = told.loved != nil
        keys.likeCommand.isActive = told.loved == true
        #endif
        keys.changePlaybackPositionCommand.isEnabled = told.canJump
        keys.changeShuffleModeCommand.currentShuffleType = told.shuffle ? .items : .off
        keys.changeRepeatModeCommand.currentRepeatType = told.repeat == "all" ? .all : told.repeat == "one" ? .one : .off
    }

    /// Between two songs there is none for a moment, and the controls should not flicker.
    private func clear() {
        guard told != nil, clears == nil else { return }
        clears = Task {
            try? await Task.sleep(for: .milliseconds(1500))
            guard !Task.isCancelled else { return }
            (told, clears) = (nil, nil)
            MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
            MPNowPlayingInfoCenter.default().playbackState = .stopped
        }
    }

    /// The system asks for the picture on a thread of its own.
    private nonisolated static func art(_ picture: CGImage) -> MPMediaItemArtwork {
        let size = CGSize(width: picture.width, height: picture.height)
        return MPMediaItemArtwork(boundsSize: size) { _ in
            #if os(macOS)
            NSImage(cgImage: picture, size: size)
            #else
            UIImage(cgImage: picture)
            #endif
        }
    }
}
