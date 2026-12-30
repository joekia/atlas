import SwiftUI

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
    @ViewBuilder let keys: Keys
    @State private var last = 0
    @State private var slide = Slide()
    @State private var over = SlideOver()
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        Group(subviews: keys.environment(\.slideOver, over)) { keys in
            let known = keys.map(\.containerValues.slidKey), acts = known.map { $0?.act }
            (isEven ? AnyLayout(Evenly(wide: wide, gap: gap)) : AnyLayout(HStackLayout(spacing: gap))) {
                ForEach(Array(keys.enumerated()), id: \.element.id) { nth, key in
                    key.scaleEffect(calm ? 1 : slide.grows(nth))
                        .animation(calm ? nil : Refresh.follows, value: slide.x)
                        .onGeometryChange(for: CGRect.self, of: { $0.frame(in: .named(Slide.room)) }) { slide.keys.places[nth] = $0 }
                }
            }
            .blendMode(turns ? .difference : .normal)
            .padding(inset)
            .background(alignment: .topLeading) { ZStack(alignment: .topLeading) { light(of: keys.count); if !turns { drop } } }
            .refreshed { if turns { $0.compositingGroup().overlay(alignment: .topLeading) { drop } } else { $0 } }
            .coordinateSpace(.named(Slide.room))
            .modifier(Slides(on: acts.contains { $0 != nil }) { spot in
                slide.moves(to: spot, over: acts.map { $0 != nil }, isCalm: calm)
                over.says(slide.over.flatMap { known[$0]?.id }, isOn: slide.over != nil)
            } ends: { isMeant in
                let under = slide.over
                slide.ends()
                over.says(nil, isOn: false)
                // The one that is on already is not pressed: that would close it.
                if isMeant, let under, under != at { acts[under]?() }
            })
        }
        .onChange(of: at, initial: true) { if let at { last = at } }
        #if os(iOS)
        .sensoryFeedback(.selection, trigger: slide.over) { $0 != nil && $1 != nil }
        #endif
    }

    private func light(of many: Int) -> some View {
        GeometryReader { room in
            let step = (room.size.width - 2 * inset + gap) / Double(max(1, many)), held = slide.x == nil || slide.over == nil ? nil : slide.light
            RoundedRectangle(cornerRadius: round - inset, style: .continuous).fill(lit ?? palette.line)
                .frame(width: max(0, held?.width ?? step - gap), height: max(0, room.size.height - 2 * inset))
                .offset(x: held?.minX ?? inset + Double(at ?? last) * step, y: inset)
                .animation(calm || at == nil ? nil : Refresh.settle, value: at)
                // Where none was on, it does not come from the one that was on last.
                .animation(calm || at == nil && slide.isNew ? nil : held == nil ? Refresh.settle : Refresh.follows, value: held)
                .opacity(at == nil && held == nil ? 0 : 1)
                .animation(calm ? nil : Refresh.press, value: at == nil && held == nil)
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

/// Where the finger is on a row of keys, and which key is under it.
struct Slide {
    static let room = "rail"
    /// How far beside the keys the finger still counts as on them.
    static let slack = true.andTouch ? 40.0 : 24

    /// Where the keys are. They tell it when they are laid out, and nothing is drawn anew for that.
    final class Places { var places: [Int: CGRect] = [:] }
    let keys = Places()
    private(set) var x: Double?, over: Int?, light: CGRect?
    /// It has only begun, so there is nothing for the light to come from.
    private(set) var isNew = false

    /// `can` says of each key whether it does something.
    mutating func moves(to spot: CGPoint, over can: [Bool], isCalm: Bool = false) {
        let all = can.indices.compactMap { nth in keys.places[nth].map { (nth: nth, place: $0) } }
        guard let first = all.first?.place, let end = all.last?.place else { return }
        isNew = x == nil
        x = spot.x
        let whole = first.union(end).insetBy(dx: -Self.slack, dy: -Self.slack)
        guard whole.contains(spot), let under = all.min(by: { abs($0.place.midX - spot.x) < abs($1.place.midX - spot.x) }), can[under.nth] else { return over = nil }
        over = under.nth
        // At the ends it gives a little. With Reduce Motion it stands on the key.
        let least = first.midX, most = end.midX, held = min(max(spot.x, least), most), middle = isCalm ? under.place.midX : held + (spot.x - held) * 0.12
        light = CGRect(x: middle - under.place.width / 2, y: under.place.minY, width: under.place.width, height: under.place.height)
    }

    mutating func ends() { (x, over, isNew) = (nil, nil, false) }

    /// A key is larger the nearer the glass is to it.
    func grows(_ nth: Int) -> Double {
        guard over != nil, let light, let place = keys.places[nth], place.width > 0 else { return 1 }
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

/// Moved along: with the mouse at once, with a finger once it goes sideways, so that one that goes up or down scrolls the page.
private struct Slides: ViewModifier {
    let on: Bool
    let moves: (CGPoint) -> Void
    /// False when it was taken away.
    let ends: (Bool) -> Void

    func body(content: Content) -> some View {
        #if os(iOS)
        content.gesture(FingerAlong(on: on, moves: moves, ends: ends))
        #else
        content.highPriorityGesture(DragGesture(minimumDistance: 5, coordinateSpace: .named(Slide.room)).onChanged { moves($0.location) }.onEnded { moves($0.location); ends(true) }, isEnabled: on)
        #endif
    }
}

#if os(iOS)
private struct FingerAlong: UIGestureRecognizerRepresentable {
    let on: Bool
    let moves: (CGPoint) -> Void
    let ends: (Bool) -> Void

    final class Hand: NSObject, UIGestureRecognizerDelegate {
        func gestureRecognizerShouldBegin(_ pull: UIGestureRecognizer) -> Bool {
            guard let pull = pull as? UIPanGestureRecognizer else { return false }
            let speed = pull.velocity(in: nil)
            return abs(speed.x) > abs(speed.y)
        }
        /// The page and the way back wait until it is clear that this is not meant.
        func gestureRecognizer(_ pull: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool { other is UIPanGestureRecognizer }
    }
    func makeCoordinator(converter: CoordinateSpaceConverter) -> Hand { Hand() }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pull = UIPanGestureRecognizer()
        (pull.maximumNumberOfTouches, pull.isEnabled, pull.delegate) = (1, on, context.coordinator)
        return pull
    }
    func updateUIGestureRecognizer(_ pull: UIPanGestureRecognizer, context: Context) { if pull.isEnabled != on { pull.isEnabled = on } }

    func handleUIGestureRecognizerAction(_ pull: UIPanGestureRecognizer, context: Context) {
        switch pull.state {
        case .began, .changed: moves(context.converter.location(in: .named(Slide.room)))
        case .ended: ends(true)
        case .cancelled, .failed: ends(false)
        default: break
        }
    }
}
#endif

/// What the keys on a `Rail` are told of the glass.
@MainActor @Observable
final class SlideOver {
    private(set) var key: UUID?
    private(set) var isOn = false
    fileprivate func says(_ key: UUID?, isOn: Bool) {
        if self.key != key { self.key = key }
        if self.isOn != isOn { self.isOn = isOn }
    }
}

/// A key on a `Rail`, and what it does when a finger that slid there is lifted.
struct SlidKey {
    let id: UUID
    let act: @MainActor () -> Void
}

private struct SlidTo: ViewModifier {
    let can: Bool
    let act: @MainActor () -> Void
    @State private var id = UUID()
    @Environment(\.slideOver) private var over

    func body(content: Content) -> some View {
        content.environment(\.isSlidOver, over?.isOn == true ? over?.key == id : nil).containerValue(\.slidKey, can ? SlidKey(id: id, act: act) : nil)
    }
}

extension ContainerValues { @Entry var slidKey: SlidKey? }

extension EnvironmentValues {
    @Entry fileprivate var slideOver: SlideOver?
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
