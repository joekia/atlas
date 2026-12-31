import Observation
import SwiftUI

/// ATLAS Connect: what each of your devices plays, and this one as their remote control. The engine speaks with Atlas
/// (`docs/connect.md` in the atlas repository) and tells the list here by name: "connect". Until Atlas has
/// answered once there is no key for it on the bar.
@MainActor @Observable
final class ConnectModel {
    struct Device: Decodable, Equatable, Identifiable, Sendable {
        struct Song: Decodable, Equatable, Sendable { var id: String; var title: String?, artist: String?, album: String?, albumId: String?, cover: String?, length: Double? }
        struct Queue: Decodable, Equatable, Sendable { var stamp: String?, index: Int?, of: Int? }

        var device: String
        var here: Bool?
        var name: String?
        /// `mac`, `windows`, `iphone` or `ipad`.
        var kind: String?
        var takes: [String]?
        var playing: Bool?
        /// Where the song was when the list was told, in seconds.
        var at: Double?
        var `repeat`: String?
        var shuffle: Bool?
        /// What its own bar says about the file.
        var sound: String?
        var song: Song?
        var queue: Queue?
        /// For one that is gone: how many milliseconds ago it was last heard from.
        var away: Double?
        /// What it says of its ATLAS (`About`), as it came: what can't be read there is no reason to lose the list.
        var app: Json?

        var id: String { device }
        var isHere: Bool { here ?? true }
        var goes: Bool { isHere && song != nil && playing == true }
        var called: String { name.flatMap { $0.isEmpty ? nil : $0 } ?? ["mac": "Mac", "windows": "PC", "iphone": "iPhone", "ipad": "iPad"][kind ?? ""] ?? "A device" }
        var sign: String { ["windows": "pc", "iphone": "phone", "ipad": "pad"][kind ?? ""] ?? "mac" }
        /// Under the name of the file on the bar.
        var place: String { ["mac": "On the Mac", "windows": "On the PC", "iphone": "On the iPhone", "ipad": "On the iPad"][kind ?? ""] ?? "Elsewhere" }
        func does(_ what: String) -> Bool { isHere && song != nil && takes?.contains(what) == true }
        var canPlay: Bool { does(goes ? "pause" : "play") }
        /// Its queue can be brought here.
        var gives: Bool { isHere && song != nil && (queue?.of ?? 0) > 0 }
    }

    struct List: Decodable, Equatable, Sendable {
        var me: String
        var name: String?
        /// False while Atlas can't be asked.
        var on: Bool?
        var devices: [Device]
    }

    /// How a device stands, and since when. A press shows at once: what it should become stands here until it is answered.
    private struct Stand { var device: Device; var since: ContinuousClock.Instant }

    private(set) var list: List?
    /// The device that the bar controls. None: this one.
    private(set) var held: String?
    /// The device whose music is being brought here.
    private(set) var brings: String?
    /// Why the last press did nothing.
    private(set) var said: String?
    /// The held device, as the bar shows a player.
    let remote: Player
    let wave: Wave

    @ObservationIgnored private var told = ContinuousClock.now
    @ObservationIgnored private var guesses: [String: (number: Int, stand: Stand)] = [:]
    @ObservationIgnored private var number = 0
    @ObservationIgnored private var turn = 0
    @ObservationIgnored private var ticks: Task<Void, Never>?
    @ObservationIgnored private var hush: Task<Void, Never>?
    /// Asks the engine. A test answers by itself.
    @ObservationIgnored var asks: @MainActor (String, Json) async throws(Because) -> Json
    /// Says something over the bar, for when the sheet is shut.
    @ObservationIgnored var tells: (String) -> Void = { _ in }
    /// Why music could not be brought here. It can take long, and the sheet may be shut by then.
    @ObservationIgnored var failed: (String) -> Void = { _ in }

    init(engine: Engine) {
        remote = Player(engine: engine)
        wave = Wave(engine: engine)
        asks = { what, with async throws(Because) in try await engine.ask(what, with) }
        remote.elsewhere = { [weak self] what, with in await self?.press(what, with) ?? false }
    }

    /// Atlas has answered at least once: before that there is no key on the bar.
    private(set) var isThere = false
    var isOn: Bool { list?.on ?? false }
    var others: [Device] { list.map { list in list.devices.filter { $0.device != list.me } } ?? [] }
    /// The one the bar controls.
    var other: Device? { held.flatMap { id in others.first { $0.device == id } } }
    var name: String? { list?.name.flatMap { $0.isEmpty ? nil : $0 } }

    /// Asks for the list. Without an answer all is as it was: Connect never shows an error by itself.
    func ask() async {
        guard let answer = try? await asks("connect", [:]), let list: List = answer.read() else { return }
        took(list)
    }

    /// What the line goes over by now. On another network an open question goes nowhere, and is asked anew at once.
    func line(_ now: Reach) {
        defer { line = now }
        guard let was = line, was != now, now != .none else { return }
        Task { _ = try? await asks("connect_again", [:]) }
    }
    @ObservationIgnored private var line: Reach?

    func took(_ new: List) {
        told = .now
        if new != list { list = new }
        if new.on == true { isThere = true }
        // One that went away is let go, and the bar is this device's own again.
        if let held, !new.devices.contains(where: { $0.device == held && $0.isHere }) {
            let was = guesses[held]?.stand.device.called ?? new.devices.first { $0.device == held }?.called ?? "The other device"
            back()
            tells("\(was) can't be reached any more.")
        }
        draw()
    }

    // MARK: Which device the bar controls

    func control(_ id: String) {
        guard others.contains(where: { $0.device == id && $0.isHere && $0.song != nil }) else { return }
        (held, said) = (id, nil)
        draw()
    }

    /// Back to this device. What plays on the other one goes on.
    func back() {
        guard held != nil else { return }
        held = nil
        ticks?.cancel()
        ticks = nil
        wave.follow(nil)
    }

    /// Brings another device's queue here. That one is paused by the engine, once sound comes out here.
    func bring(_ id: String) async {
        guard brings == nil, let from = others.first(where: { $0.device == id }), from.gives else { return }
        (brings, said) = (id, nil)
        do throws(Because) {
            _ = try await asks("connect_here", ["device": .text(id)])
            if held == id { back() }
        } catch {
            say(error.why)
            failed(error.why)
        }
        brings = nil
    }

    private func say(_ words: String) {
        said = words
        hush?.cancel()
        hush = Task { [weak self] in
            try? await Task.sleep(for: .seconds(8))
            if !Task.isCancelled { self?.said = nil }
        }
    }

    // MARK: How it stands

    /// A device as it is shown: as it said, or as a press will make it.
    func shown(_ device: Device) -> Device { guesses[device.device]?.stand.device ?? device }

    /// Where its song is by now, by this device's own clock.
    func at(_ device: Device, now: ContinuousClock.Instant = .now) -> Double {
        let stand = guesses[device.device]?.stand ?? Stand(device: device, since: told)
        let gone = stand.device.goes ? Double((now - stand.since).components.seconds) + Double((now - stand.since).components.attoseconds) / 1e18 : 0
        return min(max(0, (stand.device.at ?? 0) + gone), stand.device.song?.length ?? .infinity)
    }

    /// "2 h ago", for one that is gone.
    static func ago(_ away: Double) -> String {
        let minutes = Int(away / 60_000)
        return minutes < 1 ? "Just now" : minutes < 60 ? "\(minutes) min ago" : minutes < 48 * 60 ? "\(minutes / 60) h ago" : "\(minutes / 1440) days ago"
    }

    /// Lays the held device on the bar, and keeps its time going.
    private func draw() {
        guard let other else { return }
        let device = shown(other)
        turn += 1
        remote.took(News(player: Self.shown(device, at: at(other), turn: turn), lineup: Self.lineup(device)))
        wave.follow(device.song?.id)
        guard device.goes else { ticks?.cancel(); return ticks = nil }
        guard ticks == nil else { return }
        ticks = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(250))
                guard !Task.isCancelled else { return }
                self?.draw()
            }
        }
    }

    static func lineup(_ device: Device) -> Lineup {
        var lineup = Lineup()
        guard let song = device.song else { return lineup }
        var one = Song(id: song.id, title: song.title)
        (one.artist, one.album, one.album_id, one.cover, one.seconds) = (song.artist, song.album, song.albumId, song.cover, song.length)
        (lineup.songs, lineup.serials, lineup.at) = ([one], [device.queue?.index ?? 0], 0)
        (lineup.repeat, lineup.shuffle) = (device.repeat ?? "off", device.shuffle ?? false)
        return lineup
    }

    static func shown(_ device: Device, at: Double, turn: Int) -> Shown {
        var shown = Shown()
        (shown.turn, shown.at, shown.length) = (turn, at, device.song?.length ?? 0)
        (shown.song, shown.serial) = (lineup(device).current, device.queue?.index)
        (shown.goes, shown.moves, shown.can_jump) = (device.goes, device.goes, device.does("seek") && shown.length > 0)
        shown.signal = .init(format: device.sound ?? "Audio", mode: device.place, tone: "", more: "The sound comes out of \(device.called). Its own ATLAS shows the signal path.")
        let mode = device.repeat ?? "off", mixes = device.shuffle == true
        shown.keys.play = .init(sign: device.goes ? "pause" : "play", words: "\(device.goes ? "Pause" : "Play") on \(device.called)", can: device.canPlay)
        shown.keys.previous = .init(sign: "previous", words: "Previous on \(device.called)", can: device.does("previous"))
        shown.keys.next = .init(sign: "next", words: "Next on \(device.called)", can: device.does("next"))
        shown.keys.shuffle = .init(sign: "shuffle", words: mixes ? "Shuffle is on" : "Shuffle is off", can: device.does("shuffle"), on: mixes)
        shown.keys.repeat = .init(sign: mode == "one" ? "repeatOne" : "repeat", words: ["all": "Repeat is on for the whole queue", "one": "Repeat is on for this one song"][mode] ?? "Repeat is off", can: device.does("repeat"), on: mode != "off")
        shown.keys.love = .init(sign: "love", words: "Hearts are given on the device that plays", can: false)
        return shown
    }

    // MARK: The keys

    /// A press on the bar while it stands for another device, in the words this device's own player takes.
    private func press(_ what: String, _ with: Json) async -> Bool {
        guard let other else { return false }
        guard case .object(let with) = with else { return false }
        if what == "player_shuffle" { return await send("shuffle", to: other.device) }
        guard what == "player_press", case .text(let key)? = with["what"] else { return false }
        var to = 0.0
        if case .number(let number)? = with["to"] { to = number }
        return await send(key == "jump" ? "seek" : key, to: other.device, at: to)
    }

    /// Sends one press to a device. `play` is the key of that name: it plays or pauses, whichever is not so now.
    @discardableResult
    func send(_ key: String, to id: String, at: Double = 0) async -> Bool {
        guard let known = others.first(where: { $0.device == id }) else { return false }
        var device = shown(known), with: [String: Json] = ["to": .text(id)], does = key, shows = true
        device.at = self.at(known)
        switch key {
        case "play":
            does = device.goes ? "pause" : "play"
            device.playing = !device.goes
        case "seek":
            with["at"] = .number(at)
            device.at = at
        case "shuffle":
            device.shuffle = !(device.shuffle ?? false)
            with["on"] = .yes(device.shuffle == true)
        case "repeat":
            device.repeat = ["off": "all", "all": "one"][device.repeat ?? "off"] ?? "off"
            with["mode"] = .text(device.repeat ?? "off")
        // Which song comes is the other one's to say.
        case "next", "previous": shows = false
        default: return false
        }
        guard known.does(does) else { return false }
        with["do"] = .text(does)
        number += 1
        let mine = number
        if shows { guesses[id] = (mine, Stand(device: device, since: .now)); draw() }
        defer { if guesses[id]?.number == mine { guesses[id] = nil; draw() } }
        do throws(Because) {
            _ = try await asks("connect_send", ["what": .object(with)])
            // As it asked for, until the list says so itself: that comes right after, or came before the answer.
            if shows, guesses[id]?.number == mine { settle(id, device) }
            return true
        } catch {
            say(error.why)
            if held == id { remote.say(error.why, wrong: true, stays: 4000) }
            return false
        }
    }

    /// Writes what was done into the list, where the list has not heard of it yet.
    private func settle(_ id: String, _ done: Device) {
        guard var list, let nth = list.devices.firstIndex(where: { $0.device == id }), list.devices[nth].song?.id == done.song?.id else { return }
        let now = ContinuousClock.now, places = list.devices.map { at($0, now: now) }
        for at in list.devices.indices { list.devices[at].at = places[at] }
        (list.devices[nth].playing, list.devices[nth].shuffle, list.devices[nth].repeat) = (done.playing, done.shuffle, done.repeat)
        (self.list, told) = (list, now)
    }
}

extension Json {
    /// The value it is written of.
    func read<Value: Decodable>() -> Value? { (try? JSONEncoder().encode(self)).flatMap { try? JSONDecoder().decode(Value.self, from: $0) } }
}
