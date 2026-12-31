import Foundation
import os
import SwiftUI
#if os(macOS)
import AtlasBridge
#endif
#if os(iOS)
import AVFAudio
#endif

/// Where the app's things are, and how it starts. Its folders and its keychain go by its own identifier, never by those of
/// today's app.
@MainActor
public enum Start {
    #if ATLAS_TRIAL
    public static let name = "local.atlas.swift.trial"
    #else
    public static let name = name(of: Bundle.main.bundleIdentifier)
    #endif

    /// Whether plays are counted, and hearts, playlists, the Inbox and the wishlist changed. Joey switched it on for the Mac on Dec 26,
    /// 2026, and for the iPhone and the iPad on Dec 27. A trial never does, whatever it runs on.
    static let changesTheLibrary = true

    static let canary = "local.atlas.swift.canary"
    /// The app as it is used: not a test, and not a trial on the pretend server.
    static var isReal: Bool { ["local.atlas.swift", canary].contains(Bundle.main.bundleIdentifier) && ProcessInfo.processInfo.environment["ATLAS_TRY"] == nil }
    /// ATLAS Canary, where changes are tried first, is the same program in another wrapping (`swift/canary.sh`). It goes by its own
    /// name here, so its folders and its sign-in are its own. Whatever else this runs in is ATLAS.
    static func name(of bundle: String?) -> String { bundle == canary ? canary : "local.atlas.swift" }

    static var version: String { Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0" }
    /// The commit it was built from, when `canary.sh` built it.
    static var commit: String? {
        if let written = Bundle.main.object(forInfoDictionaryKey: "ATLASCommit") as? String, !written.isEmpty { return written }
        return Bundle.main.url(forResource: "commit", withExtension: "txt").flatMap { try? String(contentsOf: $0, encoding: .utf8) }?.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// When that commit was written, in milliseconds since 1970.
    static var written: UInt64? { (Bundle.main.object(forInfoDictionaryKey: "ATLASWritten") as? String).flatMap(UInt64.init).map { $0 * 1000 } }

    /// The app as Joey uses it, or a trial of it when `ATLAS_TRY` has the address of the pretend server.
    public static func app() -> AppModel {
        #if DEBUG || ATLAS_TRIAL
        if let address = ProcessInfo.processInfo.environment["ATLAS_TRY"] { return trial(address, version) }
        #endif
        #if os(macOS)
        // A new version is asked whether it starts at all, before it takes the place of the one in use.
        if CommandLine.arguments.contains("--starts") { exit(0) }
        let itself = commit.map { Itself(app: name, commit: $0, written: written, bundle: Bundle.main.bundlePath, github: nil, signedBy: nil) }
        if let itself, updateGoesBack(settings: URL.applicationSupportDirectory.appending(path: name).path(percentEncoded: false), commit: itself.commit, bundle: itself.bundle) { exit(0) }
        #endif
        let engine = Engine(.init(settings: .applicationSupportDirectory.appending(path: name), cache: .cachesDirectory.appending(path: name), version: version), keychain: SystemKeychain(service: name))
        engine.report(changesTheLibrary)
        #if os(macOS)
        if let itself { engine.keepItself(itself) }
        // ATLAS and ATLAS Canary on one Mac are two devices.
        engine.connect(kind: "mac", name: (Host.current().localizedName ?? "Mac") + (name == canary ? " Canary" : ""))
        #endif
        #if os(iOS)
        engine.connect(kind: device, name: UIDevice.current.name)
        #endif
        let app = AppModel(engine: engine)
        app.readies = true
        return app
    }

    #if os(iOS)
    private static var device: String { UIDevice.current.userInterfaceIdiom == .pad ? "ipad" : "iphone" }
    #endif

    #if DEBUG || ATLAS_TRIAL
    /// Plays the pretend server's songs to a device that makes no sound (with `ATLAS_TRY_SOUND`, to the real one, and with "mute" in it at volume 0). Its folder
    /// is `ATLAS_TRY_FOLDER`, which whoever starts it takes away again, and its keychain is only in its memory. `ATLAS_TRY_SHOWS` says what is on show: "bar", "now", "alone", "map" or "sign-in".
    private static func trial(_ address: String, _ version: String) -> AppModel {
        let folder = ProcessInfo.processInfo.environment["ATLAS_TRY_FOLDER"].map { URL(filePath: $0) } ?? FileManager.default.temporaryDirectory.appending(path: "atlas-trial")
        let engine = Engine(.init(settings: folder.appending(path: "settings"), cache: folder.appending(path: "cache"), version: version, silent: ProcessInfo.processInfo.environment["ATLAS_TRY_SOUND"] == nil), keychain: Forgets())
        #if os(macOS)
        if CommandLine.arguments.contains("--starts") { exit(0) }
        if ProcessInfo.processInfo.environment["ATLAS_TRY_BEHIND"] != nil { Task { await behind() } }
        // Updates from a pretend GitHub, signed with a key made for the trial.
        if let commit, let github = ProcessInfo.processInfo.environment["ATLAS_TRY_FEED"], URL(string: github)?.host() == "127.0.0.1" {
            if updateGoesBack(settings: folder.appending(path: "settings").path(percentEncoded: false), commit: commit, bundle: Bundle.main.bundlePath) { exit(0) }
            // One that never gets as far as its window.
            if ProcessInfo.processInfo.environment["ATLAS_TRY_BREAKS"] == commit { exit(1) }
            engine.keepItself(Itself(app: "local.atlas.swift", commit: commit, written: written, bundle: Bundle.main.bundlePath, github: github, signedBy: ProcessInfo.processInfo.environment["ATLAS_TRY_FEED_KEY"]))
        }
        #endif
        if ProcessInfo.processInfo.environment["ATLAS_TRY_SOUND"] == "mute" { WatchFilm.isSilent = true }
        // To see changes arrive, at the pretend server on this Mac and nowhere else.
        engine.report(ProcessInfo.processInfo.environment["ATLAS_TRY_CHANGES"] != nil && URL(string: address)?.host() == "127.0.0.1")
        // Two trials know each other, on the pretend server of this Mac.
        #if os(iOS)
        if let name = ProcessInfo.processInfo.environment["ATLAS_TRY_CONNECT"], URL(string: address)?.host() == "127.0.0.1" { engine.connect(kind: device, name: name) }
        #endif
        let app = AppModel(engine: engine), shows = ProcessInfo.processInfo.environment["ATLAS_TRY_SHOWS"] ?? "now"
        app.readies = true
        if shows != "map" { LibraryModel.home = .library }
        Task {
            while app.stage != .signIn(app.session ?? Session(signed_in: false)) { try? await Task.sleep(for: .milliseconds(50)) }
            if shows == "sign-in" { return }
            guard await app.signIn(address: address, user: "trial", password: "trial") == nil else { return }
            var songs: [Song] = []
            for id in ProcessInfo.processInfo.environment["ATLAS_TRY_SONGS"]?.split(separator: ",").map(String.init) ?? ["s-1", "s-2", "s-5", "s-3"] { if let song: Song = try? await engine.ask("song", ["id": .text(id)]) { songs.append(song) } }
            // Not a sound goes out, or nothing is played.
            if ProcessInfo.processInfo.environment["ATLAS_TRY_SOUND"] == "mute" {
                let quiet = await app.player.ask("player_press", ["what": "volume", "to": 0])
                guard quiet, app.player.shown.volume.percent == 0 else { return app.record.note("trial: the volume is not at 0, so nothing is played") }
            }
            _ = await app.player.play(songs, at: 0)
            if !["bar", "map"].contains(shows) { app.openNow() }
            if shows == "alone" { app.press(.lyrics) }
            if let file = ProcessInfo.processInfo.environment["ATLAS_TRY_SCREEN"] { Task { await walk(app, file) } }
            #if os(iOS)
            if let file = ProcessInfo.processInfo.environment["ATLAS_TRY_STATE"] { Task { await tell(app, file) } }
            #endif
            #if os(macOS)
            if let file = ProcessInfo.processInfo.environment["ATLAS_TRY_WHOLE"] { await whole(app, file) }
            #if ATLAS_TRIAL
            if let file = ProcessInfo.processInfo.environment["ATLAS_TRY_CLICKS"] { Task { try? await Task.sleep(for: .seconds(4)); await Clicks.measure(app, file) } }
            #endif
            if let file = ProcessInfo.processInfo.environment["ATLAS_TRY_STATE"] { Task { await tell(app, file) } }
            if let file = ProcessInfo.processInfo.environment["ATLAS_TRY_FRAMES"] {
                try? await Task.sleep(for: .seconds(6))
                if shows == "map", let moves = ProcessInfo.processInfo.environment["ATLAS_TRY_MOVES"], let script = try? String(contentsOfFile: moves, encoding: .utf8) {
                    // What went wrong stands in the file, with what the map wrote down.
                    let came: String
                    do { came = try await app.map.view.callAsyncJavaScript("\(script)\nreturn JSON.stringify(await mapMoves())", contentWorld: .page) as? String ?? "" } catch { came = "\(error) \(app.map.record)" }
                    try? came.write(toFile: file, atomically: true, encoding: .utf8)
                    return
                }
                frames = Frames(file)
            }
            #endif
        }
        return app
    }

    /// Shows the screen whose name stands in a file, and the next one when that changes. For pictures.
    private static func walk(_ app: AppModel, _ file: String) async {
        var was = ""
        while true {
            try? await Task.sleep(for: .milliseconds(100))
            guard let name = try? String(contentsOfFile: file, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines), name != was else { continue }
            was = name
            let parts = name.split(separator: " ").map(String.init), of = parts.count > 1 ? parts[1] : ""
            switch parts.first ?? "" {
            case "now": app.openNow(); app.player.jump(to: 21); app.pressSmall(nil); if let side = Side(rawValue: of) { app.pressSmall(side) }
            case "settings": app.openSettings(); if let tab = SettingsModel.Tab(rawValue: of) { app.settings.turn(to: tab) }
            case "albums": app.library.goTo(.albums("newest"))
            case "loved": app.library.goTo(.loved)
            case "songs": app.library.goTo(.songs("title"))
            case "artists": app.library.goTo(.artists)
            case "album": app.library.goTo(.album(of))
            case "artist": app.library.goTo(.artist(of))
            case "playlist": app.library.goTo(.playlist(of))
            case "history": app.library.goTo(.history())
            case "search": app.library.typed = of
            case "explore-mix": app.library.goTo(.mix)
            case "thisday-page": app.library.goTo(.thisDay)
            case "lists": app.library.goTo(.playlists)
            case "play-mix": if let mix = app.library.mixOfDay { app.library.play(mix.mix, at: Int(of) ?? 0, from: mix.from) }
            case "imports": app.library.goTo(.imports)
            case "smart": app.library.goTo(.smart(of.isEmpty ? nil : of))
            case "vibe": app.library.goTo(.vibe(name.split(separator: " ", maxSplits: 1).count > 1 ? String(name.split(separator: " ", maxSplits: 1)[1]) : ""))
            case "chain": app.library.goTo(.chain(name.split(separator: " ", maxSplits: 1).count > 1 ? String(name.split(separator: " ", maxSplits: 1)[1]) : ""))
            case "person": app.library.goTo(.person(name.split(separator: " ", maxSplits: 1).count > 1 ? String(name.split(separator: " ", maxSplits: 1)[1]) : ""))
            case "review": app.library.goTo(.review(name.split(separator: " ", maxSplits: 1).count > 1 ? String(name.split(separator: " ", maxSplits: 1)[1]) : ""))
            case "soulseek": app.library.goTo(.soulseek(name.split(separator: " ", maxSplits: 1).count > 1 ? String(name.split(separator: " ", maxSplits: 1)[1]) : ""))
            case "thisday": await app.library.showThisDay()
            case "tray": if let tab = TrayPage.Tab(rawValue: of) { app.library.openInbox(tab) }
            case "news": if let last = NewRelease.all.map(\.release).max() { app.news.open(release: last) }
            case "room": app.openRoom()
            #if os(iOS)
            case "cable": app.room.isPlugged = { true }
            case "route": SoundRoute.shared.name = of.isEmpty ? nil : String(name.dropFirst(6))
            #endif
            case "down": app.library.here?.scroll.scrollTo(y: Double(of) ?? 600)
            case "shut": app.library.asks.answer(nil); app.news.shut()
            #if os(iOS)
            // What iOS tells of a call and of headphones, told by hand: the simulator has neither.
            case "call": tellSession(AVAudioSession.interruptionNotification, [AVAudioSessionInterruptionTypeKey: AVAudioSession.InterruptionType.began.rawValue])
            case "free": tellSession(AVAudioSession.interruptionNotification, [AVAudioSessionInterruptionTypeKey: AVAudioSession.InterruptionType.ended.rawValue, AVAudioSessionInterruptionOptionKey: of == "may" ? AVAudioSession.InterruptionOptions.shouldResume.rawValue : 0])
            case "unplug": tellSession(AVAudioSession.routeChangeNotification, [AVAudioSessionRouteChangeReasonKey: AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue])
            #endif
            case "press": app.player.press(of)
            case "devices": app.press(.devices)
            case "add": if let song = app.library.here?.songs.first { app.library.addToPlaylist([song]) }
            // A Mac that has a newer one for this phone, as it would say so. "mac open" opens the box too, "mac on" is how it goes on.
            case "mac":
                var mac = ConnectModel.Device(device: "mac-0001", here: true, name: "MacBook Pro Canary", kind: "mac", takes: of == "cable" ? [] : ["bring"])
                mac.app = .of(About(brings: Build(commit: "new", written: 2, version: "0.2.0", number: 10), phones: of == "on" ? ["me"  : .init(state: "installs")] : [:]))
                app.updates.heard(.init(me: "me", on: true, devices: [mac]), commit: "old", written: 1)
                if ["open", "cable"].contains(of) { app.asksForUpdate() }
            case "foot": app.closeNow()
            case "control": if let one = app.connect.others.first(where: { $0.isHere && $0.song != nil }) { app.connect.control(one.id) }
            case "theirs": app.barPlayer.press(of)
            case "here": if let one = app.connect.others.first(where: { $0.isHere && $0.song != nil }) { Task { await app.connect.bring(one.id) } }
            case "back": app.connect.back()
            #if os(macOS)
            case "key": await app.updates.keep(key: of)
            case "check": await app.updates.check()
            case "restart": app.updates.restart()
            case "quit": NSApplication.shared.terminate(nil)
            #endif
            case "video": Task { if of == "off" { await app.watch.close() } else if let song: Song = try? await app.player.engine.ask("song", ["id": .text(of)]) { await app.watch.open(song, from: nil) } }
            case "menu": if let song = app.player.song { app.library.addToPlaylist([song]) }
            case let tab: if let tab = Tab(rawValue: tab) { app.library.goTo(tab.place) }
            }
        }
    }

    #if os(iOS)
    private static func tellSession(_ name: Notification.Name, _ told: [String: UInt]) { NotificationCenter.default.post(name: name, object: nil, userInfo: told) }

    /// Five times a second how the song stands, and under it the log.
    private static func tell(_ app: AppModel, _ file: String) async {
        var said: [String] = []
        while !Task.isCancelled {
            said.append(String(format: "%.1f %@ %.2f", Date.now.timeIntervalSince1970, app.player.shown.goes ? "goes" : "stands", app.player.at) + (app.watch.on == nil ? "" : String(format: ", video %@ %.2f", app.watch.film.goes ? "goes" : "stands", app.watch.film.at)))
            if !app.library.line.up { said[said.count - 1] += ", no line" }
            try? (said + ["----"] + app.record.lines).joined(separator: "\n").write(toFile: file, atomically: true, encoding: .utf8)
            try? await Task.sleep(for: .milliseconds(200))
        }
    }
    #endif

    #if os(macOS)
    private static var frames: Frames?

    /// Keeps the app's windows behind the wallpaper, where they are in nobody's way, and the app out of the Dock.
    private static func behind() async {
        for _ in 0..<600 {
            NSApplication.shared.setActivationPolicy(.accessory)
            for window in NSApplication.shared.windows { window.level = NSWindow.Level(Int(CGWindowLevelForKey(.desktopWindow)) - 1) }
            try? await Task.sleep(for: .milliseconds(20))
        }
    }

    /// Twice a second, whether the window is on show and the song goes: a line for each, with the time.
    private static func tell(_ app: AppModel, _ file: String) async {
        var said = ""
        while !Task.isCancelled {
            let seen = NSApplication.shared.windows.contains { $0.occlusionState.contains(.visible) }
            said += "\(Date.now.timeIntervalSince1970) \(seen ? 1 : 0) \(app.player.shown.goes ? 1 : 0) \(Glass.shared?.drawn ?? 0) \(app.updates.stand.state)\n"
            try? said.write(toFile: file, atomically: true, encoding: .utf8)
            try? await Task.sleep(for: .milliseconds(500))
        }
    }

    /// Gives the app's own window the whole screen and takes it back, behind the wallpaper where nobody sees it, and writes
    /// down how it stood each time: its frame, its style, and whether it can have the keyboard.
    private static func whole(_ app: AppModel, _ file: String) async {
        guard let window = app.screen.window else { return }
        window.level = NSWindow.Level(Int(CGWindowLevelForKey(.desktopWindow)) - 1)
        var said = ""
        func say(_ when: String) { said += "\(when): \(window.frame) of \(window.screen?.frame ?? .zero), style \(window.styleMask.rawValue), keyboard \(window.canBecomeKey), content \(window.contentView?.frame ?? .zero), \(type(of: window))\n" }
        say("before")
        for on in [true, false] {
            app.screen.take(on)
            say("at once")
            try? await Task.sleep(for: .seconds(2))
            say(on ? "whole" : "after")
        }
        try? said.write(toFile: file, atomically: true, encoding: .utf8)
    }

    /// Writes down when each frame came, for 30 seconds.
    @MainActor private final class Frames: NSObject {
        private var came: [Double] = []
        private let file: String
        private var link: CADisplayLink?

        init(_ file: String) {
            self.file = file
            super.init()
            link = NSApplication.shared.windows.first { $0.isVisible }?.displayLink(target: self, selector: #selector(step))
            link?.add(to: .main, forMode: .common)
        }

        @objc private func step(_ link: CADisplayLink) {
            came.append(CACurrentMediaTime() * 1000)
            guard came[came.count - 1] - came[0] > 30000 else { return }
            link.invalidate()
            try? JSONEncoder().encode(came).write(to: URL(filePath: file))
            #if ATLAS_TRIAL
            let held = Probe.took.filter { $0.at >= came[0] }.map { String(format: "%.2f s  %@ %.1f ms", ($0.at - came[0]) / 1000, $0.what, $0.ms) }
            try? held.joined(separator: "\n").write(toFile: file + ".held.txt", atomically: true, encoding: .utf8)
            #endif
        }
    }
    #endif

    private final class Forgets: Keychain {
        private let kept = OSAllocatedUnfairLock(initialState: [String: String]())
        func peek(account: String) throws -> String? { kept.withLock { $0[account] } }
        func read(account: String) throws -> String? { kept.withLock { $0[account] } }
        func write(account: String, secret: String) throws { kept.withLock { $0[account] = secret } }
        func remove(account: String) throws { kept.withLock { $0[account] = nil } }
    }
    #endif
}
