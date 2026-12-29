import AtlasBridge
import Foundation

/// Why something did not work: a sentence to show.
public struct Because: Error, Equatable, CustomStringConvertible {
    public let why: String
    public init(why: String) { self.why = why.here }
    public var description: String { why }
}

extension String {
    /// The engine speaks of "this computer". An iPhone and an iPad are none.
    var here: String {
        #if os(iOS)
        replacing("this computer", with: "this device")
        #else
        self
        #endif
    }
}

/// What changed by itself on the Rust side.
enum Told: Sendable {
    case player(News)
    case autoplayFailed(String)
    /// How the app's own updates stand.
    case update(Updates.Stand)
    /// What the listener's devices play.
    case connect(ConnectModel.List)
    /// Another device pressed something while a music video is on show here.
    case videoPress(String, Double?)
    /// A phone asks this Mac for the new ATLAS.
    case bring(String)
}

/// The Rust side, as Swift asks it. Every question may wait for the network or the disk, so each is asked on a thread of
/// its own kind and never on the main one. Answers are read there too: the main thread gets values, not JSON.
public final class Engine: Sendable {
    @MainActor private var notes: (String) -> Void = { _ in }
    public struct Setup: Sendable {
        public var settings: URL
        public var cache: URL
        public var version: String
        /// Every song goes to a device that makes no sound.
        public var silent: Bool

        public init(settings: URL, cache: URL, version: String, silent: Bool = false) {
            (self.settings, self.cache, self.version, self.silent) = (settings, cache, version, silent)
        }
    }

    /// What changes by itself, in the order it was told. For one listener.
    let told: AsyncStream<Told>

    /// Where the files are that were fetched, and those the listener wants kept.
    let cache: URL, downloads: URL
    private let bridge: Bridge
    private let asks = DispatchQueue(label: "atlas.asks", qos: .userInitiated, attributes: .concurrent)
    /// The player's keys, one after the other: two turns of the dial must arrive in the order they were made. For that a
    /// question must also stand in line before whoever asks it lets go: `nonisolated(nonsending)` below.
    private let presses = DispatchQueue(label: "atlas.presses", qos: .userInteractive)

    public init(_ setup: Setup, keychain: any Keychain) {
        let (told, tells) = AsyncStream<Told>.makeStream()
        self.told = told
        (cache, downloads) = (setup.cache, setup.settings.appending(path: "downloads/songs"))
        let places = Places(settings: setup.settings.path(percentEncoded: false), cache: setup.cache.path(percentEncoded: false), client: "Atlas Swift", version: setup.version, silent: setup.silent)
        bridge = Bridge(places: places, keychain: keychain, listener: Ear(tells: tells))
    }

    private static let inOrder: Set = ["player_press", "player_shuffle", "player_other", "player_switch"]

    /// Asks by name, as the pages of today's app do. The names are in `shared/src/commands.rs`.
    nonisolated(nonsending) public func ask<Answer: Decodable & Sendable>(_ what: String, _ with: Json = [:], as: Answer.Type = Answer.self) async throws(Because) -> Answer {
        try await on(Self.inOrder.contains(what) ? presses : asks) { [bridge] in
            let answer = try bridge.ask(what: what, with: JSONEncoder().encode(with))
            return try JSONDecoder().decode(Answer.self, from: answer)
        }
    }

    /// Writes something into the Log.
    @MainActor var note: (String) -> Void {
        get { notes }
        set { notes = newValue }
    }

    /// Asks for something the app can do without. When it can't be had, only the Log says why, after `words`.
    @MainActor func tried<Answer: Decodable & Sendable>(_ what: String, _ with: Json = [:], as: Answer.Type = Answer.self, or words: String) async -> Answer? {
        do throws(Because) { return try await ask(what, with) } catch {
            notes("\(words) \(error.why)")
            return nil
        }
    }

    /// The same, and the answer as it came: for the map, which reads its songs itself.
    func words(_ what: String, _ with: Json = [:]) async throws(Because) -> String {
        try await on(asks) { [bridge] in String(decoding: try bridge.ask(what: what, with: JSONEncoder().encode(with)), as: UTF8.self) }
    }

    /// A picture, or a part of a song or a video, by its path: "/cover/al-1/400".
    public func media(_ path: String, range: String? = nil) async throws(Because) -> Media {
        try await on(asks) { [bridge] in
            let answer = bridge.media(path: path, range: range)
            guard answer.status == 200 || answer.status == 206 else { throw Because(why: String(decoding: answer.body, as: UTF8.self)) }
            return answer
        }
    }

    /// Keeps a font or a picture that was chosen by hand, on this computer. The answer is the name it is kept under.
    func keepPick(font: Bool, name: String, bytes: Data) async throws(Because) -> String {
        struct Kept: Decodable { let f: String }
        // The engine reads names as a page sends them.
        let name = name.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? ""
        return try await on(asks) { [bridge] in try JSONDecoder().decode(Kept.self, from: bridge.keepPick(font: font, name: name, bytes: bytes)).f }
    }

    /// No music video is on show any more: nothing more of it is fetched.
    func videoOver() { asks.async { [bridge] in bridge.videoOver() } }

    /// Whether plays, hearts and changes to playlists go out. Off until it is switched on.
    public func report(_ on: Bool) { bridge.report(on: on) }

    /// Has the app keep itself up to date from now on.
    /// Has this device seen by the others, and what it is called there until it gets another name.
    func connect(kind: String, name: String) {
        asks.async { [bridge] in try? bridge.connect(kind: kind, computer: name) }
    }
    /// The app closes: the others see it as away at once.
    func connectBye() { bridge.connectBye() }
    /// Whether a music video is on show: it takes what another device presses.
    func videoOn(_ on: Bool) { bridge.videoOn(on: on) }

    func keepItself(_ itself: Itself) { bridge.keepItself(itself: itself) }

    /// This app works: it is far enough to show its window.
    func updateAlive() { asks.async { [bridge] in bridge.updateAlive() } }

    /// The very last thing: a new app that is ready takes this one's place. With `again` it then opens.
    func updateClose(again: Bool) { bridge.updateClose(again: again) }

    /// Writes the queue down. For the last moment before the app goes, so it waits.
    public func save() { try? bridge.save() }

    nonisolated(nonsending) private func on<Answer: Sendable>(_ queue: DispatchQueue, _ what: @escaping @Sendable () throws -> Answer) async throws(Because) -> Answer {
        let answer: Result<Answer, Because> = await withCheckedContinuation { goesOn in
            queue.async {
                goesOn.resume(returning: Result { try what() }.mapError { why in
                    switch why {
                    case let why as Because: why
                    case Refusal.Because(let why): Because(why: why)
                    default: Because(why: "The answer could not be read: \(why).")
                    }
                })
            }
        }
        return try answer.get()
    }
}

/// Hears the engine, on the engine's own threads.
private final class Ear: Listener {
    let tells: AsyncStream<Told>.Continuation
    init(tells: AsyncStream<Told>.Continuation) { self.tells = tells }
    deinit { tells.finish() }

    func hears(name: String, news: Data) {
        switch name {
        case "player": if let news = try? JSONDecoder().decode(News.self, from: news) { tells.yield(.player(news)) }
        case "autoplay-failed": if let why = try? JSONDecoder().decode(String.self, from: news) { tells.yield(.autoplayFailed(why)) }
        case "update": if let stand = try? JSONDecoder().decode(Updates.Stand.self, from: news) { tells.yield(.update(stand)) }
        case "video-press": if case .object(let words)? = try? JSONDecoder().decode(Json.self, from: news), case .text(let press)? = words["press"] {
            if case .number(let seconds)? = words["seconds"] { tells.yield(.videoPress(press, seconds)) } else { tells.yield(.videoPress(press, nil)) }
        }
        case "bring": if case .object(let words)? = try? JSONDecoder().decode(Json.self, from: news), case .text(let to)? = words["to"] { tells.yield(.bring(to)) }
        case "connect": if let list = try? JSONDecoder().decode(ConnectModel.List.self, from: news) { tells.yield(.connect(list)) }
        default: break
        }
    }
}
