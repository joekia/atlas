import Observation
import SwiftUI

/// Covers that move. The large ones: one at a time, of the song that plays, on Now playing, or the album's own, on its page.
/// And the small ones: every other cover, while it can be seen.
///
/// The still cover is there first and stays. A large video is tens of MB, and only shown once all of it is here. When that
/// takes more than a moment the small one of the same cover moves in its place, and the large one takes over where that one
/// has come to. Nothing moves for someone who has asked their system for less motion.
@MainActor @Observable
final class MovingModel {
    /// Where a cover is to move, of which album, and whether it moves now or rests where it is.
    struct Wish: Equatable { var place: MovingFilm.Place, of: String, goes: Bool }

    /// How long things take, in seconds. The tests have less time.
    struct Times {
        /// How long it takes to come and to go, how long a cover is on show before its moving one is asked for (songs that
        /// are skipped through ask for nothing), and how long the large one has before the small one is asked for.
        var comes = 0.9, goes = 0.7, waits = 0.35, soon = 0.25
        /// A large one with no picture has the small one asked for after so long. After so much more it is given up.
        var none = 3.0, givesUp = 20.0
        /// One that could not be fetched is asked for again after so long.
        var again = 20.0
        /// One that plays and stands at the same picture is given up after so long.
        var stands = 4.0
        /// How far ahead of the small one the large one is made ready.
        var ahead = 0.6
        /// Small ones: how long a cover is in sight before.
        var small = 0.16
    }
    @ObservationIgnored var times = Times()

    /// The large ones on show: one, or two while one takes over or goes.
    private(set) var films: [MovingFilm] = []
    /// What went wrong, for the record.
    @ObservationIgnored private(set) var record: [String] = []

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let folder: URL
    init(engine: Engine) {
        self.engine = engine
        folder = engine.cache.appending(path: "moving-v2")
    }

    // MARK: The large ones

    @ObservationIgnored private var wish: Wish?
    @ObservationIgnored private var place: MovingFilm.Place?
    @ObservationIgnored private var of = ""
    /// The one on show, and the small one it takes over from.
    @ObservationIgnored private(set) var picture: MovingFilm?
    @ObservationIgnored private var under: MovingFilm?
    /// Counts the covers. `comes`: the large one of this turn is on its way.
    @ObservationIgnored private var turn = 0
    @ObservationIgnored private(set) var comes = false
    @ObservationIgnored private var waits: Task<Void, Never>?
    var isCalm = false { didSet { if isCalm != oldValue { follow(asked); tendSoon() } } }
    @ObservationIgnored private var asked: Wish?
    /// How it stands, in words, for a test that waits in vain.
    var stands: String { "asked \(String(describing: asked)), wish \(String(describing: wish)), of \(of), turn \(turn), comes \(comes), waits \(waits != nil), films \(films.map { "\($0.name) \($0.isReady) \($0.isIn)" }), record \(record)" }

    /// Called when something else is on show, plays, or stops playing.
    func follow(_ wish: Wish?) {
        asked = wish
        self.wish = wish.flatMap { wish in
            // One that has begun stays while the music is paused. None begins then.
            if isCalm || (!wish.goes && !(place == wish.place && of == wish.of)) { return nil }
            return wish
        }
        if isCalm, wish != nil { noteOnce("moving covers: they stand still, because this computer asks for less motion.") }
        hold()
        guard waits == nil else { return }
        waits = Task {
            try? await Task.sleep(for: .seconds(times.waits))
            waits = nil
            takeTurn()
        }
    }

    private func hold() {
        // The one of the song that plays goes with the music. On an album's page it always does.
        let goes = place == .page || asked?.goes ?? true
        for film in [picture, under] { film?.goes = goes }
    }

    private func takeTurn() {
        guard wish?.place != place || (wish?.of ?? "") != of else { return }
        if let wish, wish.of == of, picture != nil || comes {
            // The same cover has another place now. The video goes there as it is.
            place = wish.place
            for film in [picture, under] { film?.place = wish.place }
            return hold()
        }
        if let under { away(under) }
        if let picture { fade(picture) }
        turn += 1
        (place, of, picture, under, comes) = (wish?.place, wish?.of ?? "", nil, nil, wish != nil)
        if let wish { Task { await fetch(wish.of, turn) } }
    }

    private enum Got: Equatable { case file(String), none, failed }
    private func ask(_ what: String, _ with: Json) async -> Got {
        do throws(Because) {
            let file: String? = try await engine.ask(what, with)
            return file.map(Got.file) ?? .none
        } catch {
            noteOnce("moving cover: \(error.why)")
            return .failed
        }
    }

    private func fetch(_ of: String, _ mine: Int) async {
        var small = false
        func askSmall() {
            guard !small, turn == mine, picture == nil else { return }
            small = true
            Task { if case .file(let file) = await ask("moving_small", ["id": .text(of)]), turn == mine { _ = await put(file, isLarge: false, mine) } }
        }
        let large = Task { await ask("moving_cover", ["id": .text(of)]) }
        // The small one is asked for when the large one is not here soon.
        let late = Task {
            try? await Task.sleep(for: .seconds(times.soon))
            guard !Task.isCancelled else { return }
            askSmall()
            await sayHowFar(mine)
        }
        let began = Date.now
        var got = await large.value
        late.cancel()
        if Date.now.timeIntervalSince(began) > 5, case .file = got, turn == mine { note("moving cover: all of it is here after \(Int(Date.now.timeIntervalSince(began).rounded())) s.") }
        if got == .failed { askSmall() }
        // What came of it so far is kept, so asking again goes on from there.
        while got == .failed, turn == mine {
            try? await Task.sleep(for: .seconds(times.again))
            if turn == mine { got = await ask("moving_cover", ["id": .text(of)]) }
        }
        // One that can't be played was damaged on this computer: the small one moves instead, and the large one is fetched
        // anew, once.
        for tries in 0..<2 {
            guard case .file(let file) = got, turn == mine else { break }
            let none = Task {
                try? await Task.sleep(for: .seconds(times.none))
                if !Task.isCancelled { askSmall() }
            }
            let moves = await put(file, isLarge: true, mine)
            none.cancel()
            if moves {
                guard turn == mine, let film = picture else { return }
                comes = false
                // It may still break off further on.
                while turn == mine, film.broke == nil { try? await Task.sleep(for: .seconds(1)) }
                guard turn == mine, picture === film else { return }
                note("moving cover: \(file) broke off at \(film.at.formatted(.number.precision(.fractionLength(1)))) s: \(film.broke ?? "")")
                (picture, comes) = (nil, true)
                away(film)
            }
            small = small && picture != nil
            askSmall()
            if tries == 1 { break }
            note("moving cover: \(file) is fetched anew.")
            got = await ask("moving_anew", ["file": .text(file)])
        }
        if turn == mine { comes = false }
    }

    /// Puts a video over the still cover. False when it can't be played, or plays and stands still.
    private func put(_ file: String, isLarge: Bool, _ mine: Int) async -> Bool {
        guard let film = await ready(file, of) else { return false }
        if isLarge, turn == mine, let small = picture { await meet(film, small) }
        guard turn == mine, isLarge || picture == nil else {
            film.away()
            return true
        }
        (under, picture) = (picture, film)
        film.place = place
        films.append(film)
        hold()
        let from = film.at
        try? await Task.sleep(for: .milliseconds(16))
        withAnimation(.easeOut(duration: times.comes)) { film.isIn = true }
        guard isLarge else { return true }
        try? await Task.sleep(for: .seconds(times.comes))
        let stands = { [self] in picture === film && (film.broke != nil || (film.isPlaying && film.at == from)) }
        var waited = 0.0
        while stands(), film.broke == nil, waited < times.stands { waited += await seenFor(0.1) }
        let old = under
        if stands() {
            noteOnce("moving cover: \(file) is here and stands still at \(from.formatted(.number.precision(.fractionLength(1)))) s. The small one goes on.")
            (picture, under) = (old, nil)
            away(film)
            return false
        }
        // Another turn has put its own away already.
        if turn == mine, let old {
            under = nil
            away(old)
        }
        return true
    }

    /// Has a video ready at the picture that another one of the same cover will be at in a moment, and waits for that one.
    private func meet(_ film: MovingFilm, _ other: MovingFilm) async {
        let long = film.length
        guard long > 1 else { return }
        let at = (other.at + (other.isPlaying ? times.ahead : 0)).truncatingRemainder(dividingBy: long)
        await film.seek(to: at)
        // (the end is followed by the beginning)
        func left() -> Double { (at - other.at + long).truncatingRemainder(dividingBy: long) }
        while other.isPlaying, left() > 0.02, left() <= times.ahead { try? await Task.sleep(for: .seconds(min(0.04, left()))) }
    }

    /// The video in this file, once its first picture is there, or none when it can't be played.
    private func ready(_ file: String, _ of: String) async -> MovingFilm? {
        let film = MovingFilm(folder.appending(path: file), name: file, of: of)
        var waited = 0.0
        while !film.isReady, film.broke == nil, waited < times.givesUp { waited += await seenFor(0.02) }
        if film.isReady { return film }
        note("moving cover: it can't be played: \(film.broke ?? "no picture came")")
        film.away()
        return nil
    }

    /// Waits so long, and says how much of it counts. While no window can be seen the system lets a video wait, and while the
    /// Mac sleeps time goes by too: neither is the video's fault.
    private func seenFor(_ seconds: Double) async -> Double {
        try? await Task.sleep(for: .seconds(seconds))
        #if os(macOS)
        guard MovingFilm.movesCovered || NSApplication.shared.windows.contains(where: { $0.occlusionState.contains(.visible) }) else { return 0 }
        #else
        guard !Sight.shared.isOut else { return 0 }
        #endif
        return seconds
    }

    private func sayHowFar(_ mine: Int) async {
        var before = times.soon
        for after in [5.0, 20, 60] {
            try? await Task.sleep(for: .seconds(after - before))
            guard !Task.isCancelled, turn == mine else { return }
            before = after
            let far = try? await engine.ask("moving_far", as: [Double]?.self), mb = { (bytes: Double) in Int((bytes / 1e6).rounded()) }
            guard !Task.isCancelled else { return }
            note("moving cover: after \(Int(after)) s \(far.map { "\(mb($0[0])) of \(mb($0[1])) MB are here" } ?? "nothing of it is here").")
        }
    }

    private func away(_ film: MovingFilm) {
        films.removeAll { $0 === film }
        film.away()
    }

    private func fade(_ film: MovingFilm) {
        guard !isCalm else { return away(film) }
        withAnimation(.easeInOut(duration: times.goes)) { film.isIn = false }
        Task {
            try? await Task.sleep(for: .seconds(times.goes))
            away(film)
        }
    }

    @ObservationIgnored var tells: (String) -> Void = { _ in }
    func note(_ words: String) {
        tells(words)
        record.append(words)
        if record.count > 200 { record.removeFirst() }
    }
    private func noteOnce(_ words: String) { if !record.contains(words) { note(words) } }

    // MARK: The small ones

    /// A cover on a page, in the queue or on the bar.
    @MainActor @Observable final class Spot {
        fileprivate(set) var film: MovingFilm?
        @ObservationIgnored fileprivate var of = ""
        @ObservationIgnored fileprivate var isOnPage = true
        /// In a window of its own, where nothing lies over it.
        @ObservationIgnored fileprivate var isApart = false
        /// Whether the music goes on, where the video goes with it. It is fetched all the same.
        @ObservationIgnored fileprivate var goes = true
    }

    static let most = 32
    /// Which albums have one, or none until that is known.
    @ObservationIgnored private var albums: Set<String>?
    @ObservationIgnored private var isAsking = false
    @ObservationIgnored private var seen: [Spot] = []
    @ObservationIgnored private var on: [Spot] = []
    @ObservationIgnored private var tends: Task<Void, Never>?
    /// Something lies over the pages, or over everything: nobody sees those covers.
    @ObservationIgnored var pagesAreCovered = false { didSet { if pagesAreCovered != oldValue { tendSoon() } } }
    @ObservationIgnored var allIsCovered = false { didSet { if allIsCovered != oldValue { tendSoon() } } }

    /// The same, asked for when it is not known yet.
    func knows(_ album: String) async -> Bool {
        if albums == nil { await whoMoves() }
        // Somebody else may have asked already.
        for _ in 0..<100 where albums == nil { try? await Task.sleep(for: .milliseconds(100)) }
        return has(album)
    }

    /// The video for the lock screen, 3:4. The small one where there is no large one, or it can't be had.
    func tall(of album: String, large: Bool) async -> URL? {
        for what in large ? ["moving_cover", "moving_small"] : ["moving_small"] {
            guard case .file(let name) = await ask(what, ["id": .text(album)]) else { continue }
            let file = folder.appending(path: name), to = engine.cache.appending(path: what == "moving_cover" ? "moving-tall" : "moving-tall-small")
            do { return try await Task.detached { try Tall.copy(of: file, in: to) }.value } catch { note("lock screen: \((error as? Because)?.why ?? error.localizedDescription)") }
        }
        return nil
    }

    /// Whether an album has a cover that moves, as far as that is known.
    func has(_ album: String) -> Bool { albums?.contains(album) ?? false }

    func sees(_ spot: Spot, of album: String, isOnPage: Bool, isApart: Bool = false, goes: Bool = true) {
        if spot.of != album { still(spot) }
        (spot.of, spot.isOnPage, spot.isApart, spot.goes) = (album, isOnPage, isApart, goes)
        // It stops and goes on at once.
        spot.film?.goes = goes && !rests(spot)
        if !seen.contains(where: { $0 === spot }) { seen.append(spot) }
        tendSoon()
    }

    func loses(_ spot: Spot) {
        seen.removeAll { $0 === spot }
        tendSoon()
    }

    private func tendSoon() {
        guard tends == nil else { return }
        tends = Task {
            try? await Task.sleep(for: .seconds(times.small))
            tends = nil
            tend()
        }
    }

    private func tend() {
        guard let albums else {
            if !seen.isEmpty, !isCalm { Task { await whoMoves() } }
            return
        }
        for spot in on {
            if isCalm || !seen.contains(where: { $0 === spot }) { still(spot) } else { spot.film?.goes = spot.goes && !rests(spot) }
        }
        guard !isCalm else { return }
        for spot in seen where albums.contains(spot.of) && !rests(spot) && !on.contains(where: { $0 === spot }) {
            if on.count >= Self.most { break }
            on.append(spot)
            Task { await move(spot, spot.of) }
        }
    }

    private func rests(_ spot: Spot) -> Bool { !spot.isApart && (allIsCovered || (spot.isOnPage && pagesAreCovered)) }

    private func move(_ spot: Spot, _ album: String) async {
        let mine = { [self] in spot.of == album && spot.film == nil && on.contains { $0 === spot } }
        guard case .file(let file) = await ask("moving_small", ["id": .text(album)]), mine(), let film = await ready(file, album) else { return }
        guard mine() else { return film.away() }
        spot.film = film
        film.goes = spot.goes && !rests(spot)
    }

    private func still(_ spot: Spot) {
        on.removeAll { $0 === spot }
        spot.film?.away()
        spot.film = nil
    }

    @ObservationIgnored private var asksAgain: Task<Void, Never>?
    private func whoMoves() async {
        guard !isAsking else { return }
        isAsking = true
        var again = 60.0
        do throws(Because) {
            albums = Set(try await engine.ask("moving_albums", as: [String].self))
            tendSoon()
            // An album that came in since is found within the hour.
            again = 3600
        } catch { note("moving covers: \(error.why)") }
        asksAgain?.cancel()
        asksAgain = Task { [weak self] in
            try? await Task.sleep(for: .seconds(again))
            guard !Task.isCancelled else { return }
            self?.isAsking = false
            await self?.whoMoves()
        }
    }

    /// Somebody else signed in, or the same one anew.
    func begins() {
        albums = nil
        asksAgain?.cancel()
        isAsking = false
        tendSoon()
    }
}

/// The large video of a cover, over the still one.
struct MovingHere: View {
    let app: AppModel
    let place: MovingFilm.Place
    /// On a page: only that album's.
    var of: String?

    var body: some View {
        ZStack {
            ForEach(app.moving.films.filter { $0.place == place && (of == nil || $0.of == of) }) { film in MovingPicture(film: film).opacity(film.isIn ? 1 : 0) }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// The small video of a cover, while that is in sight.
struct MovingSmall: View {
    let app: AppModel
    let album: String
    /// Always in sight, as on the bar. Otherwise it is on something that scrolls.
    var stays = false
    var isApart = false
    /// Whether it moves or stands still, for one that goes with the music.
    var goes = true
    @State private var spot = MovingModel.Spot()
    @State private var isSeen = false
    @Environment(\.isOnPage) private var isOnPage

    var body: some View {
        ZStack { if let film = spot.film { MovingPicture(film: film) } }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .onScrollVisibilityChange(threshold: 0.15) { now in
                guard !stays else { return }
                isSeen = now
                tell()
            }
            .onAppear { tell() }
            .onChange(of: album) { tell() }
            .onChange(of: goes) { tell() }
            .onDisappear { app.moving.loses(spot) }
    }

    private func tell() { stays || isSeen ? app.moving.sees(spot, of: album, isOnPage: isOnPage, isApart: isApart, goes: goes) : app.moving.loses(spot) }
}

extension EnvironmentValues {
    /// Whether this is on a page, which Now playing lies over, and not beside it.
    @Entry var isOnPage = true
}
