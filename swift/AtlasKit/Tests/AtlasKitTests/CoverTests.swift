import Foundation
import Testing
@testable import AtlasKit

@MainActor @Suite
struct CoverTests {
    /// At the start the server is often not there yet. What did not come then is asked for again, a few times and at longer waits.
    @Test func aCoverThatDidNotComeIsAskedForAgain() async throws {
        let server = try Server(), bench = Bench()
        #expect(try await bench.signIn(server).signed_in)
        server.stop()
        let covers = Covers(engine: bench.engine), path = try #require(Covers.path("al-1"))
        covers.isUp(again: true)
        #expect(covers.round == 0, "nothing is missing yet")
        for turn in 1...6 {
            #expect(await covers.picture(path) == nil)
            covers.isUp(again: false)
            #expect(covers.round == turn - 1, "not at once")
            // The sixth was the last, until the line has been away.
            covers.isUp(again: false, now: .now + .seconds(100))
            #expect(covers.round == min(turn, 5))
        }
        covers.isUp(again: true)
        #expect(covers.round == 6)
    }
}
