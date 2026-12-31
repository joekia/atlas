import SwiftUI

/// The row along the top: Back, the tabs, the search, History and Settings. It slides away while Now playing is open, and
/// comes back when it is pointed at.
struct Header: View {
    let app: AppModel
    @State private var pointed = false
    @State private var touched = false
    @FocusState private var types: Bool
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window
    @Environment(\.edges) private var edges
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View { Group { if window.isSmall { small } else { wide } }.environment(\.keyRound, .field) }

    /// On a small screen the tabs stand at the foot, and the search has the room.
    private var small: some View {
        HStack(spacing: 8) {
            if app.canGoBack || app.searchIsTyped { key("back", "Back") { app.back() }.background(Color(0x050505, app.artistOpen == nil ? 0 : 0x66 / 255.0), in: .rect(cornerRadius: Refresh.corner(3, .field))) }
            if let artist = app.artistOpen {
                if app.library.line.up { Spacer(minLength: 0) } else { noLine.frame(maxWidth: .infinity, alignment: .leading) }
                #if os(iOS)
                ArtistMore(app: app, page: artist.page, artist: artist.artist)
                #endif
            } else {
                if app.library.line.up { search.frame(maxWidth: .infinity) } else { noLine.frame(maxWidth: .infinity, alignment: .leading) }
                history
                settings
            }
        }
        .padding(.leading, app.buttonsTake)
        .frame(height: 56)
        // Over an artist's picture the line comes once the page goes under it.
        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1).opacity(app.staged.map { $0.up < 24 } == true ? 0 : 1) }
        .padding(.top, edges.top)
        .onChange(of: app.searches) { typesNow() }
    }

    private var wide: some View {
        let library = app.library, isNarrow = window.width <= 1080
        return GeometryReader { room in
            HeaderRow(shift: isNarrow || !library.line.up ? 0 : 46) {
                key("back", "Back", can: app.canGoBack || app.searchIsTyped) { app.back() }.padding(.leading, app.buttonsTake)
                if Refresh.isOn { TabRow(app: app) } else {
                    HStack(spacing: isNarrow ? app.tabLook == .names ? 20 : 22 : app.tabLook == .both && window.width <= 2100 ? clamp(26, 0.03 * window.width, 54) : clamp(22, 0.026 * window.width, 54)) { ForEach(Tab.allCases, id: \.self) { TabKey(app: app, tab: $0) } }
                }
                if library.line.up { search } else { noLine }
                history
                settings
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            // An iPad has its clock over it.
            .padding(.top, edges.top)
            .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
            .overlay(alignment: .bottom) { Asking(isOn: library.isAsking) }
            .overlay(alignment: .bottom) {
                if !Refresh.isOn { ZStack { Rectangle().frame(width: 12, height: 1); Rectangle().frame(width: 1, height: 12) }.foregroundStyle(Color(0x898c90)).offset(y: 6) }
            }
            .offset(y: app.headIsAway ? -room.size.height - 8 : 0)
            .animation(calm ? nil : .timingCurve(0.22, 0.8, 0.24, 1, duration: 0.45), value: app.headIsAway)
            .opacity(app.headIsAway ? 0 : 1)
            .animation(calm ? nil : .easeOut(duration: 0.32), value: app.headIsAway)
            .allowsHitTesting(!app.headIsAway)
        }
        #if os(macOS)
        // To the window's edges: the map gets no press that was meant for this row.
        .background { WindowPlace().padding(.horizontal, -window.edge) }
        #else
        .contentShape(.rect)
        #endif
        .onHover { pointed = $0; if $0 { app.headIsAway = false } }
        #if os(iOS)
        // A finger brings them back for a while.
        .onTapGesture {
            app.headIsAway = false
            touched.toggle()
        }
        #endif
        .task(id: [app.nowIsOpen, app.tabsLeave, pointed, types, library.line.up, touched]) {
            guard app.nowIsOpen, app.tabsLeave, !pointed, !types, library.line.up else { return app.headIsAway = false }
            #if os(iOS)
            let stays = 3500
            #else
            let stays = 1400
            #endif
            try? await Task.sleep(for: .milliseconds(stays))
            if !Task.isCancelled { app.headIsAway = true }
        }
        .onChange(of: app.searches) { typesNow() }
        .zIndex(5)
    }

    private func typesNow() {
        #if os(macOS)
        types = true
        #else
        // Not while the window still has the key in hand: iOS leaves the field without the keyboard then.
        Task {
            try? await Task.sleep(for: .milliseconds(50))
            types = true
        }
        #endif
    }

    private var noLine: some View {
        VStack(alignment: window.isSmall ? .leading : .trailing, spacing: 2) {
            Text("No connection").label().foregroundStyle(palette.signal)
            Text("for \(clock(app.library.line.seconds ?? 0))").small().foregroundStyle(palette.inkMuted)
        }
    }
    private var history: some View { key("before", "History", on: !app.nowIsOpen && !app.settings.isOpen && app.library.here?.place.isHistory == true) { app.library.go(.history()) } }
    private var settings: some View {
        key("settings", app.news.isWaiting ? "Settings. There is something new" : "Settings", on: app.settings.isOpen) { app.toggleSettings() }
            .overlay(alignment: .topTrailing) { if app.news.isWaiting { RoundedRectangle(cornerRadius: Refresh.now(0, 3.5)).fill(palette.ink).frame(width: 7, height: 7).offset(x: -1, y: 1) } }
    }

    private var search: some View {
        let library = app.library
        return HStack(spacing: 0) {
            TextField("", text: Binding { library.typed } set: { library.typed = String($0.prefix(100)) }, prompt: Text("Search").foregroundStyle(app.pageIsLit ? Color(0xe8e9eb) : palette.inkFaint))
                .textFieldStyle(.plain)
                .autocorrectionDisabled()
                .font(Face.sans.font(window.isSmall ? 16 : 14))
                .foregroundStyle(palette.ink)
                .focused($types)
                #if os(iOS)
                .onChange(of: types) { app.searchIsTyped = $1 }
                .onDisappear { app.searchIsTyped = false }
                #endif
                .onSubmit { library.search(again: true) }
                .padding(.horizontal, window.width <= 1080 ? 8 : 13)
                .frame(height: window.isSmall ? 40 : Refresh.now(34, 36))
                .overlay { if Refresh.isOn {} else if types { Rectangle().strokeBorder(palette.inkMuted) } else { Rectangle().fill(Color(0xffffff, 0x23 / 255.0)).frame(height: 1).frame(maxHeight: .infinity, alignment: .bottom) } }
                .accessibilityLabel("Search artists, albums, songs and lyrics")
            key("search", "Search", edge: Refresh.now(Self.edge, .clear)) { library.search(again: true) }
        }
        // One field, with its key in it.
        .refreshed { $0.background(palette.surface1).edged(.field, types ? palette.inkMuted : palette.line).animation(calm ? nil : Refresh.settle, value: types) }
        .frame(width: window.isSmall ? nil : window.width <= 1080 ? 150 - min(40, app.buttonsTake) : clamp(150, 0.17 * window.width, 300))
    }

    private static let edge = Color(0xffffff, 0x24 / 255.0)

    private func key(_ sign: String, _ words: String, on: Bool = false, can: Bool = true, edge: Color = Self.edge, _ press: @escaping () -> Void) -> some View {
        BoxKey(sign: sign, words: words, size: window.isSmall ? CGSize(width: 40, height: 40) : CGSize(width: 34, height: 34), on: on, can: can, ink: palette.ink, edge: edge, hoverEdge: edge == .clear ? .clear : Color(0xffffff, 0x55 / 255.0), hoverGround: Color(0xffffff, 0x0c / 255.0), press: press)
    }
}

/// The tabs in the new look: all as wide as each other, and one dot that goes from tab to tab.
private struct TabRow: View {
    let app: AppModel
    @State private var last = 0
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let wide = window.width, open = Tab.allCases.firstIndex { app.isOpen($0) }
        let step = app.tabLook == .icons ? clamp(44, 0.04 * wide, 64) : app.tabLook == .both && wide > 2100 ? 144 : wide <= 820 ? (false.orTouch ? 66 : 60) : wide <= 1080 ? 68 : clamp(72, 0.066 * wide, 116)
        Rail(at: open, wide: step, inset: 0, ground: .clear, rests: false) { ForEach(Tab.allCases, id: \.self) { tab in TabKey(app: app, tab: tab, wide: step - 8).slidTo { app.library.go(tab.place) }.padding(.horizontal, 4) } }
            .overlay(alignment: .bottomLeading) {
                Circle().fill(Palette().ink).frame(width: 4, height: 4)
                    .offset(x: (step - 4) / 2 + Double(open ?? last) * step, y: 4)
                    .animation(calm || open == nil ? nil : Refresh.settle, value: open)
                    .opacity(open == nil ? 0 : 1)
                    .animation(calm ? nil : Refresh.press, value: open == nil)
            }
            .onChange(of: open, initial: true) { if let open { last = open } }
    }
}

extension AppModel {
    /// Whether this tab's page is the one on show.
    func isOpen(_ tab: Tab) -> Bool { !nowCovers && !settings.isOpen && library.here?.place.tab == tab }
}

/// A tab: its sign over its name, and a dot under the one that is open.
struct TabKey: View {
    let app: AppModel
    let tab: Tab
    /// In the new look all of them have this width.
    var wide: Double?
    @State private var hovered = false
    @Environment(\.isSlidOver) private var slidOver
    @Environment(\.accessibilityReduceMotion) private var calm
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        let look = app.tabLook, on = app.isOpen(tab), isUnder = slidOver ?? on
        Button { app.library.go(tab.place) } label: {
            // Its sign, its name, or both: the sign over the name, or beside it in a very wide window.
            let across = self.wide, wide = window.width, isBeside = look == .both && wide > 2100, dotIsLeft = !window.isSmall && (look == .names || isBeside)
            let size = window.isSmall ? look == .names ? 12 : 10 : look == .names ? wide <= 1080 ? 13 : clamp(14, 0.0108 * wide, 18) : isBeside ? clamp(14, 0.0115 * wide, 18) : 13
            let sign = { (size: Double) in SignView(name: tab.sign, size: size).offset(y: across != nil && hovered && !calm ? -2 : 0).animation(calm ? nil : Refresh.settle, value: hovered) }
            let name = Text(tab.name).font(Face.sansSemi.font(size)).fixedSize().frame(height: size)
            Group {
                switch look {
                case .icons: sign(window.isSmall ? 24 : 20)
                case .names: name
                case .both: if isBeside { HStack(spacing: 8) { sign(16); name } } else { VStack(spacing: 6) { sign(window.isSmall ? 20 : 16); name } }
                }
            }
            .foregroundStyle(isUnder || hovered && slidOver == nil ? .white : app.pageIsLit ? Color(0xe8e9eb) : Color(0xa3a4a6))
            .padding(.vertical, look == .both && !isBeside ? 6 : 12)
            .frame(width: across.map { CGFloat($0) })
            .overlay(alignment: look == .names || isBeside ? .topTrailing : .top) { waiting(isAtEnd: look == .names || isBeside, by: look == .names ? 6 : 4) }
            .overlay(alignment: dotIsLeft ? .leading : .bottom) { if on, !window.isSmall, across == nil { Circle().fill(.white).frame(width: 4, height: 4).offset(x: dotIsLeft ? -11 : 0, y: dotIsLeft ? 0 : look == .icons ? -1 : 3) } }
            .contentShape(.rect)
        }
        .buttonStyle(KeyStyle())
        .fixedSize()
        .onHover { hovered = $0 }
        .hand()
        // Without its name, a tab says it when it is pointed at.
        .help(look == .icons ? tab.name : "")
        .accessibilityLabel(tab == .inbox ? app.library.trays.says : tab.name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// How many wait, at the corner of the sign. When none do, a square says that something wanted came.
    @ViewBuilder private func waiting(isAtEnd: Bool, by over: Double) -> some View {
        let trays = app.library.trays
        if tab == .inbox, trays.waits > 0 {
            Text(trays.waits > 99 ? "99+" : "\(trays.waits)").font(Face.mono.font(10).weight(.semibold)).foregroundStyle(palette.inkInverse).fixedSize().padding(.horizontal, 3)
                .frame(minWidth: 14, minHeight: 14, maxHeight: 14).background(palette.ink, in: .rect(cornerRadius: Refresh.now(0, 7))).frame(width: 0, alignment: .leading).offset(x: isAtEnd ? -over : 4)
        } else if tab == .inbox, trays.newsWaits > 0 {
            RoundedRectangle(cornerRadius: Refresh.now(0, 3.5)).fill(palette.ink).frame(width: 7, height: 7).frame(width: 0, alignment: .leading).offset(x: isAtEnd ? -over : 8, y: 4)
        }
    }
}

/// Back at the left, the tabs in the middle of what the keys at the right leave, and the search before those keys.
private struct HeaderRow: Layout {
    let shift: Double
    private let gap = 12.0

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize { proposal.replacingUnspecifiedDimensions() }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let wide = subviews.map { $0.sizeThatFits(.unspecified).width }
        let ends = wide[3] + wide[4] + 2 * gap, left = bounds.width - ends - wide[1] - 2 * gap
        // Two equal shares beside the tabs, unless what stands in one needs more.
        let first = max(wide[0], min(left / 2, left - wide[2])), third = left - first
        func put(_ at: Int, _ x: Double) { subviews[at].place(at: CGPoint(x: bounds.minX + x, y: bounds.midY), anchor: .leading, proposal: .unspecified) }
        put(0, 0)
        put(1, first + gap + shift)
        put(2, first + gap + wide[1] + gap + third - wide[2])
        put(3, bounds.width - wide[4] - gap - wide[3])
        put(4, bounds.width - wide[4])
    }
}
