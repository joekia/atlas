import SwiftUI

/// The whole window.
public struct RootView: View {
    let app: AppModel
    public init(app: AppModel) { self.app = app }

    public var body: some View {
        GeometryReader { room in
            ZStack {
                Color(0x050505)
                switch app.stage {
                case .starting(let words): Hello { Starting(words: words) }
                case .signIn(let session): Hello { SignIn(app: app, session: session) }
                case .signedIn: SignedIn(app: app)
                }
            }
            .environment(\.window, room.size)
            .environment(\.palette, app.wearsColours ? .dressed : Palette())
        }
        .ignoresSafeArea()
        .preferredColorScheme(.dark)
        // Only the font: the body's lines have room around them, which the window has not.
        .font(Face.sans.font(14))
        .foregroundStyle(Color(0xecebe7))
    }
}

/// The header, the library or Now playing, the side place, and the bar.
struct SignedIn: View {
    let app: AppModel
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let sizes = BarSizes(window), head = clamp(64, 0.091 * window.height, 90), edge = clamp(24, 0.031 * window.width, 66)
        ZStack {
            if app.nowIsOpen { Backdrop(app: app) }
            VStack(spacing: 0) {
                Header(app: app).frame(height: head)
                HStack(alignment: .top, spacing: 0) {
                    ZStack { if app.nowIsOpen { NowView(app: app) } }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    SidePlace(app: app)
                        .frame(width: 340)
                        .padding(.bottom, 14)
                        .frame(width: app.sideIsOpen ? 340 : 0, alignment: .leading)
                        .offset(x: app.sideIsOpen ? 0 : edge)
                        .clipped()
                        .padding(.leading, app.sideIsOpen ? 24 : 0)
                }
                .padding(.top, 16)
                .animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.36), value: app.sideIsOpen)
            }
            .padding(.horizontal, edge)
            .padding(.bottom, sizes.deck)
            BarView(app: app).frame(maxHeight: .infinity, alignment: .bottom)
        }
    }
}

/// The row along the top. It slides away while Now playing is open, and comes back when it is pointed at.
private struct Header: View {
    let app: AppModel
    @State private var pointed = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        GeometryReader { room in
            HStack(spacing: 28) { Text("ATLAS").type(.display, 34, line: 34, tracking: 0.045).foregroundStyle(palette.ink) }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
                .offset(y: app.headIsAway ? -room.size.height - 8 : 0)
                .animation(calm ? nil : .timingCurve(0.22, 0.8, 0.24, 1, duration: 0.45), value: app.headIsAway)
                .opacity(app.headIsAway ? 0 : 1)
                .animation(calm ? nil : .easeOut(duration: 0.32), value: app.headIsAway)
                .allowsHitTesting(!app.headIsAway)
        }
        .contentShape(.rect)
        #if os(macOS)
        .gesture(WindowDragGesture())
        #endif
        .onHover { pointed = $0; if $0 { app.headIsAway = false } }
        .task(id: [app.nowIsOpen, pointed]) {
            guard app.nowIsOpen, !pointed else { return app.headIsAway = false }
            try? await Task.sleep(for: .milliseconds(1400))
            if !Task.isCancelled { app.headIsAway = true }
        }
    }
}

/// Holds the queue, the words, who made the song, or you and the song.
private struct SidePlace: View {
    let app: AppModel
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            switch app.side {
            case .lyrics: LyricsPane(app: app, isSmall: true)
            case .queue: QueueList(app: app)
            default: Text(app.side == .credits ? "Credits" : "You and this song").type(.display, 28, line: 28, tracking: 0.012).textCase(.uppercase)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .padding(EdgeInsets(top: 14, leading: 16, bottom: 0, trailing: 16))
        .overlay { Rectangle().strokeBorder(palette.line) }
    }
}

/// The songs that are lined up. The whole of the queue's panel comes with the rest of the screens.
private struct QueueList: View {
    let app: AppModel
    @Environment(\.palette) private var palette

    var body: some View {
        let lineup = app.player.lineup
        Text("Queue").type(.display, 28, line: 28, tracking: 0.012).textCase(.uppercase)
        ScrollView {
            LazyVStack(spacing: 0) {
                ForEach(Array(zip(lineup.serials, lineup.songs)), id: \.0) { serial, song in
                    HStack(spacing: 10) {
                        CoverView(covers: app.covers, path: Covers.path(song.cover)).frame(width: 40, height: 40)
                        VStack(alignment: .leading, spacing: 0) {
                            Text(song.title ?? "").bodyText().foregroundStyle(palette.ink)
                            Text([song.artist, song.album].compactMap { $0 }.joined(separator: " · ")).small().foregroundStyle(palette.inkMuted)
                        }
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        Text(clock(song.seconds ?? 0)).data().foregroundStyle(palette.inkMuted)
                    }
                    .frame(height: 52)
                    .contentShape(.rect)
                    .onTapGesture { if let at = lineup.serials.firstIndex(of: serial) { Task { await app.player.ask("queue_jump", ["at": .number(Double(at))]) } } }
                }
            }
        }
        .scrollIndicators(.never)
    }
}
