import SwiftUI

/// An album: its cover over the light of that cover, what can be done with it, what there is to read, and its songs.
struct AlbumView: View {
    let app: AppModel
    let page: OpenPage
    let album: AlbumPage
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, songs = album.songs, from = Lineup.From(kind: "album", id: album.id, name: album.name, cover: album.cover)
        let cover = window.isSmall ? 240 : clamp(172, 0.19 * window.width, 306), size = clamp(48, 0.053 * window.width, 88)
        Beside(gap: clamp(18, 0.026 * window.width, 44)) {
            LargeSleeve(app: app, cover: album.cover).overlay { MovingHere(app: app, place: .page, of: album.id).rounded(.card) }.frame(width: cover, height: cover).comes(.sleeve, page)
            VStack(alignment: .leading, spacing: 8) {
                Text(name(album.name)).font(Face.display.font(size)).tracking(0.012 * size).lineSpacing(-size * 0.2173).textCase(.uppercase).padding(.vertical, -size * 0.1086).fixedSize(horizontal: false, vertical: true)
                if let artist = album.artist, !artist.isEmpty {
                    if let id = album.artist_id { ArtistLink(words: artist) { library.go(.artist(id)) } } else { Text(artist).bodyText() }
                }
                Text([album.year.map(String.init), plural(album.tracks.count, "song", "songs"), album.seconds.map { $0 > 0 ? clock($0) : "" }].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " // ")).data().foregroundStyle(palette.inkMuted)
                if !songs.isEmpty {
                    let isLoved = library.isLoved(album.id, album.loved)
                    HStack(spacing: 8) {
                        key("play", "Play", main: true) { library.play(songs, at: 0, from: from) }
                        key("playNext", "Play Next") { library.add(songs, next: true) }
                        key("playLast", "Play Last") { library.add(songs, next: false) }
                        if library.line.up { key(isLoved ? "loved" : "love", isLoved ? "Loved. Press to take it back" : "Love") { library.love(album: album.id, album.loved) } }
                        if library.line.up { key("listAdd", "Add to playlist") { library.addToPlaylist(songs) } }
                        DownloadKey(app: app, kind: .album, id: album.id, name: name(album.name)) { key($0.sign, $0.words, $1) }
                    }
                    .padding(.top, 8)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .comes(.heading, page)
        }
        .padding(.top, 8)
        .padding(.bottom, 24)
        if let story = page.story, !story.told.isEmpty {
            StoryView(story: story, about: "the album \(name(album.name))", page: page).padding(.top, 4).padding(.bottom, 24)
        }
        LazyVStack(alignment: .leading, spacing: 0) {
            Rectangle().fill(palette.line).frame(height: 1)
            ForEach(Array(songs.enumerated()), id: \.offset) { at, song in
                if (album.discs ?? 1) > 1, at == 0 || songs[at - 1].disc != song.disc {
                    Text(song.disc.map { $0 > 0 ? "Disc \(Int($0))" : "No disc number" } ?? "No disc number").label().foregroundStyle(palette.inkFaint)
                        .padding(EdgeInsets(top: 12, leading: 8, bottom: 4, trailing: 8)).frame(maxWidth: .infinity, alignment: .leading)
                        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) }.padding(.bottom, 1)
                }
                SongRow(app: app, song: song, nth: at, look: .album, number: song.track.map { String(Int($0)) } ?? "", who: song.artist != album.artist ? song.artist ?? "" : "", room: cards.room) { library.play(songs, at: at, from: from) }
            }
        }
        .handful(app, songs) { library.play(songs, at: $0, from: from) }
        .comes(.songs, page)
    }

    private func key(_ sign: String, _ words: String, main: Bool = false, _ press: @escaping () -> Void) -> some View {
        HeadKey(sign: sign, words: words, main: main, tint: app.tint, press: press)
    }
}

/// The small cover is there first: the grid it was pressed in has mostly fetched it. The whole one comes over it.
struct LargeSleeve: View {
    let app: AppModel
    let cover: String?
    var turn: String?
    @State private var whole: CGImage?

    var body: some View {
        Sleeve(app: app, cover: cover, turn: turn)
            .overlay { if let whole { Color.clear.overlay { Image(decorative: whole, scale: 1).resizable().interpolation(.high).scaledToFill() }.cutAsPicture() } }
            .clipped()
            .task(id: [cover, turn]) { if let path = Covers.path(cover, "whole", turn: turn), let picture = await app.covers.picture(path, most: 1200), !Task.isCancelled { whole = picture } }
    }
}

private struct ArtistLink: View {
    let words: String
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            Text(words).type(.sans, 17, line: 22.1).foregroundStyle(hovered ? palette.ink : palette.inkMuted).padding(.bottom, 1).overlay(alignment: .bottom) { Rectangle().fill(palette.lineStrong).frame(height: 1) }
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
    }
}

/// What there is to read: three lines of it, and all of it on Read more. It is only ever shown as words.
struct StoryView: View {
    let story: Story
    let about: String
    let page: OpenPage
    /// An artist's stands over more colour, and is lighter.
    var ink = Color(0xd2d1cd)
    @State private var isOpen = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let open = isOpen || story.isShort
        VStack(alignment: .leading, spacing: 10) {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(Array((open ? story.told : Array(story.told.prefix(1))).enumerated()), id: \.offset) { at, part in
                    if at > 0 { Rectangle().fill(palette.line).frame(height: 1).padding(.vertical, 24) }
                    StoryPart(part: part, isOpen: open, ink: ink)
                }
            }
            .textSelection(.enabled)
            if !story.isShort {
                BracketKey(words: isOpen ? "Read less" : "Read more") {
                    withAnimation(calm ? nil : .timingCurve(0.2, 0.7, 0.2, 1, duration: 0.26)) { isOpen.toggle() }
                    // Closed from far down, the page goes back to where it began.
                    if !isOpen, page.scrolled > 300 { page.scroll.scrollTo(edge: .top) }
                }
            }
        }
        // About 74 letters of this font.
        .frame(maxWidth: 666, alignment: .leading)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("About \(about)")
    }
}

private struct StoryPart: View {
    let part: Story.Part
    let isOpen: Bool
    let ink: Color
    @State private var opened: Set<Int> = []
    @Environment(\.palette) private var palette

    /// The parts under a large heading are closed until they are pressed.
    private var chapters: [(head: String?, blocks: [Story.Block])] {
        var all: [(head: String?, blocks: [Story.Block])] = [(nil, [])]
        for block in part.text ?? [] { if let head = block.h2 { all.append((head, [])) } else { all[all.count - 1].blocks.append(block) } }
        return all
    }

    var body: some View {
        if isOpen {
            ForEach(Array(chapters.enumerated()), id: \.offset) { at, chapter in
                if let head = chapter.head {
                    let isHere = opened.contains(at)
                    VStack(alignment: .leading, spacing: 0) {
                        Rectangle().fill(palette.line).frame(height: 1)
                        Button { if isHere { opened.remove(at) } else { opened.insert(at) } } label: {
                            HStack(alignment: .firstTextBaseline) {
                                Text(head).type(.display, 21, line: 23.1, tracking: 0.02).textCase(.uppercase).foregroundStyle(palette.ink)
                                Spacer()
                                Text(isHere ? "–" : "+").font(Face.mono.font(17)).foregroundStyle(palette.inkMuted)
                            }
                            .padding(.vertical, 11).contentShape(.rect)
                        }
                        .buttonStyle(Plain()).hand()
                        if isHere { blocks(chapter.blocks).padding(.bottom, 6) }
                    }
                } else { blocks(chapter.blocks) }
            }
            Text(part.from).data().foregroundStyle(palette.inkMuted).padding(.top, 16)
        } else if let first = part.text?.first { line(first.p ?? first.li ?? []).lineLimit(3) }
    }

    private func blocks(_ all: [Story.Block]) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(all.enumerated()), id: \.offset) { _, block in
                if let head = block.h3 { Text(head).type(.sansSemi, 14, line: 19.6).foregroundStyle(palette.ink).padding(.top, 20).padding(.bottom, 7) }
                else if let words = block.li { HStack(alignment: .top, spacing: 8) { line([.plain("•")]); line(words) }.padding(.bottom, 5) }
                else if let words = block.p { line(words).padding(.bottom, 13) }
            }
        }
    }

    private func line(_ runs: [Story.Run]) -> some View {
        runs.reduce(Text("")) { all, run in
            switch run {
            case .plain(let words): all + Text(words)
            case .italic(let words): all + Text(words).font(Face.sans.slanted(15)).foregroundStyle(palette.ink)
            }
        }
        .type(.sans, 15, line: 24.3).foregroundStyle(ink).fixedSize(horizontal: false, vertical: true)
    }
}
