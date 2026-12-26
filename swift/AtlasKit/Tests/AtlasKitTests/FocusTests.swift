#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// Nothing takes the keyboard by itself: the arrows scroll the page, and do not turn the volume.
@MainActor @Suite(.serialized)
struct FocusTests {
    let server = try! Server()
    let bench = Bench()

    @Test(arguments: [true, false]) func nothingHasTheKeyboardAtTheStart(isThere: Bool) async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        // The window is there before anybody is signed in, or it comes after.
        let early = isThere ? nil : Stage(app, buttons: true)
        await app.start()
        let stage = early ?? Stage(app, buttons: true)
        try await Task.sleep(for: .milliseconds(700))
        stage.settle()
        #expect(stage.window.firstResponder === stage.window)
        app.library.go(.albums("newest"))
        try await Task.sleep(for: .milliseconds(500))
        #expect(stage.window.firstResponder === stage.window, "Nor when another page opens.")
    }
}
#endif
