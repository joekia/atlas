import CoreText
import SwiftUI

/// The letters an artist's name is written in: the app's own, one of the computer's, or one that was added by hand.
struct NameFace: Sendable {
    let make: @Sendable (Double) -> CTFont
    /// Whether the name is set in capitals.
    var caps: Bool
    /// Written as the font is made, with room for its long letters.
    var isPicked: Bool

    static let own = NameFace(make: { Face.display.ct($0) }, caps: true, isPicked: false)

    /// How wide some words are, counted in letters of the display face, one of which is about .47 of the size.
    func letters(_ words: String) -> Double {
        guard isPicked else { return NowTitle.letters(words) }
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: caps ? words.uppercased() : words, attributes: [.init(kCTFontAttributeName as String): make(100)]))
        return CTLineGetTypographicBounds(line, nil, nil, nil) / 100 / 0.47
    }

    /// A long name is set on two lines, broken where they come out most alike.
    func lines(_ name: String, most: Double = 13) -> [String] {
        let words = name.split(separator: " ", omittingEmptySubsequences: false).map(String.init)
        guard letters(name) > most, words.count > 1 else { return [name] }
        let breaks = (1..<words.count).map { [words[..<$0].joined(separator: " "), words[$0...].joined(separator: " ")] }
        return breaks.min { a, b in a.map(letters).max()! < b.map(letters).max()! }!
    }

    // MARK: Fonts to pick from

    /// Fonts that come with a Mac, and the app's own: the name, how bold, and whether a name is set in capitals. Only those
    /// that are here are offered (`app/ui/picks.js`).
    static let all: [(name: String, bold: Int, caps: Bool)] = [
        ("IBM Plex Sans", 600, false), ("IBM Plex Mono", 400, false), ("Helvetica Neue", 700, false), ("Futura", 500, true), ("Avenir Next Condensed", 800, true),
        ("DIN Condensed", 700, true), ("Bahnschrift", 700, true), ("Impact", 400, true), ("Phosphate", 400, true), ("Rockwell", 700, false), ("Copperplate", 700, true),
        ("Didot", 700, false), ("Bodoni 72", 700, false), ("Baskerville", 600, false), ("Georgia", 700, false), ("Hoefler Text", 900, false), ("American Typewriter", 600, false),
        ("Courier New", 700, false), ("Optima", 700, false), ("Gill Sans", 700, false), ("Snell Roundhand", 700, false), ("SignPainter", 400, false), ("Brush Script MT", 400, false),
        ("Marker Felt", 400, false), ("Chalkduster", 400, false), ("Noteworthy", 700, false), ("Bradley Hand", 700, false), ("Trattatello", 400, false), ("Luminari", 400, false),
        ("Herculanum", 400, true), ("Papyrus", 400, false), ("Party LET", 400, false),
    ]

    static let here: [(name: String, bold: Int, caps: Bool)] = {
        #if os(macOS)
        let families = Set(CTFontManagerCopyAvailableFontFamilyNames() as? [String] ?? [])
        #else
        let families = Set(UIFont.familyNames)
        #endif
        return all.filter { families.contains($0.name) || $0.name.hasPrefix("IBM Plex") }
    }()

    /// One of the computer's by its name. One that is not here is written in the system's.
    static func named(_ name: String, caps: Bool? = nil) -> NameFace {
        let known = all.first { $0.name == name }
        let make: @Sendable (Double) -> CTFont = switch name {
        case "IBM Plex Sans": { Face.sansSemi.ct($0) }
        case "IBM Plex Mono": { Face.mono.ct($0) }
        default: { size in
            // The weights of a web page, as the system counts them.
            let weight = [400: 0, 500: 0.23, 600: 0.3, 700: 0.4, 800: 0.56, 900: 0.62][known?.bold ?? 400] ?? 0
            let told = [kCTFontFamilyNameAttribute: name, kCTFontTraitsAttribute: [kCTFontWeightTrait: weight]] as CFDictionary
            return CTFontCreateWithFontDescriptor(CTFontDescriptorCreateWithAttributes(told), size, nil)
        }
        }
        return NameFace(make: make, caps: caps ?? known?.caps ?? false, isPicked: true)
    }

    /// One that was added by hand, from the bytes of its file. None when that is no font.
    static func read(_ bytes: Data, caps: Bool? = nil) -> NameFace? {
        guard let told = CTFontManagerCreateFontDescriptorFromData(bytes as CFData) else { return nil }
        nonisolated(unsafe) let font = told
        return NameFace(make: { CTFontCreateWithFontDescriptor(font, $0, nil) }, caps: caps ?? false, isPicked: true)
    }
}

/// The fonts that were added by hand, each read once.
@MainActor
final class OwnFonts {
    private let engine: Engine
    private var read: [String: NameFace] = [:]
    init(engine: Engine) { self.engine = engine }

    func face(_ file: String) async -> NameFace? {
        if let face = read[file] { return face }
        guard let media = try? await engine.media("/pick/\(file)"), let face = NameFace.read(media.body) else { return nil }
        read[file] = face
        return face
    }

    /// What a look writes the name in.
    func face(of look: Look?) async -> NameFace {
        guard let look, look.font != nil || look.caps != nil else { return .own }
        var face = NameFace.own
        if let file = look.font?.f { if let own = await self.face(file) { face = own } else { return .own } } else if let name = look.font?.face { face = .named(name) }
        (face.caps, face.isPicked) = (look.caps ?? face.caps, true)
        return face
    }
}

/// An artist's name as large as it fits, or their logo in its place (`app/ui/artist.css`).
struct ArtistName: View {
    let name: String
    let face: NameFace
    let logo: (picture: CGImage, part: Look.Part)?
    /// Somebody stands behind it: the letters leave them room.
    let overStage: Bool
    /// Somebody on their own page of credits, beside a photo.
    var isPerson = false
    /// How wide the page is, and how high the window.
    let width: Double, high: Double
    var isCentred = false

    var body: some View {
        if let logo, let w = logo.part.w, let h = logo.part.h, w > 0, h > 0 {
            // As much room for a round logo as for a long one.
            let wide = w / h, size = min(0.58 * width, 0.26 * high * wide, 0.21 * high * wide.squareRoot())
            Image(decorative: logo.picture, scale: 1).renderingMode(logo.part.white == true ? .template : .original).resizable().interpolation(.high)
                .frame(width: size, height: size / wide)
                .foregroundStyle(.white)
                .accessibilityElement()
                .accessibilityLabel(name)
        } else {
            let lines = face.lines(name), foreign = !face.isPicked && NowTitle.isForeign(name)
            let size = isPerson ? Self.size(person: max(4, lines.map(face.letters).max() ?? 4), lines: lines.count, foreign: foreign, width: width, high: high) : Self.size(letters: max(4, lines.map(face.letters).max() ?? 4), lines: lines.count, foreign: foreign, overStage: overStage, width: width, high: high)
            Lettering(lines: lines, size: size, line: foreign || face.isPicked ? 1.04 : 0.86, tracking: face.isPicked ? 0 : foreign ? -0.02 : -0.005, width: width, face: face, side: isCentred ? .center : .leading)
                .foregroundStyle(Color(0xf6f6f4))
                .padding(.leading, isCentred || foreign || face.isPicked ? 0 : -0.03 * size)
        }
    }

    nonisolated static func size(person letters: Double, lines: Int, foreign: Bool, width: Double, high: Double) -> Double {
        max(foreign ? 34 : 38, min(1.85 * width / letters, (foreign ? 0.13 : 0.17) * high / (0.2 + 0.8 * Double(lines)), foreign ? 150 : 200))
    }

    nonisolated static func size(letters: Double, lines: Int, foreign: Bool, overStage: Bool, width: Double, high: Double) -> Double {
        let least = foreign ? 40.0 : 44, by = overStage ? 1.05 : 1.95, tall = foreign ? (overStage ? 0.14 : 0.17) : (overStage ? 0.19 : 0.24), most = foreign ? (overStage ? 180.0 : 220) : (overStage ? 240 : 320)
        return max(least, min(by * width / letters, tall * high / (0.2 + 0.8 * Double(lines)), most))
    }
}
