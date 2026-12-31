import SwiftUI

/// The menu for how an artist's page looks. It stands where the queue does, over it, so that the page it changes stays in
/// sight (`app/ui/picks.css`).
struct PicksMenu: View {
    let app: AppModel
    /// How high it may be.
    let most: Double
    @State private var high = 0.0
    @Environment(\.palette) private var around

    private var picks: PicksModel { app.picks }
    /// Its own greys and lines on its own dark ground. The rest is as on the page under it.
    private var palette: Palette {
        var palette = around
        (palette.inkMuted, palette.line, palette.lineStrong) = (Color(0xb9b8b4), Color(0xffffff, 0x26 / 255.0), Color(0xffffff, 0x59 / 255.0))
        return palette
    }

    var body: some View {
        ScrollView {
            inside
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { high = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .fadesOut()
        .frame(width: 338, height: min(max(high, 1), most - 2))
        .padding(1)
        .background(Color(0x0b0b0b))
        .edged(.card, Color(0xffffff, 0x40 / 255.0))
        .environment(\.palette, palette)
        .fileImporter(isPresented: Bindable(picks).isChoosing, allowedContentTypes: picks.adds.types) { chosen in
            let what = picks.adds
            if case .success(let file) = chosen { Task { await picks.add(what, file) } }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("How this artist's page looks")
    }

    private var inside: some View {
        VStack(alignment: .leading, spacing: 24) {
            HStack {
                Text("The look").type(.display, 28, line: 28).textCase(.uppercase).accessibilityAddTraits(.isHeader)
                Spacer()
                MiniKey(words: "Done", press: picks.close)
            }
            if !picks.said.isEmpty { Text(picks.said).small().fixedSize(horizontal: false, vertical: true).padding(.top, -8) }
            if let artist = picks.artist {
                part("Font") { letters(artist) }
                part("Logo") { logos }
                part("Background") { backs(artist) }
            }
            key("Put everything back", can: !picks.pick.isEmpty) { picks.putBack() }
        }
    }

    private func part(_ label: String, @ViewBuilder _ inside: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(label).label().foregroundStyle(palette.inkMuted).accessibilityAddTraits(.isHeader)
            inside()
        }
    }

    private func key(_ words: String, _ on: Bool = false, can: Bool = true, _ press: @escaping () -> Void) -> some View { BracketKey(words: words, can: can, on: on, isTight: true, press: press) }

    @ViewBuilder private func letters(_ artist: ArtistPage) -> some View {
        FontRows(picks: picks, name: name(artist.name))
        Wrap {
            key("Add a font") { picks.choose(.font) }
            key("Capitals", picks.page?.face.caps == true) { picks.turnCaps() }
        }
    }

    @ViewBuilder private var logos: some View {
        Wrap {
            if picks.theirs.logo == true { key("Theirs", picks.logo == nil) { picks.show(logo: nil) } }
            if picks.pick.own_logo != nil { key("Yours", picks.logo == "own") { picks.show(logo: "own") } }
            key("Letters", picks.logo == "letters") { picks.show(logo: "letters") }
        }
        Wrap {
            key("Add a logo") { picks.choose(.logo) }
            if picks.logo == "own", let own = picks.pick.own_logo { key("White", own.white == true) { picks.turnWhite() } }
        }
    }

    @ViewBuilder private func backs(_ artist: ArtistPage) -> some View {
        Wrap {
            if picks.theirs.video == true { key("Video", picks.back == "video") { picks.show(back: "video") } }
            if picks.theirs.still == true { key("Photo", picks.back == "photo") { picks.show(back: "photo") } }
            if picks.pick.own_back != nil { key("Yours", picks.back == "own") { picks.show(back: "own") } }
            key("Colours", picks.back == "colours") { picks.show(back: "colours") }
        }
        key("Add a picture") { picks.choose(.back) }
        let covers = artist.covers
        if !covers.isEmpty {
            Text("Or one cover, with its colours").small().foregroundStyle(palette.inkMuted)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 5), spacing: 8) {
                ForEach(covers, id: \.cover) { one in PickCover(app: app, cover: one.cover, album: one.album, on: picks.back == "cover" && picks.pick.cover == one.cover) { picks.show(cover: one.cover) } }
            }
        }
    }
}

extension ArtistPage {
    /// What a look is asked for with.
    var whose: Json { ["id": .text(id), "name": .text(name ?? ""), "albums": .list(albums.map { .text($0.id) })] }

    /// Each cover once, with the album it is of.
    var covers: [(cover: String, album: String)] {
        var seen: Set<String> = []
        return albums.compactMap { album in album.cover.flatMap { seen.insert($0).inserted ? ($0, AtlasKit.name(album.name)) : nil } }
    }
}

private struct PickCover: View {
    let app: AppModel
    let cover: String, album: String
    let on: Bool
    let press: () -> Void
    @State private var hovered = false

    var body: some View {
        Button(action: press) { CoverView(covers: app.covers, path: Covers.path(cover)).aspectRatio(1, contentMode: .fit).cutAsPicture().contentShape(.rect) }
            .buttonStyle(Plain())
            .environment(\.coverRound, .card)
            .overlay { if on { KeyShape(round: Refresh.now(0, 14)).strokeBorder(Palette().ink, lineWidth: 2).padding(-4) } else if hovered { KeyShape(round: Refresh.now(0, 13)).strokeBorder(Color(0xffffff, 0x80 / 255.0)).padding(-3) } }
            .onHover { hovered = $0 }
            .hand()
            .help(album)
            .accessibilityLabel("The cover of \(album)")
            .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// The name in every font there is. The app's own is the first.
private struct FontRows: View {
    let picks: PicksModel
    let name: String
    @Environment(\.palette) private var palette

    var body: some View {
        let font = picks.pick.font
        ScrollView {
            LazyVStack(spacing: 0) {
                FontRow(name: name, label: "Agency FB", face: .own, on: font == nil) { picks.write(in: nil) }
                ForEach(picks.fonts, id: \.own) { own, face in
                    HStack(spacing: 0) {
                        FontRow(name: name, label: own.name, face: face, on: font?.f == own.f) { picks.write(in: .init(f: own.f)) }
                        DropKey(name: own.name) { Task { await picks.drop(own) } }
                    }
                }
                ForEach(NameFace.here, id: \.name) { one in FontRow(name: name, label: one.name, face: .named(one.name), on: font?.face == one.name) { picks.write(in: .init(face: one.name)) } }
            }
        }
        .scrollBounceBehavior(.basedOnSize)
        .fadesOut()
        .frame(height: 232)
        .padding(1)
        .edged(.card, palette.line)
    }
}

private struct FontRow: View {
    let name: String, label: String
    let face: NameFace
    let on: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            HStack(spacing: 12) {
                Text(face.caps ? name.uppercased() : name).font(Font(face.make(21))).frame(maxWidth: .infinity, alignment: .leading).frame(height: 31.5).clipped()
                Text(label).type(.mono, 10, line: 16).foregroundStyle(on ? Color(0x4c4b48) : palette.inkMuted).frame(maxWidth: 126, alignment: .trailing).fixedSize(horizontal: label.count < 20, vertical: false)
            }
            .lineLimit(1)
            .foregroundStyle(on ? palette.inkInverse : palette.ink)
            .padding(.horizontal, 12)
            .frame(height: 43)
            .padding(.bottom, 1)
            .background(on ? palette.ink : hovered ? Color(0xffffff, 0x14 / 255.0) : .clear)
            .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
        .accessibilityLabel(label)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

private struct DropKey: View {
    let name: String
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            Text("x").type(.mono, 12, line: 20).foregroundStyle(hovered ? palette.ink : palette.inkFaint).frame(width: 34, height: 44)
                .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
                .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
        .help("Take this font off the list")
        .accessibilityLabel("Take \(name) off the list")
    }
}

/// Keys side by side, going on in the next line where there is no more room.
struct Wrap: Layout {
    var gap = 8.0
    /// Between the lines, where that is another.
    var down: Double?
    /// Those that are less high stand in the middle of their line.
    var centres = false
    /// The lines end at the right.
    var isTrailing = false

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let sizes = Self.sizes(subviews, in: proposal.width ?? .infinity), spots = Self.spots(sizes, in: proposal.width ?? .infinity, gap: gap, down: down)
        return CGSize(width: zip(spots, sizes).map { $0.x + $1.width }.max() ?? 0, height: zip(spots, sizes).map { $0.y + $1.height }.max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let sizes = Self.sizes(subviews, in: bounds.width), spots = Self.spots(sizes, in: bounds.width, gap: gap, down: down)
        for (at, one) in subviews.enumerated() {
            let high = centres ? zip(spots, sizes).filter { $0.0.y == spots[at].y }.map(\.1.height).max() ?? 0 : sizes[at].height
            let off = isTrailing ? bounds.width - (zip(spots, sizes).filter { $0.0.y == spots[at].y }.map { $0.x + $1.width }.max() ?? 0) : 0
            one.place(at: CGPoint(x: bounds.minX + off + spots[at].x, y: bounds.minY + spots[at].y + (high - sizes[at].height) / 2), proposal: sizes[at].width > bounds.width - 1 ? .init(width: bounds.width, height: nil) : .unspecified)
        }
    }

    /// One that is wider than the place goes over more than one line, where it can.
    private static func sizes(_ parts: Subviews, in room: Double) -> [CGSize] {
        parts.map {
            let size = $0.sizeThatFits(.unspecified)
            return size.width > room ? $0.sizeThatFits(.init(width: room, height: nil)) : size
        }
    }

    static func spots(_ sizes: [CGSize], in wide: Double, gap: Double, down: Double? = nil) -> [CGPoint] {
        var (x, y, high) = (0.0, 0.0, 0.0)
        return sizes.map { size in
            // Half a point is only what rounding took.
            if x > 0, x + size.width > wide + 0.5 { (x, y, high) = (0, y + high + (down ?? gap), 0) }
            defer { (x, high) = (x + size.width + gap, max(high, size.height)) }
            return CGPoint(x: x, y: y)
        }
    }
}
