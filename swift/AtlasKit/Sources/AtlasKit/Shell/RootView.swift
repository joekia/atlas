import SwiftUI

/// The whole window.
public struct RootView: View {
    let app: AppModel
    public init(app: AppModel) { self.app = app }

    public var body: some View {
        GeometryReader { room in
            // While the window has the whole screen, the page under it keeps the size it had.
            let size = app.screen.kept ?? room.size
            ZStack {
                Color(0x050505)
                switch app.stage {
                case .starting(let words): Hello(app: app) { Starting(words: words) }
                case .signIn(let session): Hello(app: app) { SignIn(app: app, session: session) }
                case .signedIn: SignedIn(app: app, whole: room.size)
                }
            }
            .environment(\.window, size)
            .environment(\.palette, app.isLit ? .dressed : Palette())
            .environment(\.cards, Cards(window: size, sideIsOpen: app.sideIsOpen))
        }
        #if os(macOS)
        .background { WindowRow(app: app, away: app.stage == .signedIn && (app.isBare ? !app.map.rowIsPointed : app.headIsAway), isIn: app.stage == .signedIn) }
        #endif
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
    /// All of the window, which is more than the page has while it is as large as the screen.
    let whole: CGSize
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let sizes = BarSizes(window), head = clamp(64, 0.091 * window.height, 90), edge = clamp(24, 0.031 * window.width, 66)
        ZStack {
            page(sizes, head, edge)
                .frame(width: window.width, height: window.height)
                // All of the window is a video's, or shows the song across the room: nothing here is drawn, and no key of the
                // keyboard gets here.
                .opacity(app.isCovered ? 0 : 1)
                .disabled(app.isCovered)
                .accessibilityHidden(app.watch.on != nil || app.room.isOpen)
                .frame(width: whole.width, height: whole.height, alignment: .topLeading)
            WatchView(app: app).environment(\.window, whole)
            RoomView(app: app).environment(\.window, whole)
            Veil(screen: app.screen)
            if app.room.isOver { RoomHands(room: app.room) }
        }
        .coordinateSpace(.named("window"))
        .onChange(of: calm, initial: true) { app.moving.isCalm = calm }
        .onChange(of: app.moves, initial: true) { app.moving.follow(app.moves) }
        .onChange(of: app.nowIsOpen, initial: true) { app.moving.pagesAreCovered = app.nowIsOpen }
    }

    private func page(_ sizes: BarSizes, _ head: Double, _ edge: Double) -> some View {
        ZStack {
            if app.nowIsOpen { Backdrop(app: app) }
            if let light = app.litBy { SleeveLight(covers: app.covers, of: light.covers, tint: Binding { app.tint } set: { app.tint = $0 }).id(light.id).transition(.identity) }
            if app.mapIsOn { MapView(app: app) }
            if let page = app.staged { ArtistStage(app: app, page: page).id(ObjectIdentifier(page)).transition(.identity) }
            VStack(spacing: 0) {
                Group { if app.isBare { BareRow(high: head) } else { Header(app: app).modifier(MapChrome(app: app)) } }.frame(height: head)
                if app.mapIsOn { Color.clear.allowsHitTesting(false) } else { HStack(alignment: .top, spacing: 0) {
                    ZStack { if app.nowIsOpen { now(sizes) } else if app.settings.isOpen { SettingsView(app: app).onGeometryChange(for: CGFloat.self, of: \.size.height) { app.pageIsHigh = $0 } } else { PageView(app: app).onGeometryChange(for: CGFloat.self, of: \.size.height) { app.pageIsHigh = $0 } } }
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    // In a narrow window it is under the page, and scrolls with it.
                    if window.width > 900 {
                        SidePlace(app: app)
                            .frame(width: 340)
                            .frame(width: app.sideIsOpen ? 340 : 0, alignment: .leading)
                            .offset(x: app.sideIsOpen ? 0 : edge)
                            .clipped()
                            .padding(.leading, app.sideIsOpen ? 24 : 0)
                    }
                }
                .padding(.top, 16)
                .animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.36), value: app.sideIsOpen) }
            }
            .padding(.horizontal, app.isBare ? 0 : edge)
            .padding(.bottom, sizes.deck)
            if app.mapIsOn, !app.isBare { BesideMap(app: app, edge: edge).padding(.top, head + 14).padding(.bottom, sizes.deck) }
            // The map gets no press that was meant for the header or the bar.
            if app.mapIsOn, !app.isBare {
                VStack(spacing: 0) {
                    BareRow(high: head).frame(height: head)
                    Spacer(minLength: 0).allowsHitTesting(false)
                    Color.clear.frame(height: sizes.deck).contentShape(.rect).onTapGesture {}
                }
            }
            if !app.isBare { NewsView(app: app, head: head, edge: edge).padding(.bottom, sizes.deck) }
            if !app.isBare { BarView(app: app).modifier(MapChrome(app: app)).frame(maxHeight: .infinity, alignment: .bottom) }
            if app.picks.page != nil, !app.nowIsOpen {
                PicksMenu(app: app, most: window.height - head - sizes.deck - 34)
                    .transition(calm ? .identity : .asymmetric(insertion: .offset(y: -6).combined(with: .opacity).animation(.easeOut(duration: 0.22)), removal: .identity))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                    .padding(.top, head + 14).padding(.trailing, edge)
            }
            PopMenuView(menu: app.menu, foot: window.height - sizes.deck)
            AskView(asks: app.library.asks)
        }
    }

    @ViewBuilder private func now(_ sizes: BarSizes) -> some View {
        if window.width > 900 || !app.sideIsOpen { NowView(app: app) } else {
            ScrollView {
                VStack(spacing: 16) {
                    NowView(app: app).frame(height: max(300, window.height - sizes.deck - 100))
                    SidePlace(app: app, isUnder: true)
                }
                .padding(.bottom, 16)
            }
        }
    }
}

/// Holds the queue, the words, who made the song, or you and the song.
struct SidePlace: View {
    let app: AppModel
    /// The page and this place are under one another, and scroll together: the parts that fill the place are only so high.
    var isUnder = false
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            box.padding(.bottom, isUnder ? 0 : 14)
            if !app.library.line.up { said("Navidrome can't be reached. \(app.library.line.why ?? "") Songs marked ↓ are available offline. Search and edits return when connected.").foregroundStyle(palette.signal) }
            if let note = app.session?.note, !note.isEmpty { said(note).foregroundStyle(palette.inkMuted) }
        }
        .frame(maxWidth: .infinity, maxHeight: isUnder ? nil : .infinity, alignment: .topLeading)
        .background(app.staged == nil ? .clear : Color(0x050505, 0xa8 / 255.0))
    }

    private func said(_ words: String) -> some View { Text(words).small().fixedSize(horizontal: false, vertical: true) }

    private var box: some View {
        VStack(alignment: .leading, spacing: 16) {
            switch app.side {
            case .lyrics: LyricsPane(app: app, isSmall: true)
            case .queue: QueuePanel(app: app, most: isUnder ? 0.5 * window.height : nil)
            case .credits: PeoplePanel(app: app)
            case .yours: YoursPanel(app: app)
            }
        }
        .environment(\.isOnPage, false)
        .frame(maxWidth: .infinity, maxHeight: isUnder ? nil : .infinity, alignment: .topLeading)
        .padding(EdgeInsets(top: 15, leading: 17, bottom: 1, trailing: 17))
        .frame(height: isUnder && app.side != .queue ? 0.6 * window.height : nil, alignment: .top)
        .overlay { Rectangle().strokeBorder(palette.line) }
    }
}
