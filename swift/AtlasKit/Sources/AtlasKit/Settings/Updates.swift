import SwiftUI

/// How the Mac's app gets its own updates (`shared/src/update.rs`). It fetches, checks and unpacks them by itself; a new one takes
/// this one's place when the app closes. An iPhone's gets its own from the Mac's ATLAS, which says over Connect what it has (`Phones`).
@MainActor @Observable
public final class Updates {
    struct Stand: Decodable, Equatable, Sendable {
        struct One: Decodable, Equatable, Sendable { let number: Int; var made: String? }
        var state = "source"
        var why: String?
        /// Why the last new one did not stay, or could not be put in place.
        var last_time: String?
        var newest: One?
        struct Ready: Decodable, Equatable, Sendable { let number: Int; var version: String? }
        /// The new app that Update would put in now. It stays while a still newer one comes in.
        var ready: Ready?
        /// The number of this app, once a look has found it.
        var running: Int?
        /// What this app was built from, and which version the new one is that is ready.
        var commit: String?, version: String?
    }

    private(set) var stand = Stand()
    /// Something just pressed: it stands there until the next news.
    private(set) var said: String?
    /// The update whose note was put away: its number, or on a phone its commit. A newer one has a note of its own.
    @ObservationIgnored var keeps: (String) -> Void = { UserDefaults.standard.set($0, forKey: "update-put-away") }
    var putAway = UserDefaults.standard.string(forKey: "update-put-away")
    /// The Mac that has a newer ATLAS for this phone. `puts`: it installs it when asked. If not, a cable does.
    struct Mac: Equatable, Sendable { var id: String, name: String, build: Build, way: About.Way?, puts: Bool }
    private(set) var mac: Mac?
    /// Update was pressed, and the Mac has not said yet how it goes.
    private var asked = false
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
    var isReady: Bool { stand.ready != nil || stand.state == "app" }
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

    // MARK: The note over the bar, and the box it opens (Joey, Dec 29)

    private var which: String? { mac?.build.commit ?? (stand.ready?.number ?? stand.newest?.number).map(String.init) }
    /// A new version is there, and nobody has put its note away.
    var isNoted: Bool { (isReady || mac != nil) && (putAway != which || isComing) }
    func putsAway() {
        putAway = which
        if let which { keeps(which) }
    }

    /// "0.2.0 · Canary 8": every Canary has the same version until it is released, so the number tells them apart.
    func newest(isCanary: Bool) -> String {
        if let build = mac?.build { return Self.called(build.version, build.number.map(String.init), isCanary, or: String(build.commit.prefix(7))) }
        return Self.called(stand.ready?.version ?? stand.version, (stand.ready?.number ?? stand.newest?.number).map(String.init), isCanary)
    }
    /// `number` is the one that the Mac wrote into a phone's.
    func own(_ version: String, isCanary: Bool, commit: String? = nil, number: Int? = nil) -> String {
        Self.called(version, (number ?? stand.running).map(String.init), isCanary, or: (commit ?? stand.commit).map { String($0.prefix(7)) })
    }
    private static func called(_ version: String?, _ number: String?, _ isCanary: Bool, or commit: String? = nil) -> String {
        let kind = isCanary ? "Canary" : "Update"
        let which: String? = number.map { "\(kind) \($0)" } ?? commit
        return [version, which].compactMap(\.self).joined(separator: " · ")
    }

    // MARK: On a phone

    /// The newest that a Mac which is here has for this phone.
    func heard(_ list: ConnectModel.List, commit: String?, written: Double?) {
        guard list.on == true, let commit, let written else { return mac = nil }
        let all = list.devices.compactMap { device -> Mac? in
            guard device.device != list.me, device.isHere, let about = device.about, let build = about.brings, build.commit != commit, build.written > written else { return nil }
            return Mac(id: device.device, name: device.called, build: build, way: about.phones?[list.me], puts: device.takes?.contains("bring") == true)
        }
        let new = all.max { $0.build.written < $1.build.written }
        if new?.way != nil || new == nil { asked = false }
        if new != mac { mac = new }
    }

    var isComing: Bool { mac != nil && (asked || mac?.way?.state == "installs") }
    /// What the note says.
    var note: String {
        guard let mac else { return "An update is available" }
        if isComing { return "\(mac.name) is putting the update on. ATLAS closes for a moment" }
        return mac.way?.state == "failed" ? mac.way?.why ?? "The update did not work." : "An update is available"
    }

    /// Has the Mac put it on. `sends` is a press for that Mac; it answers with why it was not taken.
    func brings(_ sends: (String) async -> String?) async {
        guard let mac, mac.puts, !isComing else { return }
        asked = true
        guard let why = await sends(mac.id) else { return }
        asked = false
        self.mac?.way = .init(state: "failed", why: why)
    }

    func ask() async { if let new: Stand = await engine.tried("update", or: "update: it could not be asked how updates stand.") { took(new) } }

    /// Asks GitHub now, and not when it is time again.
    public func check() async {
        guard canCheck else { return }
        said = "Asking GitHub."
        let _: Json? = await engine.tried("update_check", or: "update: it could not be looked for.")
    }

    /// Without a word, when ATLAS comes to the front and each minute that it stays there: the engine by itself looks each quarter of
    /// an hour. A look that finds nothing costs GitHub nothing. After trouble the engine takes its rest: it may be an update that
    /// can't be put in place, and each try reads all of it.
    func look() async {
        guard canCheck, stand.state != "trouble", ContinuousClock.now - looked > .seconds(10) else { return }
        looked = .now
        let _: Json? = await engine.tried("update_check", or: "update: it could not be looked for.")
    }
    @ObservationIgnored private var looked = ContinuousClock.now - .seconds(60)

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
