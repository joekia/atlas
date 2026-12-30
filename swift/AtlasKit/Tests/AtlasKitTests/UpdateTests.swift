import Foundation
import Testing
@testable import AtlasKit

/// What the Mac's app says of its own updates. That a new one takes the place of the old one is tried in `shared/tests/update.rs`.
@MainActor @Suite(.serialized)
struct UpdateTests {
    let bench = Bench()

    /// The Mac's own changelog is whole, stands above today's, and says the day once it is out.
    @Test func theMacsOwnChangelogStandsOnTop() throws {
        let macs = Change.macs, now = try #require(macs.first), project = try String(contentsOf: SameTests.pages.appending(path: "../../swift/ATLAS.xcodeproj/project.pbxproj"), encoding: .utf8)
        #expect(macs.map(\.update) == Array((1...macs.count).reversed()) && macs.dropFirst().allSatisfy { $0.date != nil })
        #expect(macs.allSatisfy { !$0.name.isEmpty && !($0.new + $0.better).isEmpty })
        #expect(project.contains("MARKETING_VERSION = \(now.version);"))
        #expect(Change.shown.first?.id == "mac-\(now.update)" && Set(Change.shown.map(\.id)).count == Change.shown.count && Change.shown.count == macs.count + Change.before.count)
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

    /// Every device has the lines that are for it, and none has what came to Windows after the Mac's app went its own way.
    @Test func eachDeviceHasItsOwnChanges() throws {
        let mac = Change.list(for: "Mac"), phone = Change.list(for: "iPhone"), pad = Change.list(for: "iPad")
        func lines(_ all: [Change]) -> [String] { all.filter(\.isMacs).flatMap { $0.new + $0.better } }
        #expect(Change.before.first?.update == 73 && Change.all.contains { $0.update > 73 })
        #expect(lines(mac).contains { $0.hasPrefix("iPhone and iPad: ") } && lines(mac).contains { $0.hasPrefix("AirPlay stays") } && !lines(mac).contains { $0.hasPrefix("Mac: ") })
        for (all, other) in [(phone, "Pull Now playing down from anywhere"), (pad, "The queue pulls Now playing down")] {
            #expect(lines(all).contains { $0.hasPrefix("Each song in a playlist") } && !lines(all).contains { $0.hasPrefix("iP") && $0.contains(": ") })
            #expect(!lines(all).contains { $0.hasPrefix(other) || $0.contains("AirPlay stays") || $0.contains("GitHub") })
            #expect(all.count == mac.count)
        }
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
        (updates.closes, updates.keeps, updates.putAway) = ({ closed += 1 }, { kept.append($0) }, nil)
        updates.took(.init(state: "current", newest: .init(number: 8), running: 8, commit: "2f5ffdfed357"))
        #expect(!updates.isNoted && updates.own("0.2.0", isCanary: true) == "0.2.0 · Canary 8")
        updates.took(.init(state: "fetching", newest: .init(number: 9), commit: "2f5ffdfed357"))
        #expect(!updates.isNoted && updates.own("0.2.0", isCanary: true) == "0.2.0 · 2f5ffdf", "not before it can go in")
        app.asksForUpdate()
        #expect(asks.now == nil)
        let ready = Updates.Stand(state: "app", newest: .init(number: 9), ready: .init(number: 9), running: 8, commit: "2f5ffdfed357", version: "0.2.1")
        updates.took(ready)
        #expect(updates.isNoted && updates.newest(isCanary: true) == "0.2.1 · Canary 9" && updates.newest(isCanary: false) == "0.2.1 · Update 9")

        // Later closes the box and leaves the note. The cross puts it away, until there is a newer one.
        func opened() async throws { app.asksForUpdate(); try await until("the box") { if case .update? = asks.now { true } else { false } } }
        try await opened()
        asks.answer(nil)
        try await Task.sleep(for: .milliseconds(30))
        #expect(updates.isNoted && closed == 0)
        updates.putsAway()
        updates.took(ready)
        #expect(!updates.isNoted && updates.isReady && kept == ["9"])
        var newer = ready
        (newer.state, newer.newest) = ("fetching", .init(number: 10))
        updates.took(newer)
        #expect(!updates.isNoted && updates.isReady && updates.newest(isCanary: true) == "0.2.1 · Canary 9", "the one that is ready stays while the next comes in")
        newer.ready = .init(number: 10, version: "0.2.2")
        updates.took(newer)
        #expect(updates.isNoted && updates.newest(isCanary: true) == "0.2.2 · Canary 10")
        // Return is Update.
        try await opened()
        #expect(KeyWatch.took(.init(code: 36, letter: "\r", flags: [], repeats: false, typing: false, typed: false, endTyping: {}), app))
        try await until("the restart") { closed == 1 }
        #expect(updates.opensAgain && asks.now == nil)
    }
}
