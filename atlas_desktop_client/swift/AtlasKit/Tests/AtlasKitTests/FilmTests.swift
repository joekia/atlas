#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// What a still picture does not show: the moment a line comes forward, and the moment the window is made wider.
@MainActor @Suite(.serialized)
struct FilmTests {
    let server = try! Server()
    let bench = Bench()

    func words(in view: NSView) -> WordsView? {
        if let view = view as? WordsView { return view }
        for one in view.subviews { if let found = words(in: one) { return found } }
        return nil
    }

    /// With `ATLAS_FILM`, a folder, each picture of the change is kept there, to be looked at.
    @Test func aLineComesForwardOnceAndNoneIsEverMissing() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        let song: Song = try await bench.engine.ask("song", ["id": "s-1"])
        #expect(await app.player.play([song], at: 0))
        while !app.player.shown.moves { try await Task.sleep(for: .milliseconds(20)) }
        app.openNow()
        app.press(.lyrics)
        app.player.jump(to: 21)
        while app.player.at < 26 { try await Task.sleep(for: .milliseconds(20)) }
        let window = try #require(stage.window.contentView), words = try #require(words(in: window))
        let page = try #require(words.documentView?.layer)
        let stood = words.contentView.bounds.minY
        var film: [(ms: Int, picture: CGImage)] = []
        let began = CACurrentMediaTime(), folder = ProcessInfo.processInfo.environment["ATLAS_FILM"]
        while CACurrentMediaTime() - began < 2.4 {
            for row in page.sublayers ?? [] {
                for key in row.animationKeys() ?? [] { #expect(!(row.animation(forKey: key) is CATransition), "a line fades from one place to another") }
            }
            if folder != nil { film.append((Int((CACurrentMediaTime() - began) * 1000), try stage.picture().cropping(to: CGRect(x: 1150, y: 250, width: 1250, height: 850))!)) }
            try await Task.sleep(for: .milliseconds(12))
        }
        #expect(words.contentView.bounds.minY > stood + 20, "no line came forward, so nothing was tried")
        for (nth, one) in film.enumerated() {
            let file = CGImageDestinationCreateWithURL(URL(filePath: folder!).appending(path: String(format: "f%03d-%04d.png", nth, one.ms)) as CFURL, "public.png" as CFString, 1, nil)!
            CGImageDestinationAddImage(file, one.picture, nil)
            CGImageDestinationFinalize(file)
        }

        // Wider and narrower: at once, before anything else is done, each line in sight has its picture.
        for width in [1330.0, 1200, 1280] {
            stage.window.setContentSize(CGSize(width: width, height: 828))
            stage.settle()
            let sight = words.contentView.bounds
            let rows = (page.sublayers ?? []).filter { $0.frame.intersects(sight) }
            #expect(rows.count > 3)
            for row in rows { #expect((row.sublayers ?? []).contains { !$0.isHidden && ($0.contents != nil || $0.sublayers != nil) }, "a line is missing at \(width)") }
        }
    }
}
#endif
