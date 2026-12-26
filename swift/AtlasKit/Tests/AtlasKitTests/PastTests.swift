#if os(macOS)
import AppKit
import Testing
@testable import AtlasKit

/// You and the song that plays, and everything that was listened to (`docs/swift/screens.md`, sections 19 and 20).
@MainActor @Suite(.serialized) struct PastTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func signedIn(playing ids: [String] = ["s-1", "s-2", "s-5"]) async throws -> AppModel {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        var songs: [Song] = []
        for id in ids { songs.append(try await bench.engine.ask("song", ["id": .text(id)])) }
        if !songs.isEmpty { #expect(await app.player.play(songs, at: 0)) }
        return app
    }

    @Test func theClockGoesByItsZone() {
        let all = Zone.changes(from: 1_704_067_200, to: 1_735_689_600, in: TimeZone(identifier: "Europe/Amsterdam")!)
        #expect(all.map(\.minutes) == [60, 120, 60])
        // One in the morning UTC, on the last Sundays of March and October 2024.
        #expect(all.map(\.from) == [1_704_067_200, 1_711_846_800, 1_729_990_800])
        #expect(Zone.changes(from: 1_704_067_200, to: 1_735_689_600, in: TimeZone(identifier: "Asia/Kolkata")!).map(\.minutes) == [330])
    }

    @Test func nothingIsAskedBeforeSomebodyLooks() async throws {
        let app = try await signedIn(), yours = app.yours
        try await Task.sleep(for: .milliseconds(200))
        #expect(yours.asks == 0 && yours.shown.song == nil)
        app.press(.yours)
        try await until("the numbers") { yours.shown.past != nil }
        let past = yours.shown.past!
        #expect(yours.shown.song?.id == "s-1" && yours.shown.line.isEmpty)
        #expect(past.times > 100 && past.first != nil && past.week != nil && past.bars.count > 10 && past.bars.contains(where: \.best))
        #expect(!past.next.isEmpty && past.next.allSatisfy { $0.times > 1 })
        // Back to the queue: it asks for nothing any more.
        app.press(.yours)
        let asks = yours.asks
        #expect(await app.player.ask("queue_jump", ["at": 1]))
        try await Task.sleep(for: .milliseconds(200))
        #expect(yours.asks == asks)
    }

    @Test func aSongThatWasNeverPlayedSaysSo() async throws {
        let app = try await signedIn(playing: ["s-5"])
        app.press(.yours)
        try await until("the answer") { app.yours.shown.past != nil }
        #expect(app.yours.shown.past?.times == 0 && app.yours.shown.past?.lately == nil && app.yours.shown.past?.bars.isEmpty == true)
    }

    @Test func withNothingPlayingItSaysWhatItIsFor() async throws {
        let app = try await signedIn(playing: [])
        app.press(.yours)
        #expect(app.yours.shown.line.hasPrefix("Play a song to see since when you know it"))
        #expect(app.yours.shown.song == nil && app.yours.asks == 0)
    }

    @Test func theSongsAfterItAreLinedUpAndPlayed() async throws {
        let app = try await signedIn(), yours = app.yours, player = app.player
        app.press(.yours)
        try await until("the songs after it") { yours.shown.past?.next.first?.id != nil }
        let next = yours.shown.past!.next[0].id!, asks = yours.asks
        await yours.lineUp(next, next: false)
        #expect(player.lineup.songs.last?.id == next && yours.did[next]?.words == "At the end of the queue.")
        await yours.lineUp(next, next: true)
        #expect(player.lineup.songs[1].id == next && yours.did[next]?.words == "Plays next.")
        #expect(yours.asks == asks)
        // Two presses are one song.
        async let one: Void = yours.play(next)
        async let two: Void = yours.play(next)
        _ = await (one, two)
        #expect(player.song?.id == next && player.lineup.songs.count == 6)
        try await until("that song's past") { yours.shown.song?.id == next && yours.shown.past != nil }
        #expect(yours.did.isEmpty)
        // Right after the rows changed nothing is pressed.
        let many = player.lineup.songs.count
        if let id = yours.shown.past?.next.first?.id { await yours.lineUp(id, next: false) }
        #expect(player.lineup.songs.count == many)
    }

    @Test func skippingAsksForTheFirstAndTheLast() async throws {
        let app = try await signedIn(playing: (0..<8).map { "s-\($0 + 1)" }.filter { $0 != "s-5" }), yours = app.yours
        app.press(.yours)
        try await until("the first") { yours.shown.past != nil }
        for at in 1...5 { #expect(await app.player.ask("queue_jump", ["at": .number(Double(at))])) }
        let last = app.player.song?.id
        try await until("the last") { yours.shown.song?.id == last && yours.shown.past != nil }
        #expect(yours.asks <= 7)
    }

    @Test func newListensComeInByThemselves() async throws {
        // Having Atlas look is a wish to it, and those are off until the app is tried as a player.
        bench.engine.report(true)
        let app = try await signedIn(playing: ["s-5"]), past = app.past
        app.press(.yours)
        try await until("the answer") { app.yours.shown.past != nil }
        var came = 0
        let old = past.came
        past.came = { came += 1; old() }
        await past.look(after: .zero)
        #expect(came == 0 && app.yours.shown.past?.times == 0)
        // The pretend Navidrome is told of a listen, as a player would.
        _ = try await URLSession.shared.data(from: URL(string: "\(server.address)/rest/scrobble?id=s-5&submission=true")!)
        await past.look()
        #expect(came == 0, "not so soon after the last time")
        await past.look(after: .zero)
        #expect(came == 1)
        try await until("the new number") { app.yours.shown.past?.times == 1 }
        #expect(app.yours.shown.past?.first == "Today")
    }
}
#endif
