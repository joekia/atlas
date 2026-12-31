import Foundation
import Testing
@testable import AtlasKit

@MainActor
struct DownloadTests {
    /// Opus on cellular and where nothing is known yet; what was answered on a Wi-Fi that was asked about.
    @Test func theWayGoesByTheLine() {
        #expect(Reach.cellular.way(["a": .raw]) == (.small, false))
        #expect(Reach.wifi("b").way(["a": .raw]) == (.small, true))
        #expect(Reach.wifi("a").way(["a": .raw]) == (.raw, false))
        #expect(Reach.mark(["fe80::1", "192.0.2.1"]) == Reach.mark(["192.0.2.1", "fe80::1"]) && Reach.mark(["192.0.2.1"]) != Reach.mark(["192.0.2.2"]))
        #expect(!Reach.mark(["192.0.2.1"]).contains("192"))
    }

    /// Asked once for each Wi-Fi, and again when it is joined anew if the box was put away. An answer is kept.
    @Test func aNewWiFiIsAskedAboutOnce() async throws {
        let name = "downloads-\(UUID().uuidString)", kept = try #require(UserDefaults(suiteName: name))
        defer { kept.removePersistentDomain(forName: name) }
        let bench = Bench(), all = Downloads(engine: bench.engine, kept: kept)
        var asked = 0, answer: Form?
        all.asks = { asked += 1; return answer }
        func settles() async throws { try await Task.sleep(for: .milliseconds(60)) }
        all.isOn(.wifi("home"))
        try await settles()
        #expect(asked == 1 && all.way == .small)
        all.isOn(.cellular)
        answer = .raw
        all.isOn(.wifi("home"))
        try await settles()
        #expect(asked == 2 && all.way == .raw)
        all.isOn(.cellular)
        #expect(all.way == .small)
        all.isOn(.wifi("home"))
        try await settles()
        #expect(asked == 2 && all.way == .raw && Downloads(engine: bench.engine, kept: kept).answers == ["home": .raw])
    }

    /// Through the engine: an album is fetched small, is told as here, plays when the server is gone, and goes again.
    @Test func anAlbumIsKeptAndPlaysWithoutTheServer() async throws {
        let server = try Server(), bench = Bench()
        _ = try await bench.signIn(server)
        let all = Downloads(engine: bench.engine, kept: try #require(UserDefaults(suiteName: "downloads-\(UUID().uuidString)")))
        await all.look()
        #expect(all.told == .init())
        let _: Json = try await bench.engine.ask("download_way", ["way": "small", "fetches": .yes(true)])
        let page: Marked<AlbumPage> = try await bench.engine.ask("album", ["id": "al-1"])
        all.press(.album, "al-1", "One")
        let ends = ContinuousClock.now + .seconds(20)
        while all.told?.albums != ["al-1"], .now < ends { try await Task.sleep(for: .milliseconds(100)) }
        let told = try #require(all.told), ids = Set(try #require(page.page).tracks.map(\.id))
        #expect(told.songs == ids && told.waits == 0 && told.bytes > 1_000_000 && told.trouble == nil)
        #expect(all.key(.album, "al-1").sign == "here" && all.has(album: "al-1") && all.settings.first?.rows.count == 3)
        // The Settings say how much it is, and a list of its own what (Joey, Dec 30, 2026).
        #expect(told.groups.map(\.name) == ["Albums"] && told.groups[0].wants.map(\.name) == ["One"])
        guard case .press("Show all", let shows) = try #require(all.settings.first?.rows.last).kind else { Issue.record("no way to the list"); return }
        shows()
        #expect(all.listIsUp)
        server.stop()
        let here: [String] = try await bench.engine.ask("available", ["ids": .list(ids.sorted().map(Json.text))])
        #expect(Set(here) == ids)
        all.press(.album, "al-1", "One")
        while all.told?.wants.isEmpty == false, .now < ends { try await Task.sleep(for: .milliseconds(50)) }
        #expect(all.told?.songs == [] && all.told?.bytes == 0)
    }
}
