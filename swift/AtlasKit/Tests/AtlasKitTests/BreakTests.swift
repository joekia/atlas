import Testing
@testable import AtlasKit

/// A call, an alarm, and headphones that are pulled out.
@MainActor
struct BreakTests {
    @MainActor final class Music {
        var goes = true
        lazy var breaks = Breaks(goes: { self.goes }, stand: { self.goes = false }, goOn: { self.goes = true })
    }

    @Test func aCallStopsTheMusicAndItGoesOnAfterIt() {
        let music = Music()
        music.breaks.began()
        #expect(!music.goes)
        // iOS can say it twice, as when a second call comes in the first.
        music.breaks.began()
        music.breaks.ended(may: true)
        #expect(music.goes)
    }

    @Test func itStaysStillWhenItDidBeforeOrMayNotGoOn() {
        let music = Music()
        music.goes = false
        music.breaks.began()
        music.breaks.ended(may: true)
        #expect(!music.goes, "It was paused before the call.")
        music.goes = true
        music.breaks.began()
        music.breaks.ended(may: false)
        #expect(!music.goes)
        // The one after it is counted by itself.
        music.breaks.ended(may: true)
        #expect(!music.goes)
    }

    /// iOS does not say the end of every break.
    @Test func aBreakIsOverOnceItIsPlayedByHand() {
        let music = Music()
        music.breaks.began()
        music.breaks.look()
        music.goes = true
        music.breaks.look()
        music.goes = false
        music.breaks.look()
        music.breaks.began()
        music.breaks.ended(may: true)
        #expect(!music.goes, "It was paused by hand before the second call.")
        // The word that it stands comes a moment after it was asked to.
        music.goes = true
        music.breaks.began()
        music.goes = true
        music.breaks.look()
        music.goes = false
        music.breaks.look()
        music.breaks.ended(may: true)
        #expect(music.goes)
    }

    @Test func aVideoClosedInACallLeavesTheMusicForAfterIt() {
        let music = Music()
        #expect(music.breaks.mayGoOn(true))
        music.breaks.began()
        #expect(!music.breaks.mayGoOn(true))
        music.breaks.ended(may: true)
        #expect(music.goes)
        music.breaks.began()
        #expect(!music.breaks.mayGoOn(false), "The music did not go before the video.")
        music.breaks.ended(may: true)
        #expect(!music.goes)
    }

    @Test func pulledOutHeadphonesStopItForGood() {
        let music = Music()
        music.breaks.unplugged()
        #expect(!music.goes)
        music.goes = true
        music.breaks.began()
        music.breaks.unplugged()
        music.breaks.ended(may: true)
        #expect(!music.goes, "Nobody wants to hear it from the speaker after the call.")
    }
}
