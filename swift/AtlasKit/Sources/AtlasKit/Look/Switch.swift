import SwiftUI

/// Something to switch on and off: its name, a line under it when it needs one, and the switch at the right.
struct SwitchRow: View {
    let words: String
    var more: String?
    @Binding var on: Bool
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button { on.toggle() } label: {
            HStack(spacing: 24) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(words).bodyText().foregroundStyle(on || hovered ? palette.ink : Color(0xa3a8b1))
                    if let more { Text(more).small().foregroundStyle(palette.inkMuted) }
                }
                Spacer(minLength: 0)
                SwitchSign(on: on, hovered: hovered)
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
