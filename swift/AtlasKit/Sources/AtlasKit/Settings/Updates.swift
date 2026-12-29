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
        /// What this app was built from, and which version the new one is that is ready.
        var commit: String?, version: String?
    }

    private(set) var stand = Stand()
    /// Something just pressed: it stands there until the next news.
    private(set) var said: String?
    /// The update whose note was put away. A newer one has a note of its own.
    private var putAway: Int?
    /// The app opens again once it is closed.
    @ObservationIgnored private(set) var opensAgain = false
    /// Closes the app. A test does something else.
    @ObservationIgnored var closes: () -> Void = {
        #if os(macOS)
        NSApplication.shared.terminate(nil)
        #endif
    }
    /// This app's own commit and the number it was published with, once it was seen to be the newest: an app can't have that
    /// number in it.
    @ObservationIgnored var here = UserDefaults.standard.string(forKey: "update-here")
    @ObservationIgnored var keeps: (String) -> Void = { UserDefaults.standard.set($0, forKey: "update-here") }
    /// When what this app was built from was written, in milliseconds since 1970.
    @ObservationIgnored var written = Start.written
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
        // One that was put in place by hand, and is newer than what is published, has no number.
        guard new.state == "current", let commit = new.commit, let newest = new.newest, let made = newest.made, let out = try? Date(made, strategy: .iso8601) else { return }
        let mine = "\(commit) \(newest.number)"
        guard Double(written ?? 0) / 1000 <= out.timeIntervalSince1970, here != mine else { return }
        here = mine
        keeps(mine)
    }

    // MARK: The note over the bar, and the box it opens (Joey, Dec 29)

    /// A new version is ready, and nobody has put its note away.
    var isNoted: Bool { isReady && putAway != stand.newest?.number }
    func putsAway() { putAway = stand.newest?.number }

    /// "0.2.0 · Canary 8": every Canary has the same version until it is released, so the number tells them apart.
    func newest(isCanary: Bool) -> String { Self.called(stand.version, stand.newest.map { "\($0.number)" }, isCanary) }
    func own(_ version: String, isCanary: Bool) -> String {
        var known: String?
        if let parts = here?.split(separator: " "), parts.count == 2, let commit = stand.commit, commit == parts[0] { known = String(parts[1]) }
        return Self.called(version, known, isCanary, or: stand.commit.map { String($0.prefix(7)) })
    }
    private static func called(_ version: String?, _ number: String?, _ isCanary: Bool, or commit: String? = nil) -> String {
        let kind = isCanary ? "Canary" : "Update"
        let which: String? = number.map { "\(kind) \($0)" } ?? commit
        return [version, which].compactMap(\.self).joined(separator: " · ")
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
