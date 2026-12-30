import Foundation
import JavaScriptCore
import Testing
@testable import AtlasKit

/// The sums behind the words and the waveform, next to those of today's app.
struct WordsTests {
    static func ui(_ name: String) throws -> String {
        try String(contentsOf: URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../../../app/ui/\(name)").standardized, encoding: .utf8)
    }
    static func part(_ text: String, _ from: String, _ to: String) -> String { String(text[text.range(of: from)!.lowerBound..<text.range(of: to)!.lowerBound]) }

    /// A song as the player tells it, four times a second and never quite even, with a jump, a pause and a silence in it.
    @Test func theClockGoesAsTodays() throws {
        let page = JSContext()!, sung = try Self.ui("sung.js")
        page.evaluateScript("var now = 0, read = 0, moves = true; var performance = { now: () => now }; var playingAt = () => read; var soundMoves = () => moves;")
        page.evaluateScript("const CLOCK_WAITS = 0.7, LIGHT_WAITS = 1.2; const sungClock = { read: null, at: 0, when: 0, told: 0 };")
        page.evaluateScript(Self.part(sung, "function lightJumps", "// True while the sound moves on"))
        page.evaluateScript(Self.part(sung, "function sungAt", "// Whether there are words on show"))
        var clock = SongClock(), read = 0.0, last = 0.0, furthest = 0.0
        for frame in 0..<3000 {
            let now = Double(frame) / 60, song = now > 20 ? now + 40 : now
            let moves = !(30..<34).contains(now)
            // The news is a little late, by a different amount each time, and stays away for two seconds once.
            if frame % 15 == 0 && !(40..<42).contains(now) { read = moves ? song - 0.02 * Double(frame % 7) : read }
            if frame == 1200 { clock.jumps(); page.evaluateScript("lightJumps()") }
            let mine = clock.at(now, read: read, moves: moves)
            page.evaluateScript("now = \(now * 1000); read = \(read); moves = \(moves)")
            let theirs = page.evaluateScript("sungAt()")!.toDouble()
            #expect(abs(mine - theirs) < 1e-6, "frame \(frame)")
            if mine < last { furthest = max(furthest, last - mine) }
            last = mine
        }
        #expect(furthest == 0, "the light went back by \(furthest) s")
    }

    @Test func theRowsComeForwardAsTodays() throws {
        func line(_ from: Double, _ end: Double) -> Words.Line { .init(from: from, at: from, end: end) }
        // The second voice sings on over the next two rows.
        let lines = [line(1000, 3000), line(3000, 9000), line(5000, 7000), line(8000, 9500), line(12000, 14000)]
        #expect(Sung(lines, at: 0) == Sung())
        #expect(Sung(lines, at: 5500).now == [1, 2])
        #expect(Sung(lines, at: 8500).now == [1, 3])
        // A row that is over stays lit until another one comes.
        #expect(Sung(lines, at: 11000).now == [3])
        // Whatever the moment, nothing changes before the one that is said to be next, and something does then.
        for ms in stride(from: 0.0, through: 13000, by: 37) {
            let sung = Sung(lines, at: ms)
            guard let next = sung.next(lines, after: ms) else { #expect(ms >= 12000); continue }
            #expect(next > ms)
            #expect(Sung(lines, at: next - 0.01) == sung)
            #expect(Sung(lines, at: next) != sung)
        }
        let sung = Sung(lines, at: 8500)
        #expect(lines.indices.map(sung.far) == [4, 0, 2, 0, 1])
    }

    @Test func theWaveformIsTodays() throws {
        let page = JSContext()!
        page.evaluateScript("const wave = { loud: [], seconds: 0, bars: [] };")
        page.evaluateScript(Self.part(try Self.ui("player.js"), "function waveBars", "// How tall the bars are"))
        let loud = (0..<800).map { Double(($0 * 7919) % 200 + 20) }
        for (seconds, width) in [(nil, 612.0), (61.5, 612), (61.5, 121), (3, 300), (nil, 2500)] as [(Double?, Double)] {
            let part = Array(loud.prefix(seconds.map { Int($0 / 240 * 800) } ?? 800))
            page.setObject(part, forKeyedSubscript: "loud" as NSString)
            let theirs = page.evaluateScript("Object.assign(wave, { loud, seconds: \(seconds.map { "\($0)" } ?? "null"), bars: [] }); waveBars(\(width), 240)")!.toArray() as! [Double]
            let mine = Wave.Bars(loud: part, seconds: seconds).heights(width: width, length: 240)
            #expect(mine.count == theirs.count)
            for (a, b) in zip(mine, theirs) { #expect(abs(a - b) < 1e-9) }
        }
    }

    @Test func aLongTitleStandsOnTwoLines() {
        #expect(NameFace.own.lines("Paper Boats", most: 24) == ["Paper Boats"])
        #expect(NameFace.own.lines("The Long Way Home From the Harbour", most: 24) == ["The Long Way Home", "From the Harbour"])
        #expect(NameFace.own.lines("Supercalifragilisticexpialidocious", most: 24) == ["Supercalifragilisticexpialidocious"])
    }

    /// The pieces of a row are as wide together as the row is set, and stand where they are drawn.
    @Test func theWordsOfARowStandInTheirPlaces() throws {
        let text = ["Fold ", "the ", "pa", "per ", "care", "ful", "ly ", "now"]
        let row = Words.Line(from: 0, at: 0, end: 4000, text: text.joined(), words: text.enumerated().map { .init(at: Double($0.offset) * 500, end: Double($0.offset) * 500 + 500, text: $0.element) })
        let wide = RowSheet(row, width: 800, style: .init(size: 30, dressed: true, sound: false, english: false))
        #expect(wide.words.count == 5)
        #expect(wide.words.map(\.pieces.count) == [1, 1, 2, 3, 1])
        for (one, next) in zip(wide.words, wide.words.dropFirst()) { #expect(one.box.maxX < next.box.minX) }
        #expect(abs(wide.height - (0.42 * 2 + 1.24) * 30) < 0.01)
        let narrow = RowSheet(row, width: 200, style: .init(size: 30, dressed: true, sound: false, english: false))
        #expect(narrow.height > wide.height * 1.5)
        #expect(narrow.words.allSatisfy { $0.box.maxX <= 200 })
        #expect(wide.picture(far: 0, lit: false, on: Screen(scale: 2)) != nil)
        #expect(wide.picture(far: 6, lit: false, on: Screen(scale: 2)) != nil)
    }
}
