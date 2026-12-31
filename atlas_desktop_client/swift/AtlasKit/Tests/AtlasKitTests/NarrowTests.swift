import AppKit
import SwiftUI
import Testing
@testable import AtlasKit

/// A song's name in a narrow list: in the smallest window with the queue open it had no room at all (Windows, Dec 30, 2026).
/// The rows alone are drawn without a window, so that they are seen with the screen off too.
@MainActor @Suite(.serialized) struct NarrowTests {
    private func app() async throws -> AppModel {
        let server = try Server(), bench = Bench()
        #expect(try await bench.signIn(server).signed_in)
        bench.engine.report(true)
        (kept.server, kept.bench) = (server, bench)
        let app = AppModel(engine: bench.engine)
        await app.start()
        return app
    }
    private final class Kept { var server: Server?, bench: Bench? }
    private let kept = Kept()

    /// The row as it is with this much room, its dots as bytes.
    private func dots(_ row: some View, _ cards: Cards, _ window: Double, keep: String? = nil) throws -> Data {
        let drawing = ImageRenderer(content: row.environment(\.cards, cards).environment(\.window, CGSize(width: window, height: 700)).environment(\.palette, Palette()).foregroundStyle(Palette().ink).frame(width: cards.room).background(.black))
        drawing.scale = 2
        let image = try #require(drawing.cgImage)
        #expect(abs(Double(image.width) - 2 * cards.room) <= 2)
        if let keep {
            let folder = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../../build/pictures").standardized
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?.write(to: folder.appending(path: "narrow-\(keep).png"))
        }
        let pen = try #require(CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        pen.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return Data(bytes: pen.data!, count: image.width * image.height * 4)
    }

    /// In the smallest window, with the queue open: at rest, and with the pointer over a song.
    @Test(.mouse) func theKeysComeInTheTimesPlace() async throws {
        let app = try await app(), stage = Stage(app, size: CGSize(width: 901, height: 700))
        // Where the real pointer is not: over the window it would count, and not the one that is made up here.
        if NSEvent.mouseLocation.x < 901 { stage.window.setFrameOrigin(CGPoint(x: 901, y: 0)) }
        app.library.go(.playlist("p-1"))
        try await until("the page") { app.library.here?.place == .playlist("p-1") && app.library.here?.isDrawn == true }
        if !app.sideIsOpen { app.press(.queue) }
        try await Task.sleep(for: .seconds(1))
        try stage.keep("narrow-rest")
        let rest = try stage.picture()
        let view = stage.window.contentView!
        for y in stride(from: 380.0, through: 384, by: 2) {
            let event = try #require(NSEvent.mouseEvent(with: .mouseMoved, location: CGPoint(x: 200, y: 700 - y), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: stage.window.windowNumber, context: nil, eventNumber: 0, clickCount: 0, pressure: 0))
            for area in view.trackingAreas { (area.owner as? NSResponder)?.mouseEntered(with: event); (area.owner as? NSResponder)?.mouseMoved(with: event) }
            try await Task.sleep(for: .milliseconds(100))
        }
        try stage.keep("narrow-pointed")
        #expect(try rest.dataProvider?.data != stage.picture().dataProvider?.data, "no key came")
    }

    /// Two pages that ran off the edge on Windows with the queue open (Dec 31, 2026).
    /// Whole pages are drawn here, so it waits for its turn with the tests that need the mouse's timing.
    @Test(.mouse, arguments: [901.0, 960]) func thePagesStayInTheirPlace(_ window: Double) async throws {
        let app = try await app(), stage = Stage(app, size: CGSize(width: window, height: 700))
        if !app.sideIsOpen { app.press(.queue) }
        for (name, place) in [("chain", Place.chain("ar-2 ar-13")), ("person", .person("mb-hoshi-trio"))] {
            app.library.go(place)
            try await until("the page") { app.library.here?.place == place && app.library.here?.isDrawn == true }
            try await Task.sleep(for: .seconds(1))
            // An artist with a page of their own and a photo: that has the widest row of keys.
            if case .person(var told)? = app.library.here?.content, told.artist != nil {
                told.photo = "kit"
                app.library.here?.content = .person(told)
                try await Task.sleep(for: .seconds(0.5))
            }
            try stage.keep("edge-\(name)-\(Int(window))")
            // Given the page's room, it takes no more.
            let page = try #require(app.library.here), cards = Cards(window: CGSize(width: window, height: 700), sideIsOpen: true)
            let whole = VStack(alignment: .leading, spacing: 0) {
                if case .person(let told)? = page.content { PersonView(app: app, person: told) }
                if case .chain(let told)? = page.content { ChainView(app: app, page: page, chain: told) }
            }
            let drawing = ImageRenderer(content: whole.environment(\.cards, cards).environment(\.window, CGSize(width: window, height: 700)))
            drawing.proposedSize = .init(width: cards.room, height: nil)
            #expect(try Double(#require(drawing.cgImage).width) <= cards.room + 1, "\(name) is wider than its page")
        }
    }

    /// Two names that differ in their twelfth letter only are drawn as two, so that much of a name is read.
    @Test(arguments: [901.0, 960, 1080, 1180, 1280]) func aNameIsRead(_ window: Double) async throws {
        let app = try await app(), cards = Cards(window: CGSize(width: window, height: 700), sideIsOpen: true)
        app.library.shows.insert("song-rate")
        func song(_ title: String) -> Song {
            var song = Song(id: "s-\(title)", title: title)
            (song.artist, song.seconds, song.readout) = ("Mira Vale and the Northern Relay", 187, "FLAC 24/192")
            return song
        }
        for look in [SongRow.Look.numbered, .list] {
            func row(_ title: String, _ who: String = "Mira Vale and the Northern Relay") -> some View { SongRow(app: app, song: song(title), look: look, number: "12", who: who) {} }
            let one = try dots(row("The Long Waj Down to the Water and Back"), cards, window, keep: "\(look)-\(Int(window))"), other = try dots(row("The Long Wax Down to the Water and Back"), cards, window)
            #expect(one != other, "the name is cut before its twelfth letter")
            #expect(try one != dots(row("The Long Waj Down to the Water and Back", "Mirx Vale"), cards, window), "the artist is not there")
        }
        for (kind, did, bare) in [("album", nil, false), ("person", "Drums, producer, mixing", false), ("step", "Jo Brandt · Bass guitar, producer", true)] as [(String, String?, Bool)] {
            func row(_ title: String) -> some View { SongRow(app: app, song: song(title), look: bare ? .list : .album, number: "12", who: did == nil ? "Mira Vale" : "", did: did, isBare: bare) {} }
            #expect(try dots(row("The Long Waj Down to the Water and Back"), cards, window, keep: "\(kind)-\(Int(window))") != dots(row("The Long Wax Down to the Water and Back"), cards, window), "the name is cut before its twelfth letter")
        }
        try await until("the connection") { app.library.line.up }
        for line in ["", "Looking for it since yesterday, on every source"] {
            func row(_ title: String) throws -> some View {
                let told: [String: Any] = ["after": 0, "title": title, "artist": "Mira Vale and the Northern Relay", "line": line, "stands": "", "wanted": line.isEmpty ? NSNull() : "w-1", "again": [String: String]()]
                return MissingRow(app: app, one: try JSONDecoder().decode(Missing.One.self, from: JSONSerialization.data(withJSONObject: told)))
            }
            #expect(try dots(row("The Long Waj Down to the Water and Back"), cards, window, keep: "missing\(line.isEmpty ? "" : "-wanted")-\(Int(window))") != dots(row("The Long Wax Down to the Water and Back"), cards, window), "the name is cut before its twelfth letter")
        }
    }
}
