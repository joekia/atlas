#if os(macOS)
import Foundation
import Testing
@testable import AtlasKit

/// What the Mac's app says of its own updates. That a new one takes the place of the old one is tried in `shared/tests/update.rs`.
@MainActor @Suite(.serialized)
struct UpdateTests {
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    /// The Mac's own changelog is whole, stands above today's, and says the day once it is out.
    @Test func theMacsOwnChangelogStandsOnTop() throws {
        let macs = Change.macs, now = try #require(macs.first), project = try String(contentsOf: SameTests.pages.appending(path: "../../swift/ATLAS.xcodeproj/project.pbxproj"), encoding: .utf8)
        #expect(macs.map(\.update) == Array((1...macs.count).reversed()) && macs.dropFirst().allSatisfy { $0.date != nil })
        #expect(macs.allSatisfy { !$0.name.isEmpty && !($0.new + $0.better).isEmpty })
        #expect(project.contains("MARKETING_VERSION = \(now.version);"))
        #expect(Change.shown.first?.id == "mac-\(now.update)" && Set(Change.shown.map(\.id)).count == Change.shown.count && Change.shown.count == macs.count + Change.all.count)
        // Not known, published after it was written, and put in place by hand since.
        let made = "2027-01-02T20:15:00-05:00", out = try Date(made, strategy: .iso8601)
        if now.date == nil {
            #expect(now.day(made: nil, written: nil) == "Not out yet")
            #expect(now.day(made: made, written: out - 3600).hasPrefix("Jan ") && now.day(made: made, written: out + 1) == "Not out yet")
        }
        #expect(Change.all[0].day(made: made, written: nil) == Change.all[0].day)
        let updates = Updates(engine: bench.engine, record: Record())
        updates.took(.init(state: "current", newest: .init(number: 1, made: made)))
        #expect(updates.made == made)
        updates.took(.init(state: "app", newest: .init(number: 2, made: made)))
        #expect(updates.made == nil, "that is the next one's day")
    }

    @Test func itSaysHowUpdatesStand() async throws {
        let updates = Updates(engine: bench.engine, record: Record())
        var closed = 0
        updates.closes = { closed += 1 }
        // A run from the source code takes none, and takes no key either.
        await updates.ask()
        #expect(!updates.takes && !updates.canCheck && updates.words("ATLAS").contains("git pull"))
        await updates.keep(key: "github_pat_11AB_x")
        #expect(updates.words("ATLAS") == "This copy of ATLAS does not update itself.")
        updates.took(.init(state: "key"))
        #expect(updates.takes && !updates.canCheck && updates.words("ATLAS Canary").hasPrefix("ATLAS Canary gets no updates yet."))
        updates.took(.init(state: "current"))
        #expect(updates.canCheck && updates.words("ATLAS") == "Up to date.")
        await updates.check()
        #expect(updates.words("ATLAS") == "Asking GitHub.")
        updates.took(.init(state: "trouble", why: "GitHub does not answer."))
        #expect(updates.isWrong && updates.canCheck && updates.words("ATLAS") == "GitHub does not answer.")
        // It closes only for one that is ready, and says that it opens again.
        updates.restart()
        #expect(closed == 0 && !updates.opensAgain)
        updates.took(.init(state: "app"))
        #expect(updates.isReady && !updates.canCheck)
        updates.restart()
        #expect(closed == 1 && updates.opensAgain)
    }

    /// Joey, Dec 29: a pop-up at the bottom left says that an update is available, and a press on it shows both versions and Update.
    @Test func aNoteSaysThatAnUpdateIsReady() async throws {
        let app = AppModel(engine: bench.engine), updates = app.updates, asks = app.library.asks
        var closed = 0, kept: [String] = []
        (updates.closes, updates.keeps, updates.here, updates.written) = ({ closed += 1 }, { kept.append($0) }, nil, 1_798_000_000_000)
        let made = "2026-12-29T01:00:00-05:00"
        // Which number this one has is known once it was the newest, and only for the app it was published as.
        updates.took(.init(state: "current", newest: .init(number: 7, made: "2026-12-01T01:00:00-05:00"), commit: "2f5ffdfed357"))
        #expect(kept.isEmpty && updates.own("0.2.0", isCanary: true) == "0.2.0 · 2f5ffdf", "put in place by hand, and newer than what is out")
        updates.took(.init(state: "current", newest: .init(number: 8, made: made), commit: "2f5ffdfed357"))
        #expect(kept == ["2f5ffdfed357 8"] && !updates.isNoted)
        updates.took(.init(state: "fetching", newest: .init(number: 9, made: made), commit: "2f5ffdfed357"))
        #expect(!updates.isNoted, "not before it can go in")
        app.asksForUpdate()
        #expect(asks.now == nil)
        let ready = Updates.Stand(state: "app", newest: .init(number: 9, made: made), commit: "2f5ffdfed357", version: "0.2.1")
        updates.took(ready)
        #expect(updates.isNoted && updates.newest(isCanary: true) == "0.2.1 · Canary 9" && updates.newest(isCanary: false) == "0.2.1 · Update 9" && updates.own("0.2.0", isCanary: true) == "0.2.0 · Canary 8")

        // Later: nothing happens, and the note comes back for a newer one only.
        func opened() async throws { app.asksForUpdate(); try await until("the box") { if case .update? = asks.now { true } else { false } } }
        try await opened()
        asks.answer(nil)
        try await until("the note away") { !updates.isNoted }
        updates.took(ready)
        #expect(!updates.isNoted && closed == 0 && updates.isReady)
        var newer = ready
        newer.newest = .init(number: 10, made: made)
        updates.took(newer)
        #expect(updates.isNoted)
        // Return is Update.
        try await opened()
        #expect(KeyWatch.took(.init(code: 36, letter: "\r", flags: [], repeats: false, typing: false, typed: false, endTyping: {}), app))
        try await until("the restart") { closed == 1 }
        #expect(updates.opensAgain && asks.now == nil)
    }
}
#endif
