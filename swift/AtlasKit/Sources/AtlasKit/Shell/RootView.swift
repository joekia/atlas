import SwiftUI

/// The whole window.
public struct RootView: View {
    let app: AppModel
    /// For pictures of a screen that keeps something for itself.
    private let given: EdgeInsets?
    #if os(iOS)
    @State private var keyboard = Keyboard()
    /// How high the clock's row is, for each width: an iPad has it, and an iPhone on its side has none.
    @State private var clocks: [Double: Double] = [:]
    #endif
    public init(app: AppModel) { (self.app, given) = (app, nil) }
    init(app: AppModel, edges: EdgeInsets?) { (self.app, given) = (app, edges) }

    #if os(iOS)
    /// An iPad's window that does not fill the screen has three buttons in its corner, as on the Mac. How far they reach over
    /// the page.
    private static func buttons(_ room: GeometryProxy, _ whole: CGSize) -> Double {
        guard UIDevice.current.userInterfaceIdiom == .pad, #available(iOS 26, *) else { return 0 }
        let screen = (Keyboard.window?.screen ?? .main).bounds.size, corner = room.containerCornerInsets.topLeading.width
        guard whole.width < screen.width - 1 || whole.height < screen.height - 1 else { return 0 }
        return max(0, corner - (whole.isSmall ? 16 : 24))
    }
    #endif

    public var body: some View {
        GeometryReader { room in
            // While the window has the whole screen, the page under it keeps the size it had.
            #if os(macOS)
            let whole = room.size, edges = given ?? EdgeInsets()
            #else
            let safe = room.safeAreaInsets, wide = room.size.width + safe.leading + safe.trailing
            // The clock goes for a video and for the map alone. What is under them keeps its place meanwhile.
            let edges = EdgeInsets(top: max(safe.top, clocks[wide] ?? 0), leading: safe.leading, bottom: safe.bottom, trailing: safe.trailing), whole = CGSize(width: wide, height: room.size.height + safe.top + safe.bottom)
            #endif
            #if os(macOS)
            let size = app.screen.kept ?? whole
            #else
            // An iPhone on its side shows only what has the whole screen. The page under it stays as it is upright.
            let lies = UIDevice.current.userInterfaceIdiom == .phone && whole.width > whole.height
            let size = lies ? CGSize(width: whole.height, height: whole.width) : app.screen.kept ?? whole
            #endif
            ZStack {
                Color(0x050505)
                switch app.stage {
                case .starting(let words): Hello(app: app) { Starting(words: words) }
                #if os(macOS)
                case .signIn(let session): Hello(app: app) { SignIn(app: app, session: session) }
                #else
                case .signIn(let session): Hello(app: app) { SignIn(app: app, session: session) }.padding(.bottom, keyboard.high)
                #endif
                case .signedIn: SignedIn(app: app, whole: whole)
                }
            }
            #if !os(macOS)
            .frame(width: whole.width, height: whole.height)
            .ignoresSafeArea()
            #endif
            .environment(\.window, size).environment(\.sliding, app.sliding)
            .environment(\.edges, edges)
            #if !os(macOS)
            .environment(\.keyboard, keyboard.high)
            .onChange(of: edges.top, initial: true) { clocks[whole.width] = edges.top }
            .onChange(of: Self.buttons(room, whole), initial: true) { app.buttonsTake = $1 }
            .onChange(of: size.isSmall, initial: true) { app.isSmall = $1 }
            .onChange(of: size.width <= 900, initial: true) { app.isUpright = $1 }
            .sheet(isPresented: Binding { app.devicesAreUp } set: { app.devicesAreUp = $0 }) { DevicesSheet(app: app) }
            .sheet(isPresented: Binding { app.downloads.listIsUp } set: { app.downloads.listIsUp = $0 }) { DownloadsSheet(app: app) }
            // A telephone is held upright, but for what has all of the screen.
            .onChange(of: app.mayLie, initial: true) { Upright.turns(free: $1) }
            .onChange(of: lies, initial: true) { app.lays($1) }
            .onChange(of: app.hasScreen) { if !$1 { app.screenIsFree() } }
            .onReceive(NotificationCenter.default.publisher(for: UIDevice.orientationDidChangeNotification)) { _ in if UIDevice.current.orientation == .portrait { app.stands() } }
            #endif
            .environment(\.palette, app.isLit ? .dressed : Palette())
            .environment(\.cards, Cards(window: size, sideIsOpen: app.sideIsOpen))
        }
        #if os(macOS)
        .background { WindowRow(app: app, away: app.stage == .signedIn && (app.isBare ? !app.map.rowIsPointed : app.headIsAway), isIn: app.stage == .signedIn) }
        .ignoresSafeArea()
        #else
        .ignoresSafeArea(.keyboard)
        .background { TouchesBeside { [weak app] in app?.touched(beside: $0) } }
        .background { Fingers { [weak app] in app?.room.touched = .now } scrolls: { [weak app] in app?.room.touch() } points: { [weak app] in app?.room.points($0) } }
        // A video's and the picture's across the room is the whole screen.
        .statusBarHidden(app.screen.isOn || app.isBare || app.watch.on != nil)
        .persistentSystemOverlays(app.screen.isOn ? .hidden : .automatic)
        #endif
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
    @Environment(\.edges) private var edges
    @Environment(\.keyboard) private var keyboard
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let small = window.isSmall, deck = small ? SmallFoot.high(edges) : BarSizes(window).deck, head = small ? edges.top + 56 : max(clamp(64, 0.091 * window.height, 90), edges.top + 64), edge = window.edge
        ZStack {
            page(deck, head, edge)
                .frame(width: window.width, height: window.height)
                // All of the window is a video's, or shows the song across the room: nothing here is drawn, and no key of the
                // keyboard gets here.
                .opacity(app.isCovered || app.isLaid ? 0 : 1)
                .disabled(app.isCovered || app.isLaid)
                .accessibilityHidden(app.watch.on != nil || app.room.isOpen)
                .frame(width: whole.width, height: whole.height, alignment: .topLeading)
            WatchView(app: app).environment(\.window, whole)
            RoomView(app: app).environment(\.window, whole)
            Veil(screen: app.screen)
            if app.room.isOver { RoomHands(room: app.room) }
        }
        .coordinateSpace(.named("window"))
        .onChange(of: calm, initial: true) { (app.moving.isCalm, app.library.thisDay.isCalm) = (calm, calm) }
        .onChange(of: app.moves, initial: true) { app.moving.follow(app.moves) }
        .onChange(of: app.nowCovers, initial: true) { app.moving.pagesAreCovered = app.nowCovers }
    }

    private func page(_ deck: Double, _ head: Double, _ edge: Double) -> some View {
        let isSmall = window.isSmall, isOver = app.nowComesUp && !isSmall, hasNow = app.nowIsOpen && !isSmall && !isOver
        return ZStack {
            if hasNow { Backdrop(app: app) }
            if let light = app.litBy { SleeveLight(covers: app.covers, of: light.covers, tint: Binding { app.tint } set: { app.tint = $0 }).id(light.id).transition(.identity) }
            if app.mapIsDrawn { MapView(app: app) }
            if let page = app.staged { ArtistStage(app: app, page: page).id(ObjectIdentifier(page)).transition(.identity) }
            if !(isSmall || isOver) || !app.nowCovers { VStack(spacing: 0) {
                Group { if isOver { Color.clear.allowsHitTesting(false) } else if app.isBare { BareRow() } else { Header(app: app).modifier(MapChrome(app: app)) } }.frame(height: head)
                if app.mapIsDrawn { Color.clear.allowsHitTesting(false) } else { HStack(alignment: .top, spacing: 0) {
                    ZStack { if hasNow { now(deck).padding(.top, 16) } else if app.settings.isOpen { SettingsView(app: app).padding(.top, 16).onGeometryChange(for: CGFloat.self, of: \.size.height) { app.pageIsHigh = $0 } } else { PageView(app: app).padding(.top, 16 - PageView.above).onGeometryChange(for: CGFloat.self, of: \.size.height) { app.pageIsHigh = $0 } } }
                        .offset(x: app.pulledBack)
                        .frame(maxWidth: window.isSmall ? window.width - 2 * edge : .infinity, maxHeight: .infinity, alignment: .topLeading)
                    // In a narrow window it is under the page, and scrolls with it.
                    if window.width > 900 { Group { if isOver { besideRoom } else { beside(edge) } }.padding(.top, 16) }
                }
                .animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.36), value: app.sideIsOpen) }
            }
            .padding(.horizontal, app.isBare ? 0 : edge)
            .padding(.bottom, isSmall ? 0 : max(deck, keyboard))
            // The foot floats: the page goes on under it, and ends over it.
            .safeAreaPadding(.bottom, isSmall ? max(deck, keyboard) : 0)
            // Now playing may wear the artist's look over a page that does not.
            .environment(\.palette, app.pageIsLit ? .dressed : Palette()) }
            if app.mapIsOn, !app.isBare, !window.isSmall { BesideMap(app: app, edge: edge).padding(.top, head + 14).padding(.bottom, deck) }
            if isOver {
                if app.nowIsOpen {
                    WideNow(app: app, deck: deck) {
                        HStack(alignment: .top, spacing: 0) {
                            now(deck).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                            if window.width > 900 { besideRoom }
                        }
                        .padding(EdgeInsets(top: head + 16, leading: edge, bottom: max(deck, keyboard), trailing: edge))
                    }
                    .environment(\.palette, app.isLit ? .dressed : Palette())
                    .transition(.identity)
                }
                // These two stay where they are, whatever comes and goes under them.
                VStack(spacing: 0) {
                    Group { if app.isBare { BareRow() } else { Header(app: app).modifier(MapChrome(app: app)) } }.frame(height: head)
                    HStack(spacing: 0) {
                        Spacer(minLength: 0)
                        if window.width > 900, app.nowIsOpen || !app.mapIsDrawn { beside(edge) }
                    }
                    .padding(.top, 16)
                    .frame(maxHeight: .infinity, alignment: .top)
                }
                .animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.36), value: app.sideIsOpen)
                .padding(.horizontal, app.isBare ? 0 : edge)
                .padding(.bottom, max(deck, keyboard))
            }
            #if os(iOS)
            if app.mapIsOn, !app.isBare {
                MapKey(map: app.map).modifier(MapChrome(app: app))
                    .padding(.trailing, (isSmall ? 16 : edge) + (app.sideIsOpen && !isSmall ? 352 : 0)).padding(.bottom, deck + 14)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
            }
            #endif
            // The map gets no press that was meant for the bar.
            if app.mapIsOn, !app.isBare {
                VStack(spacing: 0) {
                    Spacer(minLength: 0).allowsHitTesting(false)
                    Color.clear.frame(height: deck).contentShape(.rect).onTapGesture {}
                }
            }
            if !app.isBare { NewsView(app: app, head: head, edge: edge).modifier(MapChrome(app: app, can: isSmall)).padding(.bottom, deck) }
            if isSmall { if !app.isBare, !app.nowCovers { SmallFoot(app: app).modifier(MapChrome(app: app)).frame(maxHeight: .infinity, alignment: .bottom) } } else if !app.isBare { BarView(app: app).modifier(MapChrome(app: app)).frame(maxHeight: .infinity, alignment: .bottom) }
            if app.picks.page != nil, !app.nowIsOpen {
                PicksMenu(app: app, most: window.height - head - deck - 34)
                    .liesOver(app, "picks")
                    .transition(calm ? .identity : .asymmetric(insertion: .offset(y: -6).combined(with: .opacity).animation(.easeOut(duration: 0.22)), removal: .identity))
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                    .padding(.top, head + 14).padding(.trailing, edge)
            }
            #if os(iOS)
            // While somebody types and nothing was found yet, a touch on the page only ends that.
            if app.searchIsTyped, !app.resultsAreOn {
                Color.clear.contentShape(.rect).gesture(DragGesture(minimumDistance: 0).onChanged { _ in app.endSearch() })
                    .accessibilityElement().accessibilityLabel("End the search").accessibilityAddTraits(.isButton).accessibilityAction { app.endSearch() }
                    .padding(.top, head).padding(.bottom, isSmall ? 0 : deck)
            }
            if isSmall, !app.nowIsOpen, !app.mapIsOn, app.library.canGoBack || app.settings.isOpen { BackPull(app: app).padding(.top, head).padding(.bottom, deck) }
            QueuedNote(library: app.library).frame(maxHeight: .infinity, alignment: .bottom).padding(.bottom, deck + 14 + app.handfulIsHigh)
            #endif
            if isSmall, app.nowIsOpen { NowSheet(app: app).transition(.identity) }
            if !app.isBare { HandfulBar(app: app).padding(.trailing, app.sideIsOpen && window.width > 900 ? 364 : 0).frame(maxHeight: .infinity, alignment: .bottom).padding(.bottom, max(deck, keyboard) + 10) }
            CarryLayer(app: app)
            PopMenuView(menu: app.menu, foot: window.height - deck)
            AskView(app: app)
        }
        #if os(iOS)
        .gesture(WindowPull(app: app, window: window, deck: deck))
        #endif
    }

    private func beside(_ edge: Double) -> some View {
        SidePlace(app: app)
            .frame(width: 340)
            // The menu of an artist's look stands in its place, and is not always as high.
            .opacity(Refresh.isOn && app.picks.page != nil && !app.nowIsOpen ? 0 : 1)
            .frame(width: app.sideIsOpen ? 340 : 0, alignment: .leading)
            .offset(x: app.sideIsOpen ? 0 : edge)
            .clipped()
            .padding(.leading, app.sideIsOpen ? 24 : 0)
    }
    private var besideRoom: some View { Color.clear.frame(width: app.sideIsOpen ? 364 : 0).allowsHitTesting(false) }

    @ViewBuilder private func now(_ deck: Double) -> some View {
        if window.width > 900 || !app.sideIsOpen { NowView(app: app) } else {
            ScrollView {
                VStack(spacing: 16) {
                    NowView(app: app).frame(height: max(300, window.height - deck - 100))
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
    /// What the box lies on, over the map.
    var floor: Color?
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            box.padding(.bottom, isUnder ? 0 : 14)
            if !app.library.line.up { said("Navidrome can't be reached. \(app.library.line.why ?? "") Songs marked ↓ are available offline. Search and edits return when connected.").foregroundStyle(palette.signal) }
            if let note = app.session?.note, !note.isEmpty { said(note).foregroundStyle(palette.inkMuted) }
        }
        .frame(maxWidth: .infinity, maxHeight: isUnder ? nil : .infinity, alignment: .topLeading)
    }

    /// Dark behind the box alone, and as round as it is: over the map, and over the picture of an artist.
    private var ground: Color? { floor ?? (app.staged == nil ? nil : Color(0x050505, 0xa8 / 255.0)) }

    private func said(_ words: String) -> some View {
        Text(words).small().fixedSize(horizontal: false, vertical: true)
            .padding(ground == nil ? 0 : 10).background(ground ?? .clear).rounded(.card)
    }

    private var box: some View {
        // In the new look the queue and the words share a shell, and let the colours of Now playing through.
        let isShell = Refresh.isOn && (app.side == .queue || app.side == .lyrics)
        return VStack(alignment: .leading, spacing: 16) {
            switch app.side {
            case .lyrics: LyricsPane(app: app, isSmall: true)
            case .queue: QueuePanel(app: app, most: isUnder ? 0.5 * window.height : nil)
            case .credits: PeoplePanel(app: app)
            case .yours: YoursPanel(app: app)
            case .devices: DevicesPanel(app: app, isInBox: true)
            }
        }
        .environment(\.isOnPage, false)
        .frame(maxWidth: .infinity, maxHeight: isUnder ? nil : .infinity, alignment: .topLeading)
        .padding(isShell ? EdgeInsets(top: 13, leading: 13, bottom: 1, trailing: 13) : EdgeInsets(top: 15, leading: 17, bottom: 1, trailing: 17))
        .frame(height: isUnder && app.side != .queue ? 0.6 * window.height : nil, alignment: .top)
        .background(ground ?? (isShell && app.nowIsOpen ? Color(0x050505, 0.32) : .clear))
        .edged(isShell ? .player : .box, palette.line)
    }
}
