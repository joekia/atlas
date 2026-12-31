import Foundation
import Testing
@testable import AtlasKit

/// ATLAS Connect as the screens have it. The engine's part, and Atlas behind it, are played by the test.
@MainActor @Suite(.serialized)
struct ConnectTests {
    let bench = Bench()

    /// This Mac, a PC that plays, an iPhone that is paused and an iPad that is gone.
    static func list(pc: Song, phone: Song, plays: Bool = true, here: Bool = true) -> ConnectModel.List {
        func song(_ one: Song) -> ConnectModel.Device.Song { .init(id: one.id, title: one.title, artist: one.artist, album: one.album, albumId: one.album_id, cover: one.cover, length: one.seconds ?? 200) }
        let takes = ["play", "pause", "next", "previous", "seek", "repeat", "shuffle", "jump", "load"]
        return .init(me: "me", name: "MacBook Pro", on: true, devices: [
            .init(device: "me", here: true, name: "MacBook Pro", kind: "mac"),
            .init(device: "pc", here: here, name: "Gaming PC", kind: "windows", takes: takes, playing: plays, at: 72, repeat: "off", shuffle: false, sound: "FLAC 24/96", song: here ? song(pc) : nil, queue: .init(stamp: "17", index: 3, of: 12), away: here ? nil : 90_000),
            .init(device: "phone", here: true, name: "iPhone", kind: "iphone", takes: takes, playing: false, at: 10, sound: "Opus 48", song: song(phone), queue: .init(stamp: "2", index: 0, of: 5)),
            .init(device: "pad", here: false, name: "iPad mini", kind: "ipad", away: 7_300_000),
        ])
    }

    private func song(_ id: String, _ title: String) -> Song {
        var song = Song(id: id, title: title)
        (song.artist, song.album, song.seconds) = ("Mira Vale", "Low Tide", 214)
        return song
    }
    private func told(plays: Bool = true, here: Bool = true) -> ConnectModel.List { Self.list(pc: song("s-1", "Paper Boats"), phone: song("s-2", "Glasshouse"), plays: plays, here: here) }

    /// What was asked, and what is answered.
    @MainActor private final class Atlas {
        var asked: [(String, Json)] = []
        var refuses: String?
        var waits = false
        func answers(_ what: String, _ with: Json) async throws(Because) -> Json {
            asked.append((what, with))
            while waits { try? await Task.sleep(for: .milliseconds(5)) }
            if let refuses { throw Because(why: refuses) }
            return ["ok": true]
        }
    }

    private func model(_ atlas: Atlas) -> ConnectModel {
        let connect = ConnectModel(engine: bench.engine)
        connect.asks = { what, with async throws(Because) in try await atlas.answers(what, with) }
        return connect
    }

    @Test func theListIsReadAsTheProtocolHasIt() throws {
        let words = #"{"me": "a", "name": "Joey's Mac", "on": true, "devices": [{"device": "a", "here": true, "name": "Joey's Mac", "kind": "mac", "takes": [], "playing": false, "song": null, "later": {"x": 1}}, {"device": "b", "here": true, "name": "PC", "kind": "windows", "takes": ["play", "pause"], "playing": true, "at": 83.2, "volume": 80, "repeat": "off", "shuffle": false, "sound": "FLAC 24/96", "song": {"id": "s", "title": "T", "artist": "A", "album": "B", "albumId": "al", "cover": "c", "length": 245.0}, "queue": {"stamp": "17", "index": 3, "of": 12}, "did": 1798460000000, "said": "", "age": 40}, {"device": "c", "here": false, "name": "iPad", "kind": "ipad", "away": 7200000}]}"#
        let list = try JSONDecoder().decode(ConnectModel.List.self, from: Data(words.utf8)), connect = model(Atlas())
        #expect(!connect.isThere)
        connect.took(list)
        #expect(connect.isThere && connect.others.map(\.id) == ["b", "c"] && connect.name == "Joey's Mac")
        let (pc, pad) = (connect.others[0], connect.others[1])
        #expect(pc.goes && pc.canPlay && pc.gives && !pc.does("next") && pc.sign == "pc" && pc.place == "On the PC")
        #expect(!pad.goes && !pad.gives && !pad.canPlay && ConnectModel.ago(pad.away ?? 0) == "2 h ago")
        #expect(ConnectModel.ago(20_000) == "Just now" && ConnectModel.ago(300_000) == "5 min ago" && ConnectModel.ago(3 * 86_400_000) == "3 days ago")
    }

    /// An engine without Connect says that it has no such name: then there is no key, and no word about it either.
    @Test func withoutConnectThereIsNoKey() async throws {
        let app = AppModel(engine: bench.engine)
        await app.connect.ask()
        #expect(!app.connect.isThere && !app.sides.contains(.devices) && app.sides.count == 4)
        app.connect.took(told())
        #expect(app.sides.last == .devices && app.sideWords[.devices] == "Devices")
    }

    /// Joey's MacBook stood at the first song: a question that was open when the network changed is never answered.
    @Test func anotherNetworkHasItAskAnewAtOnce() async throws {
        let atlas = Atlas(), connect = model(atlas)
        for line: Reach in [.wifi("home"), .wifi("home"), .none] { connect.line(line) }
        try await Task.sleep(for: .milliseconds(50))
        #expect(atlas.asked.isEmpty, "the first word, the same once more, and no line at all")
        connect.line(.wifi("home"))
        connect.line(.cellular)
        try await Task.sleep(for: .milliseconds(50))
        #expect(atlas.asked.map(\.0) == ["connect_again", "connect_again"])
        // The engine has the name. Nobody is signed in here, and it says so.
        await #expect(throws: Because.self) { let _: Json = try await bench.engine.ask("connect_again") }
    }

    /// However music is put on here, the bar is this device's again, also while other music plays here already.
    @Test func everyWayToPutMusicOnBringsTheBarBack() async throws {
        let server = try Server(), app = AppModel(engine: bench.engine)
        #expect(try await bench.signIn(server).signed_in)
        await app.start()
        let song: Song = try await bench.engine.ask("song", ["id": "s-1"]), next: Song = try await bench.engine.ask("song", ["id": "s-2"])
        #expect(await app.player.play([song, next], at: 0))
        #expect(app.player.shown.goes)
        for (what, with) in [("queue_play", ["songs": .of([song, next]), "at": 0, "from": .none]), ("queue_jump", ["at": 1]), ("queue_hear", ["song": .of(next), "seconds": 0]),
                             ("song_radio", ["id": "s-1", "from": .of(Lineup.From(kind: "radio", id: "s-1", name: "radio"))])] as [(String, Json)] {
            app.connect.took(told())
            app.connect.control("pc")
            #expect(app.barPlayer === app.connect.remote, "\(what)")
            #expect(await app.player.ask(what, with), "\(what): \(app.player.said.words)")
            #expect(app.barPlayer === app.player, "\(what)")
        }
        // What only lines songs up is no reason.
        app.connect.took(told())
        app.connect.control("pc")
        #expect(await app.player.ask("queue_add", ["songs": .of([song]), "next": true]))
        #expect(app.barPlayer === app.connect.remote)
        withExtendedLifetime(server) {}
    }

    /// Where the side place would stand at the end of a page, or there is none, Devices come up as a sheet, and the place stays as it is.
    @Test func onAnIPhoneAndAnUprightIPadTheyComeUp() async throws {
        let app = AppModel(engine: bench.engine)
        app.connect.took(told())
        for (small, upright) in [(true, true), (false, true)] {
            (app.isSmall, app.isUpright) = (small, upright)
            let was = app.side
            app.press(.devices)
            #expect(app.devicesAreUp && app.side == was && !app.isOn(.devices))
            app.press(.devices)
            #expect(!app.devicesAreUp)
        }
        (app.isSmall, app.isUpright) = (false, false)
        app.press(.devices)
        #expect(!app.devicesAreUp && app.isOn(.devices))
    }

    @Test func theBarStandsForTheOtherDevice() async throws {
        let app = AppModel(engine: bench.engine), atlas = Atlas()
        app.connect.asks = { what, with async throws(Because) in try await atlas.answers(what, with) }
        app.connect.took(told())
        #expect(app.barPlayer === app.player)
        app.connect.control("pad")
        #expect(app.connect.held == nil, "one that is gone can't be controlled")
        app.connect.control("pc")
        let bar = app.barPlayer
        #expect(bar === app.connect.remote && bar.song?.title == "Paper Boats" && bar.shown.goes && bar.shown.signal.mode == "On the PC" && bar.shown.keys.play.sign == "pause")
        #expect(app.sideWords[.devices] == "Devices. You control Gaming PC" && !bar.shown.keys.love.can)
        #expect(bar.at >= 72 && bar.at < 73)
        try await Task.sleep(for: .milliseconds(700))
        #expect(bar.at > 72.4 && bar.at < 75, "its time goes on by this device's own clock")
        // Another place: the time is there at once, and the other one is asked for it.
        bar.jump(to: 120)
        #expect(bar.at == 120)
        while atlas.asked.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
        #expect(atlas.asked[0].0 == "connect_send" && atlas.asked[0].1 == ["what": ["to": "pc", "do": "seek", "at": 120]])
        // Music that begins here is what the bar is for again.
        app.player.began()
        #expect(app.connect.held == nil && app.barPlayer === app.player)
    }

    @Test func aPressShowsAtOnceAndGoesBackWhenItIsRefused() async throws {
        let atlas = Atlas(), connect = model(atlas)
        connect.took(told())
        connect.control("pc")
        atlas.waits = true
        async let pressed = connect.send("play", to: "pc")
        while atlas.asked.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
        #expect(atlas.asked[0].1 == ["what": ["to": "pc", "do": "pause"]], "never a toggle")
        #expect(!connect.remote.shown.goes && connect.remote.shown.keys.play.sign == "play")
        // The list from before the press changes nothing about that.
        connect.took(told())
        #expect(!connect.remote.shown.goes)
        (atlas.refuses, atlas.waits) = ("Gaming PC did not answer.", false)
        #expect(await pressed == false)
        #expect(connect.remote.shown.goes && connect.said == "Gaming PC did not answer." && connect.remote.said.wrong)
        // Taken: it stays as pressed, also before the list says so.
        atlas.refuses = nil
        #expect(await connect.send("play", to: "pc"))
        #expect(!connect.remote.shown.goes)
        #expect(await connect.send("repeat", to: "pc") && connect.remote.shown.keys.repeat.on == true && atlas.asked.last?.1 == ["what": ["to": "pc", "do": "repeat", "mode": "all"]])
        #expect(await connect.send("shuffle", to: "pc") && atlas.asked.last?.1 == ["what": ["to": "pc", "do": "shuffle", "on": true]])
        #expect(await connect.send("volume", to: "pc") == false, "how loud it is stays with that device")
        connect.took(told(plays: true))
        #expect(connect.remote.shown.goes, "what the device says itself counts")
    }

    @Test func playHereAndOneThatGoesAway() async throws {
        let atlas = Atlas(), connect = model(atlas)
        var words: [String] = []
        connect.tells = { words.append($0) }
        connect.took(told())
        connect.control("pc")
        atlas.refuses = "The queue could not be brought here."
        await connect.bring("pc")
        #expect(atlas.asked.last?.0 == "connect_here" && atlas.asked.last?.1 == ["device": "pc"])
        #expect(connect.held == "pc" && connect.said == "The queue could not be brought here." && connect.brings == nil)
        atlas.refuses = nil
        await connect.bring("pc")
        #expect(connect.held == nil && connect.said == nil)
        let many = atlas.asked.count
        await connect.bring("pad")
        #expect(atlas.asked.count == many, "one that is gone has nothing to give")
        connect.control("pc")
        connect.took(told(here: false))
        #expect(connect.held == nil && words == ["Gaming PC can't be reached any more."])
    }

    /// Two whole apps on the pretend server, with no sound: what one plays shows on the other, is paused from there, and comes over.
    @Test func twoAppsOnOneAtlas() async throws {
        let server = try Server(), other = Bench(), (here, there) = (AppModel(engine: bench.engine), AppModel(engine: other.engine))
        func until(_ what: String, _ isSo: () -> Bool) async throws {
            let began = ContinuousClock.now
            while !isSo() {
                try #require(ContinuousClock.now - began < .seconds(20), "waited 20 s for \(what)")
                try await Task.sleep(for: .milliseconds(20))
            }
        }
        for (one, app, name) in [(bench, here, "The Mac"), (other, there, "The other one")] {
            #expect(try await one.signIn(server).signed_in)
            // Only the songs of the test are in the queue.
            _ = try await one.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
            one.engine.connect(kind: "mac", name: name)
            await app.start()
        }
        var songs: [Song] = []
        for id in ["s-1", "s-2", "s-5"] { songs.append(try await other.engine.ask("song", ["id": .text(id)])) }
        #expect(await there.player.play(songs, at: 1))
        try await until("its song") { here.connect.others.first?.goes == true }
        let seen = try #require(here.connect.others.first)
        #expect(here.sides.contains(.devices) && seen.called == "The other one" && seen.song?.id == "s-2" && seen.queue?.of == 3 && seen.sound?.isEmpty == false)

        here.connect.control(seen.id)
        #expect(here.barPlayer.shown.goes)
        here.barPlayer.press("play")
        try await until("the pause there") { !there.player.shown.goes }
        try await until("the pause here") { here.connect.others.first?.goes == false }
        #expect(!here.barPlayer.shown.goes && here.connect.said == nil)
        here.barPlayer.press("next")
        try await until("the next song") { here.barPlayer.song?.id == "s-5" && there.player.song?.id == "s-5" }
        here.barPlayer.press("previous")
        try await until("the one before") { here.barPlayer.song?.id == "s-2" }
        await there.player.ask("player_press", ["what": "go"])
        try await until("the music there") { here.connect.others.first?.goes == true }

        // Play here: all of the queue, the same song, and the other one stands still.
        await here.connect.bring(seen.id)
        #expect(here.connect.said == nil && here.connect.held == nil && here.barPlayer === here.player)
        try await until("the music here") { here.player.shown.goes }
        #expect(here.player.lineup.songs.map(\.id) == ["s-1", "s-2", "s-5"] && here.player.song?.id == "s-2")
        try await until("the rest there") { !there.player.shown.goes }
        // It closes, and is away at once.
        other.engine.connectBye()
        try await until("it to be away") { here.connect.others.first?.isHere == false }
    }
}
