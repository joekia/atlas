#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// An artist's page, as `docs/swift/screens.md` section 16 has it.
struct ArtistNameTests {
    @Test func aLongNameStandsOnTwoLinesThatAreMostAlike() {
        #expect(NameFace.own.lines("Alder Row") == ["Alder Row"])
        #expect(NameFace.own.lines("Ivory Coastline") == ["Ivory", "Coastline"])
        #expect(NameFace.own.lines("The Long Winters of Harbour") == ["The Long Winters", "of Harbour"] || NameFace.own.lines("The Long Winters of Harbour") == ["The Long", "Winters of Harbour"])
        #expect(NameFace.own.lines("Antidisestablishmentarian") == ["Antidisestablishmentarian"], "One word is not broken.")
    }

    /// As the stylesheet has them, in a window of 1280 by 828 with the queue open.
    @Test func theNameIsAsLargeAsItFits() {
        func size(_ letters: Double, _ lines: Int, foreign: Bool = false, over: Bool = false) -> Double { ArtistName.size(letters: letters, lines: lines, foreign: foreign, overStage: over, width: 836.6, high: 828) }
        #expect(abs(size(9, 1) - 181.26) < 0.1)
        #expect(abs(size(4, 1) - 198.72) < 0.1, "The window's height is the limit.")
        #expect(size(100, 1) == 44, "Never smaller than this.")
        #expect(abs(size(6, 1, over: true) - 146.4) < 0.1, "It leaves room for who stands behind it.")
        #expect(abs(size(9.2, 1, foreign: true) - 140.76) < 0.1)
    }

    @Test func aPickedFontIsMeasured() {
        let narrow = NameFace.named("DIN Condensed"), wide = NameFace.named("Courier New")
        #expect(narrow.caps && !wide.caps)
        #expect(wide.letters("Harbour") > narrow.letters("Harbour"))
        #expect(abs(NameFace.named("Courier New").letters("aaaa") - 4 * 0.6 / 0.47) < 0.05)
        #expect(NameFace.here.contains { $0.name == "Georgia" } && NameFace.here.first?.name == "IBM Plex Sans")
    }

    @Test func aFileThatIsNoFontIsNone() { #expect(NameFace.read(Data("not a font".utf8)) == nil) }
}

@MainActor @Suite(.serialized)
struct ArtistTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func open(_ id: String) async throws -> (app: AppModel, artist: ArtistPage) {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        _ = try await bench.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
        app.library.go(.artist(id))
        try await until("the artist") { app.library.here?.place == .artist(id) && app.library.here?.isDrawn == true }
        guard case .artist(let artist)? = app.library.here?.content else { throw Because(why: "no artist") }
        return (app, artist)
    }

    @Test func releasesStandByKindInTheOrderChosen() async throws {
        let (_, artist) = try await open("ar-10")
        #expect(artist.kinds(.newest).map(\.label) == ["Albums", "EPs", "Singles", "Live"])
        #expect(artist.facts == "5 releases // 39 songs // 2 h 35 min // 1974–2015")
        let years = { (order: ArtistPage.Order) in artist.kinds(order)[0].albums.compactMap(\.year) }
        #expect(years(.newest) == years(.oldest).reversed() && years(.newest)[0] > years(.newest)[1])
        #expect(artist.kinds(.name)[0].albums.compactMap(\.name) == ["Causeway Signals", "Harbour Songs"])
    }

    @Test func allTheirSongsPlayInTheOrderOnShow() async throws {
        let (app, artist) = try await open("ar-10")
        app.library.order = .oldest
        app.library.play(artist, .play)
        try await until("the queue") { app.queue.lineup.songs.count == 39 }
        #expect(app.player.song?.album == artist.kinds(.oldest)[0].albums[0].name)
        #expect(app.queue.lineup.from?.kind == "artist" && app.queue.lineup.from?.name == "Alder Row")
        #expect(app.library.said.words.isEmpty)
        app.player.press("play")
        // At the end of the queue, and what plays stays.
        let playing = app.player.song?.id
        app.library.play(artist, .last)
        try await until("the rest") { app.queue.lineup.songs.count == 78 }
        #expect(app.player.song?.id == playing)
        app.library.play(artist, .shuffle)
        try await until("the shuffle") { app.queue.lineup.songs.count == 39 && app.queue.lineup.shuffle }
        app.player.press("play")
    }

    @Test func aLookIsThereWithThePage() async throws {
        let (app, _) = try await open("ar-13")
        let page = try #require(app.library.here)
        try await until("the look") { page.look != nil }
        #expect(page.hasStage && page.logo != nil && page.look?.logo?.white == true)
        #expect(page.look?.theirs == Look.Theirs(video: true, still: true, logo: true))
        try await until("the story") { page.story != nil }
        #expect(page.story?.facts?.words == "Formed 2009 // Harbour City")
        #expect(app.staged === page)
        app.openNow()
        #expect(app.staged == nil, "Now playing has the window to itself.")
    }

    @Test func whoHasNoneKeepsTheColoursAndLetters() async throws {
        let (app, _) = try await open("ar-10")
        try await Task.sleep(for: .milliseconds(500))
        #expect(app.library.here?.hasStage == false && app.library.here?.logo == nil)
        #expect(app.litBy?.id == "ar-10")
    }

    /// The film goes round while it can be seen, and stands still when the page is scrolled past it.
    @Test func theFilmPlaysOnlyWhileItIsInSight() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        app.library.go(.artist("ar-13"))
        func film(_ view: NSView? = nil) -> FilmView? {
            guard let view = view ?? stage.window.contentView else { return nil }
            return view as? FilmView ?? view.subviews.lazy.compactMap { film($0) }.first
        }
        try await until("the film") { film() != nil }
        let view = try #require(film())
        #expect(view.goes)
        // This window counts as covered, and behind others nothing moves.
        #expect(!view.isPlaying)
        app.library.here?.scroll.scrollTo(y: 700)
        try await until("the scrolling") { (app.library.here?.scrolled ?? 0) > 690 }
        try await until("it to stand still") { !view.goes }
        app.library.here?.scroll.scrollTo(y: 0)
        try await until("it to go on") { view.goes }
        app.library.go(.library)
        try await until("the film to be gone") { film() == nil }
        app.library.back()
        try await until("the film again") { film() != nil }
    }
}
#endif
