import Foundation
import Observation

/// What is kept on this device because the listener asked for it, as Opus at 320, and which way a song comes that is not.
/// The engine fetches and keeps; this says what is wanted, and which line there is.
@MainActor @Observable
final class Downloads {
    enum Kind: String, Codable, Sendable { case song, album, artist, playlist }

    struct Told: Decodable, Equatable, Sendable {
        struct Want: Decodable, Equatable, Sendable, Identifiable {
            var kind: Kind
            var id: String
            var name: String
            /// How many songs it has, and how many of them are here.
            var songs: Int
            var here: Int
        }
        var wants: [Want] = []
        /// The songs that are here.
        var songs: Set<String> = []
        /// The albums all of whose songs are here, by themselves or with their artist.
        var albums: Set<String> = []
        var bytes = 0.0
        /// Why it does not go on.
        var trouble: String?

        func want(_ kind: Kind, _ id: String) -> Want? { wants.first { $0.kind == kind && $0.id == id } }
        var waits: Int { wants.reduce(0) { $0 + $1.songs - $1.here } }
    }

    /// None as long as the engine does not know downloads: then nothing of them is on show.
    private(set) var told: Told?
    private(set) var reach = Reach.none
    /// The list of all that is here is up, over the Settings.
    var listIsUp = false
    /// What was answered for each Wi-Fi.
    private(set) var answers: [String: Form] { didSet { kept.set(answers.mapValues(\.rawValue), forKey: "ways") } }
    /// Whether songs may be downloaded where data costs.
    var overCellular: Bool { didSet { kept.set(overCellular, forKey: "download-cellular"); tellWay() } }

    @ObservationIgnored var say: (String) -> Void = { _ in }
    /// Asks FLAC or Opus. None when the box was put away.
    @ObservationIgnored var asks: () async -> Form? = { nil }
    @ObservationIgnored var changed: () -> Void = {}
    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let kept: UserDefaults
    @ObservationIgnored private var watch: ReachWatch?
    @ObservationIgnored private var follows: Task<Void, Never>?
    /// The Wi-Fi that was asked about since it was joined.
    @ObservationIgnored private var asked: String?

    init(engine: Engine, kept: UserDefaults = .standard) {
        (self.engine, self.kept) = (engine, kept)
        answers = (kept.dictionary(forKey: "ways") as? [String: String] ?? [:]).compactMapValues(Form.init)
        overCellular = kept.bool(forKey: "download-cellular")
    }

    /// From the sign-in on. Without the engine's part it stays away.
    func begins() async {
        await look()
        guard told != nil, watch == nil else { return }
        // Without any line nothing changes, and what is here has to play all the same.
        tellWay()
        // A backup has the list of what is wanted. The songs come again by it.
        var songs = engine.downloads, away = URLResourceValues()
        away.isExcludedFromBackup = true
        try? songs.setResourceValues(away)
        watch = ReachWatch { [weak self] in self?.isOn($0) }
    }

    // MARK: The way

    var way: Form { reach.way(answers).way }

    func isOn(_ reach: Reach) {
        guard reach != self.reach else { return }
        self.reach = reach
        if case .wifi = reach {} else { asked = nil }
        tellWay()
        askWay()
    }

    /// Once for each Wi-Fi that is new. Who puts the box away is asked again the next time it is joined.
    private func askWay() {
        guard case .wifi(let mark) = reach, reach.way(answers).asks, asked != mark else { return }
        asked = mark
        Task { if let way = await asks() { answer(way, for: mark) } }
    }

    /// The answer for the Wi-Fi there is now.
    func answer(_ way: Form) { if case .wifi(let mark) = reach { answer(way, for: mark) } }

    private func answer(_ way: Form, for mark: String) {
        answers[mark] = way
        tellWay()
    }

    private func tellWay() {
        Task { [way, mayFetch] in
            do throws(Because) { _ = try await engine.ask("download_way", ["way": .text(way.rawValue), "fetches": .yes(mayFetch)], as: Json.self) } catch { engine.note("downloads: the way could not be told: \(error.why)") }
        }
    }

    // MARK: What is wanted

    /// Wanted, or no longer.
    func press(_ kind: Kind, _ id: String, _ name: String) {
        let isWanted = told?.want(kind, id) != nil
        Task {
            do throws(Because) {
                take(try await engine.ask(isWanted ? "download_remove" : "download_add", ["kind": .text(kind.rawValue), "id": .text(id), "name": .text(name)]))
                say(isWanted ? "\(name) is no longer kept on this device." : mayFetch ? "\(name) is being downloaded." : "\(name) is downloaded once you are on Wi-Fi.")
                follow()
            } catch { say(error.why) }
        }
    }

    private var mayFetch: Bool { if case .wifi = reach { true } else { overCellular } }

    func look() async { if let now: Told = try? await engine.ask("downloads") { take(now) } }

    private func take(_ now: Told) {
        guard now != told else { return }
        let more = now.songs != told?.songs
        told = now
        if more { changed() }
        follow()
    }

    /// Looks on for as long as something is on its way.
    private func follow() {
        guard follows == nil, (told?.waits ?? 0) > 0 else { return }
        follows = Task { [weak self] in
            while !Task.isCancelled, (self?.told?.waits ?? 0) > 0 {
                try? await Task.sleep(for: .seconds(1.5))
                await self?.look()
            }
            self?.follows = nil
        }
    }

    /// The sign and the words of the key on a page.
    func key(_ kind: Kind, _ id: String) -> (sign: String, words: String) {
        guard let want = told?.want(kind, id) else { return ("download", told?.albums.contains(id) == true ? "Downloaded with something else. Press to keep it by itself too" : "Download") }
        return want.here >= want.songs ? ("here", "Downloaded. Press to take it off this device") : ("coming", "\(want.here) of \(want.songs) downloaded. Press to stop")
    }
}
