import SwiftUI
import WebKit

/// The Orbits map. It is the one from today's app, drawn by the same files in a web page of its own (`Resources/Map`), which
/// is made once and then stays, so that its camera and its filter are as they were left. This is the app's side of it.
@MainActor @Observable
final class MapModel: NSObject {
    /// Only the map is on show.
    private(set) var isAlone = false
    /// The pointer is where the header would be.
    private(set) var rowIsPointed = false
    /// How far the header and the bar are in sight. They wait for the map's opening and come in at its end.
    private(set) var chrome = 1.0

    /// How the map's own keys stand, where the app has one key for all of them: on a touch screen.
    struct Tools: Decodable, Equatable {
        struct Genre: Decodable, Equatable { var id: String; var name: String }
        enum Shape: String, Decodable, CaseIterable { case decades, years, sound }
        var genres: [Genre], genre: String, shape: Shape, closer: Bool, farther: Bool
        /// The song that is named on the map.
        var song: String
    }
    private(set) var tools: Tools?
    enum Tool: String, CaseIterable { case farther = "Zoom out", closer = "Zoom in", middle = "Reset camera", alone = "Hide all but the map", mix = "Daily mix", play = "Play song", next = "Next", last = "Add to queue" }

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let library: LibraryModel
    @ObservationIgnored private let player: Player
    @ObservationIgnored private var page: WKWebView?
    @ObservationIgnored private var isReady = false
    @ObservationIgnored private var shows = false
    @ObservationIgnored private var hears: Hears?
    @ObservationIgnored private var limit: Task<Void, Never>?
    @ObservationIgnored private var presses: Any?
    /// The opening is for the start of the app, and not for signing in anew.
    @ObservationIgnored private var hasOpened = false
    /// What the map wrote into the record.
    @ObservationIgnored private(set) var record: [String] = []

    private struct Hears: Equatable { var song: String?, goes: Bool, up: Bool }

    init(engine: Engine, library: LibraryModel, player: Player) {
        (self.engine, self.library, self.player) = (engine, library, player)
        super.init()
        player.follows.append { [weak self] _ in self?.hear() }
        library.asksMap = { [weak self] again in
            guard let self, again, isReady else { return }
            hear()
            run("mapHost.refresh(\(library.here?.marks.isEmpty == true))")
        }
    }

    // MARK: Its page

    /// Made when the map is on show for the first time.
    var view: WKWebView {
        if let page { return page }
        let setup = WKWebViewConfiguration()
        // Nothing of it is kept on the disk. Its songs are, by the engine.
        setup.websiteDataStore = .nonPersistent()
        setup.setURLSchemeHandler(MapFiles(engine: engine), forURLScheme: "atlas")
        setup.userContentController.addScriptMessageHandler(MapEar(map: self), contentWorld: .page, name: "atlas")
        setup.userContentController.addUserScript(WKUserScript(source: Self.forTheNewLook, injectionTime: .atDocumentEnd, forMainFrameOnly: true))
        #if !os(macOS)
        setup.userContentController.addUserScript(WKUserScript(source: Self.forTouch, injectionTime: .atDocumentEnd, forMainFrameOnly: true))
        #endif
        let page = WKWebView(frame: CGRect(x: 0, y: 0, width: 1280, height: 828), configuration: setup)
        page.navigationDelegate = self
        let dark: CGFloat = 10.0 / 255
        #if os(macOS)
        page.underPageBackgroundColor = NSColor(srgbRed: dark, green: dark, blue: dark, alpha: 1)
        #else
        page.underPageBackgroundColor = UIColor(red: dark, green: dark, blue: dark, alpha: 1)
        #endif
        self.page = page
        load()
        return page
    }

    /// The new look leaves the map as it is, and only its player bar is higher: `--deck` in refresh/look.css. A small window has a
    /// foot of its own.
    private static let forTheNewLook = """
        document.head.insertAdjacentHTML('beforeend', `<style>@media (min-width: \(Int(CGSize.folds))px) { :root.new-look { --deck: clamp(96px, 12vh, 112px); } }</style>`);
        """
    /// Its keys stand clear of the bar, whichever look that has.
    func wears() { run("document.documentElement.classList.toggle('new-look', \(Refresh.isOn)); document.querySelector('atlas-orbits')?.measure?.()") }

    #if !os(macOS)
    /// What today's map lacks on a touch screen. Its own files stay as they are.
    /// Without the first line a page made for a computer is drawn as wide as one, and shrunk. The heights are `head` in RootView and
    /// `SmallFoot.high`. The map's own keys are out of sight: one key of the app's has them all (`MapKey`), and presses them here. And
    /// where there is no Esc, the line that says so is a key.
    private static let forTouch = """
        document.head.insertAdjacentHTML('beforeend', `<meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1, viewport-fit=cover"><style>
        .orbit-tools, .orbit-actions { display: none !important; }
        .orbit-count { left: var(--edge); bottom: calc(var(--deck) + 14px) !important; }
        .on-map:has(atlas-orbits) #library-said:not(:empty) { left: var(--edge); right: auto !important; bottom: calc(var(--deck) + 118px) !important; max-width: calc(100vw - 2 * var(--edge) - 24px) !important; }
        @media (min-width: \(Int(CGSize.folds))px) { :root { --header: max(clamp(64px, 9.1vh, 90px), calc(env(safe-area-inset-top) + 64px)); } }
        @media (max-width: \(Int(CGSize.folds) - 1).98px) {
          :root { --edge: 20px; --header: calc(env(safe-area-inset-top) + 56px); --deck: calc(\(Int(SmallFoot.row + SmallFoot.gap + SmallFoot.tabs))px + max(\(Int(SmallFoot.gap))px, env(safe-area-inset-bottom) - 14px)); }
          .orbit-song { width: min(280px, calc(100cqw - 72px)); }
          .orbit-count { max-width: calc(100vw - 110px); font-size: 9px; letter-spacing: .04em; }
          .orbit-count p:first-of-type::before { width: 200px; }
        }
        .orbit-return { font-size: 0 !important; left: 50% !important; right: auto !important; transform: translateX(-50%); white-space: nowrap; bottom: 4px !important; padding: 9px 16px !important; pointer-events: auto !important; }
        .orbit-return::after { content: "Touch here to bring the rest back"; font-size: 12px; }
        @media (max-width: \(Int(CGSize.folds) - 1).98px) { .orbit-return { bottom: 14px !important; } .orbit-return::after { font-size: 11px; } }
        </style>`);
        document.addEventListener('click', event => {
          if (event.target.closest?.('.orbit-return')) document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
        }, true);
        // The clock comes back a moment after the rest does.
        new ResizeObserver(() => document.querySelector('atlas-orbits')?.measure?.()).observe(document.getElementById('top'));

        /* The map has the whole screen: the frame and its two scales lie just outside it. What went by the frame goes by the
           header and the foot: the label's place, how small the map of sounds is, and where the year and the bearing of
           the place under the finger are read. */
        {
          const make = OrbitMap.createOrbitFrame;
          OrbitMap.createOrbitFrame = (canvas, model, state, look) => {
            const { room: rooms, fit, loupe, inFrame } = look;
            let inside = null;
            const within = (look, box, does) => { const was = look.box; look.box = box; try { return does(); } finally { look.box = was; } };
            look.room = function (f, room) {
              const W = this.stage.clientWidth, H = this.stage.clientHeight, top = room.bare ? 64 : room.ceiling, foot = room.floor;
              rooms.call(this, f, room);
              Object.assign(room, { ceiling: top, floor: foot, left: 12, right: W - 12 });
              inside = [48, top + 24, W, foot];
              this.box = [-1, -1, W + 1, H + 1];
            };
            // The map of sounds is as large as with the frame, which ended over the map's own keys: two rows of them where it is
            // no wider than 820 (orbits.css), or one. With the map alone it ended 38 from the edge.
            look.fit = function (f) {
              if (!inside) return fit.call(this, f);
              const [left, top, right, foot] = inside, ends = foot - (f.room.bare ? 14 : this.stage.clientWidth <= 820 ? 86 : 44);
              return within(this, [left, top, right, ends], () => fit.call(this, f));
            };
            look.loupe = function (f, c) {
              if (!inside) return loupe.call(this, f, c);
              this.inFrame = c => c.save();
              try { within(this, inside, () => loupe.call(this, f, c)); } finally { this.inFrame = inFrame; }
            };
            const frame = make(canvas, model, state, look);
            // Where a label has no room beside its song it stands over it, or under it where the header is too near.
            const OVER = 30;      // so far it reaches past its song
            const narrow = () => look.stage?.clientWidth < 600 && frame.room;
            const over = t => {
              const top = t.ty - t.r - 24 - frame.room.h;
              return 14 + (top < frame.room.ceiling ? t.ty + t.r + 24 : top);
            };
            const { label, leader } = look;
            look.label = function (f, c) {
              const t = f.followed(), { tagY, r } = t;
              if (narrow()) { t.tagY = over(t); t.r = -60 - OVER; }     // (`r`: it goes by the song's side otherwise)
              try { label.call(this, f, c); } finally { t.tagY = tagY; t.r = r; }
            };
            look.leader = function (f, c, pts, al) {
              const t = f.followed(), box = this.tagBox;
              if (!narrow() || !box) return leader.call(this, f, c, pts, al);
              c.fillStyle = f.ink(.5 * al);
              const above = box[1] < t.ty, from = above ? box[3] : t.ty + t.r, to = above ? t.ty - t.r : box[1];
              if (t.tx > box[0] && t.tx < box[2] && to > from) this.bar(f, c, Math.round(t.tx), from, 1, to - from);
            };
            let places = null;
            Object.defineProperty(frame, 'onTag', {
              get: () => places && ((i, x, y, flip, seen) => {
                const t = narrow() && frame.followed();
                places(i, t ? t.tx - t.dx * OVER : x, t ? over(t) : y, flip, seen);
              }),
              set: does => { places = does; },
            });
            return frame;
          };
        }

        // The app's one key for what the map's own keys do. It is told how they stand.
        globalThis.mapTools = {
          key: does => document.querySelector(`.orbit-key[data-does="${does}"]`),
          on(does) { return this.key(does)?.getAttribute('aria-pressed') === 'true'; },
          press(does) { this.key(does)?.click(); },
          shape(to) {
            const years = 'Order rings by year';
            if (to === 'sound') this.press('Genres');
            else if (this.on(years) !== (to === 'years')) this.press(years);
            else this.press('Rings');
          },
          genre(id) {
            const list = document.querySelector('select.orbit-key');
            if (!list) return;
            list.value = id;
            list.dispatchEvent(new Event('change'));
          },
          was: '',
          tells() {
            const list = document.querySelector('select.orbit-key');
            const now = !list ? null : {
              genres: [...list.options].map(one => ({ id: one.value, name: one.text })), genre: list.value,
              shape: this.on('Order rings by year') ? 'years' : this.on('Genres') ? 'sound' : 'decades',
              closer: !this.key('Zoom in').disabled, farther: !this.key('Zoom out').disabled,
              song: document.querySelector('.orbit-facts b')?.textContent ?? '',
            };
            const words = JSON.stringify(now);
            if (words !== this.was) { this.was = words; tell('tools', now).catch(() => {}); }
          },
        };
        new MutationObserver(() => mapTools.tells()).observe(document.getElementById('view'), { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-pressed', 'disabled', 'aria-label'] });
        """
    #endif

    private func load() {
        isReady = false
        tools = nil
        page?.load(URLRequest(url: URL(string: "atlas://localhost/map.html")!))
    }

    @ObservationIgnored var tells: (String) -> Void = { _ in }
    private func note(_ words: String) {
        record = record.suffix(399) + [words]
        tells(words)
    }

    private func run(_ script: String) {
        guard isReady else { return }
        page?.evaluateJavaScript("\(script); null") { [weak self] _, why in if let why { self?.note("map: \(why)") } }
    }

    /// It is on show, or not any more. Out of sight it draws nothing.
    func shows(_ on: Bool, side: Bool) {
        shows = on
        if on { hear() } else { (isAlone, rowIsPointed) = (false, false) }
        self.side = side
        run("mapHost.side(\(side), false); mapHost.shows(\(on))")
    }

    /// Something lies over the whole window. The map draws nothing then.
    @ObservationIgnored var isCovered = false { didSet { if isCovered != oldValue { run("mapHost.covered(\(isCovered))") } } }

    @ObservationIgnored private var side = false
    /// The side place slides in over it, or out.
    func gives(way: Bool) {
        guard way != side else { return }
        side = way
        run("mapHost.side(\(way), true)")
    }

    /// Which song is on, whether it plays, and whether Navidrome can be reached.
    func hear() {
        let now = Hears(song: player.song?.id, goes: player.shown.goes, up: library.line.up)
        guard isReady, shows, now != hears else { return }
        hears = now
        run("mapHost.hears(\(now.song.map(Self.quoted) ?? "null"), \(now.goes), \(now.up))")
    }

    func says(_ words: String, wrong: Bool) { run("mapHost.says(\(Self.quoted(words)), \(wrong))") }

    /// A key that the map knows, pressed while something else has the keyboard.
    @discardableResult
    func press(_ key: String) -> Bool {
        run("mapHost.key(\(Self.quoted(key)))")
        return true
    }

    func press(_ tool: Tool) { run("mapTools.press(\(Self.quoted(tool.rawValue)))") }
    func press(shape: Tools.Shape) { run("mapTools.shape(\(Self.quoted(shape.rawValue)))") }
    func press(genre: String) { run("mapTools.genre(\(Self.quoted(genre)))") }

    private static func quoted(_ words: String) -> String { String(decoding: (try? JSONEncoder().encode(words)) ?? Data("\"\"".utf8), as: UTF8.self) }

    #if os(macOS)
    var hasKeyboard: Bool {
        guard let page, let first = page.window?.firstResponder as? NSView else { return false }
        return first.isDescendant(of: page)
    }
    #else
    var hasKeyboard: Bool {
        guard let page, let first = page.window?.first else { return false }
        return first.isDescendant(of: page)
    }
    #endif

    // MARK: The opening

    /// The app has just been opened, on the map: the header and the bar wait out of sight for its opening, a little while only.
    func awaits() {
        guard LibraryModel.home == .orbits, !hasOpened else { return }
        hasOpened = true
        #if os(macOS)
        guard !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else { return }
        #else
        guard !UIAccessibility.isReduceMotionEnabled else { return }
        #endif
        chrome = 0
        limits()
    }

    /// Once the opening is over: a question waits for it.
    func opened() async { while chrome < 1, !Task.isCancelled { try? await Task.sleep(for: .milliseconds(100)) } }

    private func limits() {
        limit?.cancel()
        limit = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(2500))
            if !Task.isCancelled { self?.comes(1, softly: true) }
        }
    }

    private func comes(_ far: Double, softly: Bool) {
        withAnimation(softly && chrome < 1 ? .easeOut(duration: 0.32) : nil) { chrome = far }
        #if os(macOS)
        // A press or a key anywhere runs it out. Those on the map itself are the map's.
        if far < 1, presses == nil {
            presses = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown, .rightMouseDown]) { [weak self] event in
                MainActor.assumeIsolated { self?.skips() }
                return event
            }
        } else if far == 1, let watch = presses {
            NSEvent.removeMonitor(watch)
            presses = nil
        }
        #endif
    }

    private func skips() { run("mapHost.key('')") }

    // MARK: What it says

    fileprivate func heard(_ what: String, _ more: Data) async throws(Because) -> Any? {
        func read<One: Decodable>(_ kind: One.Type) throws(Because) -> One {
            do { return try JSONDecoder().decode(kind, from: more) } catch { throw Because(why: "The map said something that can't be read.") }
        }
        switch what {
        case "ready":
            isReady = true
            wears()
            hears = nil
            hear()
            if shows { shows(true, side: side) }
        case "orbit_library":
            return try await engine.words("orbit_library", try read(Json.self))
        case "play":
            struct Play: Decodable { var songs: [Song]; var at: Int }
            let play = try read(Play.self)
            library.play(play.songs, at: play.at)
            return true
        case "add":
            struct Add: Decodable { var songs: [Song]; var next: Bool }
            let add = try read(Add.self)
            return await library.adds(add.songs, next: add.next)
        case "go":
            struct Go: Decodable { var kind: String; var id: String? }
            let go = try read(Go.self)
            if go.kind == "album", let id = go.id { library.go(.album(id)) } else if go.kind == "mix" { library.go(.mix) }
        case "chrome":
            struct Chrome: Decodable { var far: Double; var soft: Bool; var waits: Bool }
            let told = try read(Chrome.self)
            // The page draws its two once before the opening, too faint to be seen. Here nothing waits for that.
            comes(told.far < 0.005 ? 0 : told.far, softly: told.soft)
            // How long the library may take has a limit. The opening itself has its own length.
            if told.waits { limits() } else { limit?.cancel() }
        case "alone":
            isAlone = try read(Bool.self) && shows
            // The key that was pressed is gone now, and the map takes the keyboard.
            #if os(macOS)
            if isAlone, let page { page.window?.makeFirstResponder(page) }
            #endif
        case "tools": tools = try read(Tools?.self)
        case "pointed": rowIsPointed = try read(Bool.self)
        case "failed":
            // With no connection and no map saved there is nothing to see here at the start.
            if !library.line.up, !library.canGoBack, library.here?.place == .orbits { library.go(.explore, keep: false) }
        case "note":
            note(try read(String.self))
        default: throw Because(why: "The map asked for \(what), which nobody knows.")
        }
        return nil
    }
}

extension MapModel: WKNavigationDelegate {
    func webView(_ page: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy { action.request.url?.scheme == "atlas" ? .allow : .cancel }
    /// The system may end a page's process to win room.
    func webViewWebContentProcessDidTerminate(_ page: WKWebView) {
        (isAlone, rowIsPointed) = (false, false)
        comes(1, softly: false)
        load()
    }
}

/// Hears the page. The page's setup holds on to whoever listens, so it is not the model itself.
@MainActor
private final class MapEar: NSObject, WKScriptMessageHandlerWithReply {
    private weak var map: MapModel?
    init(map: MapModel) { self.map = map }

    func userContentController(_ all: WKUserContentController, didReceive message: WKScriptMessage) async -> (Any?, String?) {
        guard let said = message.body as? [String], said.count == 2, let map else { return (nil, "Nobody listens.") }
        do throws(Because) { return (try await map.heard(said[0], Data(said[1].utf8)), nil) } catch { return (nil, error.why) }
    }
}

/// The page's files, the app's fonts, and covers.
@MainActor
final class MapFiles: NSObject, WKURLSchemeHandler {
    private let engine: Engine
    private var asked: Set<ObjectIdentifier> = []
    init(engine: Engine) { self.engine = engine }

    private static let kinds = ["html": "text/html", "css": "text/css", "js": "text/javascript", "woff2": "font/woff2"]

    /// The file at a path like "/map.js" or "/fonts/AgencyFB-Bold.woff2", and nothing outside those two folders.
    static func file(_ path: String) -> (bytes: Data, kind: String)? {
        let parts = path.split(separator: "/").map(String.init), folder = parts.count == 2 && parts[0] == "fonts" ? "Fonts" : "Map"
        guard parts.count == (folder == "Fonts" ? 2 : 1), let name = parts.last, let kind = kinds[(name as NSString).pathExtension],
              let file = Bundle.module.url(forResource: name, withExtension: nil, subdirectory: folder), let bytes = try? Data(contentsOf: file) else { return nil }
        return (bytes, kind)
    }

    func webView(_ page: WKWebView, start task: any WKURLSchemeTask) {
        guard let url = task.request.url else { return }
        let name = ObjectIdentifier(task), path = url.path(percentEncoded: true)
        asked.insert(name)
        func answers(_ status: Int, _ headers: [String: String], _ body: Data) {
            // One that was given up may not be answered.
            guard asked.remove(name) != nil else { return }
            task.didReceive(HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers)!)
            task.didReceive(body)
            task.didFinish()
        }
        if path.hasPrefix("/cover/") {
            Task {
                do throws(Because) {
                    let media = try await engine.media(path)
                    answers(Int(media.status), media.headers, media.body)
                } catch { answers(404, ["Content-Type": "text/plain; charset=utf-8"], Data(error.why.utf8)) }
            }
        } else if let (bytes, kind) = Self.file(path) {
            answers(200, ["Content-Type": "\(kind); charset=utf-8", "Content-Length": "\(bytes.count)"], bytes)
        } else { answers(404, [:], Data()) }
    }

    func webView(_ page: WKWebView, stop task: any WKURLSchemeTask) { asked.remove(ObjectIdentifier(task)) }
}
