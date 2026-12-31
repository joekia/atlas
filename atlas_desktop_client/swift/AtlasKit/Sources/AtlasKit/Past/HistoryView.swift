import SwiftUI

/// The History page: what is asked for, its numbers and its year in the light of the album played most, and under it what
/// was played most, or every session.
struct HistoryView: View {
    let app: AppModel
    let history: History
    @AppStorage("past-view") private var kept = ""
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm
    /// Those of which is known whether they are wanted.
    @State private var asked: Set<String> = []

    /// The songs of the page that are not in the library, each once.
    private var missing: [Release] {
        var seen = Set<String>()
        return ((history.page?.top.songs ?? []) + history.sessions.flatMap(\.songs)).compactMap(\.missing).filter { seen.insert($0.names).inserted }
    }

    var body: some View {
        content.task(id: missing.map(\.names)) {
            let some = missing.filter { !asked.contains($0.names) }
            if await app.library.askWanted(some) { asked.formUnion(some.map(\.names)) }
        }
    }

    @ViewBuilder private var content: some View {
        if let page = history.page {
            let isOneDay = page.calendar.to - page.calendar.from == 1
            // Until one was pressed, a single day is shown session by session and anything longer by what was played most.
            let view = History.View(rawValue: kept) ?? (isOneDay ? .days : .most)
            VStack(alignment: .leading, spacing: 16) {
                PastHead(app: app, history: history, page: page)
                if history.byHand, !page.read.isEmpty { ReadAs(app: app, history: history, read: page.read) }
                Band(app: app, history: history, page: page)
                if page.listens > 0 {
                    views(page, view).padding(.top, 12)
                    Group {
                        switch view {
                        case .most: MostPlayed(app: app, history: history, page: page)
                        case .days: DayByDay(app: app, history: history)
                        }
                    }
                    .id("\(view) \(history.turn)")
                    .onChange(of: view) { app.library.handful.clear() }
                    .transition(.asymmetric(insertion: .opacity.animation(calm ? nil : .easeOut(duration: 0.24)), removal: .identity))
                } else {
                    Text(page.all > 0 ? "You listened to nothing like that. Try fewer words, or a longer time." : "There is nothing yet. Atlas gets what you listen to from ListenBrainz.").bodyText()
                }
                if page.all > 0 {
                    Text("\(many(page.all, "listen", "listens")) in all, since \(page.since ?? ""). They come from ListenBrainz, through Atlas.").small().foregroundStyle(palette.inkFaint)
                        .frame(maxWidth: .infinity, alignment: .leading).padding(.top, 17).overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }.padding(.top, 24)
                }
            }
        }
    }

    private func views(_ page: PastPage, _ view: History.View) -> some View {
        let size = clamp(26, 0.03 * cards.room, 34)
        return HStack(alignment: .top, spacing: clamp(20, 0.03 * cards.room, 36)) {
            ForEach(History.View.allCases, id: \.self) { one in
                ViewKey(words: one.words, more: one == .days ? many(page.sittings.count, "session", "sessions") : nil, size: size, on: one == view) { kept = one.rawValue }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
    }
}

/// "1,204 times", "1 time".
func many(_ count: Int, _ one: String, _ all: String) -> String { "\(grouped(count)) \(count == 1 ? one : all)" }

private struct ViewKey: View {
    let words: String
    let more: String?
    let size: Double
    let on: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(words).type(.display, size, line: size).textCase(.uppercase).foregroundStyle(on ? Color(0xf6f6f4) : hovered ? palette.inkMuted : palette.inkFaint)
                if let more { Text(more).data().foregroundStyle(palette.inkFaint) }
            }
            .lineLimit(1)
            .padding(.bottom, 12)
            .overlay(alignment: .bottom) { if on { Rectangle().fill(Color(0xf6f6f4)).frame(height: 2) } }
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

// MARK: What is asked for

private struct PastHead: View {
    let app: AppModel
    @Bindable var history: History
    let page: PastPage
    @FocusState private var types: Bool
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        if cards.room >= 420 + 24 + 276 {
            HStack(spacing: 24) { spans.frame(maxWidth: .infinity, alignment: .leading); field.frame(width: 276) }
        } else {
            VStack(alignment: .leading, spacing: 8) { spans; field.frame(maxWidth: 276) }
        }
    }

    private var spans: some View {
        let years = page.calendar.years, date = history.date
        var all = [("", "All time"), ("this year", "This year"), ("this month", "This month"), ("last 7 days", "Last 7 days")]
        if years.count > 1 { all += stride(from: years[1] - 1, through: years[0], by: -1).map { ("\($0)", "\($0)") } }
        return Wrap(gap: 15, down: 2) {
            ForEach(all, id: \.0) { stretch, words in SpanKey(words: words, on: date == stretch) { app.library.write(stretch, in: history) } }
        }
    }

    private var field: some View {
        TextField("", text: Binding { history.typed } set: { if $0 != history.typed { history.typed = String($0.prefix(History.letters)); app.library.typed(history) } }, prompt: Text("Radiohead last summer at night").foregroundStyle(palette.inkFaint))
            .textFieldStyle(.plain).autocorrectionDisabled()
            .font(Face.sans.font(14)).foregroundStyle(palette.ink)
            .focused($types)
            .onSubmit { Task { await app.library.ask(history) } }
            .padding(EdgeInsets(top: 0, leading: 13, bottom: 0, trailing: 36))
            .frame(height: 34)
            .background(palette.surface1)
            .edged(.key, types ? palette.ink : palette.lineStrong)
            .overlay(alignment: .trailing) {
                if !history.words.isEmpty { SignKey(sign: "out", words: "Clear", size: CGSize(width: 28, height: 28), rests: palette.inkMuted) { app.library.empty(history) }.padding(.trailing, 3) }
            }
            .accessibilityLabel("What to look for in your history: names, dates and times")
            .onChange(of: history.wants) { types = true }
    }
}

private struct SpanKey: View {
    let words: String
    let on: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            Text(words).type(.sansMedium, 13, line: 20).foregroundStyle(on || hovered ? palette.ink : palette.inkMuted).padding(.vertical, 5)
                .overlay(alignment: .bottom) { if on { Rectangle().fill(palette.ink).frame(height: 1) } }
                .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// What was read in the words. One that was meant as a name is pressed.
private struct ReadAs: View {
    let app: AppModel
    let history: History
    let read: [PastPage.Read]
    @Environment(\.palette) private var palette

    var body: some View {
        Wrap(gap: 12, down: 8, centres: true) {
            Text("Read as").small().foregroundStyle(palette.inkMuted)
            ForEach(read, id: \.self) { one in Chip(label: one.label, words: "Look for the words \"\(History.part(history.words, one.from, one.to))\" instead") { app.library.unread(one, in: history) } }
            Text("Press one to look for its words instead.").small().foregroundStyle(palette.inkFaint)
        }
    }

    private struct Chip: View {
        let label: String, words: String
        let press: () -> Void
        @State private var hovered = false
        @Environment(\.palette) private var palette
        var body: some View {
            Button(action: press) {
                Text(label).type(.sans, 13, line: 18).foregroundStyle(palette.ink).padding(EdgeInsets(top: 6, leading: 11, bottom: 6, trailing: 11))
                    .background(palette.surface2).edged(.key, hovered ? palette.ink : palette.lineStrong).contentShape(.rect)
            }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand().help(words)
        }
    }
}

// MARK: The numbers and the year

private struct Band: View {
    let app: AppModel
    let history: History
    let page: PastPage
    @Environment(\.cards) private var cards
    @Environment(\.accessibilityReduceMotion) private var calm
    private static let white = Color(0xf6f6f4)

    var body: some View {
        let pad = clamp(18, 0.024 * cards.room, 28), room = cards.room - 2 * pad - 2, between = clamp(18, 0.024 * room, 28), palette = Palette.dressed, name = history.name
        let size = clamp(44, min(0.09 * room, 2 * room / Double(max(8, name.name.count))), 108), cover = page.top.albums.first { $0.id != nil }?.id ?? ""
        VStack(alignment: .leading, spacing: 0) {
            Text(name.name).type(.display, size, line: 0.9 * size).textCase(.uppercase).foregroundStyle(Self.white).fixedSize(horizontal: false, vertical: true).padding(.leading, -0.02 * size).padding(.bottom, 10).accessibilityAddTraits(.isHeader)
            Text(name.days).data().foregroundStyle(palette.inkMuted).frame(minHeight: 0, alignment: .top)
            numbers(room, palette).padding(.vertical, between)
            YearView(year: page.calendar, room: min(1400, room), write: { app.library.write($0, in: history) }, turn: { app.library.turn(history, to: $0) })
        }
        .padding(pad + 1)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background { ZStack { BoxLight(covers: app.covers, of: cover.isEmpty ? [] : [cover], isQuick: false).id(cover).transition(.opacity.animation(calm ? nil : .easeOut(duration: 0.7))) }.refreshed { $0.clipShape(.rect(cornerRadius: Refresh.round(.box) - 1, style: .continuous)) }.padding(1) }
        .animation(calm ? nil : .easeOut(duration: 0.7), value: cover)
        .edged(.box, palette.line)
        .clipped()
        .environment(\.palette, palette)
    }

    private func numbers(_ room: Double, _ palette: Palette) -> some View {
        let size = clamp(28, 0.04 * room, 46), long = page.seconds < 36_000 ? longClock(page.seconds) : "\(grouped(Int((page.seconds / 3600).rounded()))) h"
        let all = [(grouped(page.listens), page.listens == 1 ? "listen" : "listens"), (long, "of music"), (grouped(page.days), page.days == 1 ? "day" : "days"), (grouped(page.artists), page.artists == 1 ? "artist" : "artists"), (grouped(page.songs), page.songs == 1 ? "song" : "songs")]
        return Wrap(gap: clamp(24, 0.044 * room, 56), down: 16) {
            ForEach(all.indices, id: \.self) { at in
                VStack(alignment: .leading, spacing: 6) {
                    Text(all[at].0).type(.display, size, line: 0.9 * size).foregroundStyle(Self.white)
                    Text(all[at].1).label().foregroundStyle(palette.inkMuted)
                    if at == 0, let before = page.before { Text("\(grouped(before)) in the same time before").data().foregroundStyle(palette.inkMuted).fixedSize().frame(width: 0, alignment: .leading) }
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}

// MARK: What was played most

/// Some of them at first, and a key that shows the rest.
private struct Some<One, Shown: View>: View {
    let all: [One]
    let first: Int
    @ViewBuilder let draw: (ArraySlice<One>) -> Shown
    @State private var isWhole = false

    var body: some View {
        draw(isWhole ? all[...] : all.prefix(first))
        if !isWhole, all.count > first { BracketKey(words: "More · \(all.count - first)") { isWhole = true } }
    }
}

private struct PartHead: View {
    let label: String
    let more: String
    var play: (() -> Void)?
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 12) {
            PeopleHead(words: label)
            Text(more).data()
            Spacer(minLength: 0)
            if let play { SignKey(sign: "play", words: "Play these · the most played songs", rests: palette.ink, rim: palette.lineStrong, press: play) }
        }
    }
}

private struct MostPlayed: View {
    let app: AppModel
    let history: History
    let page: PastPage
    @Environment(\.cards) private var cards

    private func of(_ many: Int, _ all: Int) -> String { all > many ? "the first \(many) of \(grouped(all))" : grouped(all) }

    var body: some View {
        let library = app.library, songs = page.top.songs, here = songs.first { $0.id != nil }?.id, most = Double(songs.first?.times ?? 1)
        VStack(alignment: .leading, spacing: 44) {
            VStack(alignment: .leading, spacing: 16) {
                PartHead(label: "Artists", more: of(page.top.artists.count, page.artists))
                Some(all: page.top.artists, first: 12) { artists($0) { many($0.times, "listen", "listens") } }
            }
            if !page.top.albums.isEmpty {
                VStack(alignment: .leading, spacing: 16) {
                    PartHead(label: "Albums", more: "")
                    Some(all: page.top.albums, first: 12) { all in
                        LazyVGrid(columns: cards.columns(cards.card), alignment: .leading, spacing: 20) {
                            ForEach(all.indices, id: \.self) { at in
                                let one = all[at], under = many(one.times, "listen", "listens")
                                if let id = one.id { AlbumCard(app: app, album: Album(id: id, name: one.title, artist: one.artist, year: one.year, cover: id), under: under) } else { OutsideCard(one: one, under: under) }
                            }
                        }
                    }
                }
            }
            VStack(alignment: .leading, spacing: 16) {
                PartHead(label: "Songs", more: of(songs.count, page.songs), play: here.map { id in { Task { await library.playMost(history, from: id) } } })
                Some(all: songs, first: 20) { all in
                    // Down the first column, then down the second.
                    let half = cards.room >= 860 ? (all.count + 1) / 2 : all.count
                    HStack(alignment: .top, spacing: 36) {
                        ForEach([0..<half, half..<all.count].filter { !$0.isEmpty }, id: \.self) { some in
                            VStack(spacing: 0) {
                                ForEach(some, id: \.self) { at in
                                    PastRow(app: app, song: all[at], nth: at, mark: "\(at + 1)", more: grouped(all[at].times ?? 0), share: Double(all[at].times ?? 0) / most) { if let id = all[at].id { Task { await library.playMost(history, from: id) } } }
                                }
                            }
                        }
                    }
                    .handful(app, "most", past: all.enumerated().map { (at: $0, song: $1) }) { at in if let id = all[at].id { Task { await library.playMost(history, from: id) } } }
                    .padding(.top, 1)
                    .overlay(alignment: .top) { Hair() }
                }
            }
            if page.new.count > 0 {
                VStack(alignment: .leading, spacing: 16) {
                    PartHead(label: "New to you", more: "\(many(page.new.count, "artist", "artists")) heard for the first time")
                    Some(all: page.new.some, first: 8) { artists($0) { "\(many($0.times, "listen", "listens")) since \($0.first ?? "")" } }
                }
            }
            charts
        }
        .task { library.askPhotos() }
    }

    private func artists(_ all: ArraySlice<PastPage.Somebody>, under: @escaping (PastPage.Somebody) -> String) -> some View {
        LazyVGrid(columns: cards.columns(cards.photo), alignment: .leading, spacing: 24) {
            ForEach(all.indices, id: \.self) { at in ArtistCard(app: app, artist: Artist(id: all[at].id ?? "", name: all[at].name), sleeve: all[at].cover, under: under(all[at])) }
        }
    }

    private var charts: some View {
        let columns = max(1, Int((cards.room + 36) / (300 + 36)))
        func hour(_ at: Int) -> String { "\(at % 12 == 0 ? 12 : at % 12) \(at % 24 < 12 ? "AM" : "PM")" }
        let hours = page.hours.enumerated().map { at, count in Chart.Column(many: count, typed: hour(at).replacing(" ", with: "").lowercased(), name: "\(hour(at)) – \(hour(at + 1))", said: "from \(hour(at)) to \(hour(at + 1))", mark: at % 6 == 0 ? hour(at) : "") }
        let days = page.week.enumerated().map { at, count in Chart.Column(many: count, typed: Days.week[at].lowercased(), name: "\(Days.week[at])s", said: "on \(Days.week[at])s", mark: String(Days.week[at].prefix(3))) }
        let hasKinds = page.families.contains { $0.listens > 0 }
        return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 36, alignment: .top), count: min(columns, hasKinds ? 3 : 2)), alignment: .leading, spacing: 36) {
            Chart(label: "By the hour", all: hours) { app.library.write($0, "time", in: history) }
            Chart(label: "By the day", all: days) { app.library.write($0, "weekday", in: history) }
            if hasKinds { Kinds(families: page.families) }
        }
    }
}

private struct Hair: View {
    @Environment(\.palette) private var palette
    var body: some View { Rectangle().fill(palette.line).frame(height: 1) }
}

/// An album that is not in the library: there is no cover of it.
private struct OutsideCard: View {
    let one: PastPage.Record
    let under: String
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            palette.surface1.aspectRatio(1, contentMode: .fit)
                .overlay {
                    GeometryReader { room in
                        let size = clamp(16, 0.13 * room.size.width, 24)
                        Text(name(one.title)).type(.display, size, line: 0.95 * size).textCase(.uppercase).foregroundStyle(palette.inkMuted).padding(0.08 * room.size.width).frame(width: room.size.width, height: room.size.height, alignment: .bottomLeading)
                    }
                }
                .edged(.key, palette.line)
                .clipped()
            Text(name(one.title)).type(.sansMedium, 14, line: 20).padding(.top, 4)
            Text(one.artist ?? "").small().foregroundStyle(palette.inkMuted)
            Text(under).type(.mono, 11, line: 16).foregroundStyle(palette.inkFaint)
        }
        .lineLimit(1)
        .frame(maxWidth: .infinity, alignment: .leading)
        .help("Not in your library")
        .accessibilityElement(children: .combine)
    }
}

/// A song in a list of the past: `mark` in front, its cover, its names, `more` behind it. One that is not in the library
/// can't be pressed, and says so.
private struct PastRow: View {
    let app: AppModel
    let song: PastSong
    /// Its place in the list around it.
    let nth: Int
    let mark: String
    var markWide = 34.0
    var more: String?
    /// How much of the row the line under it is.
    var share = 0.0
    /// Around what was looked for.
    var isAround = false
    let play: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.shelf) private var shelf

    private var one: Handful.One? { song.id == nil ? nil : shelf.map { .init(shelf: $0.id, at: nth) } }

    var body: some View {
        let isPicked = app.library.handful.has(one)
        let row = row(isPicked).background { if isPicked { PickedGround(round: .key) } }
        if song.id != nil { row.inHandful(app, nth) } else { row.besideHandful(app, "\(nth)") { song.missing.map { app.library.line.up ? app.library.wants($0, source: "stats") : [] } ?? [] } }
    }

    private func row(_ isPicked: Bool) -> some View {
        let library = app.library, title = name(song.title, or: "No title"), isPlaying = song.id != nil && app.player.song?.id == song.id, isHere = song.id.map(library.saved.contains) ?? false, away = song.id != nil && !library.line.up && !isHere
        return HStack(spacing: 12) {
            Text(mark).data().foregroundStyle(isPlaying ? palette.signal : palette.inkFaint).fixedSize().frame(width: markWide, alignment: .trailing)
            Group { if let album = song.album_id { Sleeve(app: app, cover: album, of: album) } else { Color.clear.edged(.small, palette.line) } }.overlay { if isPicked { SignView(name: "here", size: 18).foregroundStyle(Color(0xf6f6f4)).frame(maxWidth: .infinity, maxHeight: .infinity).background(Color(0x050505, 0.66)).rounded(.small) } }.frame(width: 40, height: 40)
            VStack(alignment: .leading, spacing: 0) {
                (Text(title).font((isPlaying ? Face.sansSemi : .sans).font(14)) + (isHere ? Text(" ↓").font(Face.mono.font(14)).foregroundStyle(palette.inkMuted) : Text("")))
                    .foregroundStyle(song.id == nil ? palette.inkMuted : away ? palette.inkFaint : palette.ink).frame(height: 20)
                Text(song.artist ?? "").small().foregroundStyle(palette.inkMuted)
            }
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
            if let id = song.id {
                Group {
                    BoxKey(sign: "playNext", words: "Next · \(title)") { Task { await library.lineUp(id, next: true) } }
                    BoxKey(sign: "playLast", words: "Add to queue · \(title)") { Task { await library.lineUp(id, next: false) } }
                }
                .opacity(hovered.orTouch ? 1 : 0)
            }
            // As a top song of an artist that is not here. It stays while nobody points at the row: it says whether it is wanted.
            if let one = song.missing, library.line.up { WantKey(app: app, one: one, source: "stats", isBare: true).padding(.vertical, -2) }
            if let more { Text(more).data().foregroundStyle(palette.inkMuted).fixedSize() }
        }
        .padding(8)
        .frame(height: 56)
        .background(hovered && song.id != nil && !isPicked ? palette.surface2 : .clear, in: KeyShape(round: Refresh.now(0, 6)))
        .padding(.bottom, 1)
        .overlay(alignment: .bottomLeading) {
            Hair()
            if share > 0 { GeometryReader { Rectangle().fill(palette.inkMuted).frame(width: share * $0.size.width) }.frame(height: 1) }
        }
        .opacity(isAround ? 0.5 : 1)
        .contentShape(.rect)
        .onTapGesture { if song.id != nil, !library.handful.takes(one, heldKeys) { away ? library.say("This song needs a connection.") : play() } }
        .onHover { hovered = $0 }
        .hand(song.id != nil)
        .help(song.id == nil ? "Not in your library" : "")
        .accessibilityElement(children: song.missing == nil ? .combine : .contain)
        .accessibilityAddTraits(song.id == nil ? [] : isPlaying ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { if song.id != nil, !library.handful.takes(one, []) { play() } }
        .accessibilityValue(isPicked ? "Picked" : "")
    }
}

// MARK: Charts

/// How many there were in each of these, as columns. A column pressed is asked for too.
private struct Chart: View {
    struct Column { var many: Int; var typed: String; var name: String; var said: String; var mark: String }
    let label: String
    let all: [Column]
    let write: (String) -> Void
    @State private var on: Int?
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let most = max(1, all.map(\.many).max() ?? 1), total = max(1, all.reduce(0) { $0 + $1.many }), top = all.first { $0.many == most }
        func part(_ one: Column) -> String { "\(Int((Double(one.many) / Double(total) * 100).rounded()))%" }
        return VStack(alignment: .leading, spacing: 14) {
            ChartHead(label: label) { Text(on.map { "\(all[$0].name) // \(grouped(all[$0].many)) // \(part(all[$0]))" } ?? top.map { "Most \($0.said)" } ?? "").data().foregroundStyle(palette.inkMuted) }
            HStack(alignment: .bottom, spacing: 0) {
                ForEach(all.indices, id: \.self) { at in
                    Button { write(all[at].typed) } label: {
                        VStack(alignment: .leading, spacing: 6) {
                            Rectangle().fill(on == at ? palette.ink : palette.inkMuted).frame(height: max(1, 150 * Double(all[at].many) / Double(most))).frame(height: 150, alignment: .bottom)
                            Text(all[at].mark).type(.mono, 11, line: 14).foregroundStyle(palette.inkFaint).fixedSize().frame(width: 0, height: 14, alignment: .leading)
                        }
                        .padding(.horizontal, 1)
                        .frame(maxWidth: .infinity)
                        .contentShape(.rect)
                    }
                    .buttonStyle(Plain())
                    .onHover { if $0 { on = at } else if on == at { on = nil } }
                    .hand()
                    .accessibilityLabel("\(all[at].name): \(many(all[at].many, "listen", "listens")), \(part(all[at]))")
                }
            }
            .frame(height: 170)
            .animation(calm ? nil : .easeOut(duration: 0.16), value: on)
        }
    }
}

private struct ChartHead<More: View>: View {
    let label: String
    @ViewBuilder let more: More
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label).type(.display, 26, line: 26).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).accessibilityAddTraits(.isHeader)
            more.lineLimit(1).frame(height: 16)
        }
        .padding(.bottom, 11)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .bottom) { Hair() }
    }
}

/// What it sounds like: how much of it was of each kind, beside how much of the library is.
private struct Kinds: View {
    let families: [PastPage.Family]
    @Environment(\.palette) private var palette

    var body: some View {
        let heard = Double(max(1, families.reduce(0) { $0 + $1.listens }))
        let all = families.map { (name: $0.name, part: Double($0.listens) / heard, own: $0.own) }.filter { $0.part >= 0.005 || $0.own >= 0.005 }.sorted { $0.part > $1.part }
        let most = max(0.01, all.map { max($0.part, $0.own) }.max() ?? 0)
        func percent(_ part: Double) -> String { part > 0 && part < 0.005 ? "<1%" : "\(Int((part * 100).rounded()))%" }
        return VStack(alignment: .leading, spacing: 14) {
            ChartHead(label: "What it sounds like") {
                HStack(spacing: 6) {
                    Rectangle().fill(palette.inkMuted).frame(width: 14, height: 8)
                    Text("of what you played")
                    Rectangle().fill(palette.ink).frame(width: 2, height: 14).padding(.leading, 12)
                    Text("of what you own")
                }
                .small().foregroundStyle(palette.inkMuted)
            }
            VStack(spacing: 2) {
                ForEach(all, id: \.name) { one in
                    HStack(spacing: 8) {
                        Text(one.name).small().foregroundStyle(palette.inkMuted).lineLimit(1).frame(width: 116, alignment: .leading)
                        GeometryReader { room in
                            Rectangle().fill(palette.inkMuted).frame(width: room.size.width * one.part / most)
                            Rectangle().fill(palette.ink).frame(width: 2, height: 14).offset(x: room.size.width * one.own / most - 1, y: -3)
                        }
                        .frame(height: 8)
                        Text(percent(one.part)).data().foregroundStyle(palette.ink).frame(width: 36, alignment: .trailing)
                        Text(percent(one.own)).data().foregroundStyle(palette.inkFaint).frame(width: 36, alignment: .trailing)
                    }
                    .frame(height: 22)
                    .help("\(one.name): \(percent(one.part)) of what you played, \(percent(one.own)) of what you own")
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("\(one.name): \(percent(one.part)) of what you played, \(percent(one.own)) of what you own")
                }
            }
        }
    }
}

// MARK: Day by day

/// Every session, newest first, under its day. More are asked for as the end comes near.
private struct DayByDay: View {
    let app: AppModel
    let history: History
    @Environment(\.cards) private var cards

    private struct Line: Identifiable {
        enum Kind { case day(String), session(PastPage.Session) }
        let id: String, kind: Kind
    }

    private var lines: [Line] {
        var all: [Line] = [], day = ""
        for one in history.sessions {
            if one.day != day { all.append(.init(id: "d \(one.at)", kind: .day(one.day))) }
            day = one.day
            all.append(.init(id: "s \(one.at)", kind: .session(one)))
        }
        return all
    }

    var body: some View {
        let lines = lines, size = clamp(30, 0.04 * cards.room, 44)
        LazyVStack(alignment: .leading, spacing: 0) {
            ForEach(lines) { line in
                switch line.kind {
                case .day(let day): Text(day).type(.display, size, line: size).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).padding(.top, line.id == lines.first?.id ? 0 : 32).padding(.bottom, 16).accessibilityAddTraits(.isHeader)
                case .session(let one): SessionView(app: app, session: one)
                }
            }
            if history.hasMore {
                Text(history.why.isEmpty ? "More of it comes as you go down." : history.why).small().padding(.vertical, 16)
                    .id(history.sessions.count).onAppear { Task { await app.library.more(history) } }
            }
        }
    }
}

/// One session: when it was, a key that plays it again, and its songs in the order they were heard.
private struct SessionView: View {
    let app: AppModel
    let session: PastPage.Session
    private static let most = 8
    @State private var isWhole = false
    @State private var high = 0.0
    @State private var hovered = false
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    /// The places of the songs on show.
    private var some: [Int] {
        let all = Array(session.songs.indices), found = session.found < session.listens ? all.filter { session.songs[$0].hit == true } : all
        // One or two more are as well shown as folded away.
        if isWhole || (all.count <= found.count + 2 && all.count <= Self.most + 2) { return all }
        return found.count > Self.most + 2 ? Array(found.prefix(Self.most)) : found
    }

    var body: some View {
        let isNarrow = cards.room <= 700
        Group {
            if isNarrow { VStack(alignment: .leading, spacing: 0) { when.padding(.bottom, 8); list(62) } } else {
                HStack(alignment: .top, spacing: 24) {
                    // It stays in sight for as long as its songs are.
                    let far = max(0, high - 52)
                    when.frame(width: 232).visualEffect { one, room in one.offset(y: clamp(0, -room.frame(in: .scrollView).minY, far)) }
                    list(70).onGeometryChange(for: Double.self) { $0.size.height } action: { high = $0 }
                }
            }
        }
        .padding(.top, 1)
        .padding(.bottom, 24)
        .overlay(alignment: .top) { Hair() }
    }

    private var when: some View {
        HStack(alignment: .top, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Text(session.time).type(.sansMedium, 14, line: 20)
                Text(session.found < session.listens ? "\(grouped(session.found)) of \(many(session.listens, "song", "songs"))" : "\(many(session.listens, "song", "songs")) // \(longClock(session.seconds))").data().foregroundStyle(palette.inkFaint)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if session.songs.contains(where: { $0.id != nil }) { SignKey(sign: "play", words: "Play this session · \(session.name)", rests: palette.ink, rim: palette.lineStrong) { play(0) } }
        }
        .padding(.top, 12)
    }

    private func play(_ nth: Int) { Task { await app.library.play(session, from: nth) } }

    private func list(_ wide: Double) -> some View {
        let some = some
        return VStack(alignment: .leading, spacing: 0) {
            ForEach(some, id: \.self) { nth in
                PastRow(app: app, song: session.songs[nth], nth: nth, mark: session.songs[nth].time ?? "", markWide: wide, isAround: session.found < session.listens && session.songs[nth].hit != true) { play(nth) }
            }
            if some.count < session.songs.count { BracketKey(words: "All \(session.songs.count) songs") { isWhole = true }.padding(.top, 12) }
        }
        .handful(app, "\(session.at)", past: some.map { (at: $0, song: session.songs[$0]) }, play: play)
    }
}
