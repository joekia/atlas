import Foundation
import JavaScriptCore
import Testing
@testable import AtlasKit

/// The colours worked out here against those of today's app, whose own code is run beside it.
struct FlowTests {
    let page: JSContext

    init() throws {
        let ui = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../../../app/ui").standardized
        page = JSContext()
        var wrong: String?
        page.exceptionHandler = { _, why in wrong = why?.toString() }
        // `const` does not become a property of the page, so it is looked up by evaluating its name.
        page.evaluateScript(try String(contentsOf: ui.appending(path: "colours.js"), encoding: .utf8))
        let artist = try String(contentsOf: ui.appending(path: "artist.js"), encoding: .utf8)
        page.evaluateScript(String(artist[artist.range(of: "function shadesOf")!.lowerBound..<artist.range(of: "// The same with a light for each")!.lowerBound]))
        let dressed = try String(contentsOf: ui.appending(path: "dressed.js"), encoding: .utf8)
        // From its numbers to its sums, with what draws on the screen left out.
        let parts = [("const FLOW_WIDE", "// `at` is how far"), ("const soft =", "// The colour of one dot of the grid"), ("function drawFlow", "// On Now playing, and behind")]
        page.evaluateScript("var innerWidth = 1280, innerHeight = 828; var flow = { glass: () => {}, parts: null, spare: null, at: 40, was: null, next: null, mix: 1 };")
        for (from, to) in parts { page.evaluateScript(String(dressed[dressed.range(of: from)!.lowerBound..<dressed.range(of: to)!.lowerBound])) }
        try #require(wrong == nil, "\(wrong ?? "")")
    }

    /// Covers of several kinds: loud, pale, grey, and one yellow.
    static let covers: [[UInt8]] = (0..<4).map { kind in
        (0..<48 * 48).flatMap { at -> [UInt8] in
            let (x, y) = (at % 48, at / 48)
            return switch kind {
            case 0: [UInt8(x * 5), UInt8(y * 5), UInt8((x + y) * 2), 255]
            case 1: [UInt8(200 + x / 2), UInt8(190 + y / 2), 200, 255]
            case 2: [UInt8(x + y), UInt8(x + y), UInt8(x + y), 255]
            default: [UInt8(150 + x * 2), UInt8(130 + y * 2), UInt8(x / 2), 255]
            }
        }
    }

    @Test(arguments: 0..<4) func theColoursAreTodays(kind: Int) throws {
        let dots = Self.covers[kind]
        page.setObject(dots.map(Int.init), forKeyedSubscript: "dots" as NSString)
        let main = page.evaluateScript("dots = Uint8ClampedArray.from(dots); var main = shadesOf({ found: standOut([dots]), cast: castOf([dots]), light: lightness([dots]) }).shines[0]; main")!.toString()!
        let mine = Colours.main(of: dots)
        #expect(main == "rgb(\(mine.x), \(mine.y), \(mine.z))")

        let theirs = page.evaluateScript("Array.from(wearable(dots, main))")!.toArray() as! [Double]
        let worn = Flow.wearable(dots, main: mine)
        #expect(theirs.count == worn.count * 3)
        for at in worn.indices { for part in 0..<3 { #expect(abs(theirs[at * 3 + part] - Double(worn[at][part])) < 1e-5) } }

        page.evaluateScript("flow.next = flow.was = wearable(dots, main); flow.at = 73.4; drawFlow();")
        var flow = Flow()
        flow.turn(to: worn)
        flow.at = 73.4
        flow.draw(tall: 828.0 / 1280)
        for part in 0..<3 {
            let grid = page.evaluateScript("Array.from(flow.parts[\(part)])")!.toArray() as! [Double]
            let furthest = zip(grid, flow.grid).map { abs($0 - Double($1[part])) }.max()!
            // A step of brightness on the screen is about 0.004.
            #expect(furthest < 0.0005, "part \(part): \(furthest)")
        }
    }

    @Test func itComesToRestAndTurnsFromWhatIsOnShow() {
        var flow = Flow()
        flow.turn(to: Flow.Dots(repeating: [0, 0, 0, 0], count: 576))
        flow.turn(to: Flow.Dots(repeating: [1, 0, 0, 0], count: 576))
        let moves = flow.step(0.7, goes: true, calm: false)
        #expect(moves)
        #expect(abs(flow.mix - 0.5) < 1e-9)
        flow.turn(to: Flow.Dots(repeating: [0, 0, 0, 0], count: 576))
        #expect(abs(flow.was[0].x - 0.5) < 1e-6)
        var steps = 0
        while flow.step(0.1, goes: false, calm: false) { steps += 1 }
        #expect(steps < 20 && flow.speed == 0)
    }

    @Test func aFrameIsQuicklyWorkedOut() {
        var flow = Flow()
        flow.turn(to: Flow.wearable(Self.covers[0], main: Colours.main(of: Self.covers[0])))
        let time = ContinuousClock().measure { for _ in 0..<30 { flow.draw(tall: 0.6) } }
        print("flow: \(time / 30) a frame")
    }
}
