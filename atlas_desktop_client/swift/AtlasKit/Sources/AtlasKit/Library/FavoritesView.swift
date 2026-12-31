import SwiftUI

struct FavoritesPage: Decodable, Sendable {
    var songs: [Song]
    var seconds: Double?
    var albums: [Album]
    var artists: [Artist]

    var isEmpty: Bool { songs.isEmpty && albums.isEmpty && artists.isEmpty }
    static let from = Lineup.From(kind: "favorites", name: "Favorites")

    var facts: String { [plural(songs.count, "song", "songs"), seconds.flatMap { $0 > 0 ? longClock($0) : nil }, "every song you love"].compactMap(\.self).joined(separator: " // ") }

    /// The covers that the band's colours are taken from.
    var lights: [String] {
        var all: [String] = []
        for case let cover? in songs.map(\.cover) where !cover.isEmpty && !all.contains(cover) { all.append(cover) }
        return Array(all.prefix(8))
    }
}

/// Favorites: every song that is loved in one wide band, and under it the albums and the artists (`docs/swift/screens.md`,
/// section 12).
struct FavoritesView: View {
    let app: AppModel
    let page: OpenPage
    let told: FavoritesPage
    @Environment(\.cards) private var cards

    var body: some View {
        // In the new look the key is in it, and its menu hangs over what stands under it.
        if !told.songs.isEmpty { LovedSongs(app: app, page: page, told: told).zIndex(Refresh.now(0, 6)) }
        if !told.albums.isEmpty || !told.artists.isEmpty {
            // In a narrow place one under the other.
            let isNarrow = cards.room <= 680, sides = isNarrow ? AnyLayout(VStackLayout(alignment: .leading, spacing: 24)) : AnyLayout(HStackLayout(alignment: .top, spacing: 36))
            sides {
                column("Albums", told.albums.count, "None yet. An album has a heart on its page.") {
                    LazyVGrid(columns: cards.columns(cards.half, in: cards.halfRoom), alignment: .leading, spacing: 20) { ForEach(told.albums) { AlbumCard(app: app, album: $0) } }
                        .environment(\.coverRound, .box).environment(\.coversGive, true)
                }
                column("Artists", told.artists.count, "None yet. An artist has a heart on their page.") {
                    LazyVStack(spacing: Refresh.now(14, 16)) { ForEach(told.artists) { LovedArtist(app: app, page: page, artist: $0) } }
                }
            }
            .padding(.top, Refresh.now(16, 12))
        }
    }

    private func column(_ label: String, _ count: Int, _ none: String, @ViewBuilder _ all: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            KindHead(label: label, count: count)
            if count > 0 { all() } else { Text(none).small().foregroundStyle(Palette().inkMuted) }
        }
        .frame(width: cards.halfRoom, alignment: .leading)
    }
}

/// Every song that is loved, one under the other, as a playlist has them.
struct LovedList: View {
    let app: AppModel
    let told: FavoritesPage
    @State private var tint: Color?
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, songs = told.songs, size = Refresh.now(clamp(44, 0.06 * window.width, 72), clamp(60, 0.12 * cards.room, 128))
        VStack(alignment: .leading, spacing: 16) {
            Text("Favorites").type(.display, size, line: 0.9 * size).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).accessibilityAddTraits(.isHeader)
            Text(told.facts).data().foregroundStyle(Palette.dressed.inkMuted)
            LovedKeys(app: app, songs: songs, tint: tint)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(Refresh.now(18, 24))
        .background { BoxLight(covers: app.covers, of: told.lights, tint: $tint).inBox() }
        .edged(.player, Palette.dressed.line)
        .environment(\.palette, .dressed)
        .clipped()
        LazyVStack(spacing: 0) {
            Rectangle().fill(palette.line).frame(height: 1)
            ForEach(Array(songs.enumerated()), id: \.element.id) { at, song in
                SongRow(app: app, song: song, nth: at, who: who(song)) { library.play(songs, at: at, from: FavoritesPage.from) }
            }
        }
        .handful(app, songs) { library.play(songs, at: $0, from: FavoritesPage.from) }
    }
}

private struct LovedKeys: View {
    let app: AppModel
    let songs: [Song]
    let tint: Color?
    @Environment(\.cards) private var cards

    /// Smaller in a narrow place, but not where a finger presses it.
    private var large: Double {
        #if os(macOS)
        Refresh.isOn && cards.room <= 760 ? 48 : 62
        #else
        62
        #endif
    }

    var body: some View {
        HStack(spacing: 12) {
            PageKey(sign: "play", words: "Play · Favorites", tint: tint, main: true, large: large) { app.library.play(songs, at: 0, from: FavoritesPage.from) }
            PageKey(sign: "shuffle", words: "Shuffle · Favorites") { app.library.shuffle(songs, from: FavoritesPage.from) }
            PageKey(sign: "playLast", words: "Play Last · Favorites") { app.library.add(songs, next: false) }
        }
    }
}

/// What kind of things stands under it, and how many. In the new look a dotted line goes on from it to the end of the row.
struct KindHead: View {
    let label: String
    var count = 0
    /// In the place of the number.
    var words: String?

    var body: some View { if Refresh.isOn { HStack(spacing: 12) { told.layoutPriority(1); Dots() } } else { told } }

    private var told: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            PeopleHead(words: label, isSection: true)
            Text(words ?? "\(count)").data()
        }
    }
}

/// Every song that is loved, side by side, in the light of their covers. They are scrolled sideways, and the page is not.
private struct LovedSongs: View {
    let app: AppModel
    let page: OpenPage
    let told: FavoritesPage
    @State private var tint: Color?
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards

    var body: some View {
        let library = app.library, songs = told.songs, side = Refresh.now(clamp(18, 0.02 * window.width, 28), 24), below = Refresh.now(clamp(16, 0.016 * window.width, 22), 24)
        // In the new look it goes by the page, and not by the window.
        let size = Refresh.now(clamp(56, 0.08 * window.width, 128), clamp(60, 0.12 * cards.room, 128)), wide = Refresh.now(clamp(108, 0.094 * window.width, 148), clamp(108, 0.15 * cards.room, 164)), gap = Refresh.now(14.0, 16)
        let isNarrow = Refresh.now(window.isSmall, cards.room <= 760)
        VStack(alignment: .leading, spacing: Refresh.now(22, 24)) {
            (isNarrow ? AnyLayout(VStackLayout(alignment: .leading, spacing: Refresh.now(20, 16))) : AnyLayout(HStackLayout(alignment: .bottom, spacing: 16))) {
                VStack(alignment: .leading, spacing: 12) {
                    Text("Favorites").type(.display, size, line: 0.86 * size).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).padding(.leading, -0.02 * size).fixedSize().accessibilityAddTraits(.isHeader)
                    Text(told.facts).data().foregroundStyle(Palette.dressed.inkMuted)
                }
                if !isNarrow { Spacer(minLength: 0) }
                LovedKeys(app: app, songs: songs, tint: tint)
            }
            .padding(.trailing, side)
            #if os(iOS)
            // All of the band is one key there. The covers only show what is in it.
            LovedSong(app: app, song: songs[0], wide: wide) {}
                .hidden()
                .frame(maxWidth: .infinity, alignment: .leading)
                .overlay(alignment: .topLeading) { HStack(alignment: .top, spacing: gap) { ForEach(songs.prefix(10)) { LovedSong(app: app, song: $0, wide: wide) {} } }.fixedSize() }
                .allowsHitTesting(false)
                .accessibilityHidden(true)
                .clipped()
                .mask { HStack(spacing: 0) { Color.black; LinearGradient(colors: [.black, .clear], startPoint: .leading, endPoint: .trailing).frame(width: 90) } }
            #else
            ScrollView(.horizontal) {
                LazyHStack(alignment: .top, spacing: gap) {
                    ForEach(Array(songs.enumerated()), id: \.element.id) { at, song in
                        LovedSong(app: app, song: song, wide: wide) {
                            if !library.line.up, !library.saved.contains(song.id) { library.say("This song needs a connection.") } else { library.play(songs, at: at, from: FavoritesPage.from) }
                        }
                    }
                }
                .padding(.trailing, 72)
            }
            .refreshed { $0.scrollTargetBehavior(SnapsNear(step: wide + gap)) }
            .scrollIndicators(.never)
            .fixedSize(horizontal: false, vertical: true)
            .mask { HStack(spacing: 0) { Color.black; LinearGradient(colors: [.black, .clear], startPoint: .leading, endPoint: .trailing).frame(width: 90) } }
            #endif
        }
        .environment(\.coverRound, .box)
        .environment(\.coversGive, true)
        .padding(EdgeInsets(top: side + 1, leading: side + 1, bottom: below + 2, trailing: 1))
        .background { BoxLight(covers: app.covers, of: told.lights, tint: $tint).inBox() }
        .edged(.player, Palette.dressed.line)
        #if os(iOS)
        .overlay(alignment: .topTrailing) { SignView(name: "back", size: 16).rotationEffect(.degrees(180)).foregroundStyle(Palette.dressed.inkMuted).padding(Refresh.now(EdgeInsets(top: 18, leading: 18, bottom: 18, trailing: 18), EdgeInsets(top: 26, leading: 0, bottom: 0, trailing: 64))).allowsHitTesting(false) }
        .contentShape(.rect)
        .onTapGesture { library.go(.loved) }
        .accessibilityAction(named: "Open Favorites") { library.go(.loved) }
        #endif
        .environment(\.palette, .dressed)
        .clipped()
        // What the page shows is chosen in its corner: the line that says where one is would only say the title again.
        .refreshed {
            $0.overlay(alignment: .topTrailing) {
                WhereKey(app: app, page: page).environment(\.keyRound, .field).background(Color(0x050505, 0.62), in: .rect(cornerRadius: Refresh.round(.field), style: .continuous)).padding(16)
            }
        }
    }
}

/// A row that is pushed sideways comes to rest at the start of one of its things, where it would stop close to it.
struct SnapsNear: ScrollTargetBehavior {
    /// From the start of one to the start of the next.
    let step: Double

    func updateTarget(_ target: inout ScrollTarget, context: TargetContext) {
        let most = max(0, context.contentSize.width - context.containerSize.width), at = (target.rect.minX / step).rounded() * step
        if at <= most, abs(at - target.rect.minX) <= 0.3 * step { target.rect.origin.x = at }
    }
}

private struct LovedSong: View {
    let app: AppModel
    let song: Song
    let wide: Double
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let title = name(song.title, or: "No title")
        Button(action: press) {
            VStack(alignment: .leading, spacing: 4) {
                Sleeve(app: app, cover: song.cover, of: song.album_id)
                Text(title).underline(hovered).type(Refresh.now(.sansMedium, .sansSemi), Refresh.now(14, 15), line: 20).padding(.top, 4)
                Text(song.artist ?? "").small().foregroundStyle(palette.inkMuted).frame(minHeight: 16)
            }
            .lineLimit(1)
            .frame(width: wide, alignment: .leading)
            .contentShape(.rect)
        }
        .buttonStyle(CardStyle(hovered: hovered))
        .onHover { hovered = $0 }
        .hand()
        .help("Play \"\(title)\"")
        .accessibilityElement(children: .combine)
    }
}

/// An artist who is loved: a wide photo with the logo or the name on it. Without a photo, the colours of the covers. Both are
/// asked for once the row comes near.
private struct LovedArtist: View {
    let app: AppModel
    let page: OpenPage
    let artist: Artist
    @State private var still: CGImage?
    @State private var hovered = false
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards

    var body: some View {
        let dress = page.dressed[artist.id], wide = cards.halfRoom, high = clamp(132, 0.12 * window.width, 184)
        Button { app.library.go(.artist(artist.id)) } label: {
            ZStack(alignment: .bottomLeading) {
                Color(0x0e0e0e)
                if let dress, dress.look?.still == nil { BoxLight(covers: app.covers, of: dress.look?.lights(dress.albums) ?? Covers.forLight(dress.albums.map(\.cover))) }
                if let still { Fitted(picture: still, box: CGSize(width: wide, height: high), down: 0.26).transition(.opacity) }
                words(dress, wide)
                    // A shade as wide as they are, which fades out beside them. The rest of the photo stays as it is.
                    .background {
                        if dress?.look?.still != nil {
                            GeometryReader { room in
                                let whole = room.size.width + 318
                                LinearGradient(stops: [.init(color: Color(0x050505, 0xd1 / 255.0), location: 0), .init(color: Color(0x050505, 0xa8 / 255.0), location: (whole - 300) / whole), .init(color: Color(0x050505, 0), location: 1)], startPoint: .leading, endPoint: .trailing)
                                    .frame(width: whole, height: room.size.height + Refresh.now(214, 216)).offset(x: -18, y: -200)
                            }
                        }
                    }
                    .padding(.leading, Refresh.now(18, 16)).padding(.bottom, Refresh.now(14, 16))
            }
            .frame(width: wide, height: high, alignment: .bottomLeading)
            .clipped()
            .rounded(.box)
            .overlay { if hovered { KeyShape(round: Refresh.now(0, 16)).strokeBorder(Color(0xffffff, 0x7a / 255.0)) } }
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
        .accessibilityLabel(name(artist.name))
        .task(id: page.dressed[artist.id] == nil) { await app.library.dressLoved(artist, on: page) }
        .task(id: dress?.look?.still) {
            guard let path = dress?.look?.still?.path else { return still = nil }
            let picture = await app.covers.picture(path, most: 1600)
            if !Task.isCancelled { withAnimation(.easeOut(duration: 0.6)) { still = picture } }
        }
    }

    @ViewBuilder private func words(_ dress: OpenPage.Dressed?, _ wide: Double) -> some View {
        let releases = artist.albums.flatMap { $0 > 0 ? plural($0, "release", "releases") : nil }, who = name(artist.name)
        VStack(alignment: .leading, spacing: Refresh.now(10, 8)) {
            if let logo = dress?.logo, let part = dress?.look?.logo, let w = part.w, let h = part.h, w > 0, h > 0 {
                let shape = w / h, size = min(0.64 * wide, 72 * shape, 78 * shape.squareRoot())
                Image(decorative: logo, scale: 1).renderingMode(part.white == true ? .template : .original).resizable().interpolation(.high).foregroundStyle(.white).frame(width: size, height: size / shape)
                // Not every logo can be read as a name.
                Text([who, releases].compactMap(\.self).joined(separator: " // ")).data().foregroundStyle(Palette.dressed.inkMuted)
            } else {
                let face = dress?.face ?? .own, size = max(24, min(1.5 * wide / max(6, face.letters(who)), 52))
                Text(face.caps ? who.uppercased() : who).font(Font(face.make(size))).foregroundStyle(Color(0xf6f6f4)).frame(height: 0.95 * size)
                if let releases { Text(releases).data().foregroundStyle(Palette.dressed.inkMuted) }
            }
        }
        .lineLimit(1)
        .frame(maxWidth: wide - 36, alignment: .leading)
        .fixedSize(horizontal: true, vertical: true)
    }
}
