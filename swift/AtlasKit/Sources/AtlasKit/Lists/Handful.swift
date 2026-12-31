import SwiftUI

// Several songs at once (Joey, Dec 30, 2026: "drag select multiple songs in any submenu (Albums/Daily Mix/Playlists), with a submenu
// appearing", "a right click menu across all platforms", "for mobile, instead of immediately dragging, holding down one song allows
// quick selection of others, and then you can drag"). The rules are the same as on Windows.

/// The songs of one list on a page, by their places in it.
@MainActor
final class SongShelf {
    /// One with a name is the same list again when it comes back.
    let id: String
    /// Which came first on the page.
    fileprivate(set) var nth: Int
    private static var many = 0
    fileprivate(set) var songs: [Int: Song] = [:]
    fileprivate(set) var order: [Int] = []
    /// Only their ids and names are known: the engine is asked for the rest of them.
    fileprivate(set) var isShort = false
    fileprivate(set) var play: (Int) -> Void = { _ in }
    /// Takes songs out of the playlist, where it can be changed.
    fileprivate(set) var out: (([Int]) async -> Bool)?
    /// Not on show now. They are not picked with the ones around them.
    var folded: [Int: Set<Int>] = [:]
    /// What a row that is no song of the library offers, by its name.
    var others: [String: () -> [PopMenu.Row]] = [:]
    /// Where it begins in the window.
    fileprivate(set) var left = 0.0
    init(_ name: String? = nil) { Self.many += 1; (id, nth) = (name ?? UUID().uuidString, Self.many) }

    func fill(_ songs: [Song], isShort: Bool = false) { (order, self.isShort, self.songs) = (Array(songs.indices), isShort, Dictionary(uniqueKeysWithValues: songs.enumerated().map { ($0, $1) })) }

    /// From one place to another, whichever is above.
    func between(_ one: Int, _ other: Int) -> [Int] {
        let hidden = folded.values.reduce(into: Set<Int>()) { $0.formUnion($1) }
        return order.filter { $0 >= min(one, other) && $0 <= max(one, other) && !hidden.contains($0) }
    }
}

/// The songs that are picked, on the page that is on show.
@MainActor @Observable
final class Handful {
    struct One: Hashable { let shelf: String, at: Int }
    /// A row of a list: a song, or something that only has a menu.
    enum Row: Hashable { case song(One), other(String, String); var shelf: String { switch self { case .song(let one): one.shelf; case .other(let shelf, _): shelf } } }
    /// What was taken out, until it is read, another thing is picked, or it is put back.
    struct Note: Equatable { let id = UUID(); let words: String; let took: LibraryModel.Moved }

    /// Each with the id of its song: when another one stands there it is let go.
    private(set) var picked: [One: String] = [:]
    var note: Note?
    /// Rows tell where they stand only while somebody wants to know.
    private(set) var isLooking = false
    @ObservationIgnored var spots: [Row: CGRect] = [:] { didSet { if pull?.began == true { look() } } }
    @ObservationIgnored private var shelves: [String: SongShelf] = [:]
    /// Lists that were scrolled out of sight with songs picked in them.
    @ObservationIgnored private var away: Set<String> = []
    /// Where a range begins.
    @ObservationIgnored private var anchor: One?
    /// The list the mouse was last over.
    @ObservationIgnored var pointed: String?
    @ObservationIgnored private var pull: Pull?
    @ObservationIgnored private var letGo = false
    @ObservationIgnored private var rolling: Task<Void, Never>?
    /// Where the page is on show, and what scrolls it.
    @ObservationIgnored var room: () -> CGRect = { .infinite }
    @ObservationIgnored var scrolls: (Double) -> Void = { _ in }

    private struct Pull { let shelf: SongShelf, from: CGPoint; var to: CGPoint, began = false, start = 0, adds = true, base: [One: String] = [:] }

    var isOn: Bool { !picked.isEmpty }
    var isPulled: Bool { pull != nil }
    /// All that are picked in its list, when it is one of them.
    func pile(_ one: One?) -> [Int] { one.map { has($0) ? picked.keys.filter { [shelf = $0.shelf] in $0.shelf == shelf }.map(\.at).sorted() : [] } ?? [] }
    func has(_ one: One?) -> Bool { one.map { picked[$0] != nil } ?? false }

    /// All of them, as they stand on the page.
    private var inOrder: [(shelf: SongShelf, at: [Int])] {
        Dictionary(grouping: picked.keys, by: \.shelf).compactMap { id, ones in shelves[id].map { ($0, ones.map(\.at).sorted()) } }.sorted { $0.0.nth < $1.0.nth }
    }
    /// For the queue and for playlists. `isShort`: they have to be asked for first.
    var songs: (all: [Song], isShort: Bool) { let all = inOrder; return (all.flatMap { one in one.at.compactMap { one.shelf.songs[$0] } }, all.contains { $0.shelf.isShort }) }
    /// Takes them out of their playlist. None when they are not all of one that can be changed.
    var out: (() async -> Bool)? {
        let all = inOrder
        guard all.count == 1, let out = all[0].shelf.out else { return nil }
        return { await out(all[0].at) }
    }

    // MARK: The lists

    func sees(_ shelf: SongShelf) {
        if let was = shelves[shelf.id], was !== shelf { shelf.nth = was.nth }
        shelves[shelf.id] = shelf
        away.remove(shelf.id)
        let kept = picked.filter { $0.key.shelf != shelf.id || shelf.songs[$0.key.at]?.id == $0.value }
        if kept.count != picked.count { picked = kept }
    }
    func leaves(_ shelf: SongShelf) {
        if pull?.shelf === shelf { stop() }
        // The same list may be back already, drawn anew.
        guard shelves[shelf.id] === shelf else { return }
        // The sessions of the history are taken away as soon as they are out of sight.
        if shelf.isShort, picked.keys.contains(where: { $0.shelf == shelf.id }) {
            away.insert(shelf.id)
            return
        }
        shelves[shelf.id] = nil
        let kept = picked.filter { $0.key.shelf != shelf.id }
        if kept.count != picked.count { picked = kept }
    }

    // MARK: Pressed

    func turn(_ one: One) {
        guard let song = shelves[one.shelf]?.songs[one.at] else { return }
        note = nil
        if picked.removeValue(forKey: one) == nil { picked[one] = song.id }
        anchor = one
    }

    /// Whether a press on a row was for picking, and not to play it. With Command it is one more or one less, with Shift all from the
    /// last one to here, and without them only while some are picked.
    func takes(_ one: One?, _ held: EventModifiers) -> Bool {
        guard let one, shelves[one.shelf]?.songs[one.at] != nil else { return false }
        if held.contains(.shift), let from = anchor, from.shelf == one.shelf, let shelf = shelves[one.shelf] {
            note = nil
            for at in shelf.between(from.at, one.at) { picked[One(shelf: shelf.id, at: at)] = shelf.songs[at]?.id }
            return true
        }
        guard isOn || held.contains(.shift) || held.contains(.command) else { return false }
        turn(one)
        return true
    }

    /// All of the list one is in. False when there is none.
    func takeAll() -> Bool {
        let id = inOrder.first?.shelf.id ?? pointed.flatMap { shelves[$0] == nil ? nil : $0 } ?? shelves.values.max { ($0.order.count, -$0.nth) < ($1.order.count, -$1.nth) }?.id
        guard let id, let shelf = shelves[id], let first = shelf.order.first, let last = shelf.order.last else { return false }
        note = nil
        for at in shelf.between(first, last) { picked[One(shelf: id, at: at)] = shelf.songs[at]?.id }
        return true
    }

    func clear() {
        (picked, anchor) = ([:], nil)
        for id in away { shelves[id] = nil }
        away = []
    }

    // MARK: Pulled over

    /// The hand is over a list, in the window. From the row it began on to the one it is over, all are picked; or let go, when the
    /// first one was picked already.
    func pulls(_ shelf: SongShelf, from: CGPoint, to: CGPoint) {
        guard !letGo else { return }
        if pull == nil {
            pull = Pull(shelf: shelf, from: from, to: to)
            isLooking = true
            roll()
        }
        pull?.to = to
        look()
    }

    func ends() {
        letGo = false
        guard let pull, !pull.began else { return stop() }
        // Let go before the rows had said where they stand: the one under the finger is picked all the same.
        Task {
            try? await Task.sleep(for: .milliseconds(60))
            if self.pull?.shelf === pull.shelf { stop() }
        }
    }

    /// Escape: what was picked with this pull is not, and what the hand still does counts for nothing.
    func cancel() -> Bool {
        guard let pull else { return false }
        if pull.began { picked = pull.base }
        letGo = true
        stop()
        return true
    }

    private func stop() {
        rolling?.cancel()
        (pull, isLooking, spots) = (nil, false, [:])
    }

    /// The song at a point of the window, or the nearest of its list.
    private func place(_ at: CGPoint, in shelf: SongShelf) -> Int? {
        let near = spots.compactMap { row, box -> (Int, Double)? in
            guard case .song(let one) = row, one.shelf == shelf.id else { return nil }
            let x = max(box.minX - at.x, 0, at.x - box.maxX), y = max(box.minY - at.y, 0, at.y - box.maxY)
            return (one.at, x * x + y * y)
        }
        return near.min { ($0.1, $0.0) < ($1.1, $1.0) }?.0
    }

    private func look() {
        guard var pull else { return }
        if !pull.began {
            // The rows tell where they stand a moment after they are asked.
            guard let start = place(pull.from, in: pull.shelf) else { return }
            let one = One(shelf: pull.shelf.id, at: start)
            (pull.began, pull.start, pull.adds, pull.base) = (true, start, picked[one] == nil, picked)
            (note, anchor) = (nil, one)
            self.pull = pull
        }
        guard let end = place(pull.to, in: pull.shelf) else { return }
        var now = pull.base
        for at in pull.shelf.between(pull.start, end) {
            let one = One(shelf: pull.shelf.id, at: at)
            now[one] = pull.adds ? pull.shelf.songs[at]?.id : nil
        }
        if now != picked { picked = now }
    }

    /// Near an end of the page it scrolls on.
    private func roll() {
        rolling = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(16))
                guard let self, let pull else { return }
                if !pull.began { look() }
                let room = room()
                guard abs(pull.to.y - pull.from.y) > 8 else { continue }
                if pull.to.y < room.minY + 40 { scrolls(-12) } else if pull.to.y > room.maxY - 40 { scrolls(12) }
            }
        }
    }

    /// The row under a point, for a press with the other button.
    func row(at: CGPoint, in shelf: SongShelf) async -> Row? {
        guard !isLooking else { return nil }
        isLooking = true
        defer { if pull == nil { (isLooking, spots) = (false, [:]) } }
        for _ in 0..<12 {
            try? await Task.sleep(for: .milliseconds(8))
            // A number may stand before its row.
            if let row = spots.first(where: { $0.key.shelf == shelf.id && $0.value.insetBy(dx: -30, dy: 0).contains(at) })?.key { return row }
        }
        return nil
    }
}

extension EnvironmentValues { @Entry var shelf: SongShelf? }

// MARK: In a list

extension View {
    /// The rows in it are the songs of one list: they can be picked, and have a menu under the other button of the mouse.
    func handful(_ app: AppModel, _ songs: [Song], play: @escaping (Int) -> Void, out: (([Int]) async -> Bool)? = nil) -> some View {
        modifier(Shelved(app: app, order: Array(songs.indices), songs: { songs[$0] }, ids: songs.map(\.id), isShort: false, play: play, out: out))
    }
    /// The same for songs of which only the id and the names are known. Such a list comes and goes while the page scrolls, and is
    /// known by its name on the page.
    func handful(_ app: AppModel, _ name: String, past songs: [(at: Int, song: PastSong)], play: @escaping (Int) -> Void) -> some View {
        let known = songs.filter { $0.song.id != nil }, by = Dictionary(uniqueKeysWithValues: known.map { ($0.at, $0.song) })
        return modifier(Shelved(app: app, name: name, order: known.map(\.at), songs: { at in
            let one = by[at]!
            var song = Song(id: one.id!, title: one.title)
            (song.artist, song.album, song.album_id) = (one.artist, one.album, one.album_id)
            return song
        }, ids: known.map { "\($0.at) \($0.song.id!)" }, isShort: true, play: play, out: nil))
    }

    /// One row of it, by its place.
    func inHandful(_ app: AppModel, _ nth: Int?) -> some View { modifier(Handed(handful: app.library.handful, nth: nth, other: nil)) }
    /// A row that is no song of the library: it is passed over, and its menu has only what its own key does.
    func besideHandful(_ app: AppModel, _ name: String, _ rows: @escaping () -> [PopMenu.Row]) -> some View { modifier(Handed(handful: app.library.handful, nth: nil, other: (name, rows))) }
}

private struct Shelved: ViewModifier {
    let app: AppModel
    let order: [Int]
    let songs: (Int) -> Song
    let ids: [String]
    let isShort: Bool
    let play: (Int) -> Void
    let out: (([Int]) async -> Bool)?
    @State private var shelf: SongShelf

    init(app: AppModel, name: String? = nil, order: [Int], songs: @escaping (Int) -> Song, ids: [String], isShort: Bool, play: @escaping (Int) -> Void, out: (([Int]) async -> Bool)?) {
        (self.app, self.order, self.songs, self.ids, self.isShort, self.play, self.out) = (app, order, songs, ids, isShort, play, out)
        _shelf = State(initialValue: SongShelf(name))
    }

    func body(content: Content) -> some View {
        let handful = app.library.handful, _ = keep()
        content
            .environment(\.shelf, shelf)
            .modifier(Pulled(handful: handful, shelf: shelf))
            .otherPressed(can: { app.showsPage && app.isOnTop($0) && app.library.carry.room.contains($0) }) { at, _ in opens(at) }
            .opensMenu(app.menu, shelf.id)
            .onGeometryChange(for: Double.self) { $0.frame(in: .named("window")).minX } action: { shelf.left = $0 }
            .onHover { if $0 { handful.pointed = shelf.id } }
            .onChange(of: ids, initial: true) { fill() }
            .onAppear(perform: fill)
            .onDisappear { handful.leaves(shelf) }
    }

    private func fill() {
        shelf.order = order
        shelf.songs = Dictionary(uniqueKeysWithValues: order.map { ($0, songs($0)) })
        app.library.handful.sees(shelf)
    }
    /// What a press does goes by how the page is now.
    private func keep() { (shelf.isShort, shelf.play, shelf.out) = (isShort, play, out) }

    private func opens(_ at: CGPoint) {
        Task {
            guard let row = await app.library.handful.row(at: at, in: shelf) else { return }
            switch row {
            case .song(let one): if let song = shelf.songs[one.at] { app.menu.open(at: shelf.id, for: name(song.title, or: "No title"), app.does(song, one, in: shelf), spot: at) }
            case .other(_, let id): if let rows = shelf.others[id]?(), !rows.isEmpty { app.menu.open(at: shelf.id, for: "this song", rows, spot: at) }
            }
        }
    }
}

/// Pressed and pulled with a mouse, held and pulled with a finger. One hand for the whole list: a row that is scrolled out of
/// sight meanwhile takes nothing with it.
private struct Pulled: ViewModifier {
    let handful: Handful
    let shelf: SongShelf

    func body(content: Content) -> some View {
        #if os(macOS)
        content.gesture(DragGesture(minimumDistance: 6, coordinateSpace: .named("window")).onChanged { handful.pulls(shelf, from: $0.startLocation, to: $0.location) }.onEnded { _ in handful.ends() })
        #else
        content
            .gesture(HeldDrag(least: 0, isFirst: true, space: .named("window"), skips: { [weak shelf] at in shelf.map { $0.out != nil && at.x < $0.left + 40 } ?? false }, moves: { handful.pulls(shelf, from: $0, to: $1) }, ends: handful.ends))
            .sensoryFeedback(.selection, trigger: handful.picked.count) { _, _ in handful.isPulled }
        #endif
    }
}

private struct Handed: ViewModifier {
    let handful: Handful
    let nth: Int?
    let other: (name: String, rows: () -> [PopMenu.Row])?
    @Environment(\.shelf) private var shelf

    private var row: Handful.Row? { shelf.flatMap { shelf in nth.map { .song(.init(shelf: shelf.id, at: $0)) } ?? other.map { .other(shelf.id, $0.name) } } }

    func body(content: Content) -> some View {
        if let other { let _ = shelf?.others[other.name] = other.rows }
        content
            .background {
                if handful.isLooking, let row {
                    Color.clear.onGeometryChange(for: CGRect.self) { $0.frame(in: .named("window")) } action: { handful.spots[row] = $0 }
                        .onDisappear { handful.spots[row] = nil }
                }
            }
    }
}

/// Under a row that is picked.
struct PickedGround: View {
    let round: Refresh.Size
    @Environment(\.palette) private var palette
    var body: some View { RoundedRectangle(cornerRadius: Refresh.corner(0, round), style: .continuous).fill(palette.ink.opacity(0.13)).padding(.bottom, 1) }
}

/// The room at the end of a page that the bar takes while songs are picked.
struct HandfulRoom: View {
    let handful: Handful
    var body: some View { Color.clear.frame(height: 16 + (handful.isOn ? 72 : 0)) }
}

/// The keys that are held while a row is pressed.
@MainActor var heldKeys: EventModifiers {
    #if os(macOS)
    KeyWatch.held(NSApp.currentEvent?.modifierFlags ?? [])
    #else
    // On the Mac a click with Control is one with the other button.
    WindowKeys.with.contains(.control) ? WindowKeys.with.union(.command) : WindowKeys.with
    #endif
}

// MARK: What can be done with them

extension AppModel {
    /// The menu of a song in a list: under the other button of the mouse, and at its three dots. On one that is picked it is for all
    /// that are.
    func does(_ song: Song, _ one: Handful.One?, in shelf: SongShelf?) -> [PopMenu.Row] {
        let handful = library.handful, up = library.line.up
        if handful.has(one), handful.picked.count > 1 {
            return [.init("play", "Play") { self.withHandful { self.library.play($0, at: 0); return true } }] + handfulDoes.map { does in .init(does.sign, does.isRed ? "Take out of the playlist" : does.words, does.act) } + [.init("out", "Let them go") { handful.clear() }]
        }
        let isLoved = library.isLoved(song.id, song.loved), here = library.here?.place
        // Of a song that was heard once only the names are known: it is asked for first.
        let whole = { (then: @escaping ([Song]) -> Void) in
            guard shelf?.isShort == true else { return then([song]) }
            Task { let songs = await self.library.whole(songs: [song]); if !songs.isEmpty { then(songs) } }
        }
        var rows: [PopMenu.Row] = []
        if let shelf, let one { rows.append(.init("play", "Play") { self.library.line.up || self.library.saved.contains(song.id) ? shelf.play(one.at) : self.library.say("This song needs a connection.") }) }
        rows += [.init("playNext", "Play next") { whole { self.library.add($0, next: true) } }, .init("playLast", "Add to queue") { whole { self.library.add($0, next: false) } }]
        guard up else { return rows + downloads.rows(song) }
        rows.append(.init("listAdd", "Add to a playlist") { self.library.addToPlaylist([song]) })
        if let one, let out = shelf?.out { rows.append(.init("bin", "Take out of the playlist") { Task { _ = await out([one.at]) } }) }
        if shelf?.isShort != true { rows.append(.init(isLoved ? "loved" : "love", isLoved ? "Take the heart back" : "Love") { self.library.love(song) }) }
        if let id = song.album_id, !id.isEmpty, here != .album(id) { rows.append(.init("albums", "Go to the album") { self.go(album: id) }) }
        if let id = song.artist_id, !id.isEmpty, here != .artist(id) { rows.append(.init("artists", "Go to the artist") { self.go(artist: id) }) }
        rows.append(.init("radio", "Song radio") { whole { self.library.radio($0[0]) } })
        rows += downloads.rows(song)
        if let one, !handful.has(one) { rows.append(.init("here", "Pick several") { handful.turn(one) }) }
        return rows
    }

    struct HandfulKey: Identifiable { let sign: String, words: String; var isRed = false; let act: () -> Void; var id: String { sign } }
    var handfulDoes: [HandfulKey] {
        let library = library, handful = library.handful
        var keys = [HandfulKey(sign: "playNext", words: "Play next") { self.withHandful { await library.adds(saying: $0, next: true) } }, HandfulKey(sign: "playLast", words: "Add to queue") { self.withHandful { await library.adds(saying: $0, next: false) } }]
        guard library.line.up else { return keys }
        keys.append(.init(sign: "listAdd", words: "Add to a playlist") { self.withHandful { await library.add($0) } })
        if let out = handful.out { keys.append(.init(sign: "bin", words: "Take out", isRed: true) {
            let place = library.here?.place
            Task { if await out(), library.here?.place == place { handful.clear() } }
        }) }
        return keys
    }

    /// Does something with all that are picked, and lets them go once it is done.
    private func withHandful(_ does: @escaping ([Song]) async -> Bool) {
        let (picked, isShort) = library.handful.songs, was = library.handful.picked
        Task {
            let songs = isShort ? await library.whole(songs: picked) : picked
            if !songs.isEmpty, await does(songs), library.handful.picked == was { library.handful.clear() }
        }
    }

    /// Whether the page with the songs is what one sees.
    var showsPage: Bool { stage == .signedIn && !nowIsOpen && !settings.isOpen && !mapIsOn && !isCovered && !news.isOpen }
    /// Whether nothing lies over the page at this point of the window.
    func isOnTop(_ at: CGPoint) -> Bool { library.asks.now == nil && !isCovered && !news.isOpen && menu.own?.contains(at) != true && !floating.values.contains { $0.contains(at) } }
    /// How far the messages over the player make way for the bar.
    var handfulIsHigh: Double { showsPage && (library.handful.isOn || library.handful.note != nil) ? HandfulBar.high + 10 : 0 }
}

/// Over the player while songs are picked: how many, and what can be done with them. After some were taken out it says so for a
/// while, with a key that puts them back.
struct HandfulBar: View {
    static let high = 56.0
    let app: AppModel
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let handful = app.library.handful, shows = app.showsPage
        ZStack {
            if shows, handful.isOn { keys(handful).transition(comes) } else if shows, let note = handful.note { undo(handful, note).id(note.id).transition(comes) }
        }
        .environment(\.palette, Palette())
        .animation(calm ? nil : .spring(duration: 0.28, bounce: 0.1), value: handful.isOn)
        .animation(calm ? nil : .spring(duration: 0.28, bounce: 0.1), value: handful.note)
        .frame(maxWidth: .infinity)
        .padding(.horizontal, window.isSmall ? 12 : window.edge)
        .onChange(of: app.library.here?.place) { (handful.note, _) = (nil, handful.clear()) }
        .task(id: handful.note) { if handful.note != nil, (try? await Task.sleep(for: .seconds(8))) != nil { handful.note = nil } }
    }

    private var comes: AnyTransition { calm ? .opacity : .offset(y: 12).combined(with: .opacity) }

    private func keys(_ handful: Handful) -> some View {
        // Beside an open queue there may be no room for the words.
        Group { if window.isSmall { row(handful, words: false) } else { ViewThatFits(in: .horizontal) { row(handful, words: true); row(handful, words: false) } } }
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Picked songs")
    }

    private func row(_ handful: Handful, words: Bool) -> some View {
        let small = window.isSmall
        return HStack(spacing: small ? 2 : 8) {
            Text(plural(handful.picked.count, "song", "songs")).type(.sansSemi, 14, line: 20).foregroundStyle(palette.ink).monospacedDigit().contentTransition(.numericText()).lineLimit(1).fixedSize()
                .padding(.trailing, 12)
            if small { Spacer(minLength: 0) }
            ForEach(app.handfulDoes) { key in
                if words { BracketKey(words: key.words, isRed: key.isRed, press: key.act) } else { SignKey(sign: key.sign, words: key.words, size: SmallNow.key, icon: 16, rests: key.isRed ? palette.signal : palette.ink, press: key.act) }
            }
            SignKey(sign: "out", words: "Let them go", size: SmallNow.key, press: handful.clear)
        }
        .padding(.leading, 18).padding(.trailing, 6)
        .frame(maxWidth: small ? .infinity : nil).frame(height: Self.high)
        .floats(round: Refresh.now(18, Refresh.round(.player)))
        .liesOver(app, "handful")
    }

    private func undo(_ handful: Handful, _ note: Handful.Note) -> some View {
        HStack(spacing: 16) {
            Text(note.words).type(.sansSemi, 14, line: 20).foregroundStyle(palette.ink).lineLimit(1)
            // Only while nothing else was changed after it: places are counted from what it left.
            if app.library.moved.last == note.took { BracketKey(words: "Undo") { _ = app.library.undoMove() } }
        }
        .padding(.horizontal, 18).frame(height: Self.high)
        .floats(round: Refresh.now(18, Refresh.round(.player)))
        .liesOver(app, "handful")
        .accessibilityElement(children: .contain)
    }
}

extension View {
    /// It floats over the page: a press with the mouse's other button on it is not for the song under it.
    func liesOver(_ app: AppModel, _ name: String) -> some View {
        onGeometryChange(for: CGRect.self) { $0.frame(in: .named("window")) } action: { app.floating[name] = $0 }.onDisappear { app.floating[name] = nil }
    }
}
