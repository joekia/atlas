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

    private func chain(_ id: String, picks: Bool = false) async throws -> (LibraryModel, Chain) {
        let library = try await signedIn().library
        library.go(.chain(id, picks: picks))
        try await until("the page") { library.here?.isDrawn == true }
        guard case .chain(let chain)? = library.here?.content else { throw Because(why: "no chain") }
        try await until("the chain") { chain.found != nil || !chain.why.isEmpty }
        return (library, chain)
    }

    @Test func aChainHasASongAtEveryStep() async throws {
        let (library, chain) = try await chain("ar-2 ar-13")
        let found = try #require(chain.found)
        #expect(found.name == "Northern Relay to Dovetail" && found.between == 2 && found.people.count == 4 && found.links.count == 3 && found.songs.count == 3)
        #expect(found.words(0) == "Jo Brandt · Bass guitar, producer")
        #expect(found.says.isEmpty && library.here?.songs.count == 3)
        #expect(QueuePlan.place(found.play) == .chain("ar-2 ar-13"))
    }

    @Test func anotherWayAndAfterTheLastTheFirstAgain() async throws {
        let (library, chain) = try await chain("ar-2 ar-13")
        let first = try #require(chain.found?.through)
        await library.anotherWay(chain)
        #expect(chain.found?.through != first && chain.seen == [first])
        for _ in 0..<60 where !chain.seen.isEmpty { await library.anotherWay(chain) }
        #expect(chain.found?.through == first && chain.seen.isEmpty)
    }

    @Test func twoThatAreDrawnAreThePageFromThenOn() async throws {
        let (library, chain) = try await chain("")
        let found = try #require(chain.found)
        #expect(library.here?.place == .chain(found.id) && (found.between ?? 0) >= 1)
        await library.twoOthers(chain)
        #expect(library.here?.place == .chain(chain.found!.id) && library.trail.isEmpty)
    }

    @Test func pickingAnotherArtist() async throws {
        // From an artist's page the list is open at once.
        let (library, chain) = try await chain("ar-1 ", picks: true)
        try await until("the list") { chain.ends != nil }
        #expect(chain.open == .to && chain.other?.id == "ar-1")
        #expect(chain.unlinked.map(\.name) == ["Saltwater Radio"] && !chain.linked.contains { $0.id == "ar-1" })
        chain.typed = " HÓSHI"
        #expect(chain.linked.map(\.id) == ["ar-3"] && chain.unlinked.isEmpty)
        await library.pick("ar-3", in: chain)
        #expect(chain.open == nil && chain.found?.id == "ar-1 ar-3")
        // The one at the other end changes places with this one.
        library.openEnds(.from, of: chain)
        await library.pick("ar-3", in: chain)
        #expect(chain.found?.id == "ar-3 ar-1")
        library.openEnds(.from, of: chain)
        library.openEnds(.from, of: chain)
        #expect(chain.open == nil)
    }

    @Test func nobodyLinksThem() async throws {
        let (_, chain) = try await chain("ar-1 ar-25")
        let found = try #require(chain.found)
        #expect(found.between == nil && found.songs.isEmpty)
        #expect(found.says == "Nobody links Mira Vale and Saltwater Radio yet: no song of the one names anyone who leads to the other.")
        #expect(Chain.between(0) == "Directly" && Chain.between(1) == "1 person between" && Chain.between(3) == "3 people between")
    }

    @Test func exploreHasTheTwoOfTheDay() async throws {
        let library = try await signedIn().library
        library.go(.explore)
        try await until("the two") { library.here?.pair != nil }
        #expect(library.here?.pair?.people.isEmpty == true && library.here?.pair?.between != nil)
    }

    @Test func theWordsOfAConnection() {
        func words(_ here: Int, _ there: Int) -> String { Person(id: "x", here: here, there: there).connects }
        #expect(words(1, 0) == "On 1 song here")
        #expect(words(0, 5) == "On 5 of their songs")
        #expect(words(2, 13) == "2 songs here, 13 there")
    }
}
#endif
