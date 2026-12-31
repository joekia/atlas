import AtlasBridge
import Foundation
import WebKit
@testable import AtlasKit

/// The pages of today's app on the same engine, at the same moment of the same song. It shows what the Swift app has to
/// look like. What only the Tauri shell answers is refused, and nothing here is part of the app.
@MainActor
final class Today: NSObject, WKURLSchemeHandler, WKScriptMessageHandlerWithReply {
    private(set) var view: WKWebView!
    private(set) var refused: Set<String> = []
    private let engine: Engine
    private var stopped: Set<ObjectIdentifier> = []

    init(_ engine: Engine) {
        self.engine = engine
        super.init()
        let setup = WKWebViewConfiguration()
        setup.websiteDataStore = .nonPersistent()
        for scheme in ["today", "media"] { setup.setURLSchemeHandler(self, forURLScheme: scheme) }
        view = WKWebView(frame: CGRect(x: 0, y: 0, width: 1280, height: 828), configuration: setup)
        view.drawsCovered()
        let pages = view.configuration.userContentController
        pages.addScriptMessageHandler(self, contentWorld: .page, name: "ask")
        // In the look that the app has.
        pages.addUserScript(WKUserScript(source: "try { localStorage.setItem('design-refresh', '\(Refresh.isOn ? "on" : "off")'); } catch (unused) {}", injectionTime: .atDocumentStart, forMainFrameOnly: true))
        pages.addUserScript(WKUserScript(source: Self.shell, injectionTime: .atDocumentStart, forMainFrameOnly: true))
    }

    private static let shell = """
    (() => {
      const hears = {};
      // What's new was seen: it would lie over every page.
      try { localStorage.setItem("news-seen", "999999"); } catch (unused) {}
      const invoke = (name, args) => name === "cover_bytes" ? fetch(`media://localhost${args.path.replace("media://localhost", "")}`).then((got) => got.arrayBuffer()) : webkit.messageHandlers.ask.postMessage([name, JSON.stringify(args || {})]).then(JSON.parse);
      window.__TAURI__ = { core: { invoke }, event: { listen: async (name, hear) => { (hears[name] = hears[name] || []).push(hear); return () => {}; }, emitTo: async () => {} } };
      // For the mini player's page, which is told things by the large one's.
      window.HEAR = (name, payload) => (hears[name] || []).forEach((hear) => hear({ payload }));
      setInterval(async () => { const payload = await invoke("queue").catch(() => null); if (payload) (hears.player || []).forEach((hear) => hear({ payload })); }, 250);
    })();
    """

    func open() async throws {
        view.load(URLRequest(url: URL(string: "today://localhost/index.html")!))
        for _ in 0..<200 {
            try await Task.sleep(for: .milliseconds(50))
            if (try? await view.evaluateJavaScript("document.readyState === 'complete' && typeof queue !== 'undefined' && queue.songs.length > 0")) as? Bool == true { return }
        }
        throw Because(why: "Today's pages did not open. Refused: \(refused.sorted().joined(separator: ", "))")
    }

    /// The mini player's page, told how things stand by the large one's.
    func openMini(told large: Today) async throws {
        view.load(URLRequest(url: URL(string: "today://localhost/mini.html")!))
        for _ in 0..<100 {
            try await Task.sleep(for: .milliseconds(50))
            if (try? await view.evaluateJavaScript("document.readyState === 'complete' && typeof HEAR !== 'undefined'")) as? Bool == true { break }
        }
        try await Task.sleep(for: .milliseconds(200))
        try await tellMini(large)
    }
    func tellMini(_ large: Today) async throws {
        try await large.does("popState()")
        try await Task.sleep(for: .milliseconds(1200))
        let state = try await large.view.evaluateJavaScript("JSON.stringify({ ...popState(), signs: Object.fromEntries(POP_SIGNS.map((name) => [name, SIGNS[name]])) })") as? String ?? "{}"
        try await does("HEAR('mini-state', \(state))")
    }

    func does(_ script: String) async throws { _ = try await view.evaluateJavaScript("(() => { \(script) })(); null") }

    func userContentController(_ all: WKUserContentController, didReceive message: WKScriptMessage) async -> (Any?, String?) {
        guard let asked = message.body as? [String], asked.count == 2, let with = try? JSONDecoder().decode(Json.self, from: Data(asked[1].utf8)) else { return (nil, "not a question") }
        do throws(Because) {
            let answer: Json = try await engine.ask(asked[0], with)
            return (String(decoding: (try? JSONEncoder().encode(answer)) ?? Data(), as: UTF8.self), nil)
        } catch {
            refused.insert(asked[0])
            return (nil, error.why)
        }
    }

    func webView(_ view: WKWebView, start task: any WKURLSchemeTask) {
        let url = task.request.url!, name = ObjectIdentifier(task), range = task.request.value(forHTTPHeaderField: "Range")
        func answers(_ status: Int, _ headers: [String: String], _ body: Data) {
            guard stopped.remove(name) == nil else { return }
            task.didReceive(HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: headers)!)
            task.didReceive(body)
            task.didFinish()
        }
        if url.scheme == "media" {
            Task {
                do throws(Because) {
                    let media = try await engine.media(url.path(percentEncoded: true), range: range)
                    answers(Int(media.status), media.headers.merging(["Access-Control-Allow-Origin": "*"]) { $1 }, media.body)
                } catch { answers(404, [:], Data()) }
            }
            return
        }
        let file = SameTests.pages.appending(path: url.path()).standardized
        let kinds = ["html": "text/html", "js": "text/javascript", "css": "text/css", "woff2": "font/woff2"]
        let body = try? Data(contentsOf: file)
        answers(body == nil ? 404 : 200, ["Content-Type": kinds[file.pathExtension] ?? "application/octet-stream"], body ?? Data())
    }

    func webView(_ view: WKWebView, stop task: any WKURLSchemeTask) { stopped.insert(ObjectIdentifier(task)) }
}

extension WKWebView {
    /// WebKit draws nothing in a window that is covered, and the ones of the tests always are.
    func drawsCovered() {
        let covered = NSSelectorFromString("_setWindowOcclusionDetectionEnabled:")
        if let does = method(for: covered), responds(to: covered) { unsafeBitCast(does, to: (@convention(c) (NSObject, Selector, ObjCBool) -> Void).self)(self, covered, false) }
    }
}
