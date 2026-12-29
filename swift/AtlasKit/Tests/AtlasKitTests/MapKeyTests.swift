import Foundation
import Testing
@testable import AtlasKit

@MainActor @Suite
struct MapKeyTests {
    /// On a touch screen one key of the app's presses the map's own, by their names.
    @Test func theMapHasTheKeysTheAppPresses() throws {
        let map = String(decoding: try #require(MapFiles.file("/orbits.js")).bytes, as: UTF8.self)
        for name in MapModel.Tool.allCases.map(\.rawValue) + ["Rings", "Genres", "Order rings by year"] {
            #expect(map.contains(#"control(tools, "\#(name)""#) || map.contains(#"control(actions, "\#(name)""#), "\(name)")
        }
        let look = String(decoding: try #require(MapFiles.file("/orbit-look.js")).bytes, as: UTF8.self)
        for part in ["room(f, room) {", "fit(f) {", "loupe(f, c) {", "inFrame(c) {", "label(f, c) {", "leader(f, c, pts, al) {"] { #expect(look.contains("      " + part), "\(part)") }
    }

    /// The map of sounds is as large as in today's app: `fit` in `forTouch` counts on where today's keys stand.
    @Test func theMapsOwnKeysStandWhereTheirRoomIsCounted() throws {
        let look = String(decoding: try #require(MapFiles.file("/orbits.css")).bytes, as: UTF8.self)
        #expect(look.contains(".orbit-actions, .orbit-tools { display: flex; gap: 7px; bottom: calc(var(--deck) + 12px); }"))
        #expect(look.contains("@container (max-width: 820px) {\n  .orbit-tools { right: auto; left: max(52px, 3.6cqw); bottom: calc(var(--deck) + 54px); }"))
        #expect(look.contains(".orbit-key { height: 34px;"))
    }
}
