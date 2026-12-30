import SwiftUI

/// The new look (Joey, Dec 29, 2026: "I want to start moving into rounded corners as a design refresh"; Dec 30: "Everything should
/// have parity. Full stop."). It is Astra's design, drawn in `app/ui/refresh/look.css`, which the pages on Windows load. The sizes
/// here are the ones at the top of that file, taken over by hand. It is a switch in the Settings of ATLAS Canary, off by default:
/// with it off, all is drawn as before. Left alone: Orbits and Across the room.
@MainActor
enum Refresh {
    enum Size {
        /// Covers in the tiles of a folder.
        case tiny
        /// Chips, small words with a line round them, lists to choose from.
        case key
        /// Covers in a list, and what lies beside them.
        case small
        /// Covers, menus, notes, keys with words.
        case card
        /// Fields, and keys with a sign.
        case field
        /// Large covers, boxes, panels over the window, and the ground of several keys.
        case box
        /// The player, the queue, and the cards of the collections.
        case player
    }
    nonisolated static func round(_ size: Size) -> Double {
        switch size { case .tiny: 4; case .key: 6; case .small: 8; case .card: 10; case .field: 12; case .box: 16; case .player: 24 }
    }
    /// A cover up to this wide is one in a list.
    nonisolated static let small = 90.0

    /// What travels: the light behind the key that is on, and what comes in.
    static let settle = Animation.timingCurve(0.22, 0.8, 0.24, 1, duration: 0.24)
    /// An opened album or artist.
    static let opens = Animation.timingCurve(0.22, 0.8, 0.24, 1, duration: 0.32)
    static let press = Animation.easeOut(duration: 0.12)
    /// How small a key is while it is pressed, and a cover that is pointed at.
    nonisolated static let down = 0.94, pointed = 0.975

    /// The window is made anew when this changes (`AppModel.isRefreshed`).
    fileprivate(set) static var isOn = UserDefaults.standard.string(forKey: "design-refresh") == "on"

    /// For a test, before there is a window.
    static func startsOn() { isOn = true }

    /// How round something is that has a small corner in today's look too.
    static func corner(_ today: Double, _ size: Size = .key) -> Double { isOn ? round(size) : today }
    /// One of two sizes: today's, or the new look's.
    static func now<One>(_ today: One, _ new: One) -> One { isOn ? new : today }
}

extension AppModel {
    func turnRefresh(_ on: Bool, keeps: Bool = true) {
        Refresh.isOn = on
        if keeps { UserDefaults.standard.set(on ? "on" : "off", forKey: "design-refresh") }
        isRefreshed = on
        map.wears()
    }
}

extension EnvironmentValues {
    /// In the new look: how round the keys with a sign are here (`SignKey`). None: they are circles, as on an album's page.
    @Entry var keyRound: Refresh.Size?
    /// In the new look: the keys with words have no brackets here, and are rounder (`BracketKey`).
    @Entry var keysAreBare = false
    /// In the new look: how round covers and photos are here. None: by how large they are.
    @Entry var coverRound: Refresh.Size?
    /// In the new look: covers give way here when they are pointed at.
    @Entry var coversGive = false
    /// In the new look: on one of the shelves of the Library.
    @Entry var isOnShelf = false
    /// In the new look: how round the ground of a song's row is here when it is pointed at.
    @Entry var rowRound = Refresh.Size.key
    /// In the new look: a key with a sign lies on this when it is pointed at, with no line round it.
    @Entry var keyGlow: Color?
    /// How large the cover of a card is drawn now (`CardStyle`).
    @Entry fileprivate var coverScale = 1.0
}

extension View {
    /// A line round it, and in the new look round corners for it and what it lies on.
    @ViewBuilder func edged(_ size: Refresh.Size, _ line: Color) -> some View {
        if Refresh.isOn {
            let shape = RoundedRectangle(cornerRadius: Refresh.round(size), style: .continuous)
            clipShape(shape).overlay { shape.strokeBorder(line).allowsHitTesting(false) }
        } else { overlay { Rectangle().strokeBorder(line).allowsHitTesting(false) } }
    }

    /// Round corners in the new look, and none in today's.
    @ViewBuilder func rounded(_ size: Refresh.Size) -> some View {
        if Refresh.isOn { clipShape(.rect(cornerRadius: Refresh.round(size), style: .continuous)) } else { self }
    }

    /// A cover or a photo, cut to its place: rounder where it is large.
    @ViewBuilder func cutAsPicture() -> some View { if Refresh.isOn { modifier(Cut()) } else { clipped() } }

    /// Changed only in the new look.
    @ViewBuilder func refreshed(@ViewBuilder _ change: (Self) -> some View) -> some View { if Refresh.isOn { change(self) } else { self } }

    /// What is on a page comes in from a little below, once: not again when Now playing or the Settings shut over it.
    func arrives(_ page: OpenPage? = nil) -> some View { modifier(Arrives(page: page, away: .init(opacity: 0, y: 8), by: Refresh.settle)) }
    /// The parts of an album's or an artist's page that was opened. `arrives` says what they start from.
    func comes(_ part: Arrives.Part, _ page: OpenPage?) -> some View { modifier(Arrives(page: page, away: part.away, by: part.by, isPhones: false)) }
}

private struct Cut: ViewModifier {
    @Environment(\.coverRound) private var round
    @Environment(\.coverScale) private var scale
    @Environment(\.accessibilityReduceMotion) private var calm
    func body(content: Content) -> some View {
        content.clipShape(PictureShape(round: round.map(Refresh.round))).scaleEffect(calm ? 1 : scale).animation(calm ? nil : Refresh.press, value: scale)
    }
}

private struct PictureShape: Shape {
    let round: Double?
    func path(in place: CGRect) -> Path {
        let side = min(place.width, place.height)
        return Path(roundedRect: place, cornerRadius: min(side / 2, round ?? Refresh.round(side <= Refresh.small ? .small : .card)), style: .continuous)
    }
}

/// Something that comes in when its page does.
struct Arrives: ViewModifier {
    enum Part {
        case sleeve, heading, songs
        fileprivate var away: Away {
            switch self {
            case .sleeve: .init(opacity: 0.65, x: 24, y: 8, scale: 0.9)
            case .heading: .init(opacity: 0.45, scale: 0.97, from: .topTrailing)
            case .songs: .init(opacity: 0.45)
            }
        }
        @MainActor fileprivate var by: Animation { switch self { case .sleeve: Refresh.opens; case .heading: Refresh.settle; case .songs: .easeOut(duration: 0.16) } }
    }
    struct Away { var opacity = 1.0, x = 0.0, y = 0.0, scale = 1.0, from = UnitPoint.center }
    let page: OpenPage?
    let away: Away
    let by: Animation
    /// Whole pages come in by themselves on iPhone and iPad (`Coming`).
    var isPhones = true
    @State private var isIn = false
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        #if os(iOS)
        let stays = isPhones
        #else
        let stays = false
        #endif
        if !Refresh.isOn || calm || stays { content } else {
            let here = isIn || page?.hasCome == true
            content
                .opacity(here ? 1 : away.opacity)
                .scaleEffect(here ? 1 : away.scale, anchor: away.from)
                .offset(x: here ? 0 : away.x, y: here ? 0 : away.y)
                .onAppear {
                    guard !isIn else { return }
                    withAnimation(by) { isIn = true }
                    // After the others of this page have begun too.
                    Task { page?.hasCome = true }
                }
        }
    }
}

/// A key that gives way under the press. With Reduce Motion nothing moves: a finger sees by the light that it pressed.
struct KeyStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { Given(pressed: configuration.isPressed) { configuration.label } }

    private struct Given<Label: View>: View {
        let pressed: Bool
        @ViewBuilder let label: Label
        @Environment(\.accessibilityReduceMotion) private var calm
        var body: some View {
            if Refresh.isOn { label.scaleEffect(pressed && !calm ? Refresh.down : 1).opacity(pressed && calm.andTouch ? 0.72 : 1).animation(Refresh.press, value: pressed) } else {
                #if os(iOS)
                Plain.Given(isPressed: pressed) { label }
                #else
                label
                #endif
            }
        }
    }
}

/// A card with a cover: in the new look the cover gives way when it is pointed at, and more when it is pressed, where covers do
/// that (`coversGive`). The words stay as they are.
struct CardStyle: ButtonStyle {
    let hovered: Bool
    func makeBody(configuration: Configuration) -> some View { Given(hovered: hovered, pressed: configuration.isPressed) { configuration.label } }

    private struct Given<Label: View>: View {
        let hovered: Bool, pressed: Bool
        @ViewBuilder let label: Label
        @Environment(\.coversGive) private var gives
        @Environment(\.accessibilityReduceMotion) private var calm
        var body: some View {
            if Refresh.isOn, gives { label.environment(\.coverScale, pressed ? Refresh.down : hovered ? Refresh.pointed : 1).opacity(pressed && calm.andTouch ? 0.72 : 1) } else {
                #if os(iOS)
                Plain.Given(isPressed: pressed) { label }
                #else
                label
                #endif
            }
        }
    }
}

/// The dotted line from a heading to the end of its row. It fills as the row under it is scrolled (`far`, from 0 to 1).
struct Dots: View {
    var far = 0.0
    @Environment(\.palette) private var palette
    var body: some View {
        Line().stroke(palette.lineStrong, style: .init(lineWidth: 1, dash: [1, 1]))
            .overlay { Line().trim(from: 0, to: clamp(0, far, 1)).stroke(palette.inkMuted, lineWidth: 1) }
            .frame(maxWidth: .infinity).frame(height: 1).accessibilityHidden(true)
    }
    private struct Line: Shape { func path(in room: CGRect) -> Path { Path { $0.move(to: .init(x: room.minX, y: room.midY)); $0.addLine(to: .init(x: room.maxX, y: room.midY)) } } }
}

/// Keys beside each other on one ground, all as wide as each other, and one light behind them that travels to the key that is on.
struct Rail<Keys: View>: View {
    let many: Int
    /// The one that is on, counted from 0. None: the light goes out where it is.
    let at: Int?
    /// How wide a key is. None: they share the room there is.
    var wide: Double?
    var gap = 0.0, inset = 4.0, round = Refresh.round(.box)
    var ground: Color?, lit: Color?
    /// What is drawn over the light turns to its opposite, also while the light goes by.
    var turns = false
    @ViewBuilder let keys: Keys
    @State private var last = 0
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        Evenly(wide: wide, gap: gap) { keys }
            .blendMode(turns ? .difference : .normal)
            .padding(inset)
            .background {
                GeometryReader { room in
                    let step = (room.size.width - 2 * inset + gap) / Double(max(1, many))
                    RoundedRectangle(cornerRadius: round - inset, style: .continuous).fill(lit ?? palette.line)
                        .frame(width: max(0, step - gap), height: max(0, room.size.height - 2 * inset))
                        .offset(x: inset + Double(at ?? last) * step, y: inset)
                        .animation(calm || at == nil ? nil : Refresh.settle, value: at)
                        .opacity(at == nil ? 0 : 1)
                        .animation(calm ? nil : Refresh.press, value: at == nil)
                }
                .background(ground ?? palette.surface1)
                .clipShape(.rect(cornerRadius: round, style: .continuous))
            }
            .refreshed { if turns { $0.compositingGroup() } else { $0 } }
            .onChange(of: at, initial: true) { if let at { last = at } }
    }
}

/// Views in a row, each as wide as the others.
struct Evenly: Layout {
    var wide: Double?
    var gap = 0.0

    private func each(_ room: Double?, _ parts: Subviews) -> Double {
        if let wide { return wide }
        let many = Double(max(1, parts.count))
        if let room, room.isFinite { return max(0, (room - gap * (many - 1)) / many) }
        return Double(parts.map { $0.sizeThatFits(.unspecified).width }.max() ?? 0)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let one = each(proposal.width.map(Double.init), subviews), many = Double(subviews.count)
        return CGSize(width: one * many + gap * max(0, many - 1), height: subviews.map { $0.sizeThatFits(.init(width: one, height: proposal.height)).height }.max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let one = each(Double(bounds.width), subviews)
        for (at, part) in subviews.enumerated() {
            part.place(at: CGPoint(x: bounds.minX + Double(at) * (one + gap) + one / 2, y: bounds.midY), anchor: .center, proposal: .init(width: one, height: bounds.height))
        }
    }
}

/// A key's shape: a circle or a pill, or rounded.
struct KeyShape: InsettableShape {
    let round: Double?
    var by = 0.0
    func inset(by amount: CGFloat) -> KeyShape { KeyShape(round: round, by: by + amount) }
    func path(in room: CGRect) -> Path {
        guard let round else { return Capsule().inset(by: by).path(in: room) }
        return RoundedRectangle(cornerRadius: round, style: .continuous).inset(by: by).path(in: room)
    }
}
