import Accelerate
import CoreText
import Foundation
import QuartzCore

/// How the words look: larger on Now playing, smaller in the side panel, whiter over flowing colours.
struct WordStyle: Hashable, Sendable {
    var size: Double
    var dressed: Bool
    var sound: Bool
    var english: Bool

    var lit: Paint { dressed ? Paint(0xffffff) : Paint(0xf0f1f3) }
    var unlit: Paint { dressed ? Paint(0xffffff, 0x9e / 255.0) : Paint(0x9297a1) }
}

struct Paint: Hashable, Sendable {
    let hex: UInt32, solid: Double
    init(_ hex: UInt32, _ solid: Double = 1) { (self.hex, self.solid) = (hex, solid) }
}

/// One row of the words, set once for a width: where each word stands and when it is sung. It draws itself into pictures,
/// on any thread. Sizes and times of the look are from `app/ui/sung.css`.
final class RowSheet: @unchecked Sendable {
    /// Room round a picture for its blur, and for letters that reach out of their line.
    static let edge = 12.0

    struct Piece { let at, end, from, to: Double }
    /// What stands together: a word with its pieces, or a whole line of text that has no times.
    struct Word {
        let line: CTLine
        /// Its box: as wide as the letters go on, as high as the line.
        let box: CGRect
        /// Where its letters stand, from the top left of the row.
        let foot: CGPoint
        let size: Double
        let pieces: [Piece]
        let toLeft: Bool

        var starts: Double { pieces.first?.at ?? 0 }
        var ends: Double { pieces.last?.end ?? 0 }
        /// A word that is held at least this long glows.
        var held: Bool { pieces.contains { $0.end - $0.at >= 1100 } }
    }

    let row: Words.Line
    let height: Double
    let width: Double
    let words: [Word]
    /// The light goes from word to word, and not over the line as a whole.
    let byWord: Bool
    let style: WordStyle

    init(_ row: Words.Line, width: Double, style: WordStyle) {
        (self.row, self.width, self.style) = (row, width, style)
        byWord = row.words != nil
        guard row.rest != true else {
            (words, height) = ([], 2 * 0.72 * style.size + 0.4 * style.size)
            return
        }
        let size = style.size, left = row.other == true ? width * 0.12 : 0
        var words: [Word] = [], y = 0.42 * size
        func add(_ text: String, _ pieces: [Words.Piece]?, face: Face, size: Double, line: Double, tracking: Double = 0, slanted: Bool = false) {
            let block = Self.set(text, pieces, face: face, size: size, line: line, tracking: tracking, slanted: slanted, from: CGPoint(x: left, y: y), width: width - left, right: row.other == true)
            words += block.words
            y += block.height
        }
        add(row.text ?? "", row.words, face: .sansSemi, size: size, line: 1.24, tracking: -0.012)
        if style.sound, let sound = row.sound {
            y += 0.3 * 0.56 * size
            add(sound, row.sounds, face: .sansMedium, size: 0.56 * size, line: 1.32)
        }
        if style.english, let english = row.english {
            y += 0.3 * 0.56 * size
            add(english, nil, face: .sans, size: 0.56 * size, line: 1.32, slanted: true)
        }
        if let back = row.back {
            y += 0.3 * 0.62 * size
            add(back.map(\.text).joined(), back, face: .sansMedium, size: 0.62 * size, line: 1.3)
        }
        (self.words, height) = (words, y + 0.42 * size)
    }

    /// Sets a text in lines no wider than there is room, and finds where its words stand.
    private static func set(_ text: String, _ pieces: [Words.Piece]?, face: Face, size: Double, line high: Double, tracking: Double, slanted: Bool, from: CGPoint, width: Double, right: Bool) -> (words: [Word], height: Double) {
        let whole = (pieces.map { $0.map(\.text).joined() } ?? text) as NSString
        guard whole.length > 0 else { return ([], 0) }
        var font = face.ct(size)
        if slanted {
            // There is no italic among the app's files. The web view slants the upright one by 14 degrees, and so does this.
            var slant = CGAffineTransform(a: 1, b: 0, c: tan(14 * .pi / 180), d: 1, tx: 0, ty: 0)
            font = CTFontCreateCopyWithAttributes(font, size, &slant, nil)
        }
        let set = NSAttributedString(string: whole as String, attributes: [.init(kCTFontAttributeName as String): font, .init(kCTKernAttributeName as String): tracking * size, .init(kCTForegroundColorFromContextAttributeName as String): true])
        let setter = CTTypesetterCreateWithAttributedString(set)
        let foot = (high * size - CTFontGetAscent(font) - CTFontGetDescent(font)) / 2 + CTFontGetAscent(font)

        // The pieces, gathered into words: a word ends with a space, or anywhere in a script that has none.
        var gathered: [[(range: NSRange, piece: Words.Piece)]] = [], place = 0, goesOn = false
        for piece in pieces ?? [] {
            let long = (piece.text as NSString).length, letters = (piece.text.replacing(/\s+$/, with: "") as NSString).length
            if goesOn { gathered[gathered.count - 1].append((NSRange(location: place, length: letters), piece)) } else { gathered.append([(NSRange(location: place, length: letters), piece)]) }
            goesOn = letters == long && !hasNoSpaces(piece.text)
            place += long
        }

        var words: [Word] = [], start = 0, y = from.y
        while start < whole.length {
            let count = max(1, CTTypesetterSuggestLineBreak(setter, start, width)), range = NSRange(location: start, length: count)
            let line = CTTypesetterCreateLine(setter, CFRange(location: start, length: count))
            let wide = CTLineGetTypographicBounds(line, nil, nil, nil) - CTLineGetTrailingWhitespaceWidth(line)
            let x = from.x + (right ? width - wide : 0)
            func put(_ part: NSRange, _ timed: [(range: NSRange, piece: Words.Piece)]) {
                func at(_ place: Int) -> Double { Double(CTLineGetOffsetForStringIndex(line, place, nil)) }
                let one = CTLineCreateWithAttributedString(set.attributedSubstring(from: part))
                let (first, last) = (at(part.location), at(NSMaxRange(part)))
                let toLeft = last < first, low = min(first, last)
                let pieces = timed.compactMap { part_ -> Piece? in
                    let here = NSIntersectionRange(part_.range, part)
                    guard here.length > 0 else { return nil }
                    let (a, b) = (at(here.location) - low, at(NSMaxRange(here)) - low)
                    return Piece(at: part_.piece.at, end: part_.piece.end, from: min(a, b), to: max(a, b))
                }
                words.append(Word(line: one, box: CGRect(x: x + low, y: y, width: abs(last - first), height: high * size), foot: CGPoint(x: x + low, y: y + foot), size: size, pieces: pieces, toLeft: toLeft))
            }
            if pieces == nil {
                put(range, [])
            } else {
                for word in gathered {
                    let part = NSIntersectionRange(NSUnionRange(word[0].range, word[word.count - 1].range), range)
                    if part.length > 0 { put(part, word) }
                }
            }
            start += count
            y += high * size
        }
        return (words, y - from.y)
    }

    /// Scripts that are written without spaces: a line may be broken after any piece of them.
    private static func hasNoSpaces(_ text: String) -> Bool {
        guard let last = text.unicodeScalars.last?.value else { return false }
        return (0x0e00...0x0eff).contains(last) || (0x3040...0x30ff).contains(last) || (0x3400...0x9fff).contains(last) || (0xf900...0xfaff).contains(last)
    }

    // MARK: Pictures

    /// The whole row, `far` steps out of focus.
    func picture(far: Int, lit: Bool, scale: Double) -> CGImage? {
        let room = CGRect(x: 0, y: 0, width: width, height: height).insetBy(dx: -Self.edge, dy: -Self.edge)
        if row.rest == true {
            return Self.picture(room, soft: 0.55 * Double(far), paint: Paint(0xffffff, 0.28), scale: scale) { pen in
                for dot in 0..<3 { pen.fillEllipse(in: self.dot(dot)) }
            }
        }
        return Self.picture(room, soft: 0.55 * Double(far), paint: lit ? style.lit : style.unlit, scale: scale) { pen in
            for word in words { Self.draw(word, pen) }
        }
    }

    /// One word of it.
    func picture(of word: Word, far: Int, scale: Double) -> CGImage? {
        Self.picture(word.box.insetBy(dx: -Self.edge, dy: -Self.edge), soft: 0.55 * Double(far), paint: style.unlit, scale: scale) { Self.draw(word, $0) }
    }

    /// One piece of a word with the light on it, no wider than the piece.
    func picture(of piece: Piece, in word: Word, scale: Double) -> CGImage? {
        let box = CGRect(x: word.box.minX + piece.from, y: word.box.minY - Self.edge, width: piece.to - piece.from, height: word.box.height + 2 * Self.edge)
        return Self.picture(box, soft: 0, paint: style.lit, scale: scale) { Self.draw(word, $0) }
    }

    /// The glow behind a word that is held.
    func glow(of word: Word, scale: Double) -> CGImage? {
        let room = word.size
        return Self.picture(word.box.insetBy(dx: -room, dy: -room), soft: word.size * 0.25, paint: Paint(0xffffff, 0x80 / 255.0), scale: scale) { Self.draw(word, $0) }
    }

    /// Where one of the three dots stands while nobody sings.
    func dot(_ nth: Int) -> CGRect {
        CGRect(x: Double(nth) * 0.7 * style.size, y: 0.72 * style.size, width: 0.4 * style.size, height: 0.4 * style.size)
    }

    private static func draw(_ word: Word, _ pen: CGContext) {
        // The pen counts from the top here, and letters are drawn from the foot.
        pen.saveGState()
        pen.translateBy(x: word.foot.x, y: word.foot.y)
        pen.scaleBy(x: 1, y: -1)
        pen.textMatrix = .identity
        pen.textPosition = .zero
        CTLineDraw(word.line, pen)
        pen.restoreGState()
    }

    /// Draws into a sheet of how much there is at each dot, makes that soft, and gives it its colour. `soft` is what CSS
    /// calls the blur's radius: the standard deviation, in points.
    private static func picture(_ box: CGRect, soft: Double, paint: Paint, scale full: Double, _ draws: (CGContext) -> Void) -> CGImage? {
        // What is this soft has nothing in it that needs all the dots of a fine screen.
        let scale = soft > 1.5 ? min(full, 1) : full
        let (wide, high) = (Int((box.width * scale).rounded(.up)), Int((box.height * scale).rounded(.up)))
        guard wide > 0, high > 0 else { return nil }
        guard let pen = CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue), let dots = pen.data else { return nil }
        pen.setShouldSmoothFonts(false)
        pen.setFillColor(gray: 1, alpha: 1)
        pen.translateBy(x: 0, y: Double(high))
        pen.scaleBy(x: scale, y: -scale)
        pen.translateBy(x: -box.minX, y: -box.minY)
        draws(pen)
        var much = vImage_Buffer(data: dots, height: vImagePixelCount(high), width: vImagePixelCount(wide), rowBytes: wide)
        if soft * scale > 0.1 {
            let spread = soft * scale, reach = Int((3 * spread).rounded(.up))
            let raw = (-reach...reach).map { Float(exp(-Double($0 * $0) / (2 * spread * spread))) }, sum = raw.reduce(0, +)
            let kernel = raw.map { $0 / sum }, spare = UnsafeMutableRawPointer.allocate(byteCount: wide * high, alignment: 16)
            defer { spare.deallocate() }
            var made = vImage_Buffer(data: spare, height: much.height, width: much.width, rowBytes: wide)
            vImageSepConvolve_Planar8(&much, &made, nil, 0, 0, kernel, UInt32(kernel.count), kernel, UInt32(kernel.count), 0, 0, vImage_Flags(kvImageBackgroundColorFill))
            memcpy(dots, spare, wide * high)
        }
        guard let sheet = CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue), let out = sheet.data else { return nil }
        // For each of the 256 steps of how much there is, the colour that makes.
        let parts = (0...255).map { step -> UInt32 in
            let solid = Double(step) * paint.solid
            func part(_ shift: UInt32) -> UInt32 { UInt32((Double(paint.hex >> shift & 255) / 255 * solid).rounded()) }
            return UInt32(solid.rounded()) << 24 | part(16) << 16 | part(8) << 8 | part(0)
        }
        let (from, to) = (dots.assumingMemoryBound(to: UInt8.self), out.assumingMemoryBound(to: UInt32.self))
        parts.withUnsafeBufferPointer { parts in for at in 0..<(wide * high) { to[at] = parts[Int(from[at])] } }
        return sheet.makeImage()
    }
}
