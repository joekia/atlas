import SwiftUI

/// Words over several lines that are about as long as each other: as narrow as it goes without another line.
struct Balanced: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let words = subviews.first else { return .zero }
        guard let room = proposal.width, room.isFinite else { return words.sizeThatFits(.unspecified) }
        return words.sizeThatFits(.init(width: narrowest(words, room), height: nil))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let words = subviews.first else { return }
        words.place(at: bounds.origin, proposal: .init(width: narrowest(words, proposal.width ?? bounds.width), height: nil))
    }

    private func narrowest(_ words: LayoutSubview, _ room: Double) -> Double {
        let high = words.sizeThatFits(.init(width: room, height: nil)).height
        guard room.isFinite, high > words.sizeThatFits(.unspecified).height + 1 else { return room }
        var (little, enough) = (room / 2, room)
        while enough - little > 1 {
            let middle = (little + enough) / 2
            if words.sizeThatFits(.init(width: middle, height: nil)).height > high + 0.5 { little = middle } else { enough = middle }
        }
        return enough.rounded(.up)
    }
}
