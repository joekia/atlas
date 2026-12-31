import SwiftUI

// The editor of smart playlists: rules in place of songs. Navidrome keeps the rules and fills the playlist by itself. What a
// rule can be about, what it means and which songs fit it is the engine's to say (`engine/src/rules.rs`,
// `docs/swift/screens.md`, section 15).

/// One rule. One that was made elsewhere, and that the editor has no row for, is told and kept as it is.
struct Rule: Decodable, Sendable, Identifiable, Equatable {
    let id = UUID()
    var field = "", way = ""
    var values: [String] = []
    /// What stands for each value: a playlist's name for its id.
    var words: [String] = []
    var kept: Json?
    var told = ""

    init(field: String, way: String, values: [String] = [], words: [String] = []) { (self.field, self.way, self.values, self.words) = (field, way, values, words) }

    private enum Keys: String, CodingKey { case field, way, values, words, kept }
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: Keys.self)
        kept = try all.decodeIfPresent(Json.self, forKey: .kept)
        if kept != nil {
            told = try all.decode(String.self, forKey: .words)
            return
        }
        (field, way) = (try all.decode(String.self, forKey: .field), try all.decode(String.self, forKey: .way))
        (values, words) = (try all.decode([String].self, forKey: .values), try all.decode([String].self, forKey: .words))
    }

    var json: Json { kept.map { ["kept": $0, "words": .text(told)] } ?? ["field": .text(field), "way": .text(way), "values": .list(values.map(Json.text)), "words": .list(words.map(Json.text))] }
}

/// What the rules can be about, and the orders there are.
struct Offered: Decodable, Sendable {
    /// `takes`: "" for nothing, "one" or "two" numbers, "some" things, "ago" for a stretch of time, or a "day".
    struct Way: Decodable, Hashable, Sendable, Identifiable { var id: String; var words: String; var takes: String }
    struct Field: Decodable, Hashable, Sendable, Identifiable { var id: String; var words: String; var from_list: Bool; var ways: [Way] }
    struct Group: Decodable, Hashable, Sendable { var words: String; var fields: [Field] }
    struct Order: Decodable, Hashable, Sendable, Identifiable { var id: String; var words: String }
    var groups: [Group]
    var orders: [Order]
}

struct OpenedRules: Decodable, Sendable {
    struct Draft: Decodable, Sendable { var any: Bool; var rules: [Rule]; var sort: String; var limit: String; var percent: Bool; var rest: Json? }
    var id: String?
    var name: String?
    var draft: Draft
    var was: Json?
    var offered: Offered
}

/// The page of the editor, with all that was chosen on it.
@MainActor @Observable
final class RuleEditor {
    struct Tried: Decodable, Sendable {
        struct Wrong: Decodable, Sendable { var at: Int?; var why: String }
        var count: Int?
        var seconds: Double
        var songs: [Song]
        var open: [Int]
        var wrong: [Wrong]
        var why: String
        var name: String
    }
    struct Offer: Decodable, Hashable, Sendable, Identifiable { var value: String; var words: String; var count: Int; var id: String { value } }
    /// The list that is open: one at a time.
    enum Menu: Hashable { case fields, offers(UUID) }

    /// To start from, while there is no rule yet.
    static let tries: [(words: String, rules: [Rule], sort: String, limit: String)] = [
        ("Loved, from the 90s, not played in a year", [Rule(field: "loved", way: "yes"), Rule(field: "year", way: "intherange", values: ["1990", "1999"]), Rule(field: "lastplayed", way: "notinthelast", values: ["1", "years"])], "random", ""),
        ("Added in the last month", [Rule(field: "dateadded", way: "inthelast", values: ["1", "months"])], "-dateadded", ""),
        ("Never played", [Rule(field: "playcount", way: "is", values: ["0"])], "random", "100"),
        ("The fifty I play most", [Rule(field: "playcount", way: "gt", values: ["0"])], "-playcount", "50"),
        ("Fast ones, for running", [Rule(field: "bpm", way: "intherange", values: ["160", "190"])], "random", "75"),
    ]
    static let units = ["bpm": "BPM", "duration": "min", "playcount": "plays"]
    static let such = ["year": ["1990", "1999"], "bpm": ["120", "150"], "duration": ["3:30", "5"], "playcount": ["10", "50"]]
    static let stretches = ["days", "weeks", "months", "years"].map { ($0, $0) }

    let id: String?
    let folder: String?
    let offered: Offered
    fileprivate let was: Json
    private let rest: Json
    let percent: Bool
    var name: String
    var any: Bool
    private(set) var rules: [Rule]
    var sort: String
    var limit: String
    /// What is typed in the field of a rule and not taken yet.
    var typed: [UUID: String] = [:]

    fileprivate(set) var songs: [Song] = []
    fileprivate(set) var count: Int?
    private(set) var seconds = 0.0
    /// What it is called while nobody named it.
    fileprivate(set) var called = ""
    private(set) var open: Set<UUID> = []
    private(set) var wrong: [UUID: String] = [:]
    fileprivate(set) var told = ""
    fileprivate(set) var isWrong = false
    fileprivate(set) var asks = false
    fileprivate(set) var saves = false
    /// Somebody wanted to save: what is still empty is shown in red.
    fileprivate(set) var isTold = false

    var menu: Menu?
    fileprivate(set) var offers: [Offer]?
    fileprivate(set) var offersWhy = ""
    /// The row of the open list that the keyboard is on.
    var at: Int?
    @ObservationIgnored fileprivate var offersAsked = 0
    @ObservationIgnored fileprivate var asked = 0
    @ObservationIgnored fileprivate(set) var waits = false
    @ObservationIgnored fileprivate var timer: Task<Void, Never>?

    init(_ told: OpenedRules, folder: String?) {
        (id, self.folder, offered, was, rest) = (told.id, folder, told.offered, told.was ?? .none, told.draft.rest ?? [:])
        (name, any, sort, limit, percent) = (told.name ?? "", told.draft.any, told.draft.sort, told.draft.limit, told.draft.percent)
        rules = told.draft.rules
        for at in rules.indices { settle(at) }
    }

    var draft: Json { ["any": .yes(any), "rules": .list(rules.map(\.json)), "sort": .text(sort), "limit": .text(limit), "percent": .yes(percent), "rest": rest] }
    var facts: String { guard let count else { return "" }; return count > 0 ? "\(plural(count, "song", "songs")) // \(longClock(seconds))" : "0 songs" }
    var head: String { songs.isEmpty ? "" : (count ?? 0) > songs.count ? "The first \(songs.count) of \(plural(count ?? 0, "song", "songs")) that fit now" : "The songs that fit now" }
    var from: Lineup.From? { id.map { .init(kind: "playlist", id: $0, name: name, cover: songs.first?.cover) } }

    func field(_ rule: Rule) -> Offered.Field? { offered.groups.lazy.flatMap(\.fields).first { $0.id == rule.field } }
    func takes(_ rule: Rule) -> String { field(rule)?.ways.first { $0.id == rule.way }?.takes ?? "" }
    /// Whether its things are picked from what the library has.
    func isListed(_ rule: Rule) -> Bool { field(rule)?.from_list == true && !rule.way.contains("contains") }

    /// A stretch of time has a unit from the start.
    private func settle(_ at: Int) {
        if rules[at].kept == nil, takes(rules[at]) == "ago", rules[at].values.count < 2 { rules[at].values = [rules[at].values.first ?? "", "months"] }
    }

    @discardableResult
    func add(_ field: Offered.Field) -> Rule {
        rules.append(Rule(field: field.id, way: field.ways.first?.id ?? ""))
        settle(rules.count - 1)
        isTold = false
        return rules[rules.count - 1]
    }

    func remove(_ id: UUID) {
        rules.removeAll { $0.id == id }
        typed[id] = nil
        if menu == .offers(id) { menu = nil }
    }

    func start(from nth: Int) {
        let one = Self.tries[nth]
        (rules, any, sort, limit) = (one.rules.map { Rule(field: $0.field, way: $0.way, values: $0.values) }, false, one.sort, one.limit)
    }

    /// Another way to say it. A number stays when it can.
    func go(_ id: UUID, by way: String) {
        guard let at = rules.firstIndex(where: { $0.id == id }) else { return }
        let before = takes(rules[at]), numbers = ["one", "two"]
        rules[at].way = way
        let now = takes(rules[at])
        if now != before {
            let first = rules[at].values.first ?? ""
            (rules[at].values, rules[at].words) = (numbers.contains(before) && numbers.contains(now) ? [first] : [], [])
        }
        settle(at)
    }

    func set(_ id: UUID, _ nth: Int, _ value: String) {
        guard let at = rules.firstIndex(where: { $0.id == id }) else { return }
        while rules[at].values.count <= nth { rules[at].values.append("") }
        rules[at].values[nth] = value.trimmingCharacters(in: .whitespaces)
    }

    /// One more thing for a rule. Says whether that changed it.
    @discardableResult
    func take(_ id: UUID, _ value: String, _ words: String) -> Bool {
        typed[id] = nil
        guard let at = rules.firstIndex(where: { $0.id == id }), !value.isEmpty, !rules[at].values.contains(value) else { return false }
        while rules[at].words.count < rules[at].values.count { rules[at].words.append(rules[at].values[rules[at].words.count]) }
        rules[at].values.append(value)
        rules[at].words.append(words)
        return true
    }

    /// Takes what was typed for a rule about words.
    @discardableResult
    func takeTyped(_ id: UUID) -> Bool {
        guard let rule = rules.first(where: { $0.id == id }), !isListed(rule) else { return false }
        let words = oneLine(typed[id] ?? "")
        return take(id, words, words)
    }

    func drop(_ id: UUID, _ nth: Int) {
        guard let at = rules.firstIndex(where: { $0.id == id }), rules[at].values.indices.contains(nth) else { return }
        rules[at].values.remove(at: nth)
        if rules[at].words.indices.contains(nth) { rules[at].words.remove(at: nth) }
    }

    /// `asked` are the rules as they were when they were tried.
    fileprivate func draw(_ got: Tried, _ asked: [UUID]) {
        (songs, count, seconds, called) = (got.songs, got.count, got.seconds, got.name)
        open = Set(got.open.filter(asked.indices.contains).map { asked[$0] })
        wrong = [:]
        for one in got.wrong { if let at = one.at, asked.indices.contains(at) { wrong[asked[at]] = one.why } }
        let most = got.wrong.first { $0.at == nil }?.why
        (told, isWrong) = (most ?? (got.why.isEmpty ? got.count == 0 ? "No song fits right now. It fills once one does." : "" : got.why), most != nil)
    }
}

extension LibraryModel {
    /// Something was changed. The songs are asked for once nothing was for a moment.
    func changed(_ editor: RuleEditor) {
        say("")
        editor.timer?.cancel()
        editor.timer = Task {
            try? await Task.sleep(for: .milliseconds(180))
            if !Task.isCancelled { await ask(editor) }
        }
    }

    /// Asks which songs fit now.
    func ask(_ editor: RuleEditor) async {
        editor.asked += 1
        (editor.waits, editor.asks) = (true, false)
        let mine = editor.asked, rules = editor.rules.map(\.id)
        guard line.up else { return (editor.told, editor.isWrong) = ("Navidrome can't be reached. The songs come once it can.", false) }
        editor.asks = true
        if editor.songs.isEmpty { (editor.told, editor.isWrong) = ("Going through your songs…", false) }
        // Not by this task's being dropped: whoever waits for it may be gone, and the answer still counts.
        do throws(Because) {
            let got: RuleEditor.Tried = try await engine.ask("rules_try", ["draft": editor.draft])
            guard mine == editor.asked else { return }
            editor.waits = false
            editor.draw(got, rules)
            markFiles()
        } catch {
            guard mine == editor.asked else { return }
            (editor.told, editor.isWrong) = (error.why, true)
        }
        editor.asks = false
    }

    /// What the library has for a rule, with what was typed in it.
    func offer(_ id: UUID, in editor: RuleEditor) async {
        guard let rule = editor.rules.first(where: { $0.id == id }) else { return }
        editor.offersAsked += 1
        let mine = editor.offersAsked
        do throws(Because) {
            let all: [RuleEditor.Offer] = try await engine.ask("rules_offer", ["about": .text(rule.field), "typed": .text(editor.typed[id] ?? ""), "but": editor.id.map(Json.text) ?? .none])
            guard mine == editor.offersAsked, let rule = editor.rules.first(where: { $0.id == id }) else { return }
            (editor.offers, editor.offersWhy, editor.at) = (all.filter { !rule.values.contains($0.value) }, "", nil)
        } catch {
            guard mine == editor.offersAsked else { return }
            (editor.offers, editor.offersWhy, editor.at) = ([], error.why, nil)
        }
    }

    func openOffers(_ id: UUID, in editor: RuleEditor) {
        guard editor.menu != .offers(id) else { return }
        (editor.menu, editor.offers, editor.offersWhy, editor.at) = (.offers(id), nil, "", nil)
        Task { await offer(id, in: editor) }
    }

    func save(_ editor: RuleEditor, on page: OpenPage) async {
        // What is typed and not taken yet counts too.
        for rule in editor.rules { editor.takeTyped(rule.id) }
        (editor.isTold, editor.saves) = (true, true)
        let typed = oneLine(editor.name)
        let made = await change("rules_save", ["id": editor.id.map(Json.text) ?? .none, "name": .text(typed.isEmpty ? editor.called : typed), "draft": editor.draft, "was": editor.was, "folder": editor.folder.map(Json.text) ?? .none], as: Made.self)
        editor.saves = false
        // To its page, unless somebody went elsewhere meanwhile.
        if let made, page === here { leave(page.place, for: .playlist(made.id)) }
    }
}

// MARK: The page

struct SmartView: View {
    let app: AppModel
    let page: OpenPage
    @Bindable var editor: RuleEditor
    /// Which field is typed in: a rule's, and which of its fields. The number of songs has no rule.
    struct Spot: Hashable { var rule: UUID?; var nth = 0 }
    @FocusState private var spot: Spot?
    /// Where the open list ends, and where the page does without it.
    @State private var menuFoot = 0.0
    @State private var foot = 0.0
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let library = app.library, up = library.line.up
        ComposedHead(app: app, songs: editor.songs, sign: "sift", asks: editor.asks) {
            LargeField(words: $editor.name, hint: editor.called.isEmpty ? "Name it" : editor.called, size: ComposedHead<EmptyView>.letters(window), most: 100, label: "The name of the playlist", hugs: true) { false }
            if !editor.facts.isEmpty { Text(editor.facts).data().foregroundStyle(palette.inkMuted) }
            Text("It keeps itself up to date by these rules, in every player.").small().foregroundStyle(palette.inkMuted)
            SaidLines(lines: editor.told.isEmpty ? [] : [editor.told], isWrong: editor.isWrong)
            Wrap(gap: 16) {
                if up { BracketKey(words: editor.id == nil ? "Make the playlist" : "Save the changes", can: !editor.saves, on: true, isLarge: true) { Task { await library.save(editor, on: page) } } }
                if !editor.songs.isEmpty { HStack(spacing: 8) { ListenKeys(app: app, songs: editor.songs, from: editor.from) } }
            }
        }
        rules.padding(.top, 8).padding(.bottom, 16).zIndex(2)
        if !editor.songs.isEmpty {
            VStack(alignment: .leading, spacing: 16) {
                Text(editor.head).label().foregroundStyle(palette.inkFaint)
                SongList(app: app, songs: editor.songs) { library.play(editor.songs, at: $0, from: editor.from) }.modifier(Dimmed(on: editor.asks))
            }
            .transition(.opacity.animation(.easeOut(duration: 0.4)))
        }
        // An open list may reach further down than the page does.
        Color.clear.frame(height: 0)
            .onGeometryChange(for: CGFloat.self) { $0.frame(in: .named("page")).minY } action: { foot = $0 }
            .padding(.bottom, editor.menu == nil ? 0 : max(0, menuFoot - foot))
            .onChange(of: spot) { was, now in left(was, now) }
            .onChange(of: menuFoot) { if editor.menu != nil { show(menuFoot) } }
    }

    private func changed() { app.library.changed(editor) }

    /// Moves the page only as far as the end of a list needs.
    private func show(_ y: Double) {
        let over = y - page.scrolled - app.pageIsHigh
        guard over > 0 else { return }
        withAnimation(calm ? nil : .easeInOut(duration: 0.3)) { page.scroll.scrollTo(y: page.scrolled + over) }
    }

    /// Typed words are taken when their field is left. A field with a list opens it.
    private func left(_ was: Spot?, _ now: Spot?) {
        if let id = was?.rule, id != now?.rule, editor.takeTyped(id) { changed() }
        if let id = now?.rule, let rule = editor.rules.first(where: { $0.id == id }), editor.takes(rule) == "some", editor.isListed(rule) { app.library.openOffers(id, in: editor) }
    }

    // MARK: The rules

    private var rules: some View {
        VStack(alignment: .leading, spacing: 16) {
            if editor.rules.count > 1 {
                HStack(spacing: 8) {
                    Text("Songs that fit").bodyText()
                    ForEach([false, true], id: \.self) { any in
                        BracketKey(words: any ? "Any" : "All", on: editor.any == any) {
                            editor.any = any
                            changed()
                        }
                        .help(any ? "One rule that fits is enough" : "Every rule has to fit")
                    }
                    Text("of these rules").bodyText()
                }
            }
            if !editor.rules.isEmpty {
                VStack(spacing: 0) {
                    Rectangle().fill(palette.lineStrong).frame(height: 1)
                    ForEach(editor.rules) { rule in
                        RuleRow(app: app, editor: editor, rule: rule, isNarrow: cards.room <= 760, spot: $spot, menuFoot: $menuFoot, changed: changed).zIndex(editor.menu == .offers(rule.id) ? 1 : 0)
                    }
                }
                .zIndex(1)
            }
            addKey.zIndex(2)
            if editor.rules.isEmpty {
                Tries(head: "Or start from one of these", all: RuleEditor.tries.map(\.words)) {
                    editor.start(from: $0)
                    changed()
                }
            } else { order }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var addKey: some View {
        BracketKey(words: "Add a rule", high: 36, side: 15, edge: SmartLook.edge) { (editor.menu, editor.at) = (editor.menu == .fields ? nil : .fields, nil) }
            .under(isOpen: editor.menu == .fields, shut: { if editor.menu == .fields { editor.menu = nil } }) {
                FieldsMenu(editor: editor, many: cards.room <= 760 ? 2 : 4) { field in
                    editor.menu = nil
                    let rule = editor.add(field)
                    changed()
                    Task {
                        // Once its row is there.
                        try? await Task.sleep(for: .milliseconds(30))
                        spot = Spot(rule: rule.id)
                    }
                }
                .onGeometryChange(for: CGFloat.self) { $0.frame(in: .named("page")).maxY } action: { menuFoot = $0 }
            }
    }

    private var order: some View {
        Wrap(gap: 8) {
            Text("Order").bodyText().frame(height: 34)
            PickBox(label: "The order", all: editor.offered.orders.map { ($0.id, $0.words) }, now: editor.sort) {
                editor.sort = $0
                changed()
            }
            Text("At most").bodyText().frame(height: 34).padding(.leading, 16)
            RuleField(label: "How many songs at most", words: Binding { editor.limit } set: {
                editor.limit = $0.trimmingCharacters(in: .whitespaces)
                changed()
            }, such: "all", spot: $spot, at: Spot())
            Text(editor.percent ? "% of them" : "songs").bodyText().frame(height: 34)
            if editor.sort == "random" { Text("Shuffled anew whenever it fills.").small().foregroundStyle(palette.inkMuted).frame(height: 34) }
        }
    }
}

enum SmartLook {
    /// A line that is easy to see: these can be typed in and chosen from.
    static let edge = Color(0xffffff, 0x80 / 255.0)
}

/// A rule: what it is about, how, with what, and the cross that takes it out.
private struct RuleRow: View {
    let app: AppModel
    let editor: RuleEditor
    let rule: Rule
    let isNarrow: Bool
    @FocusState.Binding var spot: SmartView.Spot?
    @Binding var menuFoot: Double
    let changed: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        let field = editor.field(rule), wrong = editor.wrong[rule.id] ?? ""
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 12) {
                Text(field?.words ?? "Rule").type(.display, 24, line: 24, tracking: 0.02).textCase(.uppercase).fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: isNarrow ? .infinity : 140, alignment: .leading).frame(width: isNarrow ? nil : 140)
                if let field {
                    PickBox(label: "\(field.words): how", all: field.ways.map { ($0.id, $0.words) }, now: rule.way) {
                        editor.go(rule.id, by: $0)
                        changed()
                    }
                }
                if !isNarrow { values(field).frame(maxWidth: .infinity, alignment: .leading) }
                SignKey(sign: "out", words: "Take this rule out", icon: 14, rests: palette.ink) {
                    editor.remove(rule.id)
                    changed()
                }
            }
            if isNarrow, rule.kept != nil || !editor.takes(rule).isEmpty { values(field) }
            if !wrong.isEmpty { Text(wrong).small().foregroundStyle(palette.signal).padding(.leading, isNarrow ? 0 : 152) }
        }
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        // Behind the row: the list of offers that opens from it lies over the line.
        .background(alignment: .bottom) { Rectangle().fill(palette.lineStrong).frame(height: 1).offset(y: 1) }
        .padding(.bottom, 1)
    }

    @ViewBuilder private func values(_ field: Offered.Field?) -> some View {
        let isRed = editor.isTold && editor.open.contains(rule.id), such = RuleEditor.such[rule.field] ?? ["1", "9"], words = field?.words ?? ""
        Wrap(gap: 8) {
            if rule.kept != nil {
                Text(rule.told).bodyText().frame(height: 20)
                Text("Made elsewhere. It stays as it is.").small().foregroundStyle(palette.inkMuted).frame(height: 20)
            } else {
                switch editor.takes(rule) {
                case "one":
                    number(0, words, such[0], isRed)
                    unit
                case "two":
                    number(0, "\(words), from", such[0], isRed)
                    Text("to").bodyText().frame(height: 34)
                    number(1, "\(words), to", such[1], isRed)
                    unit
                case "ago":
                    number(0, "\(words): how many", "6", isRed)
                    PickBox(label: "\(words): days, weeks, months or years", all: RuleEditor.stretches, now: rule.values.count > 1 ? rule.values[1] : "months") {
                        editor.set(rule.id, 1, $0)
                        changed()
                    }
                case "day": number(0, "\(words): the day", "2025-06-24 or 2025", isRed, wide: 190)
                case "some":
                    ForEach(Array(rule.values.enumerated()), id: \.element) { at, value in
                        HStack(spacing: 8) {
                            if at > 0 { Text("or").small().foregroundStyle(palette.inkMuted) }
                            Chip(words: rule.words.indices.contains(at) ? rule.words[at] : value) {
                                editor.drop(rule.id, at)
                                changed()
                                spot = .init(rule: rule.id)
                            }
                        }
                    }
                    some(field, isRed)
                default: EmptyView()
                }
            }
        }
    }

    @ViewBuilder private var unit: some View { if let unit = RuleEditor.units[rule.field] { Text(unit).bodyText().frame(height: 34) } }

    private func number(_ nth: Int, _ label: String, _ such: String, _ isRed: Bool, wide: Double = 76) -> some View {
        RuleField(label: label, words: Binding { rule.values.indices.contains(nth) ? rule.values[nth] : "" } set: {
            editor.set(rule.id, nth, $0)
            changed()
        }, such: such, wide: wide, isMiddle: wide == 76, isRed: isRed, spot: $spot, at: .init(rule: rule.id, nth: nth))
    }

    private func some(_ field: Offered.Field?, _ isRed: Bool) -> some View {
        let library = app.library, isListed = editor.isListed(rule), none = rule.values.isEmpty, isOpen = editor.menu == .offers(rule.id)
        let such = isListed ? none ? "Pick \(rule.field == "playlist" ? "a playlist" : "from your library")" : "Or another one" : none ? "Type, then Enter" : "Or other words"
        return RuleField(label: field?.words ?? "", words: Binding { editor.typed[rule.id] ?? "" } set: {
            guard $0 != editor.typed[rule.id] ?? "" else { return }
            editor.typed[rule.id] = $0
            guard isListed else { return }
            if isOpen { Task { await library.offer(rule.id, in: editor) } } else { library.openOffers(rule.id, in: editor) }
        }, such: such, wide: 210, isMiddle: false, isRed: isRed, spot: $spot, at: .init(rule: rule.id))
            .onSubmit {
                if !isListed { if editor.takeTyped(rule.id) { changed() } } else if isOpen { pick(editor.at ?? 0) }
                // Enter leaves a field, and there may be another one to say.
                spot = .init(rule: rule.id)
            }
            .onKeyPress(keys: [.downArrow, .upArrow, .escape]) { key in
                guard isListed, isOpen || key.key == .downArrow else { return .ignored }
                if key.key == .escape { (editor.menu, editor.typed[rule.id]) = (nil, nil) } else if !isOpen { library.openOffers(rule.id, in: editor) } else {
                    let last = (editor.offers?.count ?? 0) - 1
                    editor.at = key.key == .downArrow ? min((editor.at ?? -1) + 1, last) : editor.at.flatMap { $0 > 0 ? $0 - 1 : nil }
                }
                return .handled
            }
            .simultaneousGesture(TapGesture().onEnded { if isListed, spot?.rule == rule.id { library.openOffers(rule.id, in: editor) } })
            .under(isOpen: isOpen, shut: { if editor.menu == .offers(rule.id) { (editor.menu, editor.typed[rule.id]) = (nil, nil) } }) {
                OffersMenu(editor: editor, isTyped: !(editor.typed[rule.id] ?? "").isEmpty, press: pick)
                    .onGeometryChange(for: CGFloat.self) { $0.frame(in: .named("page")).maxY } action: { menuFoot = $0 }
            }
    }

    /// Takes one, and the list stays for another.
    private func pick(_ at: Int) {
        guard let offers = editor.offers, offers.indices.contains(at) else { return }
        if editor.take(rule.id, offers[at].value, offers[at].words) { changed() }
        spot = .init(rule: rule.id)
        Task { await app.library.offer(rule.id, in: editor) }
    }
}

/// Something that was picked. A press takes it out.
private struct Chip: View {
    let words: String
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Button(action: press) {
            HStack(spacing: 9) {
                Text(words).type(.sans, 14, line: 18).foregroundStyle(palette.ink)
                SignView(name: "out", size: 9).foregroundStyle(hovered ? palette.ink : palette.inkMuted)
            }
            .padding(.horizontal, 12).frame(minHeight: 34)
            .background(palette.surface2)
            .edged(.key, hovered ? palette.ink : SmartLook.edge)
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().help("Take it out")
    }
}

private struct RuleField: View {
    let label: String
    @Binding var words: String
    let such: String
    var wide = 76.0
    var isMiddle = true
    var isRed = false
    @FocusState.Binding var spot: SmartView.Spot?
    let at: SmartView.Spot
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        TextField("", text: $words)
            .textFieldStyle(.plain)
            .autocorrectionDisabled()
            #if os(iOS)
            // The ones in the middle are numbers. This keyboard has a return key.
            .keyboardType(isMiddle ? .numbersAndPunctuation : .default)
            #endif
            .font(Face.sans.font(14))
            .multilineTextAlignment(isMiddle ? .center : .leading)
            .foregroundStyle(palette.ink)
            .focused($spot, equals: at)
            // The field's own hint stays at the left whatever the words do.
            .overlay(alignment: isMiddle ? .center : .leading) { if words.isEmpty { Text(such).font(Face.sans.font(14)).foregroundStyle(palette.inkFaint).lineLimit(1).allowsHitTesting(false).accessibilityHidden(true) } }
            .padding(.horizontal, 13)
            .frame(width: wide, height: 34)
            .background(palette.surface2)
            .edged(.key, isRed ? palette.signal : hovered ? palette.ink : SmartLook.edge)
            .overlay { if spot == at { if Refresh.isOn { RoundedRectangle(cornerRadius: Refresh.round(.key), style: .continuous).inset(by: -2.5).stroke(palette.ink) } else { Rectangle().inset(by: -2.5).stroke(palette.ink) } } }
            .onHover { hovered = $0 }
            .accessibilityLabel(label)
    }
}

/// A box to choose one thing from.
private struct PickBox: View {
    let label: String
    let all: [(id: String, words: String)]
    let now: String
    let press: (String) -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    init(label: String, all: [(String, String)], now: String, press: @escaping (String) -> Void) { (self.label, self.all, self.now, self.press) = (label, all.map { (id: $0.0, words: $0.1) }, now, press) }

    var body: some View {
        Menu {
            Picker(label, selection: Binding { now } set: { if $0 != now { press($0) } }) { ForEach(all, id: \.id) { Text($0.words).tag($0.id) } }.pickerStyle(.inline).labelsHidden()
        } label: {
            // As wide as the longest of them.
            ZStack(alignment: .leading) { ForEach(all, id: \.id) { one in Text(one.words).opacity(one.id == now ? 1 : 0) } }
                .type(.sans, 14, line: 18).lineLimit(1).fixedSize()
                .foregroundStyle(palette.ink)
                .padding(.leading, 13).padding(.trailing, 33)
                .frame(height: 34)
                .background(palette.surface2)
                .overlay(alignment: .trailing) { Path { $0.addLines([.zero, .init(x: 10, y: 0), .init(x: 5, y: 5)]) }.fill(palette.ink).frame(width: 10, height: 5).padding(.trailing, 12) }
                .edged(.key, hovered ? palette.ink : SmartLook.edge)
                .contentShape(.rect)
        }
        .menuStyle(.button).buttonStyle(Plain()).menuIndicator(.hidden)
        .fixedSize()
        .onHover { hovered = $0 }.hand()
        .accessibilityLabel(label).accessibilityValue(all.first { $0.id == now }?.words ?? "")
    }
}

// MARK: The lists that open

/// All a rule can be about, under four heads.
private struct FieldsMenu: View {
    let editor: RuleEditor
    let many: Int
    let press: (Offered.Field) -> Void
    @FocusState private var focused: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        let all = editor.offered.groups.flatMap(\.fields)
        VStack(alignment: .leading, spacing: 12) {
            ForEach(Array(stride(from: 0, to: editor.offered.groups.count, by: many)), id: \.self) { from in
                HStack(alignment: .top, spacing: 14) {
                    ForEach(editor.offered.groups.dropFirst(from).prefix(many), id: \.words) { group in
                        VStack(alignment: .leading, spacing: 0) {
                            Text(group.words).label().foregroundStyle(palette.inkFaint).padding(.horizontal, 12).padding(.bottom, 6)
                            ForEach(group.fields) { field in MenuLine(words: field.words, isOn: editor.at.map { all[$0].id == field.id } == true, points: { editor.at = all.firstIndex(of: field) }) { press(field) } }
                        }
                        .frame(width: 150)
                    }
                }
            }
        }
        .padding(EdgeInsets(top: 15, leading: 7, bottom: 11, trailing: 7))
        .smartMenu()
        .focusable().focused($focused).focusEffectDisabled()
        .onAppear { focused = true }
        .onKeyPress(keys: [.downArrow, .upArrow, .return, .escape]) { key in
            switch key.key {
            case .downArrow: editor.at = min((editor.at ?? -1) + 1, all.count - 1)
            case .upArrow: editor.at = max((editor.at ?? 0) - 1, 0)
            case .return: if let at = editor.at { press(all[at]) }
            default: editor.menu = nil
            }
            return .handled
        }
    }
}

/// What the library has for a rule.
private struct OffersMenu: View {
    let editor: RuleEditor
    let isTyped: Bool
    let press: (Int) -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        let offers = editor.offers ?? []
        ScrollViewReader { reader in
            ScrollView {
                LazyVStack(spacing: 0) {
                    if offers.isEmpty {
                        Text(!editor.offersWhy.isEmpty ? editor.offersWhy : editor.offers == nil ? "Going through your songs…" : isTyped ? "Nothing like that in your library." : "Nothing left to pick.")
                            .small().foregroundStyle(editor.offersWhy.isEmpty ? palette.inkMuted : palette.signal).padding(.horizontal, 12).padding(.vertical, 8).frame(maxWidth: .infinity, alignment: .leading)
                    }
                    ForEach(Array(offers.enumerated()), id: \.element.id) { at, one in MenuLine(words: one.words, count: plural(one.count, "song", "songs"), isOn: editor.at == at, points: { editor.at = at }) { press(at) } }
                }
                .padding(.vertical, 6)
            }
            .scrollBounceBehavior(.basedOnSize)
            .fadesOut()
            .frame(width: 318, height: min(312, Double(max(1, offers.count)) * 32 + 12))
            .onChange(of: editor.at) { if let at = editor.at, offers.indices.contains(at) { reader.scrollTo(offers[at].id, anchor: Refresh.now(nil, .center)) } }
        }
        .padding(1)
        .smartMenu()
    }
}

private struct MenuLine: View {
    let words: String
    var count: String?
    let isOn: Bool
    let points: () -> Void
    let press: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(words).bodyText().lineLimit(1).foregroundStyle(isOn ? palette.inkInverse : palette.ink).frame(maxWidth: .infinity, alignment: .leading)
                if let count { Text(count).data().foregroundStyle(isOn ? palette.inkInverse : palette.inkMuted) }
            }
            .padding(.horizontal, 12)
            .frame(height: 32)
            .background(isOn ? palette.ink : .clear)
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { if $0 { points() } }.hand()
    }
}

private extension View {
    func smartMenu() -> some View { background(Palette().surface1).edged(.card, Palette.dressed.lineStrong) }
}
