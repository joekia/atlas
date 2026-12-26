#if os(macOS)
import AppKit
import Testing
@testable import AtlasKit

/// The keys, as `docs/swift/player-bar.md` section 9 has them.
struct KeyTests {
    @Test(arguments: [
        (49, " ", [], .play), (124, nil, .command, .next), (123, nil, .command, .previous), (124, nil, .control, .next),
        (126, nil, .command, .louder(5)), (125, nil, .command, .louder(-5)), (124, nil, .shift, .seek(5)), (123, nil, .shift, .seek(-5)),
        (37, "l", .command, .love), (3, "f", [], .room), (53, nil, [], .leave),
    ] as [(UInt16, String?, NSEvent.ModifierFlags, Shortcut)])
    func eachKeyDoesItsOwn(_ code: UInt16, _ letter: String?, _ flags: NSEvent.ModifierFlags, _ does: Shortcut) {
        #expect(KeyWatch.shortcut(code, letter, flags) == does)
    }

    @Test(arguments: [(49, " ", .command), (124, nil, []), (124, nil, [.command, .option]), (3, "f", .command), (37, "l", []), (0, "a", .command)] as [(UInt16, String?, NSEvent.ModifierFlags)])
    func otherKeysAreLeftAlone(_ code: UInt16, _ letter: String?, _ flags: NSEvent.ModifierFlags) {
        #expect(KeyWatch.shortcut(code, letter, flags) == nil)
    }
}
#endif
