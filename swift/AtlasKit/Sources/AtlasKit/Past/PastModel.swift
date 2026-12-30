import Foundation
import Observation

/// How far ahead of UTC the clock was, in minutes, each from a time on: the engine counts days and hours by it
/// (`clockAhead` in `app/ui/history.js`).
enum Zone {
    @MainActor private static var kept: (key: String, ahead: Json)?

    @MainActor static func ahead(now: Date = .now, in zone: TimeZone = .current) -> Json {
        let day = 86_400.0, key = "\(zone.identifier) \((now.timeIntervalSince1970 / day).rounded(.down))"
        if let kept, kept.key == key { return kept.ahead }
        let ahead = changes(from: 1_009_843_200, to: now.timeIntervalSince1970 + 400 * day, in: zone)
        let told = Json.list(ahead.map { .list([.number($0.from), .number(Double($0.minutes))]) })
        kept = (key, told)
        return told
    }

    static func changes(from start: Double, to end: Double, in zone: TimeZone) -> [(from: Double, minutes: Int)] {
        let day = 86_400.0
        func ahead(_ time: Double) -> Int { zone.secondsFromGMT(for: Date(timeIntervalSince1970: time)) / 60 }
        var all = [(from: start, minutes: ahead(start))]
        for time in stride(from: start, to: end, by: day) where ahead(time) != ahead(time + day) {
            var (before, after) = (time, time + day)
            while after - before > 1 {
                let middle = ((before + after) / 2).rounded(.down)
                if ahead(middle) == ahead(time) { before = middle } else { after = middle }
            }
            all.append((after, ahead(after)))
        }
        return all
    }
}

/// What was listened to. The engine has all of it (`engine/src/history.rs`); this has it look for more.
@MainActor @Observable
final class PastModel {
    private struct Looked: Decodable, Sendable { var new: Bool; var running: Bool; var why: String? }

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private var lookedAt: ContinuousClock.Instant?
    @ObservationIgnored private var looks = 0
    @ObservationIgnored private var looking: Task<Bool, Never>?
    /// Told when there is more than before.
    @ObservationIgnored var came: () -> Void = {}
    /// Whether somebody still looks at something made of it.
    @ObservationIgnored var isLooked: () -> Bool = { false }
    @ObservationIgnored var isUp: () -> Bool = { true }

    init(engine: Engine) { self.engine = engine }

    /// Has Atlas look for listens it does not have yet, when it was not asked for so long. What is on show is there
    /// already, so nobody waits for it, and nothing is said when it can't. Whoever does all the same gets the last look: true
    /// when all there is is here.
    @discardableResult
    func look(after: Duration = .seconds(60), again: Duration = .seconds(8)) async -> Bool {
        let now = ContinuousClock.now
        if isUp(), lookedAt.map({ now - $0 >= after }) ?? true {
            lookedAt = now
            looking = Task { await looks(again: again) }
        }
        return await looking?.value ?? false
    }

    /// Somebody else may have signed in.
    func forget() { (lookedAt, looking, looks) = (nil, nil, 0) }

    private func looks(again: Duration) async -> Bool {
        guard let told: Looked = await engine.tried("history_look", or: "history: new listens could not be asked for.") else { return false }
        if told.new { came() }
        // Atlas is still at it: once more in a moment, a few times at most.
        looks = told.running ? looks + 1 : 0
        guard told.running, looks < 5 else { return !told.running && told.why == nil }
        Task { [weak self] in
            try? await Task.sleep(for: again)
            guard let self else { return }
            // Where nobody looks now, whoever looks next asks at once.
            lookedAt = nil
            guard isLooked() else { return }
            await look(again: again)
        }
        return false
    }
}
