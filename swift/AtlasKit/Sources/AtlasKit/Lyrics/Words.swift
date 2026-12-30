import Foundation

/// A song's words as the engine hands them over (`shown` in `engine/src/lyrics.rs`). Times are in ms.
struct Words: Decodable, Equatable, Sendable {
    struct Piece: Decodable, Equatable, Sendable {
        var at: Double
        var end: Double
        var text: String
    }
    struct Line: Decodable, Equatable, Sendable {
        /// When the row comes forward, which is a little before it is sung.
        var from: Double?
        var at: Double?
        var end: Double?
        var text: String?
        var words: [Piece]?
        var back: [Piece]?
        var sound: String?
        var sounds: [Piece]?
        var english: String?
        var other: Bool?
        var spoken: String?
        /// Nobody sings.
        var rest: Bool?
    }

    var timing: String
    var says: String?
    var sound: Bool?
    var english: Bool?
    var english_by: String?
    /// Why how they sound, or what they mean, could not be asked for.
    var no_sound: String?
    var no_english: String?
    /// Atlas is still to make it.
    var english_waits: Bool?
    var lines: [Line]

    var isTimed: Bool { timing == "lines" }
    /// There may be more to have under the lines a little later.
    var isUnfinished: Bool { english_waits == true || no_english != nil || no_sound != nil }
}

/// The clock the light goes by. The engine says four times a second where the song is; between two of its answers this runs
/// on, and is put right a little at a time. `docs/PLAYER.md` has the rules, `app/ui/sung.js` today's version of them.
struct SongClock {
    /// With no word from the player for this long, the clock waits for it, in seconds.
    static let waits = 0.7
    /// The light waits for a sound that is this much behind it, and does not go back.
    static let behind = 1.2
    /// The light is this far ahead of the sound: the eye takes a moment too.
    static let early = 0.06

    private var read: Double?
    private var at = 0.0
    private(set) var when = 0.0
    private var told = 0.0

    /// The next place that is told is a jump, however near it is.
    mutating func jumps() { read = nil }

    /// Where the song is at the moment `now`, when the player last said `read` and its sound moves or not.
    mutating func at(_ now: Double, read: Double, moves: Bool) -> Double {
        guard moves else {
            let lit = told - read
            let at = self.read != nil && lit > 0 && lit < Self.behind ? told : read
            (self.read, self.at, when, told) = (read, at, now, at)
            return at
        }
        let guess = at + min(Self.waits, now - when)
        if read == self.read {
            told = guess
            return guess
        }
        let off = read - guess
        let jump = self.read == nil || off > 0.3 || off < -Self.behind
        at = jump ? read : max(told, guess + off * 0.2)
        (self.read, when, told) = (read, now, at)
        return at
    }
}

/// Which rows are sung at a moment, and when that changes next.
struct Sung: Equatable {
    var head = -1
    var now: Set<Int> = []

    init() {}

    /// Two voices can sing over each other: every line that is not over yet stays lit.
    init(_ lines: [Words.Line], at ms: Double) {
        while head + 1 < lines.count, (lines[head + 1].from ?? .infinity) <= ms { head += 1 }
        guard head >= 0 else { return }
        now = Set((0...head).filter { $0 == head || ms < (lines[$0].end ?? 0) })
    }

    /// The moment after `ms` at which another row comes forward or one that is lit is over.
    func next(_ lines: [Words.Line], after ms: Double) -> Double? {
        let comes = head + 1 < lines.count ? lines[head + 1].from : nil
        let goes = now.filter { $0 != head }.compactMap { lines[$0].end }.filter { $0 > ms }.min()
        return [comes, goes].compactMap { $0 }.min()
    }

    /// How far a row is from the one being sung: the further, the softer. What was sung goes sooner.
    func far(_ row: Int) -> Int {
        if now.contains(row) { return 0 }
        let head = max(0, head)
        return min(6, row < head ? head - row + 1 : row - head)
    }
}
