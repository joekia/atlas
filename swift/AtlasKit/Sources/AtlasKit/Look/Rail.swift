import SwiftUI
#if os(iOS)
import UIKit
import UIKit.UIGestureRecognizerSubclass
#endif

/// Keys beside each other on one ground, and one light behind them that travels to the key that is on.
///
/// A finger or the mouse that is held and moved along them takes the light with it, as a drop of glass (Joey, Dec 30). The key
/// that it is let go over is pressed, and off the keys nothing is. A press works as anywhere. Each key says what it does with
/// `slidTo`.
struct Rail<Keys: View>: View {
    /// The one that is on, counted from 0. None: the light goes out where it is.
    let at: Int?
    /// How wide a key is. None: they share the room there is.
    var wide: Double?
    /// Whether all are as wide as each other. Otherwise each has its own width.
    var isEven = true
    var gap = 0.0, inset = 4.0, round = Refresh.round(.box)
    var ground: Color?, lit: Color?
    /// What is drawn over the light turns to its opposite, also while the light goes by.
    var turns = false
    /// The light lies behind the one that is on. Otherwise that key shows it by itself, and the light is there only while somebody slides.
    var rests = true
    @ViewBuilder let keys: Keys
    @State private var last = 0
    @State private var slide = Slide()
    @Environment(\.sliding) private var sliding
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        Group(subviews: keys.environment(\.slide, slide)) { all in
            let keys = all.map(\.containerValues.slidKey)
            (isEven ? AnyLayout(Evenly(wide: wide, gap: gap)) : AnyLayout(HStackLayout(spacing: gap))) { all }
                .blendMode(turns ? .difference : .normal)
                .padding(inset)
                // Over the ground, and not beside it: the glass is larger, and the ground would grow with it.
                .background { light(of: all.count).overlay(alignment: .topLeading) { if !turns { drop } } }
                .refreshed { if turns { $0.compositingGroup().overlay(alignment: .topLeading) { drop } } else { $0 } }
                .coordinateSpace(.named(Slide.room))
                .modifier(Slides(on: keys.contains { $0?.act != nil }) { spot in
                    slide.moves(to: spot, over: keys.compactMap(\.self), isCalm: calm)
                    sliding?.along = slide
                } ends: { how in
                    // By its name and not its number: the keys may be others by now.
                    let under = slide.over, nth = keys.firstIndex { $0 != nil && $0?.id == under }
                    slide.ends(stays: lies == nil)
                    sliding?.along = nil
                    // Slid to, the one that is on already is not pressed: that would close it. One that was only held is, as by a click.
                    if how != .taken, let nth, nth != at || how == .held { keys[nth]?.act?() }
                })
        }
        .onChange(of: at, initial: true) {
            guard let at else { return }
            last = at
            if !slide.isOn { slide.ends(stays: false) }
        }
        #if os(iOS)
        .sensoryFeedback(.selection, trigger: slide.over) { $0 != nil && $1 != nil }
        #endif
    }

    /// The key the light lies behind when nobody slides.
    private var lies: Int? { rests ? at : nil }

    private func light(of many: Int) -> some View {
        GeometryReader { room in
            let step = (room.size.width - 2 * inset + gap) / Double(max(1, many)), isHeld = slide.over != nil
            // Where no key is on, it goes out where it was let go.
            let place = (isHeld || lies == nil ? slide.light : nil) ?? CGRect(x: inset + Double(lies ?? last) * step, y: inset, width: step - gap, height: 0)
            RoundedRectangle(cornerRadius: round - inset, style: .continuous).fill(lit ?? palette.line)
                .frame(width: max(0, place.width), height: max(0, room.size.height - 2 * inset))
                .offset(x: place.minX, y: inset)
                .animation(calm || lies == nil ? nil : Refresh.settle, value: lies)
                // Where none was on, it does not come from the one that was on last.
                .animation(calm || lies == nil && !isHeld || lies == nil && slide.isNew ? nil : isHeld ? Refresh.follows : Refresh.settle, value: isHeld ? place : nil)
                .opacity(lies == nil && !isHeld ? 0 : 1)
                .animation(calm ? nil : Refresh.press, value: lies == nil && !isHeld)
        }
        .background(ground ?? palette.surface1)
        .clipShape(.rect(cornerRadius: round, style: .continuous))
    }

    /// The glass, a little larger than the ground. It lies under the keys: over them it bends their names until nobody can read them.
    /// Where the keys turn to their opposite, only its edge is drawn.
    @ViewBuilder private var drop: some View {
        ZStack(alignment: .topLeading) {
            if !calm, slide.over != nil, let light = slide.light {
                Drop(round: round + 1, isEdge: turns).frame(width: light.width + 2 * (inset + 1), height: light.height + 2 * (inset + 3))
                    .offset(x: light.minX - inset - 1, y: light.minY - inset - 3)
                    .animation(slide.isNew ? nil : Refresh.follows, value: light)
                    .transition(.opacity)
            }
        }
        .animation(Refresh.press, value: slide.over != nil)
        .allowsHitTesting(false).accessibilityHidden(true)
    }
}

/// Which row of keys somebody slides along in a window, for Escape.
@MainActor final class Sliding {
    fileprivate(set) weak var along: Slide?
    func leaves() -> Bool { along?.leaves() ?? false }
}

/// A key on a `Rail`, and what it does when a finger that slid there is lifted. None: it can do nothing now.
struct SlidKey {
    let id: UUID
    let act: (@MainActor () -> Void)?
}

/// Where the finger is on a row of keys, and which key is under it.
@MainActor @Observable
final class Slide {
    nonisolated static let room = "rail"
    /// How far beside the keys the finger still counts as on them.
    static let slack = 24.0
    /// Said when a finger begins to slide. A menu that is open closes, as it does for a press.
    nonisolated static let begins = Notification.Name("atlas.slide")

    /// Where the keys are. They tell it when they are laid out, and nothing is drawn anew for that.
    @ObservationIgnored var places: [UUID: CGRect] = [:]
    /// It was ended by Escape, and the finger or the button is still down.
    private var isLeft = false
    /// Somebody slides, on the keys or off them.
    private(set) var isOn = false
    private(set) var over: UUID?
    private(set) var light: CGRect?
    /// It has only begun, so there is nothing for the light to come from.
    private(set) var isNew = false

    func moves(to spot: CGPoint, over keys: [SlidKey], isCalm: Bool = false) {
        let all = keys.compactMap { key in places[key.id].map { (key: key, place: $0) } }
        guard !isLeft, let first = all.first?.place, let end = all.last?.place else { return }
        if !isOn { NotificationCenter.default.post(name: Self.begins, object: nil) }
        isNew = !isOn
        isOn = true
        let whole = first.union(end).insetBy(dx: -Self.slack, dy: -Self.slack)
        guard whole.contains(spot), let under = all.min(by: { abs($0.place.midX - spot.x) < abs($1.place.midX - spot.x) }), under.key.act != nil else {
            if over != nil { over = nil }
            return
        }
        if over != under.key.id { over = under.key.id }
        // At the ends it gives a little. With Reduce Motion it stands on the key.
        let least = first.midX, most = end.midX, held = min(max(spot.x, least), most), middle = isCalm ? under.place.midX : held + (spot.x - held) * 0.12
        light = CGRect(x: middle - under.place.width / 2, y: under.place.minY, width: under.place.width, height: under.place.height)
    }

    /// With `stays` the light goes out where it is, and else it goes back to the key that is on.
    func ends(stays: Bool) {
        (over, isOn, isNew, isLeft) = (nil, false, false, false)
        if !stays { light = nil }
    }

    /// Escape: nothing is pressed when it is let go. False when nobody slides.
    func leaves() -> Bool {
        guard isOn, !isLeft else { return false }
        (over, isLeft) = (nil, true)
        return true
    }

    /// A key is larger the nearer the glass is to it.
    func grows(_ key: UUID) -> Double {
        guard over != nil, let light, let place = places[key], place.width > 0 else { return 1 }
        return 1 + 0.14 * max(0, 1 - abs(light.midX - place.midX) / place.width)
    }
}

/// Glass that bends what lies under its edge. Before iOS 26 and macOS 26 it is an edge of light.
private struct Drop: View {
    let round: Double, isEdge: Bool
    var body: some View {
        let shape = RoundedRectangle(cornerRadius: round, style: .continuous)
        let edge = shape.strokeBorder(LinearGradient(colors: [Color(0xffffff, 0.5), Color(0xffffff, 0.12), Color(0xffffff, 0.3)], startPoint: .top, endPoint: .bottom))
        if isEdge { edge } else if #available(iOS 26, macOS 26, *) { Color.clear.glassEffect(.clear.tint(Color(0x050505, 0.35)), in: shape).overlay { edge.opacity(0.6) } } else { shape.fill(Color(0xffffff, 0x0f / 255.0)).overlay { edge } }
    }
}

/// How it ended: slid and let go, held on one key and let go, or taken away.
private enum Ends { case slid, held, taken }

/// Held and moved sideways, or held for a moment: then it is a slide. By the same numbers as in Windows (`docs/REFRESH.md`).
/// Until then the key has it, and a finger that goes up or down scrolls the page.
private struct Slides: ViewModifier {
    static let from = 5.0, hold = Duration.milliseconds(220)
    let on: Bool
    let moves: (CGPoint) -> Void
    let ends: (Ends) -> Void

    #if os(iOS)
    func body(content: Content) -> some View { content.gesture(KeySlide(on: on, moves: moves, ends: ends)) }
    #else
    /// The button stays with the key until the mouse has moved, so a key that was only held is pressed by itself.
    @GestureState private var isDown: CGPoint?
    @GestureState private var isPulled = false
    @State private var hand = Hand()

    @MainActor private final class Hand { var hold: Task<Void, Never>?; var shows = false, pulls = false, sideways = false }

    func body(content: Content) -> some View {
        content
            .highPriorityGesture(DragGesture(minimumDistance: Self.from, coordinateSpace: .named(Slide.room)).updating($isPulled) { _, pulled, _ in pulled = true }
                .onChanged { pull in
                    hand.pulls = true
                    if abs(pull.translation.width) > Self.from { hand.sideways = true }
                    moves(pull.location)
                }
                .onEnded { pull in
                    moves(pull.location)
                    done(hand.sideways ? .slid : .held)
                }, isEnabled: on)
            .simultaneousGesture(DragGesture(minimumDistance: 0, coordinateSpace: .named(Slide.room)).updating($isDown) { pull, at, _ in at = pull.startLocation }, isEnabled: on)
            .onChange(of: isDown) { _, at in
                hand.hold?.cancel()
                if let at {
                    hand.hold = Task {
                        try? await Task.sleep(for: Self.hold)
                        guard !Task.isCancelled, !hand.pulls else { return }
                        hand.shows = true
                        moves(at)
                    }
                } else if hand.shows, !hand.pulls { done(.taken) }
            }
            .onChange(of: isPulled) { _, pulled in if !pulled, hand.pulls { done(.taken) } }
    }

    private func done(_ how: Ends) {
        hand.hold?.cancel()
        (hand.shows, hand.pulls, hand.sideways) = (false, false, false)
        ends(how)
    }
    #endif
}

#if os(iOS)
private struct KeySlide {
    let on: Bool
    let moves: (CGPoint) -> Void
    let ends: (Ends) -> Void

    final class Hand: UIGestureRecognizer {
        private var from: CGPoint?
        private var hold: Task<Void, Never>?
        private(set) var wanders = false
        private var finger: UITouch?

        private func down(_ at: CGPoint) {
            (from, wanders) = (at, false)
            hold = Task { [weak self] in
                try? await Task.sleep(for: Slides.hold)
                if !Task.isCancelled, let self, state == .possible { state = .began }
            }
        }

        private func goes(_ to: CGPoint) {
            guard let from else { return }
            let x = to.x - from.x, y = to.y - from.y
            if max(abs(x), abs(y)) > Slides.from { wanders = true }
            guard state == .possible else {
                if state == .began || state == .changed { state = .changed }
                return
            }
            if abs(x) > Slides.from, abs(x) > abs(y) { state = isWayBack(from.x, x) ? .failed : .began }
            if state == .possible, abs(y) > Slides.from { state = .failed }
        }

        private func up() { state = state == .possible ? .failed : .ended }

        /// The button under it has the touch from the start, and would shut this out.
        override func canBePrevented(by other: UIGestureRecognizer) -> Bool { other is UIPanGestureRecognizer && super.canBePrevented(by: other) }

        override func reset() {
            super.reset()
            hold?.cancel()
            (from, hold, finger) = (nil, nil, nil)
        }

        /// From the screen's edge inwards a swipe goes back.
        private func isWayBack(_ from: Double, _ by: Double) -> Bool { by > 0 && view?.window.map { from <= Swipe.edge($0.bounds.size.isSmall) } == true }

        override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
            for one in touches { if finger == nil { finger = one; down(one.location(in: nil)) } else if one !== finger { ignore(one, for: event) } }
        }
        override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) { if let finger, touches.contains(finger) { goes(finger.location(in: nil)) } }
        override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { if let finger, touches.contains(finger) { up() } }
        override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { state = state == .possible ? .failed : .cancelled }
        /// The page and the way back wait until it is clear that this is not meant.
        override func shouldBeRequiredToFail(by other: UIGestureRecognizer) -> Bool { other is UIPanGestureRecognizer }
    }

    @MainActor private func hears(_ hand: Hand, at spot: () -> CGPoint) {
        switch hand.state {
        case .began, .changed: moves(spot())
        case .ended:
            moves(spot())
            ends(hand.wanders ? .slid : .held)
        case .cancelled, .failed: ends(.taken)
        default: break
        }
    }
}

extension KeySlide: UIGestureRecognizerRepresentable {
    func makeUIGestureRecognizer(context: Context) -> Hand {
        let hand = Hand()
        hand.isEnabled = on
        return hand
    }
    func updateUIGestureRecognizer(_ hand: Hand, context: Context) { if hand.isEnabled != on { hand.isEnabled = on } }
    func handleUIGestureRecognizerAction(_ hand: Hand, context: Context) { hears(hand) { context.converter.location(in: .named(Slide.room)) } }
}
#endif

/// It grows by itself, so that what stands round it, a gap or the place of its menu, does not.
private struct SlidTo: ViewModifier {
    let can: Bool
    let act: @MainActor () -> Void
    @State private var id = UUID()
    @Environment(\.slide) private var slide
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        if let slide {
            content.environment(\.isSlidOver, slide.over == nil ? nil : slide.over == id)
                .scaleEffect(calm ? 1 : slide.grows(id)).animation(calm ? nil : Refresh.follows, value: slide.over == nil ? nil : slide.light)
                .onGeometryChange(for: CGRect.self, of: { $0.frame(in: .named(Slide.room)) }) { slide.places[id] = $0 }
                .onDisappear { slide.places[id] = nil }
                .containerValue(\.slidKey, SlidKey(id: id, act: can ? act : nil))
        } else { content }
    }
}

extension ContainerValues { @Entry var slidKey: SlidKey? }

extension EnvironmentValues {
    @Entry fileprivate var slide: Slide?
    @Entry var sliding: Sliding?
    /// Whether the glass is over this key, while somebody slides along the `Rail` that it is on. None: nobody does.
    @Entry var isSlidOver: Bool?
}

extension View {
    /// Stands on the key as the `Rail` gets it, over everything else, so that all of the key hears of the glass.
    func slidTo(_ can: Bool = true, _ act: @escaping @MainActor () -> Void) -> some View { modifier(SlidTo(can: can, act: act)) }
}

extension Refresh {
    /// The light behind a finger that moves.
    static let follows = Animation.interactiveSpring(duration: 0.16, extraBounce: 0)
}
