#if os(iOS)
import SwiftUI

/// An artist on the iPhone and the iPad: their picture over the whole width, the name, and three keys. Then the top songs, and
/// everything else in rows that are pushed sideways.
struct ArtistTouch: View {
    let app: AppModel
    let page: OpenPage
    let artist: ArtistPage
    @Environment(\.window) private var window
    @Environment(\.edges) private var edges
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    private var wide: Double { window.isSmall ? 150 : clamp(150, 0.2 * window.width, 196) }

    var body: some View {
        let kinds = artist.kinds(app.library.order).filter { !$0.albums.isEmpty }
        VStack(alignment: .leading, spacing: 32) {
            top
            if artist.albums.count > 1, let newest = artist.newest { Newest(app: app, album: newest) }
            if let top = page.top {
                if !top.all.isEmpty { TopPart(app: app, page: page, artist: artist, top: top) }
            } else if TopSongs.room(for: artist) > 0 {
                TopRoom(rows: TopSongs.room(for: artist))
            }
            ForEach(Array(kinds.enumerated()), id: \.offset) { at, kind in
                VStack(alignment: .leading, spacing: 14) {
                    TouchHead(words: kind.label.isEmpty ? "Releases" : kind.label, count: kind.albums.count) { if at == 0, artist.albums.count > 1 { OrderKey(library: app.library) } }
                    PushedRow(isLong: true) { ForEach(kind.albums) { AlbumCard(app: app, album: $0, withArtist: false).frame(width: wide) } }.id(app.library.order)
                }
            }
            if !page.clips.isEmpty { ClipsRow(app: app, clips: page.clips).transition(.opacity) }
            AboutPart(page: page, artist: artist)
            if !page.connected.isEmpty { ConnectedPart(app: app, artist: artist, all: page.connected, card: wide).transition(.opacity) }
            MissingOf(app: app, artist: artist, page: page).padding(.top, -16)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .task(id: app.library.line.up) { if page.top == nil, app.library.line.up { await app.library.bringTop(artist, on: page) } }
    }

    private var top: some View {
        let logo = page.look?.logo.flatMap { part in page.logo.map { (picture: $0, part: part) } }, small = window.isSmall
        // So high that the keys stand where the picture has faded.
        let high = page.hasStage ? ArtistStage.high(window) - (small ? edges.top + 82 : 96) : small ? 176 : 200
        return VStack(spacing: 10) {
            ArtistName(name: name(artist.name), face: page.face, logo: logo, overStage: false, width: small ? cards.room : min(cards.room, 600), high: window.height, isCentred: true)
            Text(artist.facts(withHours: !small)).data().foregroundStyle(Color(0xc9c8c2)).multilineTextAlignment(.center)
            if !artist.albums.isEmpty { keys.padding(.top, 10) }
        }
        .frame(maxWidth: .infinity, minHeight: max(176, high), alignment: .bottom)
        .overlay(alignment: .topTrailing) { if !small { ArtistMore(app: app, page: page, artist: artist) } }
    }

    private var keys: some View {
        let library = app.library, isLoved = library.isLoved(artist.id, artist.loved), who = name(artist.name)
        return HStack(spacing: 18) {
            if library.line.up { PageKey(sign: isLoved ? "loved" : "love", words: isLoved ? "Loved. Press to take it back" : "Love this artist") { library.love(artist: artist.id, artist.loved) } }
            PageKey(sign: "play", words: "Play · \(who)", can: !page.asksMore, tint: app.tint, main: true) { library.play(artist, .play) }
            PageKey(sign: "shuffle", words: "Shuffle · \(who)", can: !page.asksMore) { library.play(artist, .shuffle) }
        }
    }
}

/// What else can be done with an artist, behind three dots.
struct ArtistMore: View {
    let app: AppModel
    let page: OpenPage
    let artist: ArtistPage
    @Environment(\.palette) private var palette

    var body: some View {
        let who = name(artist.name), wanted = app.downloads.told?.want(.artist, artist.id) != nil
        Menu {
            Button { app.library.play(artist, .last) } label: { PopoutRow("playLast", "Play last") }.disabled(page.asksMore || artist.albums.isEmpty)
            if app.downloads.told != nil, app.library.line.up || wanted {
                Button { app.downloads.press(.artist, artist.id, who) } label: { PopoutRow(wanted ? app.downloads.key(.artist, artist.id).sign : "download", wanted ? "Take off this device" : "Download") }
            }
            Button { app.picks.toggle(page) } label: { PopoutRow("look", "Change the look") }
        } label: {
            SignView(name: "dots", size: 14).foregroundStyle(palette.ink).frame(width: 40, height: 40)
                .background(Color(0x050505, 0x66 / 255.0), in: .rect(cornerRadius: 3))
                .overlay { RoundedRectangle(cornerRadius: 3).strokeBorder(Color(0xffffff, 0x40 / 255.0)) }
                .contentShape(.rect)
        }
        .menuOrder(.fixed)
        .accessibilityLabel("More for \(who)")
    }
}

/// The heading of a part, how many there are, and what stands at its end.
private struct TouchHead<End: View>: View {
    let words: String
    var count: Int?
    @ViewBuilder let end: End
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            let size = clamp(24, 0.02 * window.width, 36)
            Text(words).type(.display, size, line: size, tracking: 0.012).textCase(.uppercase).accessibilityAddTraits(.isHeader)
            if let count { Text("\(count)").data().foregroundStyle(palette.inkMuted) }
            Spacer(minLength: 0)
            end
        }
    }
}

/// A row that goes on past the edge of the screen.
struct PushedRow<Content: View>: View {
    /// There can be many: only those near are drawn.
    var isLong = false
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView(.horizontal) {
            Group { if isLong { LazyHStack(alignment: .top, spacing: 12) { content } } else { HStack(alignment: .top, spacing: 12) { content } } }.padding(.trailing, 16)
        }
        .scrollIndicators(.never)
        .fixedSize(horizontal: false, vertical: true)
        .padding(.trailing, -16)
    }
}

private struct OrderKey: View {
    @Bindable var library: LibraryModel
    @Environment(\.palette) private var palette

    var body: some View {
        Menu {
            Picker("Order", selection: $library.order) { ForEach(ArtistPage.Order.allCases, id: \.self) { Text($0.words).tag($0) } }
        } label: {
            Text("\(library.order.words) ⌄").type(.sansSemi, 12, line: 28).foregroundStyle(palette.inkMuted).contentShape(.rect)
        }
        .accessibilityLabel("Order: \(library.order.words)")
    }
}

private struct Newest: View {
    let app: AppModel
    let album: Album
    @Environment(\.palette) private var palette

    var body: some View {
        Button { app.library.go(.album(album.id)) } label: {
            HStack(spacing: 14) {
                Sleeve(app: app, cover: album.cover, of: album.id).frame(width: 72, height: 72)
                VStack(alignment: .leading, spacing: 3) {
                    Text(["Newest", album.year.map(String.init)].compactMap(\.self).joined(separator: " // ")).label().foregroundStyle(palette.inkMuted)
                    Text(name(album.name)).type(.sansSemi, 15, line: 22).foregroundStyle(palette.ink)
                    if let songs = album.songs, songs > 0 { Text(plural(songs, "song", "songs")).small().foregroundStyle(palette.inkMuted) }
                }
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(10)
            .background(Color(0x050505, 0x66 / 255.0))
            .overlay { Rectangle().strokeBorder(palette.lineStrong) }
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .accessibilityElement(children: .combine)
    }
}

private struct TopPart: View {
    let app: AppModel
    let page: OpenPage
    let artist: ArtistPage
    let top: TopSongs
    @State private var asks = false
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, songs = top.all.compactMap(\.song), from = Lineup.From(kind: "artist", id: artist.id, name: artist.name, cover: songs.first?.cover)
        VStack(alignment: .leading, spacing: 6) {
            TouchHead(words: top.areKnownBest ? "Top songs" : "Most played") {
                if top.hasMore, library.line.up {
                    Button {
                        asks = true
                        Task { await library.moreTop(artist, on: page); asks = false }
                    } label: { Text(asks ? "Getting more" : "More").type(.sansSemi, 12, line: 28).foregroundStyle(palette.inkMuted).padding(.leading, 24).contentShape(.rect) }
                        .buttonStyle(Plain()).disabled(asks)
                }
            }
            LazyVStack(spacing: 0) {
                ForEach(Array(top.all.enumerated()), id: \.element.id) { at, one in
                    HStack(spacing: 12) {
                        Text("\(at + 1)").data().foregroundStyle(palette.inkMuted).frame(width: at < 9 ? 9 : 16, alignment: .leading).accessibilityHidden(true)
                        switch one {
                        case .here(let song): SongRow(app: app, song: song, who: song.album ?? "") { library.play(songs, at: songs.firstIndex(of: song) ?? 0, from: from) }
                        case .missing(let release): MissingSong(app: app, one: release)
                        }
                    }
                }
            }
        }
    }
}

/// The room the top songs take, until they are there: what is under them stays where it is.
private struct TopRoom: View {
    let rows: Int
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            TouchHead(words: "Top songs") {}
            Color.clear.frame(height: CGFloat(rows) * 57)
        }
        .hidden()
    }
}

/// A top song that is not in the library: grey, with the bookmark that puts it on the wishlist.
private struct MissingSong: View {
    let app: AppModel
    let one: Release
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 12) {
            WishSleeve(app: app, id: nil, album: nil, title: name(one.title), isSmall: true).frame(width: 44, height: 44).opacity(0.5).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(name(one.title, or: "No title")).type(.sans, 15, line: 20).foregroundStyle(palette.inkMuted)
                Text(app.library.place(of: one) == nil ? "Not in your library" : "On your wishlist").small().foregroundStyle(palette.inkFaint)
            }
            .lineLimit(1)
            .opacity(0.62)
            .frame(maxWidth: .infinity, alignment: .leading)
            if app.library.line.up { WantKey(app: app, one: one, source: "top-songs", isBare: true).padding(.trailing, -10) }
        }
        .padding(.vertical, 6)
        .frame(minHeight: 56)
        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) }
        .padding(.bottom, 1)
        .accessibilityElement(children: .contain)
    }
}

/// Where they are from, since when, what they play, and what there is to read.
private struct AboutPart: View {
    let page: OpenPage
    let artist: ArtistPage
    @Environment(\.palette) private var palette

    var body: some View {
        let facts = page.story?.facts, hasStory = page.story?.told.isEmpty == false
        let rows = [("From", facts?.from ?? ""), (facts?.group == true ? "Since" : "Born", facts?.begins ?? ""), ("Genre", artist.genre ?? "")].filter { !$0.1.isEmpty }
        if hasStory || !rows.isEmpty {
            VStack(alignment: .leading, spacing: 14) {
                TouchHead(words: "About") {}
                VStack(alignment: .leading, spacing: 14) {
                    if !rows.isEmpty {
                        Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: 16, verticalSpacing: 4) {
                            ForEach(rows, id: \.0) { row in GridRow { Text(row.0).label().foregroundStyle(palette.inkMuted); Text(row.1).data().foregroundStyle(palette.ink) } }
                        }
                    }
                    if let story = page.story, hasStory { StoryView(story: story, about: name(artist.name), page: page, ink: Color(0xeeeeec)) }
                }
                .padding(14)
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay { Rectangle().strokeBorder(palette.lineStrong) }
            }
            .transition(.opacity)
        }
    }
}
#endif
