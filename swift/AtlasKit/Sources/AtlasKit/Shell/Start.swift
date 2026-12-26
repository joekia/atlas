import Foundation
import os
import SwiftUI

/// Where the app's things are, and how it starts. Its folders and its keychain go by its own identifier, never by those of
/// today's app.
@MainActor
public enum Start {
    public static let name = "local.atlas.swift"

    /// The app as Joey uses it, or a trial of it when `ATLAS_TRY` has the address of the pretend server.
    public static func app() -> AppModel {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
        #if DEBUG || ATLAS_TRIAL
        if let address = ProcessInfo.processInfo.environment["ATLAS_TRY"] { return trial(address, version) }
        #endif
        let engine = Engine(.init(settings: .applicationSupportDirectory.appending(path: name), cache: .cachesDirectory.appending(path: name), version: version), keychain: SystemKeychain(service: name))
        return AppModel(engine: engine)
    }

    #if DEBUG || ATLAS_TRIAL
    /// Plays the pretend server's songs to a device that makes no sound (with `ATLAS_TRY_SOUND`, to the Mac's own). It has a folder of its own that is thrown away, and
    /// a keychain that is only in its memory. `ATLAS_TRY_SHOWS` says what is on show: "bar", "now" or "alone".
    private static func trial(_ address: String, _ version: String) -> AppModel {
        let folder = FileManager.default.temporaryDirectory.appending(path: "atlas-trial-\(ProcessInfo.processInfo.processIdentifier)")
        let engine = Engine(.init(settings: folder.appending(path: "settings"), cache: folder.appending(path: "cache"), version: version, silent: ProcessInfo.processInfo.environment["ATLAS_TRY_SOUND"] == nil), keychain: Forgets())
        let app = AppModel(engine: engine), shows = ProcessInfo.processInfo.environment["ATLAS_TRY_SHOWS"] ?? "now"
        Task {
            while app.stage != .signIn(app.session ?? Session(signed_in: false)) { try? await Task.sleep(for: .milliseconds(50)) }
            guard await app.signIn(address: address, user: "trial", password: "trial") == nil else { return }
            var songs: [Song] = []
            for id in ["s-1", "s-2", "s-5", "s-3"] { if let song: Song = try? await engine.ask("song", ["id": .text(id)]) { songs.append(song) } }
            _ = await app.player.play(songs, at: 0)
            if shows != "bar" { app.openNow() }
            if shows == "alone" { app.press(.lyrics) }
            #if os(macOS)
            try? await Task.sleep(for: .seconds(5))
            if let file = ProcessInfo.processInfo.environment["ATLAS_TRY_STATE"] {
                let seen = NSApplication.shared.windows.contains { $0.occlusionState.contains(.visible) }
                try? "{\"on_show\": \(seen), \"playing\": \(app.player.shown.goes)}".write(toFile: file, atomically: true, encoding: .utf8)
            }
            if let file = ProcessInfo.processInfo.environment["ATLAS_TRY_FRAMES"] {
                try? await Task.sleep(for: .seconds(1))
                frames = Frames(file)
            }
            #endif
        }
        return app
    }

    #if os(macOS)
    /// With `ATLAS_TRY_BEHIND` the window stays under all others from its first moment.
    public struct Behind: NSViewRepresentable {
        public init() {}
        public final class Place: NSView {
            public override func viewWillMove(toWindow window: NSWindow?) {
                super.viewWillMove(toWindow: window)
                if ProcessInfo.processInfo.environment["ATLAS_TRY_BEHIND"] != nil { window?.level = NSWindow.Level(NSWindow.Level.normal.rawValue - 1) }
            }
        }
        public func makeNSView(context: Context) -> Place { Place() }
        public func updateNSView(_ view: Place, context: Context) {}
    }

    private static var frames: Frames?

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
