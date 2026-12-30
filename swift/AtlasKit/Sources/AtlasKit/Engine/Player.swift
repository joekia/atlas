import Foundation
import Observation

/// The player as the screens see it. What each key does and what is shown of it is the engine's to say; this takes the
/// news in the right order and hands the presses on. `at` stands apart from the rest: it changes four times a second, and
/// only what shows the time may be drawn again for it.
@MainActor @Observable
public final class Player {
    /// All but where the song is.
    public private(set) var shown = Shown()
    /// Where the sound goes, once somebody knows better than the engine: AirPlay on the Mac.
    @ObservationIgnored var goesBy: ((Shown.Signal) -> Shown.Signal)?
    var signal: Shown.Signal { goesBy?(shown.signal) ?? shown.signal }
    /// How far into the song the sound is, in seconds. Not for a view's body: see `SongSteps`.
    public private(set) var at: Double = 0 { didSet {
        stands = at
        if Int(at) != second { second = Int(at) }
    } }
    /// The same, for whoever reads it while a view is made and hears of its steps in another way.
    @ObservationIgnored private(set) var stands: Double = 0
    /// The same in whole seconds, for what shows no more than that: whoever reads this is only drawn anew once a second.
    public private(set) var second = 0
    public private(set) var lineup = Lineup()
    /// What the bar says, and whether that is something wrong.
    public private(set) var said: (words: String, wrong: Bool) = ("", false)
    /// Goes up with each jump, so that the lyrics know one was made.
    public private(set) var jumped = 0

    /// The number of the last line that the engine wrote down.
    @ObservationIgnored private(set) var upto = 0

    @ObservationIgnored public let engine: Engine
    @ObservationIgnored private var turn = 0
    @ObservationIgnored private var lineTurn = 0
    @ObservationIgnored private var jumps = 0
    @ObservationIgnored private var dials = 0
    @ObservationIgnored private var hush: Task<Void, Never>?
    /// Told after each news. For what is no screen: the second player, the system's controls.
    @ObservationIgnored public var follows: [@MainActor (Player) -> Void] = []

    /// Where the presses go in place of the engine: to another device, which this player stands for (`ConnectModel`).
    @ObservationIgnored var elsewhere: (@MainActor (String, Json) async -> Bool)?

    /// Told when songs were put on by hand, also while others played already.
    @ObservationIgnored var began: @MainActor () -> Void = {}

    public init(engine: Engine) { self.engine = engine }

    public var song: Song? { lineup.current }
    /// A turn of the dial is on its way.
    var turns: Bool { dials > 0 }

    /// Takes news. What was overtaken by newer news is dropped; the queue has a turn of its own.
    public func took(_ news: News) {
        var told = news.player
        let first = turn == 0
        if told.turn > turn {
            turn = told.turn
            // A jump that is on its way has the last word on where the song is, and the dial on how loud.
            if jumps == 0 || told.serial != shown.serial, told.at != at { at = told.at }
            if dials > 0 { told.volume.percent = shown.volume.percent }
            let says = told.says
            let anew = says.number != shown.says.number
            upto = max(upto, told.upto)
            (told.turn, told.at, told.upto) = (0, 0, 0)
            if told != shown { shown = told }
            if anew { say(says, first: first) }
        }
        if let lineup = news.lineup, news.player.turn > lineTurn {
            lineTurn = news.player.turn
            if lineup != self.lineup { self.lineup = lineup }
        }
        for follow in follows { follow(self) }
    }

    /// Asks for everything, at the start.
    public func open() async {
        do throws(Because) { took(try await engine.ask("queue")) } catch { say(error.why, wrong: true) }
    }

    /// How often somebody asked for something to play. What was asked for last plays, also when its songs take longer to come.
    @ObservationIgnored private(set) var wished = 0
    @discardableResult func wishes() -> Int { wished += 1; return wished }

    /// Asks something that is answered with news. A refusal is said on the bar.
    @discardableResult
    public func ask(_ what: String, _ with: Json = [:]) async -> Bool {
        let starts = ["queue_play", "queue_jump", "queue_hear", "song_radio"].contains(what)
        if starts { wishes() }
        if let elsewhere { return await elsewhere(what, with) }
        do throws(Because) {
            took(try await engine.ask(what, with))
            if starts { began() }
            return true
        } catch {
            say(error.why, wrong: true)
            return false
        }
    }

    /// Presses one of the player's keys.
    public func press(_ what: String, to: Double? = nil) {
        Task { await ask("player_press", ["what": .text(what), "to": to.map(Json.number) ?? .none]) }
    }

    public func pressShuffle() { Task { await ask("player_shuffle", ["on": nil]) } }
    public func pressLove() { Task { await ask("love") } }

    /// Jumps to a place in the song. The time shows it at once, and the engine's older word on it is left aside.
    public func jump(to seconds: Double) {
        guard seconds.isFinite, shown.can_jump else { return }
        at = min(max(0, seconds), shown.length)
        jumped += 1
        jumps += 1
        Task {
            await ask("player_press", ["what": "jump", "to": .number(seconds)])
            jumps -= 1
        }
    }

    /// From 0 to 100. The dial turns at once.
    public func turn(to percent: Double) {
        let loud = min(max(0, percent.rounded()), 100)
        shown.volume.percent = loud
        dials += 1
        Task {
            await ask("player_press", ["what": "volume", "to": .number(loud)])
            dials -= 1
        }
    }

    public func play(_ songs: [Song], at: Int, from: Lineup.From? = nil) async -> Bool {
        await ask("queue_play", ["songs": .of(songs), "at": .number(Double(at)), "from": from.map(Json.of) ?? .none])
    }

    // Without words the bar is cleared, whoever has written there. The first news leaves that be, and what was only for a
    // moment.
    private func say(_ says: Shown.Says, first: Bool) {
        if first && (says.words.isEmpty || says.stays != nil) { return }
        say(says.words, wrong: says.wrong, stays: says.stays)
    }

    public func say(_ words: String, wrong: Bool, stays: Double? = nil) {
        hush?.cancel()
        said = (words, wrong)
        guard let stays else { return }
        hush = Task {
            try? await Task.sleep(for: .milliseconds(stays))
            if !Task.isCancelled { said = ("", false) }
        }
    }
}

extension Json {
    /// A value as the JSON it is written in.
    static func of(_ value: some Encodable) -> Json {
        (try? JSONDecoder().decode(Json.self, from: JSONEncoder().encode(value))) ?? .none
    }
}
