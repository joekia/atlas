#if os(macOS)
import Foundation
import JavaScriptCore
import Testing
@testable import AtlasKit

/// What today's pages work out in JavaScript, and this app in Swift: the same, over many cases. Today's own files are run.
struct SameTests {
    static let pages = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../../../app/ui").standardizedFileURL

    /// Today's code, with only the functions asked for of a file that needs a page around it.
    private func today(_ files: [(String, [String])]) throws -> JSContext {
        let context = try #require(JSContext())
        for (file, functions) in files {
            let code = try String(contentsOf: Self.pages.appending(path: file), encoding: .utf8)
            if functions.isEmpty { context.evaluateScript(code) }
            for name in functions {
                let from = try #require(code.range(of: "function \(name)(")), to = try #require(code.range(of: "\n}\n", range: from.lowerBound..<code.endIndex))
                context.evaluateScript(String(code[from.lowerBound..<to.upperBound]))
            }
        }
        #expect(context.exception == nil, "\(context.exception?.toString() ?? "")")
        return context
    }

    @Test func cardsAreAsWide() throws {
        let today = try today([("grids.js", ["cardWidth"])])
        today.evaluateScript("var CARD_GAP = 16;")
        let width = try #require(today.objectForKeyedSubscript("cardWidth"))
        for shut in stride(from: 300.0, through: 3400, by: 3.7) {
            for open in [shut, shut - Cards.sideTakes] where open > 100 {
                for least in [120, 150, 173.3, 206, 226, 330] {
                    let theirs = try #require(width.call(withArguments: [shut, open, least])).toDouble(), mine = Cards.width(shut, open, least)
                    #expect(abs(theirs - mine) < 0.001, "\(shut) wide, \(open) beside the queue, at least \(least): \(mine), not \(theirs)")
                }
            }
        }
    }

    @Test func coversShineTheSame() throws {
        let today = try today([("colours.js", []), ("artist.js", ["shadesOf"])])
        today.evaluateScript("var of = (all) => { const { ground, shines, tint } = shadesOf({ found: standOut(all), cast: castOf(all), light: lightness(all) }); return [ground, ...shines, tint].join('|'); };")
        let of = try #require(today.objectForKeyedSubscript("of"))
        var chance = Chance(seed: 7)
        for turn in 0..<60 {
            // Pictures of a few flat colours, from grey to strong and from dark to light, one to three at a time.
            let pictures = (0..<(1 + turn % 3)).map { _ -> [UInt8] in
                let strong = Double(turn % 6) / 5, few = (0..<(1 + turn % 5)).map { _ -> [UInt8] in
                    let grey = Double(chance.next() % 256)
                    return (0..<3).map { _ in UInt8(grey + (Double(chance.next() % 256) - grey) * strong) }
                }
                return (0..<(48 * 48)).flatMap { few[Int($0 / 97) % few.count] + [255] }
            }
            let theirs = try #require(of.call(withArguments: [pictures.map { $0.map(Int.init) }]).toString()).components(separatedBy: "|")
            let shades = Colours.shades(of: pictures)
            let mine = ([shades.ground] + shades.shines).map(written) + [shades.tint.map(written) ?? ""]
            #expect(mine == theirs, "case \(turn)")
        }
    }

    private func written(_ colour: SIMD3<UInt8>) -> String { "rgb(\(colour.x), \(colour.y), \(colour.z))" }

    /// The same numbers every time.
    private struct Chance { var seed: UInt64; mutating func next() -> UInt64 { seed = seed &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407; return seed >> 33 } }
}
#endif
