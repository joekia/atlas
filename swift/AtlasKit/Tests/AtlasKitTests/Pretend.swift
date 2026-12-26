import AtlasBridge
import Foundation
import os
@testable import AtlasKit

/// The pretend server (`shared/examples/pretend.rs`), for as long as a test holds it. It stops when its input closes.
final class Server: @unchecked Sendable {
    let address: String
    private let process = Process()
    private let input = Pipe()

    /// `moves`: the albums whose covers move, and how they come (`shared/examples/parts/moves.rs`).
    /// `videos`: the songs with a music video, and how it is (`shared/examples/parts/videos.rs`).
    init(moves: String = "", videos: String = "") throws {
        let swift = URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let output = Pipe()
        process.executableURL = swift.deletingLastPathComponent().appending(path: "shared/target/release/examples/pretend")
        process.arguments = [swift.appending(path: "build/songs").path()]
        process.environment = ProcessInfo.processInfo.environment.merging(["PRETEND_MOVES": moves, "PRETEND_VIDEOS": videos]) { $1 }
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

    init() {
        folder = Self.place.appending(path: UUID().uuidString)
        engine = Engine(.init(settings: folder.appending(path: "settings"), cache: folder.appending(path: "cache"), version: "test", silent: true), keychain: keychain)
    }

    deinit { try? FileManager.default.removeItem(at: folder) }

    func signIn(_ server: Server) async throws -> Session {
        // Most tests begin in the library. The map is on show where a test goes there.
        await MainActor.run { LibraryModel.home = .library }
        return try await engine.ask("sign_in", ["address": .text(server.address), "user": "joey", "password": "sesame-7"])
    }
}
