import SwiftUI

// The Fixes tab: a card for each album something is wrong with, the albums that are here twice, whatever else Doctor came
// upon, and what was taken out.

struct Fixes: View {
    let app: AppModel
    let page: TrayPage
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, ill = page.ill, up = library.line.up
        HStack(spacing: 16) {
            Text(ill.told.map { $0.checking ?? $0.about.joined(separator: " // ") } ?? "").data().foregroundStyle(palette.inkMuted).frame(maxWidth: .infinity, alignment: .leading)
            if up { BracketKey(words: "Look now", can: ill.told?.checking == nil && !ill.asks.contains(ill.told?.check.what ?? .none)) { Task { await library.lookNow(page) } }.help("Has Doctor look through the whole library now. It plays only what it has not played before.") }
        }
        .frame(minHeight: 32)
        .padding(EdgeInsets(top: -8, leading: 0, bottom: -14, trailing: 0))
        if let why = ill.wrongs["check"] ?? ill.told.flatMap({ $0.checking == nil && !($0.wrong ?? "").isEmpty ? "The last look was not finished: \($0.wrong!)" : nil }) { Text(why).small().foregroundStyle(palette.signal) }
        if ill.told == nil || ill.isEmpty {
            Text(ill.told == nil ? "Asking Library Doctor." : "Nothing needs a fix. Doctor plays every new song through at night, and what it finds stands here.").bodyText().foregroundStyle(palette.inkMuted).frame(maxWidth: 460, alignment: .leading)
        }
        if !ill.albums.isEmpty {
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 16, alignment: .top), count: max(1, Int((cards.room + 16) / 406))), alignment: .leading, spacing: 16) {
                ForEach(ill.albums) { FixCard(app: app, page: page, line: $0) }
            }
        }
        if !ill.copies.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: "Here twice", count: ill.told.flatMap { $0.copies.isEmpty ? nil : $0.copies.count })
                VStack(spacing: 16) { ForEach(ill.copies) { TwinsCard(app: app, page: page, line: $0) } }
            }
        }
        ForEach(ill.parts.filter { !$0.lines.isEmpty }) { part in
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: part.title, count: part.count > 0 ? part.count : nil) {
                    if up { ForEach(part.keys, id: \.self) { key in BracketKey(words: key.words, can: !ill.said.asks.contains(part.name)) { Task { await library.fixAll(page, part.name, key) } } } }
                }
                Text(part.about).small().foregroundStyle(palette.inkMuted).padding(EdgeInsets(top: -8, leading: 0, bottom: 14, trailing: 0))
                NoteLine(page: ill.said, row: part.name).padding(.bottom, 12)
                VStack(spacing: 0) { ForEach(part.lines) { FixRow(app: app, page: page, line: $0) } }.overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
            }
        }
        if let out = ill.told?.out, !out.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: "Taken out of the library", count: out.count) { BracketKey(words: ill.showsOut ? "Hide" : "Show") { ill.showsOut.toggle() } }
                if ill.showsOut { VStack(spacing: 0) { ForEach(out) { OutRow(app: app, page: page, one: $0) } }.padding(.top, 1).overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }.holds(page, "out") }
            }
        }
    }
}

/// A key as the engine gives it.
private struct ThingKey: View {
    let app: AppModel
    let page: TrayPage
    let one: FixThing
    let key: FixKey
    /// What it is about, for who cannot see that.
    var title: String?
    var side = 13.0, isLink = false

    var body: some View {
        if app.library.line.up {
            let can = !page.ill.asks.contains(key.what), said = "\(key.words) · \(title ?? name(one.title))"
            if let sign = key.sign {
                if key.danger == true { RedKey(sign: sign, words: key.words, can: can, size: 34, press: press).background(Color(0x050505, 0xa6 / 255.0), in: .circle).accessibilityLabel(said) } else { GlassKey(sign: sign, words: key.words, size: 34, can: can, isInRow: true, press: press).accessibilityLabel(said) }
            } else if isLink { LinkWords(words: key.words, can: can, isLined: true, press: press).small().padding(.bottom, 1).accessibilityLabel(said) } else { BracketKey(words: key.words, can: can, on: key.main == true, side: side, press: press).accessibilityLabel(said) }
        }
    }

    private func press() { Task { await app.library.fix(page, one, key) } }
}

/// What became of the last press on a thing, with Undo where there is one.
private struct FixSaid: View {
    let app: AppModel
    let page: TrayPage
    let line: FixesPage.Line
    var above = 0.0
    @Environment(\.palette) private var palette

    var body: some View {
        let wrong = page.ill.wrongs[line.id], words = wrong ?? line.went?.said ?? "", undo = line.went?.undo
        if !words.isEmpty || undo != nil {
            HStack(spacing: 12) {
                Text(words).small().foregroundStyle(wrong != nil || line.went?.isWrong == true ? palette.signal : palette.inkMuted).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
                if let undo, app.library.line.up { BracketKey(words: "Undo", can: !page.ill.asks.contains(undo)) { Task { await app.library.unfix(page, line.id) } }.accessibilityLabel("Undo · \(name(line.one.title))") }
            }
            .frame(minHeight: 28)
            .padding(.top, above)
        }
    }
}

private extension View {
    /// Faded where it was, and nothing on it can be pressed.
    func gone(_ isGone: Bool) -> some View { opacity(isGone ? 0.28 : 1).allowsHitTesting(!isGone).accessibilityHidden(isGone).disabled(isGone).animation(.easeOut(duration: 0.25), value: isGone) }
}

// MARK: An album

/// An album, lit by its cover, with each thing that is wrong with it.
private struct FixCard: View {
    let app: AppModel
    let page: TrayPage
    let line: FixesPage.Line
    @Environment(\.palette) private var outside

    var body: some View {
        let one = line.one, title = name(one.title), palette = one.cover == nil ? outside : Palette.boxed
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 16) {
                HStack(alignment: .top, spacing: 16) {
                    WishCover(app: app, id: nil, album: one.album, title: title, cover: one.cover).frame(width: 112, height: 112).accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 5) {
                        TitleWords(words: title) { [one] in if let album = one.album { app.library.go(.album(album)) } }.disabled(one.album == nil)
                        if let artist = one.artist, !artist.isEmpty { Text(artist).type(.sans, 14, line: 19).foregroundStyle(Color(0xe8e9eb)).lineLimit(1) }
                        Text(one.facts ?? "").type(.mono, 12, line: 17).foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
                        if one.wanted == true { StandsLine(words: "A clean copy is on your wishlist") }
                    }
                    .frame(maxWidth: .infinity, minHeight: 112, alignment: .bottomLeading)
                }
                ForEach(Array((one.wrongs ?? []).enumerated()), id: \.offset) { at, wrong in WrongPart(app: app, page: page, one: one, wrong: wrong) }
                Spacer(minLength: 0).frame(height: 0)
                if app.library.line.up, !one.keys.isEmpty { Wrap(gap: 8) { ForEach(one.keys, id: \.self) { ThingKey(app: app, page: page, one: one, key: $0) } }.padding(.top, -14).frame(maxHeight: .infinity, alignment: .bottom) }
            }
            .frame(maxHeight: .infinity, alignment: .top)
            .gone(line.isGone)
            FixSaid(app: app, page: page, line: line)
        }
        .padding(15)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background { if let cover = Covers.path(one.cover) { BoxLight(covers: app.covers, of: [cover]).padding(1).opacity(line.isGone ? 0.28 : 1).animation(.easeOut(duration: 0.25), value: line.isGone) } }
        .overlay { Rectangle().strokeBorder(palette.line).allowsHitTesting(false) }
        .clipped()
        .environment(\.palette, palette)
        .accessibilityElement(children: .contain)
    }
}

private struct TitleWords: View {
    let words: String
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.isEnabled) private var can

    var body: some View {
        Button(action: press) { Text(words).underline(hovered && can).type(.sansSemi, 17, line: 21).foregroundStyle(Color(0xf6f6f4)).lineLimit(2).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true) }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand(can)
    }
}

private struct WrongPart: View {
    let app: AppModel
    let page: TrayPage
    let one: FixThing
    let wrong: FixWrong
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 12) {
                StandsLine(words: wrong.words, square: wrong.isBad ? .wrong : .open).frame(maxWidth: .infinity, alignment: .leading)
                if let fine = wrong.fine { ThingKey(app: app, page: page, one: one, key: fine, title: "\(wrong.words) on \(name(one.title))", isLink: true) }
            }
            if let note = wrong.note, !note.isEmpty { Text(note).small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true) }
            if let quote = wrong.quote, !quote.isEmpty {
                Text(quote).bodyText().fixedSize(horizontal: false, vertical: true).padding(.leading, 13).overlay(alignment: .leading) { Rectangle().fill(palette.lineStrong).frame(width: 1) }
            }
            if let squares = wrong.squares {
                Wrap(gap: 4) {
                    ForEach(squares.indices, id: \.self) { at in
                        Rectangle().fill(squares[at] ? Color(0xf6f6f4) : .clear).overlay { Rectangle().strokeBorder(squares[at] ? Color(0xf6f6f4) : Color(0xf6f6f4, 0x66 / 255.0)) }.frame(width: 13, height: 13).help("\(at + 1) is \(squares[at] ? "here" : "missing")")
                    }
                }
                .accessibilityHidden(true)
            } else if let far = wrong.far { SpotBar(spot: far, look: .have) }
            if let names = wrong.names, !names.isEmpty { NamesLine(names: names, id: "\(one.key) \(wrong.kind)", page: page) }
            if let songs = wrong.songs, !songs.isEmpty {
                VStack(alignment: .leading, spacing: 10) { ForEach(Array(songs.enumerated()), id: \.offset) { SongPart(app: app, page: page, one: one, song: $1) } }
            }
            if app.library.line.up, !wrong.keys.isEmpty { Wrap(gap: 8) { ForEach(wrong.keys, id: \.self) { ThingKey(app: app, page: page, one: one, key: $0) } } }
        }
        .padding(.top, 13)
        .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
    }
}

/// The names of what is missing, the first few of them at first.
private struct NamesLine: View {
    let names: [String]
    let id: String
    let page: TrayPage
    @Environment(\.palette) private var palette

    var body: some View {
        let first = names.count > 5 && !page.ill.unfolded.contains(id) ? 4 : names.count
        Text(words(first)).small().foregroundStyle(palette.inkMuted).tint(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
            .environment(\.openURL, OpenURLAction { _ in
                page.ill.unfolded.insert(id)
                return .handled
            })
    }

    private func words(_ first: Int) -> AttributedString {
        var all = AttributedString(names.prefix(first).joined(separator: ", "))
        if first < names.count {
            var more = AttributedString("and\u{a0}\(names.count - first)\u{a0}more")
            more.link = URL(string: "atlas:more")
            more.underlineStyle = Text.LineStyle(pattern: .solid, color: palette.lineStrong)
            all += AttributedString(" ") + more
        }
        return all
    }
}

/// The whole of a song as a line: red from where nothing comes any more, or a red mark where it skips. Or how much of
/// something is here.
private struct SpotBar: View {
    enum Look { case skips, ends, have }
    let spot: Double
    let look: Look
    @Environment(\.palette) private var palette

    var body: some View {
        GeometryReader { room in
            let at = clamp(0, spot, 1) * room.size.width
            switch look {
            case .skips:
                Rectangle().fill(Color(0xf6f6f4, 0x73 / 255.0))
                Rectangle().fill(palette.signal).frame(width: 3, height: 11).offset(x: at, y: -4)
            case .ends, .have:
                HStack(spacing: 0) {
                    Rectangle().fill(Color(0xf6f6f4, look == .have ? 1 : 0xb3 / 255.0)).frame(width: at)
                    Rectangle().fill(look == .have ? Color(0xf6f6f4, 0x33 / 255.0) : palette.signal)
                }
            }
        }
        .frame(height: 3)
        .accessibilityHidden(true)
    }
}

/// The key to hear a song from a moment in it.
private struct HearKey: View {
    let app: AppModel
    let page: TrayPage
    let one: FixThing
    let song: FixSong
    let words: String
    let from: Double
    var new: Json?
    @Environment(\.palette) private var palette

    var body: some View {
        SignKey(sign: "play", words: "\(words) · \(song.title ?? "")", size: CGSize(width: 34, height: 34), icon: 14, rests: palette.ink, rim: palette.lineStrong) { Task { await app.library.hear(page, one, song, from: from, new: new) } }
    }
}

/// A song something is wrong with: where in it, a key to hear the spot, and what can be done about it by itself.
private struct SongPart: View {
    let app: AppModel
    let page: TrayPage
    let one: FixThing
    let song: FixSong
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                Text(number).data().foregroundStyle(palette.inkMuted).frame(width: 20, alignment: .trailing)
                VStack(alignment: .leading, spacing: 0) {
                    Text((song.title ?? "").isEmpty ? "No title" : song.title!).type(.sansMedium, 14, line: 19).foregroundStyle(Color(0xf6f6f4)).lineLimit(1)
                    if let words = song.words, !words.isEmpty { Text(words).small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if one.album != nil, let from = song.from { HearKey(app: app, page: page, one: one, song: song, words: "Hear where it \(song.ends ? "ends" : "skips")", from: from) } else { Color.clear.frame(width: 34, height: 1) }
            }
            // What is missing at the very end is still to be seen.
            if let spot = song.spot { SpotBar(spot: min(spot, 0.985), look: song.ends ? .ends : .skips).padding(.leading, 30) }
            if let repair = song.repair { RepairPart(app: app, page: page, one: one, song: song, repair: repair).padding(.top, 4) }
        }
    }

    private var number: String { if case .number(let track)? = song.track, track > 0 { "\(Int(track))" } else { "" } }
}

/// What can be done about one song by itself, and how far that is: search, get, hear both, put it in.
private struct RepairPart: View {
    let app: AppModel
    let page: TrayPage
    let one: FixThing
    let song: FixSong
    let repair: FixSong.Repair
    @Environment(\.palette) private var palette

    var body: some View {
        let id = "\(one.key) \(song.title ?? "")", first = page.ill.unfolded.contains(id) ? repair.copies.count : min(4, repair.copies.count)
        VStack(alignment: .leading, spacing: 10) {
            if let words = repair.words, !words.isEmpty { Text(words).small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true) }
            if let far = repair.far { SpotBar(spot: far, look: .have) }
            if first > 0 { VStack(spacing: 0) { ForEach(0..<first, id: \.self) { copy(repair.copies[$0], isFirst: $0 == 0, isLast: $0 == first - 1) } } }
            if first < repair.copies.count { LinkWords(words: "and \(repair.copies.count - first) more", can: true, isLined: true) { page.ill.unfolded.insert(id) }.small().padding(.bottom, 1) }
            ForEach(Array(repair.hear.enumerated()), id: \.offset) { heard($1) }
            if let note = repair.note, !note.isEmpty { Text(note).small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true) }
            if app.library.line.up, !repair.keys.isEmpty { Wrap(gap: 8) { ForEach(repair.keys, id: \.self) { ThingKey(app: app, page: page, one: one, key: $0, title: song.title) } } }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.leading, repair.state == "none" ? 0 : 15)
        .overlay(alignment: .leading) { if repair.state != "none" { Rectangle().fill(palette.lineStrong).frame(width: 1) } }
    }

    private func copy(_ copy: FixSong.Repair.Copy, isFirst: Bool, isLast: Bool) -> some View {
        HStack(spacing: 10) {
            Text(copy.time ?? "").type(.display, 22, line: 22).foregroundStyle(Color(0xf6f6f4)).fixedSize().frame(width: 38, alignment: .leading)
            VStack(alignment: .leading, spacing: 0) {
                Text(copy.title ?? "").type(.sansMedium, 14, line: 19).foregroundStyle(Color(0xf6f6f4))
                Text(copy.words ?? "").type(.mono, 11, line: 16).foregroundStyle(palette.inkMuted)
            }
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
            .help("\(copy.title ?? "")\n\(copy.words ?? "")")
            ForEach(copy.keys, id: \.self) { ThingKey(app: app, page: page, one: one, key: $0, title: "\(song.title ?? ""), \(copy.title ?? ""), \(copy.words ?? "")", side: 8) }
        }
        .padding(EdgeInsets(top: isFirst ? 2 : 9, leading: 0, bottom: isLast ? 2 : 10, trailing: 0))
        .overlay(alignment: .bottom) { if !isLast { Rectangle().fill(palette.line).frame(height: 1) } }
    }

    private func heard(_ file: FixSong.Repair.Heard) -> some View {
        let new = file.new.flatMap { $0 == .none ? nil : $0 }
        return HStack(spacing: 12) {
            Text(file.name).data().foregroundStyle(palette.inkMuted).fixedSize().frame(width: 38, alignment: .leading)
            SpotBar(spot: file.far, look: .ends)
            Text(file.time ?? "").data().foregroundStyle(palette.inkMuted).fixedSize()
            if one.album != nil { HearKey(app: app, page: page, one: one, song: song, words: "Hear \(new == nil ? "yours" : "the new one") from the same moment", from: file.from ?? 0, new: new) }
        }
    }
}

// MARK: The rest

/// An album that is here more than once: its copies beside each other.
private struct TwinsCard: View {
    let app: AppModel
    let page: TrayPage
    let line: FixesPage.Line
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let one = line.one, copies = one.copies ?? [], many = max(1, min(copies.count, Int((cards.room - 30 + 24) / 344)))
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 14) {
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(name(one.title)).type(.sansSemi, 17, line: 21).foregroundStyle(Color(0xf6f6f4)).lineLimit(2)
                        if let artist = one.artist, !artist.isEmpty { Text(artist).type(.sans, 14, line: 19).foregroundStyle(Color(0xe8e9eb)).lineLimit(1) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    ForEach(one.keys, id: \.self) { ThingKey(app: app, page: page, one: one, key: $0) }
                }
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 24, alignment: .top), count: many), alignment: .leading, spacing: 16) { ForEach(copies, id: \.self) { copy($0, of: one) } }
            }
            .gone(line.isGone)
            FixSaid(app: app, page: page, line: line)
        }
        .padding(15)
        .overlay { Rectangle().strokeBorder(palette.line).allowsHitTesting(false) }
    }

    private func copy(_ copy: FixThing.Copy, of one: FixThing) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .top, spacing: 14) {
                WishSleeve(app: app, id: nil, album: copy.cover, of: copy.album, title: name(one.title)).frame(width: 92, height: 92).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 5) {
                    if copy.pick { StandsLine(words: "Doctor would keep this one") }
                    Text(copy.facts ?? "").type(.sansMedium, 14, line: 19).foregroundStyle(Color(0xf6f6f4)).fixedSize(horizontal: false, vertical: true)
                    Text(copy.note ?? "").small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
                    Text(copy.folder ?? "").type(.mono, 12, line: 17).foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxHeight: .infinity, alignment: .top)
            if app.library.line.up { Wrap(gap: 8) { ForEach(copy.keys, id: \.self) { ThingKey(app: app, page: page, one: one, key: $0, title: copy.facts) } } }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// Anything else: a line, and under it one for each copy or file it is about.
private struct FixRow: View {
    let app: AppModel
    let page: TrayPage
    let line: FixesPage.Line
    @Environment(\.palette) private var palette

    var body: some View {
        let one = line.one
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 16) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(name(one.title)).type(.sansMedium, 14, line: 20).lineLimit(1)
                        Text(one.words ?? "").data().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    keys(one.keys, nil)
                }
                .frame(minHeight: 34)
                ForEach(Array((one.lines ?? []).enumerated()), id: \.offset) { _, under in
                    HStack(spacing: 16) {
                        Text(under.words).small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
                        keys(under.keys, "\(name(one.title)), \(under.words)")
                    }
                    .frame(minHeight: 34)
                    .padding(.leading, 15)
                    .overlay(alignment: .leading) { Rectangle().fill(palette.line).frame(width: 1) }
                }
            }
            .gone(line.isGone)
            FixSaid(app: app, page: page, line: line, above: 6)
        }
        .padding(EdgeInsets(top: 11, leading: 0, bottom: 12, trailing: 0))
        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
    }

    private func keys(_ all: [FixKey], _ title: String?) -> some View { HStack(spacing: 8) { ForEach(all, id: \.self) { ThingKey(app: app, page: page, one: line.one, key: $0, title: title) } }.fixedSize() }
}
