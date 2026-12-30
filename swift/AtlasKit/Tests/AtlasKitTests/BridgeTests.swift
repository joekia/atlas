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
    /// Joey, Dec 28, 2026: "There should be no gaps in playback when simply selecting the option." No list is opened on somebody's
    /// screen, and no speaker is there: the test says what was picked.
    @Test func airPlayTakesTheSongAlong() async throws {
        let player = try await player(playing: ["s-1", "s-2"])
        let other = OtherPlayer(player: player, silent: true), airPlay = AirPlay(player: player, other: other)
        var picked: AirPlay.Route?
        airPlay.route = { _ in picked }
        player.turn(to: 66)
        try await until("the engine") { player.shown.by == "engine" && player.shown.moves && player.at > 0.5 && player.shown.volume.words == "-10.8 dB" }
        player.jump(to: 12)
        try await until("the place") { player.shown.moves && player.at > 12.2 }
        let bar = player.signal

        // The list is open: nothing changes, and the song is made ready.
        airPlay.opened()
        let first = other.sound
        try await until("the song in Apple's player") { first.currentItem?.status == .readyToPlay }
        try await Task.sleep(for: .milliseconds(700))
        #expect(!airPlay.isOn && player.shown.by == "engine" && player.shown.moves && player.signal == bar && first.rate == 0)

        // What is heard, looked at every few milliseconds: how long neither of the two plays, and how far the place jumps.
        var quiet = Duration.zero, late = Duration.zero, far = 0.0, words: Set<String> = [], modes: [String] = []
        let watch = Task {
            var was = ContinuousClock.now, at = player.at, since = was
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(4))
                let now = ContinuousClock.now, isHeard = player.shown.by == "engine" && player.shown.moves || other.sound.timeControlStatus == .playing
                if !isHeard { quiet += now - was }
                late = max(late, now - was)
                was = now
                if player.at != at { far = max(far, abs(player.at - at - Double((now - since).components.attoseconds) / 1e18 - Double((now - since).components.seconds))); (at, since) = (player.at, now) }
                words.insert(player.shown.volume.words)
                if modes.last != player.signal.mode { modes.append(player.signal.mode) }
            }
        }
        picked = .init(name: "Kitchen")
        try await until("Apple's player") { airPlay.isOn && player.shown.by != "engine" && player.shown.moves }
        #expect(player.song?.id == "s-1" && player.signal.mode == "AirPlay" && airPlay.speaker == "Kitchen" && player.signal.more.contains("Kitchen"))
        #expect(abs(Double(first.volume) - 0.2875) < 0.001, "as loud as the engine at the same place of the dial")
        try await Task.sleep(for: .milliseconds(800))
        #expect(quiet < .milliseconds(60), "over: \(quiet)")
        // This Mac is picked in the list.
        picked = nil
        try await until("the engine again") { !airPlay.isOn && player.shown.by == "engine" && player.shown.moves }
        try await Task.sleep(for: .milliseconds(800))
        watch.cancel()
        #expect(quiet < .milliseconds(120), "and back: \(quiet)")
        // On a busy Mac a look comes late, and the place seems to have jumped by as much.
        let blind = Double(late.components.attoseconds) / 1e18 + Double(late.components.seconds)
        #expect(far < 0.3 + 2 * blind, "the place jumped by \(far) s, with looks up to \(blind) s apart")
        #expect(words == ["-10.8 dB"] && modes == [bar.mode, "AirPlay", bar.mode], "\(words) \(modes)")
        #expect(other.sound !== first, "the speaker is let go of with its player")
        airPlay.shut()
        print("airplay: quiet for \(quiet), the place off by \(far) s at most, looked at every \(blind) s at the worst")

        // Chosen anew in Settings, the engine has it too, and the speaker that is still picked does not take it back.
        airPlay.opened()
        picked = .init(name: "Kitchen")
        try await until("Apple's player") { airPlay.isOn }
        airPlay.shut()
        let second = other.sound
        airPlay.route = { $0 === second ? picked : nil }
        await player.ask("player_switch", ["engine": .yes(true)])
        #expect(!airPlay.isOn)
        try await until("another player") { other.sound !== second }
        try await Task.sleep(for: .milliseconds(1500))
        #expect(!airPlay.isOn && player.shown.engine && airPlay.speaker == nil)
        withExtendedLifetime(other) {}
    }

    /// As in Joey's recording: it was paused at 1:37, and stood at 0:00 after the list was opened.
    @Test func aPausedSongKeepsItsPlaceOverAirPlay() async throws {
        let player = try await player(playing: ["s-1", "s-2"])
        let other = OtherPlayer(player: player, silent: true), airPlay = AirPlay(player: player, other: other)
        airPlay.route = { _ in nil }
        try await until("the engine") { player.shown.moves && player.at > 0.3 }
        player.jump(to: 9)
        try await until("the place") { player.shown.moves && player.at > 9 }
        player.press("play")
        try await until("the pause") { !player.shown.goes }
        let at = player.at
        await airPlay.goOver()
        #expect(airPlay.isOn && !player.shown.goes && abs(player.at - at) < 0.1, "\(player.at) and not \(at)")
        player.press("play")
        try await until("Apple's player") { player.shown.by != "engine" && player.shown.moves && player.at > at + 0.3 }
        #expect(player.at < at + 3)
        player.press("play")
        try await until("the pause") { !player.shown.goes }
        let then = player.at
        await airPlay.comeBack()
        #expect(!airPlay.isOn && !player.shown.goes && abs(player.at - then) < 0.5, "\(player.at) and not \(then)")
        player.press("play")
        try await until("the engine") { player.shown.by == "engine" && player.shown.moves && player.at > then }
        #expect(player.at < then + 3)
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
        player.took(try news(3, goes: false, songs: ",\"songs\":[{\"id\":\"a\"}],\"at\":0,\"serials\":[1],\"repeat\":\"off\",\"shuffle\":false,\"cleared\":0"))
        #expect(player.shown.goes)
        #expect(player.song?.id == "a")
        player.took(try news(2, goes: false, songs: ",\"songs\":[],\"at\":null,\"serials\":[],\"repeat\":\"off\",\"shuffle\":false,\"cleared\":0"))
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
