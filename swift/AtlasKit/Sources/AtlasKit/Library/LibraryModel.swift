import Observation
import SwiftUI

/// One page, as it was drawn. It is kept for Back with all that is on it and where it was scrolled to.
@MainActor @Observable
final class OpenPage: Identifiable {
    /// How one got here: a page comes from that side on the iPhone and the iPad.
    enum Comes { case tab, deeper, back, stays }
    @ObservationIgnored var comes = Comes.tab
    /// Its parts came in once (`Arrives`).
    @ObservationIgnored var hasCome = false
    enum Content {
        case library(LibraryPage), albums([Album], next: Int?), songs([Song], next: Int?), artists([Letter])
        case album(AlbumPage), artist(ArtistPage), search(SearchPage), explore(ExplorePage), mix(ExplorePage), thisDay(ThisDayModel), favorites(FavoritesPage), lists(ListsPage), list(ListPage), imports(Imports), imported(ImportPage), smart(RuleEditor), vibe(Vibe), person(PersonPage), chain(Chain), history(History), tray(TrayPage), seek(SeekPage), review(ReviewPage), map
    }

    /// A page of two artists that are drawn learns who they are.
    var place: Place
    var title = ""
    var content: Content?
    var story: Story?
    /// What a search found in the lyrics. None until it is known.
    var lines: FoundLines?
    /// What an artist made that is not here, once it was asked for.
    var notHere: NotHere?
    @ObservationIgnored var asksWhatIsNotHere = false
    /// What an artist's page is dressed in, and what the name is written in. None until it is known.
    var look: Look?
    var face = NameFace.own
    var logo: CGImage?
    /// The looks of the artists on Favorites, each once it was near.
    var dressed: [String: Dressed] = [:]
    /// Who an artist is connected with, once it is known.
    var connected: [Connected] = []
    /// Their music videos, once they are known.
    var clips: [Clip] = []
    /// The songs of an artist that stand first on their page on the iPhone and the iPad, once they are known.
    var top: TopSongs?
    /// The two of the day, on Explore.
    var pair: Chain.Found?
    /// A look with all that has to be here before it is worn.
    struct Dressed { var look: Look?; var face = NameFace.own; var logo: CGImage?; var albums: [Album] = [] }
    /// How far the page is scrolled, for what lies behind an artist's and moves with it.
    var up = 0.0
    /// The marks that came with what is on show, one for each part of a long list.
    @ObservationIgnored var marks: [String] = []
    /// The sentence that says that nothing is there.
    @ObservationIgnored var empty = ""
    /// It is drawn, and what is on it is what its place names.
    @ObservationIgnored var isDrawn = false
    @ObservationIgnored var isStale = false
    /// Explore is for one day.
    @ObservationIgnored var day = ExplorePage.today()
    /// What was played on this day came after Explore was drawn: it stands at the end of it, where it pushes nothing away.
    var thisDayIsLast = false
    /// Show me led here: whoever wants to be shown it waits for it, so it may push the albums down.
    @ObservationIgnored var waitsForThisDay = false
    /// Where it stands on the page, for Show me.
    @ObservationIgnored var thisDayAt: ClosedRange<Double>?
    @ObservationIgnored var asks = 0
    var asksMore = false
    /// The places on the wishlist of all that was put there with one key, for its Undo.
    var gotAll: [String]?
    var imports: Imports? { if case .imports(let all) = content { all } else { nil } }
    @ObservationIgnored var scrolled = 0.0
    var scroll = ScrollPosition(edge: .top)

    init(_ place: Place) { self.place = place }

    /// A new page with what was on this one, from its top.
    func again() -> OpenPage {
        let next = OpenPage(place)
        (next.title, next.content, next.story, next.pair, next.dressed) = (title, content, story, pair, dressed)
        (next.marks, next.empty, next.isDrawn) = (marks, empty, true)
        return next
    }

    /// Somebody to look at: a picture or a video behind an artist's name.
    var hasStage: Bool { if case .artist = content { look?.still != nil || look?.video != nil } else { false } }

    /// Every song that is on it, for the marks of what is on this computer.
    var songs: [Song] {
        switch content {
        case .library(let page): page.songs.most
        case .songs(let songs, _): songs
        case .album(let page): page.tracks
        case .artist: top?.all.compactMap(\.song) ?? []
        case .mix(let page): page.mix
        case .thisDay(let model): model.allSongs
        case .favorites(let page): page.songs
        case .list(let page): page.tracks
        case .lists(let page): page.monthSongs ?? []
        case .smart(let editor): editor.songs
        case .vibe(let vibe): vibe.songs
        case .person(let page): page.songs
        case .chain(let chain): chain.songs
        case .history(let history): history.songs
        case .search(let page): page.songs + (lines.map { lines in lines.lists.flatMap { lines[$0]?.songs.map(\.song) ?? [] } } ?? [])
        default: []
        }
    }
}

/// The library: where one is, where one has been, and what is asked for. One page at a time is on show.
@MainActor @Observable
final class LibraryModel {
    @ObservationIgnored let engine: Engine
    @ObservationIgnored let player: Player
    @ObservationIgnored let covers: Covers
    @ObservationIgnored let fonts: OwnFonts
    /// Kept from one artist to the next.
    var order = ArtistPage.Order.newest
    /// Called when somebody goes somewhere, so that what lies over the library makes room.
    @ObservationIgnored var leads: () -> Void = {}
    /// Whether something lies over the pages.
    @ObservationIgnored var isCovered: () -> Bool = { false }

    /// Called when another page is on show, for what belongs to the one that was.
    @ObservationIgnored var moves: () -> Void = {}

    private(set) var here: OpenPage? { didSet { if here !== oldValue { moves() } } }
    private(set) var trail: [OpenPage] = []
    /// The page of each tab and of each long list, as it was last on show. It is on show again at once when one comes back to
    /// it, and what has changed since comes in after.
    @ObservationIgnored private var kept: [Place: OpenPage] = [:]
    private(set) var said: (words: String, wrong: Bool) = ("", false)
    /// What is in the search field.
    var typed = "" { didSet { if typed != oldValue { typing() } } }
    /// The artists of the last songs, as the engine wants them named.
    @ObservationIgnored private var singers: [String: (name: String, whose: Json)] = [:]
    @ObservationIgnored private var wait: Task<Void, Never>?

    var shows: Set<String> { didSet { UserDefaults.standard.set(shows.sorted(), forKey: "shows") } }
    /// AudioMuse's playlists are left out by the engine, so that the folders count right: this switch asks again.
    var showsAudiomuse: Bool {
        didSet {
            UserDefaults.standard.set(showsAudiomuse ? "shown" : "hidden", forKey: "audiomuse-playlists")
            listsChanged()
        }
    }
    var showsMonths: Bool {
        didSet {
            UserDefaults.standard.set(showsMonths ? "shown" : "hidden", forKey: "months")
            listsChanged()
        }
    }
    var showsMissing: Bool { didSet { UserDefaults.standard.set(showsMissing ? "shown" : "hidden", forKey: "absent-songs") } }
    var played = PlayedMost()
    /// What was typed for a vibe on Explore and not asked for yet, and when Atlas was told to get ready for one.
    var vibeTyped = ""
    @ObservationIgnored var warm: ContinuousClock.Instant?
    /// The song that was just put into this month's playlist: it comes in where it can be seen.
    var cameIn: String?
    /// How many playlists there are, for the tab beside.
    @ObservationIgnored private(set) var ownLists: Int?
    /// The box that asks something, and what is dragged.
    let asks = Asks()
    /// What waits, wherever the app is.
    let trays: TrayModel
    /// What was played on today's date in other years.
    let thisDay: ThisDayModel
    /// The mix of the day, for its cover on Playlists.
    var mixOfDay: ExplorePage?
    let carry = Carry()
    /// The songs that are picked on the page.
    let handful = Handful()
    /// How many pages somebody waits for.
    private var asked = 0
    var isAsking: Bool { asked > 0 }
    /// The playlists and folders that were moved since the app was opened, for the key that takes it back.
    @ObservationIgnored var moved: [Moved] = []
    @ObservationIgnored var takesBack = false
    /// The songs of the playlist that is on show, while they can be pulled.
    var pulls: Pulls?
    /// The playlist that a cover is chosen for.
    var coverFor: String?
    var showsPhotos: Bool {
        didSet {
            UserDefaults.standard.set(showsPhotos, forKey: "artist-photos")
            if showsPhotos { askPhotos() }
        }
    }
    private(set) var photos: [String: Photo] = [:]
    @ObservationIgnored private var photosAt: ContinuousClock.Instant?
    /// The key each song is in, by its id. Atlas knows them.
    private(set) var keys: [String: String] = [:]
    /// The songs that are on this computer.
    private(set) var saved: Set<String> = []
    /// Hearts that were pressed since a page was drawn, by the id of the song or the album.
    private(set) var loves: [String: Bool] = [:]
    private(set) var line = Line()
    @ObservationIgnored private var radioFor: String?

    init(engine: Engine, player: Player, covers: Covers) {
        (self.engine, self.player, self.covers) = (engine, player, covers)
        fonts = OwnFonts(engine: engine)
        trays = TrayModel(engine: engine)
        thisDay = ThisDayModel(engine: engine, player: player)
        shows = UserDefaults.standard.stringArray(forKey: "shows").map(Set.init) ?? Shows.atFirst
        showsAudiomuse = UserDefaults.standard.string(forKey: "audiomuse-playlists") != "hidden"
        showsMonths = UserDefaults.standard.string(forKey: "months") != "hidden"
        showsMissing = UserDefaults.standard.string(forKey: "absent-songs") != "hidden"
        showsPhotos = UserDefaults.standard.object(forKey: "artist-photos") as? Bool ?? true
        thisDay.isUp = { [weak self] in self?.line.up ?? false }
        thisDay.came = { [weak self] in
            guard let self, !noThisDay.isEmpty else { return }
            if said.words == noThisDay { say("") }
            noThisDay = ""
        }
        for turn in [Notification.Name.NSCalendarDayChanged, .NSSystemTimeZoneDidChange] {
            NotificationCenter.default.addObserver(forName: turn, object: nil, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.dayTurned() } }
        }
        player.follows.append { [weak self] player in
            guard let self, let song = player.song, let loved = song.loved, isLoved(song.id, song.loved) != loved else { return }
            loves[song.id] = loved
            lovesChanged()
        }
    }

    /// The day it is where the person is.
    var today: String { thisDay.today }
    /// What Show me said of a date with nothing. It goes when the card comes after all.
    @ObservationIgnored var noThisDay = ""
    @ObservationIgnored var turning: Task<Void, Never>?

    // MARK: Going

    var canGoBack: Bool { !trail.isEmpty }

    /// With `keep`, what is on show now is kept for Back. Going to what is on show already goes to its top and asks whether
    /// anything has changed.
    func go(_ place: Place, keep: Bool = true) {
        leads()
        if let here, here.isDrawn, here.place == place {
            #if os(iOS)
            withAnimation(UIAccessibility.isReduceMotionEnabled ? nil : .smooth(duration: 0.5)) { here.scroll.scrollTo(edge: .top) }
            #else
            here.scroll.scrollTo(edge: .top)
            #endif
            return refresh()
        }
        wait?.cancel()
        let was = keep ? keeps(place) : nil, next = was ?? OpenPage(place)
        // Another order or other words: what is on show stays until this one answers.
        if !keep, let here, here.place.isKin(place) { (next.content, next.title, next.lines) = (here.content, here.title, here.lines) }
        if case .search = place {} else {
            typed = ""
            #if os(iOS)
            // A finger on a result does not take the keyboard from the field.
            if keep { Keyboard.endsTyping() }
            #endif
        }
        if place == .explore { next.thisDayIsLast = !thisDay.opens() }
        if keep, let here, here.isDrawn { trail.append(here) }
        next.comes = !keep ? .stays : place.tab?.place == place ? .tab : .deeper
        here = next
        if was != nil { say(next.empty) }
        ask(next, again: was != nil)
    }

    private func keeps(_ place: Place) -> OpenPage? {
        guard let was = kept[place], was.content != nil, place != .explore || was.day == today else { return nil }
        if case .history(let past)? = was.content {
            // Only all of it, and as a page of its own: what is typed or pressed there changes the page that is there for Back too.
            guard let whole = past.whole() else { return nil }
            let next = was.again()
            next.content = .history(whole)
            return next
        }
        guard case .tray(let box)? = was.content else { return was.again() }
        // The Inbox keeps itself up to date. The one that is there for Back stays as it is.
        guard !trail.contains(where: { $0 === was }), was !== here else { return nil }
        box.fresh(at: trays.opensAt ?? (trays.waits > 0 ? .waiting : nil))
        return was.again()
    }

    /// Asks for the pages of the tabs that were not open yet, one after the other and without a word, so that the first press
    /// on a tab shows it at once too.
    func readies() async {
        for place in [Place.library, .playlists, .explore, .favorites, .inbox] where kept[place] == nil {
            guard line.up else { return }
            // Another tab of the Inbox than Waiting would count as looked at.
            if place == .inbox, trays.waits == 0 || trays.opensAt != nil { continue }
            let page = OpenPage(place)
            guard let made = try? await make(page, have: []), kept[place] == nil else { continue }
            (page.title, page.content, page.empty, page.marks, page.isDrawn) = (made.title, made.content, made.empty, made.marks.compactMap(\.self), true)
            kept[place] = page
        }
    }

    /// Called by the player: to an album or an artist, unless that is on show.
    func goTo(_ place: Place) {
        leads()
        if here?.isDrawn != true || here?.place != place { go(place) }
    }

    func back() {
        guard let was = trail.popLast() else { return }
        wait?.cancel()
        here?.asks += 1
        was.scroll = ScrollPosition(y: was.scrolled)
        was.comes = .back
        // Nobody sees the page now, so a card that came late goes to its own place.
        if was.place == .explore, thisDay.opens() { was.thisDayIsLast = false }
        here = was
        if case .search(let words) = was.place { typed = words } else { typed = "" }
        say(was.empty)
        markFiles()
        if was.isStale {
            was.isStale = false
            refresh()
        }
    }

    func say(_ words: String, wrong: Bool = false) { said = (words, wrong) }
    /// Said about something that was done on a page that has something on it. On a small screen that stands over the foot for
    /// a while: on the page it would push all of it down.
    var isNote: Bool { !said.words.isEmpty && here?.content != nil && said.words != here?.empty }

    /// Asks again for what is on show. When nothing has changed, nothing is drawn again.
    func refresh(anew: Bool = false) {
        guard let here else { return }
        if anew { here.marks = [] }
        ask(here, again: here.isDrawn)
    }

    /// The same, and back once what is on show is as it is now.
    func refreshed(quiet: Bool = false, anew: Bool = false) async {
        guard let here else { return }
        if anew { here.marks = [] }
        await ask(here, again: here.isDrawn, quiet: quiet).value
    }

    /// What is kept for Back is asked for again once it is on show.
    func stale(_ places: (Place) -> Bool) {
        changes += 1
        for was in trail where places(was.place) { was.isStale = true }
        kept = kept.filter { !places($0.key) }
        for place in [Place.library, .explore, .favorites, .playlists] where places(place) { copyIsOld.insert(place) }
    }

    /// What this device has of a page, for the first look at it since the start: it stands there at once, and Navidrome is asked
    /// behind it. Not after a change made here: that is not in the copy.
    private func atHand(_ page: OpenPage) async -> Made? {
        guard line.up, page.place.isAtHand, !copyIsOld.contains(page.place.tab?.place ?? page.place) else { return nil }
        let day = today
        let about: Json = switch page.place {
        case .explore: ["day": .text(day), "again": false, "have": nil, "saved": true]
        case .playlists, .folder: ["audiomuse": .yes(showsAudiomuse), "have": nil, "saved": true]
        default: ["have": nil, "saved": true]
        }
        let had: Made?
        switch page.place {
        case .library: had = (try? await engine.ask("library", about, as: Marked<LibraryPage>?.self)).flatMap { got in got?.page.map { made($0, got?.mark) } }
        case .explore:
            had = (try? await engine.ask("explore", about, as: Marked<ExplorePage>?.self)).flatMap { got in got?.page.map { Made(title: "Explore", content: .explore($0), marks: [got?.mark]) } }
            if had != nil { (page.thisDayIsLast, page.day) = (!page.waitsForThisDay && !thisDay.hasRoom, day) }
        case .favorites: had = (try? await engine.ask("favorites", about, as: Marked<FavoritesPage>?.self)).flatMap { got in got?.page.map { made($0, got?.mark) } }
        case .playlists, .folder:
            let got = try? await engine.ask("playlists", about, as: Marked<ListsPage>?.self)
            // Without its mark: the playlists are asked for whole, with the songs of the month.
            had = if let told = got?.page { try? await made(told, in: page.place, nil, saved: true) } else { nil }
        default: had = nil
        }
        // An empty copy says that nothing is there, which nobody knows yet.
        return had?.empty == "" ? had : nil
    }
    /// Tabs whose copy on this device is from before a change that was made here.
    @ObservationIgnored private var copyIsOld: Set<Place> = []
    /// How many changes were made here. An answer that was asked for before the last one may not know of it.
    @ObservationIgnored private var changes = 0

    private func made(_ told: LibraryPage, _ mark: String?) -> Made {
        let isEmpty = told.albums.newest.isEmpty && told.artists.often.isEmpty && told.songs.most.isEmpty
        return Made(content: .library(told), empty: isEmpty ? "Navidrome lists no music yet." : "", marks: [mark])
    }

    private func made(_ told: FavoritesPage, _ mark: String?) -> Made {
        Made(title: "Favorites", content: .favorites(told), empty: told.isEmpty ? "Nothing is loved yet. The heart on the player bar is for the song that plays. Albums and artists have one on their page." : "", marks: [mark])
    }

    /// The playlists, or what is in one folder of them.
    private func made(_ told: ListsPage, in place: Place, _ mark: String?, saved: Bool = false) async throws(Because) -> Made {
        var told = told, inside: String?
        if case .folder(let id) = place { inside = id }
        if let inside, !told.folders.contains(where: { $0.id == inside }) { throw Because(why: told.why ?? "That folder isn't there any more.") }
        if inside == nil {
            ownLists = told.lists.count
            if saved, showsMonths, let list = told.thisMonth, list.songs > 0 {
                // From this device too, or left out until Navidrome answers.
                told.monthSongs = (try? await engine.ask("playlist", ["id": .text(list.id), "have": nil, "saved": true], as: Marked<ListPage>?.self))??.page?.tracks
            } else if showsMonths { told.monthSongs = if let list = told.thisMonth, list.songs > 0 { try await engine.ask("playlist", ["id": .text(list.id), "have": nil], as: Marked<ListPage>.self).page?.tracks ?? [] } else { [] } }
        }
        let isEmpty = inside == nil ? told.lists.isEmpty && told.folders.isEmpty : !told.folders.contains { $0.parent == inside } && !told.lists.contains { $0.folder == inside }
        return Made(title: inside == nil ? "Playlists · \(told.lists.count)" : "Folder", content: .lists(told), empty: !isEmpty ? "" : inside == nil ? "There is no playlist yet." : "Nothing in this folder yet. Drag a playlist onto it, or make one here.", marks: [mark])
    }

    /// A switch has changed what the playlists show. They are asked for whole, now or once one comes back to them: by its mark
    /// the page would be the same. Any other page stays as it is.
    private func listsChanged() {
        let isOne = { (page: OpenPage) in [.playlists, .folder].contains(page.place.kind) }
        for was in trail where isOne(was) { (was.isStale, was.marks) = (true, []) }
        kept = kept.filter { !isOne($0.value) }
        if let here, isOne(here) { refresh(anew: true) }
    }

    /// Leaves a page whose thing is gone: back to where one came from, or to a place that is still there.
    func leave(_ gone: Place, for place: Place? = nil) {
        trail.removeAll { $0.place == gone }
        if let last = trail.last, place == nil || last.place == place { back() } else { go(place ?? .playlists, keep: false) }
    }

    /// The first page of the app, or all of it again after another sign-in.
    func open() {
        (trail, kept, moved) = ([], [:], [])
        thisDay.forget()
        mixOfDay = nil
        here = nil
        go(Self.home)
        askKeys()
        watchLine()
    }

    /// Where the app opens. A test may open elsewhere.
    static var home = Place.orbits
    /// Tells the map that it was asked for, and whether it was on show already.
    @ObservationIgnored var asksMap: (Bool) -> Void = { _ in }

    private struct Made {
        var title = "", content: OpenPage.Content, story: Story? = nil, lines: FoundLines? = nil, empty = "", marks: [String?] = []
    }

    @discardableResult
    private func ask(_ page: OpenPage, again: Bool = false, quiet: Bool = false) -> Task<Void, Never> {
        page.asks += 1
        // The map asks for its songs itself, and says itself how that goes.
        guard page.place != .orbits else {
            (page.isDrawn, page.content) = (true, .map)
            say("")
            asksMap(again)
            return Task {}
        }
        let mine = page.asks, before = changes
        var have = again ? page.marks : []
        if !quiet { asked += 1 }
        // Only on an empty page. Over one that is there the words would push all of it down, and let it jump back.
        if !quiet, page.content == nil { say(line.up ? page.place.waits : "Opening saved copy.") }
        return Task {
            defer { if !quiet { asked -= 1 } }
            var again = again
            if !again, page.content == nil, let had = await atHand(page) {
                guard mine == page.asks, page === here else { return }
                (page.title, page.content, page.empty, page.marks, page.isDrawn) = (had.title, had.content, "", had.marks.compactMap(\.self), true)
                if case .library = had.content, showsPhotos { askPhotos() }
                (again, have) = (true, page.marks)
                say("")
                markFiles()
            }
            do throws(Because) {
                let made = try await make(page, have: have)
                // Only the tab's own page is what the copy is of, not one playlist.
                if page.place.isAtHand, before == changes { copyIsOld.remove(page.place.tab?.place ?? page.place) }
                guard mine == page.asks else { return }
                guard page === here else {
                    // It is there for Back, as it was before this answer.
                    if made != nil { page.isStale = true }
                    return
                }
                page.isDrawn = true
                if made == nil, page.place.stays { kept[page.place] = page }
                guard let made else { return say(page.empty) }
                (page.title, page.content, page.empty, page.marks) = (made.title, made.content, made.empty, made.marks.compactMap(\.self))
                if made.story != nil { page.story = made.story }
                if case .search = page.place { page.lines = made.lines }
                if page.place.stays { kept[page.place] = page }
                say(made.empty)
                markFiles()
            } catch {
                if again { engine.note("page: asked again for \(page.place.kind), and it failed: \(error.why)") }
                guard mine == page.asks else { return }
                guard page === here else { return page.isStale = true }
                // What was left on show is not what was asked for now.
                if !again { (page.title, page.content) = ("", nil) }
                say(error.why, wrong: true)
            }
        }
    }

    /// What a place shows, or none when it is what is on show already.
    private func make(_ page: OpenPage, have: [String]) async throws(Because) -> Made? {
        let had: Json = have.first.map(Json.text) ?? .none
        switch page.place {
        case .library:
            if showsPhotos { askPhotos() }
            let got: Marked<LibraryPage> = try await engine.ask("library", ["have": had])
            return got.page.map { made($0, got.mark) }
        case .albums(let order):
            let got: Marked<AlbumsPage> = have.isEmpty ? try await engine.ask("albums", ["order": .text(order), "from": 0]) : try await engine.ask("albums_again", ["order": .text(order), "have": .list(have.map(Json.text))])
            guard let told = got.page else { return nil }
            return Made(title: "Albums", content: .albums(told.albums, next: told.next), empty: told.albums.isEmpty ? "Navidrome lists no albums." : "", marks: [got.mark])
        case .songs(let order):
            let got: Marked<SongsPage> = try await engine.ask("songs", ["order": .text(order), "from": 0, "have": had])
            guard let told = got.page else { return nil }
            let count = told.total ?? 0
            return Made(title: count > 0 ? "Songs · \(grouped(count))" : "Songs", content: .songs(told.songs, next: told.next), empty: told.songs.isEmpty ? "Navidrome lists no songs." : "", marks: [got.mark])
        case .artists:
            if showsPhotos { askPhotos() }
            let got: Marked<[Letter]> = try await engine.ask("artists", ["have": had])
            guard let told = got.page?.filter({ !$0.artists.isEmpty }) else { return nil }
            let count = told.reduce(0) { $0 + $1.artists.count }
            return Made(title: "Artists · \(count)", content: .artists(told), empty: count == 0 ? "Navidrome lists no artists." : "", marks: [got.mark])
        case .album(let id):
            let story = have.isEmpty ? Later<Story?>() : nil
            if let story {
                Task {
                    // One that can't be had leaves the page as it is.
                    let told = await engine.tried("album_story", ["id": .text(id)], as: Story?.self, or: "What there is to read about an album:")
                    if story.is(told ?? nil), let told { withAnimation(.timingCurve(0.2, 0.7, 0.2, 1, duration: 0.32)) { page.story = told } }
                }
            }
            let got: Marked<AlbumPage> = try await engine.ask("album", ["id": .text(id), "have": had])
            guard let told = got.page else { return nil }
            return Made(title: "Album", content: .album(told), story: await story?.within(.milliseconds(400)) ?? nil, empty: told.tracks.isEmpty ? "Navidrome lists no songs on this album." : "", marks: [got.mark])
        case .artist(let id):
            let got: Marked<ArtistPage> = try await engine.ask("artist", ["id": .text(id), "have": had])
            guard let artist = got.page else { return nil }
            let looked = Later<Dressed>(), told = Later<Story?>()
            Task {
                let look = await engine.tried("artist_look", artist.whose, as: Look?.self, or: "The look of an artist's page:")
                let dressed = await dressed(look ?? nil)
                if looked.is(dressed) { wear(dressed, on: page) }
            }
            Task {
                let story = await engine.tried("artist_story", ["name": .text(artist.name ?? ""), "albums": .list(artist.albums.map { .text($0.id) })], as: Story?.self, or: "What there is to read about \(artist.name ?? "an artist"):")
                if told.is(story ?? nil), let story { withAnimation(.timingCurve(0.2, 0.7, 0.2, 1, duration: 0.32)) { page.story = story } }
            }
            let watched = Later<[Clip]>()
            Task {
                guard let all = await engine.tried("artist_videos", ["id": .text(artist.id)], as: [Clip].self, or: "The music videos of an artist:") else { watched.is(page.clips); return }
                if watched.is(all), all != page.clips { withAnimation(.easeOut(duration: 0.5)) { page.clips = all } }
            }
            Task {
                // Without Atlas the page is as it was.
                guard let all = await engine.tried("connected", ["id": .text(artist.id), "name": .text(artist.name ?? ""), "albums": .list(artist.albums.map { .text($0.id) })], as: [Connected].self, or: "Who an artist is connected with:"), all != page.connected else { return }
                if showsPhotos { askPhotos() }
                withAnimation(.easeOut(duration: 0.5)) { page.connected = all }
            }
            // None can keep the page waiting for long.
            let until = ContinuousClock.now + .milliseconds(400)
            if let dressed = await looked.within(until - .now) { wear(dressed, on: page) }
            if let clips = await watched.within(until - .now), clips != page.clips { page.clips = clips }
            return Made(title: "Artist", content: .artist(artist), story: await told.within(until - .now) ?? nil, empty: artist.albums.isEmpty ? "Navidrome lists no albums for this artist." : "", marks: [got.mark])
        case .person(let id):
            let got: Marked<PersonPage> = try await engine.ask("person", ["id": .text(id), "have": had])
            guard let told = got.page else { return nil }
            return Made(title: "Credits", content: .person(told), empty: told.albums.isEmpty ? "None of their songs are in the library any more." : "", marks: [got.mark])
        case .explore, .mix:
            let day = today
            if page.place == .explore {
                Task {
                    await thisDay.ask()
                    if page === here { _ = await looksForListens() }
                }
            }
            let got: Marked<ExplorePage> = try await engine.ask("explore", ["day": .text(day), "again": false, "have": had])
            // On another day it gets its place anew.
            if page.place == .explore, page.content == nil || page.day != day { page.thisDayIsLast = !page.waitsForThisDay && !thisDay.hasRoom }
            page.day = day
            if page.place == .explore { askPair(for: page) }
            guard let told = got.page else { return nil }
            mixOfDay = told
            return page.place == .mix ? Made(title: "Daily mix", content: .mix(told), marks: [got.mark]) : Made(title: "Explore", content: .explore(told), marks: [got.mark])
        case .thisDay:
            let why = await thisDay.ask()
            guard why.isEmpty else { throw Because(why: why) }
            page.day = today
            Task {
                await thisDay.getSongs()
                if page === here { markFiles() }
            }
            Task { if page === here { _ = await looksForListens() } }
            return Made(title: "On this day", content: .thisDay(thisDay), empty: thisDay.isShown ? "" : "You played nothing on \(ThisDay.name(of: thisDay.clock())) in other years.")
        case .favorites, .loved:
            let got: Marked<FavoritesPage> = try await engine.ask("favorites", ["have": had])
            return got.page.map { made($0, got.mark) }
        case .playlists, .folder:
            if page.place == .playlists { Task { await madeForYou() } }
            let got: Marked<ListsPage> = try await engine.ask("playlists", ["audiomuse": .yes(showsAudiomuse), "have": had])
            guard let told = got.page else { return nil }
            return try await made(told, in: page.place, got.mark)
        case .playlist(let id):
            let got: Marked<ListPage> = try await engine.ask("playlist", ["id": .text(id), "have": had])
            guard let told = got.page else { return nil }
            return Made(title: "Playlist", content: .list(told), empty: !told.tracks.isEmpty || told.absent != nil ? "" : told.card.rules != nil ? "No song fits its rules right now." : "Nothing in it yet. Songs and albums have a key that adds them here.", marks: [got.mark])
        case .imports:
            let got: Marked<Imports.Page> = try await engine.ask("imports", ["have": had])
            guard let told = got.page else { return nil }
            let imports = page.imports ?? Imports()
            imports.take(told.lists)
            // One that is made by now is on the other tab.
            stale { [.playlists, .folder].contains($0.kind) }
            return Made(title: "Playlists", content: .imports(imports), marks: [got.mark])
        case .imported(let id):
            let told: ImportPage = try await engine.ask("imports_one", ["id": .text(id)])
            return Made(title: "Playlist from Apple Music", content: .imported(told), empty: told.songs.isEmpty ? "There is no song in it." : "")
        case .smart(let id, let folder):
            // The rules stay as they are. Only what could not be asked for is asked for now.
            if case .smart(let editor)? = page.content {
                if editor.waits { Task { await ask(editor) } }
                return nil
            }
            let told: OpenedRules = try await engine.ask("rules_open", ["id": id.map(Json.text) ?? .none])
            let editor = RuleEditor(told, folder: folder)
            if !editor.rules.isEmpty { changed(editor) }
            return Made(title: "Smart playlist", content: .smart(editor))
        case .vibe(let words):
            if case .vibe(let vibe)? = page.content {
                if vibe.waits { Task { await ask(vibe, more: vibe.adds) } }
                return nil
            }
            let vibe = Vibe(words: words)
            if !words.isEmpty { Task { await ask(vibe) } }
            return Made(title: "Talk a vibe", content: .vibe(vibe))
        case .chain(let id, let picks):
            if case .chain(let chain)? = page.content {
                if chain.waits { Task { await ask(chain) } }
                return nil
            }
            let chain = Chain(id, picks: picks)
            Task { await ask(chain) }
            return Made(title: Chain.name, content: .chain(chain))
        case .history(let words):
            Task { _ = await looksForListens() }
            if case .history(let history)? = page.content {
                Task { await ask(history) }
                return nil
            }
            let history = History(words: words)
            try await open(history)
            return Made(title: "History", content: .history(history))
        case .inbox:
            if case .tray(let box)? = page.content {
                if let tab = trays.opensAt { _ = box.open(tab) }
                trays.opensAt = nil
                for source in Set(box.tab.from) { Task { await box.ask(source, engine) } }
                return nil
            }
            // When something waits that comes first, and else the tab that was open last.
            let box = TrayPage(trays.opensAt ?? (trays.waits > 0 ? .waiting : UserDefaults.standard.string(forKey: "inbox-tab").flatMap(TrayPage.Tab.init) ?? .waiting), model: trays)
            trays.opensAt = nil
            for source in box.tab.from.dropFirst() { Task { await box.ask(source, engine) } }
            if let first = box.tab.from.first { await box.ask(first, engine) }
            return Made(content: .tray(box))
        case .soulseek(let id):
            if case .seek(let was)? = page.content {
                Task { await ask(was) }
                return nil
            }
            let got: Marked<SeekTold> = try await engine.ask("soulseek_found", ["id": .text(id)])
            guard let told = got.page else { return nil }
            return Made(title: "Inbox · Soulseek", content: .seek(SeekPage(told, mark: got.mark)))
        case .review(let key):
            if case .review(let was)? = page.content {
                Task { await ask(was) }
                return nil
            }
            let got: Marked<ReviewTold> = try await engine.ask("inbox_review", ["key": .text(key)])
            guard let told = got.page else { return nil }
            return Made(title: "Inbox", content: .review(ReviewPage(key, told, mark: got.mark)))
        case .search(let words):
            // The lyrics are Atlas's to look through. They are asked for at the same time.
            let until = ContinuousClock.now + .milliseconds(400), early = have.isEmpty ? askLines(words, for: page) : nil
            let got: Marked<SearchPage> = try await engine.ask("search", ["words": .text(words), "have": had])
            guard let told = got.page else { return nil }
            let lines = await (early ?? askLines(words, for: page)).within(early == nil ? .milliseconds(400) : until - .now)
            let none = told.artists.isEmpty && told.albums.isEmpty && told.songs.isEmpty && lines?.lists.isEmpty != false
            return Made(title: told.words.isEmpty ? "Search" : "Search · \(told.words)", content: .search(told), lines: lines, empty: !none ? "" : told.words.isEmpty ? "Type something to search for." : "Nothing found for \"\(told.words)\".", marks: [got.mark])
        case .orbits: return Made(content: .map)
        }
    }

    private typealias Dressed = OpenPage.Dressed

    private func dressed(_ look: Look?) async -> Dressed {
        let face = await fonts.face(of: look)
        var logo: CGImage?
        if let path = look?.logo?.path { logo = await covers.picture(path) }
        return Dressed(look: look, face: face, logo: logo)
    }

    private func wear(_ dressed: Dressed, on page: OpenPage) { (page.look, page.face, page.logo) = (dressed.look, dressed.face, dressed.logo) }

    /// Dresses a page again after something was picked for it, unless something else was by then.
    func dress(_ page: OpenPage, _ artist: ArtistPage, isLast: () -> Bool) async throws(Because) {
        let look: Look? = try await engine.ask("artist_look", artist.whose)
        let dressed = await dressed(look)
        guard isLast() else { return }
        wear(dressed, on: page)
        for was in trail where was.place == .favorites { was.isStale = true }
        for was in trail + [kept[.favorites]].compactMap(\.self) where was.place == .favorites { was.dressed[artist.id] = nil }
        // Their photo on the cards may be another now.
        guard !photos.isEmpty else { return }
        photosAt = nil
        askPhotos()
    }

    enum How { case play, shuffle, last }

    /// All the songs of an artist, in the order that is on show. They are asked for once a key is pressed: there can be a
    /// thousand.
    func play(_ artist: ArtistPage, _ how: How) {
        guard let page = here, !page.asksMore else { return }
        let albums = artist.kinds(order).flatMap(\.albums)
        let from = Lineup.From(kind: "artist", id: artist.id, name: artist.name, cover: albums.first?.cover)
        say("Getting the songs of \(name(artist.name)).")
        asksMore(page) { [self] () async throws(Because) in
            let songs = try await songs(of: albums)
            if page === here { say("") }
            guard !songs.isEmpty else { return }
            switch how {
            case .play: play(songs, at: 0, from: from)
            case .last: add(songs, next: false)
            case .shuffle: shuffle(songs, from: from)
            }
        }
    }

    /// Asks for more on a page, one thing at a time. A refusal is said there.
    private func asksMore(_ page: OpenPage, _ act: @escaping () async throws(Because) -> Void) {
        page.asksMore = true
        Task {
            defer { page.asksMore = false }
            do throws(Because) { try await act() } catch { if page === here { say(error.why, wrong: true) } }
        }
    }

    /// From a song picked by chance on, and the rest in any order.
    func shuffle(_ songs: [Song], from: Lineup.From) {
        guard !songs.isEmpty else { return }
        play(songs, at: Int.random(in: songs.indices), from: from) { [player] in _ = await player.ask("player_shuffle", ["on": true]) }
    }

    /// Makes another mix for today, and shows it.
    func anotherMix() {
        guard let page = here, !page.asksMore else { return }
        say("Making another mix.")
        asksMore(page) { [self] () async throws(Because) in
            let got: Marked<ExplorePage> = try await engine.ask("explore", ["day": .text(today), "again": true, "have": nil])
            if let told = got.page { mixOfDay = told }
            // Explore may lie under the mix's own page. It shows the new mix when it comes back.
            for was in trail where [.explore, .mix].contains(was.place) { was.isStale = true }
            if page === here { refresh() } else { page.isStale = true }
        }
    }

    /// What an artist on Favorites is dressed in. One that can't be had leaves the name as it is.
    func dressLoved(_ artist: Artist, on page: OpenPage) async {
        guard page.dressed[artist.id] == nil else { return }
        let got = try? await engine.ask("artist", ["id": .text(artist.id), "have": nil], as: Marked<ArtistPage>.self)
        guard let told = got?.page, !Task.isCancelled else { return }
        let look = await engine.tried("artist_look", told.whose, as: Look?.self, or: "favorites: the look of \(artist.name ?? "an artist"):")
        var dressed = await dressed(look ?? nil)
        dressed.albums = told.albums
        if !Task.isCancelled { page.dressed[artist.id] = dressed }
    }

    /// Who the artist of a song is and what their page is dressed in, for Now playing and across the room. A pick may have been
    /// made since the last time, so the look is asked for each time.
    func look(of song: Song) async -> (name: String, dressed: OpenPage.Dressed)? {
        guard let id = song.artist_id else { return nil }
        if singers[id] == nil {
            if singers.count > 30 { singers.removeAll() }
            singers[id] = (try? await engine.ask("artist", ["id": .text(id), "have": nil], as: Marked<ArtistPage>.self))?.page.map { ($0.name ?? "", $0.whose) }
        }
        let who = singers[id] ?? (song.artist ?? "", ["id": .text(id), "name": .text(song.artist ?? ""), "albums": .list(song.album_id.map { [.text($0)] } ?? [])])
        let look = await engine.tried("artist_look", who.whose, as: Look?.self, or: "The look of an artist's page:")
        return (who.name, await dressed(look ?? nil))
    }

    /// Something is loved now, or not any more. The page of what is loved is asked for again, now or once it is back.
    private func lovesChanged() {
        for was in trail where [.favorites, .loved].contains(was.place) { was.isStale = true }
        if let here, [.favorites, .loved].contains(here.place), here.isDrawn { ask(here, again: true, quiet: true) }
    }

    /// Album by album, a few asked for at a time.
    func songs(of albums: [Album]) async throws(Because) -> [Song] {
        var songs: [Song] = []
        for at in stride(from: 0, to: albums.count, by: 6) {
            let asked = albums[at..<min(at + 6, albums.count)].map { album in Task { () -> Result<Marked<AlbumPage>, Because> in
                do throws(Because) { return .success(try await engine.ask("album", ["id": .text(album.id), "have": nil])) } catch { return .failure(error) }
            } }
            for one in asked { songs += try await one.value.get().page?.songs ?? [] }
        }
        return songs
    }

    func love(artist id: String, _ told: Bool?) { love("artist", id, told) }

    /// Looks through the lyrics. When that takes longer than the rest can wait, it comes in behind it.
    private func askLines(_ words: String, for page: OpenPage) -> Later<FoundLines> {
        let mine = page.asks, later = Later<FoundLines>()
        Task {
            var found = FoundLines()
            do throws(Because) { found = try await engine.ask("search_lines", ["words": .text(words), "all": nil]) } catch { found.why = error.why }
            if !found.why.isEmpty { engine.note("lyrics: \(found.why)") }
            guard later.is(found), mine == page.asks else { return }
            page.lines = found
            guard !found.lists.isEmpty else { return }
            page.empty = ""
            guard page === here else { return }
            if said.words.hasPrefix("Nothing found") { say("") }
            markFiles()
        }
        return later
    }

    /// Every song of one of the two lists. The other one stays as it is.
    func allLines(_ which: FoundLines.Which) {
        guard let page = here, let few = page.lines, !page.asksMore else { return }
        let mine = page.asks
        asksMore(page) { [self] () async throws(Because) in
            let all: FoundLines = try await engine.ask("search_lines", ["words": .text(few.words), "all": .text(which.rawValue)])
            guard mine == page.asks, let list = all[which], !list.songs.isEmpty else { return }
            page.lines?[which] = list
            markFiles()
        }
    }

    /// Plays a song from a moment before the line that was found. What was lined up stays.
    func hear(_ one: FoundLines.One) {
        Task { _ = await player.ask("queue_hear", ["song": .of(one.song), "seconds": .number(one.from ?? 0)]) }
    }

    /// Goes to the Inbox with this tab open.
    func openInbox(_ tab: TrayPage.Tab) {
        trays.opensAt = tab
        go(.inbox)
    }

    /// The next part of a long list. A refusal is said above it, and More can be pressed again.
    func more() {
        guard let page = here, page.isDrawn, !page.asksMore else { return }
        let mine = page.asks
        asksMore(page) { [self] () async throws(Because) in
            switch (page.place, page.content) {
            case (.albums(let order), .albums(_, let next?)):
                let got: Marked<AlbumsPage> = try await engine.ask("albums", ["order": .text(order), "from": .number(Double(next))])
                guard mine == page.asks, case .albums(let had, _) = page.content, let told = got.page else { return }
                page.content = .albums(had + told.albums, next: told.next)
                if let mark = got.mark { page.marks.append(mark) }
            case (.songs(let order), .songs(_, let next?)):
                let got: Marked<SongsPage> = try await engine.ask("songs", ["order": .text(order), "from": .number(Double(next)), "have": nil])
                guard mine == page.asks, case .songs(let had, _) = page.content, let told = got.page else { return }
                page.content = .songs(had + told.songs, next: told.next)
            default: return
            }
            if page === here { say("") }
            markFiles()
        }
    }

    // MARK: Searching

    /// Typing searches too, once no key has been pressed for a moment.
    private func typing() {
        wait?.cancel()
        wait = Task {
            try? await Task.sleep(for: .milliseconds(400))
            if !Task.isCancelled { search(again: false) }
        }
    }

    /// Nothing is searched for any more.
    func leaveSearch() {
        typed = ""
        wait?.cancel()
    }

    /// The first search can be gone back from. One typed after another takes its place.
    func search(again: Bool) {
        wait?.cancel()
        guard line.up else { return }
        let words = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return }
        if case .search(let shown)? = here?.place {
            if shown != words { go(.search(words), keep: false) } else if again {
                leads()
                refresh()
            }
        } else { go(.search(words)) }
    }

    // MARK: Songs

    /// Lines these songs up in the queue's place and starts at one of them.
    func play(_ songs: [Song], at: Int, from: Lineup.From? = nil, then: @escaping () async -> Void = {}) {
        Task {
            guard !line.up else {
                if await player.play(songs, at: at, from: from) { await then() }
                return
            }
            let wanted = songs[at].id, here = await savedSongs(songs)
            guard let at = here.firstIndex(where: { $0.id == wanted }) ?? (here.isEmpty ? nil : 0) else { return }
            if await player.play(here, at: at, from: from) { await then() }
        }
    }

    /// Song Radio: the song plays, or plays on, and songs like it take the place of what was lined up. One at a time.
    func radio(_ song: Song) {
        guard line.up, radioFor == nil else { return }
        radioFor = song.id
        let from = Lineup.From(kind: "radio", id: song.id, name: "\(name(song.title, or: "No title")) radio", cover: song.cover)
        Task {
            await player.ask("song_radio", ["id": .text(song.id), "from": .of(from)])
            radioFor = nil
        }
    }

    /// Right after the current song, or at the end.
    func add(_ songs: [Song], next: Bool) { Task { await adds(saying: songs, next: next) } }
    @discardableResult func adds(saying songs: [Song], next: Bool) async -> Bool {
        let some = await added(songs, next: next), all = plural(songs.count, "song", "songs")
        guard some > 0 else { return false }
        say("\(some < songs.count ? "\(some) of \(all)" : all) added to the queue\(next ? ", to play next" : "").\(some < songs.count ? " The others need a connection." : "")")
        return true
    }

    /// The same for a row that was pulled aside. One sign and two words over the foot say it, for a moment.
    func queues(_ song: Song, next: Bool) {
        Task { if await adds([song], next: next) { queued = Queued(sign: next ? "playNext" : "playLast", words: next ? "Playing next" : "Playing last") } }
    }
    struct Queued: Equatable { let id = UUID(); var sign: String; var words: String }
    var queued: Queued?

    /// The same, and whether they were.
    func adds(_ songs: [Song], next: Bool) async -> Bool { await added(songs, next: next) > 0 }
    /// How many went in. Without a line only those on this device do.
    private func added(_ songs: [Song], next: Bool) async -> Int {
        let songs = line.up ? songs : await savedSongs(songs)
        guard !songs.isEmpty, await player.ask("queue_add", ["songs": .of(songs), "next": .yes(next)]) else { return 0 }
        return songs.count
    }

    private func savedSongs(_ songs: [Song]) async -> [Song] {
        let ids: [String] = (try? await engine.ask("available", ["ids": .list(songs.map { .text($0.id) })])) ?? []
        saved.formUnion(ids)
        let here = songs.filter { ids.contains($0.id) }
        if here.isEmpty { say("These songs need a connection.") }
        return here
    }

    func isLoved(_ id: String, _ told: Bool?) -> Bool { loves[id] ?? told ?? false }

    func love(_ song: Song) {
        guard line.up else { return }
        if player.song?.id == song.id { return player.pressLove() }
        let on = !isLoved(song.id, song.loved)
        Task {
            do throws(Because) {
                player.took(try await engine.ask("love_song", ["id": .text(song.id), "on": .yes(on)]))
                loves[song.id] = on
                engine.note("love: \"\(song.title ?? "")\" is \(on ? "loved now" : "not loved any more"). Navidrome was told")
                lovesChanged()
            } catch { say(error.why, wrong: true) }
        }
    }

    func love(album id: String, _ told: Bool?) { love("album", id, told) }

    private func love(_ kind: String, _ id: String, _ told: Bool?) {
        let on = !isLoved(id, told)
        Task {
            do throws(Because) {
                let _: Json = try await engine.ask("love_mark", ["kind": .text(kind), "id": .text(id), "on": .yes(on)])
                loves[id] = on
                lovesChanged()
            } catch { say(error.why, wrong: true) }
        }
    }

    // MARK: What is known besides

    /// The songs at the side that are not in the queue.
    @ObservationIgnored var besides: () -> [String] = { [] }
    /// Has Atlas look for what was listened to since.
    @ObservationIgnored var looksForListens: () async -> Bool = { false }
    /// The connection is back.
    @ObservationIgnored var returned: () -> Void = {}

    /// Which songs on show, in the queue too, are on this computer.
    func markFiles() {
        let ids = Set((here?.songs ?? []).map(\.id) + player.lineup.songs.map(\.id) + besides())
        guard !ids.isEmpty else { return }
        Task {
            guard let told: [String] = await engine.tried("available", ["ids": .list(ids.sorted().map(Json.text))], or: "Could not check saved songs.") else { return }
            let now = saved.subtracting(ids).union(told)
            if now != saved { saved = now }
        }
    }

    private func askKeys() {
        Task {
            guard let told: [String: String] = await engine.tried("song_keys", or: "keys of songs: none.") else { return }
            keys = told
            engine.note("keys of songs: \(told.count) from Atlas")
        }
    }

    /// Who has which photo is good for ten minutes.
    func askPhotos() {
        let now = ContinuousClock.now
        if let photosAt, now - photosAt < .seconds(600) { return }
        photosAt = now
        Task {
            do throws(Because) { photos = try await engine.ask("artist_photos") } catch {
                photosAt = nil
                engine.note("artists: the photos could not be asked for. \(error.why)")
            }
        }
    }

    @ObservationIgnored private var lines: Task<Void, Never>?
    /// Asks every two seconds how the line to Navidrome stands, and every ten which songs came in while one plays.
    private func watchLine() {
        lines?.cancel()
        lines = Task { [weak self] in
            var turn = 0
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(2))
                guard let self, let told: Line = try? await engine.ask("line") else { continue }
                let returned = !line.up && told.up, changed = line.up != told.up
                if changed { engine.note(told.up ? "line: connected again, after \(clock(line.seconds ?? 0))" : "line: NO CONNECTION. \(told.why ?? "")") }
                if line != told { line = told }
                turn += 1
                if told.up {
                    covers.isUp(again: returned)
                    await trays.count()
                    await trays.lookForNews()
                }
                if changed || (turn % 5 == 0 && told.up && player.shown.goes) { markFiles() }
                if returned {
                    comesBack()
                    self.returned()
                }
            }
        }
    }

    private func comesBack() {
        for page in trail { page.isStale = true }
        askKeys()
        refresh(anew: true)
    }
}

/// Something that is waited for, but not for ever.
@MainActor
final class Later<Value: Sendable> {
    private var value: Value?
    private(set) var isLate = false
    /// Tells whether it came too late.
    @discardableResult func `is`(_ value: Value) -> Bool {
        self.value = value
        return isLate
    }
    func within(_ time: Duration) async -> Value? {
        let until = ContinuousClock.now + time
        while value == nil, ContinuousClock.now < until { try? await Task.sleep(for: .milliseconds(10)) }
        isLate = value == nil
        return value
    }
}

func plural(_ count: Int, _ one: String, _ many: String) -> String { "\(count) \(count == 1 ? one : many)" }

/// 12,345.
func grouped(_ count: Int) -> String { count.formatted(.number.grouping(.automatic).locale(Locale(identifier: "en_US"))) }
