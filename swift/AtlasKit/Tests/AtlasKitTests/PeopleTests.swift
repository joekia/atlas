#if os(macOS)
import AppKit
import Testing
@testable import AtlasKit

/// Who made a song, somebody's page, and who connects two artists (`docs/swift/screens.md`, section 17).
@MainActor @Suite(.serialized) struct PeopleTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    private func signedIn() async throws -> AppModel {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        return app
    }

    @Test func whoMadeASong() async throws {
        let people = try await signedIn().people
        await people.looks(at: "s-1")
        guard case .found(let who)? = people.told("s-1") else { throw Because(why: "nobody") }
        #expect(who.people == 6)
        #expect(who.parts.map(\.name) == ["Performed by", "Produced by", "Recorded and mixed by"])
        #expect(who.parts[0].people.first?.name == "Mira Vale")
        // Asked for once, however often somebody looks.
        await people.looks(at: "s-1")
        #expect(people.asks == 1)
    }

    @Test func nobodyIsAskedForAgainAfterAWhile() async throws {
        let people = try await signedIn().people
        await people.look("s-6", again: .milliseconds(50))
        guard case .found(let who)? = people.told("s-6") else { throw Because(why: "no answer") }
        #expect(who.people == 0)
        await people.looks(at: "s-6")
        #expect(people.asks == 1)
        try await Task.sleep(for: .milliseconds(400))
        await people.looks(at: "s-6")
        #expect(people.asks == 2)
    }

    @Test func somebodysPage() async throws {
        let library = try await signedIn().library
        library.go(.person("kit"))
        try await until("the page") { library.here?.isDrawn == true && library.here?.place == .person("kit") }
        guard case .person(let kit)? = library.here?.content else { throw Because(why: "no page") }
        #expect(library.here?.title == "Credits")
        #expect(kit.name == "Kit Moran" && kit.artist == nil && !kit.with.isEmpty)
        #expect(kit.albums.allSatisfy { $0.tracks.allSatisfy { !$0.did.isEmpty } })
        #expect(kit.songs.count == kit.albums.reduce(0) { $0 + $1.tracks.count } && kit.songs.allSatisfy { $0.album != nil })
        // The way back to it from the queue.
        #expect(QueuePlan.place(kit.from) == .person("kit"))
        library.go(.person("nobody-at-all"))
        try await until("the answer") { library.said.wrong }
        #expect(library.said.words.contains("Nobody by that name is in Atlas's credits any more."))
    }

    @Test func aBandHasAPageOfItsOwnToo() async throws {
        _ = try await signedIn()
        let page: Marked<PersonPage> = try await bench.engine.ask("person", ["id": "mb-mira-vale"])
        #expect(page.page?.artist == "ar-1")
    }

    @Test func artistsWhoAreConnected() async throws {
        let library = try await signedIn().library
        library.go(.artist("ar-1"))
        try await until("the connections") { library.here?.connected.isEmpty == false }
        let all = library.here!.connected
        #expect(!all.contains { $0.id == "ar-1" } && all.allSatisfy { !$0.through.isEmpty })
    }

    @Test func theWordsOfAConnection() {
        func words(_ here: Int, _ there: Int) -> String { Person(id: "x", here: here, there: there).connects }
        #expect(words(1, 0) == "On 1 song here")
        #expect(words(0, 5) == "On 5 of their songs")
        #expect(words(2, 13) == "2 songs here, 13 there")
    }
}
#endif
