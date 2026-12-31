import SwiftUI

/// How wide the cards of a page are. A card is as wide with the queue open as with it shut; with it shut the cards fill the
/// row. Of the widths that do, the one that leaves the least room beside an open queue is taken (`app/ui/grids.js`).
struct Cards: Equatable, Sendable {
    static let gap = 16.0
    /// What an open queue takes of the width, with the gap beside it.
    static let sideTakes = 364.0

    /// How much room a page has now.
    let room: Double
    /// Up to this wide a list has no room for a name and an artist beside each other: the fixed parts of a row take 490 on the Mac,
    /// and in the smallest window with the queue open there are 481. On Windows it changes at the same two widths.
    var isTight: Bool { Self.isTight(room) }
    nonisolated static func isTight(_ room: Double) -> Bool { room <= 780 }
    /// No room for what kind of file it is, either.
    nonisolated static func isTightest(_ room: Double) -> Bool { room <= 620 }
    let card, artist, photo, pin: Double
    /// Playlists drawn small, three beside each other on an iPhone.
    let small: Double
    /// Favorites has its albums in one of two columns, in a narrow place in one.
    let half, halfRoom: Double

    init(window: CGSize = CGSize(width: 1280, height: 828), sideIsOpen: Bool = true) {
        let shut = window.width - 2 * window.edge, open = window.width <= 900 ? shut : shut - Self.sideTakes
        room = sideIsOpen ? open : shut
        card = Self.width(shut, open, 150)
        small = Self.width(shut, open, window.isSmall ? 100 : 112)
        artist = Self.width(shut, open, clamp(140, shut * 0.13, 185))
        // Two beside each other on a small screen.
        photo = Self.width(shut, open, window.isSmall ? 150 : 206)
        pin = Self.width(shut, open, 330)
        let side = { (room: Double) in room <= 680 ? room : (room - 36) / 2 }
        half = Self.width(side(shut), side(open), clamp(120, shut * 0.14, 190))
        halfRoom = side(room)
    }

    static func width(_ shut: Double, _ open: Double, _ least: Double) -> Double {
        var best = 0.0, left = Double.infinity
        var many = ((shut + gap) / (least + gap)).rounded(.down)
        while many > 0 {
            let wide = (shut - (many - 1) * gap) / many
            if best > 0, wide > least * 1.4 { break }
            let over = (open + gap).truncatingRemainder(dividingBy: wide + gap)
            if over < left - 1 { (best, left) = (wide, over) }
            many -= 1
        }
        // A little less than would just fit, so that rounding never costs a card.
        return ((best > 0 ? best : min(shut, least)) * 32 - 1).rounded(.down) / 32
    }

    func columns(_ wide: Double, in room: Double? = nil) -> [GridItem] {
        Array(repeating: GridItem(.fixed(wide), spacing: Self.gap, alignment: .top), count: many(wide, in: room))
    }

    func many(_ wide: Double, in room: Double? = nil) -> Int { max(1, Int(((room ?? self.room) + Self.gap) / (wide + Self.gap))) }
}

/// A cover and the words beside it. On a small screen the words stand under it.
struct Beside<All: View>: View {
    let gap: Double
    @ViewBuilder let all: All
    @Environment(\.window) private var window
    var body: some View { (window.isSmall ? AnyLayout(VStackLayout(alignment: .leading, spacing: 20)) : AnyLayout(HStackLayout(alignment: .bottom, spacing: gap))) { all } }
}

/// A row of keys or names. Where it may be wider than a small screen it is scrolled sideways, out to the screen's edges.
struct Along<All: View>: View {
    /// The one that is to be in sight.
    var to: String?
    @ViewBuilder let all: All
    @Environment(\.window) private var window
    var body: some View {
        if window.isSmall {
            ScrollViewReader { reader in
                ScrollView(.horizontal) { all }.scrollIndicators(.never).contentMargins(.horizontal, window.edge, for: .scrollContent).padding(.horizontal, -window.edge)
                    .task(id: to) {
                        // Once it is laid out.
                        try? await Task.sleep(for: .milliseconds(50))
                        if let to, !Task.isCancelled { withAnimation(.easeOut(duration: 0.25)) { reader.scrollTo(to, anchor: .center) } }
                    }
            }
        } else { all }
    }
}

/// Words with keys at their end. On a small screen the keys stand under them.
struct WithKeys<Words: View, Keys: View>: View {
    var gap = 16.0, between = 8.0
    @ViewBuilder let words: Words
    @ViewBuilder let keys: Keys
    @Environment(\.window) private var window
    var body: some View {
        if window.isSmall { VStack(alignment: .leading, spacing: 10) { words; Wrap(gap: 8) { keys } } } else { HStack(spacing: gap) { words; HStack(spacing: between) { keys }.fixedSize() } }
    }
}

extension EnvironmentValues {
    @Entry var cards = Cards()
}

/// A row in columns: some as wide as they are, others share what is left.
struct Columns: Layout {
    var gap: Double

    private func widths(_ parts: Subviews, _ room: Double) -> [Double] {
        var wide = parts.map { $0[Share.self] > 0 ? 0 : min($0.sizeThatFits(.unspecified).width, $0[Most.self]) }
        let left = max(0, room - wide.reduce(0, +) - gap * Double(max(0, parts.count - 1))), shares = parts.reduce(0) { $0 + $1[Share.self] }
        if shares > 0 { for (at, part) in parts.enumerated() where part[Share.self] > 0 { wide[at] = left * part[Share.self] / shares } }
        return wide
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let room = proposal.width ?? 600
        return CGSize(width: room, height: zip(subviews, widths(subviews, room)).map { $0.sizeThatFits(.init(width: $1, height: nil)).height }.max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX
        for (part, wide) in zip(subviews, widths(subviews, bounds.width)) {
            part.place(at: CGPoint(x: x, y: bounds.midY), anchor: .leading, proposal: .init(width: wide, height: nil))
            x += wide + gap
        }
    }

    struct Share: LayoutValueKey { static let defaultValue = 0.0 }
    struct Most: LayoutValueKey { static let defaultValue = Double.infinity }
}

extension View {
    /// Takes this much of what the others in a row leave.
    func share(_ much: Double) -> some View { layoutValue(key: Columns.Share.self, value: much) }
    func most(_ wide: Double) -> some View { layoutValue(key: Columns.Most.self, value: wide) }
}
