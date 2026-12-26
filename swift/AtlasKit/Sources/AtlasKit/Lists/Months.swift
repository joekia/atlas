import SwiftUI

// A playlist for every month, on top of all playlists (`docs/swift/screens.md`, section 14): this month's with its songs, what
// was played most this month to add to it, and the months before it. They are ordinary playlists of Navidrome's. The engine
// tells by its name which month one is for. Nothing is made before it is asked for.

enum Month {
    /// "2026-12", as the engine writes one.
    static func now(_ date: Date = .now, _ calendar: Calendar = .current) -> String {
        let day = calendar.dateComponents([.year, .month], from: date)
        return String(format: "%04d-%02d", day.year ?? 0, day.month ?? 0)
    }

    static func began(_ date: Date = .now, _ calendar: Calendar = .current) -> Date { calendar.dateInterval(of: .month, for: date)?.start ?? date }

    /// "December"
    static func name(_ month: String) -> String {
        let names = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"], at = Int(month.suffix(2)) ?? 0
        return names.indices.contains(at - 1) ? names[at - 1] : month
    }

    static func year(_ month: String) -> String { String(month.prefix(4)) }

    static let from = Lineup.From(kind: "month", name: "Played most this month")
    /// How many of what was played most the band shows.
    static let inBand = 12
}

/// What was played most since this month began. It is good for ten minutes.
struct PlayedMost {
    var month = ""
    var at = ContinuousClock.now
    /// None when Atlas can't say.
    var songs: [Song]?
    var isGood: Bool { month == Month.now() && songs != nil && at.duration(to: .now) < .seconds(600) }
}

extension ListsPage {
    /// This month's playlist, and the ones before it with the newest first.
    var thisMonth: ListCard? { lists.first { $0.month == Month.now() } }
    var months: [ListCard] {
        let now = thisMonth?.id
        return lists.filter { $0.month != nil && $0.id != now }.sorted { ($0.month ?? "") > ($1.month ?? "") }
    }
}

extension LibraryModel {
    func askPlayed() async {
        guard !played.isGood else { return }
        let month = Month.now(), got = try? await engine.ask("month_played", ["month": .text(month), "since": .number(Month.began().timeIntervalSince1970.rounded(.down))], as: Marked<[Song]>.self)
        // What is known already stays when Atlas can't be asked just now.
        if got?.page == nil, played.month == month, played.songs != nil { return }
        played = PlayedMost(month: month, songs: got?.page)
    }

    /// Makes this month's, with this song in it when there is one.
    func makeMonth() { Task { await changeAndShow("month_make", ["month": .text(Month.now()), "songs": []]) } }

    /// Puts a song into this month's playlist, and makes that first when there is none.
    func addToMonth(_ song: Song, _ list: ListCard?) async {
        let songs = Json.list([.text(song.id)])
        let done = if let list { await change("playlist_add", ["id": .text(list.id), "songs": songs], as: Json.self) } else { await change("month_make", ["month": .text(Month.now()), "songs": songs], as: Json.self) }
        guard done != nil else { return }
        cameIn = song.id
        await refreshed(quiet: true)
    }
}

/// This month's playlist, open, or the key that makes it. Under it what was played most and is not in it yet.
struct MonthBand: View {
    let app: AppModel
    let list: ListCard?
    let songs: [Song]
    @State private var tint: Color?
    @Environment(\.cards) private var cards
    @Environment(\.window) private var window

    private var side: Double { cards.room <= 560 ? 108 : 196 }

    var body: some View {
        let library = app.library, month = Month.now(), title = list.map { name($0.name) } ?? Month.name(month), palette = Palette.dressed
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 0) {
                cover(title)
                VStack(alignment: .leading, spacing: 0) {
                    // On a small screen the keys stand under the name.
                    (window.isSmall ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12)) : AnyLayout(HStackLayout(alignment: .top, spacing: 16))) {
                        VStack(alignment: .leading, spacing: 8) {
                            MonthName(words: title, size: clamp(34, 0.046 * cards.room, 58), press: list.map { list in { library.go(.playlist(list.id)) } })
                            Text([Month.year(month), list.map { facts($0) } ?? "no playlist yet"].joined(separator: " // ")).data().foregroundStyle(palette.inkMuted)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        keys(title)
                    }
                    .padding(.trailing, 18)
                    Spacer(minLength: 14)
                    if songs.isEmpty {
                        Text(list == nil ? "Make it empty, or press the plus of a song below: it is made with that song in it." : "Nothing in it yet. What you play most is one press away.")
                            .small().foregroundStyle(palette.inkMuted).padding(.trailing, window.isSmall ? 16 : 60).fixedSize(horizontal: false, vertical: window.isSmall).frame(height: window.isSmall ? nil : 44).padding(.bottom, window.isSmall ? 0 : 50)
                    } else {
                        MonthStrip(songs: songs, rows: 2, wide: 214, newest: library.cameIn) { at, song in
                            MonthSong(app: app, song: song, under: song.artist ?? "", tint: tint) { library.play(songs, at: at, from: list?.from ?? Month.from) }
                        }
                        .frame(height: 94)
                    }
                }
                .padding(EdgeInsets(top: 16, leading: 20, bottom: 14, trailing: 0))
            }
            .frame(height: side == 196 ? 196 : nil)
            if list?.fixed != true { more }
        }
        .padding(1)
        .background { BoxLight(covers: app.covers, of: lights, tint: $tint).padding(1) }
        .overlay { Rectangle().strokeBorder(palette.line).allowsHitTesting(false) }
        .clipped()
        .environment(\.palette, palette)
        .task { await library.askPlayed() }
    }

    private var lights: [String] {
        guard let list else { return [] }
        var all: [String] = []
        for cover in songs.map(\.cover) + [Covers.path(list.cover, turn: list.turn)] { if let cover, !cover.isEmpty, !all.contains(cover) { all.append(cover) } }
        return Array(all.prefix(8))
    }

    private func facts(_ list: ListCard) -> String { [list.counted, list.seconds.flatMap { $0 > 0 ? longClock($0) : nil } ?? ""].filter { !$0.isEmpty }.joined(separator: " // ") }

    @ViewBuilder private func cover(_ title: String) -> some View {
        let library = app.library
        if let list {
            Button { library.go(.playlist(list.id)) } label: { LargeSleeve(app: app, cover: list.cover, turn: list.turn).frame(width: side, height: side).contentShape(.rect) }
                .buttonStyle(Plain()).hand().help("Open \(title)").accessibilityLabel("Open \(title)")
                .carried(library.carry, list.id, can: library.line.up) { library.put(list: list.id, in: $0) }
        } else {
            NewMonth(words: "Make the playlist for \(title)", side: side, can: library.line.up) { library.makeMonth() }
        }
    }

    @ViewBuilder private func keys(_ title: String) -> some View {
        let library = app.library, up = library.line.up
        if let list {
            HStack(spacing: 12) {
                SignKey(sign: "play", words: "Play · \(title)", can: !songs.isEmpty, main: true, size: CGSize(width: 48, height: 48), icon: 20, rim: .clear, ground: tint, hoverGround: .white) { library.play(songs, at: 0, from: list.from) }
                if up { SignKey(sign: "edit", words: "Edit · \(title)", size: CGSize(width: 40, height: 40), rests: Palette.dressed.ink, rim: Color(0xffffff, 0x4d / 255.0), floor: Color(0x050505, 0x4d / 255.0)) { app.menu.open(at: "month", for: title, library.edits(list)) }.opensMenu(app.menu, "month") }
            }
        } else if up { BracketKey(words: "Make it") { library.makeMonth() } }
    }

    // MARK: What was played most

    private var more: some View {
        let library = app.library, palette = Palette.dressed, had = Set(songs.map(\.id)), isNarrow = side != 196
        let known = library.played.month == Month.now(), all = Array((known ? library.played.songs ?? [] : []).filter { !had.contains($0.id) }.prefix(Month.inBand))
        let row = isNarrow ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0)) : AnyLayout(HStackLayout(spacing: 0))
        return row {
            Text("Played most\(isNarrow ? " " : "\n")this month").type(.mono, 11, line: 16, tracking: 0.12).textCase(.uppercase).foregroundStyle(palette.inkMuted)
                .padding(EdgeInsets(top: isNarrow ? 12 : 0, leading: 16, bottom: 0, trailing: 12)).frame(width: isNarrow ? nil : 196, alignment: .leading)
            Group {
                if all.isEmpty {
                    Text(!known ? "" : library.played.songs == nil ? "Atlas can't say just now." : library.played.songs?.isEmpty == true ? "Nothing yet." : "All of it is in the playlist.").small().foregroundStyle(palette.inkMuted)
                        .frame(maxWidth: .infinity, minHeight: 42, alignment: .leading)
                } else {
                    MonthStrip(songs: all, rows: 1, wide: 246) { at, song in
                        MonthSong(app: app, song: song, under: [song.heard ?? "", song.artist ?? ""].filter { !$0.isEmpty }.joined(separator: " · "), tint: tint, add: "Add to \(list.map { name($0.name) } ?? Month.name(Month.now())) · \(name(song.title, or: "No title"))", adds: { await library.addToMonth(song, list) }) { library.play(all, at: at, from: Month.from) }
                    }
                    .frame(height: 44)
                    .transition(.opacity)
                }
            }
            .padding(EdgeInsets(top: isNarrow ? 5 : 9, leading: isNarrow ? 15 : 20, bottom: 9, trailing: 0))
            .animation(.easeOut(duration: 0.4), value: known)
        }
        .padding(.top, 1)
        .background(Color(0x050505, 0x40 / 255.0))
        .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
    }
}

private struct MonthName: View {
    let words: String
    let size: Double
    let press: (() -> Void)?
    @State private var hovered = false
    var body: some View {
        let text = Text(words).underline(hovered && press != nil).type(.display, size, line: 0.9 * size).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).multilineTextAlignment(.leading).padding(.leading, -0.02 * size)
        if let press { Button(action: press) { text.contentShape(.rect) }.buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(.isHeader) } else { text.accessibilityAddTraits(.isHeader) }
    }
}

private struct NewMonth: View {
    let words: String
    let side: Double
    let can: Bool
    let press: () -> Void
    @State private var hovered = false
    var body: some View {
        Button(action: press) {
            SignView(name: "more", size: 40).foregroundStyle(Color(0xf0f1f3)).frame(width: side, height: side)
                .background(Color(0xffffff, (hovered && can ? 0x1a : 0x0a) / 255.0))
                .overlay(alignment: .trailing) { Rectangle().fill(Palette.dressed.line).frame(width: 1) }
                .contentShape(.rect)
        }
        .buttonStyle(Plain()).disabled(!can).onHover { hovered = $0 }.hand(can).help(words).accessibilityLabel(words)
    }
}

/// Songs side by side, in one row or two, scrolled sideways. They fade out at the right.
private struct MonthStrip<One: View>: View {
    let songs: [Song]
    let rows: Int
    let wide: Double
    /// One that was just added: it is brought into sight.
    var newest: String?
    @ViewBuilder let one: (Int, Song) -> One

    var body: some View {
        ScrollViewReader { reader in
            ScrollView(.horizontal) {
                LazyHGrid(rows: Array(repeating: GridItem(.fixed(42), spacing: 8), count: rows), spacing: 14) {
                    ForEach(Array(songs.enumerated()), id: \.element.id) { at, song in one(at, song).frame(width: wide) }
                }
                .padding(EdgeInsets(top: 1, leading: 0, bottom: 1, trailing: 60))
            }
            .scrollIndicators(.never)
            .mask { HStack(spacing: 0) { Color.black; LinearGradient(colors: [.black, .clear], startPoint: .leading, endPoint: .trailing).frame(width: 70) } }
            .onChange(of: songs.map(\.id), initial: true) { if let newest, songs.last?.id == newest { reader.scrollTo(newest, anchor: .trailing) } }
        }
    }
}

/// A song in the band: its cover, its title and a line under it. Pressed, it plays.
private struct MonthSong: View {
    let app: AppModel
    let song: Song
    let under: String
    let tint: Color?
    /// What the plus says and does, where it has one.
    var add: String?
    var adds: (() async -> Void)?
    let play: () -> Void
    @State private var hovered = false
    @State private var goes = false
    @State private var isIn = true
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let library = app.library, title = name(song.title, or: "No title"), isPlaying = app.player.song?.id == song.id, up = library.line.up
        HStack(spacing: 8) {
            Button { up || library.saved.contains(song.id) ? play() : library.say("This song needs a connection.") } label: {
                HStack(spacing: 10) {
                    Sleeve(app: app, cover: song.cover, of: song.album_id).frame(width: 42, height: 42)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(title).underline(hovered).type(.sansMedium, 14, line: 19).foregroundStyle(isPlaying ? tint ?? Palette.dressed.ink : Palette.dressed.ink)
                        Text(under).small().foregroundStyle(Palette.dressed.inkMuted)
                    }
                    .lineLimit(1)
                    .padding(.top, 4)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .contentShape(.rect)
                .accessibilityElement(children: .combine)
            }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand().help("Play \"\(title)\"")
            if let add, let adds, up {
                BoxKey(sign: "more", words: add, can: !goes, ink: Color(0xf0f1f3), edge: Color(0xffffff, 0x40 / 255.0), hoverEdge: .white) {
                    withAnimation(calm ? nil : .easeIn(duration: 0.18)) { goes = true }
                    Task {
                        await adds()
                        goes = false
                    }
                }
            }
        }
        .frame(height: 42)
        .opacity(goes || !isIn ? 0 : 1)
        .onAppear {
            guard adds == nil, library.cameIn == song.id else { return }
            library.cameIn = nil
            guard !calm else { return }
            isIn = false
            withAnimation(.easeOut(duration: 0.5)) { isIn = true }
        }
    }
}

/// The months before this one, side by side.
struct MonthsBefore: View {
    let app: AppModel
    let lists: [ListCard]
    @Environment(\.cards) private var cards
    @Environment(\.window) private var window
    var body: some View {
        ScrollView(.horizontal) { HStack(spacing: 10) { ForEach(lists) { MonthOld(app: app, list: $0).frame(width: (window.isSmall ? 250 : clamp(178, 0.23 * cards.room, 232)) + 2) } } }.scrollIndicators(.never).frame(height: 58)
    }
}

private struct MonthOld: View {
    let app: AppModel
    let list: ListCard
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        let library = app.library, title = name(list.name), key = "month \(list.id)"
        #if os(macOS)
        let shows = hovered || app.menu.key == key
        #else
        let shows = true
        #endif
        Button { library.go(.playlist(list.id)) } label: {
            HStack(spacing: 12) {
                Sleeve(app: app, cover: list.cover, turn: list.turn).frame(width: 56, height: 56)
                VStack(alignment: .leading, spacing: 3) {
                    Text(title).type(.display, 20, line: 20).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4))
                    Text([Month.year(list.month ?? ""), list.counted].joined(separator: " // ")).type(.mono, 10, line: 16).foregroundStyle(palette.inkMuted)
                }
                .lineLimit(1)
                .padding(.trailing, window.isSmall ? 48 : 8)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(1)
            .contentShape(.rect)
            .accessibilityElement(children: .combine)
        }
        .buttonStyle(Plain())
        .hand()
        .carried(library.carry, list.id, can: library.line.up) { library.put(list: list.id, in: $0) }
        .overlay { Rectangle().strokeBorder(hovered ? palette.lineStrong : palette.line).allowsHitTesting(false) }
        .overlay(alignment: .trailing) {
            if library.line.up {
                BoxKey(sign: "edit", words: "Edit · \(title)", ink: Color(0xf0f1f3), edge: Color(0xffffff, 0x40 / 255.0), hoverEdge: .white) { app.menu.open(at: key, for: title, library.edits(list)) }
                    .background(Color(0x050505, 0xcc / 255.0), in: .rect(cornerRadius: 3)).opensMenu(app.menu, key).opacity(shows ? 1 : 0).padding(.trailing, 9)
            }
        }
        .onHover { hovered = $0 }
    }
}

/// The end of this month's own page: what was played most and is not in it yet, each with a plus.
struct MonthEnd: View {
    let app: AppModel
    let told: ListPage

    var body: some View {
        let library = app.library, had = Set(told.tracks.map(\.id)), all = (library.played.month == Month.now() ? library.played.songs ?? [] : []).filter { !had.contains($0.id) }, title = name(told.card.name)
        VStack(alignment: .leading, spacing: 12) {
            if !all.isEmpty {
                KindHead(label: "Played most this month", words: "not in \(title) yet").padding(.top, 24)
                LazyVStack(spacing: 0) {
                    Rectangle().fill(Palette().line).frame(height: 1)
                    ForEach(Array(all.enumerated()), id: \.element.id) { at, song in
                        SongRow(app: app, song: song, look: .numbered, number: String(at + 1), who: [song.heard ?? "", song.artist ?? ""].filter { !$0.isEmpty }.joined(separator: " · "),
                                plus: .init(words: "Add to \(title) · \(name(song.title, or: "No title"))") { Task { await library.addToMonth(song, told.card) } }) { library.play(all, at: at, from: Month.from) }
                    }
                }
                .transition(.opacity)
            }
        }
        .animation(.easeOut(duration: 0.4), value: library.played.songs == nil)
        .task { await library.askPlayed() }
    }
}
