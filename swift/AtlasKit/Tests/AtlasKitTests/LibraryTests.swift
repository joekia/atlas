import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// Going about in the library, as `docs/swift/screens.md` has it.
@MainActor @Suite(.serialized)
struct LibraryTests {
    let server = try! Server()
    let bench = Bench()

    private func library() async throws -> LibraryModel {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        try await until("the library") { app.library.here?.isDrawn == true }
        return app.library
    }

    private func go(_ library: LibraryModel, _ place: Place) async throws {
        library.go(place)
        try await until("\(place)") { library.here?.place == place && library.here?.isDrawn == true }
    }

    @Test func backIsWhereOneWas() async throws {
        let library = try await library()
        #expect(!library.canGoBack)
        try await go(library, .albums("newest"))
        library.here?.scrolled = 640
        try await go(library, .album("al-1"))
        library.back()
        #expect(library.here?.place == .albums("newest"))
        #expect(library.here?.isDrawn == true, "It is there at once, and is not asked for again.")
        library.back()
        #expect(library.here?.place == .library)
        #expect(!library.canGoBack)
    }

    /// A tab that was open once is on show with the press, and asked for again behind it. One that a change made old is not.
    @Test func aTabIsThereWithThePress() async throws {
        let library = try await library()
        try await go(library, .playlists)
        try await go(library, .favorites)
        library.go(.playlists)
        guard case .lists(let told)? = library.here?.content else { throw Because(why: "it is not there") }
        #expect(library.here?.isDrawn == true && !told.lists.isEmpty && library.said.words.isEmpty && library.trail.count == 3)
        await library.refreshed()
        #expect(library.here?.content != nil && library.said.words.isEmpty)
        try await go(library, .library)
        library.stale { $0 == .playlists }
        library.go(.playlists)
        #expect(library.here?.content == nil)
        try await until("the playlists") { library.here?.content != nil }
        // The press on a tab that is still being asked for goes nowhere twice, and Back is where one was.
        library.back()
        #expect(library.here?.place == .library && library.here?.isDrawn == true)
    }

    /// Opened again, the tabs show what this device has of them at once, while the server still thinks. After a change made here
    /// that copy is old, and the page waits for the server.
    @Test func aTabOpensFromWhatIsKept() async throws {
        let slow = try Server(waits: 1500), places = [Place.favorites, .explore, .playlists]
        #expect(try await bench.signIn(slow).signed_in)
        let once = AppModel(engine: bench.engine)
        await once.start()
        for place in places { try await go(once.library, place) }
        let app = AppModel(engine: bench.engine), again = app.library
        await app.start()
        for place in places {
            again.go(place)
            let ends = ContinuousClock.now + .milliseconds(1200)
            while again.here?.content == nil, .now < ends { try await Task.sleep(for: .milliseconds(10)) }
            #expect(again.here?.place == place && again.here?.content != nil, "\(place) waited for the server")
        }
        // Left before the server answered: with Back it is asked for again, as what it shows may be old.
        #expect(again.here?.place == .playlists)
        let was = again.here
        again.go(.albums("newest"))
        try await until("the answer that nobody saw") { was?.isStale == true }
        again.back()
        #expect(again.here === was && was?.isStale == false && again.isAsking)
        // One playlist that was asked for again says nothing about the copy of all of them.
        again.stale { $0 == .playlists }
        try await go(again, .playlist("p-1"))
        again.go(.playlists)
        try await Task.sleep(for: .milliseconds(500))
        #expect(again.here?.content == nil)
    }

    /// While a page takes long, a light runs under the tabs. It goes with the answer.
    @Test func aLightRunsWhileAPageTakesLong() async throws {
        let slow = try Server(waits: 700)
        #expect(try await bench.signIn(slow).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        try await until("the first page", within: 20) { app.library.here?.isDrawn == true && !app.library.isAsking }
        app.library.go(.albums("name"))
        #expect(app.library.isAsking)
        try await Task.sleep(for: .milliseconds(620))
        #expect(app.library.isAsking)
        try stage.keep("asking")
        try await until("the page") { app.library.here?.content != nil }
        #expect(!app.library.isAsking)
        try await Task.sleep(for: .milliseconds(400))
        try stage.keep("asked")
    }

    /// Lyrics that were opened before their English was made get it while the song goes on, in the same place.
    @Test func theEnglishComesLater() async throws {
        let slow = try Server(englishWaits: 2)
        #expect(try await bench.signIn(slow).signed_in)
        let app = AppModel(engine: bench.engine), song = try await bench.song("s-5")
        await app.start()
        app.lyrics.asksAgainAfter = [.milliseconds(300), .milliseconds(300), .milliseconds(300)]
        app.openNow()
        #expect(await app.player.play([song], at: 0))
        try await until("the words") { app.lyrics.words?.lines.isEmpty == false }
        let first = try #require(app.lyrics.words)
        #expect(first.isUnfinished && first.english == nil && first.sound == true)
        try await until("the English") { app.lyrics.words?.english == true }
        let then = try #require(app.lyrics.words)
        #expect(!then.isUnfinished && then.lines.map(\.text) == first.lines.map(\.text) && then.lines.map(\.at) == first.lines.map(\.at))
    }

    /// The band of Favorites opens all of its songs as a list, which plays from where it is pressed.
    @Test func favoritesOpenAsAList() async throws {
        let library = try await library()
        try await go(library, .favorites)
        try await go(library, .loved)
        guard case .favorites(let told)? = library.here?.content else { throw Because(why: "no favorites") }
        #expect(Place.loved.tab == .favorites && !told.songs.isEmpty && told.lights.count <= 8 && told.facts.hasSuffix("every song you love"))
        library.back()
        #expect(library.here?.place == .favorites)
    }

    /// On the iPhone and the iPad a song is pulled aside: right for the queue, left for its heart.
    @Test func aRowIsPulledFarEnoughOrNotAtAll() {
        #expect(Swipe(far: 0).does == nil && Swipe(far: 30).does == .keys && Swipe(far: -30).does == .love)
        #expect(!Swipe(far: Swipe.far(55)).isEnough && Swipe(far: Swipe.far(56)).isEnough && !Swipe(far: Swipe.far(-71)).isEnough && Swipe(far: Swipe.far(-80)).isEnough)
        #expect(Swipe(far: Swipe.rests).does == .keys && Swipe(far: Swipe.far(235)).does == .keys && Swipe(far: Swipe.far(236)).does == .next)
        #expect(Swipe.far(40) == 40 && Swipe.far(600) < 277 && Swipe.far(-400) > -112)
        #expect(Swipe.isMeant(CGPoint(x: 300, y: 60), from: 200, in: 400) && !Swipe.isMeant(CGPoint(x: 300, y: 280), from: 200, in: 400))
        #expect(!Swipe.isMeant(CGPoint(x: 300, y: 0), from: 8, in: 400), "The edge is iOS's.")
    }

    /// The app asks for its tabs ahead, so that the first press shows them at once too.
    @Test func theTabsAreReadyBeforeTheyArePressed() async throws {
        let library = try await library()
        await library.readies()
        #expect(library.here?.place == .library && library.trail.isEmpty)
        for place in [Place.explore, .playlists, .favorites] {
            library.go(place)
            #expect(library.here?.place == place && library.here?.content != nil)
        }
    }

    /// In the window itself: the list is scrolled, an album opened, and Back shows the same rows again.
    @Test func backShowsTheSameRows() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        try await until("the library") { app.library.here?.isDrawn == true }
        try await go(app.library, .albums("name"))
        try await Task.sleep(for: .milliseconds(400))
        func box() throws -> NSScrollView { try #require(boxes(stage.window.contentView).max { $0.frame.height * $0.frame.width < $1.frame.height * $1.frame.width }) }
        app.library.here?.scroll.scrollTo(y: 640)
        try await until("the scrolling") { app.library.here.map { abs($0.scrolled - 640) < 1 } ?? false }
        try await go(app.library, .album("al-1"))
        try await Task.sleep(for: .milliseconds(400))
        let first = try box().contentView.bounds.minY
        #expect(abs(first) < 1, "An album begins at its top.")
        app.library.back()
        try await Task.sleep(for: .milliseconds(600))
        let top = try box().contentView.bounds.minY
        #expect(abs(top - 640) < 1, "\(top)")
    }

    private func boxes(_ view: NSView?) -> [NSScrollView] {
        guard let view else { return [] }
        return ((view as? NSScrollView).map { [$0] } ?? []) + view.subviews.flatMap(boxes)
    }

    /// Where one is already is not kept for Back.
    @Test func theSamePlaceAgainIsNoStep() async throws {
        let library = try await library()
        try await go(library, .artists)
        library.go(.artists)
        #expect(library.trail.count == 1)
    }

    @Test func aListGoesOnToItsEnd() async throws {
        let library = try await library()
        try await go(library, .albums("name"))
        func albums() -> (count: Int, next: Int?) { if case .albums(let all, let next)? = library.here?.content { (all.count, next.map { Int($0) }) } else { (0, nil) } }
        while albums().next != nil {
            let had = albums().count
            library.more()
            try await until("more albums") { albums().count > had }
        }
        #expect(albums().count == 73)
    }

    /// What is typed is looked for by itself, and one search after another is one step back.
    @Test func typingSearches() async throws {
        let library = try await library()
        library.typed = "harb"
        try await until("the first search") { library.here?.place == .search("harb") && library.here?.isDrawn == true }
        library.typed = "harbour"
        try await until("the second search") { library.here?.place == .search("harbour") && library.here?.isDrawn == true }
        guard case .search(let found)? = library.here?.content else { Issue.record("no search on show"); return }
        #expect(found.albums.count == 5)
        #expect(library.trail.map(\.place) == [.library])
        library.back()
        #expect(library.typed.isEmpty)
        try await Task.sleep(for: .milliseconds(600))
        #expect(library.here?.place == .library, "Back does not search again.")
    }

    /// The words over a page would push it down.
    @Test func askingAgainSaysNothing() async throws {
        let library = try await library()
        library.go(.songs("title"))
        #expect(library.said.words == "Asking Navidrome.", "The page is empty still.")
        try await until("the songs") { library.here?.isDrawn == true }
        library.refresh()
        #expect(library.said.words.isEmpty)
        library.go(.songs("title"))
        #expect(library.said.words.isEmpty)
        // Another order leaves the page there until it comes.
        library.go(.songs("plays"), keep: false)
        #expect(library.said.words.isEmpty && library.here?.content != nil)
    }

    /// While the app is being tried, a heart changes nothing: not on the server, and not on the screen.
    @Test func aHeartIsRefusedWhileTrying() async throws {
        let library = try await library()
        try await go(library, .album("al-1"))
        let song = try #require(library.here?.songs.first), was = library.isLoved(song.id, song.loved)
        library.love(song)
        try await until("the refusal") { library.said.wrong }
        #expect(library.said.words.contains("changes nothing in your library"))
        #expect(library.isLoved(song.id, song.loved) == was)
    }

    // MARK: What a search finds in the lyrics

    @Test func songsAreFoundByALineOfTheirWords() async throws {
        let library = try await library()
        try await go(library, .search("the water"))
        let found = try #require(library.here?.lines?.sung)
        #expect(found.songs.count == 6 && found.more && found.total > 6)
        let first = found.songs[0]
        #expect(first.line.filter(\.isHit).map(\.words) == ["the water"])
        #expect(first.sound == nil)
        library.allLines(.sung)
        try await until("all of them") { library.here?.lines?.sung?.songs.count == found.total }
        #expect(library.here?.lines?.sung?.more == false)
        // By its sound, where both writings are told.
        try await go(library, .search("yoru no"))
        let night = try #require(library.here?.lines?.sung?.songs.first)
        #expect(night.sound?.contains { $0.isHit } == true && !night.line.contains { $0.isHit })
        #expect(library.said.words.isEmpty, "Something was found, though only in the lyrics.")
    }

    @Test func songsThatMeanItInAnotherLanguageHaveAListOfTheirOwn() async throws {
        let library = try await library()
        try await go(library, .search("the rain"))
        let page = try #require(library.here), found = try #require(page.lines), mean = try #require(found.english)
        #expect(mean.songs.count == 6 && mean.more && mean.total == 8)
        #expect(found.total == mean.total + (found.sung?.total ?? 0))
        let one = mean.songs[0]
        #expect(!one.line.contains { $0.isHit } && one.sound == nil && one.english?.filter(\.isHit).map(\.words) == ["The rain"])
        // The rest of one list leaves the other as it is.
        library.allLines(.english)
        try await until("the rest") { page.lines?.english?.songs.count == 8 }
        #expect(page.lines?.english?.more == false && page.lines?.sung?.songs.count == found.sung?.songs.count)
        #expect(library.said.words.isEmpty)
    }

    @Test func aFoundLinePlaysFromAMomentBeforeIt() async throws {
        let library = try await library(), player = library.player
        let album: Marked<AlbumPage> = try await bench.engine.ask("album", ["id": "al-11"])
        #expect(await player.play(try #require(album.page?.songs), at: 0))
        try await until("the queue") { player.lineup.songs.count == 10 }
        try await go(library, .search("yoru no"))
        let one = try #require(library.here?.lines?.sung?.songs.first)
        #expect(one.from == 1)
        library.hear(one)
        try await until("the song") { player.song?.id == one.song.id }
        #expect(player.lineup.songs.count == 11, "What was lined up stays.")
        player.press("play")
    }

    /// Atlas takes longer than Navidrome: the rest does not wait for it, and what it finds comes in behind.
    @Test func slowLyricsComeInBehind() async throws {
        let library = try await library()
        try await go(library, .search("the wind"))
        #expect(library.here?.lines == nil)
        #expect(library.said.words == "Nothing found for \"the wind\".")
        try await until("the lyrics") { library.here?.lines?.sung?.songs.isEmpty == false }
        #expect(library.said.words.isEmpty)
    }

    @Test func itSaysThatNobodyCouldLook() async throws {
        let library = try await library()
        try await go(library, .search("nobody"))
        #expect(library.here?.lines?.why.isEmpty == false)
        #expect(!library.said.wrong)
    }
}
