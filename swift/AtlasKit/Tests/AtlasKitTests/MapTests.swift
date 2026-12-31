import AppKit
import SwiftUI
import Testing
import WebKit
@testable import AtlasKit

/// The Orbits map, in a window that nobody sees.
@MainActor @Suite(.serialized)
struct MapTests {
    let server = try! Server()
    let bench = Bench()

    private func until(_ what: String, within: Double = 15, _ isSo: () async throws -> Bool) async throws {
        let began = Date.now
        while try await !isSo() {
            guard Date.now.timeIntervalSince(began) < within else { throw Because(why: "\(what) did not come") }
            try await Task.sleep(for: .milliseconds(20))
        }
    }

    private func js<One>(_ app: AppModel, _ script: String, as: One.Type = Bool.self) async throws -> One? { try await app.map.view.evaluateJavaScript(script) as? One }
    private let drawn = "typeof mapOf === 'function' && Boolean(mapOf() && mapOf().visible && !mapOf().opens && mapOf().frame.intro === 1)"

    /// The app with the map on show. `opens`: as at the start of the app, with the opening.
    private func open(opens: Bool = false) async throws -> (AppModel, Stage) {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine)
        app.map.view.drawsCovered()
        if opens { LibraryModel.home = .orbits }
        let stage = Stage(app, front: true)
        await app.start()
        LibraryModel.home = .library
        if !opens {
            app.library.go(.orbits)
            try await until("the map") { try await self.js(app, "typeof mapOf === 'function' && Boolean(mapOf())") == true }
            _ = app.map.press("")
            try await until("the map at rest") { try await self.js(app, drawn) == true }
        }
        return (app, stage)
    }

    @Test func itsFilesAreTheOnesOfTodaysApp() throws {
        let today = SameTests.pages
        for name in ["colours.js", "orbit-map.js", "orbit-grain.js", "orbit-ground.js", "orbit-look.js", "orbits.js", "orbits.css", "tokens.css", "components.css", "fonts.css"] {
            #expect(MapFiles.file("/\(name)")?.bytes == (try Data(contentsOf: today.appending(path: name))), "Copy app/ui/\(name) into Resources/Map.")
        }
        #expect(MapFiles.file("/fonts/AgencyFB-Bold.woff2") != nil && MapFiles.file("/../Fonts/AgencyFB-Bold.woff2") == nil && MapFiles.file("/nothing.js") == nil)
    }

    @Test(.mouse) func everySongHasAPointAndTheQueueIsShutBesideIt() async throws {
        let (app, stage) = try await open()
        defer { stage.settle() }
        let songs = try #require(try await js(app, "mapOf().frame.model.songs.length", as: Int.self))
        #expect(songs > 200 && app.mapIsOn && !app.sideIsOpen && app.map.chrome == 1)
        #expect(app.map.record.count == 1 && app.map.record[0].hasPrefix("map: the songs came in"), "Nothing went wrong in the page: \(app.map.record)")
    }

    /// Where a song is drawn, from the window's top left, away from the map's edges and its words. With `not`, another one.
    private func dot(_ app: AppModel, not other: Int = -1) async throws -> (i: Int, id: String, album: String, at: CGPoint) {
        let words = try #require(try await js(app, """
        (() => { const f = mapOf().frame, name = mapOf().callout.getBoundingClientRect();
          for (let i = 0; i < f.model.songs.length; i += 1) { const x = f.px[i], y = f.py[i];
            if (i === \(other) || !(x > 420 && x < 860 && y > 200 && y < 560) || (x > name.left - 30 && x < name.right + 30 && y > name.top - 30 && y < name.bottom + 30)) continue;
            if (OrbitMap.pickSong(f, x, y, f.look.pick) === i) return JSON.stringify([i, f.model.songs[i].song.id, f.model.songs[i].song.album_id, x, y]); }
          return ""; })()
        """, as: String.self))
        guard case .list(let told) = try JSONDecoder().decode(Json.self, from: Data(words.utf8)), case .number(let i) = told[0], case .text(let id) = told[1], case .text(let album) = told[2], case .number(let x) = told[3], case .number(let y) = told[4] else { throw Because(why: "no song is drawn") }
        return (Int(i), id, album, CGPoint(x: x, y: y))
    }

    /// A hand takes a moment for each: of a press and a release told in one and the same instant the page may miss one.
    private func mouse(_ stage: Stage, _ kind: NSEvent.EventType, _ at: CGPoint, clicks: Int = 1) async throws {
        let high = stage.window.contentView!.bounds.height
        let event = NSEvent.mouseEvent(with: kind, location: CGPoint(x: at.x, y: high - at.y), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: stage.window.windowNumber, context: nil, eventNumber: 0, clickCount: clicks, pressure: 1)!
        stage.window.sendEvent(event)
        try await Task.sleep(for: .milliseconds(40))
    }

    @Test func thePointerReachesTheMapAndTheKeysOverIt() async throws {
        let (app, stage) = try await open(), root = try #require(stage.window.contentView), high = root.bounds.height
        func map(_ x: Double, _ y: Double) -> Bool { root.hitTest(CGPoint(x: x, y: high - y))?.isDescendant(of: app.map.view) == true }
        #expect(map(600, 400) && map(100, 200) && map(700, 700), "All between the header and the bar is the map's.")
        // The model is ready a moment before the window is drawn anew.
        try await until("the header and the bar over it") { !map(600, 30) && !map(300, 780) }
        app.press(.queue)
        try await until("the queue") { app.sideIsOpen && !map(1100, 400) }
        #expect(try await js(app, "byId('page').classList.contains('map-queue')") == true && map(600, 400))
        app.library.go(.albums("newest"))
        #expect(app.sideIsOpen, "The other pages keep their own.")
        app.press(.queue)
        app.library.go(.orbits)
        #expect(app.sideIsOpen)
    }

    @Test(.mouse) func aClickPlaysASongAndTwoOpenItsAlbum() async throws {
        let (app, stage) = try await open(), one = try await dot(app)
        // When it fails it says what the page saw.
        _ = try await js(app, "window.SAW = []; for (const kind of ['pointerdown', 'pointerup', 'pointercancel', 'pointermove', 'pointerleave']) document.addEventListener(kind, (e) => SAW.push([kind, Math.round(performance.now()), e.clientX, e.clientY, e.target.tagName]), true); true")
        try await mouse(stage, .leftMouseDown, one.at)
        try await mouse(stage, .leftMouseUp, one.at)
        do { try await until("the choice") { try await self.js(app, "mapOf().state.tag", as: Int.self) == one.i } } catch {
            let look = try await js(app, "JSON.stringify({saw: SAW, tag: mapOf().state.tag, glides: mapOf().frame.gliding, dot: [mapOf().frame.px[\(one.i)], mapOf().frame.py[\(one.i)]]})", as: String.self)
            throw Because(why: "\(error): wanted \(one.i) at \(one.at), \(look ?? ""), \(app.map.record)")
        }
        #expect(app.player.song == nil, "It waits a moment for a second click.")
        try await until("the song") { app.player.song?.id == one.id }
        #expect(app.player.lineup.songs.first?.id == one.id && app.mapIsOn)
        // It drifts while the music plays, and stands still with it.
        try await until("the drift") { try await self.js(app, "mapOf().state.motion") == true }
        app.player.press("play")
        try await until("the rest") { try await self.js(app, "mapOf().state.motion") == false }

        try await Task.sleep(for: .milliseconds(1500))
        let other = try await dot(app, not: one.i)
        for clicks in [1, 2] {
            try await mouse(stage, .leftMouseDown, other.at, clicks: clicks)
            try await mouse(stage, .leftMouseUp, other.at, clicks: clicks)
        }
        do { try await until("the album") { app.library.here?.place == .album(other.album) } } catch {
            let look = try await js(app, "JSON.stringify({now: Math.round(performance.now()), saw: SAW.slice(-12), tag: mapOf().state.tag, dot: [mapOf().frame.px[\(other.i)], mapOf().frame.py[\(other.i)]]})", as: String.self)
            throw Because(why: "\(error): wanted \(other.i) at \(other.at), \(look ?? ""), plays \(app.player.song?.id ?? "nothing"), wanted \(other.id), at \(String(describing: app.library.here?.place))")
        }
        #expect(app.player.song?.id == one.id && !app.mapIsOn)
        try await until("the map to rest") { try await self.js(app, "mapOf().visible") == false }
        // Back is the same map, with the song still chosen.
        app.back()
        try await until("the map again") { try await self.js(app, "mapOf().visible && mapOf().state.tag === \(other.i)") == true }
    }

    @Test(.mouse) func aSongIsCarriedToTheBar() async throws {
        let (app, stage) = try await open(), one = try await dot(app)
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        try await mouse(stage, .leftMouseDown, one.at)
        try await until("the hold") { try await self.js(app, "mapOf().frame.hand.held", as: Int.self) == one.i }
        for step in 1...8 {
            try await mouse(stage, .leftMouseDragged, CGPoint(x: one.at.x, y: one.at.y + (790 - one.at.y) * Double(step) / 8))
            try await Task.sleep(for: .milliseconds(16))
        }
        try await mouse(stage, .leftMouseUp, CGPoint(x: one.at.x, y: 790))
        try await until("the song in the queue") { app.player.lineup.songs.contains { $0.id == one.id } }
        try await until("the note") { try await self.js(app, "byId('library-said').textContent === '1 song added to the queue.' && byId('library-said').classList.contains('is-note')") == true }
        #expect(app.player.song?.id == "s-1")
    }

    @Test func itsKeysAndTheMapAlone() async throws {
        let (app, stage) = try await open()
        defer { stage.settle() }
        func click(_ name: String) async throws { _ = try await js(app, "document.querySelector('[data-does=\"\(name)\"]').click(); true") }
        app.map.press("g")
        try await until("the genres") { try await self.js(app, "mapOf().state.mode === 'genres'") == true }
        app.map.press("y")
        try await until("the years") { try await self.js(app, "mapOf().state.mode === 'rings' && mapOf().state.ordered") == true }
        app.map.press("h")
        try await until("the map alone") { app.isBare }
        #expect(!app.map.rowIsPointed)
        app.map.press("Escape")
        try await until("the rest back") { !app.isBare }
        app.map.press("h")
        try await until("the map alone") { app.isBare }
        app.library.go(.albums("newest"))
        #expect(!app.isBare, "Leaving the map brings the rest back.")
        // A search needs the header: that comes back first, and then has the keyboard.
        app.library.go(.orbits)
        app.map.press(.alone)
        try await until("the map alone") { app.isBare }
        let searches = app.searches
        #expect(app.shortcut(.search) && app.searches == searches)
        try await until("the field") { app.searches == searches + 1 }
        #expect(!app.isBare)
        try await until("the map to go") { !app.map.isAlone }
        app.library.go(.orbits)
        try await until("the map") { try await self.js(app, "mapOf().visible && !byId('page').classList.contains('map-only')") == true }
        try await click("Daily mix")
        try await until("the mix") { app.library.here?.place == .mix }
        app.back()
        #expect(app.mapIsOn)
        app.openNow()
        #expect(!app.mapIsOn)
        try await until("the map to rest under Now playing") { try await self.js(app, "mapOf().visible") == false }
        app.closeNow()
        try await until("the map again") { try await self.js(app, "mapOf().visible") == true }
    }

    @Test func theKeyboardIsTheMapsWhileItHasIt() async throws {
        let (app, stage) = try await open()
        func key(_ code: UInt16, _ letters: String, _ flags: NSEvent.ModifierFlags = []) -> Bool {
            KeyWatch.took(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: stage.window.windowNumber, context: nil, characters: letters, charactersIgnoringModifiers: letters, isARepeat: false, keyCode: code)!, app)
        }
        // Something else has it: the letters reach the map all the same.
        stage.window.makeFirstResponder(nil)
        #expect(!app.map.hasKeyboard && key(5, "g"))
        try await until("the genres") { try await self.js(app, "mapOf().state.mode === 'genres'") == true }
        #expect(key(4, "h"))
        try await until("the map alone") { app.isBare }
        // Now the map has it, and gets its keys itself: arrows, letters, Esc. Space and what goes with Command stay the app's.
        try await until("the keyboard") { app.map.hasKeyboard }
        #expect(!key(123, "") && !key(123, "", .shift) && !key(115, "") && !key(36, "\r") && !key(15, "r") && !key(53, "\u{1b}"))
        #expect(key(49, " ") && key(124, "", .command))
        stage.window.makeFirstResponder(nil)
        #expect(key(53, "\u{1b}"))
        try await until("the rest back") { !app.isBare }
    }

    @Test func itsOpeningBringsTheHeaderAndTheBarInOnceAStart() async throws {
        let (app, stage) = try await open(opens: true)
        defer { stage.settle() }
        #expect(app.mapIsOn && app.map.chrome < 0.1 && !app.sideIsOpen)
        try await until("the opening") { try await self.js(app, "typeof mapOf === 'function' && Boolean(mapOf()?.opens)") == true }
        var seen: [Double] = []
        try await until("its end", within: 25) {
            if seen.last != app.map.chrome { seen.append(app.map.chrome) }
            return try await self.js(app, self.drawn) == true && app.map.chrome == 1
        }
        #expect(seen.count > 4 && seen == seen.sorted(), "They come in little by little: \(seen.prefix(8))")
        app.library.go(.library)
        app.library.go(.orbits)
        try await until("the map") { try await self.js(app, "mapOf().visible") == true }
        #expect(try await js(app, "Boolean(mapOf().opens)") == false && app.map.chrome == 1)
    }

    @Test func withoutALineItOpensFromWhatIsKept() async throws {
        let (first, stage) = try await open()
        defer { stage.settle() }
        #expect(try await js(first, "here.saved") == false)
        let app = AppModel(engine: bench.engine)
        app.map.view.drawsCovered()
        let other = Stage(app)
        await app.start()
        server.stop()
        app.library.go(.orbits)
        try await until("the kept map") { try await self.js(app, self.drawn.replacingOccurrences(of: "!mapOf().opens && mapOf().frame.intro === 1", with: "true")) == true }
        #expect(try await js(app, "mapOf().frame.model.songs.length > 200 && byId('library-said').textContent === ''") == true)
        other.settle()
    }
}
