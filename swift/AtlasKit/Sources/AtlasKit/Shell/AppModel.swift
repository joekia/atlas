import Observation
import SwiftUI

/// What stands at the side. One of them at a time.
enum Side: String, CaseIterable, Sendable {
    case lyrics, credits, yours, queue
    /// Your devices. Last, and only where the engine knows of them (`AppModel.sides`).
    case devices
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
    let downloads: Downloads
    /// The song across the room.
    let room: RoomModel
    /// The Settings, in the place of the library's page, and what happened.
    let settings: SettingsModel
    public let updates: Updates
    let phones = Phones()
    /// The new look is on (`Refresh`). The window is made anew when it changes, and the song plays on.
    public internal(set) var isRefreshed = Refresh.isOn
    /// What your other devices play, and this one as their remote control.
    let connect: ConnectModel
    @ObservationIgnored private var lineWatch: ReachWatch?
    let backup: BackupModel
    let record = Record()
    /// The screen after an update.
    let news: NewsModel
    /// The small window over all others.
    public let mini: MiniModel
    /// Puts words where the person can paste them.
    @ObservationIgnored var copies: (String) -> Void = { words in
        #if os(macOS)
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(words, forType: .string)
        #else
        UIPasteboard.general.string = words
        #endif
    }
    /// The small menu at a key.
    let menu = PopMenu()
    let sliding = Sliding()

    private(set) var stage = Stage.starting("Checking the sign-in.")
    private(set) var session: Session?
    private(set) var nowIsOpen = false
    /// On a small screen Now playing comes up over the page and is pulled down again: where it is.
    let sheet = Sheet()
    /// None of the page can be seen. While Now playing comes and goes, it can.
    var nowCovers: Bool { nowIsOpen && !sheet.moves }
    private(set) var side = Side.queue
    /// What stands in the place of the cover on a small screen's Now playing. None: the cover.
    private(set) var smallSide: Side?
    /// The window is a small screen's. Told by the window itself; never on a Mac.
    @ObservationIgnored var isSmall = false
    /// The side place stands at the end of the page (an iPad held upright). Devices come up as a sheet there, or nobody would see them.
    @ObservationIgnored var isUpright = false
    /// The map keeps apart from the other pages whether the side place is open beside it.
    private var besideMap = false
    private var besidePages = true
    private(set) var sideIsOpen: Bool {
        get { mapIsOn ? besideMap : besidePages }
        set { if mapIsOn { besideMap = newValue } else { besidePages = newValue } }
    }
    @ObservationIgnored private var queueWasOpen = true
    @ObservationIgnored private var hears = false
    @ObservationIgnored private var controls: SystemControls?
    #if os(iOS)
    @ObservationIgnored private var sound: PhoneSound?
    #endif
    @ObservationIgnored private var other: OtherPlayer?
    #if os(macOS)
    @ObservationIgnored private var keys: KeyWatch?
    /// Once somebody is signed in and the players are there.
    var airPlay: AirPlay?
    #endif
    /// The cover on the bar. It waits while songs are leafed through.
    private(set) var barCover: String?
    /// The small picture of the current cover that the colours come from, and whose it is.
    private(set) var dots: (of: String, dots: [UInt8])?
    /// The artist's look, or plain.
    var isDressed: Bool { didSet { UserDefaults.standard.set(isDressed ? "dressed" : "plain", forKey: "now-look") } }
    /// Their logo in the place of the artist's name on Now playing.
    var withLogo: Bool { didSet { UserDefaults.standard.set(withLogo ? "on" : "off", forKey: "now-logo") } }
    /// What the tabs at the top show, and whether they leave while Now playing is open.
    var tabLook: TabLook { didSet { UserDefaults.standard.set(tabLook.rawValue, forKey: "tabs") } }
    var tabsLeave: Bool { didSet { UserDefaults.standard.set(tabsLeave ? "leave" : "stay", forKey: "tabs-now") } }
    /// Whose song it is, and what their page is dressed in, for Now playing. `wears` names their letters.
    struct Singer { let song: String, artist: String?, name: String, dressed: OpenPage.Dressed; var wears: String { "\(artist ?? "") \(dressed.look?.font.map { "\($0)" } ?? "") \(dressed.look?.caps.map(String.init) ?? "")" } }
    private(set) var singer: Singer?
    @ObservationIgnored private var asksSinger = 0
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
        downloads = Downloads(engine: engine)
        room = RoomModel(engine: engine, player: player, covers: covers, lyrics: lyrics, screen: screen)
        queue = QueueModel(player: player)
        settings = SettingsModel(engine: engine, player: player, record: record)
        updates = Updates(engine: engine, record: record)
        connect = ConnectModel(engine: engine)
        backup = BackupModel(engine: engine, record: record)
        backup.isSeen = { [weak settings] in settings?.isOpen == true }
        news = NewsModel(engine: engine, covers: covers)
        mini = MiniModel(player: player, watch: watch, screen: screen)
        tabLook = UserDefaults.standard.string(forKey: "tabs").flatMap(TabLook.init) ?? .both
        tabsLeave = UserDefaults.standard.string(forKey: "tabs-now") != "stay"
        people = PeopleModel(engine: engine)
        past = PastModel(engine: engine)
        yours = YoursModel(engine: engine, player: player, past: past)
        queue.changed = { [weak library] in library?.markFiles() }
        isDressed = UserDefaults.standard.string(forKey: "now-look") != "plain"
        withLogo = UserDefaults.standard.string(forKey: "now-logo") == "on"
        player.follows.append { [weak self] _ in self?.songs() }
        connect.tells = { [weak player] in player?.say($0, wrong: false, stays: 4000) }
        connect.failed = { [weak self] why in
            guard let self else { return }
            engine.note("devices: \(why)")
            // The panel says it itself where that is on show.
            if !devicesAreUp, !(sideIsOpen && side == .devices) { barPlayer.say(why, wrong: true, stays: 8000) }
        }
        var went = false
        player.follows.append { [weak connect] player in
            // Music that begins here is what the bar is for again.
            if player.shown.goes, !went { connect?.back() }
            went = player.shown.goes
        }
        player.began = { [weak connect] in connect?.back() }
        past.isUp = { [weak library] in library?.line.up ?? false }
        past.came = { [weak yours, weak library] in
            Task { await yours?.ask() }
            Task {
                await library?.thisDay.ask(anew: true)
                // Other years on its page have their songs to come.
                if library?.here?.place == .thisDay { await library?.thisDay.getSongs() }
            }
            if case .history(let history)? = library?.here?.content { Task { await library?.ask(history) } }
        }
        past.isLooked = { [weak self] in self.map { $0.isOn(.yours) || $0.library.here?.place.isHistory == true || $0.library.here?.place == .explore || $0.library.here?.place == .thisDay } ?? false }
        library.looksForListens = { [weak past] in await past?.look() ?? false }
        yours.isLooked = { [weak self] in self?.isOn(.yours) ?? false }
        yours.changed = { [weak library] in library?.markFiles() }
        library.besides = { [weak yours] in yours?.shown.past?.next.compactMap(\.id) ?? [] }
        library.returned = { [weak yours] in yours?.draw(came: true) }
        library.moves = { [weak self] in self?.picks.close() }
        library.handful.room = { [weak library] in library?.carry.room ?? .infinite }
        library.handful.scrolls = { [weak library] far in if let page = library?.here { page.scroll.scrollTo(y: max(0, page.scrolled + far)) } }
        library.isCovered = { [weak self] in self?.nowIsOpen ?? false }
        library.leads = { [weak self] in
            self?.news.shut()
            self?.closeNow()
            self?.settings.shut()
        }
        let tells: (String) -> Void = { [weak record] in record?.note($0) }
        engine.note = tells
        (room.tells, watch.writes, moving.tells, map.tells, news.tells, mini.tells) = (tells, tells, tells, tells, tells, tells)
        #if os(macOS)
        mini.content = { [weak self] in self.map { MiniHost(rootView: MiniView(app: $0)) } ?? NSView() }
        #endif
        player.follows.append { [weak record] in record?.follow($0.upto, $0.engine) }
        waitsForNews()
        watch.covered = { [weak self] on in
            // Whoever has watched a video to its end was here.
            if !on { self?.room.touched = .now }
            self?.engine.videoOn(on)
            self?.lies()
        }
        room.covered = { [weak self] _ in self?.lies() }
        room.mayCome = { [weak self] in self.map { $0.stage == .signedIn && $0.library.asks.now == nil && $0.watch.on == nil && !$0.news.isOpen } ?? false }
        room.isBusy = { [weak self] in
            #if os(macOS)
            if NSEvent.pressedMouseButtons != 0 { return true }
            #else
            // By itself it comes only on a cable: it keeps the screen on, and that is too much for a battery.
            if self?.room.isPlugged() == false { return true }
            #endif
            return self?.library.asks.now != nil || self?.watch.on != nil || self?.news.isOpen == true
        }
        room.sleeps = { [weak player] in player?.lineup.sleep != nil }
        room.looks = { [weak library] in await library?.look(of: $0) }
        downloads.say = { [weak library] in library?.say($0) }
        downloads.changed = { [weak library] in library?.markFiles() }
        downloads.asks = { [weak library, map] in
            await map.opened()
            return switch await library?.asks.ask(.either("You are on a Wi-Fi that ATLAS does not know yet. How should songs come here?", "FLAC, as they are", "Opus, a third of the data")) {
            case .first: .raw
            case .second: .small
            default: nil
            }
        }
        room.hasVideo = { [weak watch] in watch?.has($0) ?? false }
        room.moves = { [weak moving] in moving?.has($0) ?? false }
        watch.gone = { [weak library] song in withAnimation(.easeOut(duration: 0.3)) { library?.here?.clips.removeAll { $0.song.id == song } } }
    }

    /// Joins the app to the second player, the keyboard and the system's media controls. Not for a window that is only a picture.
    public func join() {
        guard controls == nil else { return }
        controls = SystemControls(player: player, covers: covers, watch: watch, moving: moving) { [weak self] in
            #if os(iOS)
            if case .wifi? = self?.downloads.reach { true } else { false }
            #else
            true
            #endif
        }
        let second = OtherPlayer(player: player)
        other = second
        #if os(macOS)
        airPlay = AirPlay(player: player, other: second)
        // The mini player over it does not count: nobody sees the Inbox there.
        library.trays.isSeen = { [weak self] in self?.screen.window?.occlusionState.contains(.visible) == true }
        // How many wait stands on the app's icon in the Dock, unless that was switched off.
        library.trays.badge = { NSApplication.shared.dockTile.badgeLabel = $0 > 0 ? "\($0)" : nil }
        // A new version shows as soon as it is there: a look when ATLAS comes to the front, and each minute that it stays there.
        NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.looksForUpdates() } }
        keys = KeyWatch(app: self)
        LastUsed.shared.listen()
        #else
        WindowKeys.hears = { [weak self] struck in self.map { KeyWatch.took(struck, $0) } ?? false }
        WindowKeys.listen()
        library.trays.isSeen = { !Sight.shared.isOut }
        // A finger does not shake as a mouse does after the press that called it.
        room.times.grace = 0.5
        sound = PhoneSound(player: player, watch: watch) { [record] in record.note($0) }
        // iOS may end an app that was put aside without a word. A pause from the locked screen comes after that.
        for name in [UIApplication.didEnterBackgroundNotification, UIApplication.willTerminateNotification] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.leaves() } }
        }
        var goes = player.shown.goes
        player.follows.append { [weak self] player in
            defer { goes = player.shown.goes }
            if goes, !player.shown.goes, Sight.shared.isOut { self?.engine.save() }
        }
        NotificationCenter.default.addObserver(forName: UIApplication.willTerminateNotification, object: nil, queue: .main) { [engine] _ in engine.connectBye() }
        // Whoever comes back to ATLAS is here.
        NotificationCenter.default.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.room.touched = .now } }
        #endif
        news.begins()
    }

    #if os(macOS)
    private func looksForUpdates() {
        looks?.cancel()
        looks = Task { [weak self] in
            while !Task.isCancelled, NSApplication.shared.isActive {
                await self?.updates.look()
                try? await Task.sleep(for: .seconds(60), tolerance: .seconds(10))
            }
        }
    }
    @ObservationIgnored private var looks: Task<Void, Never>?
    #endif

    /// The last thing before the app goes: the queue is written down.
    public func leaves() {
        mini.leaves()
        engine.save()
        #if os(macOS)
        engine.connectBye()
        engine.updateClose(again: updates.opensAgain)
        #endif
    }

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
                case .update(let stand):
                    self?.updates.took(stand)
                    self?.phones.numbered(stand.running)
                    self?.asksAnew()
                case .connect(let list):
                    self?.connect.took(list)
                    self?.toldOfUpdates(list)
                case .bring(let id): self?.phones.brings(to: id)
                case .videoPress(let press, let seconds): self?.watch.pressed(press, seconds)
                case .autoplayFailed(let why): self?.record.note("autoplay: no songs were lined up. \(why)")
                }
            }
        }
        lineWatch = ReachWatch { [weak self] in self?.connect.line($0) }
        await checkSession()
        #if os(macOS)
        // The window is there and says who is signed in, or asks: this version works.
        engine.updateAlive()
        await updates.ask()
        await beginsPhones()
        #else
        saysItsApp()
        NotificationCenter.default.addObserver(forName: Sight.changed, object: nil, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.saysItsApp() } }
        var goes = player.shown.goes
        player.follows.append { [weak self] player in
            guard goes != player.shown.goes else { return }
            goes = player.shown.goes
            self?.saysItsApp()
        }
        #endif
    }

    // MARK: The iPhone's and iPad's ATLAS comes from the Mac (`Phones`)

    /// On a phone the new one comes from a Mac's Canary for now.
    var isCanary: Bool {
        #if os(macOS)
        Start.name == Start.canary
        #else
        true
        #endif
    }

    private func toldOfUpdates(_ list: ConnectModel.List) {
        #if os(macOS)
        phones.took(list)
        #else
        updates.heard(list, commit: Start.commit, written: Start.written.map { Double($0) / 1000 })
        asksAnew()
        #endif
    }

    #if os(macOS)
    /// Only for the app that Joey uses, and never in a trial.
    private func beginsPhones() async {
        guard readies, Start.isReal, let commit = Start.commit, let written = Start.written else { return }
        phones.runs = { await Phones.script($0) }
        phones.notes = { [record] in record.note($0) }
        phones.tells = { [engine] about in Task { let _: Json? = try? await engine.ask("connect_app", ["app": about]) } }
        phones.asks = { [engine] in try? await engine.ask("connect") }
        await phones.begins(Build(commit: commit, written: Double(written) / 1000, version: Start.version, number: updates.stand.running))
    }
    #else
    /// Tells the Mac which ATLAS this is, whether it is on the screen and whether it plays, each time one of these changes.
    private func saysItsApp() {
        let mine = About.mine(plays: player.shown.goes)
        guard mine.commit != nil, mine != saidOfApp else { return }
        saidOfApp = mine
        Task { [engine] in let _: Json? = try? await engine.ask("connect_app", ["app": .of(mine)]) }
    }
    @ObservationIgnored private var saidOfApp: About?
    #endif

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
        room.begins()
        #if os(iOS)
        Task { await downloads.begins() }
        #endif
        stage = .signedIn
        await player.open()
        past.forget()
        library.open()
        Task { [connect] in await connect.ask() }
        guard readies else { return }
        Task { [weak library] in
            // Once the first page and the song that is on have what they need.
            try? await Task.sleep(for: .seconds(1.5))
            await library?.readies()
        }
    }
    /// Whether the pages of the tabs are asked for before they are pressed. The app does, a test only where it is about that.
    var readies = false

    /// The parts that go by which song is on: asked at each news, and done once a song.
    private func songs() {
        let song = player.song
        wave.follow(song?.id)
        lyrics.follow(song, after: player.lineup)
        yours.draw()
        guard !player.shown.settles else { return }
        let path = Covers.path(song?.cover)
        if path != barCover { barCover = path }
        if wearsColours, let song, singer?.song != song.id { askSinger(song) }
        // A song with no cover does not stand on the colours of the one before.
        if path == nil, dots != nil { dots = nil }
        guard wearsColours || room.isOpen, let path, dots?.of != path else { return }
        takeColours(path)
    }

    /// The letters of the same artist's last song stay until the answer is here: a pick may have been made in between.
    private func askSinger(_ song: Song) {
        asksSinger += 1
        let mine = asksSinger
        singer = Singer(song: song.id, artist: song.artist_id, name: singer?.artist == song.artist_id ? singer?.name ?? "" : "", dressed: singer?.artist == song.artist_id ? singer?.dressed ?? .init() : .init())
        Task {
            guard let look = await library.look(of: song), mine == asksSinger else { return }
            singer = Singer(song: song.id, artist: song.artist_id, name: look.name, dressed: look.dressed)
        }
    }

    @ObservationIgnored private var taking: String?
    private func takeColours(_ path: String) {
        guard taking != path else { return }
        taking = path
        Task {
            defer { if taking == path { taking = nil } }
            var dots: [UInt8]?
            if let picture = await covers.picture(path) { dots = await Self.dots(picture) }
            guard barCover == path else { return }
            self.dots = dots.map { (path, $0) }
        }
    }

    @concurrent private static func dots(_ picture: CGImage) async -> [UInt8]? { Colours.dots(of: picture) }

    // MARK: What is on show

    public func toggleNow() {
        // What the bar brings up is under the screen after an update, so that makes way.
        if news.shut(), nowIsOpen { return }
        nowIsOpen ? closeNow() : openNow()
    }

    public func openSettings() {
        guard stage == .signedIn else { return }
        news.shut()
        Task { await backup.look() }
        guard !settings.isOpen else { return }
        closeNow()
        picks.close()
        #if os(iOS)
        Keyboard.endsTyping()
        #endif
        settings.open(.settings)
        queue.askAutoplay()
    }
    func toggleSettings() { settings.isOpen ? settings.shut() : openSettings() }

    public func openNow() { openNow(held: false) }

    /// Held: a finger pulls it up, and says where it is.
    func openNow(held: Bool) {
        if nowIsOpen, slides { if !held { sheet.rises() }; return }
        if slides { sheet.comes(held: held) }
        settings.shut()
        #if os(iOS)
        Keyboard.endsTyping()
        #endif
        nowIsOpen = true
        if wearsColours, let song = player.song { askSinger(song) }
        lyrics.isOnShow = true
        // With the words in the side place they move into the page, and the place is shut.
        if side == .lyrics { sideIsOpen = false }
        songs()
    }

    func closeNow() {
        guard nowIsOpen else { return }
        if slides { sheet.leaves { [weak self] in self?.shutNow() } } else { shutNow() }
    }

    /// Now playing comes up over the page, and a finger pulls it down: on an iPhone and an iPad. A Mac's takes the page's place.
    @ObservationIgnored var nowComesUp = {
        #if os(iOS)
        true
        #else
        false
        #endif
    }()
    private var slides: Bool { (isSmall || nowComesUp) && !moving.isCalm }

    /// A finger on Now playing, or on the song at the foot, which is this far from where it began.
    func pullNow(_ far: Double, of high: Double) {
        guard slides, high > 0 else { return }
        if !nowIsOpen { guard far < 0 else { return }; openNow(held: true) }
        if headIsAway { headIsAway = false }
        sheet.held(far / high)
    }

    /// The finger is lifted, and would have come this far with the speed it had. Without a small screen's motion it only opens or shuts.
    func letNowGo(_ far: Double, bound: Double, of high: Double) {
        guard slides else { return far > 60 ? closeNow() : far < -40 && !nowIsOpen ? openNow() : () }
        guard nowIsOpen, sheet.isHeld else { return }
        if sheet.staysDown(far, bound: bound, of: high) { closeNow() } else { sheet.rises() }
    }

    func shutNow() {
        guard nowIsOpen else { return }
        nowIsOpen = false
        headIsAway = false
        if side == .lyrics { besidePages = true }
        lyrics.isOnShow = wordsAreOnShow
    }

    func turnLook() {
        isDressed.toggle()
        songs()
    }

    func go(album id: String?) { if let id { library.goTo(.album(id)) } }
    func go(artist id: String?) { if let id { library.goTo(.artist(id)) } }

    /// How far a finger has pulled the page aside, on its way back to the one before.
    var pulledBack = 0.0
    /// One page back. From Now playing it leaves that.
    func back() {
        if searchIsTyped {
            // What was typed has no page yet: only the search is left.
            let isPage = resultsAreOn
            endSearch(clears: !isPage)
            guard isPage else { return }
        }
        nowIsOpen && !sheet.isLeaving ? closeNow() : settings.isOpen ? settings.shut() : library.back()
    }

    /// Somebody types in the search at the top, on an iPhone or an iPad. A Mac has no keyboard in the way, and leaves this alone.
    var searchIsTyped = false
    /// What was found is on show.
    var resultsAreOn: Bool { if !nowIsOpen, !settings.isOpen, case .search? = library.here?.place { true } else { false } }
    /// The keyboard goes. What was found stays on show; words that found nothing yet can go too.
    func endSearch(clears: Bool = false) {
        searchIsTyped = false
        #if os(iOS)
        Keyboard.endsTyping()
        #endif
        if clears { library.leaveSearch() }
    }
    var canGoBack: Bool { library.canGoBack || nowCovers || settings.isOpen }

    /// The cover whose light lies over the window, when it is an album's page that is on show.
    var litBy: (id: String, covers: [String])? {
        guard !nowCovers, !settings.isOpen, let page = library.here else { return nil }
        let (id, covers): (String, [String]) = switch page.content {
        case .album(let album): (album.id, Covers.forLight([album.cover]))
        case .artist(let artist): (artist.id, page.look?.lights(artist.albums) ?? Covers.forLight(artist.albums.map(\.cover)))
        case .person(let person): (person.id, Covers.forLight(person.albums.map(\.cover)))
        case .smart, .vibe, .chain: ("\(ObjectIdentifier(page))", Covers.forLight(page.songs.map(\.cover)))
        default: ("", [])
        }
        return covers.isEmpty ? nil : (id, covers)
    }
    /// The large cover that is to move: the song's on Now playing, or the album's on its page.
    var moves: MovingModel.Wish? {
        // Until its scene is made the video stays where it was.
        if room.isOpen, room.scene != nil { return room.album.map { .init(place: .room, of: $0, goes: player.shown.goes) } }
        if nowIsOpen { return player.song?.album_id.map { .init(place: .now, of: $0, goes: player.shown.goes) } }
        guard !settings.isOpen, case .album(let album)? = library.here?.content else { return nil }
        return .init(place: .page, of: album.id, goes: true)
    }
    /// The page with an artist to look at behind it, while it is on show.
    var staged: OpenPage? { nowCovers || settings.isOpen ? nil : library.here.flatMap { $0.hasStage ? $0 : nil } }
    /// On a small screen an artist's page has only two keys over it: back, and more.
    var artistOpen: (page: OpenPage, artist: ArtistPage)? {
        #if os(iOS)
        guard isSmall, !nowCovers, !settings.isOpen, let page = library.here, case .artist(let artist) = page.content else { return nil }
        return (page, artist)
        #else
        nil
        #endif
    }
    /// On colour the greys of the other pages can't be read, and the thin lines are lost.
    var isLit: Bool { wearsColours || litBy != nil }
    /// The same for the page. Where Now playing lies over it, that may wear colours that the page does not.
    var pageIsLit: Bool { isSmall || nowComesUp ? litBy != nil : isLit }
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
    var mapIsOn: Bool { !nowIsOpen && !settings.isOpen && library.here?.place == .orbits }
    /// It is drawn, also while Now playing still slides over it.
    var mapIsDrawn: Bool { !nowCovers && !settings.isOpen && library.here?.place == .orbits }
    /// Only the map is on show: no header, no bar and nothing beside it.
    var isBare: Bool { mapIsOn && map.isAlone }

    /// Whether a key of the side place is lit. On Now playing "lyrics" means that nothing stands beside them.
    func isOn(_ side: Side) -> Bool {
        nowIsOpen && side == .lyrics ? !sideIsOpen : sideIsOpen && self.side == side
    }

    /// The keys of the side place. On Now playing the credits are in the song's menu, the three dots (Joey, Dec 28).
    var sides: [Side] { Side.allCases.filter { $0 == .devices ? connect.isThere : $0 != .credits || !nowIsOpen } }
    /// Song credits in that menu: on show, or put away again.
    var creditsAreShown: Bool { isSmall ? smallSide == .credits : isOn(.credits) }
    var creditsWords: String { creditsAreShown ? "Close Song credits" : "Song credits" }
    func pressCredits() { isSmall ? pressSmall(.credits) : press(.credits) }
    /// The menu of the song on Now playing, on the Mac. The iPhone and the iPad have the system's (`SongMore`).
    func openNowMenu() {
        guard let song = player.song else { return }
        var rows: [PopMenu.Row] = []
        if let id = song.artist_id, !id.isEmpty { rows.append(.init("artists", "Go to the artist") { self.go(artist: id) }) }
        if let id = song.album_id, !id.isEmpty { rows.append(.init("albums", "Go to the album") { self.go(album: id) }) }
        if library.line.up { rows.append(.init("listAdd", "Add to playlist") { self.library.addToPlaylist([song]) }) }
        rows.append(.init("credits", creditsWords) { self.pressCredits() })
        menu.open(at: "now", for: "\"\(name(song.title, or: "No title"))\"", rows)
    }
    /// The player the bar stands for: this device's, or the one of a device that is controlled from here.
    var barPlayer: Player { connect.other == nil ? player : connect.remote }
    /// The cover of its song.
    var barSleeve: String? { connect.other == nil ? barCover : Covers.path(connect.remote.song?.cover) }
    /// What the key of the devices carries: the one that is controlled, or the speaker that was picked in Apple's list.
    var barPlace: String? {
        #if os(iOS)
        connect.other?.called ?? SoundRoute.shared.name
        #else
        connect.other?.called
        #endif
    }
    /// On an iPhone, and on an iPad held upright, Devices come up over what is on show.
    var devicesAreUp = false

    var sideWords: [Side: String] {
        func words(_ side: Side, _ rests: String) -> String { isOn(side) ? "Back to the queue" : rests }
        return [
            .lyrics: nowIsOpen ? (isOn(.lyrics) ? "Show the queue beside the lyrics" : "Lyrics with nothing beside them") : words(.lyrics, "Lyrics"),
            .credits: words(.credits, "Who made this song"), .yours: words(.yours, "You and this song"), .queue: "Queue",
            .devices: words(.devices, connect.other.map { "Devices. You control \($0.called)" } ?? "Devices"),
        ]
    }

    public func press(_ name: String) { if let side = Side(rawValue: name) { press(side) } }

    /// On a small screen one of them has the place of the cover, and a second press gives it back.
    func pressSmall(_ side: Side?) {
        smallSide = side == smallSide ? nil : side
        if let shown = smallSide { (self.side, sideIsOpen) = (shown, shown != .lyrics) }
        lyrics.isOnShow = wordsAreOnShow
        lyrics.follow(player.song, after: player.lineup)
        yours.draw(came: true)
    }

    func press(_ side: Side) {
        if side == .devices, isSmall || isUpright { return devicesAreUp.toggle() }
        if news.shut(), isOn(side) { return }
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
        lyrics.isOnShow = wordsAreOnShow
        lyrics.follow(player.song, after: player.lineup)
        yours.draw(came: true)
    }

    public func toggleMini() { mini.toggle() }

    /// The whole screen for the song that plays.
    func openRoom() { room.want(true, byHand: true) }

    /// An iPhone on its side, where the pages have no room: while music plays it shows the song across the room.
    private(set) var isLaid = false
    /// That was sent away while it lay there, or could not come. The pages stand upright until the iPhone does.
    private(set) var staysUpright = false
    @ObservationIgnored private var cameLying = false
    var hasScreen: Bool { watch.on != nil || room.isOver }
    /// Whether the picture may turn with the iPhone.
    var mayLie: Bool { hasScreen || (stage == .signedIn && player.shown.goes && player.song != nil && !staysUpright) }

    func lays(_ now: Bool) {
        guard now != isLaid else { return }
        isLaid = now
        if now {
            guard !hasScreen else { return }
            openRoom()
            (cameLying, staysUpright) = (room.wanted, !room.wanted)
        } else if cameLying {
            cameLying = false
            room.want(false)
        }
    }

    /// Nothing has the whole screen any more.
    func screenIsFree() { if isLaid { (staysUpright, cameLying) = (true, false) } }
    /// The iPhone itself is upright again.
    func stands() { if staysUpright { staysUpright = false } }

    /// All of the window is a video's, or the picture's across the room: what lies under it rests.
    var isCovered: Bool { watch.covers || room.isOpen }
    /// What floats over the page, by its name, and where in the window.
    @ObservationIgnored var floating: [String: CGRect] = [:]
    private func lies() {
        (moving.allIsCovered, map.isCovered) = (isCovered, isCovered || newsLies)
        lyrics.isOnShow = wordsAreOnShow
        songs()
    }
    /// The box with the new version and this one. Only the cross puts the note away, and Settings still has the key.
    func asksForUpdate() {
        guard updates.isReady || updates.mac != nil, !updates.isComing else { return }
        let new = updates.newest(isCanary: isCanary)
        let can = updates.mac?.puts ?? true
        #if os(iOS)
        let phone = UIDevice.current.userInterfaceIdiom == .pad ? "iPad" : "iPhone"
        #else
        let phone = "iPhone"
        #endif
        let words = !can ? "Connect this \(phone) to your Mac to get it." : updates.mac.map { "\($0.name) puts it on over Wi-Fi. ATLAS closes meanwhile, and what plays is paused." } ?? "ATLAS closes and opens again. Your song waits where it was."
        let number = (Bundle.main.object(forInfoDictionaryKey: "ATLASNumber") as? String).flatMap(Int.init)
        askedFor = new
        Task {
            guard await library.asks.ask(.update(Start.name == Start.canary ? "ATLAS Canary" : "ATLAS", new: new, here: updates.own(Start.version, isCanary: isCanary, commit: Start.commit, number: number), words: words, can: can)) == .yes else {
                // There is nothing to press: it was read, and is not said again. A newer one takes its place unread.
                if !can, askedFor == new, updates.newest(isCanary: isCanary) == new { updates.putsAway() }
                return
            }
            guard updates.mac != nil else { return updates.restart() }
            if player.shown.goes { await player.press("pause") }
            await updates.brings { [engine] mac in
                do throws(Because) {
                    let _: Json = try await engine.ask("connect_send", ["what": .object(["to": .text(mac), "do": .text("bring")])])
                    return nil
                } catch { return error.why }
            }
        }
    }
    @ObservationIgnored private var askedFor: String?
    /// A newer one got ready while the box is open: the box shows that one.
    private func asksAnew() {
        if case .update? = library.asks.now, updates.newest(isCanary: isCanary) != askedFor { asksForUpdate() }
    }

    /// The screen after an update is all over the page by now, so the map under it rests.
    @ObservationIgnored private var newsLies = false

    private func waitsForNews() {
        news.isInTheWay = { [weak self] in
            guard let self else { return true }
            #if os(macOS)
            let types = screen.window?.firstResponder is NSText
            #else
            let types = Keyboard.types
            #endif
            return types || watch.on != nil || library.asks.now != nil || isBare || room.isOver || menu.key != nil || picks.page != nil
        }
        news.mayOpen = { [weak self] in
            guard let self, stage == .signedIn, library.here?.isDrawn == true || mapIsOn, !player.shown.goes, !room.isNear, !news.isInTheWay(), queue.pull == nil, library.carry.held == nil else { return false }
            #if os(macOS)
            // Nobody would notice: nothing was pressed, typed or scrolled just now.
            let lasts = [CGEventType.leftMouseDown, .rightMouseDown, .keyDown, .scrollWheel].map { CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) }.min() ?? .infinity
            guard NSEvent.pressedMouseButtons == 0, lasts > 1.5, screen.window?.occlusionState.contains(.visible) == true else { return false }
            #else
            guard Date.now.timeIntervalSince(room.touched) > 1.5, !Sight.shared.isOut else { return false }
            #endif
            return true
        }
        news.plays = { [weak self] in self.map { $0.stage == .signedIn && $0.player.shown.goes } ?? false }
        news.barIsSeen = { [weak self] in
            guard let self, stage == .signedIn, !isBare, !room.isOver, watch.on == nil else { return false }
            #if os(macOS)
            return screen.window?.occlusionState.contains(.visible) == true
            #else
            return true
            #endif
        }
        news.barIsFree = { [weak player] in player?.said.words.isEmpty ?? true }
        news.under = { [weak self] in self.map { "\($0.library.here.map { "\(ObjectIdentifier($0))" } ?? "") \($0.settings.isOpen) \($0.nowIsOpen)" } ?? "" }
        news.turned = { [weak self] on in
            guard let self else { return }
            if !on {
                newsLies = false
                return lies()
            }
            Task {
                try? await Task.sleep(for: .milliseconds(700))
                guard news.isOpen else { return }
                newsLies = true
                lies()
            }
        }
        news.doneTyping = { [weak self] in
            #if os(macOS)
            if let window = self?.screen.window, window.firstResponder is NSText { window.makeFirstResponder(nil) }
            #else
            Keyboard.endsTyping()
            #endif
        }
        news.goes = { [weak self] in self?.shows($0) }
    }

    /// Where Show me goes.
    private func shows(_ place: String) {
        switch place {
        case "orbits": library.go(.orbits)
        case "explore": library.go(.explore)
        case "thisday": Task { await library.showThisDay() }
        case "albums": library.go(.albums("newest"))
        case "songs": library.go(.songs("title"))
        case "artists": library.go(.artists)
        case "playlists": library.go(.playlists)
        case "favorites": library.go(.favorites)
        case "history": library.go(.history())
        case "library": library.go(.library)
        case "wishlist", "inbox":
            if place == "wishlist" { library.trays.opensAt = .wanted }
            library.go(.inbox)
        case "now": if !nowIsOpen { openNow() }
        case "song":
            // A small screen has it in the place of the cover.
            if isSmall {
                if !nowIsOpen { openNow() }
                if smallSide != .yours { pressSmall(.yours) }
            } else if !isOn(.yours) { press(.yours) }
        case "settings": openSettings()
        default: break
        }
    }

    private var wordsAreOnShow: Bool { nowIsOpen || room.isOpen || (side == .lyrics && sideIsOpen) }

    /// Puts back what is in the hand: a song, a playlist or a folder. False when there is nothing.
    func letsGo() -> Bool {
        if library.handful.cancel() { return true }
        guard queue.pull != nil || library.pulls?.held != nil || library.carry.held != nil else { return false }
        if queue.pull != nil { queue.cancelPull() }
        library.pulls?.cancel()
        library.carry.cancel()
        return true
    }

    /// One of the keys of the keyboard that work anywhere. False when it is none.
    func shortcut(_ key: Shortcut) -> Bool {
        guard stage == .signedIn else { return false }
        // While something is asked, the page rests.
        if library.asks.now != nil {
            if key == .leave { library.asks.answer(nil) }
            return true
        }
        switch key {
        case .play: barPlayer.press("play")
        case .next: barPlayer.press("next")
        case .previous: barPlayer.press("previous")
        case .louder(let by): if connect.other == nil { player.turn(to: player.shown.volume.percent + by) }
        case .seek(let by): barPlayer.jump(to: barPlayer.at + by)
        case .love: if connect.other == nil { player.pressLove() }
        case .room: openRoom()
        case .back: back()
        case .refresh: settings.isOpen ? settings.askSound() : library.refresh()
        case .search:
            guard library.line.up else { return true }
            headIsAway = false
            guard isBare else {
                searches += 1
                return true
            }
            // While the map has all of the window there is no header: that comes back first, and then takes the keyboard.
            _ = map.press("Escape")
            Task {
                for _ in 0..<40 where isBare { try? await Task.sleep(for: .milliseconds(25)) }
                if !isBare { searches += 1 }
            }
        case .settings: openSettings()
        case .scroll(let by):
            // The keyboard is on a song of the queue: up and down move that song.
            if case .lines(let far) = by, queue.moveFocused(by: far < 0 ? -1 : 1) || library.pulls?.moveFocused(by: far < 0 ? -1 : 1) == true { return true }
            guard !nowIsOpen else { return false }
            scrolls = Scroll(number: (scrolls?.number ?? 0) + 1, by: by, high: pageIsHigh)
        case .undo:
            // Only where one sees it go back.
            return library.carry.held == nil && library.pulls?.held == nil && !mapIsOn && !nowIsOpen && !settings.isOpen ? library.undoMove() : false
        case .all: return showsPage && library.asks.now == nil && library.handful.takeAll()
        case .takeOut:
            guard showsPage, library.asks.now == nil, let out = handfulDoes.first(where: \.isRed) else { return false }
            out.act()
        case .leave:
            if letsGo() { return true }
            if showsPage, library.handful.isOn {
                library.handful.clear()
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
            if settings.isOpen {
                settings.typed.isEmpty ? settings.shut() : settings.type("")
                return true
            }
            guard nowIsOpen else { return false }
            closeNow()
        }
        return true
    }
}

enum Shortcut: Equatable, Sendable { case play, next, previous, louder(Double), seek(Double), love, room, leave, back, refresh, search, settings, undo, all, takeOut, scroll(AppModel.Scroll.By) }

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
            if let words, words.isUnfinished { Task { await askAgain(id, words, after: [.zero] + asksAgainAfter) } }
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
            switch state {
            case .failed(let why): engine.note("lyrics: could not be asked for. \(why)")
            case .here(let words):
                if let why = words.no_sound { engine.note("lyrics: how the lines sound could not be asked for. \(why)") }
                if let why = words.no_english { engine.note("lyrics: the English could not be asked for. \(why)") }
            default: break
            }
            if song == id { self.state = state }
            if case .here(let words) = state, words.isUnfinished { return await askAgain(id, words, after: asksAgainAfter) }
            guard case .failed = state else { return }
            // A failure is not kept: the next look asks again.
            try? await Task.sleep(for: .seconds(5))
            if kept[id] == state { kept[id] = nil; order.removeAll { $0 == id } }
        }
    }

    /// The English is made on the NAS, one song after the other, and it can be too busy to answer in time. A song that is still
    /// on is asked for a few times more, and any other when its turn comes.
    private func askAgain(_ id: String, _ words: Words, after: [Duration]) async {
        var had = words
        for waits in after {
            try? await Task.sleep(for: waits)
            guard song == id, kept[id] == .here(had) else { return }
            guard isOnShow, let now: Words = try? await engine.ask("lyrics", ["id": .text(id)]), kept[id] == .here(had) else { continue }
            (had, kept[id]) = (now, .here(now))
            if song == id, state != .here(now) { state = .here(now) }
            if !now.isUnfinished { return }
        }
    }
    @ObservationIgnored var asksAgainAfter: [Duration] = [.seconds(15), .seconds(30), .seconds(60), .seconds(60), .seconds(60)]
}
