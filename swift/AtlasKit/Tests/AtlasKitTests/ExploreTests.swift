#if os(macOS)
import Foundation
import Testing
@testable import AtlasKit

/// Explore, the mix of the day and Favorites, as `docs/swift/screens.md` sections 11 and 12 have them.
struct MixWordsTests {
    private func mix(_ songs: [(artist: String, album: String, cover: String)]) throws -> ExplorePage {
        let told = songs.enumerated().map { at, song in ["id": "s\(at)", "title": "Song \(at)", "artist": song.artist, "album_id": song.album, "cover": song.cover] }
        let data = try JSONSerialization.data(withJSONObject: ["day": "2026-12-16", "mix": told, "albums": [], "rows": []])
        return try JSONDecoder().decode(ExplorePage.self, from: data)
    }

    @Test func itsHeadSaysTheDayAndWhoIsInIt() throws {
        let page = try mix([("Ada", "a", "1"), ("Bo", "b", "2"), ("Ada", "a", "1"), ("Cy", "c", ""), ("Di", "d", "4"), ("Ed", "e", "5"), ("Fay", "f", "6")])
        #expect(page.date == "Wednesday, December 16")
        #expect(page.artists == "Ada, Bo, Cy, Di and more")
        #expect(Covers.once(page.mix) == ["1", "2", "4", "5"], "Each album once, and one without a cover not at all.")
        #expect(try mix([("Ada", "a", "1"), ("Bo", "b", "2")]).artists == "Ada, Bo")
    }

    @Test func theQueueLeadsBackToThem() {
        #expect(QueuePlan.place(.init(kind: "mix", name: "Daily mix")) == .mix)
        #expect(QueuePlan.place(FavoritesPage.from) == .favorites)
        #expect(Place.mix.tab == .explore)
    }

    /// Favorites has its albums in one of two columns, and in a narrow place both kinds under one another.
    @Test func halfTheRoomIsForAlbums() {
        let wide = Cards(), narrow = Cards(window: CGSize(width: 393, height: 852), sideIsOpen: false)
        #expect(abs(wide.halfRoom - 400.3) < 0.1)
        #expect(abs(wide.half - 183.4) < 0.1 && wide.many(wide.half, in: wide.halfRoom) == 2)
        #expect(narrow.halfRoom == narrow.room && narrow.many(narrow.half, in: narrow.halfRoom) == 2)
    }
}

@MainActor @Suite(.serialized)
struct ExploreTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func open(_ place: Place) async throws -> AppModel {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        _ = try await bench.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
        try await show(place, app)
        return app
    }

    private func show(_ place: Place, _ app: AppModel) async throws {
        app.library.go(place)
        try await until("the page") { app.library.here?.place == place && app.library.here?.isDrawn == true }
    }

    private func mix(_ app: AppModel) -> [String] {
        switch app.library.here?.content { case .explore(let told), .mix(let told): told.mix.map(\.id); default: [] }
    }

    private func loved(_ app: AppModel) -> FavoritesPage? { if case .favorites(let told)? = app.library.here?.content { told } else { nil } }

    @Test func theMixIsTheSameAllDayUntilAnotherIsAskedFor() async throws {
        let app = try await open(.explore), first = mix(app)
        #expect(first.count == 30)
        guard case .explore(let told)? = app.library.here?.content else { return #expect(Bool(false)) }
        #expect(!told.albums.isEmpty && told.rows.map(\.label) == ["Played last", "Added last", "Played most"])
        try await show(.mix, app)
        #expect(mix(app) == first)
        app.library.anotherMix()
        #expect(app.library.said.words == "Making another mix.")
        try await until("another mix") { mix(app) != first && !mix(app).isEmpty }
        let second = mix(app)
        try await until("the words to go") { app.library.said.words.isEmpty }
        // Explore, which lay under it, has the new one too.
        app.library.back()
        try await until("Explore with it") { app.library.here?.place == .explore && mix(app) == second }
    }

    @Test func aHeartGivenOrTakenShowsOnFavorites() async throws {
        let app = try await open(.favorites)
        let before = try #require(loved(app))
        #expect(before.albums.count == 3 && before.artists.count == 4 && before.songs.count == 25)
        // Hearts change nothing in the pretend server until they may.
        bench.engine.report(true)
        app.library.love(before.songs[0])
        try await until("one song fewer") { loved(app)?.songs.count == 24 }
        let album = before.albums[0]
        try await show(.album(album.id), app)
        app.library.love(album: album.id, true)
        try await until("the heart to go") { app.library.loves[album.id] == false }
        app.library.back()
        try await until("one album fewer") { app.library.here?.place == .favorites && loved(app)?.albums.count == 2 }
        #expect(loved(app)?.artists.count == 4)
    }

    @Test func lovedSongsPlayAndLovedArtistsAreDressed() async throws {
        let app = try await open(.favorites)
        let told = try #require(loved(app)), page = try #require(app.library.here)
        app.library.play(told.songs, at: 2, from: FavoritesPage.from)
        try await until("the queue") { app.queue.lineup.songs.count == 25 && app.player.song?.id == told.songs[2].id }
        #expect(app.queue.lineup.from?.kind == "favorites")
        app.player.press("play")
        let artist = try #require(told.artists.first { $0.id == "ar-13" })
        await app.library.dressLoved(artist, on: page)
        #expect(page.dressed[artist.id]?.albums.isEmpty == false)
    }
}
#endif
