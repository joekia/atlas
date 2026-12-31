import SwiftUI

/// Explore: the mix of the day, and a few albums picked for the day, played last, added last and played most.
struct ExploreView: View {
    let app: AppModel
    let page: OpenPage
    let told: ExplorePage
    @Environment(\.palette) private var palette

    var body: some View {
        MixHead(app: app, page: page, told: told, isWhole: false)
        if app.library.line.up { VibeBand(app: app) }
        if !page.thisDayIsLast { ThisDayCard(app: app, page: page) }
        ForEach([ExplorePage.Row(label: "Picked for today", albums: told.albums)] + told.rows, id: \.label) { row in
            if !row.albums.isEmpty {
                Text(row.label).label().foregroundStyle(palette.inkFaint).padding(.top, 16).accessibilityAddTraits(.isHeader)
                AlbumsRow(app: app, albums: row.albums)
            }
            if row.label == "Picked for today", let pair = page.pair { ChainBand(app: app, pair: pair).transition(.opacity) }
        }
        if page.thisDayIsLast { ThisDayCard(app: app, page: page) }
    }
}

/// The mix's own page, with its songs.
struct MixView: View {
    let app: AppModel
    let page: OpenPage
    let told: ExplorePage
    @Environment(\.palette) private var palette

    var body: some View {
        MixHead(app: app, page: page, told: told, isWhole: true)
        LazyVStack(spacing: 0) {
            Rectangle().fill(palette.line).frame(height: 1)
            ForEach(Array(told.mix.enumerated()), id: \.offset) { at, song in
                SongRow(app: app, song: song, nth: at, look: .numbered, number: String(at + 1), who: who(song)) { app.library.play(told.mix, at: at, from: told.from) }
            }
        }
        .handful(app, told.mix) { app.library.play(told.mix, at: $0, from: told.from) }
    }
}

/// One row of albums, as many as fit.
struct AlbumsRow: View {
    let app: AppModel
    let albums: [Album]
    @Environment(\.cards) private var cards
    var body: some View { HStack(alignment: .top, spacing: Cards.gap) { ForEach(albums.prefix(cards.many(cards.card))) { AlbumCard(app: app, album: $0).frame(width: cards.card) } } }
}

/// The mix's covers, its name and its keys. Elsewhere than on its own page its name and its covers open that.
private struct MixHead: View {
    let app: AppModel
    let page: OpenPage
    let told: ExplorePage
    let isWhole: Bool
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.cards) private var cards
    @Environment(\.window) private var window
    /// On a small screen its own page has it as wide as there is room.
    private var side: Double { window.isSmall ? min(isWhole ? 360 : 260, cards.room) : 240 }

    var body: some View {
        let library = app.library, songs = told.mix, opens = !isWhole && !songs.isEmpty
        Beside(gap: 16) {
            if opens { Button { library.go(.mix) } label: { covers }.buttonStyle(Plain()).hand().help("Open the daily mix").accessibilityLabel("Open the daily mix") } else { covers }
            VStack(alignment: .leading, spacing: 8) {
                Text(told.date).label().foregroundStyle(palette.inkFaint)
                Button { library.go(.mix) } label: {
                    Text("Daily mix").type(.display, 40, line: 40).textCase(.uppercase)
                        .overlay(alignment: .bottom) { if hovered, opens { Rectangle().frame(height: 2).offset(y: 1) } }
                }
                .buttonStyle(Plain())
                .disabled(!opens)
                .onHover { hovered = $0 }
                .hand(opens)
                .accessibilityAddTraits(.isHeader)
                if songs.isEmpty { Text("There are no songs to make a mix from yet.").bodyText() } else {
                    Text("\(plural(songs.count, "song", "songs")) // \(longClock(songs.reduce(0) { $0 + ($1.seconds ?? 0) }))").data()
                    if !isWhole { Text(told.artists).small().foregroundStyle(palette.inkMuted) }
                    HStack(spacing: 8) {
                        ListenKeys(app: app, songs: songs, from: told.from, words: "Play · Daily mix")
                        if library.line.up {
                            HeadKey(sign: "again", words: "Get a new one", can: !page.asksMore) { library.anotherMix() }.padding(.leading, 12)
                            HeadKey(sign: "listAdd", words: "Keep as playlist") { library.addToPlaylist(songs) }
                        }
                    }
                    .padding(.top, 8)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.bottom, 16)
    }

    private var covers: some View { DayCover(app: app, dial: told.dial).frame(width: side).contentShape(.rect) }
}

/// One of the keys under the name of an album, a mix or a playlist.
struct HeadKey: View {
    let sign: String, words: String
    var main = false
    var can = true
    var isOn = false
    /// It takes something away.
    var isRed = false
    /// The ground of the main one, where a cover gives it a colour.
    var tint: Color?
    let press: () -> Void
    @Environment(\.palette) private var palette
    var body: some View {
        if isRed { RedKey(sign: sign, words: words, can: can, size: 39, press: press) } else {
            SignKey(sign: sign, words: words, can: can, main: main, size: CGSize(width: 39, height: 39), icon: 14, rests: palette.ink, rim: Color(0xffffff, (isOn ? 0x80 : 0x36) / 255.0), ground: main ? tint : nil, floor: isOn ? Color(0xffffff, 0x14 / 255.0) : .clear, press: press)
        }
    }
}

struct ExplorePage: Decodable, Sendable {
    struct Row: Decodable, Sendable { var label: String; var albums: [Album] }
    var day: String
    var mix: [Song]
    var albums: [Album]
    var rows: [Row]
    /// The albums its cover has for dots. A page that was kept from before there were any has none.
    var dots: [Dot]?
    struct Dot: Decodable, Equatable, Sendable { var cover: String?; var album: String? }

    var dial: DayDial {
        var albums: Set<String> = []
        let own = dots ?? Array(mix.filter { $0.cover?.isEmpty == false && albums.insert($0.album_id ?? $0.cover!).inserted }.prefix(11)).map { Dot(cover: $0.cover, album: $0.album_id) }
        let many = String(format: "%02d", own.count)
        return DayDial(title: "Daily mix", day: day, dots: own.enumerated().map { .init(cover: $1.cover, words: String(format: "%02d", $0 + 1) + " / " + many) })
    }

    /// Where its songs come from, for the queue to say.
    var from: Lineup.From { .init(kind: "mix", name: "Daily mix", cover: mix.first?.cover) }

    /// "Wednesday, December 16". In English, as the rest is.
    var date: String {
        let read = DateFormatter()
        (read.locale, read.timeZone, read.dateFormat) = (Locale(identifier: "en_US_POSIX"), .current, "yyyy-MM-dd")
        guard let date = read.date(from: day) else { return day }
        read.dateFormat = "EEEE, MMMM d"
        return read.string(from: date)
    }

    /// Today as "2026-12-16", where the person is.
    static func today(_ now: Date = .now) -> String {
        let write = DateFormatter()
        (write.locale, write.timeZone, write.dateFormat) = (Locale(identifier: "en_US_POSIX"), .current, "yyyy-MM-dd")
        return write.string(from: now)
    }

    var artists: String {
        var all: [String] = []
        for case let artist? in mix.map(\.artist) where !artist.isEmpty && !all.contains(artist) { all.append(artist) }
        return all.prefix(4).joined(separator: ", ") + (all.count > 4 ? " and more" : "")
    }
}
