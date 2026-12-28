import CoreText
import SwiftUI

/// A line to type on in letters as large as a name. They stand in capitals and are kept as they were typed. It grows with
/// what is typed, and Enter sends it.
struct LargeField: View {
    @Binding var words: String
    let hint: String
    let size: Double
    let most: Int
    let label: String
    /// Only as wide as its words, and no less than twenty letters.
    var hugs = false
    /// Goes up when it should be typed in.
    var wants = 0
    var focuses: () -> Void = {}
    /// Enter was pressed. Says whether somebody goes on typing.
    let enter: () -> Bool
    @State private var focused = false
    @Environment(\.palette) private var palette

    var body: some View {
        LargeText(words: $words, hint: hint, size: size, most: most, label: label, hugs: hugs, wants: wants, ink: palette.ink, faint: palette.inkFaint.opacity(0.75), focused: { focused = $0; if $0 { focuses() } }, enter: enter)
            .padding(.top, 2).padding(.bottom, 9)
            .overlay(alignment: .bottom) { Rectangle().fill(focused ? palette.ink : palette.lineStrong).frame(height: 1) }
    }
}

/// Lays words out in capitals, each line as high as its letters are large.
private final class Letters: NSObject, NSLayoutManagerDelegate {
    let storage = NSTextStorage(), manager = NSLayoutManager(), room = NSTextContainer(size: CGSize(width: 10, height: 1e7))
    private(set) var size = 0.0

    override init() {
        super.init()
        storage.addLayoutManager(manager)
        manager.addTextContainer(room)
        manager.delegate = self
        room.lineFragmentPadding = 0
    }

    func looks(_ size: Double, _ ink: PlatformColor) -> [NSAttributedString.Key: Any] {
        self.size = size
        return [.font: Face.display.ct(size) as PlatformFont, .kern: 0.012 * size, .foregroundColor: ink]
    }

    /// How wide the widest line is, and how many there are.
    func measure(in wide: Double) -> (wide: Double, lines: Int) {
        if abs(room.size.width - wide) > 0.01 { room.size.width = wide }
        manager.ensureLayout(for: room)
        var lines = 0, most = 0.0
        manager.enumerateLineFragments(forGlyphRange: NSRange(location: 0, length: manager.numberOfGlyphs)) { _, used, _, _, _ in (lines, most) = (lines + 1, max(most, used.width)) }
        return (most, max(1, lines))
    }

    func layoutManager(_ manager: NSLayoutManager, shouldGenerateGlyphs glyphs: UnsafePointer<CGGlyph>, properties: UnsafePointer<NSLayoutManager.GlyphProperty>, characterIndexes places: UnsafePointer<Int>, font: PlatformFont, forGlyphRange range: NSRange) -> Int {
        guard let words = manager.textStorage?.string as NSString? else { return 0 }
        var large = Array(UnsafeBufferPointer(start: glyphs, count: range.length))
        for at in 0..<range.length {
            // What has no capital of one letter in this font stays as it is.
            let letter = words.substring(with: NSRange(location: places[at], length: 1)), capital = Array(letter.uppercased().utf16)
            var glyph = CGGlyph()
            if capital.count == 1, capital[0] != letter.utf16.first, CTFontGetGlyphsForCharacters(font as CTFont, capital, &glyph, 1) { large[at] = glyph }
        }
        manager.setGlyphs(large, properties: properties, characterIndexes: places, font: font, forGlyphRange: range)
        return range.length
    }

    func layoutManager(_ manager: NSLayoutManager, shouldSetLineFragmentRect line: UnsafeMutablePointer<CGRect>, lineFragmentUsedRect used: UnsafeMutablePointer<CGRect>, baselineOffset foot: UnsafeMutablePointer<CGFloat>, in room: NSTextContainer, forGlyphRange range: NSRange) -> Bool {
        let font = Face.display.ct(size), up = CTFontGetAscent(font), down = CTFontGetDescent(font)
        (line.pointee.size.height, used.pointee.size.height) = (size, size)
        foot.pointee = (size - up - down) / 2 + up
        return true
    }
}

#if os(macOS)
private typealias PlatformFont = NSFont

private final class LargeView: NSTextView {
    let letters: Letters, hint = Letters()
    var hintInk = PlatformColor.gray
    var focuses: (Bool) -> Void = { _ in }

    init(_ letters: Letters) {
        self.letters = letters
        super.init(frame: .zero, textContainer: letters.room)
        (drawsBackground, isRichText, allowsUndo, importsGraphics) = (false, false, true, false)
        (isVerticallyResizable, isHorizontallyResizable, textContainerInset) = (false, false, .zero)
        (isContinuousSpellCheckingEnabled, isGrammarCheckingEnabled, isAutomaticSpellingCorrectionEnabled, isAutomaticTextReplacementEnabled) = (false, false, false, false)
        (isAutomaticQuoteSubstitutionEnabled, isAutomaticDashSubstitutionEnabled, isAutomaticTextCompletionEnabled, isAutomaticLinkDetectionEnabled) = (false, false, false, false)
        inlinePredictionType = .no
    }

    required init?(coder: NSCoder) { nil }

    /// The words are laid out as wide as there is room.
    override func setFrameSize(_ size: NSSize) {
        super.setFrameSize(size)
        if size.width > 0, letters.room.size.width != size.width { letters.room.size.width = size.width }
    }

    override func becomeFirstResponder() -> Bool {
        let did = super.becomeFirstResponder()
        if did { focuses(true) }
        return did
    }

    override func resignFirstResponder() -> Bool {
        let did = super.resignFirstResponder()
        if did { focuses(false) }
        return did
    }

    override func draw(_ dirty: NSRect) {
        super.draw(dirty)
        guard string.isEmpty else { return }
        _ = hint.measure(in: bounds.width)
        hint.manager.drawGlyphs(forGlyphRange: hint.manager.glyphRange(for: hint.room), at: .zero)
    }
}

private struct LargeText: NSViewRepresentable {
    @Binding var words: String
    let hint: String, size: Double, most: Int, label: String, hugs: Bool, wants: Int
    let ink: Color, faint: Color
    let focused: (Bool) -> Void
    let enter: () -> Bool

    @MainActor final class Holder: NSObject, NSTextViewDelegate {
        var of: LargeText
        var wants = 0
        init(_ of: LargeText) { self.of = of }

        func textView(_ view: NSTextView, shouldChangeTextIn range: NSRange, replacementString new: String?) -> Bool {
            guard let new else { return true }
            let line = new.replacing(/\s*\n\s*/, with: " "), room = of.most - (view.string.utf16.count - range.length)
            guard line != new || line.utf16.count > room else { return true }
            let cut = String(line.prefix(max(0, room)))
            if !cut.isEmpty { view.insertText(cut, replacementRange: range) }
            return false
        }

        func textDidChange(_ told: Notification) { if let view = told.object as? NSTextView { of.words = view.string } }

        func textView(_ view: NSTextView, doCommandBy command: Selector) -> Bool {
            switch command {
            case #selector(NSResponder.insertNewline(_:)), #selector(NSResponder.insertLineBreak(_:)), #selector(NSResponder.insertNewlineIgnoringFieldEditor(_:)):
                if !of.enter() { view.window?.makeFirstResponder(nil) }
            case #selector(NSResponder.insertTab(_:)): view.window?.selectNextKeyView(nil)
            case #selector(NSResponder.insertBacktab(_:)): view.window?.selectPreviousKeyView(nil)
            default: return false
            }
            return true
        }
    }

    func makeCoordinator() -> Holder { Holder(self) }

    func makeNSView(context: Context) -> LargeView {
        let view = LargeView(Letters())
        view.delegate = context.coordinator
        view.setAccessibilityLabel(label)
        return view
    }

    func updateNSView(_ view: LargeView, context: Context) {
        context.coordinator.of = self
        let looks = view.letters.looks(size, PlatformColor(ink)), hintLooks = view.hint.looks(size, PlatformColor(faint)), ground = NSAttributedString(string: hint, attributes: hintLooks)
        view.focuses = focused
        view.insertionPointColor = PlatformColor(ink)
        if (view.typingAttributes[.font] as? PlatformFont)?.pointSize != CGFloat(size) || view.typingAttributes[.foregroundColor] as? PlatformColor != PlatformColor(ink) {
            view.typingAttributes = looks
            view.letters.storage.setAttributes(looks, range: NSRange(location: 0, length: view.letters.storage.length))
        }
        // What is being put together out of several keys is left alone.
        if view.string != words, !view.hasMarkedText() {
            view.string = words
            view.letters.storage.setAttributes(looks, range: NSRange(location: 0, length: view.letters.storage.length))
            view.typingAttributes = looks
        }
        if !view.hint.storage.isEqual(to: ground) {
            view.hint.storage.setAttributedString(ground)
            view.needsDisplay = true
        }
        if wants != context.coordinator.wants {
            context.coordinator.wants = wants
            Task { view.window?.makeFirstResponder(view) }
        }
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView view: LargeView, context: Context) -> CGSize? {
        let room: Double = proposal.width.map { $0.isFinite ? max(1, Double($0)) : 1e6 } ?? 1e6, shown = view.string.isEmpty ? view.hint : view.letters, was = shown.room.size.width
        let found = shown.measure(in: room), least = 6.697 * size
        // A little more, so that rounding never takes a line.
        let wide = hugs || room == 1e6 ? min(room, max(least, found.wide.rounded(.up) + 1)) : room
        if shown === view.letters { shown.room.size.width = was }
        return CGSize(width: wide, height: Double(found.lines) * size)
    }
}
#else
private typealias PlatformFont = UIFont

private final class LargeView: UITextView {
    let letters: Letters, hint = Letters()

    init(_ letters: Letters) {
        self.letters = letters
        super.init(frame: .zero, textContainer: letters.room)
        (backgroundColor, isScrollEnabled, textContainerInset) = (.clear, false, .zero)
        (spellCheckingType, autocorrectionType, autocapitalizationType, returnKeyType) = (.no, .no, .none, .go)
        contentMode = .redraw
    }

    required init?(coder: NSCoder) { nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        if bounds.width > 0, letters.room.size.width != bounds.width { letters.room.size.width = bounds.width }
    }

    override func draw(_ dirty: CGRect) {
        super.draw(dirty)
        guard text.isEmpty else { return }
        _ = hint.measure(in: bounds.width)
        hint.manager.drawGlyphs(forGlyphRange: hint.manager.glyphRange(for: hint.room), at: .zero)
    }
}

private struct LargeText: UIViewRepresentable {
    @Binding var words: String
    let hint: String, size: Double, most: Int, label: String, hugs: Bool, wants: Int
    let ink: Color, faint: Color
    let focused: (Bool) -> Void
    let enter: () -> Bool

    @MainActor final class Holder: NSObject, UITextViewDelegate {
        var of: LargeText
        var wants = 0
        init(_ of: LargeText) { self.of = of }
        func textViewDidBeginEditing(_ view: UITextView) { of.focused(true) }
        func textViewDidEndEditing(_ view: UITextView) { of.focused(false) }
        func textViewDidChange(_ view: UITextView) {
            of.words = view.text
            view.setNeedsDisplay()
        }
        func textView(_ view: UITextView, shouldChangeTextIn range: NSRange, replacementText new: String) -> Bool {
            if new == "\n" {
                if !of.enter() { view.resignFirstResponder() }
                return false
            }
            return view.text.utf16.count - range.length + new.utf16.count <= of.most
        }
    }

    func makeCoordinator() -> Holder { Holder(self) }

    func makeUIView(context: Context) -> LargeView {
        let view = LargeView(Letters())
        view.delegate = context.coordinator
        view.accessibilityLabel = label
        return view
    }

    func updateUIView(_ view: LargeView, context: Context) {
        context.coordinator.of = self
        let looks = view.letters.looks(size, PlatformColor(ink))
        if view.text != words, view.markedTextRange == nil { view.text = words }
        view.letters.storage.setAttributes(looks, range: NSRange(location: 0, length: view.letters.storage.length))
        view.typingAttributes = looks
        view.tintColor = PlatformColor(ink)
        view.hint.storage.setAttributedString(NSAttributedString(string: hint, attributes: view.hint.looks(size, PlatformColor(faint))))
        view.setNeedsDisplay()
        if wants != context.coordinator.wants {
            context.coordinator.wants = wants
            Task { view.becomeFirstResponder() }
        }
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView view: LargeView, context: Context) -> CGSize? {
        let room: Double = proposal.width.map { $0.isFinite ? max(1, Double($0)) : 1e6 } ?? 1e6, shown = view.text.isEmpty ? view.hint : view.letters, was = shown.room.size.width
        let found = shown.measure(in: room), wide = hugs || room == 1e6 ? min(room, max(6.697 * size, found.wide.rounded(.up) + 1)) : room
        if shown === view.letters { shown.room.size.width = was }
        return CGSize(width: wide, height: Double(found.lines) * size)
    }
}
#endif
