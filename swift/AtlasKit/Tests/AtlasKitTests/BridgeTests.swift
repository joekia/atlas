import Foundation
import Testing
@testable import AtlasKit

/// Swift, UniFFI, the shared part and the engine together, against the pretend server and with no sound.
@MainActor @Suite(.serialized)
struct BridgeTests {
    let server = try! Server()
    let bench = Bench()

    func until(_ what: String, within: Double = 15, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    /// Signs in, listens, and puts songs of one album in the queue.
    func player(playing ids: [String]) async throws -> Player {
        #expect(try await bench.signIn(server).signed_in)
        let player = Player(engine: bench.engine)
        let told = bench.engine.told
        Task { [weak player] in for await news in told { if case .player(let news) = news { player?.took(news) } } }
        await player.open()
        var songs: [Song] = []
        for id in ids { songs.append(try await bench.engine.ask("song", ["id": .text(id)])) }
        #expect(await player.play(songs, at: 0))
        return player
    }

    @Test func aSongPlaysAndTheNewsComesByItself() async throws {
        let player = try await player(playing: ["s-1", "s-2"])
        #expect(player.song?.title == "Paper Boats")
        #expect(player.shown.keys.play.words == "Pause")
        try await until("the sound") { player.shown.moves && player.at > 0.5 }
        #expect(player.shown.signal.format == "FLAC 16/44.1")
        #expect(player.shown.signal.mode == "Bit-perfect")
        #expect(player.shown.by == "engine")
        player.jump(to: 100)
        #expect(player.at == 100)
        try await until("the jump") { player.at > 100.4 }
        player.press("play")
        try await until("the pause") { !player.shown.goes }
    }

    @Test func oneSongFollowsAnotherAndTheRateGoesWithIt() async throws {
        let player = try await player(playing: ["s-6", "s-8"])
        try await until("the first") { player.shown.moves }
        player.jump(to: 10)
        try await until("the second") { player.song?.id == "s-8" && player.shown.moves }
        #expect(player.shown.signal.format == "FLAC 24/96")
        #expect(player.shown.signal.mode == "Bit-perfect")
    }

    /// Apple's player takes over, muted: it plays, jumps, pauses, and the next song comes when one is over.
    @Test func theSecondPlayerDoesWhatTheEngineSays() async throws {
        let player = try await player(playing: ["s-6", "s-1"])
        let other = OtherPlayer(player: player, silent: true)
        await player.ask("player_switch", ["engine": .yes(false)])
        #expect(!player.shown.engine)
        try await until("the sound") { player.shown.moves && player.at > 0.5 }
        #expect(player.shown.by != "engine")
        player.press("play")
        try await until("the pause") { !player.shown.goes }
        // On a busy Mac its last word on the time comes a moment after the pause.
        try await Task.sleep(for: .milliseconds(300))
        let stood = player.at
        try await Task.sleep(for: .milliseconds(700))
        #expect(abs(player.at - stood) < 0.3)
        player.press("play")
        try await until("going on") { player.shown.moves && player.at > stood + 0.3 }
        player.jump(to: player.shown.length - 1.5)
        try await until("the next song") { player.song?.id == "s-1" && player.shown.moves && player.at > 0.3 && player.at < 20 }
        await player.ask("player_switch", ["engine": .yes(true)])
        try await until("the engine again") { player.shown.by == "engine" && player.shown.moves }
        withExtendedLifetime(other) {}
    }

    /// AirPlay on the Mac: the song goes on in Apple's player, which alone can be sent to a speaker, and comes back to the engine.
    @Test func airPlayTakesTheSongAlong() async throws {
        let player = try await player(playing: ["s-1", "s-2"])
        let other = OtherPlayer(player: player, silent: true), airPlay = AirPlay(player: player, sound: other.sound)
        try await until("the engine") { player.shown.by == "engine" && player.shown.moves && player.at > 0.5 }
        #expect(!airPlay.isOn && player.signal.mode == "Bit-perfect")
        player.jump(to: 12)
        try await until("the place") { player.shown.moves && player.at > 12.2 }
        await airPlay.goOver()
        try await until("Apple's player") { airPlay.isOn && player.shown.moves && player.shown.by != "engine" }
        #expect(player.song?.id == "s-1" && player.signal.mode == "AirPlay")
        try await until("the sound") { player.at > 0.5 }
        #expect(player.at > 11.5 && player.at < 20, "it goes on where it was")
        airPlay.leave()
        try await until("the engine again") { player.shown.by == "engine" && player.shown.moves && player.at > 0.5 }
        #expect(player.at > 11.5 && player.at < 25, "and so it does on the way back: \(player.at)")
        try await until("the readout") { !airPlay.isOn && player.signal.mode == "Bit-perfect" }
        // Chosen anew in Settings, the engine has it too, and what was picked before does not count any more.
        await airPlay.goOver()
        try await until("Apple's player") { airPlay.isOn }
        await player.ask("player_switch", ["engine": .yes(true)])
        #expect(!airPlay.isOn)
        withExtendedLifetime(other) {}
    }

    /// The same song once more is not loaded again, and is still heard: it goes on, and the next one comes after it.
    @Test func theSecondPlayerHearsTheSameSongAgain() async throws {
        let player = try await player(playing: ["s-6", "s-1"])
        let other = OtherPlayer(player: player, silent: true)
        await player.ask("player_switch", ["engine": .yes(false)])
        try await until("the sound") { player.shown.moves }
        player.jump(to: 5)
        try await until("the jump") { player.at > 5.3 }
        player.press("previous")
        try await until("the start again") { player.at < 3 }
        try await until("going on") { player.shown.moves && player.at > 0.6 && player.at < 5 }
        player.jump(to: player.shown.length - 1.5)
        try await until("the next song") { player.song?.id == "s-1" && player.shown.moves }
        withExtendedLifetime(other) {}
    }

    @Test func turnsOfTheDialArriveInTheirOrder() async throws {
        let player = try await player(playing: ["s-1"])
        for percent in stride(from: 99.0, through: 40, by: -1) { player.turn(to: percent) }
        #expect(player.shown.volume.percent == 40)
        try await until("the last turn") { player.shown.volume.words == "-23.9 dB" }
        // Once is luck: many quick turns, and each time it is the last one that stands.
        for _ in 0..<25 {
            for percent in [90.0, 80, 70, 60, 50, 40] { player.turn(to: percent) }
            try await until("the dial to rest") { !player.turns }
            #expect(player.shown.volume.words == "-23.9 dB")
        }
        #expect(player.shown.volume.percent == 40)
        try await until("the readout") { player.shown.signal.mode == "Not bit-perfect" }
    }

    @Test func aRefusalIsSaidInWordsAndNothingIsChanged() async throws {
        let player = try await player(playing: ["s-1"])
        #expect(await !player.ask("love"))
        #expect(player.said.words.hasPrefix("This version is being tried"))
        #expect(player.said.wrong)
        #expect(player.shown.keys.love.sign == "love")
        await #expect(throws: Because.self) { let _: Json = try await bench.engine.ask("dance") }
    }

    @Test func coversComeAndMissingOnesSayWhy() async throws {
        _ = try await bench.signIn(server)
        #expect(try await bench.engine.media("/cover/c-1/400").body.count > 10_000)
        await #expect(throws: Because.self) { try await bench.engine.media("/cover/none/400") }
    }

    @Test func thePasswordIsInTheKeychainOnly() async throws {
        _ = try await bench.signIn(server)
        #expect(bench.keychain.kept.withLock { Array($0.values) } == ["sesame-7"])
    }

    /// Older news must not undo newer news, and the queue has a turn of its own.
    @Test func overtakenNewsIsDropped() throws {
        let player = Player(engine: bench.engine)
        func news(_ turn: Int, goes: Bool, songs: String = "") throws -> News {
            var shown = Shown()
            (shown.turn, shown.goes) = (turn, goes)
            return try JSONDecoder().decode(News.self, from: Data("{\"player\":\(String(decoding: JSONEncoder().encode(shown), as: UTF8.self))\(songs)}".utf8))
        }
        player.took(try news(5, goes: true))
        player.took(try news(3, goes: false, songs: ",\"songs\":[{\"id\":\"a\"}],\"at\":0"))
        #expect(player.shown.goes)
        #expect(player.song?.id == "a")
        player.took(try news(2, goes: false, songs: ",\"songs\":[],\"at\":null"))
        #expect(player.song?.id == "a")
    }

    /// The queue's foot reads the whole seconds only, so that it is not laid out anew with each step of the engine.
    @Test func theWholeSecondsFollowTheSong() throws {
        let player = Player(engine: bench.engine)
        for (turn, at) in [(1, 0.4), (2, 7.2), (3, 7.9), (4, 8.0), (5, 3.5)] {
            var shown = Shown()
            (shown.turn, shown.at) = (turn, at)
            player.took(try JSONDecoder().decode(News.self, from: Data("{\"player\":\(String(decoding: JSONEncoder().encode(shown), as: UTF8.self))}".utf8)))
            #expect(player.at == at && player.second == Int(at))
        }
    }

    /// Joey, Dec 26: the volume is what it was when ATLAS was last closed, before anything plays.
    @Test func theVolumeIsThereTheNextTime() async throws {
        let app = AppModel(engine: bench.engine)
        await app.start()
        #expect(app.player.shown.volume.percent == 100)
        for loud in [80.0, 64, 50] { app.player.turn(to: loud) }
        let until = ContinuousClock.now + .seconds(5)
        while app.player.turns || app.player.shown.volume.words != "-18.1 dB", ContinuousClock.now < until { try await Task.sleep(for: .milliseconds(10)) }
        app.leaves()
        // Another start with the same folders.
        let again = AppModel(engine: Engine(.init(settings: bench.folder.appending(path: "settings"), cache: bench.folder.appending(path: "cache-2"), version: "test", silent: true), keychain: bench.keychain))
        await again.start()
        // Nobody is signed in, so it comes with the first news and not with an answer.
        let heard = ContinuousClock.now + .seconds(5)
        while again.player.shown.volume.percent == 100, ContinuousClock.now < heard { try await Task.sleep(for: .milliseconds(10)) }
        #expect(again.player.shown.volume.percent == 50 && again.player.shown.volume.words == "-18.1 dB")
    }
}
