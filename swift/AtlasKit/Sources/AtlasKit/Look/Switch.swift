import SwiftUI

/// Something to switch on and off: its name, a line under it when it needs one, and the switch at the right.
struct SwitchRow: View {
    let words: String
    var more: String?
    @Binding var on: Bool
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        Button { on.toggle() } label: {
            HStack(spacing: 24) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(words).bodyText().foregroundStyle(on || hovered ? palette.ink : Color(0xa3a8b1))
                    if let more { Text(more).small().foregroundStyle(palette.inkMuted) }
                }
                Spacer(minLength: 0)
                let round = Refresh.corner(0) > 0 ? 10.0 : 0
                RoundedRectangle(cornerRadius: round).fill(on ? palette.ink : .clear)
                    .overlay { RoundedRectangle(cornerRadius: round).strokeBorder(on || hovered ? palette.ink : Color(0xffffff, 0x80 / 255.0)) }
                    .overlay(alignment: .leading) { RoundedRectangle(cornerRadius: round).fill(on ? Color(0x0a0a0a) : Color(0xa3a8b1)).frame(width: 12, height: 12).offset(x: on ? 22 : 4) }
                    .frame(width: 38, height: 20)
                    .animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.16), value: on)
            }
            .frame(minHeight: 34)
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
        .accessibilityRepresentation { Toggle(words, isOn: $on) }
    }
}
