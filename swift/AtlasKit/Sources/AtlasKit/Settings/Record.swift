import Foundation
import Observation

/// What happened since the app was opened, the newest at the end. Settings shows it under Log. In front of each line stand
/// the seconds since its song was started. What the engine wrote down is fetched when there is more of it.
@MainActor @Observable
final class Record {
    private(set) var lines: [String] = []
    @ObservationIgnored private var began = ContinuousClock.now
    @ObservationIgnored private var seen = 0
    @ObservationIgnored private var asks = false
    /// The last line there is, as far as was told.
    @ObservationIgnored private var upto = 0
    /// What was noted here while the engine's lines are on their way: those come first.
    @ObservationIgnored private var after: [String] = []

    static let most = 400

    var words: String { lines.joined(separator: "\n") }

    func note(_ words: String) { if asks { after.append(words) } else { write(words) } }

    private func write(_ words: String) {
        let far = (ContinuousClock.now - began) / .seconds(1), at = String(format: "%.2f", far)
        lines = lines.suffix(Self.most - 1) + [String(repeating: " ", count: max(0, 7 - at.count)) + "\(at)  \(words)"]
    }

    /// Fetches what the engine has written down up to the line with this number.
    func follow(_ upto: Int, _ engine: Engine) {
        self.upto = max(self.upto, upto)
        guard upto > seen, !asks else { return }
        asks = true
        Task {
            struct Told: Decodable { let lines: [String], upto: Int }
            // More may be written while it is asked.
            while self.upto > seen { do throws(Because) {
                let told = try await engine.ask("player_lines", ["since": .number(Double(seen))], as: Told.self)
                seen = max(told.upto, seen + 1)
                for line in told.lines {
                    // Each song starts the count of seconds again, under a line of its own.
                    if line.hasPrefix("---- song") { began = .now }
                    write(line)
                }
            } catch {
                seen = self.upto
                write("player: what it wrote down could not be read. \(error.why)")
            } }
            asks = false
            for words in after { write(words) }
            after = []
        }
    }
}
