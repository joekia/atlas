import AppKit
import Testing
@testable import AtlasKit

/// The keys, as `docs/swift/player-bar.md` section 9 has them.
struct KeyTests {
    @Test(arguments: [
        (49, " ", [], .play), (124, nil, .command, .next), (123, nil, .command, .previous), (124, nil, .control, .next),
        (126, nil, .command, .louder(5)), (125, nil, .command, .louder(-5)), (124, nil, .shift, .seek(5)), (123, nil, .shift, .seek(-5)),
        (37, "l", .command, .love), (3, "f", [], .room), (53, nil, [], .leave),
        (3, "f", .command, .search), (40, "k", .command, .search), (44, "/", [], .search), (33, "[", .command, .back), (123, nil, .option, .back), (15, "r", .command, .refresh), (0, "a", .command, .all), (0, "a", .control, .all), (51, nil, [], .takeOut), (117, nil, [], .takeOut),
        (126, nil, [], .scroll(.lines(-40))), (125, nil, [], .scroll(.lines(40))), (116, nil, [], .scroll(.pages(-1))), (121, nil, [], .scroll(.pages(1))),
        (115, nil, [], .scroll(.top)), (119, nil, [], .scroll(.bottom)),
    ] as [(UInt16, String?, NSEvent.ModifierFlags, Shortcut)])
    func eachKeyDoesItsOwn(_ code: UInt16, _ letter: String?, _ flags: NSEvent.ModifierFlags, _ does: Shortcut) {
        #expect(KeyWatch.shortcut(code, letter, KeyWatch.held(flags)) == does)
    }

    @Test(arguments: [(49, " ", .command), (124, nil, []), (124, nil, [.command, .option]), (40, "k", []), (15, "r", []), (37, "l", []), (0, "a", [])] as [(UInt16, String?, NSEvent.ModifierFlags)])
    func otherKeysAreLeftAlone(_ code: UInt16, _ letter: String?, _ flags: NSEvent.ModifierFlags) {
        #expect(KeyWatch.shortcut(code, letter, KeyWatch.held(flags)) == nil)
    }
}
