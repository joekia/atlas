import AppKit
import QuartzCore
import SwiftUI
import Testing
@testable import AtlasKit

/// A window that is drawn into a picture. It stands behind the wallpaper, where nobody sees it.
@MainActor
final class Stage {
    let window: NSWindow

    convenience init(_ app: AppModel, size: CGSize = CGSize(width: 1280, height: 828), buttons: Bool = false, front: Bool = false) {
        let view = NSHostingView(rootView: RootView(app: app))
        view.sizingOptions = []
        self.init(view, size: size, buttons: buttons, front: front)
    }

    /// Says that it is the window in front, and never is. In one that is not, macOS may first ask the map's page whether it wants
    /// the press.
    private final class Front: NSWindow { override var isKeyWindow: Bool { true } }

    /// With `buttons` it has the Mac's own three, as the app's window has.
    init(_ view: NSView, size: CGSize = CGSize(width: 1280, height: 828), buttons: Bool = false, front: Bool = false) {
        NSApplication.shared.setActivationPolicy(.prohibited)
        window = (front ? Front.self : NSWindow.self).init(contentRect: CGRect(origin: .zero, size: size), styleMask: buttons ? [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView] : .borderless, backing: .buffered, defer: false)
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.isReleasedWhenClosed = false
        view.wantsLayer = true
        window.contentView = view
        window.level = NSWindow.Level(Int(CGWindowLevelForKey(.desktopWindow)) - 1)
        window.ignoresMouseEvents = true
        window.collectionBehavior = [.ignoresCycle, .stationary]
        window.orderBack(nil)
        settle()
    }

    isolated deinit { window.close() }

    func settle() {
        window.contentView?.needsLayout = true
        window.contentView?.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
        CATransaction.flush()
    }

    /// What the system makes of the window: masks, softness, and what moves, as it would stand on the screen. The call is no
    /// longer in the headers, but a program may still ask for its own windows with it, and needs no leave to do so.
    func picture() throws -> CGImage {
        settle()
        typealias Take = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
        let take = unsafeBitCast(try #require(dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage")), to: Take.self)
        // Only this window, without its shadow, at the screen's full size.
        let picture = try #require(take(.null, 1 << 3, UInt32(window.windowNumber), 1 << 0 | 1 << 3)?.takeRetainedValue())
        let pen = try #require(CGContext(data: nil, width: 64, height: 64, bitsPerComponent: 8, bytesPerRow: 64, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue))
        pen.draw(picture, in: CGRect(x: 0, y: 0, width: 64, height: 64))
        let dots = UnsafeBufferPointer(start: pen.data!.assumingMemoryBound(to: UInt8.self), count: 64 * 64)
        #expect(Set(dots).count > 4, "nothing is drawn")
        return picture
    }

    /// Kept in `swift/build/pictures`, to be looked at.
    func keep(_ name: String) throws {
        let folder = URL(filePath: #filePath).deletingLastPathComponent().appending(path: "../../../build/pictures").standardized
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        // The new look's lie beside today's (`Bench`).
        let file = CGImageDestinationCreateWithURL(folder.appending(path: "\(Bench.isNewLook ? "new-" : "")\(name).png") as CFURL, "public.png" as CFString, 1, nil)!
        CGImageDestinationAddImage(file, try picture(), nil)
        #expect(CGImageDestinationFinalize(file))
    }
}

/// The app beside today's pages: the same moment of both is kept, to be laid side by side.
@MainActor private struct Pair {
    let app: AppModel, stage: Stage, today: Today, beside: Stage
    var waits = 1200.0

    func keep(_ name: String, _ after: Double? = nil) async throws {
        try await Task.sleep(for: .milliseconds(after ?? waits))
        try stage.keep(name)
        try beside.keep("\(name)-today")
    }
    func open(_ name: String, _ place: Place, _ there: String) async throws {
        app.library.go(place)
        try await today.does("go(\(there))")
        try await until(name) { app.library.here?.place == place && app.library.here?.isDrawn == true }
        #expect(!app.library.said.wrong, "\(name): \(app.library.said.words)")
        try await keep(name)
    }
    func down(_ name: String, _ far: Double) async throws {
        app.library.here?.scroll.scrollTo(y: far)
        try await today.does("scroller().scrollTop = \(far)")
        try await keep(name)
    }
}

@MainActor @Suite(.serialized)
struct PictureTests {
    let server = try! Server()
    let bench = Bench()

    @Test func thePlayerAndNowPlaying() async throws {
        let app = AppModel(engine: bench.engine)
        app.isDressed = true
        let stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        /// The same moment in both, to be laid side by side.
        func keep(_ name: String) throws {
            try stage.keep(name)
            try beside.keep("\(name)-today")
        }
        await app.start()
        try await until("the sign-in") { if case .signIn = app.stage { true } else { false } }
        try await Task.sleep(for: .milliseconds(100))
        try stage.keep("sign-in")
        #expect(await app.signIn(address: server.address, user: "wrong", password: "x") != nil)
        #expect(await app.signIn(address: server.address, user: "joey", password: "sesame-7") == nil)
        let songs = try await bench.songs(["s-1", "s-5", "s-3", "s-2"])
        #expect(await app.player.play(songs, at: 0))
        try await until("the sound") { app.player.shown.moves }
        app.player.jump(to: 21)
        try await until("the jump") { app.player.at > 22 }
        try await Task.sleep(for: .milliseconds(600))
        try await today.open()
        try await Task.sleep(for: .milliseconds(1500))
        try keep("bar")
        app.openNow()
        try await today.does("byId('open-now').click()")
        try await until("the words") { app.lyrics.words != nil }
        try await Task.sleep(for: .milliseconds(1800))
        try keep("now")
        app.press(.lyrics)
        try await today.does("byId('toggle-words').click()")
        try await Task.sleep(for: .milliseconds(600))
        try keep("now-alone")
        // The three dots, and the credits by them. Their key has left the bar while this page is open.
        app.openNowMenu()
        try await Task.sleep(for: .milliseconds(600))
        try stage.keep("now-menu")
        #expect(!app.sides.contains(.credits))
        app.menu.close()
        app.pressCredits()
        try await Task.sleep(for: .milliseconds(1500))
        try stage.keep("now-credits")
        app.pressCredits()
        app.press(.lyrics)
        #expect(!app.creditsAreShown)
        app.turnLook()
        try await today.does("byId('now-look').click()")
        try await Task.sleep(for: .milliseconds(600))
        try keep("now-plain")
        app.player.press("next")
        try await until("the next song") { app.lyrics.song == "s-5" && app.lyrics.words != nil && app.player.shown.moves }
        app.player.jump(to: 12)
        try await Task.sleep(for: .milliseconds(1800))
        try keep("now-japanese")
        app.player.press("play")
    }
    /// The library's pages, each beside today's.
    @Test func theLibrary() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.library.shows = Shows.atFirst
        app.library.showsPhotos = true
        app.buttonsTake = 0
        await app.start()
        let song = try await bench.song("s-1")
        #expect(await app.player.play([song], at: 0))
        app.player.press("play")
        try await today.open()
        func keep(_ name: String, _ place: Place, _ there: String) async throws {
            app.library.go(place)
            try await today.does("go(\(there))")
            try await until(name) { app.library.here?.place == place && app.library.here?.isDrawn == true }
            try await Task.sleep(for: .milliseconds(1500))
            #expect(!app.library.said.wrong, "\(name): \(app.library.said.words)")
            try stage.keep(name)
            try beside.keep("\(name)-today")
        }
        try await keep("library", .library, "{ kind: 'library' }")
        try await keep("albums", .albums("newest"), "{ kind: 'albums', order: 'newest' }")
        try await keep("songs", .songs("title"), "{ kind: 'songs', order: 'title' }")
        try await keep("artists", .artists, "{ kind: 'artists' }")
        try await keep("album", .album("al-1"), "{ kind: 'album', id: 'al-1' }")
        try await keep("search", .search("harbour"), "{ kind: 'search', words: 'harbour' }")
        try await keep("search-lines", .search("the water"), "{ kind: 'search', words: 'the water' }")
        try await keep("search-english", .search("the rain"), "{ kind: 'search', words: 'the rain' }")
        try await keep("search-english-alone", .search("the rain falls"), "{ kind: 'search', words: 'the rain falls' }")
        for (name, id) in [("artist", "ar-10"), ("artist-film", "ar-13"), ("artist-photo", "ar-15"), ("artist-wide", "ar-17"), ("artist-foreign", "ar-1")] { try await keep(name, .artist(id), "{ kind: 'artist', id: '\(id)' }") }
        // What stands between them comes with screens of its own.
        try await today.does("const box = document.createElement('style'); box.textContent = '.vibe-band, .chain-band { display: none !important; }'; document.head.append(box)")
        try await keep("explore", .explore, "{ kind: 'explore' }")
        try await keep("mix", .mix, "{ kind: 'mix' }")
        try await keep("favorites", .favorites, "{ kind: 'favorites' }")
        // The menu for the look, over the page of the last artist but two.
        try await keep("artist-look", .artist("ar-13"), "{ kind: 'artist', id: 'ar-13' }")
        app.picks.open(try #require(app.library.here))
        try await today.does("[...document.querySelectorAll('.artist-keys button')].at(-1).click()")
        try await Task.sleep(for: .milliseconds(900))
        try stage.keep("artist-look")
        try beside.keep("artist-look-today")
        try await today.does("closePicks()")
        try await keep("search-sound", .search("yoru no"), "{ kind: 'search', words: 'yoru no' }")
    }

    /// Playlists, a folder, a playlist, and the boxes that ask something.
    @Test func thePlaylists() async throws {
        #expect(try await bench.signIn(server).signed_in)
        bench.engine.report(true)
        for id in ["p-1", "p-4"] { _ = try await bench.engine.ask("playlist_pin", ["id": .text(id), "on": true]) as Json }
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.library.shows = Shows.atFirst
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        app.player.press("play")
        try await today.open()
        let pair = Pair(app: app, stage: stage, today: today, beside: beside, waits: 900)
        // The editor of smart playlists, and Talk a vibe.
        try await pair.open("smart-new", .smart(nil), "{ kind: 'smart' }")
        guard case .smart(let editor)? = app.library.here?.content else { throw Because(why: "no editor") }
        let field = { (id: String) in editor.offered.groups.flatMap(\.fields).first { $0.id == id }! }
        editor.menu = .fields
        try await today.does("document.querySelector('.smart-add > .ma-btn').click()")
        try await pair.keep("smart-fields", 600)
        editor.menu = nil
        let genre = editor.add(field("genre"))
        app.library.changed(editor)
        app.library.openOffers(genre.id, in: editor)
        try await today.does("[...document.querySelectorAll('.smart-fields .chain-name')].find((one) => one.textContent === 'Genre').click()")
        try await pair.keep("smart-offers", 1500)
        editor.menu = nil
        for name in ["Dream Pop", "Trip Hop"] { editor.take(genre.id, name, name) }
        editor.go(editor.add(field("year")).id, by: "gt")
        editor.set(editor.rules[1].id, 0, "1990")
        editor.set(editor.add(field("lastplayed")).id, 0, "6")
        editor.set(editor.add(field("bpm")).id, 0, "nine")
        app.library.changed(editor)
        try await today.does("""
        shutSmart(); document.activeElement.blur();
        const rule = (field, way, values, words) => ({ field, way, values, words: words || [] });
        const { draft, offered } = here;
        draft.rules = [rule('genre', 'is', ['Dream Pop', 'Trip Hop'], ['Dream Pop', 'Trip Hop']), rule('year', 'gt', ['1990']), rule('lastplayed', 'inthelast', ['6', 'months']), rule('bpm', 'intherange', ['nine'])];
        go({ kind: 'lists' }).then(() => go({ kind: 'smart', draft, offered, name: '', was: null }))
        """)
        try await pair.keep("smart-rules", 1800)
        app.library.here?.scroll.scrollTo(y: 520)
        try await today.does("document.querySelector('#view .vibe-body').scrollIntoView()")
        try await pair.keep("smart-songs")
        try await pair.open("smart-old", .smart("p-8"), "{ kind: 'smart', id: 'p-8' }")
        try await pair.open("vibe-new", .vibe(""), "{ kind: 'vibe', words: '' }")
        try await pair.open("vibe", .vibe("Sad, slow, like Panchiko, no rap"), "{ kind: 'vibe', words: 'Sad, slow, like Panchiko, no rap' }")
        guard case .vibe(let vibe)? = app.library.here?.content else { throw Because(why: "no vibe") }
        await app.library.turn(vibe.parts[1], in: vibe)
        vibe.pointed = 0
        try await today.does("document.querySelectorAll('.vibe-part')[1].click(); setTimeout(() => document.querySelector('.vibe-body .track').dispatchEvent(new PointerEvent('pointerover', { bubbles: true })), 600)")
        try await pair.keep("vibe-out", 1500)
        try await pair.open("explore-vibe", .explore, "{ kind: 'explore' }")
        // First without a playlist for this month.
        try await pair.open("month-none", .playlists, "{ kind: 'playlists' }")
        let played: Marked<[Song]> = try await bench.engine.ask("month_played", ["month": .text(Month.now()), "since": .number(Month.began().timeIntervalSince1970)])
        let month: Made = try await bench.engine.ask("month_make", ["month": .text(Month.now()), "songs": .list(try #require(played.page).prefix(9).map { .text($0.id) })])
        app.library.refresh(anew: true)
        try await today.does("refresh(true)")
        try await pair.keep("lists")
        app.library.here?.scroll.scrollTo(y: 480)
        try await today.does("document.querySelector('.grid').scrollIntoView()")
        try await pair.keep("lists-down")
        try await pair.open("month", .playlist(month.id), "{ kind: 'playlist', id: '\(month.id)' }")
        app.library.here?.scroll.scrollTo(y: 560)
        try await today.does("document.querySelector('.month-end').scrollIntoView()")
        try await pair.keep("month-end")
        try await pair.open("list-missing", .playlist("p-2"), "{ kind: 'playlist', id: 'p-2' }")
        try await pair.open("imports", .imports, "{ kind: 'playlists', tab: 'apple' }")
        try await pair.open("import", .imported("am1"), "{ kind: 'import', id: 'am1' }")
        try await pair.open("list-folder", .folder("f-1"), "{ kind: 'playlists', id: 'f-1' }")
        try await pair.open("list-empty", .playlist("p-9"), "{ kind: 'playlist', id: 'p-9' }")
        try await pair.open("list-rules", .playlist("p-8"), "{ kind: 'playlist', id: 'p-8' }")
        try await pair.open("list", .playlist("p-1"), "{ kind: 'playlist', id: 'p-1' }")
        guard case .list(let told)? = app.library.here?.content else { throw Because(why: "no playlist") }
        app.menu.open(at: "edit", for: "it", app.library.edits(told.card))
        try await today.does("document.querySelector('.release-actions [data-sign=edit]').click()")
        try await pair.keep("list-menu", 500)
        app.menu.close()
        try await today.does("closeEdit()")
        func ask(_ name: String, _ mine: @escaping () async -> Void, _ theirs: String) async throws {
            let asked = Task { await mine() }
            try await today.does(theirs)
            try await until(name) { app.library.asks.now != nil }
            try await pair.keep(name, 600)
            app.library.asks.answer(nil)
            try await today.does("answerWith(null)")
            await asked.value
        }
        try await ask("ask-name", { _ = await app.library.asks.name("Rename the playlist", "Night drive", words: "Rename") }, "askName('Rename the playlist', 'Night drive', 'Rename')")
        try await ask("ask-sure", { await app.library.delete(told) }, "document.querySelector('.release-actions .is-danger').click()")
        try await ask("ask-songs", { await app.library.add(told.tracks) }, "addToPlaylist([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14].map((id) => ({ id: 's-' + id })))")
        try await ask("ask-folder", {
            let got: Marked<ListsPage>? = try? await bench.engine.ask("playlists", ["audiomuse": true, "have": nil])
            _ = await app.library.asks.ask(.folder(title: "Move Night drive to", got?.page?.folders ?? []))
        }, "tauri.core.invoke('playlists', { audiomuse: true, have: null }).then((got) => askFolder('Move Night drive to', got.page.folders, null))")
    }

    /// A playlist and a song in the hand, the folders at the foot, and the cog.
    @Test func whatIsPickedUp() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        app.library.go(.playlists)
        try await until("the playlists") { if case .lists? = app.library.here?.content { true } else { false } }
        guard case .lists(let told)? = app.library.here?.content else { return }
        try await Task.sleep(for: .milliseconds(900))
        try stage.keep("72 playlists")
        let folder = try #require(told.folders.first), list = try #require(told.lists.first { $0.folder == nil })
        app.library.carry.moves(list.id, to: CGPoint(x: 700, y: 420))
        app.library.carry.moves(list.id, to: CGPoint(x: 640, y: 430))
        try await Task.sleep(for: .milliseconds(400))
        try stage.keep("72 picked up")
        app.library.carry.cancel()
        _ = app.library.carry.ends()
        // With every folder out of sight.
        app.library.carry.spots = [:]
        app.library.carry.moves(list.id, to: CGPoint(x: 640, y: 430))
        try await Task.sleep(for: .milliseconds(400))
        let foot = try #require(app.library.carry.offers[folder.id])
        app.library.carry.moves(list.id, to: CGPoint(x: foot.midX, y: foot.midY))
        #expect(app.library.carry.over == folder.id)
        try await Task.sleep(for: .milliseconds(200))
        try stage.keep("72 the foot")
        app.library.carry.cancel()
        _ = app.library.carry.ends()
        app.library.go(.playlist(list.id))
        try await until("the playlist") { app.library.pulls != nil && app.library.here?.place == .playlist(list.id) }
        try await Task.sleep(for: .milliseconds(700))
        app.library.pulls?.pulls(1, to: 520, x: 60)
        try await Task.sleep(for: .milliseconds(300))
        try stage.keep("72 a song")
        app.library.pulls?.cancel()
        app.library.pulls?.ends()
    }

    @Test func thePeople() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.isDressed = true
        app.library.shows = Shows.atFirst
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        app.player.press("play")
        try await today.open()
        let pair = Pair(app: app, stage: stage, today: today, beside: beside)
        app.press(.credits)
        try await today.does("byId('toggle-people').click()")
        try await pair.open("person", .person("kit"), "{ kind: 'person', id: 'kit' }")
        try await pair.open("person-plain", .person("jo"), "{ kind: 'person', id: 'jo' }")
        try await pair.open("person-artist", .person("mb-hoshi-trio"), "{ kind: 'person', id: 'mb-hoshi-trio' }")
        app.library.here?.scroll.scrollTo(edge: .bottom)
        try await today.does("scroller().scrollTop = 99999")
        try await pair.keep("person-end")
        try await pair.open("chain", .chain("ar-2 ar-13"), "{ kind: 'chain', id: 'ar-2 ar-13' }")
        guard case .chain(let chain)? = app.library.here?.content else { throw Because(why: "no chain") }
        app.library.openEnds(.to, of: chain)
        try await today.does("document.querySelector('.chain-end.is-to .chain-pick').click()")
        try await pair.keep("chain-pick")
        chain.shut()
        try await today.does("shutEnds()")
        app.library.here?.scroll.scrollTo(edge: .bottom)
        try await today.does("scroller().scrollTop = 99999")
        try await pair.keep("chain-steps")
        try await pair.open("chain-none", .chain("ar-1 ar-25"), "{ kind: 'chain', id: 'ar-1 ar-25' }")
        try await pair.open("explore-chain-top", .explore, "{ kind: 'explore' }")
        app.library.here?.scroll.scrollTo(y: 300)
        try await today.does("scroller().scrollTop = 300")
        try await pair.keep("explore-chain")
        try await pair.open("connected-top", .artist("ar-1"), "{ kind: 'artist', id: 'ar-1' }")
        app.library.here?.scroll.scrollTo(edge: .bottom)
        try await today.does("scroller().scrollTop = 99999")
        try await pair.keep("connected")
        app.openNow()
        try await today.does("byId('open-now').click()")
        try await pair.keep("people-now", 1800)
        // To somebody's page from there: Now playing makes room.
        app.library.go(.person("sam"))
        try await until("the page") { app.library.here?.place == .person("sam") && app.library.here?.isDrawn == true }
        #expect(!app.nowIsOpen)
    }

    /// You and this song, and everything that was listened to.
    @Test func thePast() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.isDressed = true
        app.library.shows = Shows.atFirst
        await app.start()
        let songs = try await bench.songs(["s-1", "s-5", "s-6"])
        #expect(await app.player.play(songs, at: 0))
        try await today.open()
        let pair = Pair(app: app, stage: stage, today: today, beside: beside)
        app.library.go(.library)
        try await today.does("go({ kind: 'library' })")
        app.press(.yours)
        try await today.does("byId('toggle-yours').click()")
        try await until("the numbers") { app.yours.shown.past != nil }
        try await pair.keep("yours", 1800)
        #expect(await app.player.ask("queue_jump", ["at": 1]))
        try await until("the answer") { app.yours.shown.song?.id == "s-5" && app.yours.shown.past != nil }
        try await pair.keep("yours-never", 1800)
        app.openNow()
        try await today.does("byId('open-now').click()")
        #expect(await app.player.ask("queue_jump", ["at": 2]))
        try await until("the next") { app.yours.shown.song?.id == "s-6" && app.yours.shown.past != nil }
        try await pair.keep("yours-now", 1800)
    }

    @Test func theHistory() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.library.shows = Shows.atFirst
        UserDefaults.standard.removeObject(forKey: "past-view")
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        try await today.open()
        let pair = Pair(app: app, stage: stage, today: today, beside: beside)
        func open(_ name: String, _ words: String) async throws {
            app.library.go(.history(words))
            try await today.does("go({ kind: 'history', words: '\(words)' })")
            try await until(name) { app.library.here?.place == .history(words) && app.library.here?.isDrawn == true }
            try await pair.keep(name, 1600)
        }
        try await open("history", "")
        try await pair.down("history-2", 1500)
        try await pair.down("history-3", 2300)
        try await pair.down("history-4", 3680)
        UserDefaults.standard.set("days", forKey: "past-view")
        try await today.does("document.querySelectorAll('.past-view')[1].click()")
        try await pair.down("history-days", 520)
        UserDefaults.standard.removeObject(forKey: "past-view")
        try await today.does("pastView = ''")
        try await open("history-asked", "mira last year at night")
        try await open("history-none", "nothing like this")
    }

    @Test func theInbox() async throws {
        for key in ["inbox-tab", "wish-seen"] { UserDefaults.standard.removeObject(forKey: key) }
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        try await today.open()
        let pair = Pair(app: app, stage: stage, today: today, beside: beside)
        for tab in ["waiting", "arrived", "wanted", "releases"] {
            app.library.openInbox(.init(rawValue: tab)!)
            try await today.does("go({ kind: 'inbox', tab: '\(tab)' })")
            try await until(tab) { app.library.trayPage?.tab.rawValue == tab && app.library.here?.isDrawn == true }
            try await pair.keep("inbox-\(tab)", 2500)
            try await pair.down("inbox-\(tab)-2", 600)
        }
    }

    @Test func theMap() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        app.player.press("play")
        try await today.open()
        app.map.view.drawsCovered()
        app.library.go(.orbits)
        try await today.does("sessionStorage.setItem('map-opened', '1'); go({ kind: 'orbits' })")
        try await Task.sleep(for: .seconds(4))
        _ = app.map.press("")
        try await Task.sleep(for: .seconds(1.5))
        try stage.keep("map")
        try beside.keep("map-today")
        app.press(.queue)
        try await today.does("byId('toggle-queue').click()")
        try await Task.sleep(for: .seconds(1.5))
        try stage.keep("map-queue")
        try beside.keep("map-queue-today")
        app.press(.queue)
        try await today.does("byId('toggle-queue').click()")
        for script in ["mapOf().shapes.g()", "mapOnly(true)"] { _ = try await app.map.view.evaluateJavaScript("\(script); null") }
        try await today.does("document.querySelector('atlas-orbits').shapes.g(); mapOnly(true)")
        try await Task.sleep(for: .seconds(6))
        try stage.keep("map-bare")
        try beside.keep("map-bare-today")
    }

    /// Covers that move: each is at a picture of its own, but in the same place as today's.
    @Test func whatMoves() async throws {
        MovingFilm.movesCovered = true
        let server = try Server(moves: "al-1 al-2 al-3 al-12 al-14")
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1", "s-3"]), at: 0))
        try await today.open()
        for (name, does, script) in [("moves-grid", { app.library.go(.albums("newest")) }, "go({ kind: 'albums', order: 'newest' })"), ("moves-album", { app.library.go(.album("al-1")) }, "go({ kind: 'album', id: 'al-1' })"), ("moves-now", { app.openNow() }, "openNow()")] as [(String, () -> Void, String)] {
            does()
            try await today.does(script)
            try await Task.sleep(for: .seconds(4))
            try stage.keep(name)
            try beside.keep("\(name)-today")
        }
    }

    /// Music videos. In today's page here a video does not play, so what it shows is the still, and that it is loading.
    @Test func theVideos() async throws {
        WatchFilm.isSilent = true
        let server = try Server(videos: "s-1:narrow s-2 s-3:bare s-5:gone")
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.isDressed = true
        await app.start()
        let songs = try await bench.songs(["s-1", "s-2", "s-3", "s-5"])
        #expect(await app.player.play(songs, at: 0))
        try await today.open()
        func keep(_ name: String) throws {
            try stage.keep(name)
            try beside.keep("\(name)-today")
        }
        try await until("who has one") { !app.watch.songs.isEmpty }
        app.openNow()
        try await today.does("openNow()")
        try await Task.sleep(for: .seconds(3))
        try keep("video-key")
        app.watch.times.rests = 60
        await app.watch.open(songs[0], from: "now")
        try await today.does("openWatch(queue.songs[0], { from: byId('now-album') }); setInterval(wakeWatch, 500)")
        try await until("the video") { app.watch.film.isLit && app.watch.film.at > 2.6 }
        app.watch.toggle()
        try await Task.sleep(for: .seconds(1))
        try keep("video")
        app.watch.notThisVideo()
        try await today.does("notThisVideo()")
        try await Task.sleep(for: .seconds(1))
        try keep("video-says")
        await app.watch.close()
        try await today.does("closeWatch()")
        let artist = try #require(songs[0].artist_id)
        app.closeNow()
        app.library.go(.artist(artist))
        try await today.does("closeNow(); go({ kind: 'artist', id: '\(artist)' })")
        try await until("the row") { app.library.here?.clips.isEmpty == false }
        try await Task.sleep(for: .seconds(2))
        try keep("video-artist")
        app.library.here?.scroll.scrollTo(y: 520)
        try await today.does("scroller().scrollTop = 520")
        try await Task.sleep(for: .seconds(2))
        try keep("video-row")
        let row = app.library.here!.clips
        await app.watch.open(row[1].song, from: row[1].spot, video: row[1].video, row: row, at: 1)
        try await today.does("document.querySelectorAll('.clip')[1].click()")
        try await Task.sleep(for: .seconds(2))
        try keep("video-of-row")
        await app.watch.close()
    }

    /// Now playing in the artist's own letters, and with their logo.
    @Test func nowInTheirLetters() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        (app.isDressed, app.withLogo) = (true, false)
        await app.start()
        _ = try await bench.engine.ask("artist_pick", ["id": "ar-13", "pick": ["font": ["face": "Didot"]]], as: Json.self)
        let song = try await bench.song("s-14-3")
        #expect(await app.player.play([song], at: 0))
        try await today.open()
        app.openNow()
        try await today.does("openNow()")
        try await until("their letters") { app.singer?.dressed.face.isPicked == true }
        try await Task.sleep(for: .seconds(3))
        try stage.keep("now-font")
        try beside.keep("now-font-today")
        app.withLogo = true
        try await today.does("setNowLogo(true)")
        try await Task.sleep(for: .seconds(2))
        try stage.keep("now-logo")
        try beside.keep("now-logo-today")
        app.withLogo = false
        // Without the pick it has the app's own letters again, once it is opened anew.
        _ = try await bench.engine.ask("artist_pick", ["id": "ar-13", "pick": [:]], as: Json.self)
        app.closeNow()
        app.openNow()
        try await until("the app's own") { app.singer?.dressed.face.isPicked == false }
        stage.settle()
    }

    /// Across the room, in the window as it is. Today's does the same without a window of its own to change.
    @Test func acrossTheRoom() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.screen.window = nil
        app.room.times.asks = 3600
        await app.start()
        let songs = try await bench.songs(["s-1", "s-5", "s-4", "s-14-3", "s-14-0"])
        #expect(await app.player.play(songs, at: 0))
        try await today.open()
        app.openRoom()
        try await today.does("askRoom = () => {}; wantRoom(true, true)")
        for (at, name) in ["words", "japanese", "none", "logo", "logo-2"].enumerated() {
            if at > 0 { app.player.press("next") }
            try await until("the song") { app.room.isLit && app.room.scene?.song.id == songs[at].id }
            if at < 2 { app.player.jump(to: 22) }
            // Both the same way round, and where the drift begins.
            if app.room.isTurned != (at % 2 == 1) { app.room.turnRound() }
            try await Task.sleep(for: .seconds(4))
            try await today.does("roomTurned(\(at % 2 == 1)); byId('room-stage').style.animation = 'none'")
            stage.window.contentView.map(stopDrift)
            try await Task.sleep(for: .milliseconds(300))
            try stage.keep("room-\(name)")
            try beside.keep("room-\(name)-today")
        }
        stage.settle()
    }

    /// The Settings, their Log and Roadmap, the tabs in their three looks, and the screen after an update.
    @Test func theSettings() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.buttonsTake = 0
        app.news.keeps = { _ in }
        (app.tabLook, app.tabsLeave) = (.both, true)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        app.player.press("play")
        app.library.go(.explore)
        try await today.open()
        let pair = Pair(app: app, stage: stage, today: today, beside: beside, waits: 1100)
        app.openSettings()
        try await today.does("byId('go-settings').click()")
        try await until("the sound") { !app.settings.sound.said.isEmpty }
        try await pair.keep("settings")
        app.settings.openDrops(true)
        try await today.does("openDrops(true)")
        try await pair.keep("settings-changelog")
        app.settings.openDrops(false)
        try await today.does("openDrops(false)")
        for (at, far) in [560, 1180, 1800].enumerated() {
            app.settings.scroll.scrollTo(y: Double(far))
            try await today.does("byId('settings').scrollTop = \(far)")
            try await pair.keep("settings-\(at + 1)")
        }
        app.settings.type("mix")
        try await today.does("byId('settings-search').value = 'mix'; byId('settings-search').dispatchEvent(new Event('input', { bubbles: true }))")
        try await pair.keep("settings-search")
        app.settings.type("")
        app.settings.turn(to: .log)
        try await today.does("[...document.querySelectorAll('#settings-tabs button')].find((key) => key.textContent === 'Log').click()")
        try await pair.keep("settings-log")
        app.settings.turn(to: .roadmap)
        try await today.does("[...document.querySelectorAll('#settings-tabs button')].find((key) => key.textContent === 'Roadmap').click()")
        try await pair.keep("roadmap")
        for (at, far) in [900, 1700, 2600].enumerated() {
            app.settings.scroll.scrollTo(y: Double(far))
            try await today.does("byId('settings').scrollTop = \(far)")
            try await pair.keep("roadmap-\(at + 1)")
        }
        app.settings.shut()
        try await today.does("byId('go-settings').click()")
        try await today.does("go({ kind: 'explore' })")
        for look in [TabLook.icons, .names, .both] {
            app.tabLook = look
            app.settings.shut()
            try await today.does("setTabLook('\(look.rawValue)')")
            try await pair.keep("tabs-\(look.rawValue)")
        }
        app.news.open(release: 1)
        try await today.does("openNews(NEWS)")
        try await until("the release") { app.news.isOpen }
        try await Task.sleep(for: .seconds(2))
        try await pair.keep("news")
        app.news.shut()
        stage.settle()
    }

    /// The queue goes and comes, on pages that are not drawn whole. The cards are on their way in between, and the page's
    /// top stays where it is all the while.
    @Test func theCardsGlideAndTheTopStays() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        // How far down the page's first letters are, and how far right the bright things of a row of cards go.
        func look() throws -> (top: Int, right: Int) {
            let picture = try stage.picture(), wide = picture.width, high = picture.height
            let pen = try #require(CGContext(data: nil, width: wide, height: high, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue))
            pen.draw(picture, in: CGRect(x: 0, y: 0, width: wide, height: high))
            let dots = UnsafeBufferPointer(start: pen.data!.assumingMemoryBound(to: UInt8.self), count: wide * high)
            let from = high * 160 / 1656
            let top = (from..<high).first { y in (82..<300).contains { dots[y * wide + $0] > 120 } } ?? 0
            let right = (0..<wide).last { dots[(high * 400 / 1656) * wide + $0] > 60 } ?? 0
            return (top, right)
        }
        for (name, place) in [("library", Place.library), ("albums", .albums("newest")), ("songs", .songs("title")), ("artists", .artists)] {
            app.library.go(place)
            try await until("the page") { app.library.here?.isDrawn == true && app.library.here?.place == place }
            try await Task.sleep(for: .milliseconds(1000))
            for way in ["goes", "comes"] {
                let before = try look()
                app.press(.queue)
                var tops: [Int] = [], rights: Set<Int> = []
                let began = Date.now
                while Date.now.timeIntervalSince(began) < 0.6 {
                    let now = try look()
                    tops.append(now.top)
                    rights.insert(now.right)
                    try await Task.sleep(for: .milliseconds(10))
                }
                #expect(tops.allSatisfy { $0 == before.top }, "\(name), the queue \(way): the top was at \(before.top) and went to \(tops)")
                if place == .library { #expect(rights.count > 2, "The cards were at their end at once: \(rights)") }
                try await Task.sleep(for: .milliseconds(200))
            }
        }
        stage.settle()
    }

    /// With no line the side place says so under the queue.
    @Test func withNoLine() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        await app.start()
        let song = try await bench.song("s-1")
        #expect(await app.player.play([song], at: 0))
        app.player.press("play")
        app.library.go(.library)
        try await until("the page") { app.library.here?.isDrawn == true }
        try await today.open()
        try await today.does("byId('go-library').click()")
        try await Task.sleep(for: .milliseconds(1500))
        server.stop()
        try await until("the line to be gone", within: 30) { !app.library.line.up }
        let why = String(decoding: try JSONEncoder().encode(app.library.line.why ?? ""), as: UTF8.self)
        try await today.does("drawLine({ up: false, seconds: \(app.library.line.seconds ?? 0), why: \(why) })")
        try await Task.sleep(for: .milliseconds(800))
        try stage.keep("noline")
        try beside.keep("noline-today")
        stage.settle()
        beside.settle()
    }

    /// The mini player in its two forms, and with nothing on it.
    @Test func theMiniPlayer() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        app.screen.window = stage.window
        (app.mini.level, app.mini.keeps) = (stage.window.level, { _ in })
        await app.start()
        let songs = try await bench.songs(["s-1", "s-3", "s-14-3"])
        #expect(await app.player.play(songs, at: 0))
        try await until("the sound") { app.player.shown.moves }
        app.player.jump(to: 71)
        try await Task.sleep(for: .milliseconds(500))
        app.player.press("play")
        try await today.open()
        app.toggleMini()
        for (shape, name) in [(MiniPlace.Shape.strip, "strip"), (.cover, "cover")] {
            if app.mini.place.shape != shape {
                app.mini.turn(calm: true)
                try await until("the form") { !app.mini.isTurning && app.mini.place.shape == shape }
            }
            let small = Stage(MiniHost(rootView: MiniView(app: app)), size: shape.size), other = Today(bench.engine)
            other.view.setFrameSize(shape.size)
            let there = Stage(other.view, size: shape.size)
            try await other.openMini(told: today)
            for (at, song) in songs.enumerated() {
                if app.player.song?.id != song.id {
                    #expect(await app.player.play(songs, at: at))
                    app.player.press("play")
                    try await until("the song") { app.player.song?.id == song.id && !app.player.shown.goes }
                    try await Task.sleep(for: .milliseconds(500))
                    try await other.tellMini(today)
                }
                try await Task.sleep(for: .milliseconds(1200))
                try small.keep("mini-\(name)-\(at)")
                try there.keep("mini-\(name)-\(at)-today")
            }
            #expect(await app.player.play(songs, at: 0))
            app.player.press("play")
            try await until("the first song") { app.player.song?.id == "s-1" && !app.player.shown.goes }
            small.settle()
        }
        app.mini.close()
        stage.settle()
        beside.settle()
    }

    private func stopDrift(_ view: NSView) {
        view.layer?.removeAnimation(forKey: "drifts")
        view.subviews.forEach(stopDrift)
    }

    @Test func theFixes() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        try await today.open()
        app.library.openInbox(.fixes)
        try await today.does("go({ kind: 'inbox', tab: 'fixes' })")
        try await until("the fixes") { app.library.trayPage?.ill.told != nil }
        for (at, far) in [0, 330, 940, 1500, 2100, 2650, 3300].enumerated() {
            app.library.here?.scroll.scrollTo(y: Double(far))
            try await today.does("scroller().scrollTop = \(far)")
            try await Task.sleep(for: .milliseconds(1300))
            try stage.keep("fixes-\(at)")
            try beside.keep("fixes-\(at)-today")
        }
    }

    /// What was played on today's date in other years, on Explore, and its picture on the screen after the update.
    @Test func onThisDay() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), thisDay = app.library.thisDay
        await app.start()
        await app.library.showThisDay()
        #expect(thisDay.isShown)
        try await Task.sleep(for: .milliseconds(1500))
        try stage.keep("thisday")
        thisDay.unfold()
        try await Task.sleep(for: .milliseconds(700))
        await thisDay.press(.last, thisDay.years[1])
        stage.window.setContentSize(CGSize(width: 720, height: 800))
        try await Task.sleep(for: .milliseconds(1200))
        try stage.keep("thisday-narrow")
        stage.window.setContentSize(CGSize(width: 1280, height: 820))
        app.news.open(release: 2)
        try await until("the release") { app.news.isOpen }
        try await Task.sleep(for: .milliseconds(2500))
        try stage.keep("thisday-news")
    }

    /// What "Get all" of a playlist asked for: shut, open, and in a narrow window.
    @Test func theBundles() async throws {
        let server = try Server(bundles: 200)
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        app.library.openInbox(.waiting)
        try await until("the bundles") { app.library.trayPage?.tray?.bundles?.count == 2 }
        try await Task.sleep(for: .milliseconds(1500))
        try stage.keep("bundles")
        app.library.trayPage?.opened = ["pl-1", "pl-2"]
        try await Task.sleep(for: .milliseconds(1200))
        try stage.keep("bundles-open")
        stage.window.setContentSize(CGSize(width: 720, height: 800))
        try await Task.sleep(for: .milliseconds(1200))
        try stage.keep("bundles-narrow")
        // One that the album has already, and one that Doctor asks about.
        for (key, name) in [("k404", "review-here"), ("k402", "review-asks")] {
            app.library.go(.review(key))
            try await until("the folder") { if case .review(let page)? = app.library.here?.content { page.key == key } else { false } }
            try await Task.sleep(for: .milliseconds(900))
            try stage.keep(name + "-narrow")
        }
    }

    @Test func theSearchAndTheFolder() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        try await today.open()
        let pair = Pair(app: app, stage: stage, today: today, beside: beside)
        let id = "00000046-1111-4111-8111-000000000046"
        app.library.go(.soulseek(id))
        try await today.does("go({ kind: 'soulseek', id: '\(id)', words: 'mira vale high water' })")
        try await until("the search") { app.library.here?.isDrawn == true }
        if case .seek(let page)? = app.library.here?.content { page.opened.insert(page.told.lossless[1].key) }
        try await Task.sleep(for: .milliseconds(1000))
        try await today.does("document.querySelectorAll('.seek-row .tray-load-title')[1].click()")
        try await pair.keep("seek")
        for key in ["k3", "k4", "k2"] {
            app.library.go(.review(key))
            try await today.does("go({ kind: 'review', id: '\(key)' })")
            try await until(key) { app.library.here?.place == .review(key) && app.library.here?.isDrawn == true }
            try await pair.keep("review-\(key)", 1600)
            try await pair.down("review-\(key)-2", 640)
        }
        let artists: Marked<[Letter]> = try await bench.engine.ask("artists"), fathom = try #require(artists.page?.flatMap(\.artists).first { $0.name == "Fathom" })
        app.library.go(.artist(fathom.id))
        try await today.does("go({ kind: 'artist', id: '\(fathom.id)' })")
        try await until("the artist") { app.library.here?.place == .artist(fathom.id) && app.library.here?.isDrawn == true }
        try await Task.sleep(for: .seconds(1))
        try await pair.down("missing", 1500)
        try await pair.down("missing", 1600)
        try await pair.down("missing-2", 2350)
    }

    @Test func theUpdateNote() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        app.library.go(.library)
        (app.updates.keeps, app.updates.putAway, app.updates.closes) = ({ _ in }, nil, {})
        app.updates.took(.init(state: "app", newest: .init(number: 9), ready: .init(number: 9, version: "0.2.0"), running: 8, commit: "2f5ffdfed357"))
        try await Task.sleep(for: .milliseconds(1500))
        try stage.keep("update-note")
        app.asksForUpdate()
        try await Task.sleep(for: .milliseconds(500))
        try stage.keep("update-box")
        try await Task.sleep(for: .seconds(4))
        try stage.keep("update-box-later")
        app.library.asks.answer(nil)
        try await Task.sleep(for: .milliseconds(600))
        #expect(app.updates.isNoted)
    }

    /// An iPad's Now playing, held half way down over the page it came from.
    @Test func thePullOnAnIPad() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        app.nowComesUp = true
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        app.library.go(.library)
        try await Task.sleep(for: .milliseconds(1200))
        app.openNow()
        #expect(app.nowIsOpen && !app.nowCovers)
        try await Task.sleep(for: .milliseconds(900))
        #expect(app.nowCovers)
        app.headIsAway = true
        app.pullNow(300, of: 900)
        #expect(!app.nowCovers && !app.headIsAway && app.sheet.far == 300.0 / 900)
        try await Task.sleep(for: .milliseconds(500))
        try stage.keep("pull-wide")
        // Not far enough, and then thrown.
        app.letNowGo(100, bound: 110, of: 900)
        try await Task.sleep(for: .milliseconds(700))
        #expect(app.nowCovers)
        app.pullNow(100, of: 900)
        app.letNowGo(100, bound: 700, of: 900)
        try await Task.sleep(for: .milliseconds(700))
        #expect(!app.nowIsOpen && !app.sheet.moves)
        // Pulled aside from the edge it is gone at once, and the page under it is the one before.
        app.openNow()
        app.pulledBack = 120
        app.goesBack()
        #expect(!app.nowIsOpen && app.pulledBack == 0 && app.library.here?.place == .library)
    }

    /// The new look, off by default. With it off nothing is drawn another way: all the other pictures are the test of that.
    @Test func theNewLook() async throws {
        #expect(try await bench.signIn(server).signed_in && (Bench.isNewLook || !Refresh.isOn))
        let app = AppModel(engine: bench.engine)
        app.turnRefresh(true, keeps: false)
        defer { app.turnRefresh(Bench.isNewLook, keeps: false) }
        let stage = Stage(app)
        await app.start()
        #expect(await app.player.play(try await bench.songs(["s-1"]), at: 0))
        app.library.go(.library)
        try await Task.sleep(for: .milliseconds(1800))
        try stage.keep("round-library")
        app.openSettings()
        try await Task.sleep(for: .milliseconds(700))
        try stage.keep("round-settings")
    }

    /// The Devices sheet, as in the drawing of Dec 28: at rest, with another device controlled, and in a narrow window.
    @Test func theDevices() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        let songs = try await bench.songs(["s-1", "s-2", "s-3"])
        #expect(await app.player.play([songs[0]], at: 0))
        app.library.go(.library)
        app.connect.took(ConnectTests.list(pc: songs[1], phone: songs[2]))
        let second = OtherPlayer(player: app.player, silent: true), airPlay = AirPlay(player: app.player, other: second)
        app.airPlay = airPlay
        app.press(.devices)
        try await Task.sleep(for: .milliseconds(1500))
        try stage.keep("devices")
        await airPlay.goOver()
        try await Task.sleep(for: .milliseconds(1500))
        #expect(airPlay.isOn)
        try stage.keep("devices-airplay")
        airPlay.leave()
        app.connect.control("pc")
        try await Task.sleep(for: .milliseconds(1500))
        try stage.keep("devices-held")
        stage.window.setContentSize(CGSize(width: 900, height: 700))
        try await Task.sleep(for: .milliseconds(800))
        try stage.keep("devices-narrow")
    }

    /// The queue's panel in all its parts, and its place in a narrow window.
    @Test func theQueue() async throws {
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app), today = Today(bench.engine), beside = Stage(today.view)
        await app.start()
        _ = try? await bench.engine.ask("autoplay_set", ["on": false, "strength": 70]) as Json
        let album: Marked<AlbumPage> = try await bench.engine.ask("album", ["id": "al-11"]), songs = try #require(album.page?.songs), extra = try await bench.song("s-3")
        #expect(await app.player.play(songs, at: 2, from: .init(kind: "album", id: "al-11", name: "Orchard Letters", cover: songs[0].cover)))
        app.player.press("play")
        #expect(await app.player.ask("queue_add", ["songs": .of([extra, songs[0]]), "next": true]))
        try await today.open()
        let pair = Pair(app: app, stage: stage, today: today, beside: beside)
        try await today.does("go({ kind: 'library' })")
        app.queue.askAutoplay()
        try await pair.keep("queue")
        app.queue.turnFit()
        app.queue.turnBefore()
        app.queue.turnMix()
        try await today.does("byId('queue-fit').click(); byId('queue-before').click()")
        try await pair.keep("queue-open")
        app.queue.turnFit()
        app.queue.turnBefore()
        try await today.does("byId('queue-fit').click(); byId('queue-before').click()")
        app.queue.sleep(30)
        try await Task.sleep(for: .milliseconds(300))
        let row = try #require(app.queue.plan.rowsToCome.dropFirst().first)
        app.openSongMenu(try #require(row.nth), at: row.id)
        try await today.does("[...document.querySelectorAll('.queue-row:not(.queue-now) .queue-more')][1].click()")
        try await pair.keep("queue-menu")
        app.menu.close()
        try await today.does("closeEdit()")
        app.queue.clear()
        if ProcessInfo.processInfo.environment["ATLAS_FILM"] != nil {
            for step in 0..<10 {
                try stage.keep("film-\(step)")
                try await Task.sleep(for: .milliseconds(60))
            }
        }
        try await today.does("byId('queue-clear').click()")
        try await pair.keep("queue-cleared")
        for one in [stage, beside] { one.window.setContentSize(CGSize(width: 900, height: 700)) }
        try await pair.keep("queue-narrow")
    }

    /// The new look's bar and tabs at the widths where they change.
    @Test func theNarrowWindows() async throws {
        #expect(try await bench.signIn(server).signed_in)
        for wide in [1100, 960, 900] {
            let app = AppModel(engine: bench.engine), size = CGSize(width: Double(wide), height: 828)
            let stage = Stage(app, size: size), today = Today(bench.engine), beside = Stage(today.view, size: size)
            await app.start()
            #expect(await app.player.play(try await bench.songs(["s-1", "s-5"]), at: 0))
            try await until("the sound") { app.player.shown.moves }
            app.player.press("play")
            try await today.open()
            let pair = Pair(app: app, stage: stage, today: today, beside: beside)
            try await pair.open("wide-\(wide)", .library, "{ kind: 'library' }")
        }
    }
}
