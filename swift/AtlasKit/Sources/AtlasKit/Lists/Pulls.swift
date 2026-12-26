import SwiftUI

/// A playlist's song that is pulled to another place by its number. A line shows where it would go in.
@MainActor @Observable
final class Pulls {
    /// Where a song would go in: above a row, or under the last one.
    struct Line: Equatable { var row: Int, isUnder = false }

    private(set) var held: Int?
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
    @ObservationIgnored var moves: (Int, Int) -> Void = { _, _ in }
    @ObservationIgnored private var pointer = 0.0
    @ObservationIgnored private var to = 0
    @ObservationIgnored private var rolling: Task<Void, Never>?
    @ObservationIgnored private var letGo = false

    func pulls(_ row: Int, to y: Double) {
        guard !letGo else { return }
        if held == nil {
            (held, to) = (row, row)
            roll()
        }
        pointer = y
        look()
    }

    /// The hand has let go.
    func ends() {
        let from = held, goal = to
        stop()
        letGo = false
        if let from, goal != from { moves(from, goal) }
    }

    /// Esc: what the hand still does counts for nothing until it lets go.
    func cancel() {
        letGo = held != nil
        stop()
    }

    private func stop() {
        rolling?.cancel()
        (held, line) = (nil, nil)
    }

    /// In front of the first row whose middle is below the pointer. Its own row does not count.
    private func look() {
        guard let held else { return }
        let y = pointer - top, others = rows.keys.filter { $0 != held }.sorted()
        guard let last = others.last else { return }
        let after = others.first { row in y < (rows[row]!.lowerBound + rows[row]!.upperBound) / 2 }
        to = after.map { $0 > held ? $0 - 1 : $0 } ?? (last > held ? last : last + 1)
        let now = to == held ? nil : after.map { Line(row: $0) } ?? Line(row: last, isUnder: true)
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
    let ink: Color
    @FocusState private var focused: Bool

    var body: some View {
        let pulls = row.pulls, at = row.at
        Text("\(at + 1)").data().foregroundStyle(ink)
            .frame(width: 28, height: 24, alignment: .trailing)
            .contentShape(.rect)
            .overlay { if focused { Rectangle().inset(by: -2.5).stroke(Palette().ink) } }
            .focusable(can).focused($focused).focusEffectDisabled()
            .grab(can)
            .help("Pull to move")
            .onTapGesture {}
            .gesture(DragGesture(minimumDistance: 1, coordinateSpace: .named("window")).onChanged {
                // The ring is for the keyboard.
                focused = false
                pulls.pulls(at, to: $0.location.y)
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
        moves(row, row + by)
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
    /// Where each folder stands in the window.
    @ObservationIgnored var spots: [String: CGRect] = [:]
    /// Where pages are on show. What is scrolled out of it can't be dropped on.
    @ObservationIgnored var room = CGRect.infinite
    @ObservationIgnored private var letGo = false

    func moves(_ id: String, to point: CGPoint) {
        guard !letGo else { return }
        if held != id { held = id }
        let found = room.contains(point) ? spots.first { $0.key != id && $0.value.contains(point) }?.key : nil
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
            .gesture(LongPressGesture(minimumDuration: 0.35).sequenced(before: DragGesture(minimumDistance: 0, coordinateSpace: .named("window"))).onChanged {
                if case .second(true, let drag?) = $0 { carry.moves(id, to: drag.location) }
            }.onEnded { _ in ends() }, isEnabled: can)
        #endif
    }

    private func ends() { if let over = carry.ends() { drop(over.isEmpty ? nil : over) } }
}
