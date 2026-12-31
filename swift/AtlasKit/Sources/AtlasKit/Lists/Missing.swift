import SwiftUI

// The songs of an imported playlist that are not in the library yet: greyed, each where it belongs, with how it stands on the
// wishlist and a key that gets it. They are in no list that is played.

struct Missing: Decodable, Sendable {
    struct One: Decodable, Hashable, Sendable {
        /// The number of the song it comes behind. 0 is the very front.
        var after: Int
        var title: String?
        var artist: String?
        var album: String?
        /// Its own place on the wishlist.
        var wanted: String?
        /// How it stands, in a few words, and the whole sentence when there is more to say.
        var line: String
        var more: String?
        /// "here" in the Inbox, "moving", "wrong", or nothing.
        var stands: String
        var far: Double?
        /// The place on the wishlist that can be looked for once more.
        var retry: String?
        /// What puts it on the wishlist.
        var again: Json
    }
    var id: String?
    var songs: [One]

    /// Nobody looks for these yet.
    var open: Int { songs.count { $0.line.isEmpty } }
    /// One is on its way, or somebody looks for it.
    var moves: Bool { songs.contains { $0.stands == "moving" || (!$0.line.isEmpty && $0.stands.isEmpty && $0.wanted != nil) } }

    /// The ones that stand right behind each song, by its place in the list from 0. -1 is the very front. One whose song is
    /// not there stands at the end.
    func behind(_ tracks: [Song]) -> [Int: [One]] {
        let places = Dictionary(tracks.enumerated().compactMap { at, song in song.at.map { ($0, at) } }) { first, _ in first }
        return Dictionary(grouping: songs) { $0.after == 0 ? -1 : places[$0.after] ?? tracks.count - 1 }
    }
}

extension LibraryModel {
    /// One change to the wishlist, and then the playlist as it is now.
    @discardableResult
    func wish<Told: Decodable & Sendable>(_ command: String, _ about: Json, as: Told.Type) async -> Told? {
        do throws(Because) {
            let told = try await engine.ask(command, about, as: Told.self)
            await refreshed(quiet: true, anew: true)
            return told
        } catch {
            say(error.why, wrong: true)
            return nil
        }
    }

    func want(_ one: Missing.One) async { await wish("want_add", ["what": one.again], as: Json.self) }
    func unwant(_ one: Missing.One) async { if let id = one.wanted { await wish("want_remove", ["id": .text(id)], as: Json.self) } }

    func wantAgain(_ one: Missing.One) async {
        struct Said: Decodable, Sendable { var said: String? }
        if let id = one.retry, let words = await wish("want_again", ["id": .text(id)], as: Said.self)?.said { say(words) }
    }

    /// All that nobody looks for yet, and the way back for those only.
    func wantAll(_ missing: Missing, on page: OpenPage) async {
        struct Ids: Decodable, Sendable { var ids: [String] }
        guard let id = missing.id else { return }
        if let got = await wish("want_all", ["list": .text(id)], as: Ids.self) { page.gotAll = got.ids }
    }

    func wantNone(on page: OpenPage) async {
        guard let ids = page.gotAll else { return }
        if await wish("want_none", ["ids": .list(ids.map(Json.text))], as: Json.self) != nil { page.gotAll = nil }
    }
}

/// Said under the playlist's name.
struct MissingTold: View {
    let app: AppModel
    let page: OpenPage
    let missing: Missing
    @State private var asks = false
    @Environment(\.palette) private var palette

    var body: some View {
        let many = missing.songs.count, up = app.library.line.up
        HStack(spacing: 16) {
            Text(page.gotAll.map { "\(plural($0.count, "song", "songs")) went on your wishlist." } ?? "\(plural(many, "song is", "songs are")) not here yet. Each goes in its place once it is in your library.").small().foregroundStyle(palette.inkMuted)
            if up, page.gotAll != nil {
                BracketKey(words: "Undo", can: !asks) { $asks.during { await app.library.wantNone(on: page) } }
            } else if up, missing.open > 1 {
                BracketKey(words: missing.open == many ? "Get all \(many)" : "Get the other \(missing.open)", can: !asks) { $asks.during { await app.library.wantAll(missing, on: page) } }
            }
        }
    }
}

struct MissingRow: View {
    let app: AppModel
    let one: Missing.One
    @State private var asks = false
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards

    var body: some View {
        let library = app.library, title = name(one.title, or: "No title")
        Group {
            if window.isSmall {
                HStack(spacing: 12) {
                    Color.clear.frame(width: 28, height: 1)
                    empty(44)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(title).bodyText().lineLimit(1).opacity(0.5)
                        Text(one.artist ?? "").small().foregroundStyle(palette.ink).lineLimit(1).opacity(0.5)
                        if !one.line.isEmpty { state }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    keys
                }
                .padding(.vertical, 6)
            } else if cards.isTight {
                // As the songs around it (`SongRow`).
                Columns(gap: 8) {
                    Color.clear.frame(width: 28, height: 1)
                    empty(40)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(title).bodyText().lineLimit(1).help(title)
                        if let artist = one.artist, !artist.isEmpty { Text(artist).small().foregroundStyle(palette.ink).lineLimit(1) }
                    }
                    .opacity(0.5).frame(maxWidth: .infinity, alignment: .leading).share(1)
                    HStack(spacing: 8) {
                        if !one.stands.isEmpty || !one.line.isEmpty { state }
                        keys
                    }
                    .most(0.55 * cards.room)
                }
            } else {
                Columns(gap: 12) {
                    Color.clear.frame(width: 28, height: 1)
                    empty(40)
                    Text(title).bodyText().lineLimit(1).opacity(0.5).frame(maxWidth: .infinity, alignment: .leading).share(2).help(title)
                    Text([one.artist, one.album].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")).small().foregroundStyle(palette.ink).lineLimit(1).opacity(0.5).frame(maxWidth: .infinity, alignment: .leading).share(1)
                    HStack(spacing: 8) {
                        state
                        keys
                    }
                    .frame(width: library.shows.contains("song-rate") ? 369 : 273)
                }
            }
        }
        .padding(.horizontal, 8)
        // As high as the songs around it.
        .frame(minHeight: 56)
        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) }
        .overlay(alignment: .bottomLeading) { if let far = one.far { GeometryReader { room in Rectangle().fill(palette.ink).frame(width: room.size.width * far) }.frame(height: 1).offset(y: 1) } }
        .padding(.bottom, 1)
        .accessibilityElement(children: .contain)
        .besideHandful(app, one.wanted ?? one.retry ?? "\(title) \(one.artist ?? "")") { does }
    }

    /// The place of its cover.
    private func empty(_ side: Double) -> some View { Color.clear.frame(width: side, height: side).edged(.small, palette.line).accessibilityHidden(true) }

    /// The same as its keys do.
    private var does: [PopMenu.Row] {
        let library = app.library
        guard library.line.up else { return [] }
        var rows: [PopMenu.Row] = []
        if one.retry != nil { rows.append(.init("again", "Have deepcrate look once more") { $asks.during { await library.wantAgain(one) } }) }
        if one.wanted != nil { rows.append(.init("wanted", "Take it off your wishlist") { $asks.during { await library.unwant(one) } }) } else if one.line.isEmpty { rows.append(.init("want", "Get it") { $asks.during { await library.want(one) } }) }
        return rows
    }

    /// How far it is.
    private var state: some View {
        let library = app.library
        return HStack(spacing: 8) {
            if !one.stands.isEmpty { Rectangle().fill(one.stands == "here" ? palette.ink : one.stands == "wrong" ? palette.signal : .clear).overlay { Rectangle().strokeBorder(one.stands == "wrong" ? palette.signal : palette.ink) }.frame(width: 8, height: 8) }
            let words = Text(one.line).small().lineLimit(1).foregroundStyle(["here", "moving"].contains(one.stands) ? palette.ink : palette.inkMuted)
            if one.stands == "here" { Button { library.openInbox(.waiting) } label: { words.overlay(alignment: .bottom) { Rectangle().fill(palette.lineStrong).frame(height: 1).offset(y: 1) }.contentShape(.rect) }.buttonStyle(Plain()).hand() } else { words }
        }
        .help(one.more.flatMap { $0.isEmpty ? nil : $0 } ?? one.line)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder private var keys: some View {
        let library = app.library, title = name(one.title, or: "No title")
        if library.line.up {
            if one.retry != nil { sign("again", "Have deepcrate look once more · \(title)") { await library.wantAgain(one) } }
            if one.wanted != nil { sign("wanted", "Take it off your wishlist · \(title)") { await library.unwant(one) } } else if one.line.isEmpty {
                BracketKey(words: "Get it", can: !asks, high: 28) { $asks.during { await library.want(one) } }.help("Put it on your wishlist, where deepcrate looks for it").accessibilityLabel("Get it · \(title)")
            }
        }
    }

    private func sign(_ sign: String, _ words: String, _ act: @escaping () async -> Void) -> some View {
        SignKey(sign: sign, words: words, can: !asks, size: CGSize(width: 32, height: 32), icon: 14, rests: palette.ink, rim: .clear) { $asks.during(act) }
    }
}
