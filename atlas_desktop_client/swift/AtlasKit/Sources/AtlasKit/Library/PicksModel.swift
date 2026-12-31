import CoreText
import ImageIO
import Observation
import SwiftUI
import UniformTypeIdentifiers

/// Your own picks: how an artist's page looks (`app/ui/picks.js`). Every press shows at once on the page, and is kept on
/// this computer. What Atlas found is under it, and comes back when a pick is taken out: `picks::dress` in the engine.
@MainActor @Observable
final class PicksModel {
    /// A font that was added by hand. It is on the list for every artist.
    struct Own: Decodable, Hashable, Sendable { let f: String, name: String }

    /// What a file is wanted for.
    enum Adds: Sendable {
        case font, logo, back
        var types: [UTType] {
            let endings = switch self {
            case .font: ["ttf", "otf", "woff", "woff2"]
            #if os(macOS)
            case .logo: ["png", "svg", "jpg", "webp"]
            #else
            // Nothing on an iPhone or an iPad draws an SVG that comes as a file.
            case .logo: ["png", "jpg", "webp"]
            #endif
            case .back: ["jpg", "png", "webp", "heic"]
            }
            return endings.compactMap { UTType(filenameExtension: $0) }
        }
    }

    /// The page the menu is open for.
    private(set) var page: OpenPage?
    private(set) var fonts: [(own: Own, face: NameFace)] = []
    private(set) var said = ""
    /// The computer's own window to choose a file is wanted, and for what.
    var isChoosing = false
    private(set) var adds = Adds.font

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let library: LibraryModel
    @ObservationIgnored private var turn = 0
    /// The pick that is being kept. The next one waits for it, so that the last press is also the last one kept.
    @ObservationIgnored private var keeps: Task<Because?, Never>?

    init(engine: Engine, library: LibraryModel) { (self.engine, self.library) = (engine, library) }

    var artist: ArtistPage? { if case .artist(let artist)? = page?.content { artist } else { nil } }
    var pick: Pick { page?.look?.pick ?? Pick() }
    var theirs: Look.Theirs { page?.look?.theirs ?? Look.Theirs() }

    /// Which logo is on show: none stands for theirs.
    var logo: String? { pick.logo ?? (theirs.logo == true ? nil : "letters") }
    /// What lies behind the page when nothing is picked.
    var usual: String { theirs.video == true ? "video" : theirs.still == true ? "photo" : "colours" }
    var back: String { pick.back ?? usual }
    /// The name in letters: that is a pick only where there is a logo of theirs.
    private var inLetters: String? { theirs.logo == true ? "letters" : nil }

    // MARK: The menu

    func toggle(_ page: OpenPage) { self.page === page ? close() : open(page) }

    func open(_ page: OpenPage) {
        (self.page, said) = (page, "")
        Task { await askFonts() }
    }

    func close() { (page, said, isChoosing) = (nil, "", false) }

    private func askFonts() async {
        var read: [(own: Own, face: NameFace)] = []
        for own in (try? await engine.ask("pick_fonts", as: [Own].self)) ?? [] {
            if let face = await library.fonts.face(own.f) { read.append((own, face)) }
        }
        fonts = read
    }

    // MARK: Picking

    /// Keeps some changes to the pick, and shows them. Of presses that come fast, only the last one is shown.
    @discardableResult
    func change(_ change: (inout Pick) -> Void) -> Task<Void, Never>? {
        guard let page, let artist else { return nil }
        turn += 1
        let mine = turn, before = page.look
        var look = before ?? Look(), pick = look.pick ?? Pick()
        change(&pick)
        look.pick = pick
        // The next press goes on from this one, also when it comes before the answer.
        page.look = look
        said = ""
        let earlier = keeps, keep = Task { () -> Because? in
            _ = await earlier?.value
            do throws(Because) { _ = try await engine.ask("artist_pick", ["id": .text(artist.id), "pick": Json.of(pick)], as: Json.self) } catch { return error }
            return nil
        }
        keeps = keep
        return Task {
            do throws(Because) {
                if let why = await keep.value { throw why }
                try await library.dress(page, artist) { mine == self.turn }
            } catch {
                guard mine == turn else { return }
                page.look = before
                if self.page === page { said = error.why }
            }
        }
    }

    func write(in font: Pick.Font?) {
        let letters = inLetters
        change { ($0.font, $0.caps, $0.logo) = (font, nil, letters) }
    }

    func turnCaps() {
        guard let page else { return }
        let caps = !page.face.caps, letters = inLetters
        change { ($0.caps, $0.logo) = (caps, letters) }
    }

    func show(logo: String?) {
        let logo = logo == "letters" ? inLetters : logo
        change { $0.logo = logo }
    }

    func turnWhite() {
        let white: Bool? = pick.own_logo?.white == true ? nil : true
        change { $0.own_logo?.white = white }
    }

    func show(back: String) {
        let back = back == usual ? nil : back
        change { $0.back = back }
    }

    func show(cover: String) { change { ($0.back, $0.cover) = ("cover", cover) } }

    func putBack() { change { $0 = Pick() } }

    /// Takes a font off the list, for every artist who has it.
    func drop(_ own: Own) async {
        do throws(Because) {
            _ = try await engine.ask("pick_font_drop", ["file": .text(own.f)], as: Json.self)
            let isOn = pick.font?.f == own.f
            await change { if isOn { ($0.font, $0.caps) = (nil, nil) } }?.value
            await askFonts()
        } catch { said = error.why }
    }

    // MARK: Files

    func choose(_ what: Adds) { (said, adds, isChoosing) = ("", what, true) }

    /// A file that was chosen: read, kept, and put on the page.
    func add(_ what: Adds, _ file: URL) async {
        guard let page else { return }
        said = ""
        do throws(Because) {
            let bytes = try await Self.bytes(of: file)
            switch what {
            case .font:
                guard NameFace.read(bytes) != nil else { throw Because(why: "That is not a font that can be read here. A .ttf or .otf file works.") }
                let kept = try await engine.keepPick(font: true, name: file.lastPathComponent, bytes: bytes)
                guard self.page === page else { return }
                let letters = inLetters
                await change { ($0.font, $0.caps, $0.logo) = (Pick.Font(f: kept), nil, letters) }?.value
                await askFonts()
            case .logo, .back:
                let picture = try await PickPicture.read(bytes, isDrawn: file.pathExtension.lowercased() == "svg", isLogo: what == .logo)
                let kept = try await engine.keepPick(font: false, name: file.lastPathComponent, bytes: picture.bytes)
                guard self.page === page else { return }
                let own = Pick.File(f: kept, w: picture.wide, h: picture.high, white: picture.isDark ? true : nil)
                await change { if what == .logo { ($0.logo, $0.own_logo) = ("own", own) } else { ($0.back, $0.own_back) = ("own", own) } }?.value
            }
        } catch { if self.page === page { said = error.why } }
    }

    @concurrent private static func bytes(of file: URL) async throws(Because) -> Data {
        let isOpen = file.startAccessingSecurityScopedResource()
        defer { if isOpen { file.stopAccessingSecurityScopedResource() } }
        do { return try Data(contentsOf: file) } catch { throw Because(why: "That file could not be read.") }
    }
}

/// A picture as it is kept: no larger than it is shown, and a logo without the empty room around it.
struct PickPicture: Sendable {
    var bytes: Data
    var wide: Int, high: Int
    /// A logo that would be lost on the page: dark letters with nothing behind them.
    var isDark = false

    /// The most a side measures: a logo, and what lies behind a page.
    static let mostLogo = 1600, mostBack = 2560

    #if os(macOS)
    private static let works = "A PNG, a JPEG or an SVG works."
    #else
    private static let works = "A PNG or a JPEG works."
    #endif

    @concurrent static func read(_ bytes: Data, isDrawn: Bool, isLogo: Bool) async throws(Because) -> PickPicture {
        let most = isLogo ? mostLogo : mostBack
        guard let picture = isDrawn ? drawn(bytes, most) : dotted(bytes, most) else { throw Because(why: "That picture can't be read. \(works)") }
        let (wide, high) = (picture.width, picture.height)
        // What is behind a page has nothing behind it: what can be seen through is black.
        guard let pen = CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: (isLogo ? CGImageAlphaInfo.premultipliedLast : .noneSkipLast).rawValue) else { throw Because(why: "That picture is too large to be used here.") }
        pen.draw(picture, in: CGRect(x: 0, y: 0, width: wide, height: high))
        guard var kept = pen.makeImage() else { throw Because(why: "That picture is too large to be used here.") }
        var isDark = false
        if isLogo {
            let dots = UnsafeBufferPointer(start: pen.data!.assumingMemoryBound(to: UInt8.self), count: wide * high * 4)
            var (left, top, right, foot, solid, light) = (wide, high, -1, -1, 0, 0.0)
            for y in 0..<high {
                for x in 0..<wide {
                    let at = (y * wide + x) * 4, there = dots[at + 3]
                    guard there >= 16 else { continue }
                    (left, right, top, foot) = (min(left, x), max(right, x), min(top, y), max(foot, y))
                    solid += 1
                    // The colours are kept as thin as the dot is.
                    light += (0.2126 * Double(dots[at]) + 0.7152 * Double(dots[at + 1]) + 0.0722 * Double(dots[at + 2])) / Double(there)
                }
            }
            guard solid > 0 else { throw Because(why: "That picture is empty.") }
            isDark = Double(solid) < 0.97 * Double(wide * high) && light / Double(solid) < 0.35
            guard let cut = kept.cropping(to: CGRect(x: left, y: top, width: right - left + 1, height: foot - top + 1)) else { throw Because(why: "That picture can't be used.") }
            kept = cut
        }
        let written = NSMutableData()
        guard let file = CGImageDestinationCreateWithData(written, (isLogo ? UTType.png : .jpeg).identifier as CFString, 1, nil) else { throw Because(why: "That picture can't be used.") }
        CGImageDestinationAddImage(file, kept, [kCGImageDestinationLossyCompressionQuality: 0.9] as CFDictionary)
        guard CGImageDestinationFinalize(file) else { throw Because(why: "That picture can't be used.") }
        return PickPicture(bytes: written as Data, wide: kept.width, high: kept.height, isDark: isDark)
    }

    private static func dotted(_ bytes: Data, _ most: Int) -> CGImage? {
        guard let source = CGImageSourceCreateWithData(bytes as CFData, nil) else { return nil }
        let how = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: most] as [CFString: Any]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, how as CFDictionary)
    }

    /// One that is drawn, not made of dots, is as sharp at any size.
    private static func drawn(_ bytes: Data, _ most: Int) -> CGImage? {
        #if os(macOS)
        guard let picture = NSImage(data: bytes), max(picture.size.width, picture.size.height) > 0 else { return nil }
        let by = Double(most) / max(picture.size.width, picture.size.height)
        let (wide, high) = (max(1, Int((picture.size.width * by).rounded())), max(1, Int((picture.size.height * by).rounded())))
        guard let pen = CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        NSGraphicsContext.saveGraphicsState()
        defer { NSGraphicsContext.restoreGraphicsState() }
        NSGraphicsContext.current = NSGraphicsContext(cgContext: pen, flipped: false)
        picture.draw(in: CGRect(x: 0, y: 0, width: wide, height: high))
        return pen.makeImage()
        #else
        return nil
        #endif
    }
}
