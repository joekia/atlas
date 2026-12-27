import Observation
import SwiftUI
#if os(iOS)
import UIKit
#endif

/// Across the room: ATLAS left alone while music plays becomes a picture for the whole screen, with the words large enough
/// to read from the couch. A move of the mouse, a press or a key brings the page back as it was. The keys that steer the
/// player steer it from here too.
///
/// When it comes and goes by itself is the engine's rule (`engine/src/room.rs`), asked every few seconds, and that keeps the
/// screen on. "F" and a key on Now playing call it at once.
///
/// There are two pictures: the cover, which moves where there is a moving one, on its own colours; and the artist's video
/// over the whole screen. Where the listener wants it, a song's own music video stands in for both: without its sound, and in
/// step with the song. Nothing stands still long enough to burn into a television: all of it drifts, and each song has it
/// the other way round.
@MainActor @Observable
final class RoomModel {
    struct Setting: Decodable, Equatable, Sendable { var on: Bool, minutes: Int, shows: String, choices: [Int] }
    static let shows = [("both", "Covers and artists"), ("covers", "Covers"), ("artists", "Artists' videos")]

    /// How long things take, in seconds.
    struct Times {
        /// How often the rule is asked, and for how long after a press the hand may still be on the mouse.
        var asks = 4.0, grace = 2.6
        /// The dark before it: by itself, and called by hand. Then the light on it, and the dark and the light when it goes.
        var comes = 1.8, called = 0.42, light = 1.5, goes = 0.2, back = 0.42
        /// How long a scene takes to leave, and what a new one waits for the words and the look of a song.
        var leaves = 0.55, waits = 1.5
        /// How long one stands before it is turned round within a song.
        var stands = 360.0
        /// How long a video may take before the cover stands in for it.
        var film = 9.0
        /// How long after it came it is looked at how smoothly it goes, and for how long.
        var settles = 8.0, counts = 5.0
    }
    /// How far the mouse is moved before it counts. A desk that is only leant on moves it by a point or two.
    static let nudge = 6.0

    enum Kind: String { case cover, artist, video }
    /// What is on show for a song.
    struct Scene {
        let song: Song, kind: Kind
        /// Whether it has words that are sung.
        let sings: Bool
        let title: String, face: NameFace
        let logo: (picture: CGImage, part: Look.Part)?
        /// The name under the title, where the logo does not say it.
        let by: String?
        let film: Look.Part?
        /// The song's own video.
        var clip: Video?
        var isFilm: Bool { film != nil || clip != nil }
    }

    @ObservationIgnored var times = Times()
    private(set) var setting: Setting?
    /// It is to be on show, and called by hand.
    @ObservationIgnored private(set) var wanted = false
    @ObservationIgnored private(set) var byHand = false
    private(set) var isOpen = false
    /// It, or the dark before and after it, lies over the page.
    private(set) var isOver = false
    private(set) var scene: Scene?
    private(set) var isLit = false
    private(set) var isTurned = false
    private(set) var cover: CGImage?
    /// The artist's video, once all of it is here, and whether it plays.
    private(set) var film: (part: Look.Part, file: URL)?
    /// The song's own video, in the place of the artist's.
    private(set) var clip: WatchFilm?
    /// Whether a song's own video is shown where there is one.
    var withVideos: Bool { setting?.shows == "videos" }
    private(set) var filmIsLit = false
    private(set) var filmPlays = false
    /// What there is to tell, for the record.
    @ObservationIgnored private(set) var record: [String] = []

    @ObservationIgnored var isCalm = false
    /// What it asks about the rest of the app.
    @ObservationIgnored var mayCome: () -> Bool = { true }
    @ObservationIgnored var isBusy: () -> Bool = { false }
    @ObservationIgnored var sleeps: () -> Bool = { false }
    #if os(iOS)
    /// Whether it is on a cable. The tests by hand say so themselves, as the simulator has no battery.
    @ObservationIgnored var isPlugged: () -> Bool = {
        UIDevice.current.isBatteryMonitoringEnabled = true
        return [.charging, .full].contains(UIDevice.current.batteryState)
    }
    #endif
    @ObservationIgnored var looks: (Song) async -> (name: String, dressed: OpenPage.Dressed)? = { _ in nil }
    /// Whether an album has a cover that moves.
    @ObservationIgnored var moves: (String) -> Bool = { _ in false }
    /// Whether a song has a video of its own.
    @ObservationIgnored var hasVideo: (Song) -> Bool = { _ in false }
    /// Told when it has taken the page's place, and when the page has it again.
    @ObservationIgnored var covered: (Bool) -> Void = { _ in }
    /// The rule. The tests have their own.
    @ObservationIgnored var rule: (Json) async throws(Because) -> String

    /// When the window was last touched, and where the mouse was then.
    @ObservationIgnored var touched = Date.now
    @ObservationIgnored var at: CGPoint?
    @ObservationIgnored private var since = Date.distantPast
    @ObservationIgnored private(set) var ended = Date.distantPast
    @ObservationIgnored private var running: Task<Void, Never>?
    @ObservationIgnored private var darkens: Task<Void, Never>?
    @ObservationIgnored private var asking: Task<Void, Never>?
    @ObservationIgnored private var hadMusic = false
    // The scene: the song it is for, what it is made of, since when it stands, and the last one's way out.
    @ObservationIgnored private var turn = 0
    @ObservationIgnored private var of = ""
    @ObservationIgnored private var made = ""
    @ObservationIgnored private var kind: (of: String, is: Kind)?
    @ObservationIgnored var stood = Date.now
    @ObservationIgnored private var leaving: Task<Void, Never>?
    /// Artists' videos that can't be played.
    @ObservationIgnored private var broken: Set<String> = []
    /// Songs whose own video was over or late. It has its turn again the next time.
    @ObservationIgnored private var late: Set<String> = []
    @ObservationIgnored private var filming = 0
    @ObservationIgnored private var steps: Task<Void, Never>?
    @ObservationIgnored private var clipOf: (song: String, video: Video)?
    #if os(macOS)
    @ObservationIgnored private weak var focus: NSView?
    @ObservationIgnored private var hidesPointer = false
    #endif

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let player: Player
    @ObservationIgnored private let covers: Covers
    @ObservationIgnored private let lyrics: LyricsModel
    @ObservationIgnored private let screen: WholeScreen

    init(engine: Engine, player: Player, covers: Covers, lyrics: LyricsModel, screen: WholeScreen) {
        (self.engine, self.player, self.covers, self.lyrics, self.screen) = (engine, player, covers, lyrics, screen)
        rule = { told throws(Because) in
            #if os(macOS)
            let window = screen.window, front = NSApplication.shared.isActive && window?.isKeyWindow == true && window?.isMiniaturized == false
            #else
            let front = UIApplication.shared.applicationState == .active
            #endif
            return try await engine.ask("room_ask", ["told": told, "front": .yes(front)])
        }
    }

    @ObservationIgnored var tells: (String) -> Void = { _ in }
    func note(_ words: String) {
        record = record.suffix(99) + ["across the room: \(words)"]
        tells("across the room: \(words)")
    }

    /// Whether it is on show, on its way, or only just gone. The page is not to be changed under anybody then.
    var isNear: Bool { isOver || Date.now.timeIntervalSince(ended) < 5 }
    /// The album whose cover is on show, for the one that moves.
    var album: String? { cover == nil || scene?.isFilm == true ? nil : scene?.song.album_id }

    // MARK: The settings, and the rule

    func begins() {
        Task {
            do throws(Because) { setting = try await engine.ask("room") } catch { note(error.why) }
            // It was a switch of its own in Canary for a day.
            if UserDefaults.standard.string(forKey: "room-videos") == "on" { await set { $0.shows = "videos" } }
            UserDefaults.standard.removeObject(forKey: "room-videos")
        }
        asking?.cancel()
        asking = Task { [weak self] in
            while !Task.isCancelled, let asks = self?.times.asks {
                try? await Task.sleep(for: .seconds(asks), tolerance: .seconds(asks / 8))
                if !Task.isCancelled { await self?.ask() }
            }
        }
    }

    func set(_ change: (inout Setting) -> Void) async {
        guard var new = setting else { return }
        change(&new)
        do throws(Because) { setting = try await engine.ask("room_set", ["on": .yes(new.on), "minutes": .number(Double(new.minutes)), "shows": .text(new.shows)]) } catch { note("the setting could not be kept. \(error.why)") }
    }

    /// Asks the rule, with how things stand here.
    func ask() async {
        let music = player.shown.goes
        holdsScreen()
        // With no music there is nothing to ask. Once more after it, for the screen that was kept on.
        guard running == nil, music || isOpen || hadMusic else { return }
        hadMusic = music
        let still = (Date.now.timeIntervalSince(touched) * 1000).rounded(.down)
        let told: Json = ["music": .yes(music), "still": .number(still), "shown": .yes(isOpen), "by_hand": .yes(byHand), "busy": .yes(isBusy()), "sleeps": .yes(sleeps())]
        let does: String
        do throws(Because) { does = try await rule(told) } catch { return note(error.why) }
        // Somebody may have come back while it was asked.
        if does == "come", Date.now.timeIntervalSince(touched) * 1000 >= still { want(true) } else if does == "go" { want(false) } else if isOpen, Date.now.timeIntervalSince(stood) > times.stands { turnRound() }
    }

    /// iOS turns the screen off when nobody touches it. Not while this is on show, and on a cable not while it is on its way
    /// either, or it would never come. On a battery only one that was called keeps the screen on.
    private func holdsScreen() {
        #if os(iOS)
        let holds = player.shown.goes && (isOpen && byHand || isPlugged() && (isOpen || setting?.on == true && !sleeps()))
        if UIApplication.shared.isIdleTimerDisabled != holds { UIApplication.shared.isIdleTimerDisabled = holds }
        #endif
    }

    // MARK: Coming and going

    func want(_ on: Bool, byHand: Bool = false) {
        if on, wanted || player.song == nil || !mayCome() { return }
        if !on { touched = .now }
        guard wanted != on else { return }
        note(on ? byHand ? "called" : "nobody is here, so it comes" : "it goes")
        (wanted, self.byHand, since, isOver) = (on, byHand, .now, true)
        #if os(macOS)
        if on { at = NSEvent.mouseLocation }
        #endif
        // A change of mind cuts a slow fade short.
        darkens?.cancel()
        guard running == nil else { return }
        running = Task {
            while wanted != isOpen { wanted ? await show() : await hide() }
            (running, isOver) = (nil, isOpen)
        }
    }

    private func dark(_ to: Double, _ seconds: Double) async {
        let going = Task { await screen.dark(to, seconds) }
        darkens = going
        await going.value
        darkens = nil
    }

    private func show() async {
        await dark(1, byHand ? times.called : times.comes)
        if wanted {
            #if os(macOS)
            // A field that is typed in has an editor before it.
            let first = screen.window?.firstResponder
            focus = (first as? NSTextView).flatMap { $0.isFieldEditor ? $0.delegate as? NSView : $0 } ?? first as? NSView
            if NSApplication.shared.isActive {
                NSCursor.hide()
                hidesPointer = true
            }
            #endif
            (of, made, kind, stood) = ("", "", kind.map { ("", $0.is) }, .now)
            isOpen = true
            covered(true)
            screen.take(true)
            holdsScreen()
            dress()
            // The window is laid out anew in the dark.
            try? await Task.sleep(for: .milliseconds(60))
        }
        await dark(0, wanted ? times.light : 0.3)
        if isOpen, wanted { sayHowSmooth() }
    }

    private func hide() async {
        await dark(1, times.goes)
        turn += 1
        (isLit, scene, cover) = (false, nil, nil)
        filmAway()
        screen.take(false)
        isOpen = false
        covered(false)
        holdsScreen()
        #if os(macOS)
        if hidesPointer {
            NSCursor.unhide()
            hidesPointer = false
        }
        #endif
        try? await Task.sleep(for: .milliseconds(60))
        #if os(macOS)
        if let focus, focus.window === screen.window { screen.window?.makeFirstResponder(focus) }
        focus = nil
        #endif
        ended = .now
        await dark(0, times.back)
    }

    // MARK: Somebody is here

    /// Whether a touch may still be of the hand that called it.
    private var isYoung: Bool { byHand && Date.now.timeIntervalSince(since) < times.grace }

    func touch() {
        touched = .now
        if wanted, !isYoung { want(false) }
    }

    /// The mouse is here now. It counts from where it lay.
    func points(_ place: CGPoint) {
        let was = at ?? place, far = hypot(place.x - was.x, place.y - was.y)
        if at != nil, wanted, !isYoung {
            guard far >= Self.nudge else { return }
            touch()
        }
        if far > 0 { touched = .now }
        at = place
    }

    // MARK: The scene

    /// Takes the scene off. Whoever asks while it is on its way out waits for the same moment.
    private func leaves() async {
        if isLit {
            withAnimation(isCalm ? nil : .easeIn(duration: times.leaves * 0.9)) { isLit = false }
            leaving = Task { [times] in try? await Task.sleep(for: .seconds(times.leaves)) }
        }
        await leaving?.value
    }

    private func lights() { withAnimation(isCalm ? nil : .easeOut(duration: 1.1)) { isLit = true } }

    /// Called whenever the song or its words change while it is on show.
    func dress() {
        guard isOpen else { return }
        guard let song = player.song else { return want(false) }
        // The same song with the same words: nothing is new.
        if of == song.id, !made.isEmpty, made == name(song) { return }
        turn += 1
        let mine = turn
        Task { await dress(song, mine) }
    }

    private func words(of song: Song) -> Words? { lyrics.song == song.id ? lyrics.words : nil }
    private func sings(_ song: Song) -> Bool { words(of: song).map { $0.isTimed && !$0.lines.isEmpty } ?? false }
    /// What a scene is made of.
    private func name(_ song: Song) -> String { "\(song.id) \(kind?.of == song.id ? kind!.is.rawValue : "?") \(sings(song))" }

    private final class Found { var here = false; var look: (name: String, dressed: OpenPage.Dressed)? }

    private func dress(_ song: Song, _ mine: Int) async {
        func still() -> Bool { mine == turn && isOpen }
        if of != song.id {
            // Nothing of the scene before counts any more, also when its song comes straight back.
            (of, made, stood) = (song.id, "", .now)
            late.remove(song.id)
            Task { await leaves() }
            withAnimation(isCalm ? nil : .easeIn(duration: 0.5)) { filmIsLit = false }
        }
        // This is called again once the words are here, also when there are none.
        let found = Found(), until = Date.now.addingTimeInterval(times.waits)
        Task {
            found.look = await looks(song)
            found.here = true
        }
        while still(), !found.here || words(of: song) == nil, Date.now < until { try? await Task.sleep(for: .milliseconds(20)) }
        await leaving?.value
        guard still() else { return }
        let look = found.look?.dressed.look
        var own: Video?
        if withVideos, !isCalm, hasVideo(song), !broken.contains(song.id), !late.contains(song.id), kind?.of != song.id || kind?.is == .video {
            do throws(Because) { own = try await engine.ask("video_of", ["id": .text(song.id)], as: Video?.self) } catch { note("a song's video could not be asked for: \(error.why)") }
            guard still() else { return }
        }
        if kind?.of != song.id || (kind?.is == .video) != (own != nil) { kind = (song.id, own == nil ? picks(song, look) : .video) }
        let new = name(song)
        if new == made { return lights() }
        await leaves()
        guard still() else { return }
        let film = kind?.is == .artist ? look?.video : nil
        let picture = film == nil && own == nil ? await cover(of: song, mine) : nil
        guard still() else { return }
        let artist = found.look?.name, title = song.title.flatMap { $0.isEmpty ? nil : $0 } ?? "No title"
        let logo = found.look?.dressed.logo.flatMap { picture in look?.logo.map { (picture, $0) } }
        let by = song.artist.flatMap { $0.isEmpty || (logo != nil && $0 == artist) ? nil : $0 }
        made = new
        scene = Scene(song: song, kind: own != nil ? .video : film == nil ? .cover : .artist, sings: sings(song), title: title, face: found.look?.dressed.face ?? .own, logo: logo, by: by, film: film, clip: own)
        isTurned.toggle()
        stood = .now
        cover = picture
        if let own { plays(own, of: song) } else { films(film) }
        try? await Task.sleep(for: .milliseconds(32))
        if still() { lights() }
    }

    /// The same scene the other way round, in a song that goes on and on.
    func turnRound() {
        // One that is still being put together goes first.
        guard isLit else { return }
        turn += 1
        let mine = turn
        Task {
            await leaves()
            guard mine == turn, isOpen else { return }
            isTurned.toggle()
            stood = .now
            try? await Task.sleep(for: .milliseconds(32))
            if mine == turn { lights() }
        }
    }

    /// The cover or the artist. Where there is both, each has its turn. A video is nothing for less motion.
    private func picks(_ song: Song, _ look: Look?) -> Kind {
        let shows = setting?.shows ?? "both"
        guard shows != "covers", !isCalm, let film = look?.video?.f, !broken.contains(film) else { return .cover }
        return shows == "artists" || !(song.album_id.map(moves) ?? false) || kind?.is == .cover ? .artist : .cover
    }

    /// The song's cover, as large as the screen can show it. A slow one has the small one before it.
    private func cover(of song: Song, _ mine: Int) async -> CGImage? {
        guard let small = Covers.path(song.cover), let whole = Covers.path(song.cover, "whole") else { return nil }
        let until = Date.now.addingTimeInterval(times.waits)
        final class Got { var here = false; var picture: CGImage? }
        let got = Got()
        Task {
            got.picture = await covers.picture(whole, most: 2400)
            got.here = true
            // The small one is on show by now.
            if Date.now >= until, let picture = got.picture, isOpen, scene?.song.id == song.id, cover != nil { cover = picture }
        }
        while !got.here, Date.now < until, mine == turn { try? await Task.sleep(for: .milliseconds(20)) }
        if let picture = got.picture { return picture }
        return await covers.picture(small)
    }

    // MARK: The artist's video

    private func films(_ part: Look.Part?) {
        guard let part, let name = part.f else { return filmAway() }
        if film?.part.f != name {
            filmAway()
            filming += 1
            let mine = filming
            Task { await films(part, name, mine) }
        }
        withAnimation(.easeInOut(duration: 1.4)) { filmIsLit = true }
    }

    /// Waits for a video to play. When it would not, or not in time, the cover has its place for this song. One that is here
    /// and can't be played is not tried again.
    private func films(_ part: Look.Part, _ name: String, _ mine: Int) async {
        let until = Date.now.addingTimeInterval(times.film)
        let brings = Task {
            do throws(Because) { _ = try await engine.ask("look_bring", ["file": .text(name)], as: Json.self) } catch {
                note("an artist's video could not be fetched: \(error.why)")
                return false
            }
            if mine == filming { film = (part, engine.cache.appending(path: "looks-v1/\(name)")) }
            return true
        }
        final class Got { var came: Bool? }
        let got = Got()
        Task { got.came = await brings.value }
        while mine == filming, !filmPlays, got.came != false, !broken.contains(name), Date.now < until { try? await Task.sleep(for: .milliseconds(100)) }
        guard mine == filming, !filmPlays, isOpen, let song = player.song else { return }
        kind = (song.id, .cover)
        made = ""
        dress()
    }

    /// It is here and can't be played. One that is only late has its turn again with another song.
    func filmFails(_ name: String?) {
        guard let name, film?.part.f == name, broken.insert(name).inserted else { return }
        note("an artist's video can't be played: \(name)")
    }

    /// Its first picture is there.
    func filmBegins() { if !filmPlays { withAnimation(.easeInOut(duration: 1.4)) { filmPlays = true } } }

    private func filmAway() {
        filming += 1
        steps?.cancel()
        if let clip {
            clip.away()
            engine.videoOver()
        }
        (film, clip, clipOf, steps, filmIsLit, filmPlays) = (nil, nil, nil, nil, false, false)
    }

    // MARK: The song's own video

    private func plays(_ video: Video, of song: Song) {
        withAnimation(.easeInOut(duration: 1.4)) { filmIsLit = true }
        if let clipOf, clipOf.song == song.id, clipOf.video.name == video.name { return }
        filmAway()
        let film = WatchFilm(engine, isQuiet: true), mine = filming
        film.layer.videoGravity = .resizeAspectFill
        film.turned = { [weak self, weak film] in if let self, mine == filming, film?.isLit == true { filmBegins() } }
        film.failed = { [weak self] why in
            guard let self, mine == filming else { return }
            note("a song's video can't be played: \(why ?? "no reason given")")
            broken.insert(song.id)
            leavesTheVideo(song)
        }
        (clip, clipOf, filmIsLit) = (film, (song.id, video), true)
        film.load(video.film, seconds: video.seconds ?? 0, from: video.place(ofSong: player.at) ?? 0)
        steps = Task { [weak self] in
            let until = Date.now.addingTimeInterval(self?.times.film ?? 0)
            var jumped = Date.distantPast, last: Double?
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(250))
                guard !Task.isCancelled, let self, mine == filming else { return }
                if !filmPlays, player.shown.goes, Date.now > until {
                    note("a song's video did not come in time")
                    return leavesTheVideo(song)
                }
                guard player.song?.id == song.id else {
                    film.pause()
                    continue
                }
                guard let to = video.place(ofSong: player.at) else {
                    // Another cut of the song: it plays from its beginning, round and round.
                    player.shown.goes ? film.play() : film.pause()
                    if film.length > 0, film.at > film.length - 0.4, Date.now.timeIntervalSince(jumped) > 3 { (jumped, _) = (.now, film.jump(to: 0)) }
                    continue
                }
                if film.length > 0, to > film.length - 0.5 { return leavesTheVideo(song) }
                // It stands on its first picture until the song is there, and when the song stands.
                player.shown.goes && player.at >= video.begins ? film.play() : film.pause()
                // In a part of the song that the video leaves out it plays on until the two meet again.
                let goesAlong = last != to
                last = to
                // A jump over the line takes a while. It is not asked for another one before that.
                if goesAlong, film.isLit, !film.waits, abs(film.at - to) > 0.6, Date.now.timeIntervalSince(jumped) > 3 {
                    jumped = .now
                    film.jump(to: to)
                }
            }
        }
    }

    /// The cover or the artist has its place for the rest of this song.
    private func leavesTheVideo(_ song: Song) {
        guard isOpen, player.song?.id == song.id else { return filmAway() }
        late.insert(song.id)
        made = ""
        dress()
    }

    // MARK: The record

    /// Says how smoothly it goes, once each time it comes: how many pictures a second there are, and the longest one took.
    private func sayHowSmooth() {
        #if os(macOS)
        let came = since
        Task {
            try? await Task.sleep(for: .seconds(times.settles))
            @MainActor func here() -> Bool { isOpen && since == came }
            guard here(), let window = screen.window, let view = window.contentView, window.occlusionState.contains(.visible) else { return }
            let frames = Frames(view)
            try? await Task.sleep(for: .seconds(times.counts))
            frames.stop()
            guard here(), frames.many > 1 else { return }
            let has = [scene?.sings == true ? "words" : nil, filmPlays && filmIsLit ? "a video" : nil].compactMap { $0 }
            note("\(Int((Double(frames.many) / times.counts).rounded())) pictures a second, the longest took \(Int((frames.longest * 1000).rounded())) ms. \(Int(window.frame.width)) x \(Int(window.frame.height)) at \(Int(window.backingScaleFactor))\(has.isEmpty ? "" : ", with \(has.joined(separator: " and "))").")
        }
        #endif
    }
}

#if os(macOS)
/// Counts how often the screen asks for a picture, and how long the main thread let it wait at the most.
@MainActor
private final class Frames: NSObject {
    private(set) var many = 0, longest = 0.0
    private var last = 0.0
    private var link: CADisplayLink?

    init(_ view: NSView) {
        super.init()
        link = view.displayLink(target: self, selector: #selector(step))
        link?.add(to: .main, forMode: .common)
    }
    @objc private func step(_ link: CADisplayLink) {
        let now = CACurrentMediaTime()
        if last > 0 { longest = max(longest, now - last) }
        (last, many) = (now, many + 1)
    }
    func stop() { link?.invalidate() }
}
#endif
