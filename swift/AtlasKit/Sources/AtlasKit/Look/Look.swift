import CoreText
import QuartzCore
import SwiftUI

#if os(macOS)
import AppKit
typealias PlatformView = NSView
typealias PlatformColor = NSColor
#else
import UIKit
typealias PlatformView = UIView
typealias PlatformColor = UIColor
#endif

extension Color {
    /// As the design system writes it: 0x050505, and how solid.
    init(_ hex: UInt32, _ solid: Double = 1) {
        self.init(.sRGB, red: Double(hex >> 16 & 255) / 255, green: Double(hex >> 8 & 255) / 255, blue: Double(hex & 255) / 255, opacity: solid)
    }
}

/// The design system's colours (`design/tokens.json`). A dressed page changes some of them for the whole window, so they
/// come through the environment.
struct Palette: Equatable, Sendable {
    var ground = Color(0x050505)
    var surface1 = Color(0x0e0e0e)
    var surface2 = Color(0x161616)
    var line = Color(0x2a2a2a)
    var lineStrong = Color(0x6a6a6a)
    var ink = Color(0xecebe7)
    var inkMuted = Color(0x9a9893)
    var inkFaint = Color(0x85837d)
    var inkInverse = Color(0x050505)
    var signal = Color(0xff4a2e)
    var bitperfect = Color(0x4fd6e8)
    var lab = Color(0xa8b86e)
    /// The small words of the bar.
    var barMuted = Color(0xa5a9b1)
    let barInk = Color(0xf0f1f3)
    /// Its signs, over colours too.
    let barSign = Color(0xa5a9b1)

    /// Behind which the colours of a cover flow (`app/ui/artist.css`, line 18).
    static let dressed = {
        var palette = Palette()
        palette.line = Color(0xffffff, 0x2e / 255.0)
        palette.lineStrong = Color(0xffffff, 0x7a / 255.0)
        (palette.inkMuted, palette.inkFaint, palette.barMuted) = (Color(0xe8e9eb), Color(0xe8e9eb), Color(0xe8e9eb))
        palette.surface2 = Color(0x050505, 0x5c / 255.0)
        return palette
    }()

    /// A small box in the light of a cover, whose keys look as they do on the page.
    static let boxed = {
        var palette = Palette()
        (palette.line, palette.lineStrong, palette.inkMuted) = (dressed.line, dressed.lineStrong, dressed.inkMuted)
        return palette
    }()
}

extension EnvironmentValues {
    @Entry var palette = Palette()
    /// The window's size, which much in the design goes by.
    @Entry var window = CGSize(width: 1280, height: 828)
    /// What the screen keeps for itself at its edges: the clock at the top, the line to swipe at the foot.
    @Entry var edges = EdgeInsets()
}

extension CGSize {
    /// A telephone held upright. The Mac's window is never as narrow, so nothing that goes by this changes there.
    var isSmall: Bool { width < Self.folds }
    #if os(macOS)
    static let folds = 600.0
    #else
    /// An iPad's window can have any width, and the three buttons in its corner take a part of the top. The narrowest iPad
    /// held upright has 744.
    static let folds = 744.0
    #endif
    /// What a page leaves free at its sides.
    var edge: Double { isSmall ? 16 : clamp(24, 0.031 * width, 66) }
}

/// The app's fonts, from its own files.
enum Face: String, CaseIterable, Sendable {
    case display = "AgencyFB-Bold", sans = "IBMPlexSans-Regular", sansMedium = "IBMPlexSans-Medium", sansSemi = "IBMPlexSans-SemiBold", mono = "IBMPlexMono-Regular"

    /// Makes the fonts known to this app, once.
    static let ready: Bool = {
        #if os(macOS)
        // The Mac makes letters thicker than they were drawn. Today's pages have that off, and so has this app, for itself.
        UserDefaults.standard.set(0, forKey: "AppleFontSmoothing")
        #endif
        let files = allCases.compactMap { Bundle.module.url(forResource: $0.rawValue, withExtension: "woff2", subdirectory: "Fonts") }
        for file in files { CTFontManagerRegisterFontsForURL(file as CFURL, .process, nil) }
        return files.count == allCases.count
    }()

    func font(_ size: Double) -> Font {
        Font(ct(size))
    }

    /// There is no italic among the app's files. The web view slants the upright one by 14 degrees, and so does this.
    func slanted(_ size: Double) -> Font {
        var slant = CGAffineTransform(a: 1, b: 0, c: tan(14 * .pi / 180), d: 1, tx: 0, ty: 0)
        return Font(CTFontCreateWithFontDescriptor(Face.all[self]!, size, &slant))
    }

    func ct(_ size: Double) -> CTFont {
        CTFontCreateWithFontDescriptor(Face.all[self]!, size, nil)
    }

    /// Each with what stands in for letters it does not have, in the order of `app/ui/tokens.css`: Japanese in the system's
    /// own font is narrower than in the one that would come by itself.
    nonisolated(unsafe) private static let all: [Face: CTFontDescriptor] = {
        _ = ready
        return Dictionary(uniqueKeysWithValues: allCases.map { face in
            let others: [CTFontDescriptor] = switch face {
            case .display: ["ArialNarrow-Bold", "Helvetica-Bold"].map { CTFontDescriptorCreateWithNameAndSize($0 as CFString, 0) }
            case .mono: [CTFontCopyFontDescriptor(CTFontCreateUIFontForLanguage(.userFixedPitch, 0, nil)!)]
            default: systems(face == .sansSemi ? 0.3 : face == .sansMedium ? 0.23 : 0)
            }
            return (face, CTFontDescriptorCreateWithAttributes([kCTFontNameAttribute: face.rawValue, kCTFontCascadeListAttribute: others] as CFDictionary))
        })
    }()

    /// The system's own faces for scripts these fonts lack. Naming the system font is not enough: its Chinese and Japanese
    /// letters then come from the wider fonts for everybody.
    private static func systems(_ weight: Double) -> [CTFontDescriptor] {
        let system = CTFontDescriptorCreateCopyWithAttributes(CTFontCopyFontDescriptor(CTFontCreateUIFontForLanguage(.system, 0, nil)!), [kCTFontTraitsAttribute: [kCTFontWeightTrait: weight]] as CFDictionary)
        let font = CTFontCreateWithFontDescriptor(system, 20, nil)
        return ["夜", "の", "한"].map { CTFontCopyFontDescriptor(CTFontCreateForString(font, $0 as CFString, CFRange(location: 0, length: 1))) } + [system]
    }

    /// How high the system makes a line of it: it rounds what stands above the letters' foot, and what hangs below.
    func high(_ size: Double) -> Double {
        let font = ct(size)
        return CTFontGetAscent(font).rounded() + CTFontGetDescent(font).rounded() + CTFontGetLeading(font).rounded()
    }
}

extension View {
    /// Text as CSS sets it: a line is as high as it is told to be, and tracking is a part of the size.
    @ViewBuilder func type(_ face: Face, _ size: Double, line: Double, tracking: Double = 0) -> some View {
        let more = line - face.high(size), set = font(face.font(size)).tracking(tracking * size)
        if more < 0, #available(macOS 26, iOS 26, *) {
            // Lines closer than the font has them. The system takes all of it off above the letters; CSS takes half below.
            // Padding and not an offset, so that what stands on the letters' foot goes with it.
            set.lineHeight(.exact(points: line)).padding(.top, more / 2).padding(.bottom, -more / 2)
        } else {
            set.lineSpacing(max(0, more)).padding(.vertical, more / 2)
        }
    }

    func label() -> some View { type(.mono, 11, line: 14, tracking: 0.12).textCase(.uppercase) }
    func data() -> some View { type(.mono, 12, line: 16) }
    func small() -> some View { type(.sans, 12, line: 16) }
    func bodyText() -> some View { type(.sans, 14, line: 20) }
}

func clamp(_ least: Double, _ wanted: Double, _ most: Double) -> Double { max(least, min(wanted, most)) }

/// "41 min", "2 h 5 min".
func longClock(_ seconds: Double) -> String {
    let minutes = Int((seconds / 60).rounded())
    return minutes < 60 ? "\(minutes) min" : "\(minutes / 60) h \(minutes % 60) min"
}

/// "3:41". Rounded down, and minutes never turn into hours.
func clock(_ seconds: Double) -> String {
    guard seconds.isFinite else { return "unknown" }
    let whole = Int(max(0, seconds))
    return "\(whole / 60):\(whole % 60 < 10 ? "0" : "")\(whole % 60)"
}

/// Changes layers at once: the system would have each change fade.
@MainActor func withoutActions(_ change: () -> Void) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    change()
    CATransaction.commit()
}

extension Binding where Value == Bool {
    /// True for as long as something is done: its key rests meanwhile.
    @MainActor func during(_ act: @escaping () async -> Void) {
        wrappedValue = true
        Task {
            await act()
            wrappedValue = false
        }
    }
}

#if os(macOS)
typealias PlatformHosted = NSViewRepresentable
#else
typealias PlatformHosted = UIViewRepresentable
#endif

/// A view of AppKit or UIKit in a page, made and changed the same way on both.
@MainActor protocol HostedView: PlatformHosted where Coordinator == Void {
    associatedtype Hosted: PlatformView
    func make() -> Hosted
    func update(_ view: Hosted)
    /// The page let go of it.
    static func ends(_ view: Hosted)
}

extension HostedView {
    static func ends(_ view: Hosted) {}
    #if os(macOS)
    func makeNSView(context: Context) -> Hosted { make() }
    func updateNSView(_ view: Hosted, context: Context) { update(view) }
    static func dismantleNSView(_ view: Hosted, coordinator: Void) { ends(view) }
    #else
    func makeUIView(context: Context) -> Hosted { make() }
    func updateUIView(_ view: Hosted, context: Context) { update(view) }
    static func dismantleUIView(_ view: Hosted, coordinator: Void) { ends(view) }
    #endif
}

/// A view that is told when it can be seen and when not: behind other windows on the Mac, or with the app put aside on iOS. It gets
/// no presses on the Mac.
class SeenView: PlatformView {
    /// It came to light or went out of it, or into another window.
    func sightChanged() {}

    #if os(macOS)
    final var isSeen: Bool { window?.occlusionState.contains(.visible) ?? false }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        if let window { NotificationCenter.default.addObserver(self, selector: #selector(seen), name: NSWindow.didChangeOcclusionStateNotification, object: window) }
        sightChanged()
    }
    #else
    final var isSeen: Bool { window != nil && !Sight.shared.isOut }
    override func didMoveToWindow() {
        super.didMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        if window != nil { NotificationCenter.default.addObserver(self, selector: #selector(seen), name: Sight.changed, object: nil) }
        sightChanged()
    }
    #endif
    @objc private func seen() { sightChanged() }
}
