import SwiftUI

/// A playlist's song that is pulled to another place by its number, or all that are picked when it is one of them. A line shows where it would go in.
@MainActor @Observable
final class Pulls {
    /// Where a song would go in: above a row, or under the last one.
    struct Line: Equatable { var row: Int, isUnder = false }

    private(set) var held: Int?
    /// What goes along, from the top to the foot. The held one is in it.
    private(set) var pile: [Int] = []
    /// Where the hand is with it.
    private(set) var at = CGPoint.zero
    private(set) var line: Line?
    /// The number that gets the keyboard next: the song that was moved with it.
    var wants: Int?
    /// The number that has the keyboard.
    var focused: Int?

    /// Where each row that was on show stands in the list.
    @ObservationIgnored var rows: [Int: ClosedRange<Double>] = [:]
    /// Where the list begins in the window, and the place it scrolls in.
    @ObservationIgnored var top = 0.0 { didSet { if held != nil, top != oldValue { look() } } }
    @ObservationIgnored var room = 0.0...0.0
    @ObservationIgnored var scrolls: (Double) -> Void = { _ in }
    @ObservationIgnored var moves: ([Int], Int) -> Void = { _, _ in }
    @ObservationIgnored private var pointer = 0.0
    @ObservationIgnored private var to = 0
    @ObservationIgnored private var rolling: Task<Void, Never>?
    @ObservationIgnored private var letGo = false

    func holds(_ row: Int) -> Bool { held != nil && pile.contains(row) }

    func pulls(_ row: Int, pile all: [Int] = [], to y: Double, x: Double = 0) {
        guard !letGo else { return }
        at = CGPoint(x: x, y: y)
        if held == nil {
            pile = all.contains(row) ? all : [row]
            (held, to) = (row, pile[0])
            roll()
        }
        pointer = y
        look()
    }

    /// The hand has let go.
    func ends() {
        let from = held == nil ? [] : pile, goal = to, stays = isThere
        stop()
        letGo = false
        if !from.isEmpty, !stays { moves(from, goal) }
    }

    /// Esc: what the hand still does counts for nothing until it lets go.
    func cancel() {
        letGo = held != nil
        stop()
    }

    private func stop() {
        rolling?.cancel()
        (held, line, pile) = (nil, nil, [])
    }

    /// They stand there already, one after the other.
    private var isThere: Bool { pile.enumerated().allSatisfy { $1 == to + $0 } }

    /// In front of the first row whose middle is below the pointer. The rows that go along do not count.
    private func look() {
        guard held != nil else { return }
        let y = pointer - top, others = rows.keys.filter { !pile.contains($0) }.sorted()
        guard let last = others.last else { return }
        let after = others.first { row in y < (rows[row]!.lowerBound + rows[row]!.upperBound) / 2 }
        let before = after ?? last + 1
        to = before - pile.count { $0 < before }
        let now = isThere ? nil : after.map { Line(row: $0) } ?? Line(row: last, isUnder: true)
        if line != now { line = now }
    }

    /// Near an end of the page it scrolls on.
    private func roll() {
        rolling = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(16))
                guard let self, held != nil else { return }
                if pointer < room.lowerBound + 40 { scrolls(-12) } else if pointer > room.upperBound - 40 { scrolls(12) }
            }
        }
    }
}

/// What a row of a playlist that can be changed has besides: its number is its handle, and a cross takes it out.
struct ListRow {
    let pulls: Pulls
    let at: Int
    let out: () -> Void
}

struct Grip: View {
    let row: ListRow
    let title: String
    let can: Bool
    let isPicked: Bool
    /// All that are picked, when this one is.
    let pile: () -> [Int]
    let ink: Color
    /// While songs are picked, it is one more or one less.
    let press: () -> Void
    @FocusState private var focused: Bool

    var body: some View {
        let pulls = row.pulls, at = row.at
        Group { if isPicked { SignView(name: "here", size: 14).foregroundStyle(Palette().ink) } else { Text("\(at + 1)").data().foregroundStyle(ink) } }
            .frame(width: 28, height: 24, alignment: .trailing)
            .contentShape(.rect)
            .keyRing(focused) { Rectangle().inset(by: -2.5).stroke(Palette().ink) }
            .focusable(can).focused($focused).focusEffectDisabled()
            .grab(can)
            .help("Pull to move")
            .onTapGesture(perform: press)
            .gesture(DragGesture(minimumDistance: 1, coordinateSpace: .named("window")).onChanged {
                // The ring is for the keyboard.
                focused = false
                pulls.pulls(at, pile: pulls.held == nil ? pile() : [], to: $0.location.y, x: $0.location.x)
            }.onEnded { _ in pulls.ends() }, isEnabled: can)
            .onChange(of: focused) { if focused { pulls.focused = at } else if pulls.focused == at { pulls.focused = nil } }
            .onChange(of: pulls.wants, initial: true) { if pulls.wants == at { (focused, pulls.wants) = (true, nil) } }
            .accessibilityLabel("\(title), number \(at + 1)")
            .accessibilityAdjustableAction { pulls.step($0 == .increment ? 1 : -1, from: at) }
    }
}

extension Pulls {
    /// One place up or down, with the keyboard.
    func step(_ by: Int, from row: Int) {
        guard held == nil, rows[row + by] != nil else { return }
        moves([row], row + by)
    }

    /// The arrows, while a number has the keyboard.
    func moveFocused(by: Int) -> Bool {
        guard let focused else { return false }
        step(by, from: focused)
        return true
    }
}

// MARK: A playlist or a folder that is dragged onto a folder

@MainActor @Observable
final class Carry {
    private(set) var held: String?
    /// The folder it is over. The top of it all has no name.
    private(set) var over: String?
    /// Where the hand is with it.
    private(set) var at = CGPoint.zero
    /// The folders that were in sight when it was picked up. The others are offered at the foot of the page.
    private(set) var seen: Set<String> = []
    /// Where each folder stands in the window.
    @ObservationIgnored var spots: [String: CGRect] = [:]
    /// And where those stand that are offered at the foot.
    @ObservationIgnored var offers: [String: CGRect] = [:]
    /// Where pages are on show. What is scrolled out of it can't be dropped on.
    @ObservationIgnored var room = CGRect.infinite
    @ObservationIgnored private var letGo = false

    func moves(_ id: String, to point: CGPoint) {
        guard !letGo else { return }
        if held != id { (held, seen) = (id, Set(spots.filter { room.contains(CGPoint(x: $0.value.midX, y: $0.value.midY)) }.keys)) }
        at = point
        let found = offers.first { $0.value.contains(point) }?.key ?? (room.contains(point) ? spots.first { $0.key != id && $0.value.contains(point) }?.key : nil)
        if over != found { over = found }
    }

    /// Where it was let go, or none.
    func ends() -> String? {
        defer { (held, over, letGo) = (nil, nil, false) }
        return over
    }

    func cancel() { (letGo, held, over) = (held != nil, nil, nil) }
}

extension View {
    /// Dragged by a mouse once it has moved a little way, and by a finger once it was held.
    func carried(_ carry: Carry, _ id: String, can: Bool, drop: @escaping (String?) -> Void) -> some View { modifier(Carried(carry: carry, id: id, can: can, drop: drop)) }

    func takesDrops(_ carry: Carry, _ id: String) -> some View {
        onGeometryChange(for: CGRect.self) { $0.frame(in: .named("window")) } action: { carry.spots[id] = $0 }.onDisappear { carry.spots[id] = nil }
    }
}

private struct Carried: ViewModifier {
    let carry: Carry
    let id: String
    let can: Bool
    let drop: (String?) -> Void

    func body(content: Content) -> some View {
        #if os(macOS)
        content.opacity(carry.held == id ? 0.4 : 1)
            .highPriorityGesture(DragGesture(minimumDistance: 8, coordinateSpace: .named("window")).onChanged { carry.moves(id, to: $0.location) }.onEnded { _ in ends() }, isEnabled: can)
        #else
        content.opacity(carry.held == id ? 0.4 : 1)
            // Before the button it lies on, which would keep the finger to itself.
            .gesture(HeldDrag(on: can, isFirst: true, space: .named("window"), moves: { carry.moves(id, to: $1) }, ends: ends))
            .sensoryFeedback(.impact(weight: .medium), trigger: carry.held == id) { $1 }
            .sensoryFeedback(.selection, trigger: carry.held == id ? carry.over : nil) { $1 != nil }
        #endif
    }

    private func ends() { if let over = carry.ends() { drop(over.isEmpty ? nil : over) } }
}

/// What is dragged goes along with the hand. The folders that are out of sight stand at the foot of the page meanwhile, so that
/// nothing has to be scrolled to with a full hand.
struct CarryLayer: View {
    let app: AppModel
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let carry = app.library.carry
        ZStack(alignment: .topLeading) {
            if let id = carry.held, case .lists(let told)? = app.library.here?.content {
                let offered = told.offers(for: id, besides: carry.seen)
                if !offered.isEmpty { Foot(carry: carry, offered: offered).transition(calm ? .identity : .offset(y: 8).combined(with: .opacity).animation(.easeOut(duration: 0.16))) }
                let list = told.lists.first { $0.id == id }
                InHand(app: app, title: list?.name ?? told.folders.first { $0.id == id }?.name ?? "", cover: list?.cover, turn: list?.turn, isFolder: list == nil) { carry.at }
            } else if let pulls = app.library.pulls, let held = pulls.held, case .list(let told)? = app.library.here?.content, told.tracks.indices.contains(held) {
                InHand(app: app, title: pulls.pile.count > 1 ? "\(pulls.pile.count) songs" : told.tracks[held].title ?? "", cover: told.tracks[held].cover) { pulls.at }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .animation(.easeOut(duration: 0.16), value: carry.held)
    }

    private struct InHand: View {
        let app: AppModel
        let title: String
        var cover: String?, turn: String?
        var isFolder = false
        /// Read here alone, so that nothing else is made anew while the hand moves.
        let spot: () -> CGPoint
        @Environment(\.palette) private var palette
        @Environment(\.window) private var window
        var body: some View {
            let at = spot()
            HStack(spacing: 10) {
                if isFolder { SignView(name: "folder", size: 20).frame(width: 56, height: 56).edged(.key, palette.lineStrong) } else { Sleeve(app: app, cover: cover, turn: turn).environment(\.coverRound, .card).frame(width: 56, height: 56) }
                Text(title.count > 28 ? title.prefix(27) + "…" : title).bodyText().lineLimit(1).fixedSize()
            }
            .padding(6).padding(.trailing, 8)
            .background(Palette().surface1)
            .edged(.card, palette.lineStrong)
            #if os(iOS)
            // Over the finger, which hides what is under it, and never past the edge.
            .frame(width: 280, alignment: .center)
            .offset(x: min(max(at.x - 140, -20), max(0, window.width - 260)), y: at.y - 96)
            #else
            .offset(x: at.x + 12, y: at.y + 10)
            #endif
            .transition(.identity)
        }
    }

    private struct Foot: View {
        let carry: Carry
        let offered: [ListsPage.Offer]
        @Environment(\.palette) private var palette
        var body: some View {
            VStack(alignment: .leading, spacing: 10) {
                Text("Drop it in").label().foregroundStyle(palette.inkFaint)
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 168), spacing: 8)], alignment: .leading, spacing: 8) {
                    ForEach(offered) { offer in
                        let isOver = carry.over == offer.id
                        HStack(spacing: 10) {
                            SignView(name: offer.id.isEmpty ? "playlists" : "folder", size: 14)
                            Text(offer.name).bodyText().lineLimit(1)
                            Spacer(minLength: 0)
                        }
                        .foregroundStyle(isOver ? palette.inkInverse : palette.ink)
                        .padding(.horizontal, 12).frame(height: 44)
                        .background(isOver ? palette.ink : .clear)
                        .edged(.card, isOver ? palette.ink : palette.lineStrong)
                        .onGeometryChange(for: CGRect.self) { $0.frame(in: .named("window")) } action: { carry.offers[offer.id] = $0 }
                        .onDisappear { carry.offers[offer.id] = nil }
                    }
                }
            }
            .padding(14)
            .background(Palette().surface1)
            .edged(.card, palette.lineStrong)
            .frame(width: max(0, carry.room.width - 16), height: max(0, carry.room.height - 12), alignment: .bottomLeading)
            .offset(x: carry.room.minX, y: carry.room.minY)
        }
    }
}
