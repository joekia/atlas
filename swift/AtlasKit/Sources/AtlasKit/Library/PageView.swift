import SwiftUI

/// The page that is on show, in a box of its own that scrolls.
struct PageView: View {
    let app: AppModel
    /// The room over what is on the page that scrolls with it. Under a finger a page goes out of sight at the line of the header,
    /// and not in the empty room under that, where a heading looked cut off.
    static let above = false.orTouch ? 16.0 : 0

    var body: some View {
        if let page = app.library.here { Opened(app: app, page: page).id(ObjectIdentifier(page)) }
    }
}

#if os(iOS)
/// A page comes in once there is something on it: from the right one goes deeper, from the left one is back, and another tab
/// comes up from below.
private struct Coming: ViewModifier {
    let from: OpenPage.Comes
    let isHere: Bool
    @State private var isIn = false
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        let away = !isIn && from != .stays
        content
            .opacity(away ? 0 : 1)
            .offset(x: !away || calm ? 0 : from == .deeper ? 36 : from == .back ? -36 : 0, y: away && !calm && from == .tab ? 12 : 0)
            .onChange(of: isHere, initial: true) { if isHere, !isIn { withAnimation(.smooth(duration: calm ? 0.16 : 0.3)) { isIn = true } } }
    }
}
#endif

private struct Opened: View {
    let app: AppModel
    @Bindable var page: OpenPage
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        let said = app.library.said
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                if page.place != .library, page.place != .inbox, !hidesWhere { Where(app: app, page: page) }
                if !said.words.isEmpty, !window.isSmall || !app.library.isNote, !listsSayIt { Text(said.words).bodyText().foregroundStyle(said.wrong ? palette.signal : palette.ink).textSelection(.enabled) }
                content
                if window.width <= 900, !window.isSmall, app.sideIsOpen { SidePlace(app: app, isUnder: true).padding(.top, 4) }
                HandfulRoom(handful: app.library.handful)
            }
            // From the top: lists that are not drawn whole only guess how high they are, and guess otherwise while the queue slides.
            .frame(maxWidth: .infinity, alignment: .topLeading)
            .coordinateSpace(.named("page"))
            .padding(.top, PageView.above)
            #if os(iOS)
            .modifier(Coming(from: page.comes, isHere: page.content != nil || !said.words.isEmpty))
            #endif
        }
        .scrollPosition($page.scroll)
        .onScrollGeometryChange(for: CGFloat.self, of: \.contentOffset.y) {
            page.scrolled = $1
            // Only what stands behind an artist moves with it, and nothing is left of that further down.
            let up = page.hasStage ? clamp(0, $1, window.height) : 0
            if page.up != up { page.up = up }
        }
        .scrollIndicators(.automatic)
        .scrollDismissesKeyboard(.interactively)
        // The scroll bar has the gap beside the library to itself.
        .contentMargins(.trailing, 16, for: .scrollContent)
        .padding(.trailing, -16)
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .named("window")) } action: { app.library.carry.room = $0 }
        .fileImporter(isPresented: Binding { app.library.coverFor != nil } set: { if !$0 { app.library.coverFor = nil } }, allowedContentTypes: [.image]) { [id = app.library.coverFor] chosen in
            if let id, case .success(let file) = chosen { Task { await app.library.send(cover: file, for: id) } }
        }
        .onChange(of: app.scrolls) { app.scrolls.map(scroll) }
    }

    /// In the new look the playlists have it under their heading.
    private var listsSayIt: Bool { if Refresh.isOn, case .lists = page.content { true } else { false } }

    /// An artist's picture has the room of the line that says where one is.
    private var hidesWhere: Bool {
        #if os(iOS)
        if case .artist = page.content { return true }
        #endif
        guard Refresh.isOn else { return false }
        // In the new look the playlists have it as a heading of their own, and the band of Favorites says it.
        return switch page.content { case .lists: true; case .favorites(let told): page.place == .favorites && !told.songs.isEmpty; default: false }
    }

    @ViewBuilder private var content: some View {
        switch page.content {
        case .library(let told): Shelves(app: app, page: told).arrives(page)
        case .albums(let albums, let next): AlbumsList(app: app, page: page, albums: albums, next: next)
        case .songs(let songs, let next): SongsList(app: app, page: page, songs: songs, next: next)
        case .artists(let letters): ArtistsList(app: app, page: page, letters: letters)
        case .album(let album): AlbumView(app: app, page: page, album: album)
        case .explore(let told): ExploreView(app: app, page: page, told: told)
        case .mix(let told): MixView(app: app, page: page, told: told)
        case .thisDay: ThisDayView(app: app)
        case .lists(let told): ListsView(app: app, told: told, inside: { if case .folder(let id) = page.place { id } else { nil } }())
        case .list(let told): ListView(app: app, page: page, told: told)
        case .imports(let imports): ImportsView(app: app, page: page, imports: imports)
        case .imported(let told): ImportView(app: app, told: told)
        case .smart(let editor): SmartView(app: app, page: page, editor: editor)
        case .vibe(let vibe): VibeView(app: app, vibe: vibe)
        case .chain(let chain): ChainView(app: app, page: page, chain: chain)
        case .history(let history): HistoryView(app: app, history: history)
        case .tray(let box): InboxView(app: app, page: box)
        case .seek(let seek): SeekView(app: app, page: seek)
        case .review(let review): ReviewView(app: app, page: review)
        case .person(let person): PersonView(app: app, person: person)
        case .favorites(let told): if page.place == .loved { LovedList(app: app, told: told) } else { FavoritesView(app: app, page: page, told: told) }
        #if os(iOS)
        case .artist(let artist): ArtistTouch(app: app, page: page, artist: artist)
        #else
        case .artist(let artist): ArtistView(app: app, page: page, artist: artist)
        #endif
        case .search(let found): FoundList(app: app, page: page, found: found)
        case .map, nil: EmptyView()
        }
    }

    private func scroll(_ to: AppModel.Scroll) {
        switch to.by {
        case .lines(let far): page.scroll.scrollTo(y: max(0, page.scrolled + far))
        case .pages(let many): page.scroll.scrollTo(y: max(0, page.scrolled + many * 0.9 * to.high))
        case .top: page.scroll.scrollTo(edge: .top)
        case .bottom: page.scroll.scrollTo(edge: .bottom)
        }
    }
}

/// What is on show, and the key that opens the menu of what lists show.
private struct Where: View {
    let app: AppModel
    let page: OpenPage
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 8) {
            Text(page.title).label().foregroundStyle(palette.inkFaint)
            Spacer(minLength: 0)
            WhereKey(app: app, page: page)
        }
        .frame(minHeight: 32)
        .zIndex(6)
    }
}

/// The key that opens the menu of what lists show. Not there where there is nothing to choose.
struct WhereKey: View {
    let app: AppModel
    let page: OpenPage
    @Environment(\.palette) private var palette
    @State private var isOpen = false

    var body: some View {
        // Where songs are missing, those can be hidden too.
        let hasMissing = if case .list(let told)? = page.content { told.absent != nil } else { false }
        let kinds = page.place.lists + (hasMissing ? [.missing] : [])
        Group { if !kinds.isEmpty { SignKey(sign: "sliders", words: "What this list shows", on: isOpen, icon: 14, ring: palette.ink, fill: .clear, rests: palette.ink) { isOpen.toggle() }.accessibilityAddTraits(isOpen ? .isSelected : []) } }
        .overlay(alignment: .topTrailing) { if isOpen { ShowMenu(library: app.library, kinds: kinds).offset(y: 40).transition(.offset(y: -4).combined(with: .opacity).animation(.easeOut(duration: 0.16))) } }
        .pressedOutside(isOpen) { isOpen = false }
        #if os(macOS)
        .onExitCommand { isOpen = false }
        #endif
        .zIndex(6)
    }
}

private struct ShowMenu: View {
    let library: LibraryModel
    let kinds: [Shows.Kind]
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(alignment: .top, spacing: 44) {
            ForEach(kinds, id: \.self) { kind in
                VStack(alignment: .leading, spacing: 0) {
                    Text([.playlists, .missing].contains(kind) ? "Playlists" : "\(kind.rawValue) show").label().foregroundStyle(palette.inkFaint).padding(.bottom, 6)
                    switch kind {
                    case .artists: SwitchRow(words: "Photos", on: Binding { library.showsPhotos } set: { library.showsPhotos = $0 })
                    case .songs: rows(Shows.songs)
                    case .albums: rows(Shows.albums)
                    case .playlists:
                        SwitchRow(words: "AudioMuse playlists", on: Binding { library.showsAudiomuse } set: { library.showsAudiomuse = $0 })
                        SwitchRow(words: "Your months", on: Binding { library.showsMonths } set: { library.showsMonths = $0 })
                    case .missing: SwitchRow(words: "Songs that are not here yet", on: Binding { library.showsMissing } set: { library.showsMissing = $0 })
                    }
                }
                .frame(minWidth: 232)
            }
        }
        .fixedSize()
        .padding(EdgeInsets(top: 14, leading: 18, bottom: 10, trailing: 18))
        .background(Palette().surface1)
        .edged(.card, palette.lineStrong)
    }

    private func rows(_ all: [(String, String)]) -> some View {
        ForEach(all, id: \.0) { name, words in
            SwitchRow(words: words, on: Binding { library.shows.contains(name) } set: { if $0 { library.shows.insert(name) } else { library.shows.remove(name) } })
        }
    }
}

/// The keys that choose an order. Another takes this one's place, and Back does not walk through orders.
private struct Orders: View {
    let all: [(String, String)]
    let now: String
    let go: (String) -> Void
    var body: some View { Along { HStack(spacing: 8) { ForEach(all, id: \.0) { order, words in BracketKey(words: words, on: order == now) { go(order) } } } } }
}

// MARK: The Library tab

private struct Shelves: View {
    let app: AppModel
    let page: LibraryPage
    @Environment(\.cards) private var cards

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            if !page.albums.newest.isEmpty {
                Shelf(name: "Albums", count: page.albums.count, all: "All albums") { app.library.go(.albums("newest")) } things: { far in
                    row(page.albums.newest, far) { AlbumCard(app: app, album: $0) }
                }
            }
            if !page.artists.often.isEmpty {
                Shelf(name: "Artists", count: page.artists.count, all: "All artists") { app.library.go(.artists) } things: { far in
                    if app.library.showsPhotos { row(page.artists.often, far) { ArtistCard(app: app, artist: $0) } } else { ArtistNames(app: app, artists: page.artists.often) }
                }
            }
            if !page.songs.most.isEmpty {
                Shelf(name: "Songs", count: page.songs.count, all: "All songs") { app.library.go(.songs("title")) } things: { _ in
                    SongList(app: app, songs: page.songs.most) { app.library.play(page.songs.most, at: $0, from: .init(kind: "songs", id: "plays", name: "Most played")) }
                        .environment(\.coverRound, .tiny).environment(\.rowRound, .field)
                }
            }
        }
    }

    /// One row, of as many as fit. In the new look the others come from the side, and as many as are on show are whole.
    @ViewBuilder private func row<One: Identifiable>(_ all: [One], _ far: Binding<Double>, @ViewBuilder _ card: @escaping (One) -> some View) -> some View {
        if Refresh.isOn {
            let many = max(1, (cards.room / 176).rounded()), wide = (cards.room + Cards.gap) / many - Cards.gap
            ScrollView(.horizontal) {
                HStack(alignment: .top, spacing: Cards.gap) { ForEach(all) { card($0).frame(width: wide) } }.scrollTargetLayout()
            }
            .scrollTargetBehavior(.viewAligned)
            .scrollIndicators(.never)
            .onScrollGeometryChange(for: Double.self) { let rest = $0.contentSize.width - $0.containerSize.width; return rest > 1 ? clamp(0, $0.contentOffset.x / rest, 1) : 0 } action: { far.wrappedValue = $1 }
            .environment(\.coverRound, .box).environment(\.coversGive, true).environment(\.isOnShelf, true)
        } else {
            HStack(alignment: .top, spacing: Cards.gap) { ForEach(all.prefix(cards.many(cards.card))) { card($0).frame(width: cards.card) } }
        }
    }
}

private struct Shelf<Things: View>: View {
    let name: String
    let count: Int?
    let all: String
    let go: () -> Void
    /// They say how far they are scrolled, from 0 to 1.
    @ViewBuilder let things: (Binding<Double>) -> Things
    @State private var hovered = false
    @State private var far = 0.0
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if Refresh.isOn { head } else { line }
            things($far)
        }
    }

    private var head: some View {
        HStack(spacing: 12) {
            Button(action: go) { Text(name).type(.display, 30, line: 30).textCase(.uppercase).foregroundStyle(palette.ink) }.buttonStyle(KeyStyle()).onHover { hovered = $0 }.hand()
            if let count { Text(grouped(count)).data().foregroundStyle(palette.inkMuted) }
            Dots(far: calm ? 0 : far)
            Button(action: go) {
                HStack(spacing: 8) { Text(all).type(.sansMedium, 13, line: 18); angle.offset(x: hovered && !calm ? 2 : 0) }
                    .foregroundStyle(palette.ink)
                    .padding(.horizontal, 12).frame(minHeight: 28)
                    .background(hovered ? palette.surface2 : .clear, in: .capsule)
                    .overlay { Capsule().strokeBorder(hovered ? palette.lineStrong : palette.line) }
                    .contentShape(.capsule)
                    .animation(calm ? nil : Refresh.settle, value: hovered)
            }
            .buttonStyle(KeyStyle())
            .fixedSize()
            .onHover { hovered = $0 }
            .hand()
        }
        .frame(minHeight: 30)
    }

    private var angle: some View { Path { $0.move(to: .init(x: 0.5, y: 0.5)); $0.addLine(to: .init(x: 4.5, y: 4.5)); $0.addLine(to: .init(x: 0.5, y: 8.5)) }.stroke(lineWidth: 1.5).frame(width: 5, height: 9) }

    private var line: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Button(action: go) { Text(name).type(.display, 26, line: 26).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)) }.buttonStyle(Plain()).onHover { hovered = $0 }.hand()
            if let count { Text(grouped(count)).data().foregroundStyle(palette.inkFaint) }
            Spacer(minLength: 0)
            Button(action: go) {
                HStack(spacing: 8) {
                    Text(all).type(.sansMedium, 13, line: 18)
                    angle
                }
                .foregroundStyle(hovered ? palette.ink : palette.inkMuted)
                .padding(.vertical, 4).padding(.trailing, 2)
                .contentShape(.rect)
            }
            .buttonStyle(Plain())
            .onHover { hovered = $0 }
            .hand()
        }
        .frame(height: 31.5, alignment: .top)
    }
}

/// Names in columns, each with how many albums.
struct ArtistNames: View {
    let app: AppModel
    let artists: [Artist]
    @Environment(\.cards) private var cards

    var body: some View {
        let many = max(1, Int((cards.room + 24) / (240 + 24))), high = (artists.count + many - 1) / many
        // One column is filled before the next is begun.
        HStack(alignment: .top, spacing: 24) {
            ForEach(0..<many, id: \.self) { column in
                VStack(spacing: 0) { ForEach(artists.dropFirst(column * high).prefix(high)) { NameRow(app: app, artist: $0) } }.frame(maxWidth: .infinity, alignment: .top)
            }
        }
    }
}

private struct NameRow: View {
    let app: AppModel
    let artist: Artist
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button { app.library.go(.artist(artist.id)) } label: {
            HStack(spacing: 12) {
                Text(name(artist.name)).bodyText().lineLimit(1)
                Spacer(minLength: 0)
                Text(artist.albums.map(String.init) ?? "").data().foregroundStyle(palette.inkFaint)
            }
            .padding(.vertical, 4)
            .background(hovered ? palette.surface2 : .clear)
            .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) }
            .padding(.bottom, 1)
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
    }
}

// MARK: The whole lists

private struct AlbumsList: View {
    let app: AppModel
    let page: OpenPage
    let albums: [Album]
    let next: Int?
    @Environment(\.cards) private var cards

    var body: some View {
        if case .albums(let order) = page.place {
            Orders(all: [("newest", "Added last"), ("name", "A to Z"), ("artist", "By artist")], now: order) { app.library.go(.albums($0), keep: false) }
        }
        LazyVGrid(columns: cards.columns(cards.card), alignment: .leading, spacing: Cards.gap) { ForEach(albums) { AlbumCard(app: app, album: $0) } }
        if next != nil { BracketKey(words: "More", can: !page.asksMore) { app.library.more() } }
    }
}

private struct SongsList: View {
    let app: AppModel
    let page: OpenPage
    let songs: [Song]
    let next: Int?

    var body: some View {
        if case .songs(let order) = page.place {
            Orders(all: [("title", "A to Z"), ("artist", "By artist"), ("newest", "Added last"), ("plays", "Most played")], now: order) { app.library.go(.songs($0), keep: false) }
        }
        SongList(app: app, songs: songs) { app.library.play(songs, at: $0, from: .init(kind: "songs", name: "Songs")) }
        if next != nil { BracketKey(words: "More", can: !page.asksMore) { app.library.more() } }
    }
}

private struct ArtistsList: View {
    let app: AppModel
    let page: OpenPage
    let letters: [Letter]
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm
    /// Where the cards begin on the page.
    @State private var top = 0.0

    private struct One: Identifiable { let artist: Artist, letter: String; var id: String { artist.id } }

    var body: some View {
        if app.library.showsPhotos {
            let all = letters.flatMap { letter in letter.artists.enumerated().map { One(artist: $1, letter: $0 == 0 ? letter.letter : "") } }
            LazyVStack(alignment: .leading, spacing: 14, pinnedViews: .sectionHeaders) {
                Section {
                    LazyVGrid(columns: cards.columns(cards.photo), alignment: .leading, spacing: 26) { ForEach(all) { ArtistCard(app: app, artist: $0.artist, letter: $0.letter) } }
                        .onGeometryChange(for: CGFloat.self) { $0.frame(in: .named("page")).minY } action: { top = $0 }
                } header: {
                    HStack(spacing: 2) {
                        ForEach(letters, id: \.letter) { letter in
                            LetterKey(letter: letter.letter) {
                                // Every card is as high as the others, and the letters lie over the top of the page.
                                guard let at = all.firstIndex(where: { $0.letter == letter.letter }) else { return }
                                let high = cards.photo / 1.5 + 9 + 23.1 + 4 + 16 + 26
                                withAnimation(calm ? nil : .easeInOut(duration: 0.35)) { page.scroll.scrollTo(y: max(0, top + Double(at / cards.many(cards.photo)) * high - 55)) }
                            }
                            if letter != letters.last { Spacer(minLength: 0) }
                        }
                    }
                    .padding(.top, 6).padding(.bottom, 7)
                    .background(palette.ground)
                    .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
                }
            }
            .padding(.top, -4)
        } else {
            ForEach(letters, id: \.letter) { letter in
                Text(letter.letter).label().foregroundStyle(palette.inkFaint)
                ArtistNames(app: app, artists: letter.artists)
            }
        }
    }
}

private struct LetterKey: View {
    let letter: String
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            Text(letter).font(Face.display.font(17)).foregroundStyle(hovered ? palette.ground : palette.inkMuted)
                .frame(maxWidth: 44).frame(height: 30).background(hovered ? palette.ink : .clear).contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
        .accessibilityLabel("Go to \(letter)")
    }
}

// MARK: What a search found

private struct FoundList: View {
    let app: AppModel
    let page: OpenPage
    let found: SearchPage
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm
    /// Where the lyrics begin on the page.
    @State private var top = 0.0

    var body: some View {
        // Under a long list the way to the lyrics is on top.
        if let lines = page.lines, lines.total > 0, !(found.artists.isEmpty && found.albums.isEmpty && found.songs.isEmpty) {
            LinkWords(words: "\(plural(lines.total, "song has", "songs have")) it in the lyrics", can: true, isLined: true) {
                withAnimation(calm ? nil : .easeInOut(duration: 0.35)) { page.scroll.scrollTo(y: top) }
            }
            .bodyText()
            .padding(.bottom, 1)
        }
        if !found.artists.isEmpty {
            head("Artists", found.artists.count, found.more.artists)
            ArtistNames(app: app, artists: found.artists)
        }
        if !found.albums.isEmpty {
            head("Albums", found.albums.count, found.more.albums)
            LazyVGrid(columns: cards.columns(cards.card), alignment: .leading, spacing: Cards.gap) { ForEach(found.albums) { AlbumCard(app: app, album: $0) } }
        }
        if !found.songs.isEmpty {
            head("Songs", found.songs.count, found.more.songs)
            // A song that was found plays alone, in the queue's place.
            SongList(app: app, songs: found.songs) { app.library.play([found.songs[$0]], at: 0) }
        }
        if let lines = page.lines {
            ForEach(lines.lists, id: \.self) { which in if let list = lines[which] {
                head(which.name, list.songs.count, list.total > list.songs.count, above: which == lines.lists.first ? 0 : 16)
                    .onGeometryChange(for: CGFloat.self) { $0.frame(in: .named("page")).minY } action: { if which == lines.lists.first { top = $0 } }
                LazyVStack(spacing: 0) {
                    Rectangle().fill(palette.line).frame(height: 1)
                    ForEach(Array(list.songs.enumerated()), id: \.offset) { at, one in
                        SongRow(app: app, song: one.song, nth: at, who: who(one.song), found: one) { app.library.hear(one) }
                    }
                }
                .handful(app, list.songs.map(\.song)) { app.library.hear(list.songs[$0]) }
                if list.more { BracketKey(words: "More", can: !page.asksMore) { app.library.allLines(which) } }
            } }
            if !lines.why.isEmpty { Text("The lyrics were not looked through. \(lines.why)").small().foregroundStyle(palette.inkMuted) }
        }
        if !found.words.isEmpty, app.library.line.up { BracketKey(words: "Search Soulseek for it") { app.library.searchSoulseek(found.words) } }
    }

    private func head(_ kind: String, _ count: Int, _ more: Bool?, above: Double = 16) -> some View {
        Text(more == true ? "\(kind) · the first \(count). More words find fewer." : "\(kind) · \(count)").label().foregroundStyle(palette.inkFaint).padding(.top, above)
    }
}
