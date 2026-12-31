import SwiftUI

/// A key that is a sign, not a word. What it is stands in its tooltip and is read out. Nothing about it changes slowly.
struct SignKey: View {
    let sign: String
    let words: String
    var can = true
    var on = false
    var main = false
    var size = CGSize(width: 36, height: 36)
    var icon = 16.0
    /// How a key that is on looks: its ring and its fill.
    var ring = Color(0xffffff, 0x36 / 255.0), fill = Color(0xffffff, 0x0b / 255.0)
    /// The sign's colour at rest.
    var rests: Color?
    /// A line that is always round it, and the ground of a main key where it is not the ink.
    var rim: Color?, ground: Color?
    /// The ground of a main key that is pointed at, over a ground of its own.
    var hoverGround: Color?
    /// What lies under one that is not on.
    var floor = Color.clear
    let press: () -> Void

    @Environment(\.palette) private var palette
    @Environment(\.keyRound) private var round
    @Environment(\.keyGlow) private var glow
    @State private var hovered = false
    @Environment(\.isSlidOver) private var slidOver
    @FocusState private var focused: Bool

    private var glows: Color? { Refresh.isOn && hovered && can && !main ? glow : nil }

    private var shape: KeyShape { KeyShape(round: Refresh.isOn && !main ? round.map(Refresh.round) : nil) }
    private var colour: Color {
        if main { return palette.inkInverse }
        if !can { return palette.inkFaint }
        return slidOver ?? on || slidOver == nil && glows != nil ? palette.ink : rests ?? palette.barSign
    }
    private var body_: Color { main ? (can ? (hovered ? hoverGround : nil) ?? ground ?? (hovered ? .white : palette.ink) : palette.inkFaint) : on ? fill : glows ?? floor }
    private var edge: Color { if let rim { return hovered && can ? palette.ink : rim }
        return on && !main ? ring : hovered && can && glows == nil ? palette.lineStrong : .clear }

    var body: some View {
        Button(action: press) {
            SignView(name: sign, size: icon)
                .foregroundStyle(colour)
                .frame(width: size.width, height: size.height)
                .background(body_, in: shape)
                .overlay { shape.strokeBorder(edge) }
                .contentShape(shape)
        }
        .buttonStyle(KeyStyle())
        .disabled(!can)
        .focused($focused)
        .focusEffectDisabled()
        .keyRing(focused) { shape.inset(by: -2.5).stroke(palette.ink) }
        .onHover { hovered = $0 }
        .hand(can)
        .help(words)
        .accessibilityLabel(words)
    }
}

/// Only what it shows, without the system's own fading when it is pressed.
struct Plain: ButtonStyle {
    #if os(iOS)
    /// What a finger presses gives way a little. The Mac has the pointer for that.
    func makeBody(configuration: Configuration) -> some View { Given(isPressed: configuration.isPressed) { configuration.label } }

    struct Given<Label: View>: View {
        let isPressed: Bool
        @ViewBuilder let label: Label
        @Environment(\.accessibilityReduceMotion) private var calm
        var body: some View {
            label.opacity(isPressed ? 0.72 : 1).scaleEffect(isPressed && !calm ? 0.975 : 1).animation(.spring(duration: isPressed ? 0.12 : 0.3, bounce: 0.2), value: isPressed)
        }
    }
    #else
    func makeBody(configuration: Configuration) -> some View { configuration.label }
    #endif
}

/// A word in brackets: [ Follow ].
struct BracketKey: View {
    let words: String
    var can = true
    var on = false
    /// Closer letters and less room, where several stand in a narrow place.
    var isTight = false
    /// It takes something away.
    var isRed = false
    /// Its words are cut where there is no room for them.
    var shrinks = false
    var high = 32.0, side = 13.0
    /// The one key a page is about.
    var isLarge = false
    /// How wide it is at the least.
    var least = 0.0
    var edge: Color?
    /// What it lies on where a picture is under it. Pointed at, only its edge changes then.
    var ground: Color?
    let press: () -> Void
    @Environment(\.palette) private var palette
    @Environment(\.keysAreBare) private var bare
    @Environment(\.accessibilityReduceMotion) private var calm
    @State private var hovered = false

    var body: some View {
        let isBare = bare && Refresh.isOn
        let mark = isRed ? Color(0x0a0a0a, 0x99 / 255.0) : on ? palette.inkInverse : palette.inkFaint, ink = isRed ? Color(0x0a0a0a) : on ? palette.inkInverse : can ? palette.ink : palette.inkFaint
        Button(action: press) {
            (isBare ? Text(words).foregroundStyle(ink) : Text("[ ").foregroundStyle(mark) + Text(words).foregroundStyle(ink) + Text(" ]").foregroundStyle(mark))
                .type(.mono, isLarge ? 12 : 11, line: isLarge ? 16 : 14, tracking: isTight ? 0.06 : 0.12).textCase(.uppercase).lineLimit(1)
                .padding(.horizontal, isLarge ? 17 : isTight ? 10 : side).padding(.vertical, isLarge ? 12 : isTight ? 8 : (high - 14) / 2)
                .frame(minWidth: least > 0 ? least : nil, minHeight: isBare ? 32 : nil)
                .background(isRed ? (hovered ? Color(0xff6a52) : palette.signal) : on ? palette.ink : ground ?? (hovered && can ? palette.surface2 : .clear))
                .edged(isBare ? .card : .key, isRed ? palette.signal : ground != nil && hovered && can ? .white : edge ?? palette.lineStrong)
                .contentShape(.rect)
                .animation(isBare && !calm ? Refresh.press : nil, value: hovered)
        }
        .buttonStyle(KeyStyle())
        .disabled(!can)
        .onHover { hovered = $0 }
        .hand(can)
        .fixedSize(horizontal: !shrinks, vertical: true)
        .accessibilityLabel(words)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Red at rest, and filled when it is pointed at: it takes something away.
struct RedKey: View {
    let sign: String, words: String, can: Bool
    var size = 32.0
    var hasRing = true
    let press: () -> Void
    @State private var points = false
    /// While somebody slides along the keys, the glass says which one is meant.
    @Environment(\.isSlidOver) private var slidOver
    private var hovered: Bool { points && slidOver == nil }
    @Environment(\.palette) private var palette
    @Environment(\.keyRound) private var round

    var body: some View {
        let shape = KeyShape(round: Refresh.isOn ? round.map(Refresh.round) : nil)
        Button(action: press) {
            SignView(name: sign, size: 14)
                .foregroundStyle(!can ? palette.ink : hovered ? Color(0x0a0a0a) : palette.signal)
                .frame(width: size, height: size)
                .background(hovered && can ? palette.signal : .clear, in: shape)
                .overlay { if hasRing || hovered { shape.strokeBorder(!can ? palette.line : hovered ? palette.signal : palette.signal.opacity(0.45)) } }
                .contentShape(shape)
        }
        .buttonStyle(KeyStyle())
        .disabled(!can)
        .onHover { points = $0 }
        .hand(can)
        .help(words)
        .accessibilityLabel(words)
    }
}

/// A small word with a line round it.
struct MiniKey: View {
    let words: String
    let press: () -> Void
    @Environment(\.palette) private var palette
    @State private var hovered = false

    var body: some View {
        Button(action: press) {
            Text(words).type(.mono, 10, line: 14, tracking: 0.08).textCase(.uppercase).lineLimit(1)
                .foregroundStyle(hovered ? palette.ink : palette.inkMuted)
                .padding(.horizontal, 9).padding(.vertical, 3)
                .edged(.key, hovered ? palette.lineStrong : palette.line)
                .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
        .fixedSize()
    }
}

/// A small square key with a sign: at the end of a row, and in the header.
struct BoxKey: View {
    let sign: String
    let words: String
    var size = CGSize(width: 32, height: 28)
    var on = false
    var can = true
    var icon = 14.0
    /// The sign and the line round it, at rest and pointed at, and the ground when pointed at.
    var ink: Color?, edge: Color?, hoverEdge: Color?, hoverGround = Color.clear
    let press: () -> Void
    @Environment(\.palette) private var palette
    @Environment(\.keyRound) private var round
    @Environment(\.accessibilityReduceMotion) private var calm
    @State private var points = false
    @Environment(\.isSlidOver) private var slidOver
    private var hovered: Bool { points && slidOver == nil }
    @FocusState private var focused: Bool

    var body: some View {
        let corner = Refresh.corner(3, round ?? .key)
        Button(action: press) {
            SignView(name: sign, size: icon)
                .foregroundStyle(on ? palette.inkInverse : !can ? palette.inkFaint : hovered ? palette.ink : ink ?? palette.inkMuted)
                .frame(width: size.width, height: size.height)
                .background(on ? palette.ink : hovered && can ? hoverGround : .clear, in: .rect(cornerRadius: corner, style: Refresh.now(.circular, .continuous)))
                .overlay { RoundedRectangle(cornerRadius: corner, style: Refresh.now(.circular, .continuous)).strokeBorder(on ? palette.ink : hovered && can ? hoverEdge ?? palette.lineStrong : edge ?? palette.line) }
                .contentShape(.rect)
                .animation(Refresh.isOn && !calm ? Refresh.press : nil, value: [hovered, on])
        }
        .buttonStyle(KeyStyle())
        .disabled(!can)
        .refreshed {
            $0.focused($focused).focusEffectDisabled()
                .keyRing(focused) { RoundedRectangle(cornerRadius: corner + 2.5, style: .continuous).inset(by: -2.5).stroke(palette.ink) }
        }
        .onHover { points = $0 }
        .hand(can)
        .help(words)
        .accessibilityLabel(words)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Words that lead somewhere: underlined when pointed at, or always lined and lighter when pointed at.
struct LinkWords: View {
    let words: String
    let can: Bool
    var isLined = false
    /// Its colour when nobody points at it, where it is lined.
    var ink: Color?
    /// How far above and below its words a press counts, where the line stays as low as it is.
    var reach = 0.0
    /// Goes over more than one line where it has to.
    var wraps = false
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            Group { if isLined, can, wraps { Text(words).underline(color: palette.lineStrong).foregroundStyle(hovered ? palette.ink : ink ?? palette.inkMuted).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true) } else if isLined, can {
                Text(words).lineLimit(1).truncationMode(.tail).foregroundStyle(hovered ? palette.ink : ink ?? palette.inkMuted)
                    .overlay(alignment: .bottom) { Rectangle().fill(palette.lineStrong).frame(height: 1).offset(y: 1) }
            } else { Text(words).underline(hovered && can).lineLimit(1).truncationMode(.tail) } }
                .padding(.vertical, reach).contentShape(.rect)
        }
            .buttonStyle(Plain())
            .disabled(!can)
            .onHover { hovered = $0 }
            .hand(can)
            .padding(.vertical, -reach)
    }
}

extension View {
    /// The pointing hand, where there is a pointer.
    @ViewBuilder func hand(_ can: Bool = true) -> some View {
        #if os(macOS)
        pointerStyle(can ? .link : nil)
        #else
        self
        #endif
    }

    /// The open hand over what can be pulled.
    @ViewBuilder func grab(_ can: Bool) -> some View {
        #if os(macOS)
        pointerStyle(can ? .grabIdle : nil)
        #else
        self
        #endif
    }

    /// Calls `press` for a press anywhere outside this view, which does what it does all the same. `also` is something that
    /// hangs out of it and counts as a part of it.
    func pressedOutside(_ on: Bool, also: CGRect = .null, _ press: @escaping () -> Void) -> some View { background { if on { Outside(also: also, press: press) } } }

    /// A list that opens under this. A press anywhere else shuts it.
    func under(isOpen: Bool, gap: Double = 4, at side: HorizontalAlignment = .leading, shut: @escaping () -> Void, @ViewBuilder _ list: @escaping () -> some View) -> some View { modifier(Under(isOpen: isOpen, gap: gap, side: side, shut: shut, list: list)) }
}

private struct Under<List: View>: ViewModifier {
    let isOpen: Bool
    let gap: Double
    let side: HorizontalAlignment
    let shut: () -> Void
    @ViewBuilder let list: () -> List
    @State private var key = CGSize.zero
    @State private var size = CGSize.zero

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGSize.self, of: \.size) { key = $0 }
            .overlay(alignment: Alignment(horizontal: side, vertical: .top)) {
                if isOpen {
                    list().fixedSize().onGeometryChange(for: CGSize.self, of: \.size) { size = $0 }.offset(y: key.height + gap)
                        .transition(.offset(y: -4).combined(with: .opacity).animation(.easeOut(duration: 0.16)))
                }
            }
            .pressedOutside(isOpen, also: CGRect(origin: CGPoint(x: side == .trailing ? key.width - size.width : 0, y: key.height), size: CGSize(width: size.width, height: size.height + gap)), shut)
    }
}

#if os(macOS)
private struct Outside: NSViewRepresentable {
    let also: CGRect
    let press: () -> Void
    final class Watch: NSView {
        var also = CGRect.null
        var press: () -> Void = {}
        override var isFlipped: Bool { true }
        private var watch: Any?
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if window == nil { stop() } else if watch == nil {
                watch = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] event in
                    if let self, event.window !== self.window || !self.holds(self.convert(event.locationInWindow, from: nil)) { let press = self.press
                        Task { @MainActor in press() }
                    }
                    return event
                }
            }
        }
        private func holds(_ point: CGPoint) -> Bool { bounds.contains(point) || also.contains(point) }
        func stop() {
            if let watch { NSEvent.removeMonitor(watch) }
            watch = nil
        }
    }
    func makeNSView(context: Context) -> Watch { Watch() }
    func updateNSView(_ view: Watch, context: Context) { (view.also, view.press) = (also, press) }
    static func dismantleNSView(_ view: Watch, coordinator: ()) { view.stop() }
}
#else
private struct Outside: UIViewRepresentable {
    let also: CGRect
    let press: () -> Void
    final class Watch: UIView, UIGestureRecognizerDelegate {
        var also = CGRect.null
        var press: () -> Void = {}
        private var tap: UITapGestureRecognizer?
        override func didMoveToWindow() {
            super.didMoveToWindow()
            if let tap { tap.view?.removeGestureRecognizer(tap) }
            guard let window else { return }
            let tap = UITapGestureRecognizer(target: self, action: #selector(pressed))
            tap.cancelsTouchesInView = false
            window.addGestureRecognizer(tap)
            self.tap = tap
            NotificationCenter.default.removeObserver(self)
            NotificationCenter.default.addObserver(self, selector: #selector(slid), name: Slide.begins, object: nil)
        }
        /// A finger that slides along keys is no tap.
        @objc private func slid() { press() }
        @objc private func pressed(_ tap: UITapGestureRecognizer) { if !bounds.contains(tap.location(in: self)), !also.contains(tap.location(in: self)) { press() } }
    }
    func makeUIView(context: Context) -> Watch { Watch() }
    func updateUIView(_ view: Watch, context: Context) { (view.also, view.press) = (also, press) }
}
#endif
