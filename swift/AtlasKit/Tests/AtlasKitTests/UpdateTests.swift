#if os(macOS)
import Testing
@testable import AtlasKit

/// What the Mac's app says of its own updates. That a new one takes the place of the old one is tried in `shared/tests/update.rs`.
@MainActor @Suite(.serialized)
struct UpdateTests {
    let bench = Bench()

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
}
#endif
