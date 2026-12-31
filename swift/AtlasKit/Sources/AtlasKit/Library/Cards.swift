import SwiftUI

/// A page's cover: always a square, also while it loads and when there is none.
struct Sleeve: View {
    let app: AppModel
    let cover: String?
    var turn: String?
    /// The album it is of: then it moves when that album's cover does.
    var of: String?
    var body: some View {
        Color.clear.aspectRatio(1, contentMode: .fit).overlay { CoverView(covers: app.covers, path: Covers.path(cover, turn: turn)) }
            .overlay { if let of, cover?.isEmpty == false { MovingSmall(app: app, album: of) } }.cutAsPicture()
    }
}

/// The small line under a name: the facts that are switched on.
struct FactsLine: View {
    let kind: String
    let facts: [(name: String, words: String)]
    let shows: Set<String>
    @Environment(\.palette) private var palette

    var body: some View {
        let on = facts.filter { shows.contains("\(kind)-\($0.name)") && !$0.words.isEmpty }
        if on.isEmpty { Color.clear.frame(height: 0) } else {
            HStack(spacing: 12) { ForEach(Array(on.enumerated()), id: \.offset) { Text($1.words) } }
                .type(.mono, 11, line: 16).foregroundStyle(palette.inkFaint).lineLimit(1)
        }
    }
}

/// One album in a grid.
struct AlbumCard: View {
    let app: AppModel
    let album: Album
    var withArtist = true
    /// A last line.
    var under: String?
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.coverRound) private var round
    @Environment(\.isOnShelf) private var isOnShelf

    var body: some View {
        // In the new look the words of a large round cover stand a little in from its edge.
        let library = app.library, facts = album.facts ?? [:], isLarge = Refresh.isOn && round == .box, inset = isLarge ? 4.0 : 0
        Button { library.go(.album(album.id)) } label: {
            VStack(alignment: .leading, spacing: 4) {
                Sleeve(app: app, cover: album.cover, of: album.id).overlay(alignment: .bottomTrailing) { if app.downloads.has(album: album.id) { HereMark() } }
                ((library.shows.contains("album-loved") && library.isLoved(album.id, album.loved) ? Text("♥\u{a0}").foregroundStyle(palette.inkMuted) : Text("")) + Text(name(album.name)).underline(hovered && !isOnShelf)).type(isLarge ? .sansSemi : .sansMedium, isLarge && !isOnShelf ? 15 : 14, line: 20).padding(.horizontal, inset).padding(.top, 4)
                Text([withArtist ? album.artist : nil, album.year.map(String.init)].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · "))
                    .small().foregroundStyle(palette.inkMuted).frame(minHeight: 16).padding(.horizontal, inset)
                FactsLine(kind: "album", facts: [("genres", facts["genres"] ?? ""), ("songs", facts["songs"] ?? ""), ("plays", facts["plays"] ?? "")], shows: library.shows).frame(minHeight: 0)
                if let under { Text(under).type(.mono, 11, line: 16).foregroundStyle(palette.inkFaint) }
            }
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(.rect)
        }
        .buttonStyle(CardStyle(hovered: hovered))
        .onHover { hovered = $0 }
        .hand()
        .accessibilityElement(children: .combine)
    }
}

func name(_ told: String?, or: String = "No name") -> String { told.flatMap { $0.isEmpty ? nil : $0 } ?? or }

/// An artist with a photo, three to two, and the name under it.
struct ArtistCard: View {
    let app: AppModel
    let artist: Artist
    var letter = ""
    /// A cover for who has no photo, and a line in the place of the number of releases.
    var sleeve: String?, under: String?
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.isOnShelf) private var isOnShelf

    var body: some View {
        // Without a page of their own there is nothing to press.
        let isOutside = artist.id.isEmpty, inset = isOnShelf ? 4.0 : 0
        Button { app.library.go(.artist(artist.id)) } label: {
            VStack(alignment: .leading, spacing: 0) {
                PhotoView(app: app, photo: app.library.photos[artist.id] ?? sleeve.map { Photo(cover: $0) }, grows: hovered)
                    .cutAsPicture()
                    .overlay(alignment: .topLeading) {
                        if !letter.isEmpty { Text(letter).font(Face.display.font(18)).frame(height: 18).padding(EdgeInsets(top: 5, leading: 7, bottom: 5, trailing: 7)).frame(minWidth: 26).foregroundStyle(palette.ink).background(palette.ground).rounded(.key).padding(Refresh.now(0, 6)) }
                    }
                    .padding(.bottom, 9)
                Text(name(artist.name)).underline(hovered && !isOutside && !isOnShelf).type(.display, 22, line: 23.1, tracking: 0.01).textCase(.uppercase).foregroundStyle(isOutside ? palette.inkMuted : Color(0xf6f6f4)).frame(height: 23.1).padding(.horizontal, inset)
                if let under { Text(under).data().foregroundStyle(palette.inkFaint).padding(.top, 4).padding(.horizontal, inset) } else if let albums = artist.albums, albums > 0 { Text(plural(albums, "release", "releases")).data().foregroundStyle(palette.inkFaint).padding(.top, 4).padding(.horizontal, inset) }
            }
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(.rect)
        }
        .buttonStyle(CardStyle(hovered: hovered && !isOutside))
        .onHover { hovered = $0 }
        .hand(!isOutside)
        .disabled(isOutside)
        .accessibilityElement(children: .combine)
    }
}

/// A photo fills its box, and faces are in the upper part of one. A cover is never cut: it stands in the middle, on itself
/// out of focus.
struct PhotoView: View {
    let app: AppModel
    let photo: Photo?
    let grows: Bool
    var ratio = 1.5, sign = 44.0
    @State private var picture: (of: Photo, image: CGImage)?
    @State private var isNone = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        palette.surface2.aspectRatio(ratio, contentMode: .fit)
            .overlay { if isNone { SignView(name: "artists", size: sign).foregroundStyle(palette.inkFaint) } }
            .overlay {
                if let picture {
                    GeometryReader { room in
                        let image = Image(decorative: picture.image, scale: 1).resizable().interpolation(.high)
                        if picture.of.cover != nil {
                            image.scaledToFill().frame(width: room.size.width * 1.24, height: room.size.height * 1.24).blur(radius: 18, opaque: true).colorMultiply(Color(white: 0.55)).position(x: room.size.width / 2, y: room.size.height / 2)
                            image.scaledToFit().frame(width: room.size.width, height: room.size.height)
                        } else {
                            Fitted(picture: picture.image, box: room.size, down: 0.18)
                                .scaleEffect(grows && !calm ? 1.035 : 1)
                                .animation(calm ? nil : .timingCurve(0.2, 0.7, 0.2, 1, duration: 0.6), value: grows)
                        }
                    }
                    .id(picture.of)
                    .transition(.opacity)
                }
            }
            .clipped()
            .task(id: photo) {
                guard let photo, let path = photo.path else { return }
                if let here = app.covers.here(path) { return picture = (photo, here) }
                guard let image = await app.covers.picture(path), !Task.isCancelled else { return isNone = picture == nil }
                withAnimation(calm ? nil : .easeOut(duration: 0.45)) { (picture, isNone) = ((photo, image), false) }
            }
    }
}

/// One song in a list: its number or its cover, its title, who, its heart, what kind of file, how long, and keys that add it
/// to the queue. A press anywhere else plays it.
struct SongRow: View {
    enum Look { case list, numbered, album }
    let app: AppModel
    let song: Song
    /// Its place in the list around it, where songs can be picked.
    var nth: Int?
    var look = Look.list
    var number = ""
    var who = ""
    /// What somebody did on it, on their own page: that has more room than whose song it is.
    var did: String?
    /// Alone, with no line under it.
    var isBare = false
    /// How wide the list is, for what an album's row has room for.
    var room = 800.0
    /// The line of its lyrics that a search found.
    var found: FoundLines.One?
    /// In a playlist that can be changed.
    var list: ListRow?
    /// A plus in the place of the key that adds it to any playlist.
    var plus: Plus?
    struct Plus { let words: String; let press: () -> Void }
    let play: () -> Void
    @State private var hovered = false
    /// Its own name for the menu: the same song can stand in a list twice.
    @State private var key = UUID().uuidString
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards
    @Environment(\.rowRound) private var round
    @Environment(\.shelf) private var shelf

    /// In a list with numbers the cover stands beside the number (Joey, Dec 30, 2026: "In playlists, as it is on Swift iPadOS/iOS, I
    /// want the album covers to be shown").
    private var hasBoth: Bool { look == .numbered }

    /// In a narrow list what stands beside the name goes under it. An album's own rows, and those that say what somebody did, have
    /// room for longer.
    private var isTight: Bool { look == .album || did != nil ? cards.isTightest : cards.isTight }
    private var under: String { did ?? (look == .album ? "" : who) }

    private var one: Handful.One? { shelf.flatMap { shelf in nth.map { .init(shelf: shelf.id, at: $0) } } }
    private var isPicked: Bool { app.library.handful.has(one) }
    private func press(_ out: Bool, _ held: EventModifiers = heldKeys) {
        if app.library.handful.takes(one, held) { return }
        out ? app.library.say("This song needs a connection.") : play()
    }

    var body: some View {
        let library = app.library
        Group { if window.isSmall { small } else { wide } }
            .swiped(can: library.line.up && !library.handful.isOn, isLoved: library.isLoved(song.id, song.loved), queue: { library.queues(song, next: $0) }, love: { library.love(song) })
            .background { if isPicked { PickedGround(round: round) } }
            .inHandful(app, nth)
    }

    @ViewBuilder private func place(_ isPlaying: Bool, _ title: String, _ offline: Bool) -> some View {
        if look == .album {
            let ink = isPlaying ? (app.isLit ? palette.ink : palette.signal) : palette.inkFaint
            front(Text(number).font(isPlaying && app.pageIsLit ? Face.mono.font(12).bold() : Face.mono.font(12)).foregroundStyle(ink), wide: 28)
        } else if let list {
            Grip(row: list, title: title, can: !offline, isPicked: isPicked, pile: { app.library.handful.pile(one) }, ink: isPlaying ? palette.signal : hovered ? palette.ink : palette.inkMuted) { _ = app.library.handful.takes(one, heldKeys) }
        } else if look == .numbered { front(Text(number).data().foregroundStyle(isPlaying ? palette.signal : palette.inkMuted), wide: 28) }
    }

    /// In front of a row: its number, or that it is picked.
    @ViewBuilder private func front(_ words: some View, wide: Double) -> some View {
        if isPicked { SignView(name: "here", size: 14).foregroundStyle(palette.ink).frame(width: wide, alignment: .trailing) } else { words.frame(width: wide, alignment: .trailing) }
    }
    /// Its cover. In a list without numbers that is where one sees that it is picked.
    private func cover(_ side: Double) -> some View {
        Sleeve(app: app, cover: song.cover).overlay { if isPicked, look == .list { SignView(name: "here", size: 18).foregroundStyle(Color(0xf6f6f4)).frame(maxWidth: .infinity, maxHeight: .infinity).background(Color(0x050505, 0.66)).rounded(.small) } }.frame(width: side, height: side)
    }

    /// Where nothing can be pointed at, the keys of a row are in the menu at its end, and who it is by stands under the title.
    private var small: some View {
        let library = app.library, isPlaying = app.player.song?.id == song.id, isLoved = library.isLoved(song.id, song.loved), isHere = library.saved.contains(song.id), offline = !library.line.up
        let title = name(song.title, or: "No title"), out = offline && !isHere, under = did ?? who
        return VStack(spacing: 2) {
            HStack(spacing: 12) {
                if let list { Grip(row: list, title: title, can: !offline, isPicked: isPicked, pile: { app.library.handful.pile(one) }, ink: isPlaying ? palette.signal : palette.inkMuted) { _ = app.library.handful.takes(one, heldKeys) } } else if look != .list { front(Text(number).data().foregroundStyle(isPlaying ? (app.isLit ? palette.ink : palette.signal) : palette.inkFaint), wide: 24) }
                if look == .list || hasBoth { cover(44) }
                VStack(alignment: .leading, spacing: 1) {
                    (Text(title).font((isPlaying ? Face.sansSemi : .sans).font(15)) + (isHere ? Text(" ↓").font(Face.mono.font(14)).foregroundStyle(palette.inkMuted) : Text("")))
                        .foregroundStyle(out ? palette.inkFaint : palette.ink).lineLimit(1).frame(height: 20)
                    if !under.isEmpty { Text(under).small().foregroundStyle(palette.inkMuted).lineLimit(did == nil ? 1 : 2) }
                    FactsLine(kind: "song", facts: facts, shows: library.shows)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if isLoved, library.shows.contains("song-loved") { SignView(name: "loved", size: 12).foregroundStyle(palette.inkMuted).accessibilityHidden(true) }
                if let seconds = song.seconds, seconds > 0 { Text(clock(seconds)).data().foregroundStyle(palette.inkMuted).fixedSize() }
                if let plus, !offline { SignKey(sign: "more", words: plus.words, size: SmallNow.key, press: plus.press).padding(.trailing, -10) } else if !offline {
                    // It reaches past the row's end, where a ring would be cut.
                    SignKey(sign: "dots", words: "What to do with \(title)", on: app.menu.key == key, size: SmallNow.key, ring: .clear, fill: .clear) { app.menu.open(at: key, for: title, app.does(song, one, in: shelf)) }
                        .opensMenu(app.menu, key).padding(.trailing, -10)
                }
            }
            if let found { FoundLine(found: found).padding(.leading, 56).padding(.bottom, 4) }
        }
        .padding(.vertical, 6)
        .frame(minHeight: 56)
        .overlay(alignment: .bottom) { if !isBare { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) } }
        .padding(.bottom, 1)
        .contentShape(.rect)
        .onTapGesture { press(out) }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(isPlaying ? .isSelected : [])
        .accessibilityAction { press(false, []) }
        .accessibilityValue(isPicked ? "Picked" : "")
    }

    private var wide: some View {
        let library = app.library, isPlaying = app.player.song?.id == song.id, isLoved = library.isLoved(song.id, song.loved), isHere = library.saved.contains(song.id), offline = !library.line.up
        let title = name(song.title, or: "No title"), out = offline && !isHere
        return VStack(spacing: 2) {
            Columns(gap: look == .album ? 4 : isTight ? 8 : 12) {
                place(isPlaying, title, offline)
                if look == .list || hasBoth { cover(40) }
                VStack(alignment: .leading, spacing: 0) {
                    (Text(title).font((isPlaying ? Face.sansSemi : .sans).font(14)) + (isHere ? Text(" ↓").font(Face.mono.font(14)).foregroundStyle(palette.inkMuted) : Text("")))
                        .foregroundStyle(out ? palette.inkFaint : palette.ink).lineLimit(1).frame(height: 20)
                        .help(isHere ? "Available offline" : offline ? "Requires a connection" : "")
                    if isTight, !under.isEmpty { Text(under).small().foregroundStyle(isBare ? palette.ink : palette.inkMuted).lineLimit(did == nil ? 1 : 2) }
                    FactsLine(kind: "song", facts: facts, shows: library.shows)
                }
                .padding(.leading, look == .album ? 10 : 0)
                .frame(maxWidth: .infinity, alignment: .leading)
                .share(did != nil ? 5 : look == .album ? 1 : 2)
                if isTight {} else if let did { Text(did).small().foregroundStyle(isBare ? palette.ink : palette.inkMuted).lineLimit(isBare ? 2 : nil).fixedSize(horizontal: false, vertical: true).padding(.leading, isBare ? 0 : 14).frame(maxWidth: .infinity, alignment: .leading).share(6) } else if look != .album || room > 640 {
                    let words = Text(who).small().foregroundStyle(palette.inkMuted).lineLimit(1)
                    if look == .album { words.most(room * 0.16) } else { words.frame(maxWidth: .infinity, alignment: .leading).share(1) }
                }
                key(isLoved ? "loved" : "love", "\(isLoved ? "Loved. Press to take it back" : "Love") · \(title)", ink: isLoved ? palette.ink : nil, edge: isLoved && !hovered ? .clear : nil) { library.love(song) }
                    .opacity(offline && !isLoved ? 0 : hovered || (isLoved && library.shows.contains("song-loved")) ? 1 : 0)
                    .allowsHitTesting(!offline && (hovered || isLoved || !false.orTouch))
                    .padding(.leading, look == .album ? 10 : 0)
                let rate = library.shows.contains("song-rate") && (did == nil || room > (isBare ? 700 : 760))
                let format = Text(rate ? song.readout ?? "" : "").data().foregroundStyle(palette.inkMuted).lineLimit(1).fixedSize().frame(minWidth: rate ? 96 : 0, alignment: .leading)
                    .padding(.leading, look == .album && rate ? 6 : 0)
                let time = Text(song.seconds.map { $0 > 0 ? clock($0) : "" } ?? "").data().foregroundStyle(palette.inkMuted).frame(width: 48, alignment: .trailing)
                if !(isTight && cards.isTightest) { format }
                #if os(macOS)
                if isTight {
                    // The keys come in the time's place while the row is pointed at, so that the name stays as it is.
                    let shows = hovered && !library.handful.isPulled
                    ZStack(alignment: .trailing) {
                        time.opacity(shows ? 0 : 1)
                        HStack(spacing: 8) { keys(list, offline, title) }.opacity(shows ? 1 : 0)
                    }
                } else {
                    if look != .album { time }
                    Group { keys(list, offline, title) }.opacity(hovered ? 1 : 0)
                }
                #else
                if look != .album { time }
                // The same menu as on a small screen: a finger points at nothing.
                if plus == nil, !offline {
                    SignKey(sign: "dots", words: "What to do with \(title)", on: app.menu.key == key, size: SmallNow.key) { app.menu.open(at: key, for: title, app.does(song, one, in: shelf)) }
                        .opensMenu(app.menu, key)
                }
                #endif
                if let plus, !offline { key("more", plus.words, plus.press) }
                if look == .album, !(isTight && !false.orTouch) { time }
            }
            if let found { FoundLine(found: found).padding(.leading, 52).padding(.bottom, 4) }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, look == .album ? 4 : look == .numbered ? 8 : 7)
        .frame(minHeight: look == .album ? 45 : look == .numbered ? 44 : 55)
        .background(hovered && !isPicked ? palette.surface2 : .clear, in: .rect(cornerRadius: Refresh.now(0, Refresh.round(round)), style: .continuous))
        .overlay(alignment: .bottom) { if !isBare { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) } }
        .padding(.bottom, 1)
        .contentShape(.rect)
        .onTapGesture { press(out) }
        .onHover { hovered = $0 }
        .hand(!out)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isPlaying ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { press(false, []) }
        .accessibilityValue(isPicked ? "Picked" : "")
        .accessibilityAction(named: isPicked ? "Let it go" : "Pick") { if let one { library.handful.turn(one) } }
        .accessibilityAction(named: isLoved ? "Take the heart back" : "Love") { library.love(song) }
        .accessibilityAction(named: "Play next") { library.add([song], next: true) }
        .accessibilityAction(named: "Add to queue") { library.add([song], next: false) }
        .accessibilityAction(named: "Add to playlist") { library.addToPlaylist([song]) }
        .accessibilityAction(named: "Song radio") { library.radio(song) }
    }

    /// What a row does, while it is pointed at.
    @ViewBuilder private func keys(_ list: ListRow?, _ offline: Bool, _ title: String) -> some View {
        key("playNext", "Next · \(title)") { app.library.add([song], next: true) }
        key("playLast", "Add to queue · \(title)") { app.library.add([song], next: false) }
        if plus == nil { last(list, offline, title) }
        if plus == nil, !offline { key("radio", "Song radio · \(title)") { app.library.radio(song) } }
    }

    @ViewBuilder private func last(_ list: ListRow?, _ offline: Bool, _ title: String) -> some View {
        if offline {} else if let list { MiniKey(words: "x", press: list.out).help("Take out of the playlist").accessibilityLabel("Take out of the playlist") } else { key("listAdd", "Add to playlist · \(title)") { app.library.addToPlaylist([song]) } }
    }

    private func key(_ sign: String, _ words: String, ink: Color? = nil, edge: Color? = nil, _ press: @escaping () -> Void) -> some View {
        BoxKey(sign: sign, words: words, ink: ink ?? (look == .album ? palette.barInk : nil), edge: edge ?? (look == .album ? Color(0xffffff, 0x40 / 255.0) : nil), hoverEdge: look == .album ? palette.ink : nil, press: press)
    }

    private var facts: [(name: String, words: String)] {
        guard case .object(let told)? = song.facts else { return [] }
        func of(_ name: String) -> String { if case .text(let words)? = told[name] { words } else { "" } }
        return [("genres", of("genres")), ("tempo", of("tempo")), ("tempo", app.library.keys[song.id] ?? ""), ("rate", window.isSmall ? song.readout ?? "" : ""), ("rate", of("bitrate")), ("plays", of("plays")), ("size", of("size")), ("year", of("year"))]
    }
}

/// Rows under one another, with a line above the first.
struct SongList: View {
    let app: AppModel
    let songs: [Song]
    let play: (Int) -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        LazyVStack(spacing: 0) {
            Rectangle().fill(palette.line).frame(height: 1)
            ForEach(Array(songs.enumerated()), id: \.offset) { at, song in
                SongRow(app: app, song: song, nth: at, who: who(song)) { play(at) }
            }
        }
        .handful(app, songs, play: play)
    }
}

/// Under a song: when the line is sung, the line with what was looked for underlined, and how it sounds or what it means when that was found.
private struct FoundLine: View {
    let found: FoundLines.One
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            if let from = found.from { Text(clock(from.rounded())).data().foregroundStyle(palette.inkMuted).frame(width: 40, alignment: .leading) }
            VStack(alignment: .leading, spacing: 0) {
                words(found.line, 14)
                if let under = found.sound ?? found.english { words(under, 13) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func words(_ pieces: [FoundLines.Piece], _ size: Double) -> some View {
        pieces.reduce(Text("")) { $0 + ($1.isHit ? Text($1.words).foregroundStyle(palette.ink).customAttribute(Hit()) : Text($1.words)) }
            .type(.sans, size, line: 20).foregroundStyle(palette.inkMuted)
            .textRenderer(HitLines(ink: palette.ink))
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// What was looked for, in a line.
private struct Hit: TextAttribute {}

/// Draws a thin line under it, just below the letters.
private struct HitLines: TextRenderer {
    let ink: Color
    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        for line in layout {
            context.draw(line)
            for run in line where run[Hit.self] != nil {
                let box = run.typographicBounds
                context.fill(Path(CGRect(x: box.rect.minX, y: (box.origin.y + box.descent).rounded(), width: box.width, height: 1)), with: .color(ink))
            }
        }
    }
}
