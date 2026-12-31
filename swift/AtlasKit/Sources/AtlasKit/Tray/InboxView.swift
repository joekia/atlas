import SwiftUI

/// The Inbox: all that is new, on one page with five names.
struct InboxView: View {
    let app: AppModel
    let page: TrayPage
    /// What is typed in Soulseek's field: it stands in another place when the page gets narrower.
    @State private var seeks = ""
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        VStack(alignment: .leading, spacing: Refresh.now(30, 24)) {
            if Refresh.isOn { rail } else { head }
            BackupReminder(app: app)
            VStack(alignment: .leading, spacing: Refresh.now(32, 24)) {
                if !page.why.isEmpty { Text(page.why).small().foregroundStyle(palette.signal) }
                switch page.tab {
                case .waiting: Waiting(app: app, page: page)
                case .fixes: Fixes(app: app, page: page)
                case .wanted: Wanted(app: app, page: page)
                case .releases: Releases(app: app, page: page)
                case .arrived: Arrived(app: app, page: page)
                }
            }
            .id(page.tab)
            .transition(.asymmetric(insertion: .opacity.animation(calm ? nil : .easeOut(duration: 0.22)), removal: .identity))
        }
        .trayLook()
        .task(id: page.tab) {
            // Now and then for as long as somebody can see it.
            while !Task.isCancelled {
                if app.library.trays.isSeen(), app.library.line.up { await page.looks(app.library.engine) }
                try? await Task.sleep(for: .seconds(1), tolerance: .milliseconds(300))
            }
        }
        .task { await app.backup.look() }
        .onDisappear { page.settle() }
        .onChange(of: page.tab) { app.library.here?.scroll.scrollTo(edge: .top) }
    }

    private var head: some View {
        let isNarrow = cards.room <= 860, isSmall = cards.room <= 720
        let names = HStack(alignment: .firstTextBaseline, spacing: isNarrow ? 20 : 30) {
            ForEach(TrayPage.Tab.allCases, id: \.self) { tab in
                TabName(words: tab.name, count: page.count(tab), size: isNarrow ? 25 : 30, on: page.tab == tab, isNews: tab == .arrived && page.model.newsWaits > 0) {
                    if page.open(tab) { Task { await page.looks(app.library.engine) } }
                }
                .id(tab.name)
            }
        }
        return Group {
            if isSmall { VStack(alignment: .leading, spacing: 16) { if app.library.line.up { SeekField(app: app, words: $seeks) }; Along(to: page.tab.name) { names } } } else {
                HStack(alignment: .bottom, spacing: 20) {
                    names.frame(maxWidth: .infinity, alignment: .leading)
                    if app.library.line.up { SeekField(app: app, words: $seeks).frame(width: isNarrow ? 190 : 250).padding(.bottom, 8) }
                }
            }
        }
        .padding(.bottom, 1)
        .background(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
    }

    /// The names in the new look: on one ground, with a light behind the one that is open. With less room they have a row of their own
    /// under the search, and with little room each has its number under it.
    @ViewBuilder private var rail: some View {
        let room = cards.room, tabs = TrayPage.Tab.allCases, size = clamp(20, 0.03 * room, 26), wide = clamp(180, 0.24 * room, 280)
        let names = Rail(at: tabs.firstIndex(of: page.tab)) {
            ForEach(tabs, id: \.self) { tab in
                let count = page.count(tab), isNews = tab == .arrived && page.model.newsWaits > 0
                if room <= 620 { TallTab(words: tab.name, count: count, size: min(size, room / Double(tabs.count) / 3.5), on: page.tab == tab, isNews: isNews) { open(tab) }.slidTo { open(tab) } } else {
                    TabName(words: tab.name, count: count, size: size, on: page.tab == tab, isNews: isNews) { open(tab) }
                }
            }
        }
        if room <= 800 {
            VStack(alignment: .trailing, spacing: 16) {
                if app.library.line.up { SeekField(app: app, words: $seeks, isBesideTabs: true).frame(maxWidth: room <= 720 ? .infinity : wide) }
                names
            }
        } else {
            HStack(spacing: 16) {
                names.frame(maxWidth: 640).frame(maxWidth: .infinity, alignment: .leading)
                if app.library.line.up { SeekField(app: app, words: $seeks, isBesideTabs: true).frame(width: wide) }
            }
        }
    }

    private func open(_ tab: TrayPage.Tab) { if page.open(tab) { Task { await page.looks(app.library.engine) } } }
}

/// A name on the `Rail` of the Inbox where there is little room: how many there are stands under it, and what is new in its corner.
private struct TallTab: View {
    let words: String
    let count: Int
    let size: Double
    let on: Bool, isNews: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.isSlidOver) private var slidOver
    @Environment(\.palette) private var palette

    var body: some View {
        let isUnder = slidOver ?? on
        Button(action: press) {
            VStack(spacing: 4) {
                Text(words).type(.display, size, line: size).textCase(.uppercase).foregroundStyle(isUnder || hovered && slidOver == nil ? Color(0xf6f6f4) : palette.inkMuted)
                    // Its size fits the key. To let the text shrink by itself cut the last letter off.
                    .fixedSize()
                if count > 0 { Text("\(count)").data().foregroundStyle(isUnder ? palette.inkMuted : palette.inkFaint) }
            }
            .lineLimit(1)
            .frame(maxWidth: .infinity).frame(height: 48)
            .overlay(alignment: .topTrailing) { if isNews { Circle().fill(palette.ink).frame(width: 7, height: 7).padding(1) } }
            .contentShape(.rect)
        }
        .buttonStyle(KeyStyle()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// What the new look has on the Inbox and on the pages that belong to it (`app/ui/refresh/look.css`, "Inbox"). Today's look is not
/// changed by any of it.
extension View {
    /// Keys with words have no brackets, those with a sign are rounded, and covers are as round as the cards round them leave room for.
    func trayLook() -> some View { environment(\.keysAreBare, true).environment(\.keyRound, .small).environment(\.coverRound, .field) }
    /// The name of an album on a card.
    func trayTitle() -> some View { type(.sansSemi, Refresh.now(17, 18), line: Refresh.now(21, 21.6)) }
    /// The dark ground under a red key that stands on a card.
    @ViewBuilder func onDark() -> some View {
        let dark = Color(0x050505, 0xa6 / 255.0)
        if Refresh.isOn { background(dark, in: .rect(cornerRadius: Refresh.round(.small), style: .continuous)) } else { background(dark, in: .circle) }
    }
}

extension Refresh {
    /// How large the keys with a sign are on the cards and rows of the Inbox. For a finger they do not get smaller.
    static var trayKey: Double {
        #if os(iOS)
        34
        #else
        now(34, 32)
        #endif
    }
}

struct SeekField: View {
    let app: AppModel
    @Binding var words: String
    var isBesideTabs = false
    var body: some View { AskField(words: $words, such: "Search Soulseek", name: "Search Soulseek", key: "Search Soulseek", isBesideTabs: isBesideTabs) { app.library.searchSoulseek(words) } }
}

/// The line at the top of a tab: what there is, in short words, and a key at the right.
struct SlimLine<Words: View, Keys: View>: View {
    /// In today's look the key stands under the words. The new look sees for itself whether it has room beside them.
    var isNarrow = false
    @ViewBuilder let words: Words
    @ViewBuilder let keys: Keys

    var body: some View {
        if Refresh.isOn {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 8) {
                    words.frame(maxWidth: .infinity, alignment: .leading)
                    keys
                }
                VStack(alignment: .leading, spacing: 8) {
                    words
                    keys
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(minHeight: 32)
            .padding(.bottom, -8)
        } else {
            (isNarrow ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12)) : AnyLayout(HStackLayout(spacing: 16))) {
                words.frame(maxWidth: .infinity, alignment: .leading)
                keys
            }
            .frame(minHeight: 32)
            .padding(EdgeInsets(top: -8, leading: 0, bottom: isNarrow ? 0 : -14, trailing: 0))
        }
    }
}

/// A field with its key in it.
struct AskField: View {
    @Binding var words: String
    let such: String, name: String, key: String
    var can = true
    /// It stands beside the names of the new look, as high as they are.
    var isBesideTabs = false
    let press: () -> Void
    @FocusState private var types: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        TextField("", text: Binding { words } set: { words = String($0.prefix(300)) }, prompt: Text(such).foregroundStyle(palette.inkFaint))
            .textFieldStyle(.plain).autocorrectionDisabled()
            .font(Face.sans.font(14)).foregroundStyle(palette.ink)
            .focused($types)
            .onSubmit(ask)
            .padding(EdgeInsets(top: 0, leading: 13, bottom: 0, trailing: 36))
            .frame(height: isBesideTabs ? 36 : 34)
            .background(palette.surface1)
            .edged(isBesideTabs ? .field : .key, isBesideTabs ? (types ? palette.inkMuted : palette.line) : types ? palette.ink : palette.lineStrong)
            .overlay(alignment: .trailing) { SignKey(sign: "search", words: key, can: can, size: CGSize(width: 28, height: 28), rests: palette.inkMuted, press: ask).padding(.trailing, isBesideTabs ? 4 : 3) }
            .accessibilityLabel(name)
    }

    private func ask() { if can, !words.trimmingCharacters(in: .whitespaces).isEmpty { press() } }
}

/// The heading of a part, with a number and keys at the right.
struct TrayHead<Keys: View>: View {
    let label: String
    var count: Int?
    var words: String?
    /// It stands on another page, whose headings have no line in the new look.
    var isPlain = false
    @ViewBuilder var keys: Keys
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View { if Refresh.isOn, !isPlain { dotted } else { plain } }

    /// Larger, with a dotted line from it to its keys.
    private var dotted: some View {
        let hasKeys = Keys.self != EmptyView.self
        let line = HStack(spacing: 12) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                PeopleHead(words: label, isSection: true)
                if let words = words ?? count.map(String.init) { Text(words).data().foregroundStyle(palette.inkFaint) }
            }
            .layoutPriority(1)
            Dots()
        }
        return Group {
            if window.isSmall {
                VStack(alignment: .leading, spacing: 10) {
                    line
                    if hasKeys { Wrap(gap: 8) { keys } }
                }
            } else {
                HStack(spacing: 8) {
                    line.padding(.trailing, hasKeys ? 4 : 0)
                    keys
                }
            }
        }
        .padding(.bottom, 12)
    }

    private var plain: some View {
        // Keys that have no room beside it stand under it.
        (window.isSmall ? AnyLayout(VStackLayout(alignment: .leading, spacing: 10)) : AnyLayout(ZStackLayout(alignment: .topLeading))) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                PeopleHead(words: label)
                if let words = words ?? count.map(String.init) { Text(words).data().foregroundStyle(palette.inkFaint) }
            }
            if window.isSmall { Wrap(gap: 8) { keys } } else {
                HStack(spacing: 8) {
                    Spacer(minLength: 0)
                    keys
                }
            }
        }
        .padding(.bottom, 12)
    }
}

extension TrayHead where Keys == EmptyView {
    init(label: String, count: Int? = nil, words: String? = nil) { self.init(label: label, count: count, words: words) { EmptyView() } }
}

/// What became of the last press on a row.
struct NoteLine: View {
    let page: RowNotes
    let row: String
    @Environment(\.palette) private var palette
    var body: some View { if let note = page.notes[row] { Text(note.words).small().foregroundStyle(note.isWrong ? palette.signal : palette.inkMuted).fixedSize(horizontal: false, vertical: true) } }
}

/// How something stands: a small square, and the words. The square is filled when it is here, and red when it is wrong. In the new
/// look it is a dot.
struct StandsLine: View {
    enum Square { case none, open, full, wrong }
    let words: String
    var square = Square.open
    /// Somebody is at it.
    var isAt = false
    var ink = Color(0xf6f6f4)
    /// It leads somewhere.
    var isLined = false
    /// Its mark is round in the new look, but for what is on the wishlist.
    var isRound = true
    @State private var dims = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        HStack(spacing: 8) {
            if square != .none {
                mark.frame(width: 8, height: 8)
                    .opacity(isAt && dims ? 0.25 : 1)
                    .animation(isAt && !calm ? .easeInOut(duration: 0.7).repeatForever() : nil, value: dims)
                    .onAppear { dims = isAt && !calm }
                    .onChange(of: isAt) { dims = isAt && !calm }
            }
            Text(words).label().foregroundStyle(ink).fixedSize(horizontal: false, vertical: true)
                .overlay(alignment: .bottom) { if isLined { Rectangle().fill(palette.lineStrong).frame(height: 1).offset(y: 1) } }
        }
    }

    @ViewBuilder private var mark: some View {
        let fill: Color = square == .full ? ink : square == .wrong ? palette.signal : .clear, line = square == .wrong ? palette.signal : ink
        if Refresh.isOn, isRound { Circle().fill(fill).overlay { Circle().strokeBorder(line) } } else { Rectangle().fill(fill).overlay { Rectangle().strokeBorder(line) } }
    }
}

/// A list whose rows keep their places while the pointer is among them.
extension View {
    func holds(_ page: TrayPage, _ list: String) -> some View { onHover { page.pointed = $0 ? list : page.pointed == list ? nil : page.pointed } }
}

// MARK: Waiting

private struct Waiting: View {
    let app: AppModel
    let page: TrayPage
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        if let told = page.tray {
            let library = app.library, isKnown = told.inbox_why == nil && !told.soulseek.gone, moves = page.onTheirWay, up = library.line.up
            if !told.about.isEmpty || moves > 0 {
                SlimLine(isNarrow: cards.room <= 500) {
                    Text(about(told.about, moves)).type(.mono, 12, line: 16).foregroundStyle(palette.inkMuted).tint(palette.ink)
                        .environment(\.openURL, OpenURLAction { _ in
                            if page.open(.wanted) { Task { await page.looks(library.engine) } }
                            return .handled
                        })
                } keys: {
                    if told.ready.count > 1, up { BracketKey(words: "Import the \(told.ready.count) that are ready", can: !page.asks.contains("ready")) { Task { await library.importReady(page, told.ready, row: "ready") } } }
                }
            }
            NoteLine(page: page.said, row: "ready")
            if told.waiting.isEmpty, told.bundles?.isEmpty != false, isKnown {
                Text(moves > 0 ? "Nothing waits." : "Nothing waits. What you get on Soulseek is checked by Doctor, and stands here until you import it.").bodyText().foregroundStyle(palette.inkMuted).frame(maxWidth: 460, alignment: .leading)
            }
            if let all = told.bundles, !all.isEmpty {
                LazyVStack(spacing: 16) { ForEach(all) { BundleCard(app: app, page: page, one: $0, folders: told.folders(of: $0)) } }.holds(page, "waiting")
            }
            let alone = told.alone
            if !alone.isEmpty {
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 16, alignment: .top), count: max(1, Int((cards.room + 16) / 396))), alignment: .leading, spacing: 16) {
                    ForEach(alone) { FolderCard(app: app, page: page, one: $0) }
                }
                .holds(page, "waiting")
            }
            if let all = told.searches, !all.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    TrayHead(label: "Searches", count: all.count) {
                        if all.count > 1, up { BracketKey(words: "Clear all", can: !page.asks.contains("clear searches")) { Task { await library.clear(page, "searches") } } }
                    }
                    NoteLine(page: page.said, row: "clear searches").padding(.bottom, 12)
                    Wrap(gap: 8) { ForEach(all) { SearchChip(app: app, page: page, one: $0) } }
                }
            }
            if !(told.soulseek.on && !told.soulseek.gone), let words = told.soulseek.words { Text(words).small().foregroundStyle(palette.inkMuted) }
        }
    }

    /// "2 ready // 1 you have already // 2 on their way": the last leads to what is wanted.
    private func about(_ all: [String], _ moves: Int) -> AttributedString {
        var words = AttributedString(all.joined(separator: " // ") + (all.isEmpty || moves == 0 ? "" : " // "))
        if moves > 0 {
            var link = AttributedString("\(moves)\u{a0}on\u{a0}\(moves == 1 ? "its" : "their")\u{a0}way")
            link.link = URL(string: "atlas:wanted")
            link.underlineStyle = Text.LineStyle(pattern: .solid, color: palette.lineStrong)
            words += link
        }
        return words
    }
}

/// What "Get all" of a playlist asked for: one card with one key that brings in all that can go in, and one that shows its songs.
/// Its cover and its name lead to the playlist.
private struct BundleCard: View {
    let app: AppModel
    let page: TrayPage
    let one: TrayTold.Bundle
    let folders: [TrayTold.Folder]
    @State private var hovered = false
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var outside

    var body: some View {
        let library = app.library, title = name(one.name), row = "bundle \(one.id)", isOpen = page.opened.contains(one.id) && !folders.isEmpty, isNarrow = cards.room <= 620, cover = isNarrow ? 64.0 : 96
        // What was imported or thrown out since it was asked for is not counted.
        let keys = one.keys.filter { key in folders.contains { $0.key == key && !$0.isBusy } }
        // Without its playlist it has the sleeve of one of its songs.
        let wrong = one.failed ?? "", sleeve = folders.lazy.compactMap(\.sleeve).first
        VStack(alignment: .leading, spacing: 0) {
            (isNarrow ? AnyLayout(VStackLayout(alignment: .leading, spacing: 16)) : AnyLayout(HStackLayout(spacing: 16))) {
                HStack(spacing: 16) {
                    Button { go() } label: {
                        Group { if one.list != nil { Sleeve(app: app, cover: one.cover) } else { WishSleeve(app: app, id: sleeve, album: nil, title: title) } }.frame(width: cover, height: cover)
                    }
                    .buttonStyle(Plain()).hand(one.list != nil).disabled(one.list == nil).accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: Refresh.now(5, 4)) {
                        StandsLine(words: one.isBusy ? one.doing! : "Playlist", square: keys.isEmpty ? .open : .full, isAt: one.isBusy)
                        Button { go() } label: { Text(title).underline(hovered && one.list != nil).trayTitle().foregroundStyle(Color(0xf6f6f4)).lineLimit(2).multilineTextAlignment(.leading) }
                            .buttonStyle(Plain()).onHover { hovered = $0 }.hand(one.list != nil).disabled(one.list == nil)
                        // A line ends between two of them, not within one.
                        Text((one.words ?? "").components(separatedBy: " · ").map { $0.replacing(" ", with: "\u{a0}") }.joined(separator: " · ")).type(.mono, 12, line: 17).foregroundStyle(Palette.boxed.inkMuted).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                        if !wrong.isEmpty { Text(wrong).type(.mono, 12, line: 17).foregroundStyle(Palette.boxed.signal) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                HStack(spacing: 8) {
                    if !keys.isEmpty, library.line.up {
                        BracketKey(words: "Import \(keys.count)", can: !page.asks.contains(row), on: true) { Task { await library.importBundle(page, keys, row: row) } }.accessibilityLabel("Import \(plural(keys.count, "song", "songs")) · \(title)")
                    }
                    if !folders.isEmpty {
                        BracketKey(words: isOpen ? "Hide the songs" : "Show the songs") { if isOpen { page.opened.remove(one.id) } else { page.opened.insert(one.id) } }.accessibilityLabel("\(isOpen ? "Hide" : "Show") the songs · \(title)")
                    }
                }
            }
            .environment(\.palette, .boxed)
            .padding(Refresh.now(15, 13))
            .background { BoxLight(covers: app.covers, of: Covers.path(one.cover).map { [$0] } ?? sleeve.map { ["/sleeve/\($0)/500"] } ?? []).inBox(isWhole: !isOpen && page.notes[row] == nil) }
            NoteLine(page: page.said, row: row).padding(EdgeInsets(top: page.notes[row] == nil ? 0 : 8, leading: Refresh.now(15, 13), bottom: page.notes[row] == nil ? 0 : 10, trailing: Refresh.now(15, 13)))
            if isOpen { LazyVStack(spacing: 0) { ForEach(folders) { BundledRow(app: app, page: page, one: $0, can: keys.contains($0.key)) } }.padding(.horizontal, Refresh.now(15, 13)).overlay(alignment: .top) { Rectangle().fill(outside.line).frame(height: 1) } }
        }
        .edged(.player, outside.line)
        .clipped()
        .accessibilityElement(children: .contain)
    }

    private func go() { if let list = one.list { app.library.go(.playlist(list)) } }
}

/// A song of a bundle: what Doctor takes it for, how it stands, and its keys.
private struct BundledRow: View {
    let app: AppModel
    let page: TrayPage
    let one: TrayTold.Folder
    /// It needs no look.
    let can: Bool
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, title = name(one.title), row = "waiting \(one.id)", rests = page.asks.contains(row)
        VStack(alignment: .leading, spacing: 0) {
            BoxRow {
                WishSleeve(app: app, id: one.sleeve, album: nil, title: title, isSmall: true).accessibilityHidden(true)
            } about: {
                VStack(alignment: .leading, spacing: 3) {
                    Button { library.go(.review(one.key)) } label: { Text(title).underline(hovered).type(.sansMedium, 14, line: 20).lineLimit(1).contentShape(.rect) }.buttonStyle(Plain()).onHover { hovered = $0 }.hand().help(one.folder ?? "")
                    Text(one.artist ?? one.facts ?? "").small().foregroundStyle(palette.inkMuted).lineLimit(1)
                    // Which album it goes into (Joey, Dec 30: "Yes, show it").
                    if let into = one.into, !into.isEmpty { Text(into).small().foregroundStyle(palette.inkMuted).lineLimit(2).fixedSize(horizontal: false, vertical: true) }
                }
            } stands: {
                StandsLine(words: one.stands, square: can ? .full : .open, isAt: one.isBusy || one.state == "waiting", ink: palette.ink)
            } keys: {
                if library.line.up, !one.isBusy {
                    if can { GlassKey(sign: "more", words: "Import · \(title)", size: Refresh.trayKey, can: !rests, isInRow: true) { Task { await library.importBundle(page, [one.key], row: row) } } }
                    RedKey(sign: "bin", words: "Throw it out · \(title)", can: !rests, size: Refresh.trayKey) { Task { await library.throwOut(page, one) } }
                }
            }
            NoteLine(page: page.said, row: row).padding(.bottom, page.notes[row] == nil ? 0 : 7)
        }
        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
        .accessibilityElement(children: .contain)
    }
}

/// An album that waits: lit by its cover, with how it stands and what can be done.
private struct FolderCard: View {
    let app: AppModel
    let page: TrayPage
    let one: TrayTold.Folder
    @State private var hovered = false
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var outside

    var body: some View {
        let library = app.library, title = name(one.title), row = "waiting \(one.id)", isLit = one.sleeve != nil, palette = isLit ? Palette.boxed : outside, can = !page.asks.contains(row), cover = cards.room <= 620 ? Refresh.now(96.0, 108) : Refresh.now(132.0, 120)
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .top, spacing: 16) {
                Button { look() } label: { WishSleeve(app: app, id: one.sleeve, album: nil, title: title) }.buttonStyle(Plain()).hand(!one.isEarly).disabled(one.isEarly).frame(width: cover, height: cover).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: Refresh.now(5, 4)) {
                    if !one.stands.isEmpty { StandsLine(words: one.stands, square: one.state == "ready" ? .full : .open, isAt: one.isBusy || one.state == "waiting") }
                    Button { look() } label: { Text(title).underline(hovered && !one.isEarly).trayTitle().foregroundStyle(Color(0xf6f6f4)).lineLimit(3).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true) }
                        .buttonStyle(Plain()).onHover { hovered = $0 }.hand(!one.isEarly).disabled(one.isEarly).help(one.folder ?? "")
                    if let artist = one.artist, !artist.isEmpty { Text(artist).type(.sans, 14, line: 19).foregroundStyle(Color(0xe8e9eb)).lineLimit(1) }
                    // A line ends between two of them, not within one.
                    Text((one.facts ?? "").components(separatedBy: " · ").map { $0.replacing(" ", with: "\u{a0}") }.joined(separator: " · ")).type(.mono, 12, line: 17).foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
                    NoteLine(page: page.said, row: row)
                }
                .frame(maxWidth: .infinity, minHeight: cover, alignment: .topLeading)
            }
            .frame(maxHeight: .infinity, alignment: .top)
            if !one.isBusy, !one.isEarly {
                HStack(spacing: 8) {
                    if one.state == "ready", library.line.up { BracketKey(words: "Import", can: can, on: true) { Task { await library.importReady(page, [one.key], row: row) } }.accessibilityLabel("Import · \(title)") }
                    if one.state != "empty", library.line.up { BracketKey(words: "Look at it") { look() }.accessibilityLabel("Look at it · \(title)") }
                    Spacer(minLength: 0)
                    if library.line.up { RedKey(sign: "bin", words: "Throw it out · \(title)", can: can, size: Refresh.trayKey) { Task { await library.throwOut(page, one) } }.onDark() }
                }
                .frame(height: Refresh.trayKey)
            }
        }
        .padding(Refresh.now(15, 13))
        .frame(maxHeight: .infinity, alignment: .top)
        .background { if let sleeve = one.sleeve { BoxLight(covers: app.covers, of: ["/sleeve/\(sleeve)/500"]).inBox() } }
        .edged(.player, palette.line)
        .clipped()
        .environment(\.palette, palette)
        .accessibilityElement(children: .contain)
    }

    private func look() { app.library.go(.review(one.key)) }
}

private struct SearchChip: View {
    let app: AppModel
    let page: TrayPage
    let one: TrayTold.Search
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library
        HStack(spacing: 0) {
            Button { library.go(.soulseek(one.id)) } label: {
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    Text(one.words ?? "").type(.sans, 13, line: 18).lineLimit(1)
                    Text(one.line ?? "").type(.mono, 11, line: 16).foregroundStyle(palette.inkFaint).fixedSize()
                }
                .padding(EdgeInsets(top: 7, leading: 12, bottom: 7, trailing: 4)).contentShape(.rect)
            }
            .buttonStyle(Plain()).hand()
            if library.line.up { SignKey(sign: "out", words: "Forget this search · \(one.words ?? "")", can: !page.asks.contains("clear \(one.id)"), size: CGSize(width: 30, height: 30), icon: 14, rests: palette.inkFaint) { Task { await library.clear(page, one.id) } } }
        }
        .padding(1)
        .edged(.key, hovered ? palette.lineStrong : palette.line)
        .onHover { hovered = $0 }
    }
}

// MARK: Arrived

/// What came in: the last imports, which can be taken back, then everything that was wanted, by when it came, and the trash.
private struct Arrived: View {
    let app: AppModel
    let page: TrayPage
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let came = page.tray?.came ?? [], out = page.tray?.out ?? [], wanted = page.shown?.arrived ?? []
        let news = Set(wanted.filter { page.model.news.contains($0.id) }.map(\.album))
        // One that just came in is not shown twice.
        let above = Set(came.compactMap(\.album)), rest = wanted.filter { !above.contains($0.album) }
        if page.wishes != nil, wanted.isEmpty, came.isEmpty {
            Text("Nothing yet. What you import, and what you wanted, stands here once it is in your library.").bodyText().foregroundStyle(palette.inkMuted).frame(maxWidth: 460, alignment: .leading)
        }
        if !came.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: "Just came in")
                LazyVGrid(columns: cards.columns(cards.artist), alignment: .leading, spacing: 20) { ForEach(came) { one in CameCard(app: app, page: page, one: one, isNews: one.album.map(news.contains) ?? false) } }.holds(page, "came")
            }
        }
        let whens = rest.reduce(into: [String]()) { if !$0.contains($1.when) { $0.append($1.when) } }
        ForEach(whens, id: \.self) { when in
            let all = rest.filter { $0.when == when }
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: when, count: all.count)
                MoreCards(all: all, first: 24, wide: cards.artist) { one in ArrivedCard(app: app, one: one, isNews: page.model.news.contains(one.id)) }
            }
            // Between these stays what it was.
            .padding(.top, Refresh.isOn && when != whens.first ? 8 : 0)
        }
        if !out.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                // The trash is folded until it is asked for.
                TrayHead(label: "In the trash", count: out.count) { BracketKey(words: page.showsTrash ? "Hide" : "Show") { page.showsTrash.toggle() } }
                if page.showsTrash { VStack(spacing: 0) { ForEach(out) { OutRow(app: app, page: page, one: $0) } }.padding(.top, 1).overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }.holds(page, "out") }
            }
        }
    }
}

/// Cards in a grid, so many at first. More shows as many again.
struct MoreCards<One, Card: View>: View {
    let all: [One]
    let first: Int
    let wide: Double
    @ViewBuilder let card: (One) -> Card
    @State private var shown = 0
    @Environment(\.cards) private var cards

    var body: some View {
        let many = min(all.count, max(shown, first))
        VStack(alignment: .leading, spacing: 16) {
            LazyVGrid(columns: cards.columns(wide), alignment: .leading, spacing: 24) { ForEach(0..<many, id: \.self) { card(all[$0]) } }
            if many < all.count { BracketKey(words: "More · \(all.count - many)") { shown = many + first } }
        }
    }
}

/// Something that came into the library. It opens the album once Navidrome has it.
private struct CameCard: View {
    let app: AppModel
    let page: TrayPage
    let one: TrayTold.Came
    let isNews: Bool
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, title = name(one.title), row = "came \(one.id)", isBusy = !(one.doing ?? "").isEmpty
        VStack(alignment: .leading, spacing: 4) {
            WishCover(app: app, id: nil, album: one.album, title: title, leavesFoot: true)
                .overlay(alignment: .bottomTrailing) {
                    if one.undo == true, library.line.up { GlassKey(sign: "again", words: "Undo this import · \(title)", size: 34, can: !page.asks.contains(row)) { Task { await library.undo(page, one) } }.opacity(hovered.orTouch ? 1 : 0).padding(8) }
                }
                .overlay(alignment: .top) { if isNews { Rectangle().fill(palette.ink).frame(height: 4) } }
                .rounded(.box)
                .environment(\.coverRound, .box)
            Text(title).type(.sansMedium, 14, line: 20).lineLimit(1).padding(.top, 4).help(title)
            Text(one.artist ?? "").small().foregroundStyle(palette.inkMuted).lineLimit(1)
            Text(isBusy ? one.doing! : isNews ? "New · \(one.day ?? "")" : one.day ?? "").type(.mono, 11, line: 15).foregroundStyle(palette.inkFaint)
            if let words = one.words, !words.isEmpty { Text(words).type(.sans, 11, line: 15).foregroundStyle(palette.inkFaint).fixedSize(horizontal: false, vertical: true) }
            NoteLine(page: page.said, row: row)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.rect)
        .onHover { hovered = $0 }
    }
}

private struct ArrivedCard: View {
    let app: AppModel
    let one: WishesTold.Arrived
    let isNews: Bool
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button { app.library.go(.album(one.album)) } label: {
            VStack(alignment: .leading, spacing: 4) {
                Sleeve(app: app, cover: one.album, of: one.album).environment(\.coverRound, .card).overlay(alignment: .top) { if isNews { Rectangle().fill(palette.ink).frame(height: 4) } }.rounded(.card)
                Text(name(one.title)).underline(hovered).type(.sansMedium, 14, line: 20).padding(.top, 4)
                Text(one.artist ?? "").small().foregroundStyle(palette.inkMuted)
                Text(isNews ? "New · \(one.day ?? "")" : one.day ?? "").type(.mono, 11, line: 16).foregroundStyle(isNews ? palette.ink : palette.inkMuted)
            }
            .lineLimit(1).frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityElement(children: .combine)
    }
}

struct OutRow: View {
    let app: AppModel
    let page: TrayPage
    let one: TrayTold.Out
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, isBusy = !(one.doing ?? "").isEmpty, row = "out \(one.id)"
        HStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 3) {
                Text(name(one.title)).type(.sansMedium, 14, line: 20).lineLimit(1)
                Text(isBusy ? one.doing! : one.words ?? "").data().foregroundStyle(palette.inkMuted)
                NoteLine(page: page.said, row: row)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if !isBusy, library.line.up { BracketKey(words: "Put it back", can: !page.asks.contains(row)) { Task { await library.putBack(page, one) } }.accessibilityLabel("Put it back · \(name(one.title))") }
        }
        .padding(.vertical, 10)
        .padding(.bottom, 1)
        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
    }
}
