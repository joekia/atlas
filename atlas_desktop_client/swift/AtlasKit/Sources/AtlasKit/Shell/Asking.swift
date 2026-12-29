import SwiftUI

/// A small light that runs along the line under the tabs while a page is asked for. It comes only when that takes a while, and goes
/// with the answer.
struct Asking: View {
    /// Seconds. A test has no patience.
    static var after = 0.35

    let isOn: Bool
    @State private var shows = false

    var body: some View {
        ZStack { if shows { Light().transition(.opacity) } }
            .frame(maxWidth: .infinity, maxHeight: 1)
            .clipped()
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .task(id: isOn) {
                if isOn { try? await Task.sleep(for: .seconds(Self.after)) }
                guard !Task.isCancelled, shows != isOn else { return }
                withAnimation(.easeOut(duration: 0.2)) { shows = isOn }
            }
    }

    private struct Light: View {
        @State private var far = false
        @Environment(\.palette) private var palette
        @Environment(\.accessibilityReduceMotion) private var calm

        var body: some View {
            GeometryReader { room in
                let wide = calm ? room.size.width : 0.22 * room.size.width
                LinearGradient(colors: [palette.ink.opacity(0), palette.ink, palette.ink.opacity(0)], startPoint: .leading, endPoint: .trailing)
                    .frame(width: wide, height: 1)
                    .opacity(calm ? 0.5 : 1)
                    .offset(x: calm ? 0 : far ? room.size.width : -wide)
                    .onAppear { if !calm { withAnimation(.linear(duration: 1.4).repeatForever(autoreverses: false)) { far = true } } }
            }
        }
    }
}
