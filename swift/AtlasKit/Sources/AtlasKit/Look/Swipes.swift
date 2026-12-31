import SwiftUI

/// How far a row is pulled aside, and what that does. To the right two keys come out from under it: the song goes to the end of
/// the queue, or is the next one. Left there it stays open, and pulled on it is the next one at once. To the left it gets a heart,
/// or gives it back.
struct Swipe: Equatable {
    enum Does: Equatable { case keys, next, love }
    /// From here on it counts once the finger is lifted. `rests` is where it stays open.
    static let counts = 72.0, opens = 56.0, rests = 146.0, next = 236.0
    var far = 0.0

    var does: Does? { far == 0 ? nil : far < 0 ? .love : far < Self.next ? .keys : .next }
    var isEnough: Bool { far < 0 ? -far >= Self.counts : far >= Self.opens }

    /// Where the row stands under a finger that is this far: with it at first, and past the last place where it counts more and
    /// more slowly.
    static func far(_ finger: Double) -> Double {
        let last = finger < 0 ? counts : next, over = abs(finger) - last
        return over <= 0 ? finger : (finger < 0 ? -1 : 1) * (last + 40 * (1 - exp(-over / 90)))
    }

    /// How far in from the left edge the way back begins. An iPad is held with more of the hand, and its pages begin further in.
    static func edge(_ isSmall: Bool) -> Double { isSmall ? 20 : 44 }

    /// Sideways, and not begun at the very edge, where the way back is.
    static func isMeant(_ speed: CGPoint, from x: Double, in wide: Double, isSmall: Bool = true) -> Bool { abs(speed.x) > 1.4 * abs(speed.y) && x > edge(isSmall) && x < wide - 20 }
}

extension View {
    /// A finger pulls the row aside. The Mac has the same keys on the row.
    @ViewBuilder func swiped(can: Bool, isLoved: Bool, queue: @escaping (_ next: Bool) -> Void, love: @escaping () -> Void) -> some View {
        #if os(iOS)
        modifier(Swiped(can: can, isLoved: isLoved, queue: queue, love: love))
        #else
        self
        #endif
    }

    /// A finger pulls the row out of its list, to either side.
    @ViewBuilder func swipedOut(can: Bool, _ out: @escaping () -> Void) -> some View {
        #if os(iOS)
        modifier(SwipedOut(can: can, out: out))
        #else
        self
        #endif
    }
}

#if os(iOS)
private struct Swiped: ViewModifier {
    let can: Bool, isLoved: Bool
    let queue: (Bool) -> Void, love: () -> Void
    @State private var swipe = Swipe()
    @State private var isOpen = false
    /// The heart is what it was until the row is back, or it would turn round under the finger.
    @State private var wasLoved = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        content
            .background { if swipe.far > 0 { UnevenRoundedRectangle(topLeadingRadius: 14, bottomLeadingRadius: 14, style: .continuous).fill(palette.surface2).padding(.leading, -10) } }
            // A press on the row puts it back, and plays nothing.
            .overlay { if isOpen { Color.clear.contentShape(.rect).onTapGesture { goes(to: 0) } } }
            .offset(x: swipe.far)
            .background(alignment: .leading) { if swipe.far > 0 { keys } else if swipe.far < 0 { heart } }
            .clipped()
            .gesture(SidePull(on: can, moves: { finger in
                if swipe.far == 0 { wasLoved = isLoved }
                let to = finger + (isOpen ? Swipe.rests : 0)
                swipe.far = isOpen ? max(0, Swipe.far(to)) : Swipe.far(to)
            }, ends: { counts in
                let does = swipe.isEnough && counts ? swipe.does : nil
                goes(to: does == .keys && !(isOpen && swipe.far < Swipe.rests - 20) ? Swipe.rests : 0)
                if does == .next { queue(true) } else if does == .love { love() }
            }))
            .pressedOutside(isOpen) { goes(to: 0) }
            .sensoryFeedback(.impact(weight: .light), trigger: swipe.isEnough ? swipe.does : nil) { $1 != nil && $1 != $0 && !isOpen }
    }

    private func goes(to far: Double) {
        isOpen = far > 0
        withAnimation(calm ? nil : .spring(duration: 0.32, bounce: 0.12)) { swipe.far = far }
    }

    /// They grow with the room there is. Pulled all the way, the one that would be done takes all of it.
    private var keys: some View {
        let room = max(0, swipe.far - 10), all = swipe.does == .next, one = max(0, (room - 16) / 2)
        return HStack(spacing: 8) {
            key("playLast", "Play last", wide: all ? 0 : one, ground: Color(0xffffff, 0x2e / 255.0), ink: palette.ink) { queue(false) }
            key("playNext", "Play next", wide: all ? room - 8 : one, ground: palette.ink, ink: palette.inkInverse) { queue(true) }
        }
        .animation(calm ? nil : .spring(duration: 0.26, bounce: 0.1), value: all)
        .frame(maxHeight: .infinity)
        .opacity(min(1, swipe.far / 70))
    }

    private func key(_ sign: String, _ words: String, wide: Double, ground: Color, ink: Color, press: @escaping () -> Void) -> some View {
        Button { goes(to: 0); press() } label: {
            SignView(name: sign, size: 20).foregroundStyle(ink).opacity(wide > 26 ? 1 : 0).frame(width: wide).frame(maxHeight: 44).background(ground, in: .capsule).contentShape(.capsule)
        }
        .buttonStyle(Plain())
        .accessibilityLabel(words)
    }

    /// It lies where the row was, and is lit once it counts.
    private var heart: some View {
        SignView(name: wasLoved ? "love" : "loved", size: 20)
            .foregroundStyle(swipe.isEnough ? palette.ink : palette.inkFaint)
            .scaleEffect(swipe.isEnough && !calm ? 1.18 : 1)
            .animation(calm ? nil : .spring(duration: 0.22, bounce: 0.35), value: swipe.isEnough)
            .frame(width: Swipe.counts)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing)
            .background(palette.surface2)
            .accessibilityHidden(true)
    }
}

private struct SwipedOut: ViewModifier {
    let can: Bool
    let out: () -> Void
    @State private var far = 0.0
    @State private var wide = 0.0
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm
    private var counts: Bool { abs(far) >= 96 }

    func body(content: Content) -> some View {
        content
            .offset(x: far)
            .background(alignment: far < 0 ? .trailing : .leading) {
                if far != 0 {
                    SignView(name: "bin", size: 18).foregroundStyle(counts ? palette.ink : palette.signal)
                        .frame(width: abs(far)).frame(maxHeight: .infinity)
                        .background(palette.signal.opacity(counts ? 1 : 0.16))
                        .animation(calm ? nil : .easeOut(duration: 0.14), value: counts)
                        .clipped()
                        .accessibilityHidden(true)
                }
            }
            .clipped()
            .onGeometryChange(for: CGFloat.self, of: \.size.width) { wide = $0 }
            .gesture(SidePull(on: can, moves: { far = $0 }, ends: { ended in
                guard ended, counts else { return withAnimation(calm ? nil : .spring(duration: 0.3, bounce: 0.1)) { far = 0 } }
                withAnimation(calm ? nil : .easeOut(duration: 0.18)) { far = far < 0 ? -wide : wide }
                out()
                // It is still here when the queue could not be changed.
                Task { if (try? await Task.sleep(for: .seconds(1.5))) != nil { withAnimation { far = 0 } } }
            }))
            .sensoryFeedback(.impact(weight: .medium), trigger: counts) { $1 }
    }
}

/// At the left edge: a finger from there inwards goes back to the page before, as everywhere on an iPhone. An iPad has `WindowPull`.
struct BackPull: View {
    let app: AppModel
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        Color.clear.frame(width: 20).contentShape(.rect)
            .gesture(SidePull(atEdge: true, moves: { app.pulledBack = max(0, $0) }, ends: { ended in
                let goes = ended && app.pulledBack > 80
                if goes { app.pulledBack = 0; app.back() } else { withAnimation(calm ? nil : .spring(duration: 0.3, bounce: 0)) { app.pulledBack = 0 } }
            }))
            .onDisappear { app.pulledBack = 0 }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            .accessibilityHidden(true)
    }
}

/// "Playing next", for a moment.
struct QueuedNote: View {
    let library: LibraryModel
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        ZStack {
            if let note = library.queued {
                HStack(spacing: 12) { SignView(name: note.sign, size: 18); Text(note.words).type(.sansSemi, 15, line: 20) }
                    .foregroundStyle(Palette().ink).padding(.horizontal, 20).frame(height: 52).floats(round: 16)
                    .id(note.id)
                    .transition(calm ? .opacity : .scale(scale: 0.92).combined(with: .opacity))
                    .accessibilityElement(children: .combine)
            }
        }
        .animation(calm ? nil : .spring(duration: 0.28, bounce: 0.15), value: library.queued)
        .allowsHitTesting(false)
        .task(id: library.queued) { if library.queued != nil, (try? await Task.sleep(for: .seconds(1.6))) != nil { library.queued = nil } }
        .frame(maxWidth: .infinity)
    }
}

/// A finger that goes sideways. One that goes up or down is the list's.
private struct SidePull: UIGestureRecognizerRepresentable {
    var on = true
    /// It begins at the screen's edge, where the other ones may not, and goes inwards.
    var atEdge = false
    let moves: (Double) -> Void
    /// False when iOS took the finger away.
    let ends: (Bool) -> Void

    final class Hand: NSObject, UIGestureRecognizerDelegate {
        let atEdge: Bool
        init(atEdge: Bool) { self.atEdge = atEdge }
        func gestureRecognizerShouldBegin(_ pull: UIGestureRecognizer) -> Bool {
            guard let pull = pull as? UIPanGestureRecognizer, let window = pull.view?.window else { return false }
            if atEdge { let speed = pull.velocity(in: window); return speed.x > abs(speed.y) }
            // Where the finger came down: by now it may be well past the edge that it began at.
            return Swipe.isMeant(pull.velocity(in: window), from: pull.location(in: window).x - pull.translation(in: window).x, in: window.bounds.width, isSmall: window.bounds.size.isSmall)
        }
    }
    func makeCoordinator(converter: CoordinateSpaceConverter) -> Hand { Hand(atEdge: atEdge) }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pull = UIPanGestureRecognizer()
        (pull.maximumNumberOfTouches, pull.isEnabled, pull.delegate) = (1, on, context.coordinator)
        return pull
    }

    func updateUIGestureRecognizer(_ pull: UIPanGestureRecognizer, context: Context) { if pull.isEnabled != on { pull.isEnabled = on } }

    func handleUIGestureRecognizerAction(_ pull: UIPanGestureRecognizer, context: Context) {
        switch pull.state {
        case .began, .changed: moves(pull.translation(in: pull.view).x)
        case .ended: ends(true)
        case .cancelled, .failed: ends(false)
        default: break
        }
    }
}
#endif
