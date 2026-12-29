import Observation
import SwiftUI

/// A music video: a file on the NAS, which ATLAS web matched to a song.
struct Video: Decodable, Hashable, Sendable {
    var name: String
    var called: String?
    var seconds: Double?
    var width: Double?, height: Double?
    /// Where the song is in it, `[[second of the song, second of the video]]`: from each pair on the two run along together. Atlas
    /// compares their sound. Empty when it is another cut of the song, and none before they were compared.
    var at: [[Double]]?
    private var pairs: [(song: Double, video: Double)] { (at ?? []).filter { $0.count == 2 }.map { ($0[0], $0[1]) } }
    /// Whether it can go along with its song.
    var follows: Bool { !pairs.isEmpty }
    /// Where the song begins in it. What the video has before that is its own.
    var begins: Double { pairs.first?.song ?? 0 }

    /// Where the video is when the song is at this second. None when nobody knows.
    func place(ofSong at: Double) -> Double? { Self.across(pairs.map { ($0.song, $0.video) }, at) }
    /// And the other way round.
    func place(ofVideo at: Double) -> Double? { Self.across(pairs.map { ($0.video, $0.song) }, at) }

    /// The rule is `across` in `engine/src/videos.rs`: what comes before the first pair is at the start of the other, and what one
    /// has and the other has not is where the two go on.
    private static func across(_ pairs: [(here: Double, there: Double)], _ at: Double) -> Double? {
        let next = pairs.firstIndex { $0.here > at } ?? pairs.count
        guard next > 0 else { return pairs.first?.there }
        let last = pairs[next - 1], to = last.there + at - last.here
        return next < pairs.count ? min(to, max(pairs[next].there, last.there)) : to
    }

    var film: String { "/video/\(name)" }
    /// A picture of it.
    var still: String { "/video/\(name.replacing(/\.mp4$/, with: ".jpg"))" }
}

struct Clip: Decodable, Hashable, Sendable, Identifiable {
    var song: Song
    var video: Video
    var id: String { song.id }
    /// The name of its picture on the artist's page.
    var spot: String { "clip-\(song.id)" }
}

/// Music videos. A song that has one says so with a key: on the player bar, on its cover on Now playing, and in the queue's
/// menu. An artist's page has all of theirs in a row.
///
/// A video grows out of the cover that was pressed, over the whole window, and goes back into it. The song stands still
/// meanwhile. The video of the song that plays begins where the song is, and once it is closed the song goes on where the
/// video was. One that was seen to its end counts as the song's end: the queue goes on with the next one.
@MainActor @Observable
final class WatchModel {
    struct Shown {
        var song: Song
        var video: Video
        /// The name of the picture it goes back into.
        var from: String?
        /// More to go on with, and its place among them.
        var row: [Clip]
        var at: Int
        /// Whether the music went, and with which one in the queue.
        var music: Bool
        let serial: Int?
        /// It is the video of the song that plays.
        var theirs: Bool
        /// It was said to be another song's, and there is no other one.
        var gone = false
        var isFirst: Bool { at == 0 }
        var isLast: Bool { at >= row.count - 1 }
    }
    /// Words in the middle of it, with keys to answer.
    struct Says {
        struct Key: Identifiable { let words: String, press: () -> Void; var id: String { words } }
        let number: Int, words: String, keys: [Key]
    }
    /// How long things take, in seconds.
    struct Times {
        /// How often it is asked who has one, and how soon again when that failed: videos come in while the folder fills.
        var asks = 300.0, again = 60.0
        var opens = 0.56, closes = 0.42
        /// How long the keys stay after the last move of the pointer.
        var rests = 2.6
        /// How long a wait may last before it is spoken of.
        var slow = 0.7
        /// A song that has only just begun has its video from the beginning, with the opening it may have.
        var fresh = 3.0
        /// How soon it is asked again where the song is in the video, while Atlas has not compared them yet.
        var learns = 3.0
    }
    @ObservationIgnored var times = Times()

    /// The songs that have one.
    private(set) var songs: Set<String> = []
    private(set) var on: Shown?
    /// How far it has grown out of the cover, and the cover's place in the window. Without one it only comes into sight.
    private(set) var grown = 0.0
    private(set) var from: CGRect?
    /// All of the window is the video's: what lies under it rests.
    private(set) var covers = false
    /// Nobody has moved for a while.
    private(set) var isResting = false
    private(set) var says: Says?
    /// What it is waiting for, when that takes long.
    private(set) var wait: String?
    /// Where the hand is on the line, while it is held.
    private(set) var held: Double?
    /// "Not this video" was pressed and is not answered yet.
    private(set) var asksWrong = false
    /// The light beside it.
    private(set) var light: CGImage?
    /// What went wrong, for the record.
    @ObservationIgnored private(set) var record: [String] = []

    let film: WatchFilm
    @ObservationIgnored let spots = Spots()
    @ObservationIgnored var isCalm = false
    /// How large the window is.
    @ObservationIgnored var room = CGSize.zero
    /// Told when something about it changes that the system's controls show.
    @ObservationIgnored var tells: () -> Void = {}
    /// Told when it has all of the window, and when it has not any more.
    @ObservationIgnored var covered: (Bool) -> Void = { _ in }
    /// Told of a clip that its song has no video any more.
    @ObservationIgnored var gone: (String) -> Void = { _ in }

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let player: Player
    @ObservationIgnored private let pictures: Covers
    @ObservationIgnored private let screen: WholeScreen
    @ObservationIgnored private var asking: Task<Void, Never>?
    @ObservationIgnored private var turn = 0
    @ObservationIgnored private var closing = false
    @ObservationIgnored private var turning = false
    @ObservationIgnored private var left: (name: String, at: Double)?
    @ObservationIgnored private var rests: Task<Void, Never>?
    @ObservationIgnored private var waiting: Task<Void, Never>?
    @ObservationIgnored private var shining: Task<Void, Never>?
    @ObservationIgnored private var glow = WatchLight()
    @ObservationIgnored private var saysNumber = 0

    init(engine: Engine, player: Player, covers: Covers, screen: WholeScreen) {
        (self.engine, self.player, pictures, self.screen) = (engine, player, covers, screen)
        film = WatchFilm(engine)
        film.turned = { [weak self] in self?.filmTurned() }
        film.ended = { [weak self] in
            guard let self, on != nil, !closing else { return }
            if !step(1) { Task { await self.close(over: true) } }
        }
        film.failed = { [weak self] why in self?.fails(why) }
        player.follows.append { [weak self] _ in self?.loud() }
    }

    @ObservationIgnored var writes: (String) -> Void = { _ in }
    private func note(_ words: String) {
        record = record.suffix(99) + [words]
        writes(words)
    }

    // MARK: Which songs have one

    func has(_ song: Song?) -> Bool { song.map { songs.contains($0.id) } ?? false }

    /// From now on it is asked who has one, now and then.
    func begins() {
        asking?.cancel()
        asking = Task { [weak self] in
            while !Task.isCancelled, let self {
                var again = times.asks
                do throws(Because) {
                    let all = Set(try await engine.ask("video_songs", as: [String].self))
                    if !Task.isCancelled, all != songs { songs = all }
                } catch {
                    note("videos: \(error.why)")
                    again = times.again
                }
                try? await Task.sleep(for: .seconds(again))
            }
        }
    }

    // MARK: Opening and closing

    /// Shows a song's video. `from` names the picture it grows out of.
    func open(_ song: Song, from: String?, video: Video? = nil, row: [Clip] = [], at: Int = 0) async {
        guard on == nil, !closing else { return }
        turn += 1
        let mine = turn
        var video = video
        if video == nil {
            do throws(Because) { video = try await engine.ask("video_of", ["id": .text(song.id)], as: Video?.self) } catch { return player.say(error.why, wrong: true) }
        }
        // One from an artist's page may not have been compared when it was asked for. Nobody waits long for that.
        if let known = video, known.at == nil, player.song?.id == song.id, let now = await compared(song) { video = now }
        guard mine == turn, on == nil, !closing else { return }
        guard let video else {
            begins()
            return player.say("This song's video isn't on the NAS any more.", wrong: true)
        }
        let line = player.lineup, serial = line.at.flatMap { line.serials.indices.contains($0) ? line.serials[$0] : nil }
        on = Shown(song: song, video: video, from: from, row: row, at: at, music: player.shown.goes, serial: serial, theirs: player.song?.id == song.id)
        note("video: \"\(song.title ?? "")\", \(Int(video.width ?? 0)) x \(Int(video.height ?? 0)), \(clock(video.seconds ?? 0))")
        let place = player.at
        if player.shown.goes { player.press("stand") }
        self.from = isCalm ? nil : spots.place(from)
        grown = 0
        dress()
        load(at: on?.theirs == true ? Self.place(ofSong: place, in: video, fresh: times.fresh) : nil)
        wake()
        if video.at == nil, on?.theirs == true { learns(song, video) }
        // The next picture has it at its beginning. From there it grows.
        try? await Task.sleep(for: .milliseconds(16))
        guard on != nil, !closing else { return }
        withAnimation(.timingCurve(0.3, 0.1, 0.15, 1, duration: times.opens)) { grown = 1 }
        try? await Task.sleep(for: .seconds(times.opens))
        guard on != nil, !closing else { return }
        covers = true
        covered(true)
    }

    private func compared(_ song: Song) async -> Video? {
        let asks = Later<Video?>()
        Task { asks.is(await engine.tried("video_of", ["id": .text(song.id)], as: Video?.self, or: "videos: where it is in the song") ?? nil) }
        return await asks.within(.seconds(1.5)) ?? nil
    }

    /// Atlas may still be comparing the two when the video opens. Its answer counts too when it comes later: the song goes on where
    /// the video was, once that is closed.
    private func learns(_ song: Song, _ video: Video) {
        Task { [weak self] in
            for _ in 0..<40 {
                guard let wait = self?.times.learns else { return }
                try? await Task.sleep(for: .seconds(wait))
                guard let self, on?.song == song, on?.video.name == video.name, !closing else { return }
                guard let now = await compared(song), now.name == video.name, now.at != nil else { continue }
                if on?.song == song, on?.video.name == video.name, !closing { on?.video.at = now.at }
                return
            }
        }
    }

    /// Takes it off. `over` when it was seen to its end.
    func close(over: Bool = false) async {
        guard let was = on, !closing else { return }
        closing = true
        turn += 1
        let at = film.at, whole = screen.isOn, wasSeen = film.isLit
        left = !over && at > 5 && at < film.length * 0.92 ? (was.video.name, at) : nil
        waitsNot()
        // The song goes on at once, while the picture still goes back into its cover. The video is heard until the song is.
        let goesOn = musicGoesOn(on ?? was, at: at, over: over, wasSeen: wasSeen)
        let quiet = Task {
            if goesOn { await songIsHeard() }
            await fade()
        }
        if whole { await screen.dark(1, 0.32) }
        covers = false
        covered(false)
        if !whole {
            from = isCalm ? nil : spots.place(on?.from)
            try? await Task.sleep(for: .milliseconds(16))
            // The way back is the other curve, seen from its end.
            withAnimation(.timingCurve(0.25, 0.1, 0.3, 1, duration: times.closes)) { grown = 0 }
            try? await Task.sleep(for: .seconds(times.closes))
        }
        await quiet.value
        rests?.cancel()
        shining?.cancel()
        shining = nil
        film.away()
        let shown = on ?? was
        (on, grown, from, says, held, isResting, light, closing) = (nil, 0, nil, nil, nil, false, nil, false)
        glow = WatchLight()
        engine.videoOver()
        if shown.gone { gone(shown.song.id) }
        tells()
        if whole { await window(false) }
    }

    /// The music goes on, when it was going: where it was, or with what comes after the song that was seen. True when it does.
    private func musicGoesOn(_ shown: Shown, at: Double, over: Bool, wasSeen: Bool) -> Bool {
        let line = player.lineup, serial = line.at.flatMap { line.serials.indices.contains($0) ? line.serials[$0] : nil }
        let isToGoOn = shown.music && serial != nil && serial == shown.serial && !player.shown.goes
        // Where the video was. One that was only looked into leaves the song where it is, and so does one that was not its own.
        let isTheirs = shown.theirs && !shown.gone && serial != nil && serial == shown.serial && !player.shown.goes
        let place = isTheirs && !over && wasSeen ? Self.place(ofVideo: at, shown.video, in: player.shown.length) : nil
        // Past the song's end there is only the video's own.
        let isOver = over || place == .infinity
        if let place, place.isFinite { player.jump(to: place) }
        guard mayGoOn(isToGoOn), isToGoOn else { return false }
        if isOver, shown.theirs { Task { await player.ask("queue_ended") } } else { player.press("go") }
        return true
    }

    /// Waits until the engine says that the song goes, but not for long: one that has to be fetched may come late. Both are
    /// heard only while the video goes softly, or it would be an echo.
    private func songIsHeard() async {
        let until = Date.now.addingTimeInterval(0.6)
        while Date.now < until, !player.shown.goes || player.shown.opening { try? await Task.sleep(for: .milliseconds(15)) }
    }

    /// Where a video begins for a song that is this far, in seconds. None when that is not known, or the song has only begun: it
    /// goes on where it was left then, or begins.
    static func place(ofSong at: Double, in video: Video, fresh: Double) -> Double? {
        guard at >= fresh, let to = video.place(ofSong: at), to <= (video.seconds ?? .infinity) - 5 else { return nil }
        return to
    }

    /// Where a song goes on after its video was left at this place: at its beginning while the video's own opening ran, and
    /// nowhere (infinite) once the song in it was over. None when nobody knows: it goes on where it was.
    static func place(ofVideo at: Double, _ video: Video, in song: Double) -> Double? {
        guard let to = video.place(ofVideo: at) else { return nil }
        return song > 0 && to > song - 1 ? .infinity : to
    }

    /// Its sound goes softly.
    private func fade() async {
        let from = film.volume
        for left in stride(from: 6.0, through: 0, by: -1) where film.goes {
            film.volume = from * left / 6
            try? await Task.sleep(for: .milliseconds(25))
        }
    }

    // MARK: The video

    /// The light of the one on show: until its first picture is here, that is the cover's.
    private func dress() {
        guard let on else { return }
        tells()
        guard let path = Covers.path(on.song.cover) else { return }
        Task {
            guard let cover = await pictures.picture(path), self.on?.song == on.song, !film.isLit else { return }
            glow.mix(cover, 1)
            await shine()
        }
    }

    private func load(at: Double? = nil) {
        guard let video = on?.video else { return }
        says = nil
        loud()
        film.load(video.film, seconds: video.seconds ?? 0, from: at ?? (left?.name == video.name ? left!.at : 0))
    }

    /// Another one takes its place.
    private func swap(_ change: (inout Shown) -> Void) async {
        turn += 1
        let mine = turn
        guard var next = on else { return }
        change(&next)
        await fade()
        film.away()
        if !isCalm { try? await Task.sleep(for: .milliseconds(200)) }
        guard on != nil, !closing, mine == turn else { return }
        on = next
        dress()
        load()
    }

    /// The one before, or after, in the row. Past its end there is none.
    @discardableResult
    func step(_ by: Int) -> Bool {
        guard let on, on.row.indices.contains(on.at + by) else { return false }
        let next = on.row[on.at + by]
        // It goes back into its own picture. The page under it is there, only out of sight.
        spots.bring(next.spot)
        Task { await swap { $0 = Shown(song: next.song, video: next.video, from: next.spot, row: $0.row, at: $0.at + by, music: $0.music, serial: $0.serial, theirs: false) } }
        return true
    }

    func toggle() {
        guard on != nil, !closing, says == nil else { return }
        film.goes ? film.pause() : film.play()
    }

    func jump(to seconds: Double) { if on != nil, !closing { film.jump(to: seconds) } }

    func previous() { if film.at > 4 || !step(-1) { jump(to: 0) } }
    func next() { if !step(1) { Task { await close(over: true) } } }

    /// The dial of the bar and the one of the video are the same.
    func turn(to percent: Double) {
        player.turn(to: percent)
        loud()
    }

    private func loud() {
        guard on != nil, !closing else { return }
        let loud = pow(player.shown.volume.percent / 100, 3)
        if film.volume != loud { film.volume = loud }
    }

    /// The line is held at a place. What is here already is shown while it is dragged; the rest is only asked for where it is
    /// let go.
    func hold(_ to: Double) {
        held = to
        wake()
        if film.has(to) { film.jump(to: to) }
    }

    func letGo() {
        guard let to = held else { return }
        jump(to: to)
        held = nil
        wake()
    }

    /// The music does not go on after the video, though it went before.
    func musicStays() { on?.music = false }
    /// Told when the video goes or stands, and asked when the music is to go on after it, or is not (`Breaks`).
    @ObservationIgnored var changed: () -> Void = {}
    @ObservationIgnored var mayGoOn: (Bool) -> Bool = { _ in true }

    private func filmTurned() {
        changed()
        guard on != nil, !closing else { return }
        film.waits ? waits() : waitsNot()
        tendLight()
        if !film.goes || film.goes != wasGoing { wake() }
        wasGoing = film.goes
        tells()
    }
    @ObservationIgnored private var wasGoing = false

    // MARK: What it says

    private func say(_ words: String, _ keys: [Says.Key]) {
        waitsNot()
        saysNumber += 1
        withAnimation(isCalm ? nil : .easeOut(duration: 0.24)) { says = Says(number: saysNumber, words: words, keys: keys) }
        wake()
    }

    private func trouble() async -> String? { (try? await engine.ask("video_trouble", as: String?.self)) ?? nil }

    /// It waits for more to come. When that takes long it says so, and why, when there is something to say.
    private func waits() {
        guard waiting == nil, on != nil else { return }
        waiting = Task { [weak self] in
            while true {
                guard let slow = self?.times.slow else { return }
                try? await Task.sleep(for: .seconds(slow))
                let why = await self?.trouble()
                guard !Task.isCancelled, let self else { return }
                wait = why.flatMap { $0 }.map { "\($0) Trying again." } ?? "Loading"
            }
        }
    }

    private func waitsNot() {
        waiting?.cancel()
        (waiting, wait) = (nil, nil)
    }

    private func fails(_ fault: String?) {
        guard let video = on?.video, !closing else { return }
        let at = film.at
        Task {
            let why = await trouble()
            guard on?.video.name == video.name, !closing else { return }
            note("video: FAILED at \(clock(at)): \(why ?? fault ?? "no reason given")")
            say(why ?? "This video can't be played here.", [.init(words: "Try again") { self.load(at: at) }, closes])
        }
    }

    private var closes: Says.Key { .init(words: "Close") { Task { await self.close() } } }

    /// Atlas matched the wrong file to this song. It takes another one, when there is one, and this can be taken back.
    func notThisVideo() {
        guard let was = on, !closing, !asksWrong else { return }
        let song = was.song, video = was.video, at = film.at
        func tell(_ wrong: Bool) async -> Video?? {
            asksWrong = true
            defer {
                asksWrong = false
                begins()
            }
            do throws(Because) { return .some(try await engine.ask("video_wrong", ["id": .text(song.id), "name": .text(video.name), "wrong": .yes(wrong)], as: Video?.self)) } catch {
                say(error.why, [.init(words: "Close this") { self.says = nil }])
                return nil
            }
        }
        func isMine() -> Bool { on?.song == song && !closing }
        let back = Says.Key(words: "Undo") {
            Task {
                guard await tell(false) != nil, isMine() else { return }
                self.on?.video = video
                self.on?.gone = false
                self.dress()
                self.load(at: at)
            }
        }
        Task {
            guard let now = await tell(true), isMine() else { return }
            note("video: \"\(video.called ?? "")\" is not the video of \"\(song.title ?? "")\"")
            if let now {
                await swap { $0.video = now }
                if isMine() { say("This is another video of the song.", [.init(words: "Keep it") { self.says = nil }, back]) }
                return
            }
            on?.gone = true
            film.pause()
            say("\"\(song.title ?? "")\" won't show this video any more.", [back, closes])
        }
    }

    // MARK: The light

    private func shine() async { if let made = await glow.light(room), on != nil { light = made } }

    private func tendLight() {
        guard film.goes else {
            shining?.cancel()
            return shining = nil
        }
        guard shining == nil else { return }
        shining = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(120))
                guard !Task.isCancelled, let self, on != nil else { return }
                #if os(iOS)
                guard !Sight.shared.isOut else { continue }
                #endif
                let shape = film.shape
                // A video that fills the window has none.
                guard film.isLit, shape.width > 0, abs(shape.width * room.height / (shape.height * room.width) - 1) > 0.005, let moment = film.moment() else { continue }
                glow.mix(moment, 0.09)
                await shine()
            }
        }
    }

    // MARK: The whole screen

    private func window(_ on: Bool) async {
        screen.take(on)
        // The window is laid out anew in the dark.
        try? await Task.sleep(for: .milliseconds(60))
        await screen.dark(0, 0.42)
    }

    func whole() {
        guard on != nil, !closing, !turning else { return }
        turning = true
        Task {
            await screen.dark(1, 0.26)
            // It may come to its end in that moment. The dark is not to stay.
            if on != nil, !closing { await window(!screen.isOn) } else if !screen.isOn { await screen.dark(0, 0.26) }
            turning = false
        }
    }

    // MARK: The keys and the pointer

    /// The keys go when nobody has moved for a while, and come back with the next move.
    func wake() {
        if isResting { isResting = false }
        rests?.cancel()
        rests = Task { [weak self] in
            guard let rests = self?.times.rests else { return }
            try? await Task.sleep(for: .seconds(rests))
            guard !Task.isCancelled, let self, on != nil, film.goes, held == nil, says == nil else { return }
            isResting = true
            #if os(macOS)
            NSCursor.setHiddenUntilMouseMoves(true)
            #endif
        }
    }

    enum Press { case toggle, play, pause, next, previous, jump(Double) }
    /// A press on the system's own controls. True when it was for the video.
    func pressed(_ what: Press) -> Bool {
        guard on != nil else { return false }
        switch what {
        case .toggle: toggle()
        case .play: if !film.goes { toggle() }
        case .pause: if film.goes { toggle() }
        case .next: next()
        case .previous: previous()
        case .jump(let to): jump(to: to)
        }
        return true
    }

    /// The same from another device, in the engine's words (`Press::for_video`).
    func pressed(_ word: String, _ seconds: Double?) {
        let presses: [String: Press] = ["play": .play, "pause": .pause, "toggle": .toggle, "next": .next, "previous": .previous]
        if let press = word == "jump" ? seconds.map(Press.jump) : presses[word] { _ = pressed(press) }
    }

    enum Key { case leave, louder(Double), next, previous, seek(Double), toggle, whole, other }
    func key(_ key: Key) {
        wake()
        switch key {
        case .leave: if screen.isOn { whole() } else { Task { await close() } }
        case .louder(let by): turn(to: player.shown.volume.percent + by)
        case .next: next()
        case .previous: previous()
        case .seek(let by): jump(to: film.at + by)
        case .toggle: toggle()
        case .whole: whole()
        case .other: break
        }
    }
}
