import AppKit
import Testing
@testable import AtlasKit

/// English that comes while somebody reads ahead leaves the line they read where it is.
@MainActor @Suite struct ReadsAheadTests {
    private func lines(english: Bool) -> [Words.Line] {
        (0..<60).map { at in
            var line = Words.Line()
            (line.at, line.end) = (Double(at) * 4000, Double(at) * 4000 + 3000)
            (line.text, line.english) = ("Line number \(at)", english ? "What it means, \(at)" : nil)
            return line
        }
    }

    @Test func theLineStaysWhereItIs() throws {
        let words = WordsView(frame: CGRect(x: 0, y: 0, width: 600, height: 700)), style = WordStyle(size: 27, dressed: true, sound: true, english: true)
        words.layoutSubtreeIfNeeded()
        words.show(lines(english: false), style: style)
        let page = try #require(words.documentView?.layer)
        words.contentView.scroll(to: CGPoint(x: 0, y: 1200))
        words.movedByHand()
        let rows = { page.sublayers ?? [] }, top = { (at: Int) in rows()[at].frame.minY - words.contentView.bounds.minY }
        let first = try #require(rows().indices.first { top($0) >= 0 }), stood = top(first), high = rows()[first].frame.height
        #expect(first > 5)
        words.show(lines(english: true), style: style)
        #expect(rows()[first].frame.height > high, "no English came, so nothing was tried")
        #expect(abs(top(first) - stood) < 1)
    }
}
