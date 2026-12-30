import AtlasBridge
import AppKit
import Testing
import os
@testable import AtlasKit

/// The pretend server (`shared/examples/pretend.rs`), for as long as a test holds it. It stops when its input closes.
final class Server: @unchecked Sendable {
    let address: String
    private let process = Process()
    private let input = Pipe()

    /// `moves`: the albums whose covers move, and how they come (`shared/examples/parts/moves.rs`).
    /// `videos`: the songs with a music video, and how it is (`shared/examples/parts/videos.rs`).
    /// `waits`: milliseconds before each answer. `englishWaits`: how often the English is still to be made.
    /// `bundles`: two playlists asked for songs, the second for so many (`shared/examples/parts/tray.rs`).
    /// `thisDay`: today's date has listens in other years.
    init(moves: String = "", videos: String = "", waits: Int = 0, englishWaits: Int = 0, bundles: Int? = nil, thisDay: Bool = true) throws {
        let swift = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let output = Pipe()
        process.executableURL = swift.deletingLastPathComponent().appending(path: "shared/target/release/examples/pretend")
        process.arguments = [swift.appending(path: "build/songs").path()]
        process.environment = ProcessInfo.processInfo.environment.merging(["PRETEND_MOVES": moves, "PRETEND_VIDEOS": videos, "PRETEND_ENGLISH_WAITS": "\(englishWaits)", "PRETEND_WAIT": "\(waits)", "PRETEND_THIS_DAY": thisDay ? "" : "none", "PRETEND_BUNDLES": bundles.map(String.init) ?? ""]) { $1 }
        process.standardInput = input
        process.standardOutput = output
        try process.run()
        address = String(decoding: output.fileHandleForReading.availableData, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// As when the line is gone.
    func stop() {
        try? input.fileHandleForWriting.close()
        process.waitUntilExit()
    }

    deinit { stop() }
}

/// A keychain that is not the Mac's.
final class PretendKeychain: Keychain {
    let kept = OSAllocatedUnfairLock(initialState: [String: String]())
    func peek(account: String) throws -> String? { kept.withLock { $0[account] } }
    func read(account: String) throws -> String? { kept.withLock { $0[account] } }
    func write(account: String, secret: String) throws { kept.withLock { $0[account] = secret } }
    func remove(account: String) throws { kept.withLock { $0[account] = nil } }
}

/// One app, with folders of its own that go when it does.
final class Bench: Sendable {
    let folder: URL
    let keychain = PretendKeychain()
    let engine: Engine

    /// All in one place, emptied when the tests begin: an engine that is let go of may still write for a moment.
    private static let place: URL = {
        let place = FileManager.default.temporaryDirectory.appending(path: "atlas-swift-tests")
        try? FileManager.default.removeItem(at: place)
        return place
    }()

    /// `ATLAS_LOOK=new swift test --filter PictureTests` takes every picture in the new look, today's pages beside it in theirs.
    static let isNewLook = ProcessInfo.processInfo.environment["ATLAS_LOOK"] == "new"

    init() {
        folder = Self.place.appending(path: UUID().uuidString)
        engine = Engine(.init(settings: folder.appending(path: "settings"), cache: folder.appending(path: "cache"), version: "test", silent: true), keychain: keychain)
    }

    deinit { try? FileManager.default.removeItem(at: folder) }

    func signIn(_ server: Server) async throws -> Session {
        // Most tests begin in the library. The map is on show where a test goes there.
        await MainActor.run {
            LibraryModel.home = .library
            if Self.isNewLook { Refresh.startsOn() }
        }
        return try await engine.ask("sign_in", ["address": .text(server.address), "user": "joey", "password": "sesame-7"])
    }

    func song(_ id: String) async throws -> Song { try await engine.ask("song", ["id": .text(id)]) }
    func songs(_ ids: [String]) async throws -> [Song] {
        var songs: [Song] = []
        for id in ids { songs.append(try await song(id)) }
        return songs
    }
}

/// Tests that use the mouse go one after the other: a program has one, and the windows of two tests would mix up their presses.
struct Mouse: TestTrait, TestScoping {
    private actor Turn {
        private var taken = false, waiting: [CheckedContinuation<Void, Never>] = []
        func take() async { if taken { await withCheckedContinuation { waiting.append($0) } } else { taken = true } }
        func give() { if waiting.isEmpty { taken = false } else { waiting.removeFirst().resume() } }
    }
    private static let turn = Turn()

    func provideScope(for test: Test, testCase: Test.Case?, performing function: @Sendable () async throws -> Void) async throws {
        await Self.turn.take()
        do { try await function() } catch {
            await Self.turn.give()
            throw error
        }
        await Self.turn.give()
    }
}
extension Trait where Self == Mouse { static var mouse: Mouse { Mouse() } }

/// Waits until something is so, and fails when it takes too long.
@MainActor func until(_ what: String, within: Double = 15, _ isSo: () -> Bool) async throws {
    let began = Date.now
    while !isSo() {
        try #require(Date.now.timeIntervalSince(began) < within, "waited \(within) s for \(what)")
        try await Task.sleep(for: .milliseconds(10))
    }
}

/// Goes to a page and waits for it.
@MainActor func show(_ place: Place, _ app: AppModel) async throws {
    app.library.go(place)
    try await until("the page") { app.library.here?.place == place && app.library.here?.isDrawn == true }
}

/// The playlists, when they are on show.
@MainActor func lists(_ app: AppModel) -> ListsPage? { if case .lists(let told)? = app.library.here?.content { told } else { nil } }

/// Presses a key of the keyboard, and tells whether the app took it.
@MainActor func pressKey(_ app: AppModel, _ code: UInt16, _ letters: String = "", _ flags: NSEvent.ModifierFlags = [], again: Bool = false) -> Bool {
    KeyWatch.took(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: 0, context: nil, characters: letters, charactersIgnoringModifiers: letters, isARepeat: again, keyCode: code)!, app)
}
