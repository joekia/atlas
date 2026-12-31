import SwiftUI

/// The playlists, or what is in one folder of them.
struct ListsView: View {
    let app: AppModel
    let told: ListsPage
    let inside: String?
    /// On the iPhone and the iPad they can be drawn small, and are at first.
    #if os(iOS)
    @AppStorage("lists-small") private var isSmall = true
    #else
    private let isSmall = false
    #endif
    @Environment(\.cards) private var cards
    @Environment(\.accessibilityReduceMotion) private var calm
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        let library = app.library, folder = told.folders.first { $0.id == inside }, up = library.line.up, imports = folder == nil ? told.imports ?? 0 : 0
        let said = library.said, tells = !said.words.isEmpty && (!window.isSmall || !library.isNote)
        // In the new look the keys that make something stand at the end of the heading's line, where nothing comes between.
        let isBeside = Refresh.isOn && folder == nil && imports == 0 && !tells && cards.room >= 400
        if Refresh.isOn {
            let size = clamp(28, 0.024 * window.width, 40)
            HStack(spacing: 12) {
                Text(folder == nil ? "Playlists · \(told.lists.count)" : "Folder").type(.display, size, line: size).textCase(.uppercase).lineLimit(1).accessibilityAddTraits(folder == nil ? .isHeader : [])
                Spacer(minLength: 0)
                if up, isBeside { makers(nil) }
                if let page = library.here { WhereKey(app: app, page: page) }
            }
            .frame(minHeight: isBeside ? MakerKey.side + 8 : 36)
            .zIndex(6)
            if tells { Text(said.words).bodyText().foregroundStyle(said.wrong ? palette.signal : palette.ink).textSelection(.enabled) }
        }
        if imports > 0 { ListTabs(app: app, isApple: false, own: told.lists.count, imports: imports).padding(.bottom, Refresh.now(16, 0)) }
        if let folder {
            Way(app: app, way: told.way(to: folder))
            Text(folder.name).type(.display, 40, line: 40).textCase(.uppercase).accessibilityAddTraits(.isHeader)
        }
        if up, !isBeside { makers(folder).padding(.top, Refresh.now(8, 0)) }
        if let why = told.why { Text(why).small().foregroundStyle(palette.signal) }
        if folder == nil { MadeForYou(app: app) }
        // The months stand on top of it all, wherever they are kept. In their folder they are as they were.
        let hasMonths = folder == nil && library.showsMonths && told.monthSongs != nil, month = hasMonths ? told.thisMonth : nil, before = hasMonths ? told.months : []
        if hasMonths, let songs = told.monthSongs {
            MonthBand(app: app, list: month, songs: songs)
            if !before.isEmpty { MonthsBefore(app: app, lists: before) }
        }
        let pins = folder == nil ? told.pins : [], apart = Set((pins + before).map(\.id) + [month?.id].compactMap(\.self))
        if !pins.isEmpty {
            KindHead(label: "Pinned", count: pins.count).padding(.top, hasMonths ? Refresh.now(24, 12) : 24)
            LazyVGrid(columns: cards.columns(cards.pin), alignment: .leading, spacing: 16) { ForEach(pins) { PinCard(app: app, list: $0) } }
        }
        let above = hasMonths || !pins.isEmpty ? Refresh.now(24.0, 12) : 24
        #if os(iOS)
        let isBare = false
        if folder == nil, !told.lists.isEmpty || !told.folders.isEmpty {
            HStack {
                KindHead(label: "All playlists", count: told.lists.count - apart.count)
                if !Refresh.isOn { Spacer(minLength: 0) }
                HeadKey(sign: isSmall ? "large" : "small", words: isSmall ? "Show them larger" : "Show them smaller") { withAnimation(calm ? nil : .spring(duration: 0.4, bounce: 0.1)) { isSmall.toggle() } }.environment(\.keyRound, .field)
            }
            .padding(.top, above)
        }
        #else
        let isBare = false
        if folder == nil, told.lists.count > apart.count || !told.folders.isEmpty { KindHead(label: "All playlists", count: told.lists.count - apart.count).padding(.top, above) }
        #endif
        LazyVGrid(columns: cards.columns(isSmall ? cards.small : cards.card), alignment: .leading, spacing: Cards.gap) {
            ForEach(told.folders.filter { $0.parent == inside }) { FolderCard(app: app, folder: $0, told: told, isSmall: isSmall) }
            ForEach(told.lists.filter { $0.folder == inside && !apart.contains($0.id) }) { ListSpot(app: app, list: $0, isPinned: told.pinned.contains($0.id), isSmall: isSmall) }
        }
        .environment(\.coverRound, .box).environment(\.coversGive, true)
        .padding(.top, isBare ? Refresh.now(0, 12) : 0)
    }

    /// The keys that make something, and those of the folder one is in.
    private func makers(_ folder: Folder?) -> some View {
        let library = app.library
        return Makers {
            MakerKey(sign: "listAdd", words: "New playlist") { Task { await library.newList(in: inside) } }
            MakerKey(sign: "sift", words: "New smart playlist") { library.go(.smart(nil, folder: inside)) }
            if told.why == nil { MakerKey(sign: "folderAdd", words: "New folder") { Task { await library.newFolder(in: inside) } } }
            if let folder {
                MakerKey(sign: "edit", words: "Edit · \(folder.name)") { app.menu.open(at: "folder", for: folder.name, library.edits(folder, told.folders)) }.opensMenu(app.menu, "folder").padding(.leading, 12)
                MakerKey(sign: "bin", words: "Delete · \(folder.name)", isRed: true) { Task { await library.delete(folder) } }
            } else { MakerKey(sign: "vibe", words: "Talk a vibe") { library.go(.vibe("")) } }
        }
    }
}

/// A row of keys. In the new look they lie on one ground.
private struct Makers<Keys: View>: View {
    @ViewBuilder let keys: Keys

    var body: some View {
        if Refresh.isOn { Rail(at: nil, isEven: false, gap: 4) { keys }.environment(\.keyRound, .field) } else { HStack(spacing: 8) { keys } }
    }
}

private struct MakerKey: View {
    /// How large one is in the new look. A finger gets as much as it has in today's.
    static let side = false.orTouch ? 39.0 : 36
    let sign: String, words: String
    var isRed = false
    let press: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        Group {
        if !Refresh.isOn { HeadKey(sign: sign, words: words, isRed: isRed, press: press) } else if isRed { RedKey(sign: sign, words: words, can: true, size: Self.side, hasRing: false, press: press) } else {
            BoxKey(sign: sign, words: words, size: CGSize(width: Self.side, height: Self.side), ink: palette.ink, edge: .clear, hoverEdge: .clear, hoverGround: palette.line, press: press)
        }
        }
        .slidTo { press() }
    }
}

/// Each folder above this one, to go to or to drop on.
private struct Way: View {
    let app: AppModel
    let way: [Folder]
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 8) {
            step("Playlists", .playlists, "")
            ForEach(way) { folder in
                Text("/").small().foregroundStyle(palette.inkMuted)
                step(folder.name, .folder(folder.id), folder.id)
            }
        }
        .frame(height: 21)
    }

    private func step(_ words: String, _ to: Place, _ id: String) -> some View {
        WayStep(words: words, isOver: app.library.carry.over == id) { app.library.go(to) }.takesDrops(app.library.carry, id)
    }
}

private struct WayStep: View {
    let words: String
    let isOver: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Button(action: press) { Text(words).bodyText().foregroundStyle(hovered || isOver ? palette.ink : palette.inkMuted).overlay(alignment: .bottom) { Rectangle().fill(hovered || isOver ? palette.ink : palette.lineStrong).frame(height: 1).offset(y: 1) }.contentShape(.rect) }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
    }
}

/// A key on a cover, out of sight until the card is pointed at.
private struct CoverKey: View {
    let sign: String, words: String
    let press: () -> Void
    var body: some View {
        BoxKey(sign: sign, words: words, ink: Color(0xf0f1f3), edge: Color(0xffffff, 0x40 / 255.0), hoverEdge: .white, press: press).background(Color(0x050505, 0xb3 / 255.0), in: .rect(cornerRadius: Refresh.corner(3), style: Refresh.now(.circular, .continuous)))
    }
}

/// The pencil and the pin on a card. Where nothing can be pointed with, they are always there.
private struct CoverKeys: View {
    let app: AppModel
    let name: String
    /// Whose menu it opens.
    let key: String
    let shows: Bool
    var isPinned: Bool?
    var gap = 6.0
    let edits: () -> [PopMenu.Row]
    var pin: () -> Void = {}
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        #if os(macOS)
        let isOn = shows || app.menu.key == key
        #else
        let isOn = true
        #endif
        if app.library.line.up {
            HStack(spacing: gap) {
                CoverKey(sign: "edit", words: "Edit · \(name)") { app.menu.open(at: key, for: name, edits()) }.opensMenu(app.menu, key)
                if let isPinned { CoverKey(sign: isPinned ? "pinned" : "pin", words: "\(isPinned ? "Unpin" : "Pin") · \(name)", press: pin) }
            }
            .opacity(isOn ? 1 : 0)
            .animation(Refresh.isOn && !calm ? Refresh.press : nil, value: isOn)
        }
    }
}

/// A playlist in the grid.
private struct ListSpot: View {
    let app: AppModel
    let list: ListCard
    let isPinned: Bool
    /// Its page has the pencil and the pin: a small cover has no room for them.
    let isSmall: Bool
    @State private var hovered = false

    var body: some View {
        let library = app.library, title = name(list.name)
        Button { library.go(.playlist(list.id)) } label: { CardWords(title: title, counted: list.counted, hovered: hovered, isSmall: isSmall) { Sleeve(app: app, cover: list.cover, turn: list.turn) } }
            .buttonStyle(CardStyle(hovered: hovered))
            .hand()
            .carried(library.carry, list.id, can: library.line.up) { library.put(list: list.id, in: $0) }
            .overlay(alignment: .topTrailing) { if !isSmall { CoverKeys(app: app, name: title, key: "list \(list.id)", shows: hovered, isPinned: isPinned, edits: { library.edits(list) }, pin: { library.pin(list, !isPinned) }).padding(6) } }
            .onHover { hovered = $0 }
    }
}

/// A folder: up to four covers of what is in it, its name, and how many playlists it holds.
private struct FolderCard: View {
    let app: AppModel
    let folder: Folder
    let told: ListsPage
    let isSmall: Bool
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, isOver = library.carry.over == folder.id
        Button { library.go(.folder(folder.id)) } label: {
            CardWords(title: folder.name, counted: folder.counted, hovered: hovered, isSmall: isSmall) {
                Color.clear.aspectRatio(1, contentMode: .fit).overlay {
                    let held = folder.holds.compactMap { id in told.lists.first { $0.id == id } }
                    Grid(horizontalSpacing: isSmall ? 5 : 8, verticalSpacing: isSmall ? 5 : 8) {
                        ForEach([0, 2], id: \.self) { row in
                            GridRow { ForEach([row, row + 1], id: \.self) { at in if held.indices.contains(at) { Sleeve(app: app, cover: held[at].cover, turn: held[at].turn) } else { Color.clear.aspectRatio(1, contentMode: .fit) } } }
                        }
                    }
                    .padding(isSmall ? 8 : 13)
                    .environment(\.coverRound, .tiny)
                }
                .background(isOver ? palette.surface2 : .clear)
                .edged(.box, isOver ? palette.ink : palette.lineStrong)
            }
        }
        .buttonStyle(CardStyle(hovered: hovered))
        .hand()
        .takesDrops(library.carry, folder.id)
        .carried(library.carry, folder.id, can: library.line.up) { library.put(folder: folder.id, in: $0) }
        .overlay(alignment: .topTrailing) { if !isSmall { CoverKeys(app: app, name: folder.name, key: "folder \(folder.id)", shows: hovered) { library.edits(folder, told.folders) }.padding(6) } }
        .onHover { hovered = $0 }
    }
}

/// The two that ATLAS makes itself, each with its own cover. They stand first (Joey, Dec 31, 2026).
private struct MadeForYou: View {
    let app: AppModel
    @Environment(\.cards) private var cards

    var body: some View {
        let library = app.library, mix = library.mixOfDay, thisDay = library.thisDay
        // The mix has its place before it is here, so that nothing moves down when it comes. A date with nothing has no other card.
        let hasMix = mix?.mix.isEmpty != true
        if hasMix || thisDay.isShown {
            KindHead(label: "Made for you", words: "new every day").padding(.top, Refresh.now(24, 12))
            LazyVGrid(columns: cards.columns(cards.photo), alignment: .leading, spacing: Cards.gap) {
                if hasMix { MadeCard(app: app, dial: mix?.dial ?? DayDial(title: "Daily mix", day: library.today, dots: []), counted: mix.map { "\(plural($0.mix.count, "song", "songs"))\($0.day == library.today ? " · new today" : "")" } ?? "", to: .mix) }
                if thisDay.isShown, let told = thisDay.told { MadeCard(app: app, dial: told.dial, counted: told.facts.joined(separator: " · "), to: .thisDay) }
            }
            .environment(\.coverRound, .box).environment(\.coversGive, true)
            .padding(.bottom, 8)
        }
    }
}

private struct MadeCard: View {
    let app: AppModel
    let dial: DayDial
    let counted: String
    let to: Place
    @State private var hovered = false
    var body: some View {
        Button { app.library.go(to) } label: { CardWords(title: dial.title, counted: counted, hovered: hovered, isSmall: false) { DayCover(app: app, dial: dial) } }
            .buttonStyle(CardStyle(hovered: hovered)).hand().onHover { hovered = $0 }
    }
}

private struct CardWords<Top: View>: View {
    let title: String, counted: String
    let hovered: Bool
    let isSmall: Bool
    @ViewBuilder let top: Top
    @Environment(\.palette) private var palette
    /// The words stand a little in from the edge of a round cover.
    private var inset: Double { Refresh.now(0, 4) }
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            top
            Text(title).underline(hovered).type(Refresh.now(.sansMedium, .sansSemi), isSmall ? 12 : Refresh.now(14, 15), line: isSmall ? 16 : 20).padding(.horizontal, inset).padding(.top, isSmall ? 2 : 4)
            Text(counted).type(.sans, isSmall ? 11 : 12, line: isSmall ? 14 : 16).foregroundStyle(palette.inkMuted).padding(.horizontal, inset)
        }
        .lineLimit(1)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.rect)
        .accessibilityElement(children: .combine)
    }
}

/// A pinned playlist: wide, in the light of its own cover, with a key that plays it.
private struct PinCard: View {
    let app: AppModel
    let list: ListCard
    @State private var tint: Color?
    @State private var hovered = false
    @State private var asks = false
    @Environment(\.window) private var window

    var body: some View {
        let library = app.library, title = name(list.name), size = clamp(24, 0.022 * window.width, 32)
        HStack(spacing: 12) {
            Button { library.go(.playlist(list.id)) } label: {
                HStack(spacing: Refresh.now(18, 16)) {
                    Sleeve(app: app, cover: list.cover, turn: list.turn).environment(\.coverRound, .field).frame(width: Refresh.now(128, 104), height: Refresh.now(128, 104))
                    VStack(alignment: .leading, spacing: 8) {
                        Text(title).type(.display, size, line: size).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).lineLimit(2).multilineTextAlignment(.leading)
                        Text(list.counted).data().foregroundStyle(Palette.dressed.inkMuted)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .contentShape(.rect)
                .accessibilityElement(children: .combine)
            }
            .buttonStyle(Plain())
            .hand()
            .carried(library.carry, list.id, can: library.line.up) { library.put(list: list.id, in: $0) }
            SignKey(sign: "play", words: "Play · \(title)", can: list.songs > 0 && !asks, main: true, size: CGSize(width: 46, height: 46), icon: 14, rim: .clear, ground: tint, hoverGround: .white) {
                $asks.during { await library.play(list) }
            }
        }
        .padding(Refresh.now(EdgeInsets(top: 1, leading: 1, bottom: 1, trailing: 19), EdgeInsets(top: 13, leading: 13, bottom: 13, trailing: 13)))
        .background { BoxLight(covers: app.covers, of: Covers.path(list.cover, turn: list.turn).map { [$0] } ?? [], tint: $tint).inBox() }
        .edged(.player, Palette.dressed.line)
        .overlay(alignment: .topLeading) { CoverKeys(app: app, name: title, key: "pin \(list.id)", shows: hovered, isPinned: true, gap: Refresh.now(6, 8), edits: { library.edits(list) }, pin: { library.pin(list, false) }).padding(.leading, Refresh.now(53, 37)).padding(.top, Refresh.now(8, 21)) }
        .onHover { hovered = $0 }
        .clipped()
    }
}

/// One playlist: its cover, what can be done with it, and its songs. Each has its number as a handle.
struct ListView: View {
    let app: AppModel
    let page: OpenPage
    let told: ListPage
    @State private var pulls = Pulls()
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        let songs = told.tracks, list = told.card, behind = app.library.showsMissing ? told.absent?.behind(songs) ?? [:] : [:]
        let size = Refresh.now(40, clamp(40, 0.05 * window.width, 80))
        Beside(gap: Refresh.now(16, 24)) {
            EditCover(app: app, list: list)
            VStack(alignment: .leading, spacing: 8) {
                Text(name(list.name)).type(.display, size, line: size).textCase(.uppercase).fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                Text(told.facts).data()
                keys
                if let missing = told.absent { MissingTold(app: app, page: page, missing: missing) }
                if let rules = list.rules { RulesTold(app: app, id: list.id, rules: rules).padding(.top, 8) } else if list.fixed == true {
                    Text("Navidrome fills this one by itself. Its songs can't be changed here.").small().foregroundStyle(palette.inkMuted)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.bottom, 16)
        LazyVStack(spacing: 0) {
            Rectangle().fill(palette.line).frame(height: 1)
            ForEach(lines(songs, behind)) { line in
                switch line.is {
                case .song(let at): row(songs[at], at)
                case .missing(let one): MissingRow(app: app, one: one)
                }
            }
        }
        .environment(\.rowRound, .card)
        .handful(app, songs, play: { app.library.play(told.tracks, at: $0, from: told.card.from) }, out: told.card.fixed == true || !app.library.line.up ? nil : { await app.library.takeOut(of: told, $0) })
        .coordinateSpace(.named("songs"))
        .onGeometryChange(for: CGFloat.self) { $0.frame(in: .named("window")).minY } action: { pulls.top = $0 }
        .onAppear {
            pulls.room = app.library.carry.room.minY...app.library.carry.room.maxY
            pulls.scrolls = { page.scroll.scrollTo(y: max(0, page.scrolled + $0)) }
            app.library.pulls = pulls
        }
        .onChange(of: songs.count) { pulls.rows = pulls.rows.filter { $0.key < songs.count } }
        .onChange(of: songs.map(\.id), initial: true) { pulls.moves = { from, to in Task { await app.library.move(in: told, from, to: to, pulls) } } }
        .onDisappear { if app.library.pulls === pulls { app.library.pulls = nil } }
        .task(id: told.absent?.moves) { await look() }
        if list.month == Month.now(), list.fixed != true { MonthEnd(app: app, told: told) }
    }

    /// While one is on its way, the playlist is asked for again now and then. Not while a song in it is held.
    private func look() async {
        while told.absent?.moves == true, !Task.isCancelled {
            try? await Task.sleep(for: .seconds(30))
            if !Task.isCancelled, app.library.here === page, app.library.line.up, pulls.held == nil { await app.library.refreshed(quiet: true) }
        }
    }

    private struct Line: Identifiable {
        enum Is { case song(Int), missing(Missing.One) }
        /// A song goes by its place, so that rows stay where they are while songs change places.
        let id: String
        let `is`: Is
    }

    private func lines(_ songs: [Song], _ behind: [Int: [Missing.One]]) -> [Line] {
        (-1..<songs.count).flatMap { at in (at < 0 ? [] : [Line(id: "\(at)", is: .song(at))]) + (behind[at] ?? []).enumerated().map { Line(id: "\(at) \($0)", is: .missing($1)) } }
    }

    private func row(_ song: Song, _ at: Int) -> some View {
        let library = app.library, canChange = told.card.fixed != true
        return SongRow(app: app, song: song, nth: at, look: .numbered, number: String(at + 1), who: who(song),
                       list: canChange ? ListRow(pulls: pulls, at: at) { Task { await library.takeOut(of: told, [at]) } } : nil) { library.play(told.tracks, at: at, from: told.card.from) }
            .background(pulls.holds(at) ? palette.surface2 : .clear, in: .rect(cornerRadius: Refresh.corner(0, .card), style: .continuous))
            .opacity(pulls.holds(at) ? 0.6 : 1)
            .overlay(alignment: pulls.line?.isUnder == true ? .bottom : .top) { if pulls.line?.row == at { Rectangle().fill(palette.ink).frame(height: 2) } }
            .onGeometryChange(for: ClosedRange<Double>.self) { let box = $0.frame(in: .named("songs")); return box.minY...box.maxY } action: { pulls.rows[at] = $0 }
    }

    private var keys: some View {
        let library = app.library, songs = told.tracks, list = told.card, title = name(list.name)
        return HStack(spacing: 8) {
            if !songs.isEmpty { ListenKeys(app: app, songs: songs, from: list.from, words: "Play · \(title)") }
            if library.line.up {
                HeadKey(sign: told.pinned ? "pinned" : "pin", words: "\(told.pinned ? "Unpin" : "Pin") · \(title)", isOn: told.pinned) { library.pin(list, !told.pinned) }.padding(.leading, songs.isEmpty ? 0 : 12)
                HeadKey(sign: "edit", words: "Edit · \(title)") { app.menu.open(at: "edit", for: title, library.edits(list)) }.opensMenu(app.menu, "edit")
                HeadKey(sign: "bin", words: "Delete · \(title)", isRed: true) { Task { await library.delete(told) } }
            }
            if !songs.isEmpty { DownloadKey(app: app, kind: .playlist, id: list.id, name: title) { HeadKey(sign: $0.sign, words: "\($0.words) · \(title)", press: $1) } }
        }
        .padding(.top, 8)
    }
}

/// A cover that says "Edit" when it is pointed at. The pencil among the keys does the same.
private struct EditCover: View {
    let app: AppModel
    let list: ListCard
    @State private var hovered = false
    @Environment(\.accessibilityReduceMotion) private var calm
    @Environment(\.window) private var window

    var body: some View {
        // On a small screen it stands above the words, and stays as large as it is.
        let title = name(list.name), shows = hovered || app.menu.key == "cover", side = Refresh.isOn && !window.isSmall ? clamp(152, 0.17 * window.width, 264) : 200
        LargeSleeve(app: app, cover: list.cover, turn: list.turn).frame(width: side, height: side)
        #if os(macOS)
            .overlay {
                if app.library.line.up {
                    Button { app.menu.open(at: "cover", for: title, app.library.edits(list)) } label: {
                        VStack(spacing: 12) { SignView(name: "edit", size: 30); Text("Edit").type(.mono, 12, line: 12, tracking: 0.12).textCase(.uppercase) }
                            .foregroundStyle(.white).frame(maxWidth: .infinity, maxHeight: .infinity).background(Color(0x050505, 0xa3 / 255.0)).contentShape(.rect)
                    }
                    .buttonStyle(Plain())
                    .opacity(shows ? 1 : 0)
                    .animation(calm ? nil : .easeOut(duration: 0.18), value: shows)
                    .hand()
                    .opensMenu(app.menu, "cover")
                    .accessibilityHidden(true)
                }
            }
            .onHover { hovered = $0 }
        #endif
            .rounded(.box)
    }
}

/// What fills a playlist that keeps itself up to date.
private struct RulesTold: View {
    let app: AppModel
    let id: String
    let rules: ListCard.Rules
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Fills itself with").label().foregroundStyle(palette.inkFaint)
            Wrap(gap: 8) {
                ForEach(Array(rules.parts.enumerated()), id: \.offset) { at, words in
                    if at > 0 { Text(rules.any == true ? "or" : "and").small().foregroundStyle(palette.inkMuted).frame(height: 30) }
                    Text(words).bodyText().padding(.horizontal, 12).padding(.vertical, 5).background(palette.surface2).edged(.card, palette.lineStrong)
                }
            }
            if let order = rules.order, !order.isEmpty { Text(order).small().foregroundStyle(palette.inkMuted) }
            if app.library.line.up { BracketKey(words: "Change the rules") { app.library.go(.smart(id)) }.padding(.top, 4) }
        }
    }
}
