import SwiftUI

/// The queue's panel. The order is the engine's; this holds what of it is on show, and what is being done to it.
@MainActor @Observable
final class QueueModel {
    struct Autoplay: Decodable, Equatable { var on = true, strength = 70.0 }

    private(set) var plan = QueuePlan()
    private(set) var lineup = Lineup()
    private(set) var autoplay = Autoplay()
    private(set) var beforeOpen = false
    var fitIsOpen = false
    /// The way back from clearing the queue is offered.
    private(set) var regrets = false
    /// The song that is being pulled to another place.
    private(set) var pull: QueuePlan.Pull?
    /// How far each of the others has moved, to make room for it.
    private(set) var room: [String: Double] = [:]
    /// The number of the song that the keyboard is on.
    var focused: Int?

    var scroll = ScrollPosition(edge: .top)
    @ObservationIgnored var scrolled = 0.0
    @ObservationIgnored var high = 400.0
    @ObservationIgnored var calm = false
    /// Told each time other songs are lined up.
    @ObservationIgnored var changed: () -> Void = {}

    /// How many songs are drawn at first, and how many more each time the end of the list comes near.
    static let rows = 100
    /// How long the way back from clearing is offered, in seconds.
    static let regret = 12.0

    @ObservationIgnored private var shown = rows
    @ObservationIgnored private let player: Player
    @ObservationIgnored private var regretting: Task<Void, Never>?
    @ObservationIgnored private var rolling: Task<Void, Never>?
    /// Esc was pressed: what the hand still does counts for nothing until it lets go.
    @ObservationIgnored private var letGo = false
    /// Where in the window's list the pull began, and how far the list was scrolled then.
    @ObservationIgnored private var began: (pointer: Double, scrolled: Double)?
    @ObservationIgnored private var pointer = 0.0

    static let slides = Animation.timingCurve(0.25, 0.7, 0.2, 1, duration: 0.3)

    init(player: Player) {
        self.player = player
        player.follows.append { [weak self] _ in self?.follow() }
    }

    // MARK: What is on show

    private func made() -> QueuePlan { QueuePlan(lineup, shown: shown, beforeOpen: beforeOpen, autoplay: autoplay.on, isRefreshed: Refresh.isOn) }

    /// The rows have other heights in the new look.
    func looks() { if plan.isRefreshed != Refresh.isOn { plan = made() } }

    /// The queue was told anew. Rows that were there slide to where they are now.
    private func follow() {
        let told = player.lineup
        guard told != lineup else { return }
        func playing(_ lineup: Lineup) -> Int? { lineup.at.flatMap { lineup.serials.indices.contains($0) ? lineup.serials[$0] : nil } }
        let anew = playing(told) != playing(lineup), old = plan
        lineup = told
        if (told.at ?? 0) == 0 { beforeOpen = false }
        if told.cleared == 0 { regrets = false }
        var new = made()
        if anew, scrolled > 0 {
            // Songs went from above. What was in sight stays where it was. After a jump far down there is none of it left.
            var to = 0.0
            if let still = old.items.first(where: { $0.nth != nil && $0.top >= scrolled && new.top(of: $0.id) != nil }) { to = max(0, scrolled + new.top(of: still.id)! - still.top) } else {
                shown = Self.rows
                new = made()
            }
            (plan, pull, room) = (new, nil, [:])
            scroll.scrollTo(y: to)
        } else {
            withAnimation(calm || old.items.isEmpty ? nil : Self.slides) { (plan, pull, room) = (new, nil, [:]) }
        }
        endPull()
        changed()
    }

    func scrolled(to y: Double) {
        scrolled = y
        if plan.first + shown < lineup.songs.count, y + 2 * high > plan.high {
            shown += Self.rows
            plan = made()
        }
    }

    /// The songs before this one are out of the way until they are asked for. The last of them are the ones to look at.
    func turnBefore() {
        beforeOpen.toggle()
        plan = made()
        guard beforeOpen else { return }
        let now = plan.items.first { if case .head(let head) = $0.kind { head.part != .before } else { false } }
        scroll.scrollTo(y: now.map { max(0, $0.top - high * 0.7) } ?? max(0, plan.high - high))
    }

    // MARK: Changing it

    private func change(_ what: String, _ with: Json = [:]) { Task { await player.ask(what, with) } }

    func jump(to nth: Int) { change("queue_jump", ["at": .number(Double(nth))]) }
    func takeOut(_ nth: Int) { change("queue_remove", ["at": .number(Double(nth))]) }

    /// Moves a song to another place among the ones to come. True when it went.
    @discardableResult
    func move(_ nth: Int, to: Int) async -> Bool {
        guard to != nth, to >= plan.first, to < lineup.songs.count else { return false }
        return await player.ask("queue_move", ["at": .number(Double(nth)), "to": .number(Double(to))])
    }

    /// An arrow key, while the keyboard is on a song.
    func moveFocused(by: Int) -> Bool {
        guard let focused, let nth = lineup.serials.firstIndex(of: focused) else { return false }
        Task { await move(nth, to: nth + by) }
        return true
    }

    func turnMix() { change("queue_mix", ["on": .yes(lineup.mix == nil || lineup.mix == Json.none)]) }

    func clear() {
        Task {
            guard await player.ask("queue_clear_rest"), lineup.cleared > 0 else { return }
            unfold { regrets = true }
            regretting?.cancel()
            regretting = Task {
                try? await Task.sleep(for: .seconds(Self.regret))
                if !Task.isCancelled { unfold { regrets = false } }
            }
        }
    }

    func undoClear() {
        regretting?.cancel()
        unfold { regrets = false }
        change("queue_undo_clear")
    }

    /// Stops the music in so many minutes, after this song (0), or not.
    func sleep(_ minutes: Double?) { change("queue_sleep", ["minutes": minutes.map(Json.number) ?? .none]) }

    func turnFit() { unfold { fitIsOpen.toggle() } }

    /// A part of the panel grows, and what is under it gives way.
    private func unfold(_ does: () -> Void) { withAnimation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.24), does) }

    func askAutoplay() {
        Task { if let told: Autoplay = await player.engine.tried("autoplay", or: "autoplay: the setting could not be read.") { took(told) } }
    }

    func setAutoplay(on: Bool? = nil, strength: Double? = nil) {
        Task {
            do throws(Because) { took(try await player.engine.ask("autoplay_set", ["on": .yes(on ?? autoplay.on), "strength": .number(strength ?? autoplay.strength)])) } catch { player.say(error.why, wrong: true, stays: nil) }
        }
    }

    private func took(_ told: Autoplay) {
        guard told != autoplay else { return }
        autoplay = told
        plan = made()
    }

    static func fit(_ strength: Double) -> String { strength == 0 ? "Any song" : strength < 35 ? "Loose" : strength < 70 ? "Fairly close" : strength < 100 ? "Close" : "Closest" }

    var autoplaySays: String {
        let how = autoplay.strength == 0 ? "Any songs from the library" : "Songs that fit the last ones (\(Self.fit(autoplay.strength).lowercased()), by tempo, genre and key)"
        let auto = autoplay.on ? "\(how) are lined up when the queue is about to run out." : "Autoplay is off. The music stops when the queue ends."
        let mixed = autoplay.strength == 0 ? "Shuffle is by chance alone." : "Shuffle keeps songs that fit together, and artists apart."
        return "\(auto) \(mixed)\(mixes && autoplay.strength > 0 ? " Both look for songs that mix first." : "")"
    }

    var mixes: Bool { lineup.mix != nil && lineup.mix != Json.none }

    // MARK: Pulling a song to another place

    /// The hand holds a song and moves. `start` and `now` are heights in the box, not in the list.
    func pulls(from start: Double, to now: Double) {
        guard !letGo else { return }
        if pull == nil {
            guard began == nil, let item = plan.item(at: start + scrolled), let nth = item.nth, nth >= plan.first else { return letGo = true }
            began = (start, scrolled)
            pull = .init(id: item.id)
        }
        pointer = now
        followHand()
        if rolling == nil { roll() }
    }

    private func followHand() {
        guard let began else { return }
        // The held one goes with the hand at once; the others glide.
        pull?.by = pointer - began.pointer + scrolled - began.scrolled
        guard let pull else { return }
        var now = pull.moves(plan)
        now[pull.id] = nil
        // Said here and not in the view: there it would hold up the rows that leave the list.
        if now != room { withAnimation(calm ? nil : .easeOut(duration: 0.18)) { room = now } }
    }

    /// Near an end of the list the list moves on, for as long as the song is held there.
    private func roll() {
        rolling = Task {
            while !Task.isCancelled, pull != nil {
                let by = pointer < 36 ? -7.0 : pointer > high - 36 ? 7.0 : 0
                let to = min(max(0, scrolled + by), max(0, plan.high - high))
                if by != 0, to != scrolled {
                    scroll.scrollTo(y: to)
                    scrolled = to
                    followHand()
                }
                try? await Task.sleep(for: .milliseconds(16))
            }
        }
    }

    func letsGo() {
        defer { letGo = false }
        guard let pull, let (from, to) = pull.to(plan) else { return endPull() }
        rolling?.cancel()
        rolling = nil
        began = nil
        guard from != to, let nth = plan.rowsToCome[from].nth else { return cancelPull(held: false) }
        // The rows stay where they were pulled to until the queue is told as it is then.
        let first = plan.first
        Task { if await !move(nth, to: first + to) { cancelPull(held: false) } }
    }

    /// Esc: it goes back to where it was.
    func cancelPull(held: Bool = true) {
        withAnimation(calm ? nil : Self.slides) { (pull, room) = (nil, [:]) }
        endPull()
        letGo = held
    }

    private func endPull() {
        // The queue changed under a hand that still holds a song: that one has let go.
        if began != nil { letGo = true }
        rolling?.cancel()
        (rolling, began) = (nil, nil)
    }
}
