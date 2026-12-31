import AVFoundation
import Foundation
import Testing
@testable import AtlasKit

/// Joey, Dec 30, 2026: "Switching tabs (i.e., from album to playlist) causes a disconnect and immediate switch to playing through
/// Macbook Speakers." Each key for Apple's list gives its player a way out of its own, and that begins at this Mac. So there is to
/// be one, whatever is drawn anew around it.
@MainActor @Suite(.serialized)
struct AirPlayKeyTests {
    private let bench = Bench()

    @Test func theSpeakerStaysWhateverIsOpened() async throws {
        let server = try Server()
        defer { server.stop() }
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1", "s-2"]), at: 0))
        let songs = try await bench.songs(["s-2", "s-3"])
        app.connect.took(ConnectTests.list(pc: songs[0], phone: songs[1]))
        let second = OtherPlayer(player: app.player, silent: true), airPlay = AirPlay(player: app.player, other: second)
        airPlay.route = { _ in .init(name: "Kitchen") }
        app.airPlay = airPlay
        try await show(.library, app)
        app.press(.devices)
        // By its name: a player that has a song gives another object for the same way each time it is asked.
        func way() -> String? { (second.sound.value(forKey: "outputContext") as? NSObject)?.value(forKey: "ID") as? String }
        try await until("the key") { way() != nil }
        airPlay.opened()
        try await until("the speaker") { airPlay.isOn && airPlay.speaker == "Kitchen" }
        airPlay.shut()
        let first = try #require(way()), sound = second.sound
        var lost: [String] = []
        func after(_ what: String, _ does: () async throws -> Void) async throws {
            let was = way()
            try await does()
            try await Task.sleep(for: .milliseconds(700))
            if way() != was { lost.append(what) }
        }
        try await after("an album") { app.library.go(.album("al-1")) }
        try await after("the playlists") { app.library.go(.playlists) }
        try await after("the queue beside it") { app.press(.queue) }
        try await after("Devices again") { app.press(.devices) }
        try await after("Devices shut") { app.press(.devices) }
        try await after("Devices opened") { app.press(.devices) }
        try await after("Now playing") { app.openNow() }
        try await after("Now playing shut") { app.closeNow() }
        try await after("the map") { app.library.go(.explore) }
        try await after("a page over the map") { app.library.go(.album("al-1")) }
        try await after("the map again") { app.library.go(.explore) }
        try await after("Now playing over the map") { app.openNow() }
        try await after("the playlists from there") { app.library.go(.playlists) }
        try await after("Settings") { app.openSettings() }
        try await after("a narrow window") { stage.window.setContentSize(CGSize(width: 860, height: 700)) }
        // As wide as Joey had it, half of the screen: Devices is under Now playing there.
        try await after("half the screen") { stage.window.setContentSize(CGSize(width: 900, height: 1100)) }
        try await after("Now playing in it") { app.openNow() }
        try await after("a tab from there") { app.library.go(.library) }
        try await after("another tab") { app.library.go(.playlists) }
        try await after("Now playing in it once more") { app.openNow() }
        try await after("shut again") { app.closeNow() }
        try await after("a wide one") { stage.window.setContentSize(CGSize(width: 1440, height: 900)) }
        #expect(lost.isEmpty, "the speaker was let go of by: \(lost)")
        #expect(way() == first && second.sound === sound && airPlay.isOn && airPlay.speaker == "Kitchen")
    }
}
