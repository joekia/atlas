import SwiftUI

/// The small menu that opens at a key: what can be done with a song, a playlist, a cover. One at a time in the window.
@MainActor @Observable
final class PopMenu {
    struct Row { let sign: String, words: String, act: () -> Void; init(_ sign: String, _ words: String, _ act: @escaping () -> Void) { (self.sign, self.words, self.act) = (sign, words, act) } }

    /// The name of the key it belongs to. That key tells where it stands.
    private(set) var key: String?
    private(set) var rows: [Row] = []
    private(set) var name = ""
    /// Which row the keyboard is on.
    var at = 0
    fileprivate(set) var box: CGRect?
    /// Where in the window it opens, when that is under the pointer and not at its key.
    private(set) var spot: CGRect?
    /// Where the menu itself is in the window.
    @ObservationIgnored fileprivate(set) var own: CGRect?

    /// Opens it at a key, or closes it when it is open there.
    func open(at key: String, for name: String, _ rows: [Row], spot: CGPoint? = nil) {
        // Under the pointer it goes to where the pointer is now.
        guard self.key != key || spot != nil else { return close() }
        if self.key != key { box = nil }
        (self.rows, self.name, at) = (rows, name, 0)
        self.spot = spot.map { CGRect(origin: $0, size: .zero) }
        self.key = key
    }

    func close() { (key, rows, box, spot, own) = (nil, [], nil, nil, nil) }

    func press(_ row: Int) {
        guard rows.indices.contains(row) else { return }
        let act = rows[row].act
        close()
        act()
    }

    enum Step { case up, down, first, last, press, leave }
    func step(_ step: Step) {
        let many = rows.count
        guard many > 0 else { return close() }
        switch step {
        case .up: at = (at - 1 + many) % many
        case .down: at = (at + 1) % many
        case .first: at = 0
        case .last: at = many - 1
        case .press: press(at)
        case .leave: close()
        }
    }
}

extension View {
    /// The key that a menu opens at.
    func opensMenu(_ menu: PopMenu, _ key: String) -> some View { background { MenuKey(menu: menu, key: key) } }
}

private struct MenuKey: View {
    let menu: PopMenu
    let key: String
    var body: some View {
        if menu.key == key {
            Color.clear.onGeometryChange(for: CGRect.self) { $0.frame(in: .named("window")) } action: {
                // The key has moved: what is under the menu was scrolled, or the window is another size.
                if let was = menu.box, was != $0 { menu.close() } else { menu.box = $0 }
            }
        }
    }
}

/// Lies over the whole window.
struct PopMenuView: View {
    let menu: PopMenu
    /// Where the player bar begins.
    let foot: Double
    @Environment(\.edges) private var edges
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        if let box = menu.box, let key = menu.key {
            AtKey(box: menu.spot ?? box, head: edges.top + 8, foot: foot - 8) {
                VStack(alignment: .leading, spacing: 0) {
                    Color.clear.frame(width: 190, height: 0)
                    ForEach(Array(menu.rows.enumerated()), id: \.offset) { at, row in MenuRow(row: row, on: menu.at == at, points: { menu.at = at }) { menu.press(at) } }
                }
                .fixedSize()
                .padding(Refresh.now(7, 9))
                .background(Palette().surface1)
                .edged(.box, Palette().lineStrong)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .named("window")) } action: { if menu.key == key { menu.own = $0 } }
                .pressedOutside(true) { if menu.key == key { menu.close() } }
                .accessibilityElement(children: .contain)
                .accessibilityLabel("Edit \(menu.name)")
            }
            .id(key)
            .transition(calm ? .identity : .offset(y: -4).combined(with: .opacity).animation(.easeOut(duration: 0.16)))
        }
    }
}

private struct MenuRow: View {
    let row: PopMenu.Row
    let on: Bool
    let points: () -> Void
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            HStack(spacing: 12) {
                SignView(name: row.sign, size: 16).foregroundStyle(on ? Palette().ink : Palette().inkMuted)
                Text(row.words).font(Face.sans.font(14)).foregroundStyle(Color(0xf0f1f3)).lineLimit(1)
            }
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
            .background(on ? Color(0xffffff, 0x14 / 255.0) : .clear, in: .rect(cornerRadius: Refresh.corner(0, .small), style: .continuous))
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { if $0 { points() } }
        .hand()
    }
}

/// Under the key, or over it where there is no room under it, or beside both where it is long. On a cover, in its middle.
struct AtKey: Layout {
    let box: CGRect
    /// Between these two, clear of the clock on an iPhone.
    var head = 8.0
    let foot: Double

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize { proposal.replacingUnspecifiedDimensions() }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for one in subviews {
            let to = Self.place(one.sizeThatFits(.unspecified), at: box, in: bounds.width, head: head, foot: foot)
            one.place(at: CGPoint(x: bounds.minX + to.x, y: bounds.minY + to.y), proposal: .unspecified)
        }
    }

    static func place(_ size: CGSize, at box: CGRect, in wide: Double, head: Double = 8, foot: Double) -> CGPoint {
        let large = box.height > 90
        let left = large ? box.midX - size.width / 2 : box.minX
        var top = large ? box.midY - size.height / 2 : box.maxY + 6
        if top + size.height > foot { top = large || box.minY - size.height - 6 < head ? foot - size.height : box.minY - size.height - 6 }
        return CGPoint(x: max(8, min(left, wide - size.width - 8)), y: max(head, top))
    }
}
