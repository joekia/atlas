import SwiftUI

// What is wanted, what of it is on its way, and what the artists put out: the tabs Wanted and Releases, and the sleeves
// and keys on them.

// MARK: Sleeves

/// The cover of an album that may not be here, by MusicBrainz's id for it. Without one, the cover of what the library has of
/// it. Without that too, its name stands where a cover would.
struct WishSleeve: View {
    let app: AppModel
    let id: String?
    let album: String?
    /// The album in the library that `album` is the cover of: that one moves when its cover does.
    var of: String?
    let title: String
    /// In a row: small, and the name with it.
    var isSmall = false
    /// Keys stand at the foot of it, so a name on it starts at the top.
    var leavesFoot = false
    @State private var picture: CGImage?
    @State private var isBare = false
    /// It is the library's own cover, and not the one from MusicBrainz.
    @State private var isOurs = false
    @Environment(\.coverRound) private var round
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        palette.surface1.aspectRatio(1, contentMode: .fit)
            .overlay { if let picture { Image(decorative: picture, scale: 1).resizable().interpolation(.high).scaledToFill().transition(.opacity) } }
            .overlay { if let of, isOurs, picture != nil { MovingSmall(app: app, album: of) } }
            .overlay {
                if isBare {
                    GeometryReader { room in
                        let size = isSmall ? 11 : clamp(18, 0.15 * room.size.width, 44), side = isSmall ? 5 : 0.08 * room.size.width
                        Text(title).type(.display, size, line: isSmall ? size : 0.95 * size).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4))
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: leavesFoot ? .topLeading : .bottomLeading)
                            .padding(EdgeInsets(top: side, leading: side, bottom: leavesFoot ? 50 : side, trailing: side))
                    }
                    .edged(round ?? (isSmall ? .small : .card), palette.lineStrong)
                }
            }
            .cutAsPicture()
            .task(id: [id, album]) {
                let paths = [id.map { "/sleeve/\($0)/500" }, Covers.path(album)].compactMap(\.self)
                let ours = Covers.path(album)
                if let first = paths.first, let here = app.covers.here(first) { return (picture, isBare, isOurs) = (here, false, first == ours) }
                for path in paths {
                    guard let found = await app.covers.picture(path) else { continue }
                    guard !Task.isCancelled else { return }
                    return withAnimation(calm ? nil : .easeOut(duration: 0.35)) { (picture, isBare, isOurs) = (found, false, path == ours) }
                }
                if !Task.isCancelled { (picture, isBare) = (nil, true) }
            }
    }
}

/// The same, and it opens the album when the library has it.
struct WishCover: View {
    let app: AppModel
    let id: String?
    let album: String?
    let title: String
    var isSmall = false, leavesFoot = false
    /// Its cover, where that has another name than the album.
    var cover: String?

    var body: some View {
        let sleeve = WishSleeve(app: app, id: id, album: cover ?? album, of: album, title: title, isSmall: isSmall, leavesFoot: leavesFoot)
        if let album { Button { app.library.go(.album(album)) } label: { sleeve }.buttonStyle(Plain()).hand().accessibilityLabel("Open \(title)") } else { sleeve.accessibilityHidden(true) }
    }
}

/// A round key that can stand on a cover, in the new look one with round corners. In a row it has no ground of its own.
struct GlassKey: View {
    let sign: String, words: String
    var size = 38.0
    var on = false, can = true, isInRow = false
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.keyRound) private var round
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let ground: Color = on ? Color(0xf6f6f4) : isInRow ? .clear : Color(0x050505, 0xb3 / 255.0), edge: Color = hovered && can ? .white : on ? Color(0xf6f6f4) : isInRow ? palette.lineStrong : Color(0xffffff, 0x4d / 255.0)
        Button(action: press) {
            let face = SignView(name: sign, size: 16).foregroundStyle(on ? Color(0x050505) : Color(0xf6f6f4)).frame(width: size, height: size)
            if Refresh.isOn {
                let shape = RoundedRectangle(cornerRadius: Refresh.round(round ?? .key), style: .continuous)
                face.background(ground, in: shape).overlay { shape.strokeBorder(edge) }.contentShape(shape).animation(calm ? nil : Refresh.press, value: on)
            } else { face.background(ground, in: .circle).overlay { Circle().strokeBorder(edge) }.contentShape(.circle) }
        }
        .buttonStyle(KeyStyle()).disabled(!can).onHover { hovered = $0 }.hand(can).help(words).accessibilityLabel(words).accessibilityAddTraits(on ? .isSelected : [])
    }
}

extension LibraryModel {
    /// The same in a menu.
    func wants(_ one: Release, source: String) -> [PopMenu.Row] {
        let isWanted = place(of: one) != nil
        return [.init(isWanted ? "wanted" : "want", isWanted ? "Take it off your wishlist" : "Want it") { Task { await self.want(one, source: source) } }]
    }
}

/// The bookmark on a release: puts it on the wishlist, and takes it off again.
struct WantKey: View {
    let app: AppModel
    let one: Release
    let source: String
    /// Only the bookmark, at the end of a row.
    var isBare = false
    @State private var asks = false
    @Environment(\.keyRound) private var round
    @Environment(\.palette) private var palette

    var body: some View {
        let isWanted = app.library.place(of: one) != nil, words = isWanted ? "On your wishlist. Press to take it off · \(name(one.title))" : "Want it · \(name(one.title))"
        if isBare { SignKey(sign: isWanted ? "wanted" : "want", words: words, can: !asks, size: CGSize(width: 40, height: 44), icon: 17, rests: isWanted ? palette.ink : palette.inkMuted, press: press).environment(\.keyRound, round ?? .key) } else {
            GlassKey(sign: isWanted ? "wanted" : "want", words: words, on: isWanted, can: !asks, press: press)
        }
    }

    private func press() { $asks.during { await app.library.want(one, source: source) } }
}

/// The artist of a release: a way to their page when they have one.
private struct WishArtist: View {
    let app: AppModel
    let one: Release
    let ink: Color
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let words = Text(one.artist ?? "")
        if let id = one.artist_id {
            Button { app.library.go(.artist(id)) } label: { words.underline(hovered).small().foregroundStyle(hovered ? palette.ink : ink).lineLimit(1) }.buttonStyle(Plain()).onHover { hovered = $0 }.hand()
        } else { words.small().foregroundStyle(ink).lineLimit(1) }
    }
}

// MARK: Wanted

struct Wanted: View {
    let app: AppModel
    let page: TrayPage
    @Environment(\.palette) private var palette

    /// The three lists are one row after another, so that a row that goes to another list glides there.
    private enum Line: Identifiable {
        case head(String, String, count: Int, words: String), row(TrayPage.Row)
        var id: String { switch self { case .head(let list, _, _, _): "list \(list)"; case .row(let row): row.id } }
    }

    private var lines: [Line] {
        guard let hunting = page.shown?.hunting else { return [] }
        let away = page.away
        func list(_ name: String, _ title: String, _ words: String, whenEmpty: Bool) -> [Line] {
            let all = page.rows.filter { $0.one.list == name }, left = all.filter { !away.contains($0.id) }
            // All that is on it is on its way, or there is nothing and it goes without saying.
            if left.isEmpty, !all.isEmpty || !whenEmpty { return [] }
            return [.head(name, title, count: left.count { $0.place != nil }, words: words)] + left.map(Line.row)
        }
        let theirs = page.rows.contains { $0.one.list == "theirs" }, mine = page.rows.contains { $0.one.list == "mine" }
        return list("theirs", hunting ? "deepcrate looks for these" : "What you want", !theirs ? "Nothing. The bookmark on an album puts it here." : hunting ? "" : "deepcrate is switched off on Atlas, so nothing is looked for by itself.", whenEmpty: true)
            + list("mine", "Do it myself", mine ? "" : "Nothing. The person on a row brings it here.", whenEmpty: hunting)
            + list("clean", "Clean copies", "", whenEmpty: false)
    }

    var body: some View {
        let library = app.library, moving = page.tray?.moving ?? []
        if !moving.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: "On its way", count: moving.count) {
                    if moving.contains(where: { $0.state == "done" }), library.line.up { BracketKey(words: "Clear finished", can: !page.asks.contains("clear done")) { Task { await library.clear(page, "done") } }.help("Takes them off this list. No file is touched.") }
                }
                NoteLine(page: page.said, row: "clear done").padding(.bottom, 12)
                VStack(spacing: 0) { ForEach(moving) { LoadRow(app: app, page: page, one: $0) } }
                    .padding(.top, 1).overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
                    .holds(page, "moving")
            }
        }
        let lines = lines
        if !lines.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(lines) { line in
                    switch line {
                    case .head(_, let title, let count, let words):
                        VStack(alignment: .leading, spacing: 0) {
                            TrayHead(label: title, words: count > 0 ? "\(count)" : nil).help(title == "Clean copies" ? "Albums you have that miss songs or skip" : "")
                            if !words.isEmpty { Text(words).small().foregroundStyle(palette.inkMuted).frame(maxWidth: 470, alignment: .leading).padding(.bottom, count > 0 ? 12 : 0) }
                            if count > 0 { Rectangle().fill(palette.line).frame(height: 1) }
                        }
                        .padding(.top, line.id == lines.first?.id ? 0 : 32)
                    case .row(let row): WantRow(app: app, page: page, row: row, hunting: page.shown?.hunting == true)
                    }
                }
            }
        }
        if let soulseek = page.tray?.soulseek, !soulseek.on || soulseek.gone, let words = soulseek.words { Text(words).small().foregroundStyle(palette.inkMuted) }
    }
}

/// A row of the Inbox: its cover, what it is, how it stands, and its keys. In a narrow place how it stands goes under what it is.
struct BoxRow<Cover: View, About: View, Stands: View, Keys: View>: View {
    var isDim = false
    @ViewBuilder let cover: Cover
    @ViewBuilder let about: About
    @ViewBuilder let stands: Stands
    @ViewBuilder let keys: Keys
    @State private var hovered = false
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 16) {
            cover.environment(\.coverRound, .small).frame(width: 52).opacity(isDim ? 0.45 : 1)
            if cards.room <= 620 {
                VStack(alignment: .leading, spacing: 4) { about; stands }.frame(maxWidth: .infinity, alignment: .leading).opacity(isDim ? 0.45 : 1)
            } else {
                about.frame(width: 0.4 * cards.room, alignment: .leading).opacity(isDim ? 0.45 : 1)
                stands.frame(maxWidth: .infinity, alignment: .leading).opacity(isDim ? 0.45 : 1)
            }
            HStack(spacing: 8) { keys }
        }
        .padding(.vertical, 7)
        .refreshed { $0.background(hovered ? palette.surface1 : .clear, in: .rect(cornerRadius: Refresh.round(.card), style: .continuous)).contentShape(.rect).onHover { hovered = $0 } }
    }
}

/// The line under a row, and over it how far it is.
private struct Foot: ViewModifier {
    let far: Double?
    var isDone = false
    /// It belongs to the row itself, and goes up at its round corners in the new look.
    var bends = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    func body(content: Content) -> some View {
        content.padding(.bottom, 1)
            .overlay(alignment: .bottom) { if Refresh.isOn, bends { Bent(round: Refresh.round(.card)).fill(palette.line).frame(height: Refresh.round(.card)).allowsHitTesting(false) } else { Rectangle().fill(palette.line).frame(height: 1) } }
            .overlay(alignment: .bottomLeading) {
                if let far { GeometryReader { Rectangle().fill(palette.ink).frame(width: $0.size.width * clamp(0, far, 1)).animation(calm ? nil : .linear(duration: 1.6), value: far) }.frame(height: 2).refreshed { if bends { $0.clipShape(.capsule).padding(.horizontal, Refresh.round(.card)) } else { $0 } }.opacity(isDone ? 0.35 : 1).allowsHitTesting(false) }
            }
    }
}

/// The line under something with round corners: it goes up at both ends, and gets thinner there until it is gone.
private struct Bent: Shape {
    let round: Double

    func path(in room: CGRect) -> Path {
        let much = 0.5523, foot = Double(room.maxY), inner = foot - 1, top = foot - round, left = Double(room.minX), right = Double(room.maxX), low = round - 1
        return Path {
            $0.move(to: CGPoint(x: left, y: top))
            $0.addCurve(to: CGPoint(x: left + round, y: foot), control1: CGPoint(x: left, y: top + much * round), control2: CGPoint(x: left + round - much * round, y: foot))
            $0.addLine(to: CGPoint(x: right - round, y: foot))
            $0.addCurve(to: CGPoint(x: right, y: top), control1: CGPoint(x: right - round + much * round, y: foot), control2: CGPoint(x: right, y: top + much * round))
            $0.addCurve(to: CGPoint(x: right - round, y: inner), control1: CGPoint(x: right, y: top + much * low), control2: CGPoint(x: right - round + much * round, y: inner))
            $0.addLine(to: CGPoint(x: left + round, y: inner))
            $0.addCurve(to: CGPoint(x: left, y: top), control1: CGPoint(x: left + round - much * round, y: inner), control2: CGPoint(x: left, y: top + much * low))
            $0.closeSubpath()
        }
    }
}

/// Something on its way: how far it is, and under it every file of it once it is opened.
private struct LoadRow: View {
    let app: AppModel
    let page: TrayPage
    let one: TrayTold.Load
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, title = name(one.title), row = "moving \(one.id)", isOpen = page.opened.contains(one.id), can = !page.asks.contains(row), hasArtist = !(one.artist ?? "").isEmpty
        VStack(alignment: .leading, spacing: 0) {
            BoxRow {
                WishSleeve(app: app, id: one.sleeve, album: nil, title: title, isSmall: true).accessibilityHidden(true)
            } about: {
                VStack(alignment: .leading, spacing: 3) {
                    Button { if isOpen { page.opened.remove(one.id) } else { page.opened.insert(one.id) } } label: {
                        HStack(spacing: 9) {
                            Text(title).underline(hovered).type(.sansMedium, 14, line: 20).lineLimit(1)
                            OpenMark(isOpen: isOpen, ink: palette.inkFaint)
                        }
                        .contentShape(.rect)
                    }
                    .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityLabel(title).accessibilityValue(isOpen ? "open" : "shut")
                    // Without an artist it goes by the name of its folder, which mostly has both.
                    Text(hasArtist ? one.artist! : one.facts ?? "").small().foregroundStyle(palette.inkMuted).lineLimit(1)
                }
            } stands: {
                StandsLine(words: one.words ?? "", square: one.state == "done" ? .full : one.moves ? .open : .wrong, ink: palette.ink)
            } keys: {
                if library.line.up {
                    if one.moves { key("out", "Stop it", "stop", can) } else {
                        if one.state != "done" { key("again", "Ask again for what did not come", "again", can) }
                        key("out", "Take it off the list. No file is touched.", "off", can)
                    }
                }
            }
            NoteLine(page: page.said, row: row).padding(.bottom, page.notes[row] == nil ? 0 : 7)
            if isOpen {
                VStack(alignment: .leading, spacing: 0) {
                    if hasArtist { Text(one.facts ?? "").type(.mono, 12, line: 24).foregroundStyle(palette.inkFaint) }
                    ForEach(Array(one.files.enumerated()), id: \.offset) { _, file in
                        FileLine(name: file.name, size: file.size, last: file.words, ink: ["active", "done"].contains(file.state) ? palette.ink : nil, lastInk: file.state == "failed" ? palette.signal : nil)
                    }
                }
                .modifier(FilesBox())
                .padding(EdgeInsets(top: 4, leading: 68, bottom: 12, trailing: 0))
            }
        }
        .modifier(Foot(far: (one.percent ?? 0) / 100, isDone: one.state == "done"))
        .accessibilityElement(children: .contain)
    }

    private func key(_ sign: String, _ words: String, _ act: String, _ can: Bool) -> some View {
        GlassKey(sign: sign, words: "\(words) · \(name(one.title))", size: Refresh.trayKey, can: can, isInRow: true) { Task { await app.library.change(page, one, act) } }
    }
}

/// A small angle that points down while something is shut, and up once it is open.
struct OpenMark: View {
    let isOpen: Bool
    let ink: Color
    var body: some View {
        Path { $0.move(to: CGPoint(x: 0.75, y: 1)); $0.addLine(to: CGPoint(x: 4.25, y: 4.5)); $0.addLine(to: CGPoint(x: 7.75, y: 1)) }.stroke(ink, lineWidth: 1.5).frame(width: 8.5, height: 5.5).rotationEffect(.degrees(isOpen ? 180 : 0)).accessibilityHidden(true)
    }
}

/// A row of the wishlist: what it is, how it stands, and its keys.
private struct WantRow: View {
    let app: AppModel
    let page: TrayPage
    let row: TrayPage.Row
    let hunting: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, one = row.one, title = name(one.title), isOn = row.place != nil, can = !page.asks.contains("want \(row.id)"), isMine = one.list == "mine"
        let stands = isOn ? one.stands : ""
        BoxRow(isDim: !isOn) {
            WishCover(app: app, id: one.sleeve, album: one.opens, title: title, isSmall: true)
        } about: {
            VStack(alignment: .leading, spacing: 0) {
                Text(title).type(.sansMedium, 14, line: 20)
                Text(one.about).small().foregroundStyle(palette.inkMuted)
            }
            .lineLimit(1)
            .help(isOn && one.quiet == true ? one.line ?? "" : "")
        } stands: {
            // That it is on the list is all there is to say of most of them.
            let words = !isOn ? "Taken off your wishlist" : one.quiet == true ? "" : one.line ?? ""
            if stands.isEmpty { Text(words).small().foregroundStyle(palette.inkMuted).lineLimit(2).help(words) } else if stands == "here" {
                Button { if page.open(.waiting) { Task { await page.looks(library.engine) } } } label: { StandsLine(words: words, square: .full, ink: palette.ink, isLined: true, isRound: false).contentShape(.rect) }.buttonStyle(Plain()).hand()
            } else { StandsLine(words: words, square: stands == "wrong" ? .wrong : .open, ink: stands == "wrong" ? palette.inkMuted : palette.ink, isRound: false).help(words) }
        } keys: {
            if library.line.up {
                if isOn, one.retry == true { GlassKey(sign: "again", words: "Have deepcrate look once more · \(title)", size: 34, can: can, isInRow: true) { Task { await library.lookOnceMore(row, page) } } }
                GlassKey(sign: "search", words: "Find it on Soulseek · \(title)", size: 34, isInRow: true) { library.searchSoulseek(artist: one.artist, title: one.title) }.opacity(isOn ? 1 : 0.45)
                if isOn, hunting || isMine { GlassKey(sign: isMine ? "crate" : "artists", words: "\(isMine ? "Send it to deepcrate" : "Do it myself") · \(title)", size: 34, can: can, isInRow: true) { Task { await library.handOver(row, page) } } }
                GlassKey(sign: isOn ? "wanted" : "want", words: "\(isOn ? "Take it off your wishlist" : "Put it back") · \(title)", size: 34, on: isOn, can: can, isInRow: true) { Task { await library.turn(row, page) } }
            }
        }
        .modifier(Foot(far: isOn ? one.far : nil, bends: true))
        .accessibilityElement(children: .contain)
    }
}

// MARK: Releases

struct Releases: View {
    let app: AppModel
    let page: TrayPage
    @State private var picks = false
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        if let told = page.shown {
            let library = app.library
            if !told.coming.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    TrayHead(label: "Coming out", count: told.coming.count)
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 16, alignment: .top), count: max(1, Int((cards.room + 16) / 396))), alignment: .leading, spacing: 16) {
                        ForEach(told.coming, id: \.key) { ComingCard(app: app, page: page, one: $0) }
                    }
                }
            }
            new(told)
            HStack(spacing: 16) {
                let looking = page.wishes?.looking ?? told.looking
                Text(looking ? "Atlas is looking for new releases. It takes a couple of minutes." : "\(page.wishes?.looked ?? "").").small().foregroundStyle(palette.inkMuted)
                if !looking, library.line.up { BracketKey(words: "Look again now", can: !page.asks.contains("look")) { Task { await library.lookForReleases(page) } } }
            }
            .padding(.top, 17)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
        }
    }

    @ViewBuilder private func new(_ told: WishesTold) -> some View {
        let lists = [("fresh", "Your artists", told.fresh), ("guests", "Guests on your songs", told.guests), ("singles", "Singles", told.singles), ("ignored", "Not for me", told.ignored)].filter { !$0.2.isEmpty }
        if let on = lists.first(where: { $0.0 == page.picked }) ?? lists.first {
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: "New", count: on.2.count) {
                    PickKey(words: on.1) { picks.toggle() }
                        .under(isOpen: picks, gap: 6, at: .trailing, shut: { picks = false }) {
                            VStack(spacing: 0) {
                                ForEach(lists, id: \.0) { name, words, all in
                                    PickLine(words: words, count: all.count, on: name == on.0) { (page.picked, picks) = (name, false) }
                                }
                            }
                            .padding(.vertical, 6).frame(width: 236).background(Palette().surface1).edged(.card, Palette().lineStrong)
                        }
                }
                .zIndex(3)
                MoreCards(all: on.2, first: 24, wide: cards.artist) { ReleaseCard(app: app, page: page, one: $0, isOut: on.0 == "ignored") }.id(on.0)
            }
        } else {
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: "New")
                Text("Nothing new in the last three months.").small().foregroundStyle(palette.inkMuted)
            }
        }
    }
}

private struct PickKey: View {
    let words: String
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Button(action: press) {
            HStack(spacing: 9) { Text(words).label(); OpenMark(isOpen: false, ink: palette.inkMuted) }.foregroundStyle(palette.ink)
                .padding(.horizontal, 13).frame(height: 32).background(hovered ? palette.surface2 : .clear).edged(.card, palette.lineStrong).contentShape(.rect)
        }
        .buttonStyle(KeyStyle()).fixedSize().onHover { hovered = $0 }.hand()
    }
}

private struct PickLine: View {
    let words: String
    let count: Int
    let on: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Button(action: press) {
            HStack(spacing: 12) {
                Text(words).bodyText().foregroundStyle(on || hovered ? palette.ink : palette.inkMuted).lineLimit(1)
                Spacer(minLength: 0)
                Text("\(count)").data().foregroundStyle(palette.inkFaint)
            }
            .padding(.horizontal, 14).padding(.vertical, 8).background(hovered ? palette.surface2 : .clear).contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Fades what was left out, and lays the way back over it.
private struct LeftOut: ViewModifier {
    let app: AppModel
    /// None on an artist's page: nothing is left out there.
    let page: TrayPage?
    let one: Release
    let isOut: Bool
    /// It is no longer left out.
    var then: () -> Void = {}
    @Environment(\.palette) private var palette

    func body(content: Content) -> some View {
        content.opacity(isOut ? 0.28 : 1)
            .overlay { if isOut, let page { GeometryReader { room in BracketKey(words: "Bring back") { Task { if await app.library.leave(out: one, false, page) { then() } } }.background { palette.ground.rounded(.card) }.position(x: room.size.width / 2, y: 0.32 * room.size.height + 16) } } }
    }
}

/// Something that is not out yet: its day, in the light of its cover.
private struct ComingCard: View {
    let app: AppModel
    let page: TrayPage
    let one: Release
    @State private var hovered = false

    var body: some View {
        let library = app.library, title = name(one.title), isOut = page.leftOut.contains(one.key), quiet = Color(0xffffff, 0xb3 / 255.0), palette = Palette.boxed
        let more = [one.kind == "Album" ? nil : one.kind, one.album == nil ? nil : "Some of its songs are here"].compactMap(\.self).joined(separator: " · ")
        HStack(alignment: .bottom, spacing: 16) {
            WishCover(app: app, id: one.id, album: one.album, title: title).frame(width: 116)
            VStack(alignment: .leading, spacing: 3) {
                Text(one.day ?? "").type(.display, 26, line: 26).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).fixedSize(horizontal: false, vertical: true).padding(.bottom, 2).help(one.far.flatMap { $0.isEmpty ? nil : $0 } ?? "The day is not known yet")
                Text(title).type(.sansSemi, 14, line: 19).foregroundStyle(Color(0xf6f6f4)).lineLimit(1)
                WishArtist(app: app, one: one, ink: quiet)
                if !more.isEmpty { Text(more).data().foregroundStyle(quiet).fixedSize(horizontal: false, vertical: true) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if library.line.up {
                HStack(spacing: 6) {
                    if one.album == nil { GlassKey(sign: "out", words: "Not for me · \(title)") { Task { await library.leave(out: one, true, page) } }.opacity(hovered.orTouch ? 1 : 0) }
                    WantKey(app: app, one: one, source: "releases")
                }
                .opacity(isOut ? 0 : 1).allowsHitTesting(!isOut)
            }
        }
        .modifier(LeftOut(app: app, page: page, one: one, isOut: isOut))
        .padding(13)
        // An album whose sleeve nobody has yet is lit by the one that is here, or not at all.
        .background { BoxLight(covers: app.covers, of: one.id.map { ["/sleeve/\($0)/500"] } ?? [], orElse: one.album.map { [$0] } ?? []).inBox() }
        .edged(.player, palette.line)
        .clipped()
        .onHover { hovered = $0 }
        .environment(\.palette, palette)
        .accessibilityElement(children: .contain)
    }
}

/// A release in a grid.
struct ReleaseCard: View {
    let app: AppModel
    /// None on an artist's page: nothing is left out there, and everything is by the same one.
    let page: TrayPage?
    let one: Release
    var isOut = false
    var source = "releases"
    @State private var hovered = false
    @State private var isBack = false
    @Environment(\.coverRound) private var round
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, title = name(one.title), isOut = isOut ? !isBack : page?.leftOut.contains(one.key) == true
        VStack(alignment: .leading, spacing: 4) {
            WishCover(app: app, id: one.id, album: one.album, title: title, leavesFoot: one.album == nil)
                .environment(\.coverRound, page == nil ? round : .box)
                .overlay(alignment: .bottomTrailing) {
                    if one.album == nil, library.line.up, !isOut {
                        HStack(spacing: 6) {
                            Group {
                                if let page { GlassKey(sign: "out", words: "Not for me · \(title)") { Task { await library.leave(out: one, true, page) } } }
                                GlassKey(sign: "search", words: "Find it on Soulseek · \(title)") { library.searchSoulseek(artist: one.artist, title: one.title) }
                            }
                            .opacity(hovered.orTouch ? 1 : 0)
                            WantKey(app: app, one: one, source: source)
                        }
                        .padding(8)
                    }
                }
            Text(title).type(.sansMedium, 14, line: 20).lineLimit(1).padding(.top, 4).help(title)
            if page != nil { WishArtist(app: app, one: one, ink: palette.inkMuted) }
            Text(one.album != nil ? "In your library" : [one.day, one.kind == "Album" ? nil : one.kind].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")).type(.mono, 11, line: 16).foregroundStyle(palette.inkMuted).lineLimit(1)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .modifier(LeftOut(app: app, page: page, one: one, isOut: isOut) { isBack = true })
        .contentShape(.rect)
        .onHover { hovered = $0 }
        .accessibilityElement(children: .contain)
    }
}
