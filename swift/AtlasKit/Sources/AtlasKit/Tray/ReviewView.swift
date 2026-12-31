import SwiftUI

// A folder of the Inbox that needs a look: which release it is, and what becomes of the copy that is here
// (`engine/src/inbox.rs`, `review`).

struct ReviewTold: Decodable, Sendable {
    struct Have: Decodable, Hashable, Sendable {
        var id: Json
        var title: String?, artist: String?, facts: String?
        /// Which album of the library it is. None when Navidrome doesn't have it.
        var album: String?
        /// It has more songs than come in.
        var more: Bool?
        /// What of the folder is on it already, in words, and whether that is all of it.
        var has: String?, whole: Bool?
        var key: String { switch id { case .number(let id): "\(Int(id))"; case .text(let id): id; default: "" } }
    }
    struct Track: Decodable, Hashable, Sendable { var at: String?; var title: String?; var time: String?; var file: String?; var id: String?; var off: String?; var astray: String?; var gone: Bool? }
    struct Other: Decodable, Hashable, Sendable { var file: String?; var id: String?; var time: String?; var gone: Bool? }
    /// A release it may be. The last one, "asis", is the files as they are.
    struct Option: Decodable, Hashable, Sendable {
        var id: String
        var title: String?, artist: String?, sleeve: String?, facts: String?
        var percent: Int?
        var notes: [String]
        var spotify: Bool?
        var tracks: [Track]
        var others: [Other]
        var have: [Have]
        /// What is best done with those: "skip", "replace", "merge", "keep", or "here" when it has all of it.
        var dup: String
        var isAsIs: Bool { id == "asis" }
        var who: String { [artist, title].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ") }
    }
    struct Album: Decodable, Hashable, Sendable { var n: Json; var name: String?; var options: [Option]; var first: String?; var key: String { switch n { case .number(let n): "\(Int(n))"; case .text(let n): n; default: "" } } }
    struct File: Decodable, Hashable, Sendable { var name: String?; var size: String? }

    /// What Doctor could not tell when it was to add the songs to the album. A yes sends the ids back.
    struct Ask: Decodable, Hashable, Sendable { var id: Json; var says: String? }

    /// The folder is not in the Inbox any more. Then there is nothing else.
    var gone: Bool?
    var key: String?, folder: String?, facts: String?, doing: String?, failed: String?, why: String?, searched: String?
    var together: Int?
    var waits: Bool?
    /// Doctor has it in hand or in line. While it only looks it up, files can still be thrown out.
    var busy: Bool?
    var albums: [Album]?
    var files: [File]?
    var ask: [Ask]?
}

@MainActor @Observable
final class ReviewPage {
    /// What can become of the copies that are here: on its key, on the key that imports, and what is said of it.
    enum Way: String, CaseIterable, Sendable {
        case replace, merge, keep
        /// Nothing in the folder is new. It is never picked, and nothing is imported then.
        case here
        var words: String { switch self { case .replace: "Replace it"; case .merge: "Add what is missing"; case .keep: "Keep both"; case .here: "Throw it out" } }
        var imports: String { switch self { case .replace: "Import and replace"; case .merge: "Add what is missing"; case .keep: "Import beside it"; case .here: "Throw it out" } }
        func says(_ days: Int) -> String {
            switch self {
            case .replace: "What you have goes to the trash for \(days) days. Undo brings it back."
            case .merge: "Only the songs your album lacks are added to it. The others go to the trash for \(days) days. This has no Undo."
            case .keep: "Both stay in your library."
            case .here: "Nothing in this folder is new. It can go to the trash."
            }
        }
    }

    let key: String
    private(set) var told: ReviewTold
    /// The release that was picked for each album, and which of them is on show.
    private(set) var picked: [String: String] = [:]
    private(set) var at = 0
    private var way: Way?
    /// What is typed to look it up by.
    var words = ""
    var showsFiles = false
    let notes = RowNotes()
    @ObservationIgnored var mark: String?
    @ObservationIgnored var nth = 0
    @ObservationIgnored private var wentWrong = ""

    init(_ key: String, _ told: ReviewTold, mark: String?) {
        (self.key, self.told, self.mark) = (key, told, mark)
        words = told.searched ?? ""
        failed()
    }

    func took(_ now: ReviewTold) {
        // What a press was answered with is over once Doctor is done with it.
        if told.waits == true, now.waits != true { notes.says("folder", nil) }
        change { told = now }
        failed()
    }

    private func failed() {
        let why = told.failed ?? ""
        if !(told.doing ?? "").isEmpty { return }
        guard why != wentWrong else { return }
        wentWrong = why
        notes.says("folder", why, isWrong: true)
    }

    /// While something is on its way to Doctor nothing else can be, and nothing before it is known what it is.
    var isBusy: Bool { !notes.asks.isEmpty }
    var waits: Bool { told.waits == true }
    /// The folder, or a file of it, can be thrown out also while Doctor looks it up again, as it does after each file.
    var canThrowOut: Bool { told.busy != true && !notes.asks.contains("folder") }
    func canThrowOut(file: String) -> Bool { canThrowOut && !notes.asks.contains("file \(file)") }
    var albums: [ReviewTold.Album] { told.albums ?? [] }
    var album: ReviewTold.Album? { albums.isEmpty ? nil : albums[min(at, albums.count - 1)] }
    func option(_ album: ReviewTold.Album) -> ReviewTold.Option? { album.options.first { $0.id == picked[album.key] ?? album.first } ?? album.options.first }
    private var options: [ReviewTold.Option] { albums.compactMap(option) }

    /// Every copy that is here of what is picked, each once.
    var have: [ReviewTold.Have] {
        var seen: Set<String> = []
        return options.flatMap(\.have).filter { seen.insert($0.key).inserted }
    }

    /// Doctor adds songs to an album only when there is one copy of it, and when it lacks one.
    var ways: [Way] {
        let lacks = options.isEmpty || options.contains { !$0.have.contains { $0.whole == true } }
        return [.replace, .merge, .keep].filter { $0 != .merge || lacks && options.allSatisfy { $0.have.count < 2 } }
    }

    /// Nothing is there to import, unless it is to take the other's place or stand beside it.
    var isHere: Bool { !have.isEmpty && chosen == .here }
    var asks: [ReviewTold.Ask] { waits ? [] : told.ask ?? [] }

    /// What is best for each of them. When that is not the same for all, nothing is thrown out unless it is picked.
    var chosen: Way {
        if let way { return way }
        let best = Set(options.map(\.dup).filter { $0 != "skip" })
        return best.count == 1 ? best.first.flatMap(Way.init) ?? .keep : .keep
    }

    func pick(_ option: ReviewTold.Option, for album: ReviewTold.Album) { change { picked[album.key] = option.id } }
    func pick(_ way: Way) { self.way = way }
    func show(_ nth: Int) { at = nth }
    func forgetPicks() { change { picked = [:] } }

    /// What was picked for the copies was for just these ones.
    private func change(_ act: () -> Void) {
        let was = have.map(\.key)
        act()
        if have.map(\.key) != was || (way == .merge && !ways.contains(.merge)) { way = nil }
    }
}

extension LibraryModel {
    func ask(_ page: ReviewPage) async {
        await again { () async throws(Because) in
            page.nth += 1
            let mine = page.nth
            let got: Marked<ReviewTold> = try await engine.ask("inbox_review", ["key": .text(page.key), "have": page.mark.map(Json.text) ?? .none])
            guard mine == page.nth, let told = got.page else { return }
            page.mark = got.mark
            // It was imported or thrown out while it was on show: back to the Inbox, which says what became of it.
            if told.gone == true, page.told.gone != true, case .review(page.key)? = here?.place {
                stale { $0.tab == .inbox }
                return leave(.review(page.key), for: .inbox)
            }
            page.took(told)
        }
    }

    /// Has Doctor do something with the folder, and asks for it again at once.
    @discardableResult
    func tell(_ page: ReviewPage, _ what: [String: Json]) async -> Bool {
        guard !page.isBusy else { return false }
        return await sends(page, what, "folder")
    }

    private func sends(_ page: ReviewPage, _ what: [String: Json], _ row: String) async -> Bool {
        let all = what.merging(["key": .text(page.key)]) { first, _ in first }
        let done = await page.notes.does(row) { () async throws(Because) -> String? in try await engine.ask("inbox_tell", ["what": .object(all)], as: Said?.self)?.said }
        guard done else { return false }
        stale { $0.tab == .inbox }
        await ask(page)
        return true
    }

    /// With `same` the songs that Doctor asked about are the ones the album has.
    func imports(_ page: ReviewPage, same: [Json] = []) async {
        let have = page.have, way = same.isEmpty ? page.chosen : .merge, goes = !have.isEmpty && way == .replace ? have : []
        if goes.count > 1 {
            let names = goes.map { "\($0.artist ?? "") · \($0.title ?? "") (\($0.facts ?? ""))" }.joined(separator: "\n")
            guard await asks.sure("\(plural(goes.count, "album", "albums")) you have go to the trash for \(trays.days) days:\n\(names)", words: "Replace them all", warning: "Replace all of these?") else { return }
        }
        let picks = Dictionary(page.albums.compactMap { album in page.option(album).map { (album.key, Json.text($0.id)) } }) { first, _ in first }
        var what: [String: Json] = ["act": "import", "picks": .object(picks), "dup": .text(have.isEmpty && same.isEmpty ? "skip" : way.rawValue), "replace": .list(goes.map { .text($0.key) })]
        if !same.isEmpty { what["same"] = .list(same) }
        await tell(page, what)
    }

    func lookUp(_ page: ReviewPage) async { if await tell(page, ["act": "look", "words": .text(page.words)]) { page.forgetPicks() } }
    func throwOut(_ page: ReviewPage) async { if await sureToThrowOut(page.told.folder), page.canThrowOut { _ = await sends(page, ["act": "out", "keys": .list([.text(page.key)])], "folder") } }

    /// Each file by itself: one that takes long keeps no other back. What became of it is said where all of the folder is said.
    func throwOut(file: String, _ name: String, _ page: ReviewPage) async {
        guard await sureToThrowOut(name), page.canThrowOut(file: file) else { return }
        let row = "file \(file)"
        _ = await sends(page, ["act": "out-file", "file": .text(file)], row)
        if let note = page.notes.notes[row] {
            page.notes.says("folder", note.words, isWrong: note.isWrong)
            page.notes.says(row, nil)
        }
    }
}

struct ReviewView: View {
    let app: AppModel
    let page: ReviewPage
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: Refresh.now(36, 24)) {
            if page.told.gone == true {
                VStack(alignment: .leading, spacing: Refresh.now(30, 24)) {
                    Text("This folder is not in the Inbox any more.").bodyText()
                    BracketKey(words: "The Inbox") { app.library.leave(.review(page.key), for: .inbox) }
                }
            } else {
                ReviewHead(app: app, page: page)
                if !page.asks.isEmpty { question }
                if page.albums.count > 1 {
                    Wrap(gap: 8) { ForEach(Array(page.albums.enumerated()), id: \.offset) { nth, one in BracketKey(words: name(one.name, or: "Album \(nth + 1)"), on: one == page.album) { page.show(nth) } } }
                }
                which
                if let album = page.album, let one = page.option(album) {
                    if !page.have.isEmpty { copies }
                    tracks(one)
                }
                files
            }
        }
        .trayLook()
        .task {
            while !Task.isCancelled {
                try? await Task.sleep(for: page.waits ? .seconds(2) : .seconds(15), tolerance: .milliseconds(300))
                if !Task.isCancelled, app.library.trays.isSeen(), !app.nowIsOpen, app.library.line.up, !page.isBusy { await app.library.ask(page) }
            }
        }
    }

    // MARK: Is it the same song

    private var question: some View {
        let asks = page.asks, many = asks.count > 1
        return VStack(alignment: .leading, spacing: 0) {
            TrayHead(label: many ? "Are they the same songs?" : "Is it the same song?")
            VStack(alignment: .leading, spacing: 6) { ForEach(Array(asks.enumerated()), id: \.offset) { _, one in Text(one.says ?? "").small().foregroundStyle(palette.inkMuted) } }
            if app.library.line.up {
                BracketKey(words: many ? "Yes, the same songs" : "Yes, the same song", can: !page.isBusy, on: true) { Task { await app.library.imports(page, same: asks.map(\.id)) } }.padding(.top, 12)
            }
        }
    }

    // MARK: Which release

    private var which: some View {
        VStack(alignment: .leading, spacing: 0) {
            let isNarrow = cards.room < 560
            TrayHead(label: "Which release is it?") { if !isNarrow { field.frame(width: 300) } }
            if isNarrow { field.padding(.bottom, 12) }
            if let why = page.told.why { Text(why).small().foregroundStyle(palette.signal).padding(.bottom, 12) }
            if let album = page.album {
                Rectangle().fill(palette.line).frame(height: 1)
                ForEach(album.options, id: \.id) { one in OptionRow(one: one, on: one.id == page.option(album)?.id) { page.pick(one, for: album) } }
            }
        }
    }

    @ViewBuilder private var field: some View {
        if app.library.line.up {
            @Bindable var page = page
            AskField(words: $page.words, such: "MusicBrainz link, or Artist - Album", name: "Look it up by a MusicBrainz or Spotify link, or by artist and album", key: "Look it up", can: !page.isBusy) { Task { await app.library.lookUp(page) } }
        }
    }

    // MARK: The copies that are here

    private var copies: some View {
        let have = page.have, way = page.chosen, less = way == .replace && have.contains { $0.more == true }
        return VStack(alignment: .leading, spacing: 0) {
            TrayHead(label: "You have this already")
            VStack(alignment: .leading, spacing: true.andTouch && have.count > 1 ? 14 : 6) {
                ForEach(have, id: \.key) { one in
                    VStack(alignment: .leading, spacing: 2) { (cards.room < 560 ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2)) : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 14))) {
                        CopyName(app: app, one: one, words: "\(one.artist ?? "") · \(one.title ?? "")", ink: palette.ink, reach: true.andTouch ? have.count > 1 ? 7 : 12 : 3).type(.sansMedium, 14, line: 19)
                        Text(one.facts ?? "").data().foregroundStyle(palette.inkMuted).fixedSize(horizontal: cards.room >= 560, vertical: true)
                    }
                    if let has = one.has, !has.isEmpty { Text(has).type(.sans, 14, line: 20).foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true) } }
                }
            }
            Wrap(gap: 8) { ForEach(page.ways, id: \.self) { one in BracketKey(words: one == .replace && have.count > 1 ? "Replace all \(have.count)" : one.words, on: one == way) { page.pick(one) } } }.padding(EdgeInsets(top: 12, leading: 0, bottom: 10, trailing: 0))
            Text((less ? "What you have has more songs than what comes in. " : "") + way.says(app.library.trays.days)).small().foregroundStyle(less ? palette.signal : palette.inkMuted)
        }
    }

    // MARK: Track by track

    private func tracks(_ one: ReviewTold.Option) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            TrayHead(label: one.isAsIs ? "The files" : "Track by track")
            Rectangle().fill(palette.line).frame(height: 1)
            ForEach(Array(one.tracks.enumerated()), id: \.offset) { _, track in
                TrackLine(at: track.at ?? "", title: (track.title ?? "").isEmpty ? track.file ?? "" : track.title!, time: track.time, file: track.file, notes: [track.astray, track.off].compactMap(\.self).filter { !$0.isEmpty }, gone: track.gone == true, out: out(track.id, track.file))
            }
            ForEach(Array(one.others.enumerated()), id: \.offset) { _, file in
                TrackLine(at: "·", title: "Not on this release", time: file.time, file: file.file, notes: [], gone: file.gone == true, out: out(file.id, file.file))
            }
        }
    }

    private func out(_ id: String?, _ name: String?) -> (() -> Void)? {
        guard let id, page.canThrowOut(file: id), app.library.line.up else { return nil }
        return { Task { await app.library.throwOut(file: id, name ?? "", page) } }
    }

    @ViewBuilder private var files: some View {
        if let all = page.told.files, !all.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                TrayHead(label: "All files", count: all.count) { BracketKey(words: page.showsFiles ? "Hide" : "Show") { page.showsFiles.toggle() } }
                if page.showsFiles { VStack(spacing: 0) { ForEach(Array(all.enumerated()), id: \.offset) { _, file in FileLine(name: file.name, size: file.size, last: nil) } }.modifier(FilesBox()).padding(EdgeInsets(top: 4, leading: 0, bottom: 12, trailing: 0)) }
            }
        }
    }
}

private struct ReviewHead: View {
    let app: AppModel
    let page: ReviewPage
    @Environment(\.cards) private var cards
    @Environment(\.window) private var window
    @Environment(\.palette) private var outside

    var body: some View {
        let library = app.library, told = page.told, one = page.album.flatMap(page.option), title = name(one?.title, or: told.folder ?? ""), sleeve = one?.sleeve, room = cards.room
        let palette = sleeve == nil ? outside : Palette.boxed, doing = told.doing ?? "", stands = doing.isEmpty ? one?.percent.map { "\($0)% alike" } ?? "" : doing, cover = clamp(150, 0.27 * room, 300)
        // Beside each other, and on a small screen under each other.
        (window.isSmall ? AnyLayout(VStackLayout(alignment: .leading, spacing: 18)) : AnyLayout(HStackLayout(alignment: .top, spacing: clamp(18, 0.03 * room, 32)))) {
            WishSleeve(app: app, id: sleeve, album: nil, title: title).frame(width: cover, height: cover).id(sleeve ?? title).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 8) {
                if !stands.isEmpty { StandsLine(words: stands, isAt: !doing.isEmpty) }
                BigName(words: title, size: clamp(32, 0.064 * room, 76))
                if let artist = one?.artist, !artist.isEmpty { Text(artist).type(.sans, 17, line: 23).foregroundStyle(Color(0xe8e9eb)) }
                Text(told.facts ?? "").type(.mono, 12, line: 17).foregroundStyle(palette.inkMuted)
                Text("Folder: \(told.folder ?? "")").type(.mono, 12, line: 17).foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
                ForEach(page.have, id: \.key) { one in
                    let isNarrow = room < 700, facts = one.facts ?? ""
                    (isNarrow ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2)) : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: 0))) {
                        HStack(alignment: .firstTextBaseline, spacing: 0) {
                            Text("In your library: ").fixedSize()
                            CopyName(app: app, one: one, words: one.title ?? "", ink: palette.ink, reach: true.andTouch ? page.have.count > 1 ? 4 : 12 : 3)
                        }
                        if !facts.isEmpty { Text(isNarrow ? facts : " · \(facts)").fixedSize(horizontal: !isNarrow, vertical: true) }
                    }
                    .type(.mono, 12, line: 17).foregroundStyle(palette.inkMuted)
                }
                // Songs of one album that came one by one, put together by Doctor.
                if let many = told.together, many > 0 {
                    HStack(spacing: 4) {
                        Text("Put together from \(many) downloads of this album.").small().foregroundStyle(palette.inkMuted)
                        if library.line.up { LinkWords(words: "Take apart", can: !page.waits && !page.isBusy, isLined: true) { Task { await library.tell(page, ["act": "apart"]) } }.small().help("Each song goes back to the folder it came in") }
                    }
                }
                Spacer(minLength: 0)
                if library.line.up {
                    HStack(spacing: 8) {
                        if page.isHere { BracketKey(words: page.chosen.imports, can: page.canThrowOut) { Task { await library.throwOut(page) } } } else {
                            BracketKey(words: page.have.isEmpty ? "Import" : page.chosen.imports, can: !page.waits && one != nil && !page.isBusy, on: true) { Task { await library.imports(page) } }
                            RedKey(sign: "bin", words: "Throw the folder out", can: page.canThrowOut, size: Refresh.trayKey) { Task { await library.throwOut(page) } }.onDark()
                        }
                    }
                    .frame(height: Refresh.trayKey).padding(.top, 2)
                }
                NoteLine(page: page.notes, row: "folder")
            }
            .frame(maxWidth: .infinity, minHeight: window.isSmall ? 0 : cover, alignment: .topLeading)
        }
        .padding(1 + clamp(14, 0.02 * room, 24))
        .background { if let sleeve { BoxLight(covers: app.covers, of: ["/sleeve/\(sleeve)/500"]).padding(1).id(sleeve) } }
        .edged(.player, palette.line)
        .clipped()
        .environment(\.palette, palette)
    }
}

/// The name of an album that is here already. It opens the album, and Back comes back to the folder.
private struct CopyName: View {
    let app: AppModel
    let one: ReviewTold.Have
    let words: String
    let ink: Color
    /// How far from its line a finger may press. The next name may be close.
    let reach: Double

    var body: some View {
        if let album = one.album {
            LinkWords(words: words, can: true, isLined: true, ink: ink, reach: reach, wraps: true) { app.library.go(.album(album)) }
                .accessibilityLabel("Open \(one.title ?? "") in your library").help("Open it in your library")
        } else { Text(words).fixedSize(horizontal: false, vertical: true) }
    }
}

private struct OptionRow: View {
    let one: ReviewTold.Option
    let on: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let notes = (one.spotify == true ? ["From Spotify"] : []) + one.notes
        Button(action: press) {
            HStack(spacing: 12) {
                Text(one.percent.map { "\($0)%" } ?? "").type(.display, 24, line: 24).frame(width: 62, alignment: .leading)
                VStack(alignment: .leading, spacing: 3) {
                    Text(one.isAsIs ? "As it is" : one.who).type(.sansMedium, 14, line: 19).fixedSize(horizontal: false, vertical: true)
                    Text(one.isAsIs ? [one.facts ?? "", one.who].filter { !$0.isEmpty }.joined(separator: ": ") : one.facts ?? "").data().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if !notes.isEmpty, cards.room > 620 { Wrap(gap: 4, isTrailing: true) { ForEach(notes, id: \.self) { NoteTag(words: $0) } }.frame(width: 0.34 * cards.room, alignment: .trailing) }
            }
            .foregroundStyle(on ? palette.ink : palette.inkMuted)
            .multilineTextAlignment(.leading)
            .padding(EdgeInsets(top: 11, leading: 12, bottom: 11, trailing: 12))
            .background(on ? palette.surface2 : hovered ? palette.surface1 : .clear)
            .overlay(alignment: .leading) { if on { Rectangle().fill(palette.ink).frame(width: 3) } }
            .rounded(.card)
            .padding(.bottom, 1)
            .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// A small word in a frame.
struct NoteTag: View {
    let words: String
    var isOdd = false
    @Environment(\.palette) private var palette
    var body: some View {
        Text(words).type(.mono, 11, line: 15).fixedSize().foregroundStyle(isOdd ? palette.signal : palette.inkMuted).padding(.horizontal, 7).padding(.vertical, 2).edged(.card, isOdd ? palette.signal.opacity(0.45) : palette.lineStrong)
    }
}

/// A song of the release, and the file that stands for it.
private struct TrackLine: View {
    let at: String, title: String
    let time: String?, file: String?
    let notes: [String]
    let gone: Bool
    let out: (() -> Void)?
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        let isMissing = file == nil || gone, faint = palette.inkFaint, isSmall = window.isSmall
        let of = Text(gone ? "In the trash" : file ?? "Missing").type(.sans, 12, line: isSmall ? 16 : 19).foregroundStyle(isMissing ? palette.signal : palette.inkMuted).lineLimit(1)
        Columns(gap: 12) {
            Text(at).data().foregroundStyle(faint).frame(width: 34, alignment: .trailing)
            VStack(alignment: .leading, spacing: 2) {
                Wrap(gap: 10, down: 3, centres: true) {
                    Text(title).type(.sans, 14, line: 19).foregroundStyle(isMissing ? faint : palette.ink)
                    if !gone { ForEach(notes, id: \.self) { NoteTag(words: $0, isOdd: !isMissing) } }
                }
                if isSmall { of }
            }
            .padding(.vertical, 4).frame(maxWidth: .infinity, alignment: .leading).share(1.1)
            Text(time ?? "").data().foregroundStyle(faint).frame(width: 44, alignment: .trailing)
            if !isSmall { of.frame(maxWidth: .infinity, alignment: .leading).share(1) }
            ZStack { if let out, !isMissing { SignKey(sign: "bin", words: "Throw this file out · \(file ?? "")", size: CGSize(width: 28, height: 28), icon: 14, rests: palette.signal, press: out).opacity(hovered.orTouch ? 1 : 0) } }.frame(width: 30, height: 28)
        }
        .frame(minHeight: 38)
        .padding(.bottom, 1)
        .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
        .contentShape(.rect)
        .onHover { hovered = $0 }
    }
}
