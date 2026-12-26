#if os(macOS)
import Foundation
import Testing
@testable import AtlasKit

/// Not a test but a ruler: where today's page has its parts, and how high they are. Asked with a place and what to look for:
/// `ATLAS_ASK="{ kind: 'library' } => .shelf, .card:first-child > *" swift test --filter AskTests`
/// What is in `ATLAS_FIRST` is done before the page is opened, and what is in `ATLAS_THEN` once it is.
@MainActor @Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["ATLAS_ASK"] != nil))
struct AskTests {
    let server = try! Server()
    let bench = Bench()

    @Test func ask() async throws {
        let asked = try #require(ProcessInfo.processInfo.environment["ATLAS_ASK"]).components(separatedBy: " => ")
        try #require(asked.count == 2, "a place, => and what to look for")
        _ = try await bench.signIn(server)
        let song: Song = try await bench.engine.ask("song", ["id": "s-1"])
        let player = Player(engine: bench.engine)
        _ = await player.play([song], at: 0)
        let today = Today(bench.engine), beside = Stage(today.view)
        try await today.open()
        if let first = ProcessInfo.processInfo.environment["ATLAS_FIRST"] { try await today.does(first) }
        try await today.does("go(\(asked[0]))")
        try await Task.sleep(for: .milliseconds(1500))
        if let then = ProcessInfo.processInfo.environment["ATLAS_THEN"] {
            try await today.does(then)
            try await Task.sleep(for: .milliseconds(700))
        }
        let told = try await today.view.evaluateJavaScript("""
        [...document.querySelectorAll(\(String(reflecting: asked[1])))].filter((one) => one.offsetParent).slice(0, 60).map((one) => {
          const box = one.getBoundingClientRect(), look = getComputedStyle(one);
          return `ASK ${one.localName}.${one.className}#${one.id} left ${box.left.toFixed(1)} top ${box.top.toFixed(1)} wide ${box.width.toFixed(1)} high ${box.height.toFixed(1)} font ${look.fontSize}/${look.lineHeight} ${look.fontWeight} ${look.color} "${one.textContent.slice(0, 24)}"`;
        }).join('\\n')
        """)
        print(told ?? "ASK nothing")
        _ = beside
    }
}
#endif
