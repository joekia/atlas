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
        VStack(alignment: .leading, spacing: 30) {
            head
            BackupReminder(app: app)
            VStack(alignment: .leading, spacing: 32) {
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
}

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

    var body: some View {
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

struct SeekField: View {
    let app: AppModel
    @Binding var words: String
    var body: some View { AskField(words: $words, such: "Search Soulseek", name: "Search Soulseek", key: "Search Soulseek") { app.library.searchSoulseek(words) } }
}

/// A field with its key in it.
struct AskField: View {
    @Binding var words: String
    let such: String, name: String, key: String
    var can = true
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
            .frame(height: 34)
            .background(palette.surface1)
            .edged(.key, types ? palette.ink : palette.lineStrong)
            .overlay(alignment: .trailing) { SignKey(sign: "search", words: key, can: can, size: CGSize(width: 28, height: 28), rests: palette.inkMuted, press: ask).padding(.trailing, 3) }
            .accessibilityLabel(name)
    }

    private func ask() { if can, !words.trimmingCharacters(in: .whitespaces).isEmpty { press() } }
}

/// The heading of a part, with a number and keys at the right.
struct TrayHead<Keys: View>: View {
    let label: String
    var count: Int?
    var words: String?
    @ViewBuilder var keys: Keys
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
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

/// How something stands: a small square, and the words. The square is filled when it is here, and red when it is wrong.
struct StandsLine: View {
    enum Square { case none, open, full, wrong }
    let words: String
    var square = Square.open
    /// Somebody is at it.
    var isAt = false
    var ink = Color(0xf6f6f4)
    /// It leads somewhere.
    var isLined = false
    @State private var dims = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        HStack(spacing: 8) {
            if square != .none {
                Rectangle().fill(square == .full ? ink : square == .wrong ? palette.signal : .clear).overlay { Rectangle().strokeBorder(square == .wrong ? palette.signal : ink) }.frame(width: 8, height: 8)
                    .opacity(isAt && dims ? 0.25 : 1)
                    .animation(isAt && !calm ? .easeInOut(duration: 0.7).repeatForever() : nil, value: dims)
                    .onAppear { dims = isAt && !calm }
                    .onChange(of: isAt) { dims = isAt && !calm }
            }
            Text(words).label().foregroundStyle(ink).fixedSize(horizontal: false, vertical: true)
                .overlay(alignment: .bottom) { if isLined { Rectangle().fill(palette.lineStrong).frame(height: 1).offset(y: 1) } }
        }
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
                (cards.room <= 500 ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12)) : AnyLayout(HStackLayout(spacing: 16))) {
                    Text(about(told.about, moves)).type(.mono, 12, line: 16).foregroundStyle(palette.inkMuted).tint(palette.ink)
                        .environment(\.openURL, OpenURLAction { _ in
                            if page.open(.wanted) { Task { await page.looks(library.engine) } }
                            return .handled
                        })
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if told.ready.count > 1, up { BracketKey(words: "Import the \(told.ready.count) that are ready", can: !page.asks.contains("ready")) { Task { await library.importReady(page, told.ready, row: "ready") } } }
                }
                .frame(minHeight: 32)
                .padding(EdgeInsets(top: -8, leading: 0, bottom: cards.room <= 500 ? 0 : -14, trailing: 0))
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

/// What "Get all" of a playlist asked for: one card with one key that brings in all that can go in. Opened, it shows its songs.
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
        // Why, stands at the song itself.
        let failed = folders.count { !$0.isBusy && !($0.failed ?? "").isEmpty }, wrong = failed == 0 ? "" : "\(plural(failed, "song", "songs")) didn't go in"
        VStack(alignment: .leading, spacing: 0) {
            (isNarrow ? AnyLayout(VStackLayout(alignment: .leading, spacing: 16)) : AnyLayout(HStackLayout(spacing: 16))) {
                Button { if isOpen { page.opened.remove(one.id) } else { page.opened.insert(one.id) } } label: {
                    HStack(spacing: 16) {
                        Group {
                            // Without its playlist there is no cover any more.
                            if one.list == nil { outside.surface2.overlay { SignView(name: "playlists", size: 24).foregroundStyle(outside.inkFaint) }.cutAsPicture() } else { Sleeve(app: app, cover: one.cover) }
                        }
                        .frame(width: cover, height: cover).accessibilityHidden(true)
                        VStack(alignment: .leading, spacing: 5) {
                            HStack(alignment: .firstTextBaseline, spacing: 9) {
                                Text(title).underline(hovered && !folders.isEmpty).type(.sansSemi, 17, line: 21).foregroundStyle(Color(0xf6f6f4)).lineLimit(2).multilineTextAlignment(.leading)
                                if !folders.isEmpty { OpenMark(isOpen: isOpen, ink: Palette.boxed.inkMuted) }
                            }
                            if one.isBusy { StandsLine(words: one.doing!, isAt: true) }
                            // A line ends between two of them, not within one.
                            Text((one.words ?? "").components(separatedBy: " · ").map { $0.replacing(" ", with: "\u{a0}") }.joined(separator: " · ")).type(.mono, 12, line: 17).foregroundStyle(Palette.boxed.inkMuted).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                            if failed > 0 { Text(wrong).type(.mono, 12, line: 17).foregroundStyle(Palette.boxed.signal) }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(Plain()).onHover { hovered = $0 }.hand(!folders.isEmpty).disabled(folders.isEmpty)
                .accessibilityLabel([title, one.words ?? "", wrong].filter { !$0.isEmpty }.joined(separator: ", ")).accessibilityValue(folders.isEmpty ? "" : isOpen ? "open" : "shut")
                if !keys.isEmpty, library.line.up {
                    BracketKey(words: "Import \(keys.count)", can: !page.asks.contains(row), on: true) { Task { await library.importBundle(page, keys, row: row) } }.accessibilityLabel("Import \(plural(keys.count, "song", "songs")) · \(title)")
                }
            }
            .environment(\.palette, .boxed)
            .padding(15)
            .background { BoxLight(covers: app.covers, of: Covers.path(one.cover).map { [$0] } ?? []).padding(1) }
            NoteLine(page: page.said, row: row).padding(EdgeInsets(top: page.notes[row] == nil ? 0 : 8, leading: 15, bottom: page.notes[row] == nil ? 0 : 10, trailing: 15))
            if isOpen { LazyVStack(spacing: 0) { ForEach(folders) { BundledRow(app: app, page: page, one: $0, can: keys.contains($0.key)) } }.padding(.horizontal, 15).overlay(alignment: .top) { Rectangle().fill(outside.line).frame(height: 1) } }
        }
        .edged(.card, outside.line)
        .clipped()
        .accessibilityElement(children: .contain)
    }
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
                }
            } stands: {
                StandsLine(words: one.stands, square: can ? .full : .open, isAt: one.isBusy || one.state == "waiting", ink: palette.ink)
            } keys: {
                if library.line.up, !one.isBusy {
                    if can { GlassKey(sign: "more", words: "Import · \(title)", size: 34, can: !rests, isInRow: true) { Task { await library.importBundle(page, [one.key], row: row) } } }
                    RedKey(sign: "bin", words: "Throw it out · \(title)", can: !rests, size: 34) { Task { await library.throwOut(page, one) } }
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
        let library = app.library, title = name(one.title), row = "waiting \(one.id)", isLit = one.sleeve != nil, palette = isLit ? Palette.boxed : outside, can = !page.asks.contains(row), cover = cards.room <= 620 ? 96.0 : 132
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .top, spacing: 16) {
                Button { look() } label: { WishSleeve(app: app, id: one.sleeve, album: nil, title: title) }.buttonStyle(Plain()).hand(!one.isEarly).disabled(one.isEarly).frame(width: cover, height: cover).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 5) {
                    if !one.stands.isEmpty { StandsLine(words: one.stands, square: one.state == "ready" ? .full : .open, isAt: one.isBusy || one.state == "waiting") }
                    Button { look() } label: { Text(title).underline(hovered && !one.isEarly).type(.sansSemi, 17, line: 21).foregroundStyle(Color(0xf6f6f4)).lineLimit(3).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true) }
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
                    if library.line.up { RedKey(sign: "bin", words: "Throw it out · \(title)", can: can, size: 34) { Task { await library.throwOut(page, one) } }.background(Color(0x050505, 0xa6 / 255.0), in: .circle) }
                }
                .frame(height: 34)
            }
        }
        .padding(15)
        .frame(maxHeight: .infinity, alignment: .top)
        .background { if let sleeve = one.sleeve { BoxLight(covers: app.covers, of: ["/sleeve/\(sleeve)/500"]).padding(1) } }
        .edged(.card, palette.line)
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
        .edged(.card, hovered ? palette.lineStrong : palette.line)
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
        ForEach(rest.reduce(into: [String]()) { if !$0.contains($1.when) { $0.append($1.when) } }, id: \.self) { when in
            let all = rest.filter { $0.when == when }
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: when, count: all.count)
                MoreCards(all: all, first: 24, wide: cards.artist) { one in ArrivedCard(app: app, one: one, isNews: page.model.news.contains(one.id)) }
            }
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
                Sleeve(app: app, cover: one.album, of: one.album).overlay(alignment: .top) { if isNews { Rectangle().fill(palette.ink).frame(height: 4) } }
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
