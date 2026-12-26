#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// The Mac's three buttons in the app's own top row, as `engine/src/window.rs` has them for today's app.
@MainActor @Suite(.serialized)
struct WindowTests {
    let server = try! Server()
    let bench = Bench()

    @Test(arguments: [CGSize(width: 1280, height: 828), CGSize(width: 900, height: 600), CGSize(width: 1700, height: 1000)])
    func theButtonsStandInTheRow(_ size: CGSize) async throws {
        let app = AppModel(engine: bench.engine), stage = Stage(app, size: size, buttons: true), window = stage.window
        #expect(try await bench.signIn(server).signed_in)
        await app.start()
        try await Task.sleep(for: .milliseconds(900))
        #expect(app.buttonsTake == 80)
        try stage.keep("window-\(Int(size.width))")
        func check(_ why: String) throws {
            let size = window.frame.size, high = min(90, max(64, 0.091 * size.height)).rounded(), edge = min(66, max(24, 0.031 * size.width)).rounded()
            let first = try #require(window.standardWindowButton(.closeButton)), last = try #require(window.standardWindowButton(.zoomButton))
            let at = first.convert(first.bounds, to: nil)
            #expect(at.minX == edge, "\(why)")
            #expect(abs(size.height - at.midY - high / 2) <= 1, "\(why): \(size.height - at.midY) from the top, in a row \(high) high")
            #expect(last.convert(last.bounds, to: nil).maxX <= edge + 72, "\(why): room for the Back key")
        }
        try check("at first")
        // The window is made larger and smaller, and the Mac would put them back in their corner.
        window.setContentSize(CGSize(width: size.width + 260, height: size.height + 120))
        window.update()
        try await Task.sleep(for: .milliseconds(100))
        try check("after another size")
        window.title = "another"
        window.update()
        try check("after another title")
        try stage.keep("window-\(Int(size.width))-larger")
    }

    @Test func twiceDoesWhatTheMacIsSetTo() {
        #expect(WindowRow.twice(nil) == .enlarge)
        #expect(WindowRow.twice("Maximize") == .enlarge)
        #expect(WindowRow.twice("Fill") == .enlarge)
        #expect(WindowRow.twice("Minimize") == .shrink)
        #expect(WindowRow.twice("None") == .nothing)
    }
}
#endif
