#if os(macOS)
import AppKit
import Testing
import UniformTypeIdentifiers
@testable import AtlasKit

/// The menu for the look of an artist's page, held to what `tools/pages/steps.js` holds today's to.
@MainActor @Suite(.serialized)
struct PicksTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 10, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
            try await Task.sleep(for: .milliseconds(10))
        }
    }

    /// Dovetail has a video, a photo and a logo of their own.
    private func open(_ id: String = "ar-13") async throws -> (app: AppModel, page: OpenPage) {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        await app.start()
        app.library.go(.artist(id))
        try await until("the look") { app.library.here?.place == .artist(id) && app.library.here?.isDrawn == true && app.library.here?.look != nil }
        let page = try #require(app.library.here)
        app.picks.open(page)
        return (app, page)
    }

    private func file(_ name: String, _ bytes: Data) throws -> URL {
        let folder = bench.folder.appending(path: "chosen")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let file = folder.appending(path: name)
        try bytes.write(to: file)
        return file
    }

    /// What is on the disk for an artist, asked anew.
    private func kept(_ id: String = "ar-13") async throws -> Pick {
        let look: Look? = try await bench.engine.ask("artist_look", ["id": .text(id), "name": "Dovetail", "albums": []])
        return look?.pick ?? Pick()
    }

    @Test func itSaysHowThePageLooksAndWhatThereIsToPick() async throws {
        let (app, page) = try await open()
        let picks = app.picks
        #expect(picks.pick.isEmpty && picks.logo == nil && picks.back == "video" && page.face.caps && !page.face.isPicked)
        #expect(picks.artist?.covers.isEmpty == false && NameFace.here.count >= 3)
    }

    @Test func everyPressShowsAtOnceAndIsKept() async throws {
        let (app, page) = try await open()
        let picks = app.picks
        await picks.change { ($0.font, $0.caps, $0.logo) = (.init(face: "IBM Plex Mono"), nil, "letters") }?.value
        #expect(try await kept() == Pick(font: .init(face: "IBM Plex Mono"), logo: "letters"))
        #expect(page.logo == nil && page.face.isPicked && !page.face.caps && page.look?.video != nil, "In place of the logo, and the video stays.")
        picks.turnCaps()
        try await until("the capitals") { page.face.caps }
        #expect(try await kept().caps == true)
        picks.show(logo: nil)
        try await until("the logo") { page.logo != nil }
        #expect(picks.logo == nil)
        picks.show(back: "photo")
        try await until("only the photo") { page.look?.video == nil && page.look?.still != nil }
        picks.show(back: "colours")
        try await until("only the colours") { !page.hasStage }
        let cover = try #require(picks.artist?.covers.last?.cover)
        picks.show(cover: cover)
        try await until("the cover") { page.look?.still?.cover == cover }
        #expect(app.litBy?.covers == [cover] && page.hasStage && page.look?.still?.kind == "photo")
        picks.show(back: "video")
        try await until("the video") { page.look?.video != nil }
        #expect(try await kept().back == nil, "What Atlas has is no pick.")
        picks.putBack()
        try await until("everything back") { picks.pick.isEmpty && !page.face.isPicked }
        #expect(try await kept().isEmpty)
    }

    @Test func ofPressesThatComeFastTheLastOneIsShown() async throws {
        let (app, page) = try await open()
        // Many, so that they would come out of order if they did not wait for each other.
        for face in Array(repeating: ["Didot", "Georgia", "Futura"], count: 12).flatMap(\.self) + ["Optima"] { app.picks.write(in: .init(face: face)) }
        #expect(app.picks.pick.font?.face == "Optima", "At once, before the answer.")
        try await until("the last") { CTFontCopyFamilyName(page.face.make(20)) as String == "Optima" }
        #expect(page.look?.font?.face == "Optima" && CTFontCopyFamilyName(page.face.make(20)) as String == "Optima")
        #expect(try await kept().font?.face == "Optima")
    }

    @Test func aFontOfYourOwnIsReadAndTakenOffAgain() async throws {
        let (app, page) = try await open()
        let picks = app.picks
        let bytes = try Data(contentsOf: fontFile)
        await picks.add(.font, try file("My font.woff2", bytes))
        #expect(picks.said == "")
        #expect(picks.fonts.map(\.own.name) == ["My font"])
        #expect(page.face.isPicked && page.logo == nil && CTFontCopyPostScriptName(page.face.make(20)) as String == "IBMPlexSans-SemiBold")
        await picks.add(.font, try file("notes.ttf", Data("not a font".utf8)))
        #expect(picks.said.contains("not a font") && page.face.isPicked)
        await picks.drop(try #require(picks.fonts.first?.own))
        #expect(picks.fonts.isEmpty && !page.face.isPicked && picks.pick.font == nil)
    }

    private var fontFile: URL { URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../Sources/AtlasKit/Resources/Fonts/IBMPlexSans-SemiBold.woff2").standardized }

    @Test func aLogoOfYourOwnLosesItsRoomAndADarkOneIsWhite() async throws {
        let (app, page) = try await open()
        let drawn = Data(##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><path d="M50 150h300v100h-300z" fill="#111"/></svg>"##.utf8)
        await app.picks.add(.logo, try file("logo.svg", drawn))
        let own = try #require(app.picks.pick.own_logo)
        #expect(app.picks.said.isEmpty && app.picks.logo == "own" && own.white == true)
        #expect(abs(Double(own.w) / Double(own.h) - 3) < 0.02 && own.w == 1200)
        #expect(page.logo?.width == 1200 && page.look?.logo?.white == true)
        app.picks.turnWhite()
        try await until("its own colours") { page.look?.logo?.white != true }
        #expect(page.logo != nil)
        await app.picks.add(.logo, try file("empty.png", picture(40, 40, nil, .png)))
        #expect(app.picks.said == "That picture is empty.")
        await app.picks.add(.logo, try file("text.png", Data("no picture".utf8)))
        #expect(app.picks.said.contains("can't be read"))
    }

    @Test func aPictureOfYourOwnLiesBehindNoLargerThanItIsShown() async throws {
        let (app, page) = try await open()
        await app.picks.add(.back, try file("photo.png", picture(3000, 1500, CGColor(srgbRed: 0.07, green: 0.63, blue: 0.49, alpha: 1), .png)))
        let own = try #require(app.picks.pick.own_back)
        #expect(own.w == 2560 && own.h == 1280 && app.picks.back == "own" && page.look?.still?.kind == "wide" && page.look?.video == nil)
        #expect(app.litBy?.covers == ["pick:\(own.f)"])
        #expect(await app.covers.shades(["pick:\(own.f)"]) != nil, "The page takes its colours from it.")
    }

    @Test func aPickThatCantBeKeptIsSaidAndThePageStays() async throws {
        let (app, page) = try await open()
        await app.picks.change { $0.back = "colours" }?.value
        await app.picks.change { $0.back = "elsewhere" }?.value
        #expect(!app.picks.said.isEmpty && app.picks.back == "colours" && !page.hasStage)
        #expect(try await kept().back == "colours")
    }

    @Test func itGoesWithThePageItIsFor() async throws {
        let (app, page) = try await open()
        #expect(app.shortcut(.leave) && app.picks.page == nil, "Esc puts it away.")
        app.picks.toggle(page)
        #expect(app.picks.page === page)
        app.library.go(.library)
        #expect(app.picks.page == nil)
        app.library.back()
        #expect(app.picks.page == nil, "And it does not come back by itself.")
    }

    @Test func keysGoOnInTheNextLine() {
        let sizes = [100, 100, 100, 50].map { CGSize(width: $0, height: 30) }
        #expect(Wrap.spots(sizes, in: 210, gap: 8) == [CGPoint(x: 0, y: 0), CGPoint(x: 108, y: 0), CGPoint(x: 0, y: 38), CGPoint(x: 108, y: 38)])
    }

    /// The menu stands between the header and the bar in the smallest window too.
    @Test func itFitsInTheSmallestWindow() async throws {
        let (app, _) = try await open()
        let stage = Stage(app, size: CGSize(width: 900, height: 600))
        try await Task.sleep(for: .milliseconds(600))
        try stage.keep("artist-look-small")
    }

    private func picture(_ wide: Int, _ high: Int, _ colour: CGColor?, _ type: UTType) throws -> Data {
        let pen = try #require(CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        if let colour {
            pen.setFillColor(colour)
            pen.fill([CGRect(x: 0, y: 0, width: wide, height: high)])
        }
        let bytes = NSMutableData(), file = try #require(CGImageDestinationCreateWithData(bytes, type.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(file, try #require(pen.makeImage()), nil)
        #expect(CGImageDestinationFinalize(file))
        return bytes as Data
    }
}
#endif
