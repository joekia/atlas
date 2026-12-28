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
}
