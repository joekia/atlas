import Observation
import SwiftUI

/// What stands at the side. One of them at a time.
enum Side: String, CaseIterable, Sendable {
    case lyrics, credits, yours, queue
    var sign: String { rawValue }
}

/// What the app holds while it runs, and what is on show.
@MainActor @Observable
public final class AppModel {
    enum Stage: Equatable { case starting(String), signIn(Session), signedIn }

    @ObservationIgnored let engine: Engine
    public let player: Player
    @ObservationIgnored let covers: Covers
    let wave: Wave
    let lyrics: LyricsModel
    let library: LibraryModel
    let queue: QueueModel
    /// Who made the songs.
    let people: PeopleModel
    /// What was listened to, and you and the song that plays.
    let past: PastModel, yours: YoursModel
    /// What was picked for the look of an artist's page, and its menu.
    let picks: PicksModel
    /// The Orbits map.
    let map: MapModel
    /// Covers that move.
    let moving: MovingModel
    /// Music videos.
    let watch: WatchModel
    /// The dark, and the window as large as the screen.
    let screen = WholeScreen()
    /// The small menu at a key.
    let menu = PopMenu()

    private(set) var stage = Stage.starting("Checking the sign-in.")
    private(set) var session: Session?
    private(set) var nowIsOpen = false
    private(set) var side = Side.queue
    /// The map keeps apart from the other pages whether the side place is open beside it.
    private var besideMap = false
    private var besidePages = true
    private(set) var sideIsOpen: Bool {
        get { mapIsOn ? besideMap : besidePages }
        set { if mapIsOn { besideMap = newValue } else { besidePages = newValue } }
    }
    @ObservationIgnored private var queueWasOpen = true
    /// Where the page was scrolled to before the window took the whole screen.
    @ObservationIgnored private var stood: (page: OpenPage, at: Double)?
    @ObservationIgnored private var hears = false
    @ObservationIgnored private var controls: SystemControls?
    @ObservationIgnored private var other: OtherPlayer?
    #if os(macOS)
    @ObservationIgnored private var keys: KeyWatch?
    #endif
    /// The cover on the bar. It waits while songs are leafed through.
    private(set) var barCover: String?
    /// The small picture of the current cover that the colours come from, and whose it is.
    private(set) var dots: (of: String, dots: [UInt8])?
    /// The artist's look, or plain.
    var isDressed: Bool { didSet { UserDefaults.standard.set(isDressed ? "dressed" : "plain", forKey: "now-look") } }
    /// What the bar says of the sound, opened.
    var signalIsOpen = false
    /// The header is out of sight while Now playing has the window.
    var headIsAway = false

    var wearsColours: Bool { nowIsOpen && isDressed && player.song != nil }

    public init(engine: Engine) {
        self.engine = engine
        player = Player(engine: engine)
        covers = Covers(engine: engine)
        wave = Wave(engine: engine)
        lyrics = LyricsModel(engine: engine)
        library = LibraryModel(engine: engine, player: player, covers: covers)
        picks = PicksModel(engine: engine, library: library)
        map = MapModel(engine: engine, library: library, player: player)
        moving = MovingModel(engine: engine)
        watch = WatchModel(engine: engine, player: player, covers: covers, screen: screen)
        queue = QueueModel(player: player)
        people = PeopleModel(engine: engine)
        past = PastModel(engine: engine)
        yours = YoursModel(engine: engine, player: player, past: past)
        queue.changed = { [weak library] in library?.markFiles() }
        isDressed = UserDefaults.standard.string(forKey: "now-look") != "plain"
        player.follows.append { [weak self] _ in self?.songs() }
        past.isUp = { [weak library] in library?.line.up ?? false }
        past.came = { [weak yours, weak library] in
            Task { await yours?.ask() }
            if case .history(let history)? = library?.here?.content { Task { await library?.ask(history) } }
        }
        past.isLooked = { [weak self] in self.map { $0.isOn(.yours) || $0.library.here?.place.isHistory == true } ?? false }
        library.looksForListens = { [weak past] in Task { await past?.look() } }
        yours.isLooked = { [weak self] in self?.isOn(.yours) ?? false }
        yours.changed = { [weak library] in library?.markFiles() }
        library.besides = { [weak yours] in yours?.shown.past?.next.compactMap(\.id) ?? [] }
        library.returned = { [weak yours] in yours?.draw(came: true) }
        library.moves = { [weak self] in self?.picks.close() }
        library.isCovered = { [weak self] in self?.nowIsOpen ?? false }
        library.leads = { [weak self] in self?.closeNow() }
        watch.covered = { [weak self] on in
            self?.moving.allIsCovered = on
            self?.map.isCovered = on
        }
        watch.resizes = { [weak self] before in
            guard let self else { return }
            if before { if !screen.isOn { stood = library.here.map { ($0, $0.scrolled) } } } else if let stood, library.here === stood.page { stood.page.scroll.scrollTo(y: stood.at) }
        }
        watch.gone = { [weak library] song in withAnimation(.easeOut(duration: 0.3)) { library?.here?.clips.removeAll { $0.song.id == song } } }
    }

    /// Joins the app to the second player, the keyboard and the system's media controls. Not for a window that is only a picture.
    public func join() {
        guard controls == nil else { return }
        controls = SystemControls(player: player, covers: covers, watch: watch)
        other = OtherPlayer(player: player)
        #if os(macOS)
        library.trays.isSeen = { NSApplication.shared.windows.contains { $0.occlusionState.contains(.visible) } }
        // How many wait stands on the app's icon in the Dock, unless that was switched off.
        library.trays.badge = { NSApplication.shared.dockTile.badgeLabel = $0 > 0 && UserDefaults.standard.string(forKey: "inbox-badge") != "off" ? "\($0)" : nil }
        keys = KeyWatch(app: self)
        #endif
    }

    /// The last thing before the app goes: the queue is written down.
    public func leaves() { engine.save() }

    /// Asks who is signed in, and hears the engine from then on.
    public func start() async {
        // The iPhone can take a window away and make it again while the app lives.
        guard !hears else { return }
        hears = true
        let told = engine.told
        Task { [weak self] in
            for await news in told {
                switch news {
                case .player(let news): self?.player.took(news)
                case .autoplayFailed(let why): self?.player.say(why, wrong: true)
                }
            }
        }
        await checkSession()
    }

    func checkSession() async {
        stage = .starting("Checking the sign-in.")
        do throws(Because) { await shows(try await engine.ask("session")) } catch { stage = .starting("The sign-in could not be checked: \(error.why)") }
    }

    /// None when it worked, or why it did not.
    func signIn(address: String, user: String, password: String) async -> String? {
        do throws(Because) {
            await shows(try await engine.ask("sign_in", ["address": .text(address), "user": .text(user), "password": .text(password)]))
            return nil
        } catch { return error.why }
    }

    private func shows(_ session: Session) async {
        self.session = session
        guard session.signed_in else { return stage = .signIn(session) }
        besideMap = false
        map.awaits()
        moving.begins()
        watch.begins()
        stage = .signedIn
        await player.open()
        library.open()
    }

    /// The parts that go by which song is on: asked at each news, and done once a song.
    private func songs() {
        let song = player.song
        wave.follow(song?.id)
        lyrics.follow(song, after: player.lineup)
        yours.draw()
        guard !player.shown.settles else { return }
        let path = Covers.path(song?.cover)
        if path != barCover { barCover = path }
        guard wearsColours, let path, dots?.of != path else { return }
        takeColours(path)
    }

    @ObservationIgnored private var taking: String?
    private func takeColours(_ path: String) {
        guard taking != path else { return }
        taking = path
        Task {
            defer { if taking == path { taking = nil } }
            guard let picture = await covers.picture(path), let dots = await Self.dots(picture), barCover == path else { return }
            self.dots = (path, dots)
        }
    }

    @concurrent private static func dots(_ picture: CGImage) async -> [UInt8]? { Colours.dots(of: picture) }

    // MARK: What is on show

    public func toggleNow() { nowIsOpen ? closeNow() : openNow() }

    public func openNow() {
        nowIsOpen = true
        lyrics.isOnShow = true
        // With the words in the side place they move into the page, and the place is shut.
        if side == .lyrics { sideIsOpen = false }
        songs()
        lyrics.follow(player.song, after: player.lineup)
    }

    func closeNow() {
        guard nowIsOpen else { return }
        nowIsOpen = false
        headIsAway = false
        if side == .lyrics { besidePages = true }
        lyrics.isOnShow = side == .lyrics && sideIsOpen
    }

    func turnLook() {
        isDressed.toggle()
        songs()
    }

    func go(album id: String?) { if let id { library.goTo(.album(id)) } }
    func go(artist id: String?) { if let id { library.goTo(.artist(id)) } }

    /// One page back. From Now playing it leaves that.
    func back() { nowIsOpen ? closeNow() : library.back() }

    /// The cover whose light lies over the window, when it is an album's page that is on show.
    var litBy: (id: String, covers: [String])? {
        guard !nowIsOpen, let page = library.here else { return nil }
        switch page.content {
        case .album(let album):
            let covers = Covers.forLight([album.cover])
            return covers.isEmpty ? nil : (album.id, covers)
        case .artist(let artist):
            let covers = page.look?.lights(artist.albums) ?? Covers.forLight(artist.albums.map(\.cover))
            return covers.isEmpty ? nil : (artist.id, covers)
        case .person(let person):
            let covers = Covers.forLight(person.albums.map(\.cover))
            return covers.isEmpty ? nil : (person.id, covers)
        case .smart, .vibe, .chain:
            let covers = Covers.forLight(page.songs.map(\.cover))
            return covers.isEmpty ? nil : ("\(ObjectIdentifier(page))", covers)
        default: return nil
        }
    }
    /// The large cover that is to move: the song's on Now playing, or the album's on its page.
    var moves: MovingModel.Wish? {
        if nowIsOpen { return player.song?.album_id.map { .init(place: .now, of: $0, goes: player.shown.goes) } }
        guard case .album(let album)? = library.here?.content else { return nil }
        return .init(place: .page, of: album.id, goes: true)
    }
    /// The page with an artist to look at behind it, while it is on show.
    var staged: OpenPage? { nowIsOpen ? nil : library.here.flatMap { $0.hasStage ? $0 : nil } }
    /// On colour the greys of the other pages can't be read, and the thin lines are lost.
    var isLit: Bool { wearsColours || litBy != nil }
    /// The colour of the light, for the main key of the page.
    var tint: Color?

    /// Goes up with each wish to type in the search field.
    private(set) var searches = 0

    /// How the keyboard scrolls the page.
    struct Scroll: Equatable {
        enum By: Equatable { case lines(Double), pages(Double), top, bottom }
        var number: Int, by: By, high: Double
    }
    private(set) var scrolls: Scroll?
    /// How wide the Mac's three buttons are, with the room beside them. None in full screen.
    var buttonsTake = 0.0
    /// How much of a page is on show, for Page Up and Page Down.
    @ObservationIgnored var pageIsHigh = 600.0

    /// The Orbits map has the window.
    var mapIsOn: Bool { !nowIsOpen && library.here?.place == .orbits }
    /// Only the map is on show: no header, no bar and nothing beside it.
    var isBare: Bool { mapIsOn && map.isAlone }

    /// Whether a key of the side place is lit. On Now playing "lyrics" means that nothing stands beside them.
    func isOn(_ side: Side) -> Bool {
        nowIsOpen && side == .lyrics ? !sideIsOpen : sideIsOpen && self.side == side
    }

    var sideWords: [Side: String] {
        func words(_ side: Side, _ rests: String) -> String { isOn(side) ? "Back to the queue" : rests }
        return [
            .lyrics: nowIsOpen ? (isOn(.lyrics) ? "Show the queue beside the lyrics" : "Lyrics with nothing beside them") : words(.lyrics, "Lyrics"),
            .credits: words(.credits, "Who made this song"), .yours: words(.yours, "You and this song"), .queue: "Queue",
        ]
    }

    public func press(_ name: String) { if let side = Side(rawValue: name) { press(side) } }

    func press(_ side: Side) {
        if side == .queue {
            if isOn(.queue) { sideIsOpen = false } else { (self.side, sideIsOpen) = (.queue, true) }
        } else if isOn(side) {
            // The queue comes back, open or shut as it was. Beside the words of Now playing it always opens.
            let open = nowIsOpen && side == .lyrics ? true : queueWasOpen
            (self.side, sideIsOpen) = (.queue, open)
        } else {
            if self.side == .queue { queueWasOpen = sideIsOpen }
            self.side = side
            sideIsOpen = !(nowIsOpen && side == .lyrics)
        }
        lyrics.isOnShow = nowIsOpen || (self.side == .lyrics && sideIsOpen)
        lyrics.follow(player.song, after: player.lineup)
        yours.draw(came: true)
    }

    // These two are screens of their own, and are not here yet.
    func toggleMini() { player.say("The mini player is not in this version yet.", wrong: false, stays: 3000) }
    func openRoom() { if player.song != nil { player.say("Across the room is not in this version yet.", wrong: false, stays: 3000) } }

    /// One of the keys of the keyboard that work anywhere. False when it is none.
    func shortcut(_ key: Shortcut) -> Bool {
        guard stage == .signedIn else { return false }
        // While something is asked, the page rests.
        if library.asks.now != nil {
            if key == .leave { library.asks.answer(nil) }
            return true
        }
        switch key {
        case .play: player.press("play")
        case .next: player.press("next")
        case .previous: player.press("previous")
        case .louder(let by): player.turn(to: player.shown.volume.percent + by)
        case .seek(let by): player.jump(to: player.at + by)
        case .love: player.pressLove()
        case .room: openRoom()
        case .back: back()
        case .refresh: library.refresh()
        case .search:
            guard library.line.up else { return true }
            headIsAway = false
            searches += 1
        case .scroll(let by):
            // The keyboard is on a song of the queue: up and down move that song.
            if case .lines(let far) = by, queue.moveFocused(by: far < 0 ? -1 : 1) || library.pulls?.moveFocused(by: far < 0 ? -1 : 1) == true { return true }
            guard !nowIsOpen else { return false }
            scrolls = Scroll(number: (scrolls?.number ?? 0) + 1, by: by, high: pageIsHigh)
        case .leave:
            if queue.pull != nil {
                queue.cancelPull()
                return true
            }
            if library.pulls?.held != nil || library.carry.held != nil {
                library.pulls?.cancel()
                library.carry.cancel()
                return true
            }
            if picks.page != nil, !nowIsOpen {
                picks.close()
                return true
            }
            if signalIsOpen {
                signalIsOpen = false
                return true
            }
            guard nowIsOpen else { return false }
            closeNow()
        }
        return true
    }
}

enum Shortcut: Equatable, Sendable { case play, next, previous, louder(Double), seek(Double), love, room, leave, back, refresh, search, scroll(AppModel.Scroll.By) }

/// The words of the last songs, asked for once each.
@MainActor @Observable
final class LyricsModel {
    enum State: Equatable { case none, asking, failed(String), here(Words) }

    private(set) var state = State.none
    private(set) var song: String?
    var withSound: Bool { didSet { UserDefaults.standard.set(withSound ? "on" : "off", forKey: "now-sound") } }
    var withEnglish: Bool { didSet { UserDefaults.standard.set(withEnglish ? "on" : "off", forKey: "now-english") } }
    /// They are only asked for while they can be seen.
    @ObservationIgnored var isOnShow = false
    @ObservationIgnored private var kept: [String: State] = [:]
    @ObservationIgnored private var order: [String] = []
    @ObservationIgnored private var lookedAhead = Date.distantPast
    @ObservationIgnored private let engine: Engine

    init(engine: Engine) {
        self.engine = engine
        withSound = UserDefaults.standard.string(forKey: "now-sound") != "off"
        withEnglish = UserDefaults.standard.string(forKey: "now-english") != "off"
    }

    var words: Words? { if case .here(let words) = state { words } else { nil } }

    func follow(_ song: Song?, after lineup: Lineup) {
        guard isOnShow else { return }
        if song?.id != self.song || (song != nil && kept[song!.id] == nil) {
            self.song = song?.id
            guard let id = song?.id else { return state = .none }
            if kept[id] == nil { ask(id) }
            state = kept[id] ?? .asking
        }
        // The next song's are asked for while this one plays, so that they are there when it starts.
        guard case .here = state, Date.now.timeIntervalSince(lookedAhead) > 8, let at = lineup.at, lineup.songs.indices.contains(at + 1) else { return }
        lookedAhead = .now
        if kept[lineup.songs[at + 1].id] == nil { ask(lineup.songs[at + 1].id) }
    }

    private func ask(_ id: String) {
        kept[id] = .asking
        order.append(id)
        while order.count > 20 { kept[order.removeFirst()] = nil }
        Task {
            let state: State
            do throws(Because) { state = .here(try await engine.ask("lyrics", ["id": .text(id)])) } catch { state = .failed(error.why) }
            kept[id] = state
            if song == id { self.state = state }
            guard case .failed = state else { return }
            // A failure is not kept: the next look asks again.
            try? await Task.sleep(for: .seconds(5))
            if kept[id] == state { kept[id] = nil; order.removeAll { $0 == id } }
        }
    }
}
