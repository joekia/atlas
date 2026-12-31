import SwiftUI

// The playlists from Apple Music that are not in Navidrome yet: a tab of its own on Playlists, there for as long as one is left
// to import or to delete. Library Doctor makes an import in Navidrome with the songs that are here. The others stand greyed in
// it (`Missing.swift`).

struct ImportCard: Decodable, Sendable, Identifiable {
    var id: String
    var name: String?
    /// How many of its songs are here.
    var here: Int
    var line: [String]
    /// The path of its own cover, and the covers of up to four of its albums for when it has none.
    var art: String?
    var faces: [String]
    /// All its songs are in another one by the same name.
    var copy: Bool
    /// "" while nothing was decided, then "moving" or "wrong".
    var stands: String
    var said: String
    var isGone = false

    private enum CodingKeys: String, CodingKey { case id, name, here, line, art, faces, copy, stands, said }
}

struct ImportPage: Decodable, Sendable {
    struct One: Decodable, Hashable, Sendable { var title: String?; var artist: String?; var album: String?; var here: Bool }
    var card: ImportCard
    var songs: [One]

    private enum Keys: String, CodingKey { case songs }
    init(from decoder: any Decoder) throws {
        card = try ImportCard(from: decoder)
        songs = try decoder.container(keyedBy: Keys.self).decode([One].self, forKey: .songs)
    }
}

/// The tab, for as long as it is open. A press changes the row it is on, and nothing else moves.
@MainActor @Observable
final class Imports {
    struct Page: Decodable, Sendable { var lists: [ImportCard]; var copies: [String] }

    private(set) var lists: [ImportCard] = []
    /// What was deleted all at once. It leaves no lines behind: one key brings it all back.
    private(set) var binned: [String]?

    var open: [ImportCard] { lists.filter { !$0.isGone && $0.stands.isEmpty } }
    var there: Int { lists.count { !$0.isGone } }
    var moves: Bool { lists.contains { !$0.isGone && !$0.stands.isEmpty } }
    var shown: [ImportCard] { binned == nil ? lists : lists.filter { !$0.isGone } }

    /// What is there now. One that was deleted a moment ago keeps its line where it was, also when this answer is from just
    /// before that.
    func take(_ told: [ImportCard]) {
        let was = lists.map(\.id)
        func place(_ id: String) -> Int { was.firstIndex(of: id) ?? -1 }
        var now = told
        for gone in lists where gone.isGone {
            if let at = now.firstIndex(where: { $0.id == gone.id }) { now[at].isGone = true } else {
                now.insert(gone, at: now.firstIndex { place($0.id) > place(gone.id) } ?? now.count)
            }
        }
        lists = now
    }

    func came(_ ids: [String]) { change(ids) { ($0.stands, $0.said) = ("moving", "On its way to your playlists") } }

    func went(_ ids: [String]) {
        binned = ids.count > 1 ? ids : nil
        change(ids) { $0.isGone = true }
    }

    func back(_ ids: [String]) {
        binned = nil
        change(ids) { $0.isGone = false }
    }

    private func change(_ ids: [String], _ how: (inout ImportCard) -> Void) { for at in lists.indices where ids.contains(lists[at].id) { how(&lists[at]) } }

    /// What is asked before all of them are brought in.
    var question: String {
        let copies = open.count(where: \.copy), empty = open.count { $0.here == 0 }
        return ["Import all \(open.count) playlists? They come in within a few minutes.", copies > 0 ? "\(plural(copies, "is a copy", "are copies")) of another one." : "", empty > 0 ? "\(plural(empty, "starts", "start")) out empty, as none of its songs are here yet." : ""].filter { !$0.isEmpty }.joined(separator: " ")
    }
}

extension LibraryModel {
    private struct Ids: Decodable, Sendable { var ids: [String] }
    private func many(_ ids: [String]) -> Json { ["ids": .list(ids.map(Json.text))] }

    @discardableResult
    func bring(_ ids: [String], _ imports: Imports?) async -> Bool {
        guard let done = await change("imports_bring", many(ids), as: Ids.self) else { return false }
        imports?.came(done.ids)
        askImportsSoon()
        return true
    }

    @discardableResult
    func throwOut(_ ids: [String], _ imports: Imports?) async -> Bool {
        guard let done = await change("imports_delete", many(ids), as: Ids.self) else { return false }
        imports?.went(done.ids)
        askImportsSoon()
        return true
    }

    func putBack(_ ids: [String], _ imports: Imports) async {
        guard await change("imports_back", many(ids), as: Json.self) != nil else { return }
        imports.back(ids)
        askImportsSoon()
    }

    /// Which are copies depends on which others are there, so it is asked for again.
    private func askImportsSoon() {
        guard let page = here, page.place == .imports else { return }
        Task {
            try? await Task.sleep(for: .milliseconds(500))
            if page === here { await refreshed(quiet: true) }
        }
    }

    func bringAll(_ imports: Imports) async {
        if await asks.sure(imports.question, words: "Import them") { await bring(imports.open.map(\.id), imports) }
    }

    /// The copies as they are now: one whose other was deleted a moment ago is the only one left.
    func throwOutCopies(_ imports: Imports) async {
        do throws(Because) {
            let got: Marked<Imports.Page> = try await engine.ask("imports", ["have": nil])
            if let ids = got.page?.copies, !ids.isEmpty { await throwOut(ids, imports) }
        } catch { say(error.why, wrong: true) }
    }

    func throwOutAll(_ imports: Imports) async {
        let open = imports.open.map(\.id)
        if await asks.sure("Delete all \(open.count) from this list? Nothing in Apple Music, Navidrome or your library changes. You can undo it here right after, and later on Atlas's Playlists page, under Deleted.", words: "Delete them", warning: "Delete all of these") { await throwOut(open, imports) }
    }

    /// From the page of one: back to the tab, where it stands as what became of it.
    func decide(_ card: ImportCard, bring: Bool) async {
        let tab = trail.last { $0.place == .imports }?.imports
        if bring ? await self.bring([card.id], tab) : await throwOut([card.id], tab) { leave(.imported(card.id), for: .imports) }
    }

    /// While one is being made it is looked now and then whether it is there. Once nothing is left the tab goes. Runs for as
    /// long as the tab is on show.
    func watch(_ imports: Imports, on page: OpenPage, every: Duration = .seconds(10), stays: Duration = .seconds(8)) async {
        while !Task.isCancelled, page === here {
            if imports.there == 0 {
                try? await Task.sleep(for: stays)
                if !Task.isCancelled, page === here, imports.there == 0 { go(.playlists, keep: false) }
                return
            }
            guard imports.moves else { return }
            try? await Task.sleep(for: every)
            if !Task.isCancelled, page === here, line.up { await refreshed(quiet: true) }
        }
    }
}

/// The two tabs of Playlists, when there is a second one.
struct ListTabs: View {
    let app: AppModel
    let isApple: Bool
    let own: Int?
    let imports: Int
    @Environment(\.palette) private var palette
    @Environment(\.cards) private var cards

    var body: some View {
        let library = app.library
        if library.line.up, Refresh.isOn {
            let size = clamp(20, 0.03 * cards.room, 26)
            Rail(at: isApple ? 1 : 0) {
                TabName(words: "Playlists", count: own ?? 0, size: size, on: !isApple) { if isApple { library.go(.playlists, keep: false) } }
                TabName(words: "Apple Music", count: imports, size: size, on: isApple) { if !isApple { library.go(.imports, keep: false) } }
            }
            .frame(maxWidth: 320)
        } else if library.line.up {
            HStack(alignment: .top, spacing: 32) {
                ListTab(words: "Playlists", many: own ?? 0, isOn: !isApple) { library.go(.playlists, keep: false) }
                ListTab(words: "Apple Music", many: imports, isOn: isApple) { library.go(.imports, keep: false) }
                Spacer(minLength: 0)
            }
            .frame(height: 42.5, alignment: .top)
            .background(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
            .padding(.top, 12)
        }
    }
}

private struct ListTab: View {
    let words: String
    let many: Int
    let isOn: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button { if !isOn { press() } } label: {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(words).type(.display, 30, line: 30).textCase(.uppercase).foregroundStyle(isOn || hovered ? Color(0xf6f6f4) : palette.inkMuted)
                Text(many > 0 ? "\(many)" : "").data().foregroundStyle(isOn ? palette.inkMuted : palette.inkFaint).frame(minWidth: 7.2, alignment: .leading)
            }
            .frame(height: 42.5, alignment: .top)
            .overlay(alignment: .bottom) { if isOn { Rectangle().fill(Color(0xf6f6f4)).frame(height: 2) } }
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// Its own cover when Atlas has one, else four of its albums, one, or its first letter.
private struct ImportCover: View {
    let app: AppModel
    let card: ImportCard
    let side: Double
    @State private var hasNoArt = false

    var body: some View {
        Group {
            if let art = card.art, !hasNoArt {
                CoverView(covers: app.covers, path: art).task(id: art) { if await app.covers.picture(art, most: 400) == nil, !Task.isCancelled { hasNoArt = true } }
            } else if card.faces.count == 4 {
                Grid(horizontalSpacing: 0, verticalSpacing: 0) { ForEach([0, 2], id: \.self) { row in GridRow { ForEach([row, row + 1], id: \.self) { Sleeve(app: app, cover: card.faces[$0]) } } } }.environment(\.coverRound, .flat)
            } else if let face = card.faces.first { Sleeve(app: app, cover: face) } else {
                Text(((card.name ?? "").trimmingCharacters(in: .whitespaces).first.map(String.init) ?? "?").uppercased()).type(.display, side / 2, line: side / 2).foregroundStyle(Palette().inkMuted)
            }
        }
        .frame(width: side, height: side)
        .environment(\.coverRound, .card)
        .background(Palette().surface2)
        .clipped()
        .rounded(.card)
        .accessibilityHidden(true)
    }
}

struct ImportsView: View {
    let app: AppModel
    let page: OpenPage
    let imports: Imports
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, open = imports.open, copies = open.count(where: \.copy), up = library.line.up
        ListTabs(app: app, isApple: true, own: library.ownLists, imports: imports.there)
        VStack(alignment: .leading, spacing: 12) {
            Text(open.isEmpty ? (imports.there > 0 ? "Nothing is left to choose. This tab goes once these are in your playlists." : "Nothing is left here, so this tab goes away.") : "Import makes the playlist in Navidrome with the songs you have. The others stand greyed in it, each with its own “Get it”. Nothing in Apple Music changes.")
                .small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true).frame(maxWidth: 518.4, alignment: .leading)
            if up, open.count > 1 || imports.binned != nil {
                HStack(spacing: 8) {
                    if open.count > 1 {
                        Once { BracketKey(words: "Import all \(open.count)", can: $0, press: $1) } act: { await library.bringAll(imports) }
                        if copies > 0 { Once { BracketKey(words: "Delete \(plural(copies, "copy", "copies"))", can: $0, press: $1) } act: { await library.throwOutCopies(imports) }.help("The ones whose songs are all in another one by the same name") }
                        Once { HeadKey(sign: "bin", words: "Delete all \(open.count)", can: $0, isRed: true, press: $1) } act: { await library.throwOutAll(imports) }
                    }
                    if let ids = imports.binned {
                        Text("\(ids.count) deleted.").small().foregroundStyle(palette.inkMuted)
                        Once { BracketKey(words: "Undo", can: $0, press: $1) } act: { await library.putBack(ids, imports) }.accessibilityLabel("Undo · \(ids.count) deleted")
                    }
                }
                .frame(minHeight: 39)
                .padding(.top, 8)
            }
        }
        .padding(.top, Refresh.now(4, 0))
        LazyVStack(spacing: 0) {
            ForEach(imports.shown) { ImportRow(app: app, card: $0, imports: imports) }
            if !imports.shown.isEmpty { Rectangle().fill(palette.line).frame(height: 1) }
        }
        .padding(.top, 4)
        .task(id: [imports.moves, imports.there == 0]) { await library.watch(imports, on: page) }
    }
}

/// A key that rests until what it began is done.
private struct Once<Key: View>: View {
    @ViewBuilder let key: (Bool, @escaping () -> Void) -> Key
    let act: () async -> Void
    @State private var asks = false
    var body: some View {
        key(!asks) {
            $asks.during(act)
        }
    }
}

private struct ImportRow: View {
    let app: AppModel
    let card: ImportCard
    let imports: Imports
    @State private var hovered = false
    @State private var asks = false
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, title = name(card.name), up = library.line.up
        HStack(spacing: 16) {
            if card.isGone {
                Text("Deleted “\(title)”").small().foregroundStyle(palette.inkMuted).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                if up { BracketKey(words: "Undo", can: !asks) { $asks.during { await library.putBack([card.id], imports) } }.accessibilityLabel("Undo · \(title)") }
            } else {
                Button { library.go(.imported(card.id)) } label: {
                    HStack(spacing: 14) {
                        ImportCover(app: app, card: card, side: 56)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(title).underline(hovered).type(.sansMedium, 15, line: 21)
                            Text(card.line.joined(separator: " // ")).type(.mono, 11, line: 16).foregroundStyle(palette.inkMuted)
                            if card.copy, card.stands.isEmpty {
                                HStack(spacing: 8) { Rectangle().strokeBorder(palette.inkMuted).frame(width: 8, height: 8); Text("All its songs are in another one by this name").small().foregroundStyle(palette.inkMuted) }
                            }
                        }
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.vertical, 10)
                    .contentShape(.rect)
                    .accessibilityElement(children: .combine)
                }
                .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
                if !card.stands.isEmpty {
                    HStack(spacing: 8) { if card.stands == "wrong" { Rectangle().fill(palette.signal).frame(width: 8, height: 8) }; Text(card.said).small().multilineTextAlignment(.trailing) }.frame(maxWidth: 245, alignment: .trailing).help(card.said)
                } else if up {
                    HStack(spacing: 8) {
                        BracketKey(words: "Import", can: !asks) { $asks.during { await library.bring([card.id], imports) } }.accessibilityLabel("Import · \(title)")
                        RedKey(sign: "bin", words: "Delete · \(title)", can: !asks, size: 36, hasRing: false) { $asks.during { await library.throwOut([card.id], imports) } }
                    }
                }
            }
        }
        .frame(minHeight: card.isGone ? 44 : 76)
        .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1).offset(y: -1) }
        .padding(.top, 1)
    }
}

/// One of them, opened: its songs, with the ones that are not here greyed.
struct ImportView: View {
    let app: AppModel
    let told: ImportPage
    @State private var asks = false
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, card = told.card, title = name(card.name)
        HStack(alignment: .bottom, spacing: 16) {
            ImportCover(app: app, card: card, side: 200)
            VStack(alignment: .leading, spacing: 8) {
                Text(title).type(.display, 40, line: 40).textCase(.uppercase).fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                Text(card.line.joined(separator: " // ")).data()
                if card.stands.isEmpty, library.line.up {
                    HStack(spacing: 8) {
                        BracketKey(words: "Import", can: !asks) { decide(true) }
                        HeadKey(sign: "bin", words: "Delete · \(title)", can: !asks, isRed: true) { decide(false) }
                    }
                    .padding(.top, 8)
                }
                if !card.said.isEmpty { Text(card.said).small().foregroundStyle(palette.inkMuted) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.bottom, 16)
        LazyVStack(spacing: 0) {
            ForEach(Array(told.songs.enumerated()), id: \.offset) { at, song in
                Columns(gap: 12) {
                    Text("\(at + 1)").data().foregroundStyle(palette.inkFaint).frame(width: 34, alignment: .trailing)
                    Text(name(song.title, or: "No title")).bodyText().opacity(song.here ? 1 : 0.5).frame(maxWidth: .infinity, alignment: .leading).share(1)
                    Text([song.artist, song.album].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")).small().foregroundStyle(song.here ? palette.inkMuted : palette.ink).opacity(song.here ? 1 : 0.5).frame(maxWidth: .infinity, alignment: .leading).share(1)
                    Text(song.here ? "" : "Not here yet").small().foregroundStyle(palette.inkMuted).frame(width: 90, alignment: .trailing)
                }
                .lineLimit(1)
                .padding(.horizontal, 8)
                .frame(height: 48)
                .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) }
                .padding(.bottom, 1)
                .accessibilityElement(children: .combine)
            }
        }
    }

    private func decide(_ bring: Bool) { $asks.during { await app.library.decide(told.card, bring: bring) } }
}
