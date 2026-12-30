import SwiftUI

// A search on Soulseek: who has it, and how good and how soon (`engine/src/inbox.rs`, `found`).

struct Copy: Decodable, Hashable, Sendable {
    struct File: Decodable, Hashable, Sendable { var name: String?; var size: String?; var time: String? }
    struct Order: Decodable, Hashable, Sendable { var quality: Int; var size: Int; var speed: Int }
    var user: String, dir: String
    var title: String?, parent: String?, quality: String?, facts: String?, line: String?
    var free: Bool
    /// How far it is, when it was asked for already.
    var state: String?
    var files: Int?
    var order: Order
    var list: [File]
    var key: String { "\(user)/\(dir)" }
}

/// All of a folder of somebody's.
struct CopyFolder: Decodable, Sendable { var files: Int?; var facts: String?; var list: [Copy.File]; var others: [Copy.File] }

struct SeekTold: Decodable, Sendable { var id: String; var words: String?; var line: String?; var running: Bool; var lossless: [Copy]; var lossy: [Copy] }

@MainActor @Observable
final class SeekPage {
    enum Sort: String, CaseIterable, Sendable {
        case best, quality, size, speed
        var words: String { self == .best ? "Best first" : rawValue.capitalized }
    }
    /// How they stand, for every search until the app is closed.
    @ObservationIgnored private static var sorted = Sort.best
    static let rows = 20

    private(set) var told: SeekTold
    /// What came while the pointer was among the rows. It takes its place once that has left, or when it is asked for.
    private(set) var later: SeekTold?
    var sort = SeekPage.sorted { didSet { Self.sorted = sort; catchUp() } }
    /// Whether copies with a loss are on show. Until somebody says so, only when there are none without.
    private var unfolded: Bool?
    private(set) var many = [true: SeekPage.rows, false: SeekPage.rows]
    var opened: Set<String> = []
    private(set) var whole: [String: CopyFolder] = [:]
    private(set) var asked: Set<String> = []
    let notes = RowNotes()
    @ObservationIgnored var isPointed = false { didSet { if !isPointed { catchUp() } } }
    @ObservationIgnored var mark: String?

    init(_ told: SeekTold, mark: String?) { (self.told, self.mark) = (told, mark) }

    func took(_ now: SeekTold) {
        later = now
        if !isPointed || count(now) == 0 { catchUp() }
    }

    func catchUp() {
        guard let now = later else { return }
        (told, later) = (now, nil)
        // What was asked for says itself how it stands from now on.
        asked.subtract((now.lossless + now.lossy).filter { !($0.state ?? "").isEmpty }.map(\.key))
    }

    private func count(_ told: SeekTold) -> Int { told.lossless.count + told.lossy.count }
    /// How many more there are than are on show.
    var more: Int { later.map { max(0, count($0) - count(told)) } ?? 0 }
    var isNone: Bool { count(told) == 0 }
    var showsLossy: Bool { unfolded ?? told.lossless.isEmpty }
    func fold() { unfolded = !showsLossy; catchUp() }
    func showMore(_ lossless: Bool) { many[lossless]! += 2 * Self.rows; catchUp() }

    func all(_ lossless: Bool) -> [Copy] {
        let all = lossless ? told.lossless : told.lossy
        return switch sort {
        case .best: all
        case .quality: all.sorted { $0.order.quality < $1.order.quality }
        case .size: all.sorted { $0.order.size < $1.order.size }
        case .speed: all.sorted { $0.order.speed < $1.order.speed }
        }
    }

    func state(_ one: Copy) -> String { asked.contains(one.key) ? "queued" : one.state ?? "" }
    func wasAsked(_ one: Copy) { asked.insert(one.key) }
    func has(_ folder: CopyFolder, of one: Copy) { whole[one.key] = folder }
}

extension LibraryModel {
    /// Searches Soulseek for what was typed, and shows what is found as it comes.
    func searchSoulseek(_ words: String) { Task { await seek(["words": .text(words)]) } }
    /// Or for something by somebody.
    func searchSoulseek(artist: String?, title: String?) { Task { await seek(["artist": .text(artist ?? ""), "title": .text(title ?? "")]) } }

    func seek(_ what: Json) async {
        struct Begun: Decodable, Sendable { var id: String; var words: String }
        guard !trays.seeks else { return say("Soulseek is still being asked for the search before this one. Try again in a moment.", wrong: true) }
        trays.seeks = true
        defer { trays.seeks = false }
        let from = here
        say("Asking Soulseek.")
        do throws(Because) {
            let begun: Begun = try await engine.ask("soulseek_search", ["what": what])
            // It can take a while. Whoever went on to something else stays there.
            if from === here, !isCovered() { return go(.soulseek(begun.id)) }
            trayPage?.soon()
            say("The search for \"\(begun.words)\" is in the Inbox.")
        } catch { say(error.why, wrong: true) }
    }

    /// Asks once more for what is on show, and changes it in place.
    func ask(_ page: SeekPage) async {
        await again { () async throws(Because) in
            let got: Marked<SeekTold> = try await engine.ask("soulseek_found", ["id": .text(page.told.id), "have": page.mark.map(Json.text) ?? .none])
            guard let told = got.page else { return }
            page.mark = got.mark
            page.took(told)
        }
    }

    /// Says what could not be asked, until it can be again.
    func again(_ ask: () async throws(Because) -> Void) async {
        let page = here
        do throws(Because) {
            try await ask()
            if page === here, trays.isWrong { say("") }
            trays.isWrong = false
        } catch {
            guard page === here else { return }
            trays.isWrong = true
            say(error.why, wrong: true)
        }
    }

    func take(_ one: Copy, _ page: SeekPage) async {
        let done = await page.notes.does(one.key) { () async throws(Because) -> String? in
            try await engine.ask("soulseek_take", ["user": .text(one.user), "dir": .text(one.dir), "search": .text(page.told.id), "whole": .yes(page.whole[one.key] != nil)], as: Said?.self)?.said
        }
        guard done else { return }
        page.wasAsked(one)
        stale { $0.tab == .inbox }
    }

    func seeAll(_ one: Copy, _ page: SeekPage) async {
        await page.notes.does(one.key) { () async throws(Because) -> String? in
            page.has(try await engine.ask("soulseek_folder", ["user": .text(one.user), "dir": .text(one.dir)]), of: one)
            return nil
        }
    }
}

struct SeekView: View {
    let app: AppModel
    let page: SeekPage
    /// What was typed over the words that were searched for.
    @State private var typed: String?
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let told = page.told, room = cards.room, up = app.library.line.up
        let words = Binding { typed ?? told.words ?? "" } set: { typed = $0 }
        VStack(alignment: .leading, spacing: Refresh.now(30, 24)) {
            let about = VStack(alignment: .leading, spacing: 10) {
                BigName(words: told.words ?? "", size: clamp(34, 0.06 * room, 68))
                Text([told.line ?? "", told.running ? "still searching" : ""].filter { !$0.isEmpty }.joined(separator: "  //  ")).data().foregroundStyle(palette.inkMuted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if room >= 620 {
                HStack(alignment: .bottom, spacing: 24) {
                    about
                    if up { SeekField(app: app, words: words).frame(width: 276) }
                }
            } else { VStack(alignment: .leading, spacing: 16) { about; if up { SeekField(app: app, words: words).frame(maxWidth: 276) } } }
            if page.isNone {
                Text(told.running ? "Asking around. The first answers take a few seconds." : "Nobody who is on Soulseek just now has it. Fewer words find more, and it may be there tomorrow.").bodyText().foregroundStyle(palette.inkMuted).frame(maxWidth: 460, alignment: .leading)
            } else {
                VStack(alignment: .leading, spacing: 32) {
                    if told.lossless.count + told.lossy.count > 1 || page.more > 0 {
                        Wrap(gap: 8, centres: true) {
                            Text("Sort").label().foregroundStyle(palette.inkFaint)
                            ForEach(SeekPage.Sort.allCases, id: \.self) { sort in BracketKey(words: sort.words, on: page.sort == sort) { page.sort = sort } }
                            if page.more > 0 { BracketKey(words: "Show \(page.more) more") { page.catchUp() } }
                        }
                        .padding(.bottom, -8)
                    }
                    part("Lossless", true)
                    part("MP3 and the like", false)
                }
                .onHover { page.isPointed = $0 }
            }
        }
        .trayLook()
        .onChange(of: page.told.words) { typed = nil }
        .task {
            while !Task.isCancelled {
                try? await Task.sleep(for: page.told.running || page.later?.running == true ? .seconds(2) : .seconds(15), tolerance: .milliseconds(300))
                if !Task.isCancelled, app.library.trays.isSeen(), !app.nowIsOpen, app.library.line.up { await app.library.ask(page) }
            }
        }
    }

    @ViewBuilder private func part(_ title: String, _ lossless: Bool) -> some View {
        let all = page.all(lossless), shows = lossless || page.showsLossy, many = min(all.count, page.many[lossless]!)
        if !all.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: title, count: all.count) { if !lossless, !page.told.lossless.isEmpty { BracketKey(words: page.showsLossy ? "Hide" : "Show") { page.fold() } } }
                if shows {
                    Rectangle().fill(palette.line).frame(height: 1)
                    LazyVStack(spacing: 0) { ForEach(all.prefix(many), id: \.key) { CopyRow(app: app, page: page, one: $0, lossless: lossless) } }
                    if many < all.count { BracketKey(words: "More · \(all.count - many)") { page.showMore(lossless) }.padding(.top, 16) }
                }
            }
        }
    }
}

/// The name of what a page is about, as large as its place allows.
struct BigName: View {
    let words: String
    let size: Double
    var body: some View {
        Text(words).type(.display, size, line: 0.94 * size).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).fixedSize(horizontal: false, vertical: true).padding(.leading, -0.02 * size).accessibilityAddTraits(.isHeader)
    }
}

/// A copy that somebody has: what it is worth first, then whose and how soon.
private struct CopyRow: View {
    let app: AppModel
    let page: SeekPage
    let one: Copy
    let lossless: Bool
    @State private var hovered = false
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let isNarrow = cards.room <= 620, isOpen = page.opened.contains(one.key), all = page.whole[one.key], state = page.state(one), side = isNarrow ? 0.0 : 108
        VStack(alignment: .leading, spacing: 0) {
            Columns(gap: 16) {
                kind.frame(width: isNarrow ? 76 : 92, height: 44)
                VStack(alignment: .leading, spacing: 3) {
                    Button { if isOpen { page.opened.remove(one.key) } else { page.opened.insert(one.key) } } label: {
                        HStack(spacing: 9) {
                            (Text(one.parent.flatMap { $0.isEmpty ? nil : "\($0) / " } ?? "").foregroundStyle(palette.inkFaint) + Text(one.title ?? "A folder without a name")).underline(hovered).type(.sansMedium, 14, line: 20).lineLimit(1)
                            OpenMark(isOpen: isOpen, ink: palette.inkFaint)
                        }
                        .contentShape(.rect)
                    }
                    .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityValue(isOpen ? "open" : "shut")
                    Text(all.map { "\($0.facts ?? "") · the whole folder" } ?? one.facts ?? "").data().foregroundStyle(palette.inkMuted).lineLimit(1)
                }
                .share(1)
                if !isNarrow {
                    VStack(alignment: .trailing, spacing: 0) {
                        Text(one.line ?? "").type(.sans, 13, line: 20).foregroundStyle(one.free ? palette.ink : palette.inkMuted)
                        Text(one.user).type(.mono, 11, line: 16).foregroundStyle(palette.inkFaint).lineLimit(1).frame(maxWidth: 160, alignment: .trailing).fixedSize()
                    }
                }
                HStack(spacing: 8) {
                    if let words = ["active": "On its way", "queued": "Asked for", "done": "Here", "partial": "Some of it came", "failed": "It did not come"][state] { StandsLine(words: words).fixedSize() }
                    if app.library.line.up, !["active", "queued", "done"].contains(state) {
                        BracketKey(words: "Get", can: !page.notes.asks.contains(one.key)) { Task { await app.library.take(one, page) } }
                            .help(all.map { "Get all \($0.files ?? 0) files of the folder" } ?? "Get the \(plural(one.files ?? 0, "file", "files")) the search found in it")
                            .accessibilityLabel("Get · \(one.title ?? "") · \(one.quality ?? "") · \(one.user)")
                    }
                }
                .frame(minWidth: isNarrow ? 0 : 100, alignment: .trailing)
            }
            NoteLine(page: page.notes, row: one.key).padding(EdgeInsets(top: page.notes.notes[one.key] == nil ? 0 : 6, leading: side, bottom: 0, trailing: 0))
            if isOpen {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(Array((all.map { $0.list + $0.others } ?? one.list).enumerated()), id: \.offset) { _, file in FileLine(name: file.name, size: file.size, last: file.time) }
                    if all == nil, app.library.line.up { BracketKey(words: "See all of the folder", can: !page.notes.asks.contains(one.key)) { Task { await app.library.seeAll(one, page) } }.padding(EdgeInsets(top: 8, leading: 0, bottom: 2, trailing: 0)) }
                }
                .modifier(FilesBox())
                .padding(EdgeInsets(top: 4, leading: side, bottom: 12, trailing: 0))
            }
        }
        .padding(.vertical, 11)
        .padding(.bottom, 1)
        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
        .accessibilityElement(children: .contain)
    }

    private var kind: some View {
        // "FLAC 24/96": the numbers are what counts.
        let words = (one.quality ?? "").split(separator: " ", maxSplits: 1).map(String.init)
        return VStack(spacing: 2) {
            Text(words.last ?? "").type(.display, 21, line: 21)
            if words.count > 1 { Text(words[0]).type(.mono, 10, line: 10, tracking: 0.1) }
        }
        .foregroundStyle(lossless ? Color(0x050505) : palette.inkMuted)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(lossless ? Color(0xf6f6f4) : .clear)
        .edged(.small, lossless ? .clear : palette.lineStrong)
        .accessibilityElement(children: .combine)
    }
}

/// A line with a file: its name, how large it is, and one thing more.
struct FileLine: View {
    let name: String?, size: String?, last: String?
    var ink: Color?, lastInk: Color?
    @Environment(\.palette) private var palette
    var body: some View {
        HStack(spacing: 12) {
            Text(name ?? "").type(.sans, 13, line: 24).lineLimit(1).foregroundStyle(ink ?? palette.inkMuted).frame(maxWidth: .infinity, alignment: .leading)
            Text(size ?? "").type(.mono, 12, line: 24).frame(width: 68, alignment: .trailing)
            Text(last ?? "").type(.mono, 12, line: 24).foregroundStyle(lastInk ?? palette.inkMuted).fixedSize().frame(minWidth: 72, alignment: .trailing)
        }
        .foregroundStyle(palette.inkMuted)
    }
}

/// A line down the side of files that belong together.
struct FilesBox: ViewModifier {
    @Environment(\.palette) private var palette
    func body(content: Content) -> some View { content.padding(.leading, 15).overlay(alignment: .leading) { Rectangle().fill(palette.line).frame(width: 1) } }
}
