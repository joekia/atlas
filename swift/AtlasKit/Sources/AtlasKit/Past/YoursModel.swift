import Foundation
import Observation

/// What there is to say of one song (`engine/src/history/song.rs`).
struct SongPast: Decodable, Equatable, Sendable {
    struct Week: Decodable, Equatable, Sendable { var times: Int; var told: String }
    /// A stretch of time, and whether the best week is in it.
    struct Bar: Decodable, Equatable, Sendable { var told: String; var times: Int; var best: Bool }
    /// What often comes right after it. Without an id it is not in the library.
    struct Next: Decodable, Equatable, Sendable { var id: String?; var title: String?; var artist: String?; var album_id: String?; var times: Int }

    var times: Int
    var first: String?
    var lately: String?
    /// The day of the last listen there is of anything.
    var until: String?
    var week: Week?
    var bars: [Bar]
    var next: [Next]
}

/// You and the song that plays: asked for while somebody looks, whenever a song starts (`app/ui/yours.js`).
@MainActor @Observable
final class YoursModel {
    /// What is on show. `line` stands in place of the numbers.
    struct Shown: Equatable {
        var song: Song?
        var past: SongPast?
        var line = ""
        var wrong = false
        /// Goes up when it is another song, or another line: then the old goes softly while the new comes.
        var turn = 0
    }
    struct Did: Equatable { var words: String; var wrong: Bool }
    private struct Play: Equatable { var song: String; var serial: Int?; var play: Int }

    private(set) var shown = Shown()
    /// What came of a press on one of the songs after it, for a moment.
    private(set) var did: [String: Did] = [:]
    @ObservationIgnored private var asked: Play?
    @ObservationIgnored private var asking = false
    @ObservationIgnored private var waits: Task<Void, Never>?
    @ObservationIgnored private var hushes: [String: Task<Void, Never>] = [:]
    /// Nothing in the rows is pressed before this: who presses twice, or just as the song changes, means the row that was there.
    @ObservationIgnored private var still = ContinuousClock.now
    @ObservationIgnored private var isPressing = false
    @ObservationIgnored private(set) var asks = 0

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let player: Player
    @ObservationIgnored private let past: PastModel
    @ObservationIgnored var isLooked: () -> Bool = { false }
    /// The songs in the rows are others now.
    @ObservationIgnored var changed: () -> Void = {}

    init(engine: Engine, player: Player, past: PastModel) { (self.engine, self.player, self.past) = (engine, player, past) }

    private var play: Play? { player.song.map { song in Play(song: song.id, serial: player.lineup.at.flatMap { player.lineup.serials.indices.contains($0) ? player.lineup.serials[$0] : nil }, play: player.shown.play) } }

    /// At each news of the player, and with `came` when it comes on show or the connection is back. The same song that
    /// starts once more has another past.
    func draw(came: Bool = false) {
        guard isLooked() else { return }
        let play = play
        guard play != asked || came else { return }
        asked = play
        // What was there when somebody last looked is not what goes now.
        if came, shown.song?.id != play?.song { shown = Shown(turn: shown.turn + 1) }
        waits?.cancel()
        guard play != nil else { return show(nil, nil, "Play a song to see since when you know it, and how often you came back.") }
        waits = Task {
            try? await Task.sleep(for: .milliseconds(250))
            // The song that plays by now is another one than the one on show, and not always the one that was asked for.
            guard !Task.isCancelled, let song = player.song, asking, shown.song?.id != song.id else { return }
            show(song, nil, "Getting what you listened to.")
        }
        Task {
            let told = await ask()
            // Whether it was played before today's listens came in is only known once this play has started.
            if told?.times == 0 {
                Task {
                    try? await Task.sleep(for: .seconds(5))
                    await ask()
                }
            }
            if isLooked() { await past.look(after: came ? .seconds(60) : .seconds(15 * 60)) }
        }
    }

    /// One question at a time: whoever skips through ten songs asks for the last one.
    @discardableResult
    func ask() async -> SongPast? {
        guard let song = player.song, isLooked(), !asking else { return nil }
        asking = true
        asks += 1
        var told: SongPast?, line = "", wrong = false
        do throws(Because) {
            let names = [song.title, song.artist, song.album].map { Json.text($0 ?? "") }
            let past: SongPast = try await engine.ask("song_past", ["id": .text(song.id), "names": .list(names), "now": .number(Date.now.timeIntervalSince1970.rounded(.down)), "zone": Zone.ahead()])
            // With no listens at all, nothing is known of any song.
            if past.until == nil { line = "There is nothing yet. Atlas gets what you listen to from ListenBrainz." }
            told = past
        } catch {
            (line, wrong) = (error.why, past.isUp())
            engine.note("you and this song: \(error.why)")
        }
        asking = false
        if let now = player.song, now.id != song.id { return await ask() }
        if player.song != nil { show(song, told, line, wrong: wrong) }
        return told
    }

    private func show(_ song: Song?, _ past: SongPast?, _ line: String = "", wrong: Bool = false) {
        var now = Shown(song: song, past: past, line: line, wrong: wrong, turn: shown.turn)
        if shown.song?.id != song?.id || shown.line != line { now.turn += 1 }
        guard now != shown else { return }
        let others = (shown.past?.next.map(\.id) ?? []) != (past?.next.map(\.id) ?? [])
        if others {
            if shown.past?.next.isEmpty == false { still = .now + .milliseconds(500) }
            for hush in hushes.values { hush.cancel() }
            (did, hushes) = ([:], [:])
        }
        shown = now
        if others { changed() }
    }

    // MARK: The songs after it

    private func say(_ id: String, _ words: String, wrong: Bool = false) {
        hushes[id]?.cancel()
        did[id] = Did(words: words, wrong: wrong)
        guard !wrong else { return }
        hushes[id] = Task {
            try? await Task.sleep(for: .seconds(4))
            if !Task.isCancelled { did[id] = nil }
        }
    }

    /// Plays it now, and the queue goes on after it. Until it plays, a second press is the same one.
    func play(_ id: String) async {
        guard !isPressing, ContinuousClock.now >= still else { return }
        isPressing = true
        if await add(id, next: true), !(await player.ask("queue_jump", ["at": .number(Double((player.lineup.at ?? -1) + 1))])) { say(id, player.said.words, wrong: true) }
        isPressing = false
        still = .now + .milliseconds(500)
    }

    func lineUp(_ id: String, next: Bool) async {
        guard !isPressing, ContinuousClock.now >= still else { return }
        if await add(id, next: next) { say(id, next ? "Plays next." : "At the end of the queue.") }
    }

    /// Puts it in the queue. When it can't be, its row says why.
    private func add(_ id: String, next: Bool) async -> Bool {
        do throws(Because) {
            if !past.isUp() {
                let here: [String] = try await engine.ask("available", ["ids": [.text(id)]])
                guard here.contains(id) else { say(id, "This song needs a connection."); return false }
            }
            let songs: [Song] = try await engine.ask("history_songs", ["at": nil, "ids": [.text(id)]])
            guard !songs.isEmpty else { say(id, "Not in your library any more."); return false }
            if await player.ask("queue_add", ["songs": .of(songs), "next": .yes(next)]) { return true }
            say(id, player.said.words, wrong: true)
        } catch { say(id, error.why, wrong: true) }
        return false
    }
}
