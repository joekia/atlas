import SwiftUI

/// One of the names along the top of a page, with how many there are and whether something is new.
struct TabName: View {
    let words: String
    var count = 0
    var size = 30.0
    let on: Bool
    var isNews = false
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View { if Refresh.isOn { OnRail(words: words, count: count, size: size, on: on, isNews: isNews, press: press).slidTo { press() } } else { lined } }

    private var lined: some View {
        Button(action: press) {
            HStack(alignment: .firstTextBaseline, spacing: size < 30 ? 7 : 10) {
                Text(words).type(.display, size, line: size).textCase(.uppercase).foregroundStyle(on || hovered ? Color(0xf6f6f4) : palette.inkMuted)
                if count > 0 { Text("\(count)").data().foregroundStyle(on ? palette.inkMuted : palette.inkFaint) }
                if isNews { Rectangle().fill(palette.ink).frame(width: 7, height: 7).alignmentGuide(.firstTextBaseline) { $0[.bottom] + size / 4 } }
            }
            .fixedSize()
            .padding(.bottom, 12)
            .overlay(alignment: .bottom) { if on { Rectangle().fill(Color(0xf6f6f4)).frame(height: 2) } }
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Over the light of a `Rail`, which says which one is on.
private struct OnRail: View {
    let words: String, count: Int, size: Double
    let on: Bool, isNews: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.isSlidOver) private var slidOver
    @Environment(\.palette) private var palette

    var body: some View {
        let isUnder = slidOver ?? on
        return Button(action: press) {
            HStack(spacing: 8) {
                Text(words).type(.display, size, line: size).textCase(.uppercase).foregroundStyle(isUnder || hovered && slidOver == nil ? Color(0xf6f6f4) : palette.inkMuted)
                if count > 0 { Text("\(count)").data().foregroundStyle(isUnder ? palette.inkMuted : palette.inkFaint) }
                if isNews { Circle().fill(palette.ink).frame(width: 7, height: 7) }
            }
            .lineLimit(1).minimumScaleFactor(0.7)
            .frame(maxWidth: .infinity).frame(height: 36)
            // Over the whole height of the rail.
            .contentShape(Rectangle().inset(by: -4))
        }
        .buttonStyle(KeyStyle()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}
