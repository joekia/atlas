import SwiftUI

// How are these two connected: two artists of the library, and the shortest chain of people between them, with a song for every
// step. Which way it goes is the engine's to say (`engine/src/credits/chain.rs`, `docs/swift/screens.md`, section 18).

/// A page of it. A press on one of the two opens a list to pick another one from.
@MainActor @Observable
final class Chain {
    enum Side: Sendable { case from, to }
    struct End: Decodable, Hashable, Sendable, Identifiable {
        var id: String
        var name: String?
        /// How many people that would put between, where it is one to pick. None when nobody links them.
        var between: Int?
    }
    struct Member: Decodable, Hashable, Sendable { var id: String?; var name: String?; var photo: String?; var artist: String? }
    /// The song of a step, whose credit it is (0 for the one above it, 1 for the one under it) and what they did.
    struct Link: Decodable, Sendable { var song: Song?; var did: String; var who: Int?; var desk: Bool }
    struct Found: Decodable, Sendable {
        var from: End
        var to: End
        /// None when nobody links them.
        var between: Int?
        var people: [Member]
        var links: [Link]
        var through: [String]
        var more: Bool

        var songs: [Song] { links.compactMap(\.song) }
        var id: String { "\(from.id) \(to.id)" }
        var name: String { "\(AtlasKit.name(from.name)) to \(AtlasKit.name(to.name))" }
        var play: Lineup.From { .init(kind: "chain", id: id, name: name, cover: songs.first?.cover) }
        var facts: String { songs.isEmpty ? "" : "\(plural(songs.count, "song", "songs")) // \(longClock(songs.reduce(0) { $0 + ($1.seconds ?? 0) }))" }
        var says: String {
            if between == nil { return "Nobody links \(AtlasKit.name(from.name)) and \(AtlasKit.name(to.name)) yet: no song of the one names anyone who leads to the other." }
            return links.contains(where: \.desk) ? "Nobody who made the music leads all the way, so this goes by way of who recorded, mixed or mastered it too." : ""
        }
        func words(_ at: Int) -> String {
            let link = links[at]
            guard let who = link.who, people.indices.contains(at + who) else { return link.did }
            return "\(AtlasKit.name(people[at + who].name)) · \(link.did)"
        }
    }

    static let name = "How are these two connected?"
    nonisolated static func between(_ many: Int) -> String { many == 0 ? "Directly" : "\(many == 1 ? "1 person" : "\(many) people") between" }

    /// The two that were asked for. One that is not known is drawn.
    fileprivate(set) var from: String?
    fileprivate(set) var to: String?
    /// The chains between them that were on show.
    fileprivate(set) var seen: [[String]] = []
    fileprivate(set) var found: Found?
    fileprivate(set) var why = ""
    fileprivate(set) var asks = false
    /// It has no answer yet: asked for again with the page.
    @ObservationIgnored fileprivate(set) var waits = false
    @ObservationIgnored fileprivate(set) var asked = 0

    /// The list that is open, what is typed in it, and which name the arrows are at.
    private(set) var open: Side?
    fileprivate(set) var ends: [End]?
    fileprivate(set) var endsWhy = ""
    var typed = "" { didSet { if typed != oldValue { at = nil } } }
    var at: Int?
    /// The list opens with the first answer.
    @ObservationIgnored fileprivate var picks: Bool

    init(_ id: String, picks: Bool = false) {
        let two = id.split(separator: " ", omittingEmptySubsequences: false).map(String.init)
        (from, to, self.picks) = (two.first.flatMap { $0.isEmpty ? nil : $0 }, two.dropFirst().first.flatMap { $0.isEmpty ? nil : $0 }, picks)
    }

    var songs: [Song] { found?.songs ?? [] }
    /// Whom the list is not about.
    var other: End? { open == .from ? found?.to : found?.from }
    var own: End? { open == .from ? found?.from : found?.to }

    /// A name with only what is typed for it: small letters, without their accents.
    nonisolated static func plain(_ name: String) -> String { name.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: nil) }
    private func sifted(_ all: [End]) -> [End] {
        let typed = Self.plain(typed.trimmingCharacters(in: .whitespaces))
        return typed.isEmpty ? all : all.filter { Self.plain($0.name ?? "").contains(typed) }
    }
    var linked: [End] { sifted((ends ?? []).filter { $0.between != nil }) }
    var unlinked: [End] { sifted((ends ?? []).filter { $0.between == nil && $0.id != other?.id }) }

    fileprivate func opens(_ side: Side?) { (open, ends, endsWhy, typed, at) = (side, nil, "", "", nil) }
    func shut() { if open != nil { opens(nil) } }
}

extension LibraryModel {
    /// To the page, with whom nobody named yet to be picked.
    func chain(from artist: ArtistPage) { go(.chain("\(artist.id) ", picks: true)) }

    /// Asks for the chain. `luck` is what two others are drawn by.
    func ask(_ chain: Chain, luck: String = "") async {
        chain.asked += 1
        let mine = chain.asked
        (chain.waits, chain.asks) = (true, true)
        do throws(Because) {
            let found: Chain.Found = try await engine.ask("chain", [
                "from": chain.from.map(Json.text) ?? .none, "to": chain.to.map(Json.text) ?? .none, "seen": .list(chain.seen.map { .list($0.map(Json.text)) }),
                "luck": .text(luck.isEmpty ? ExplorePage.today() : luck), "whole": true,
            ])
            guard mine == chain.asked else { return }
            // Every way was on show: it starts from the first.
            if chain.seen.contains(found.through) { chain.seen = [] }
            (chain.waits, chain.why, chain.from, chain.to) = (false, "", found.from.id, found.to.id)
            withAnimation(.easeOut(duration: 0.4)) { chain.found = found }
            // The page is the one of these two from now on, also for who comes back to it.
            for page in trail + [here].compactMap(\.self) { if case .chain(let its) = page.content, its === chain { page.place = .chain(found.id) } }
            if showsPhotos { askPhotos() }
            markFiles()
            if chain.picks {
                chain.picks = false
                openEnds(.to, of: chain)
            }
        } catch {
            engine.note("chain: asking FAILED. \(error.why)")
            guard mine == chain.asked else { return }
            chain.why = error.why
        }
        chain.asks = false
    }

    /// The list of everyone who can be there. Again shuts it.
    func openEnds(_ side: Chain.Side, of chain: Chain) {
        if chain.open == side { return chain.shut() }
        guard chain.found != nil else { return }
        chain.opens(side)
        guard let other = chain.other?.id else { return }
        Task {
            var got: [Chain.End] = [], why = ""
            do throws(Because) { got = try await engine.ask("chain_ends", ["other": .text(other)]) } catch {
                why = error.why
                engine.note("chain: the artists could not be listed. \(why)")
            }
            if chain.open == side, chain.other?.id == other { (chain.ends, chain.endsWhy) = (got, why) }
        }
    }

    /// Puts another artist at the end that is open. The one at the other end, picked here, changes places with this one.
    func pick(_ id: String, in chain: Chain) async {
        guard let side = chain.open else { return }
        chain.shut()
        if side == .from {
            if chain.to == id { chain.to = chain.from }
            chain.from = id
        } else {
            if chain.from == id { chain.from = chain.to }
            chain.to = id
        }
        chain.seen = []
        await ask(chain)
    }

    func anotherWay(_ chain: Chain) async {
        guard let found = chain.found else { return }
        chain.seen.append(found.through)
        await ask(chain)
    }

    func twoOthers(_ chain: Chain) async {
        (chain.from, chain.to, chain.seen) = (nil, nil, [])
        await ask(chain, luck: String(Double.random(in: 0..<1)))
    }

    func keep(_ chain: Chain) async {
        guard let found = chain.found else { return }
        let ids = found.songs.map { Json.text($0.id) }
        guard let name = await asks.name("Keep as playlist", String(found.name.prefix(100)), words: "Keep it"), let made = await change("playlist_make", ["name": .text(name), "songs": .list(ids)], as: Made.self) else { return }
        go(.playlist(made.id))
    }

    /// The two of the day, for Explore: who they are, and how many are between them.
    func askPair(for page: OpenPage) {
        guard page.pair == nil else { return }
        Task {
            guard let pair = await engine.tried("chain", ["from": nil, "to": nil, "seen": [], "luck": .text(ExplorePage.today()), "whole": false], as: Chain.Found.self, or: "chain: no two for today.") else { return }
            withAnimation(.easeOut(duration: 0.3)) { page.pair = pair }
        }
    }
}

// MARK: The page

struct ChainView: View {
    let app: AppModel
    let page: OpenPage
    let chain: Chain
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    private var big: Double { cards.room <= 700 ? min(170, (cards.room - 60) / 2) : 260 }

    var body: some View {
        let library = app.library, found = chain.found
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .top, spacing: 0) {
                if let found {
                    EndCard(app: app, chain: chain, side: .from, end: found.from, big: big).zIndex(1)
                    Way(app: app, found: found, wide: max(60, cards.room - 2 * big), high: big)
                    EndCard(app: app, chain: chain, side: .to, end: found.to, big: big).zIndex(1)
                }
            }
            .frame(maxWidth: .infinity, minHeight: big, alignment: .topLeading)
            .modifier(Dimmed(on: chain.asks, takes: 0.2))
            .zIndex(2)
            let says = !chain.why.isEmpty ? chain.why : found?.says ?? (chain.asks ? "Going through who made your songs…" : "")
            if !says.isEmpty { Text(says).small().foregroundStyle(chain.why.isEmpty ? palette.inkMuted : palette.signal).fixedSize(horizontal: false, vertical: true) }
            if let found {
                let songs = found.songs, isLast = !found.more && chain.seen.isEmpty
                if !songs.isEmpty { Text(found.facts).data() }
                HStack(spacing: 8) {
                    if !songs.isEmpty { ListenKeys(app: app, songs: songs, from: found.play, words: "Play the chain") }
                    if !isLast { HeadKey(sign: "again", words: "Another way") { Task { await library.anotherWay(chain) } }.padding(.leading, 12) }
                    HeadKey(sign: "shuffle", words: "Two other artists") { Task { await library.twoOthers(chain) } }.padding(.leading, !songs.isEmpty && isLast ? 12 : 0)
                    if !songs.isEmpty, library.line.up { HeadKey(sign: "listAdd", words: "Keep as playlist") { Task { await library.keep(chain) } } }
                }
                .padding(.top, -4)
                Steps(app: app, found: found)
                    .modifier(Dimmed(on: chain.asks, takes: 0.2))
                    .padding(.top, 12)
                    .id(found.id + found.through.joined())
                    .transition(.opacity)
            }
        }
        // On a page that was scrolled, the top of the list can be out of sight.
        .onChange(of: chain.open) {
            guard chain.open != nil, page.scrolled > 44 else { return }
            withAnimation(calm ? nil : .easeInOut(duration: 0.35)) { page.scroll.scrollTo(y: 44) }
        }
    }
}

/// One of the two. What it is for is on it: another one can be picked.
private struct EndCard: View {
    let app: AppModel
    let chain: Chain
    let side: Chain.Side
    let end: Chain.End
    let big: Double
    @State private var hovered = false
    @State private var high = 0.0
    @Environment(\.cards) private var cards
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
        let isTo = side == .to, isOpen = chain.open == side, on = hovered || isOpen, size = clamp(24, 0.031 * window.width, 40), wide = min(340, cards.room)
        Button { app.library.openEnds(side, of: chain) } label: {
            VStack(alignment: isTo ? .trailing : .leading, spacing: 0) {
                PhotoView(app: app, photo: app.library.photos[end.id], grows: hovered, ratio: 1, sign: 44)
                    .frame(width: big, height: big)
                    .cutAsPicture()
                    .overlay { if hovered { KeyShape(round: Refresh.now(0, 10)).strokeBorder(palette.ink) } }
                    .padding(.bottom, 9)
                Text(name(end.name)).type(.display, size, line: size, tracking: 0.01).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).multilineTextAlignment(isTo ? .trailing : .leading).fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 10) {
                    Text("Pick another").type(.mono, 12, line: 16, tracking: 0.08).fontWeight(.medium).textCase(.uppercase).fixedSize()
                    Path { $0.addLines([.init(x: 6.75, y: 0), .init(x: 6.75, y: 6.75), .init(x: 0, y: 6.75)]) }.stroke(lineWidth: 1.5).frame(width: 7.5, height: 7.5).rotationEffect(.degrees(45)).offset(y: -2)
                }
                .padding(.horizontal, 11).padding(.vertical, 8)
                .foregroundStyle(on ? palette.inkInverse : palette.ink)
                .background(on ? palette.ink : .clear)
                .edged(.key, on ? palette.ink : Color(0xffffff, 0x66 / 255.0))
                .padding(.top, 10)
            }
            .frame(width: big, alignment: isTo ? .trailing : .leading)
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
        .accessibilityLabel("\(name(end.name)). Pick another artist")
        .onGeometryChange(for: CGFloat.self, of: \.size.height) { high = $0 }
        // Over the picture and above the key that opened it: the page need not move for it.
        .overlay(alignment: isTo ? .topTrailing : .topLeading) {
            if isOpen { EndsMenu(app: app, chain: chain).frame(width: wide, height: max(300, high - 40)).fixedSize().transition(.offset(y: -4).combined(with: .opacity).animation(.easeOut(duration: 0.16))) }
        }
        .pressedOutside(isOpen, also: CGRect(x: isTo ? big - wide : 0, y: 0, width: wide, height: max(300, high - 40))) { chain.shut() }
    }
}

/// The line from the middle of the one picture to the middle of the other, with the faces of who is between them.
private struct Way: View {
    let app: AppModel
    let found: Chain.Found
    let wide: Double
    let high: Double
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let middle = Array(found.people.dropFirst().dropLast()), many = Double(middle.count), isNarrow = cards.room <= 700
        let gap = isNarrow ? 3.0 : 6.0, side = isNarrow ? 4.0 : 10.0, room = wide - 2 * side - gap * max(0, many - 1)
        let size = many == 0 ? 0 : min(isNarrow ? 40 : 56, room / many), free = max(0, room - many * size) / (many + 1), linked = found.between != nil
        ZStack(alignment: .topLeading) {
            Path { $0.move(to: .init(x: 0, y: high / 2 + 0.5)); $0.addLine(to: .init(x: wide, y: high / 2 + 0.5)) }
                .stroke(palette.ink.opacity(linked ? 0.75 : 0.4), style: .init(lineWidth: 1, dash: linked ? [] : [3, 3]))
            ForEach(Array(middle.enumerated()), id: \.offset) { at, one in
                Between(app: app, one: one, size: size).offset(x: side + free + Double(at) * (size + gap + free), y: (high - size) / 2)
            }
            Text(found.between.map(Chain.between) ?? "Not yet").label().foregroundStyle(palette.inkMuted).multilineTextAlignment(.center).frame(width: wide).offset(y: high / 2 + 42)
        }
        .frame(width: wide, height: high, alignment: .topLeading)
    }
}

/// Where a press on somebody of the chain leads to: an artist of the library has a page of their own.
private extension Chain.Member {
    var place: Place? { artist.map(Place.artist) ?? id.map(Place.person) }
}

private struct MemberFace: View {
    let app: AppModel
    let one: Chain.Member
    let size: Double
    var ground = Color(0xffffff, 0x12 / 255.0)
    var body: some View {
        if let artist = one.artist { PhotoView(app: app, photo: app.library.photos[artist], grows: false, ratio: 1, sign: 0.46 * size).frame(width: size, height: size).cutAsPicture().environment(\.coverRound, .card) } else { FaceView(app: app, photo: one.photo, size: size, ground: ground) }
    }
}

private struct Between: View {
    let app: AppModel
    let one: Chain.Member
    let size: Double
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button { one.place.map { app.library.go($0) } } label: { MemberFace(app: app, one: one, size: size, ground: Color(0x17181b)).background(palette.ground, in: .rect(cornerRadius: one.artist == nil ? 0 : Refresh.corner(0, .card), style: .continuous)).contentShape(.rect) }
            .buttonStyle(Plain()).disabled(one.place == nil).hand(one.place != nil)
            .onHover { hovered = $0 }
            .overlay { if hovered, one.place != nil { if Refresh.isOn, one.artist != nil { RoundedRectangle(cornerRadius: Refresh.round(.card), style: .continuous).inset(by: -2.5).stroke(palette.ink) } else { Rectangle().inset(by: -2.5).stroke(palette.ink) } } }
            .help(name(one.name)).accessibilityLabel(name(one.name))
    }
}

/// Everyone from the one down to the other, and between two of them the song they are both on.
private struct Steps: View {
    let app: AppModel
    let found: Chain.Found
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let songs = found.songs
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(found.people.enumerated()), id: \.offset) { at, one in
                Who(app: app, one: one)
                if found.links.indices.contains(at) {
                    let link = found.links[at], nth = found.links.prefix(at).count { $0.song != nil }
                    Group {
                        if let song = link.song {
                            SongRow(app: app, song: song, nth: nth, did: found.words(at), isBare: true, room: cards.room) { app.library.play(songs, at: nth, from: found.play) }.help(found.words(at))
                        } else {
                            Text("\(found.words(at)). The song can't be fetched right now.").small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true).padding(.horizontal, 8).padding(.vertical, 10).frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                    .padding(.vertical, 12).padding(.leading, 37)
                    .overlay(alignment: .leading) { Rectangle().fill(palette.lineStrong).frame(width: 1) }
                    .padding(.leading, 28)
                }
            }
        }
        .handful(app, songs) { app.library.play(songs, at: $0, from: found.play) }
    }

    private struct Who: View {
        let app: AppModel
        let one: Chain.Member
        @State private var hovered = false
        @Environment(\.window) private var window

        var body: some View {
            let size = clamp(24, 0.026 * window.width, 34)
            Button { one.place.map { app.library.go($0) } } label: {
                HStack(spacing: 16) {
                    MemberFace(app: app, one: one, size: 56)
                    Text(name(one.name)).underline(hovered && one.place != nil).type(.display, size, line: 1.05 * size, tracking: 0.01).textCase(.uppercase).lineLimit(1).foregroundStyle(Color(0xf6f6f4))
                }
                .contentShape(.rect)
            }
            .buttonStyle(Plain()).disabled(one.place == nil).onHover { hovered = $0 }.hand(one.place != nil)
        }
    }
}

// MARK: Picking an artist

/// Everyone who can be there, with how many people that would put between, and then whom nothing links with the other one yet.
private struct EndsMenu: View {
    let app: AppModel
    let chain: Chain
    @FocusState private var types: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        let linked = chain.linked, unlinked = chain.unlinked
        VStack(spacing: 10) {
            TextField("", text: Binding { chain.typed } set: { chain.typed = String($0.prefix(100)) }, prompt: Text("Type a name").foregroundStyle(palette.inkFaint))
                .textFieldStyle(.plain).autocorrectionDisabled()
                .font(Face.mono.font(12)).foregroundStyle(palette.ink)
                .focused($types)
                .padding(.horizontal, 13).frame(height: 34)
                .edged(.key, palette.lineStrong)
                .overlay { if types { KeyShape(round: Refresh.now(0, 8.5)).stroke(palette.ink).padding(-2.5) } }
                .padding(.horizontal, 12)
                .accessibilityLabel("Type a name")
                .onKeyPress(keys: [.downArrow, .upArrow, .escape]) { key in
                    switch key.key {
                    case .downArrow: if !linked.isEmpty { chain.at = min((chain.at ?? -1) + 1, linked.count - 1) }
                    case .upArrow: chain.at = chain.at.flatMap { $0 > 0 ? $0 - 1 : nil }
                    default: chain.shut()
                    }
                    return .handled
                }
                .onSubmit { if let one = linked.dropFirst(chain.at ?? 0).first { choose(one) } }
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        if chain.ends == nil || !chain.endsWhy.isEmpty {
                            says(chain.endsWhy.isEmpty ? "Looking who is linked…" : chain.endsWhy, isWrong: !chain.endsWhy.isEmpty)
                        } else if linked.isEmpty, unlinked.isEmpty { says("No artist by that name.") }
                        ForEach(Array(linked.enumerated()), id: \.element.id) { at, one in
                            EndRow(end: one, isOwn: one.id == chain.own?.id, isOn: chain.at == at) { choose(one) }
                        }
                        if !unlinked.isEmpty {
                            Text("Nobody links these with \(name(chain.other?.name)) yet").label().foregroundStyle(palette.inkFaint).fixedSize(horizontal: false, vertical: true)
                                .padding(EdgeInsets(top: 14, leading: 12, bottom: 8, trailing: 12)).frame(maxWidth: .infinity, alignment: .leading)
                                .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1).offset(y: -1) }.padding(.top, 9)
                            ForEach(unlinked) { one in Text(name(one.name)).bodyText().lineLimit(1).foregroundStyle(palette.inkFaint).padding(.horizontal, 12).frame(height: 32) }
                        }
                    }
                    .padding(.bottom, 8)
                }
                .scrollBounceBehavior(.basedOnSize)
                .fadesOut()
                .onChange(of: chain.at) { if let at = chain.at, linked.indices.contains(at) { reader.scrollTo(linked[at].id, anchor: Refresh.now(nil, .center)) } }
            }
        }
        .padding(.top, 12)
        .padding(1)
        .background(Palette().surface1)
        .edged(.card, palette.lineStrong)
        .onAppear { types = true }
    }

    private func choose(_ one: Chain.End) { Task { await app.library.pick(one.id, in: chain) } }
    private func says(_ words: String, isWrong: Bool = false) -> some View { Text(words).small().foregroundStyle(isWrong ? palette.signal : palette.inkMuted).padding(.horizontal, 12).padding(.vertical, 8) }
}

private struct EndRow: View {
    let end: Chain.End
    /// The one that is there now.
    let isOwn: Bool
    /// The arrows are at it.
    let isOn: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let on = hovered || isOn
        Button(action: press) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(name(end.name)).underline(isOwn).bodyText().lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                Text(end.between.map { $0 == 0 ? "Directly" : "\($0) between" } ?? "").data().foregroundStyle(on ? palette.inkInverse : palette.inkMuted).fixedSize()
            }
            .foregroundStyle(on ? palette.inkInverse : palette.ink)
            .padding(.horizontal, 12).frame(height: 32)
            .background(on ? palette.ink : .clear)
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
        .accessibilityElement(children: .combine)
    }
}

// MARK: The way in, on Explore

/// The two of the day: who they are, and how many are between them. Who that is, is on the page.
struct ChainBand: View {
    let app: AppModel
    let pair: Chain.Found
    @State private var hovered = false
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
        let size = clamp(28, 0.027 * window.width, 42), many = pair.between ?? 0
        VStack(alignment: .leading, spacing: 8) {
            Text(Chain.name).label().foregroundStyle(palette.inkFaint)
            Button { app.library.go(.chain(pair.id)) } label: {
                HStack(spacing: 18) {
                    title(pair.from, size, .leading)
                    HStack(spacing: 0) {
                        Spacer(minLength: 0)
                        ForEach(0..<many, id: \.self) { _ in Rectangle().fill(palette.ink).frame(width: 9, height: 9); Spacer(minLength: 0) }
                    }
                    .frame(minWidth: 70, maxWidth: .infinity).frame(height: 9)
                    .background { Rectangle().fill(palette.ink.opacity(0.55)).frame(height: 1) }
                    title(pair.to, size, .trailing)
                }
                .padding(.top, 6).padding(.bottom, 10)
                .overlay(alignment: .bottom) { Rectangle().fill(hovered ? palette.ink : palette.lineStrong).frame(height: 1).offset(y: 1) }
                .padding(.bottom, 1)
                .contentShape(.rect)
            }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
            .accessibilityLabel("How are \(name(pair.from.name)) and \(name(pair.to.name)) connected? \(Chain.between(many))")
        }
        .frame(maxWidth: 960, alignment: .leading)
        .padding(.top, 12).padding(.bottom, 16)
    }

    private func title(_ end: Chain.End, _ size: Double, _ at: TextAlignment) -> some View {
        Text(name(end.name)).type(.display, size, line: size, tracking: 0.012).textCase(.uppercase).foregroundStyle(palette.ink).multilineTextAlignment(at).fixedSize(horizontal: false, vertical: true).layoutPriority(1)
    }
}
