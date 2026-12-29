import SwiftUI

/// How the Mac's app gets its own updates (`shared/src/update.rs`). It fetches, checks and unpacks them by itself; a new one takes
/// this one's place when the app closes. An iPhone's app gets none this way.
@MainActor @Observable
public final class Updates {
    struct Stand: Decodable, Equatable, Sendable {
        struct One: Decodable, Equatable, Sendable { let number: Int; var made: String? }
        var state = "source"
        var why: String?
        /// Why the last new one did not stay, or could not be put in place.
        var last_time: String?
        var newest: One?
    }

    private(set) var stand = Stand()
    /// Something just pressed: it stands there until the next news.
    private(set) var said: String?
    /// The app opens again once it is closed.
    @ObservationIgnored private(set) var opensAgain = false
    /// Closes the app. A test does something else.
    @ObservationIgnored var closes: () -> Void = {
        #if os(macOS)
        NSApplication.shared.terminate(nil)
        #endif
    }
    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let record: Record

    init(engine: Engine, record: Record) { (self.engine, self.record) = (engine, record) }

    var takes: Bool { stand.state != "source" }
    var isReady: Bool { stand.state == "app" }
    var canCheck: Bool { !["source", "key", "fetching", "app"].contains(stand.state) }
    var isWrong: Bool { said == nil && stand.state == "trouble" }

    /// When this app was published, as far as it is known: it is the newest there is.
    var made: String? { stand.state == "current" ? stand.newest?.made : nil }

    /// In words, for the app of this name.
    func words(_ name: String) -> String {
        if let said { return said }
        return switch stand.state {
        case "key": "\(name) gets no updates yet. It needs a GitHub key that can read joekia/atlas and nothing else."
        case "fetching": "An update is coming in."
        case "building": "There is a new version of \(name). It comes in by itself once it is built."
        case "app": "A new version is ready. It takes this one's place when you close \(name)."
        case "trouble": stand.why ?? "The update did not work."
        case "current": "Up to date."
        default: "This copy runs from the source code. Its updates come with git pull."
        }
    }

    func took(_ new: Stand) {
        if new.state != stand.state { record.note("update: \(new.state)\(new.why.map { ", \($0)" } ?? "")") }
        (stand, said) = (new, nil)
    }

    func ask() async { if let new: Stand = await engine.tried("update", or: "update: it could not be asked how updates stand.") { took(new) } }

    /// Asks GitHub now, and not when it is time again.
    public func check() async {
        guard canCheck else { return }
        said = "Asking GitHub."
        let _: Json? = await engine.tried("update_check", or: "update: it could not be looked for.")
    }

    /// Keeps the key in this Mac's keychain. Nothing here reads it back.
    func keep(key: String) async {
        do throws(Because) { took(try await engine.ask("update_key", ["key": .text(key)])) } catch { said = error.why }
    }

    func restart() {
        guard isReady else { return }
        opensAgain = true
        closes()
    }
}
