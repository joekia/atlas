import SwiftUI

// Talk a vibe: a few words, and the songs of the library that go with them. Atlas reads the words and picks the songs. What it
// understood stands under them, to be left out with a press (`docs/swift/screens.md`, section 15).

/// A page of it. The words stand where a playlist has its name, and other words there make another list.
@MainActor @Observable
final class Vibe {
    struct Part: Decodable, Hashable, Sendable, Identifiable { var id: String; var label: String; var off: Bool }
    /// A song, and the parts it goes with best.
    struct One: Decodable, Sendable {
        var song: Song
        var fits: [String]
        private enum Keys: String, CodingKey { case fits }
        init(from decoder: any Decoder) throws {
            song = try Song(from: decoder)
            fits = try decoder.container(keyedBy: Keys.self).decodeIfPresent([String].self, forKey: .fits) ?? []
        }
    }
    struct Found: Decodable, Sendable { var parts: [Part]; var said: [String]; var songs: [One]; var left: Int }

    static let tries = ["British, like Lovejoy and Panchiko. Sad, slow", "Driving at night", "90s, loud guitars, no rap", "An hour to fall asleep to", "Warm and happy, a woman sings"]
    /// The longest text Atlas reads.
    nonisolated static let letters = 400

    /// What was asked for, and what is in the field now.
    var words: String
    var typed: String
    var off: [String] = []
    private(set) var parts: [Part] = []
    private(set) var ones: [One] = []
    /// How many more fit, and those that were on show before others came.
    private(set) var left = 0
    fileprivate(set) var before: [String] = []
    fileprivate(set) var told: [String] = []
    fileprivate(set) var isWrong = false
    fileprivate(set) var asks = false
    /// Where the pointer is.
    var pointed: Int?
    fileprivate(set) var hasTries: Bool
    @ObservationIgnored fileprivate(set) var asked = 0
    /// Nothing answered what was asked last: it is asked again with the page.
    @ObservationIgnored fileprivate(set) var waits = false
    /// Whether the ones on show are only added to.
    @ObservationIgnored fileprivate(set) var adds = false

    init(words: String) { (self.words, typed, hasTries) = (words, words, words.isEmpty) }

    var songs: [Song] { ones.map(\.song) }
    var lit: [String] { pointed.flatMap { ones.indices.contains($0) ? ones[$0].fits : nil } ?? [] }
    var from: Lineup.From { .init(kind: "vibe", id: words, name: Self.name(words), cover: ones.first?.song.cover) }
    var facts: String { ones.isEmpty ? "" : "\(plural(ones.count, "song", "songs")) // \(longClock(ones.reduce(0) { $0 + ($1.song.seconds ?? 0) }))" }
    var hasOthers: Bool { left > 0 || !before.isEmpty }

    func draw(_ found: Found, more: Bool) {
        ones = more ? ones + found.songs : found.songs
        (left, parts, told, isWrong, pointed) = (found.left, found.parts, found.said, false, nil)
    }

    /// A name for the playlist out of the words.
    nonisolated static func name(_ words: String) -> String {
        let name = words.replacing(/[\s.,;:!]+$/, with: "")
        return String((name.prefix(1).uppercased() + name.dropFirst()).prefix(100))
    }
}

/// Without the room around it, and with one space for many.
func oneLine(_ words: String) -> String { words.split(whereSeparator: \.isWhitespace).joined(separator: " ") }

extension LibraryModel {
    private struct Ready: Decodable, Sendable { var ready: Bool; var why: String }

    /// Has Atlas get ready while somebody types: it forgets how to read words after a while. Hands back why it can't.
    func warmVibe() async -> String {
        let now = ContinuousClock.now
        guard line.up, warm.map({ now - $0 > .seconds(600) }) ?? true else { return "" }
        warm = now
        do throws(Because) {
            let told: Ready = try await engine.ask("vibe_ready")
            if told.ready { return "" }
            warm = nil
            return told.why
        } catch {
            warm = nil
            return error.why
        }
    }

    /// Asks for songs. With `more` they go under the ones there are, else they take their place.
    func ask(_ vibe: Vibe, more: Bool = false) async {
        vibe.asked += 1
        let mine = vibe.asked
        (vibe.waits, vibe.adds, vibe.asks) = (true, more, false)
        guard line.up else { return (vibe.told, vibe.isWrong) = (["Atlas picks the songs, and it can't be reached. They come once it can."], false) }
        vibe.asks = true
        if vibe.ones.isEmpty { (vibe.told, vibe.isWrong) = (["Going through your songs…"], false) }
        let ids = vibe.ones.map(\.song.id)
        do throws(Because) {
            let found: Vibe.Found = try await engine.ask("vibe", ["words": .text(vibe.words), "off": .list(vibe.off.map(Json.text)), "seen": .list((vibe.before + (more ? ids : [])).map(Json.text))])
            guard mine == vibe.asked else { return }
            vibe.waits = false
            vibe.draw(found, more: more)
            markFiles()
        } catch {
            engine.note("vibe: asking FAILED. \(error.why)")
            guard mine == vibe.asked else { return }
            (vibe.told, vibe.isWrong) = ([error.why], true)
        }
        vibe.asks = false
    }

    /// Asks for other words than there are, or for the same ones from the start.
    func send(_ vibe: Vibe) async {
        let words = oneLine(vibe.typed)
        guard !words.isEmpty else { return }
        if words != vibe.words { (vibe.words, vibe.off) = (words, []) }
        (vibe.before, vibe.hasTries) = ([], false)
        await ask(vibe)
    }

    /// Leaves a part out, or counts it again.
    func turn(_ part: Vibe.Part, in vibe: Vibe) async {
        vibe.off = part.off ? vibe.off.filter { $0 != part.id } : vibe.off + [part.id]
        vibe.before = []
        await ask(vibe)
    }

    /// Once all of them were on show it starts from the first again.
    func others(_ vibe: Vibe) async {
        vibe.before = vibe.left > 0 ? vibe.before + vibe.ones.map(\.song.id) : []
        await ask(vibe)
    }

    func keep(_ vibe: Vibe) async {
        let ids = vibe.ones.map { Json.text($0.song.id) }
        guard let name = await asks.name("Keep as playlist", Vibe.name(vibe.words), words: "Keep it"), let made = await change("playlist_make", ["name": .text(name), "songs": .list(ids)], as: Made.self) else { return }
        go(.playlist(made.id))
    }
}

/// The words, as large as a name, and the key that sends them.
private struct VibeLine: View {
    let app: AppModel
    @Binding var words: String
    let hint: String
    let size: Double
    var wants = 0
    let send: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(alignment: .bottom, spacing: 16) {
            LargeField(words: $words, hint: hint, size: size, most: Vibe.letters, label: "What you are in the mood for, in your own words", wants: wants, focuses: { Task { _ = await app.library.warmVibe() } }) {
                send()
                return true
            }
            SignKey(sign: "forth", words: "Find songs for it", size: CGSize(width: 39, height: 39), icon: 14, rests: palette.ink, rim: palette.lineStrong, press: send)
        }
    }
}

/// The way in, on Explore.
struct VibeBand: View {
    let app: AppModel
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Talk a vibe").label().foregroundStyle(palette.inkFaint)
            VibeLine(app: app, words: Binding { app.library.vibeTyped } set: { app.library.vibeTyped = $0 }, hint: "Sad, slow, like Panchiko", size: clamp(28, 0.027 * window.width, 42)) {
                let words = oneLine(app.library.vibeTyped)
                app.library.vibeTyped = ""
                app.library.go(.vibe(words))
            }
        }
        .frame(maxWidth: 960, alignment: .leading)
        .padding(.top, 12).padding(.bottom, 24)
    }
}

struct VibeView: View {
    let app: AppModel
    @Bindable var vibe: Vibe
    @State private var wants = 0
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, up = library.line.up
        ComposedHead(app: app, songs: vibe.songs, sign: "vibe", asks: vibe.asks) {
            VibeLine(app: app, words: $vibe.typed, hint: "Say what you are in the mood for", size: ComposedHead<EmptyView>.letters(window), wants: wants) { Task { await library.send(vibe) } }
            if !vibe.facts.isEmpty { Text(vibe.facts).data().foregroundStyle(palette.inkMuted) }
            if !vibe.parts.isEmpty {
                Wrap(gap: 8) { ForEach(vibe.parts) { part in PartKey(part: part, isFit: vibe.lit.contains(part.label)) { Task { await library.turn(part, in: vibe) } } } }
            }
            SaidLines(lines: vibe.told, isWrong: vibe.isWrong)
            if !vibe.ones.isEmpty {
                HStack(spacing: 8) {
                    ListenKeys(app: app, songs: vibe.songs, from: vibe.from)
                    if up {
                        if vibe.hasOthers { HeadKey(sign: "again", words: "Get other songs") { Task { await library.others(vibe) } }.padding(.leading, 12) }
                        HeadKey(sign: "listAdd", words: "Keep as playlist") { Task { await library.keep(vibe) } }
                    }
                }
            }
        }
        if vibe.hasTries {
            Tries(head: "Such as", all: Vibe.tries) { at in
                vibe.typed = Vibe.tries[at]
                Task { await library.send(vibe) }
            }
        }
        if !vibe.ones.isEmpty {
            let songs = vibe.songs
            VStack(alignment: .leading, spacing: 16) {
                LazyVStack(spacing: 0) {
                    Rectangle().fill(palette.line).frame(height: 1)
                    ForEach(Array(songs.enumerated()), id: \.offset) { at, song in
                        SongRow(app: app, song: song, nth: at, who: who(song)) { library.play(songs, at: at, from: vibe.from) }
                            .onHover { if $0 { vibe.pointed = at } else if vibe.pointed == at { vibe.pointed = nil } }
                    }
                }
                .handful(app, songs) { library.play(songs, at: $0, from: vibe.from) }
                .modifier(Dimmed(on: vibe.asks))
                if vibe.left > 0, up { BracketKey(words: "More like it") { Task { await library.ask(vibe, more: true) } } }
            }
            .transition(.opacity.animation(.easeOut(duration: 0.4)))
        }
        Color.clear.frame(height: 0).task {
            guard vibe.words.isEmpty else { return }
            wants += 1
            let why = await library.warmVibe()
            if !why.isEmpty, vibe.words.isEmpty { (vibe.told, vibe.isWrong) = ([why], true) }
        }
    }
}

/// What was understood. A press leaves it out, or counts it again.
private struct PartKey: View {
    let part: Vibe.Part
    let isFit: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            Text(part.label).type(.sans, 13, line: 18).strikethrough(part.off).lineLimit(1)
                .foregroundStyle(part.off ? palette.inkMuted : isFit ? palette.inkInverse : palette.ink)
                .padding(.horizontal, 12).padding(.vertical, 6)
                .background(part.off ? .clear : isFit ? palette.ink : palette.surface2)
                .overlay {
                    let edge = hovered || (isFit && !part.off) ? palette.ink : palette.lineStrong, line = StrokeStyle(lineWidth: 1, dash: part.off ? [3, 3] : [])
                    if Refresh.isOn { RoundedRectangle(cornerRadius: Refresh.round(.card), style: .continuous).strokeBorder(edge, style: line) } else { Rectangle().strokeBorder(edge, style: line) }
                }
                .rounded(.card)
                .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
        .help(part.off ? "Count it again" : "Leave it out")
        .accessibilityAddTraits(part.off ? [] : .isSelected)
    }
}

// MARK: What this page and the editor of smart playlists have in common

/// The covers of what was found, or a sign while there is nothing, and beside them what is asked.
struct ComposedHead<About: View>: View {
    let app: AppModel
    let songs: [Song]
    let sign: String
    let asks: Bool
    @ViewBuilder let about: About
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm
    @State private var breathes = false

    static func letters(_ window: CGSize) -> Double { clamp(32, 0.035 * window.width, 58) }

    var body: some View {
        let side = clamp(172, 0.19 * window.width, 306), covers = Covers.once(songs)
        (window.isSmall ? AnyLayout(VStackLayout(alignment: .leading, spacing: 20)) : AnyLayout(HStackLayout(alignment: .top, spacing: clamp(18, 0.026 * window.width, 44)))) {
            Group {
                if songs.isEmpty {
                    LargeSign(name: sign, size: 0.34 * (side - 2))
                        .foregroundStyle(palette.inkFaint)
                        .opacity(asks && breathes ? 1 : asks && !calm ? 0.35 : 1)
                        .animation(asks && !calm ? .easeInOut(duration: 1.4).repeatForever(autoreverses: true) : .default, value: breathes)
                        .frame(width: side, height: side)
                        .edged(.key, palette.lineStrong)
                        .onChange(of: asks, initial: true) { breathes = asks && !calm }
                } else { MixCovers(app: app, covers: covers, of: Covers.albums(songs), side: side).transition(.opacity.animation(.easeOut(duration: 0.4))) }
            }
            .modifier(Dimmed(on: asks))
            .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 12) { about }.frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.top, 8)
        .padding(.bottom, 24)
    }
}

/// What is there is paler while something else is asked for.
struct Dimmed: ViewModifier {
    let on: Bool
    var takes = 0.3
    @Environment(\.accessibilityReduceMotion) private var calm
    func body(content: Content) -> some View { content.opacity(on ? 0.45 : 1).animation(calm ? nil : .easeOut(duration: takes), value: on) }
}

/// A sign as large as a cover has room for, with its lines as thin as on a key.
private struct LargeSign: View {
    let name: String
    let size: Double
    var body: some View {
        Canvas { pen, room in
            for part in Sign.all[name] ?? [] { pen.stroke(part.path.applying(.init(scaleX: room.width / 14, y: room.height / 14)), with: .foreground, style: .init(lineWidth: part.stroke, lineCap: .square, lineJoin: .miter)) }
        }
        .frame(width: size, height: size)
    }
}

/// What there is to say about it.
struct SaidLines: View {
    let lines: [String]
    let isWrong: Bool
    @Environment(\.palette) private var palette
    var body: some View {
        if !lines.isEmpty {
            VStack(alignment: .leading, spacing: 4) { ForEach(lines, id: \.self) { Text($0).small().foregroundStyle(isWrong ? palette.signal : palette.inkMuted).fixedSize(horizontal: false, vertical: true) } }
        }
    }
}

struct ListenKeys: View {
    let app: AppModel
    let songs: [Song]
    let from: Lineup.From?
    var words = "Play"
    var body: some View {
        HeadKey(sign: "play", words: words, main: true, tint: app.litBy == nil ? nil : app.tint) { app.library.play(songs, at: 0, from: from) }
        HeadKey(sign: "playNext", words: "Play Next") { app.library.add(songs, next: true) }
        HeadKey(sign: "playLast", words: "Play Last") { app.library.add(songs, next: false) }
    }
}

/// Examples to start from.
struct Tries: View {
    let head: String
    let all: [String]
    let press: (Int) -> Void
    @Environment(\.palette) private var palette
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(head).label().foregroundStyle(palette.inkFaint)
            ForEach(Array(all.enumerated()), id: \.offset) { at, words in TryKey(words: words) { press(at) } }
        }
    }
}

private struct TryKey: View {
    let words: String
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Button(action: press) { Text(words).underline(hovered).type(.sans, 17, line: 26).foregroundStyle(hovered ? palette.ink : palette.inkMuted).multilineTextAlignment(.leading).padding(.vertical, 2).contentShape(.rect) }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
    }
}

extension Covers {
    /// Up to four covers of these songs, each album's once.
    nonisolated static func once(_ songs: [Song]) -> [String] {
        var all: [String] = [], albums: Set<String> = []
        for song in songs { if let cover = song.cover, !cover.isEmpty, albums.insert(song.album_id ?? cover).inserted { all.append(cover) } }
        return Array(all.prefix(4))
    }
    /// Which album each cover is of.
    nonisolated static func albums(_ songs: [Song]) -> [String: String] {
        songs.reduce(into: [:]) { all, song in if let cover = song.cover, let album = song.album_id, all[cover] == nil { all[cover] = album } }
    }
}

/// One cover alone, or up to four in a square.
struct MixCovers: View {
    let app: AppModel
    let covers: [String]
    /// Which albums they are of: they move when those do.
    var of: [String: String] = [:]
    let side: Double
    @Environment(\.palette) private var palette

    var body: some View {
        ZStack(alignment: .topLeading) {
            palette.surface2
            if covers.count == 1 { Sleeve(app: app, cover: covers[0], of: of[covers[0]]) } else {
                VStack(spacing: 0) {
                    ForEach([0, 2], id: \.self) { row in
                        HStack(spacing: 0) { ForEach(Array(covers.dropFirst(row).prefix(2)), id: \.self) { Sleeve(app: app, cover: $0, of: of[$0]).frame(width: side / 2, height: side / 2) } }
                    }
                }
                .environment(\.coverRound, .flat)
            }
        }
        .frame(width: side, height: side)
        .clipped()
        .rounded(.card)
    }
}
