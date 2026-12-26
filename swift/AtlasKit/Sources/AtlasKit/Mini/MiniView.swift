#if os(macOS)
import SwiftUI

/// What is on the mini player, in its two forms (`app/ui/mini.css`). Every place on it is a number, as the window is
/// always one of two sizes.
struct MiniView: View {
    let app: AppModel
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let mini = app.mini, isTall = mini.place.shape == .cover, size = mini.place.shape.size, song = mini.song, can = mini.can
        ZStack(alignment: .topLeading) {
            MiniLight(covers: app.covers, cover: song?.cover, goes: mini.goes)
            ZStack(alignment: .topLeading) {
                MiniCover(app: app, cover: song?.cover, album: song?.album_id, goes: mini.goes).at(0, 0, isTall ? 300 : 104, isTall ? 300 : 104)
                MiniWords(song: song, isTall: isTall).at(isTall ? 16 : 119, isTall ? 300 : 5, isTall ? 242 : 191, isTall ? 50 : 46)
                key("previous", "Previous", can.previous) { mini.press(.previous) }.at(isTall ? 93 : 111, isTall ? 370 : 53, 30, 30)
                key(mini.goes ? "pause" : "play", mini.goes ? "Pause" : "Play", can.play, main: isTall ? 38 : 34) { mini.press(.play) }.at(isTall ? 131 : 142.5, isTall ? 366 : 51, isTall ? 38 : 34, isTall ? 38 : 34)
                key("next", "Next", can.next) { mini.press(.next) }.at(isTall ? 177 : 183, isTall ? 370 : 53, 30, 30)
                key(song?.loved == true ? "loved" : "love", song?.loved == true ? "Loved. Press to take it back" : "Love", can.love) { mini.press(.love) }.at(isTall ? 261 : 312, isTall ? 310 : 53, 30, 30)
                MiniLine(mini: mini, isTall: isTall)
                small(mini.place.pinned ? "pinned" : "pin", mini.place.pinned ? "Pinned: it stays when you hide ATLAS. Press to let it go" : "Pin: it stays when you hide ATLAS", on: mini.place.pinned, onCover: isTall, mini.pin).at(isTall ? 10 : 315, isTall ? 10 : 9, 24, 24)
                small("out", "Close the mini player", onCover: isTall, mini.close).at(isTall ? 266 : 346, isTall ? 10 : 9, 24, 24)
                small(isTall ? "shrink" : "whole", isTall ? "Smaller" : "Larger, with the cover") { mini.turn(calm: calm) }.at(isTall ? 11 : 346, isTall ? 373 : 40, 24, 24)
                small("popBack", "Back to ATLAS", mini.back).at(isTall ? 265 : 346, isTall ? 373 : 71, 24, 24)
            }
            .opacity(mini.isTurning ? 0 : 1)
            .animation(calm ? nil : .easeOut(duration: mini.isTurning ? 0.1 : 0.16), value: mini.isTurning)
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .foregroundStyle(Color(0xf6f6f4))
        .monospacedDigit()
        .clipShape(.rect(cornerRadius: 20))
        // The edge of the window, so that it stands out from a dark one behind it.
        .overlay { RoundedRectangle(cornerRadius: 20).strokeBorder(Color(0xffffff, 0x2e / 255.0)).allowsHitTesting(false) }
        .contentShape(.rect(cornerRadius: 20))
        // The window is moved by anything on it that is not a key.
        .gesture(WindowDragGesture())
        .allowsWindowActivationEvents(true)
        .ignoresSafeArea()
        .environment(\.colorScheme, .dark)
    }

    private func key(_ sign: String, _ words: String, _ can: Bool, main: Double = 0, _ press: @escaping () -> Void) -> some View { MiniSign(sign: sign, words: words, can: can, size: main > 0 ? main : 30, icon: 15, look: main > 0 ? .main : .plain, press: press) }
    private func small(_ sign: String, _ words: String, on: Bool = false, onCover: Bool = false, _ press: @escaping () -> Void) -> some View { MiniSign(sign: sign, words: words, size: 24, icon: 12, look: on ? .on : onCover ? .onCover : .small, press: press).accessibilityAddTraits(on ? .isSelected : []) }
}

private extension View {
    func at(_ x: Double, _ y: Double, _ wide: Double, _ high: Double) -> some View { frame(width: wide, height: high).offset(x: x, y: y) }
}

private struct MiniSign: View {
    enum Look { case plain, main, small, on, onCover }
    let sign: String, words: String
    var can = true
    let size: Double, icon: Double, look: Look
    let press: () -> Void
    @State private var hovered = false
    @FocusState private var focused: Bool

    var body: some View {
        let isFull = look == .main || look == .on, points = hovered && can
        let ink = isFull ? Color(0x0a0a0a) : !can ? Color(0xffffff, 0x59 / 255.0) : look == .small && !hovered ? Color(0xffffff, 0xc2 / 255.0) : look == .plain ? Color(0xf6f6f4) : .white
        let ground = look == .main ? !can ? Color(0xffffff, 0x59 / 255.0) : hovered ? .white : Color(0xf6f6f4) : look == .on ? Color(0xf6f6f4) : look == .onCover ? Color(0x050505, 0xa6 / 255.0) : .clear
        Button(action: press) { SignView(name: sign, size: icon) }
            .buttonStyle(Pressed(ink: ink, ground: ground, edge: points ? Color(0xffffff, 0x66 / 255.0) : .clear, size: size, shows: !isFull && can))
            .disabled(!can)
            .focused($focused).focusEffectDisabled()
            .overlay { if focused { Circle().inset(by: -1.5).stroke(.white) } }
            .onHover { hovered = $0 }
            .hand(can)
            .help(words).accessibilityLabel(words)
    }

    private struct Pressed: ButtonStyle {
        let ink: Color, ground: Color, edge: Color, size: Double, shows: Bool
        func makeBody(configuration: Configuration) -> some View {
            configuration.label.foregroundStyle(ink).frame(width: size, height: size)
                .background(configuration.isPressed && shows ? Color(0xffffff, 0x2e / 255.0) : ground, in: .circle)
                .overlay { Circle().strokeBorder(edge) }
                .contentShape(.circle)
        }
    }
}

/// Another song comes over the one before, which goes while it comes.
private struct MiniWords: View {
    let song: Song?
    let isTall: Bool
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let title = song.map { $0.title.flatMap { $0.isEmpty ? nil : $0 } ?? "No title" } ?? "Nothing is playing", artist = song?.artist ?? ""
        ZStack {
            VStack(alignment: .leading, spacing: 1) {
                Text(title).type(.sansSemi, isTall ? 15 : 14, line: isTall ? 20 : 19, tracking: -0.012).lineLimit(1)
                if !artist.isEmpty { Text(artist).type(.sans, isTall ? 13 : 12, line: isTall ? 17 : 16).foregroundStyle(Color(0xffffff, 0xc2 / 255.0)).lineLimit(1) }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            .contentShape(.rect)
            .help([title, artist, song?.album ?? ""].filter { !$0.isEmpty && song != nil }.joined(separator: "\n"))
            .id("\(song?.id ?? "") \(title) \(artist)")
            .transition(calm ? .identity : .asymmetric(insertion: .opacity.animation(.easeInOut(duration: 0.42)), removal: .opacity.animation(.easeOut(duration: 0.25))))
        }
        .animation(calm ? nil : .default, value: "\(song?.id ?? "") \(title) \(artist)")
        .accessibilityElement(children: .combine)
    }
}

/// The cover, and its moving one over it. The one before lies under a new one until that is there whole. One that can't be
/// had leaves an empty sleeve.
private struct MiniCover: View {
    let app: AppModel
    let cover: String?, album: String?
    let goes: Bool
    @State private var shown: (path: String?, picture: CGImage?, turn: Int) = (nil, nil, 0)
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let path = Covers.path(cover, "1200")
        ZStack {
            ZStack {
                Color(0x050505, 0x4d / 255.0)
                if let picture = shown.picture { Image(decorative: picture, scale: 1).resizable().interpolation(.high).scaledToFill() } else { SignView(name: "songs", size: 26).foregroundStyle(Color(0xffffff, 0x73 / 255.0)) }
            }
            .id(shown.turn)
            .transition(calm ? .identity : .asymmetric(insertion: .opacity.animation(.easeInOut(duration: 0.42)), removal: .opacity.animation(.linear(duration: 0.01).delay(0.42))))
            if let album, shown.path == path, path != nil { MovingSmall(app: app, album: album, stays: true, isApart: true, goes: goes) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .clipped()
        .accessibilityHidden(true)
        .task(id: path) {
            var found: CGImage?
            if let path { found = app.covers.here(path) }
            if found == nil, let path { found = await app.covers.picture(path) }
            guard !Task.isCancelled else { return }
            withAnimation(calm ? nil : .default) { shown = (path, found, shown.turn + 1) }
        }
    }
}

/// Where the song is. The line is thin and easy to hit. While it is held it shows where the hand is, and the music goes on.
private struct MiniLine: View {
    let mini: MiniModel
    let isTall: Bool
    @State private var held: Double?
    @State private var hand = LineHand()

    var body: some View {
        let length = mini.length, at = min(held ?? mini.at, max(length, 0)), can = mini.jumps && length >= 1, x = isTall ? 54.0 : 119, wide = isTall ? 192.0 : 223
        let part = length > 0 ? min(1, max(0, (held ?? mini.at) / length)) : 0
        ZStack(alignment: .topLeading) {
            ZStack(alignment: .leading) {
                Rectangle().fill(Color(0xffffff, 0x4d / 255.0)).frame(height: 3)
                Rectangle().fill(Color(0xf6f6f4)).frame(width: part * wide, height: 3)
            }
            .frame(maxHeight: .infinity)
            .contentShape(.rect)
            .gesture(DragGesture(minimumDistance: 0).onChanged { if !hand.isLost($0.startLocation) { held = place($0.location.x, wide, length) } }.onEnded { _ in
                if let held { mini.jump(to: held) }
                held = nil
                hand.ends()
            }, isEnabled: can)
            .hand(can)
            .accessibilityElement().accessibilityLabel("Where in the song").accessibilityValue("\(clock(at)) of \(clock(length))")
            .accessibilityAdjustableAction { step in if can { mini.jump(to: mini.at + (step == .increment ? 5 : -5)) } }
            .at(x, isTall ? 350 : 85, wide, 14)
            Group {
                if isTall {
                    HStack { time(clock(at)); Spacer(minLength: 0); time(clock(length)) }.at(16, 350, 268, 14)
                } else {
                    // A song of an hour or more says only where it is: there is no room for both.
                    time(length >= 3600 ? clock(at) : "\(clock(at)) / \(clock(length))").at(210, 61, 100, 14)
                }
            }
            .allowsHitTesting(false)
        }
        // Something else has come while it was held, or it can't be moved any more.
        .onChange(of: mini.shown) { lets() }
        .onChange(of: can) { if !can { lets() } }
    }

    private func lets() {
        if held != nil { hand.loses() }
        held = nil
    }
    private func time(_ words: String) -> some View { Text(words).type(.mono, 10.5, line: 14).foregroundStyle(Color(0xffffff, 0xc2 / 255.0)).fixedSize() }
    private func place(_ x: Double, _ wide: Double, _ length: Double) -> Double { (min(1, max(0, x / wide)) * length.rounded(.down)).rounded() }
}

/// The colours of the cover drift past each other behind it all, and stand still while the music does.
private struct MiniLight: View {
    let covers: Covers
    let cover: String?
    let goes: Bool
    @State private var shades: Colours.Shades?
    @State private var lit = 0
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        ZStack {
            MiniLights(shades: shades, goes: goes, calm: calm).id(lit)
                .transition(calm ? .identity : .asymmetric(insertion: .opacity.animation(.easeInOut(duration: 0.42)), removal: .opacity.animation(.linear(duration: 0.01).delay(0.42))))
            // Under the words and the keys it is a little darker.
            Color(0x050505, 0x47 / 255.0)
        }
        .accessibilityHidden(true)
        // Until the new colours are known, those of the song before stay.
        .task(id: cover) {
            var found: Colours.Shades?
            if let cover, !cover.isEmpty { found = await covers.shades([cover]) }
            guard !Task.isCancelled, found != shades else { return }
            withAnimation(calm ? nil : .default) { (shades, lit) = (found, lit + 1) }
        }
    }
}

private struct MiniLights: NSViewRepresentable {
    let shades: Colours.Shades?
    let goes: Bool, calm: Bool

    func makeNSView(context: Context) -> Lights { Lights(shades) }
    func updateNSView(_ view: Lights, context: Context) { (view.isCalm, view.goes) = (calm, goes) }

    /// The system moves them, and this app does nothing for it.
    final class Lights: NSView {
        private static let spots: [(x: Double, y: Double, long: Double)] = [(0.18, 0.1, 23), (0.82, 0.24, 29), (0.34, 0.94, 26), (0.96, 0.88, 34), (0.58, 0.44, 31)]
        private var lights: [CAGradientLayer] = []
        private var room = CGSize.zero
        var isCalm = false { didSet { if isCalm != oldValue { drift() } } }
        /// Paused, each stops where it is.
        var goes = true {
            didSet {
                guard goes != oldValue else { return }
                for light in lights {
                    if goes {
                        let stood = light.timeOffset
                        (light.speed, light.timeOffset, light.beginTime) = (1, 0, 0)
                        light.beginTime = light.convertTime(CACurrentMediaTime(), from: nil) - stood
                    } else {
                        let now = light.convertTime(CACurrentMediaTime(), from: nil)
                        (light.speed, light.timeOffset) = (0, now)
                    }
                }
            }
        }

        init(_ shades: Colours.Shades?) {
            super.init(frame: .zero)
            wantsLayer = true
            layer!.masksToBounds = true
            layer!.backgroundColor = shades.map { Self.colour($0.ground, 1) } ?? CGColor(srgbRed: 0x12 / 255, green: 0x13 / 255, blue: 0x14 / 255, alpha: 1)
            for shine in shades?.shines.prefix(Self.spots.count) ?? [] {
                let light = CAGradientLayer()
                light.type = .radial
                (light.startPoint, light.endPoint) = (CGPoint(x: 0.5, y: 0.5), CGPoint(x: 1, y: 1))
                (light.colors, light.locations) = ([1, 0.6, 0.18, 0].map { Self.colour(shine, $0) }, [0, 0.38, 0.72, 1])
                layer!.addSublayer(light)
                lights.append(light)
            }
        }
        required init?(coder: NSCoder) { nil }
        private static func colour(_ one: SIMD3<UInt8>, _ much: Double) -> CGColor { CGColor(srgbRed: Double(one.x) / 255, green: Double(one.y) / 255, blue: Double(one.z) / 255, alpha: much) }

        override var isFlipped: Bool { true }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); drift() }
        override func layout() {
            super.layout()
            guard bounds.size != room else { return }
            room = bounds.size
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            let side = 0.9 * max(room.width, room.height)
            for (light, spot) in zip(lights, Self.spots) { (light.bounds.size, light.position) = (CGSize(width: side, height: side), CGPoint(x: spot.x * room.width, y: spot.y * room.height)) }
            CATransaction.commit()
            drift()
        }

        private func drift() {
            let most = max(room.width, room.height)
            for (light, spot) in zip(lights, Self.spots) {
                light.removeAnimation(forKey: "drift")
                guard !isCalm, window != nil, most > 0 else { continue }
                func at(_ x: Double, _ y: Double, _ size: Double) -> CATransform3D { CATransform3DScale(CATransform3DMakeTranslation(x * most, y * most, 0), size, size, 1) }
                let moves = CABasicAnimation(keyPath: "transform")
                (moves.fromValue, moves.toValue) = (at(-0.16, 0.09, 0.92), at(0.18, -0.11, 1.12))
                (moves.duration, moves.autoreverses, moves.repeatCount) = (spot.long, true, .infinity)
                moves.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
                // Light this soft needs no more, and the chip rests in between.
                moves.preferredFrameRateRange = CAFrameRateRange(minimum: 10, maximum: 30, preferred: 30)
                light.add(moves, forKey: "drift")
            }
        }
    }
}
#endif
