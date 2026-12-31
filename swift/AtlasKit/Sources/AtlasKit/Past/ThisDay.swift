import Observation
import SwiftUI

/// What was played on today's date in other years. Every number is the engine's (`engine/src/history/this_day.rs`), out of
/// the same listens as History.
struct ThisDay: Decodable, Equatable, Sendable {
    struct Year: Decodable, Equatable, Identifiable, Sendable {
        /// `day` names it to the engine, `date` is the day as it is typed in History, and `name` what a queue calls it.
        var day: Int, year: Int, date: String, name: String
        /// How many listens there were, and how many of them can be played.
        var listens: Int, here: Int
        /// Whom it was most, or only the first when more than half was theirs. And how many there were besides.
        var who: [String], mostly: Bool, others: Int
        var covers: [String]
        /// How many different songs of it can be played.
        var songs: Int
        var id: Int { day }

        /// "Nirvana", "Mostly Nirvana", or "Nirvana, Deftones, Tricky", and " and 12 more".
        var names: String { mostly ? "Mostly \(who.first ?? "")" : who.joined(separator: ", ") }
        var more: String { !mostly && others > 0 ? " and \(others) more" : "" }
        /// What can't be played is only spoken of where there is some of it.
        var much: [String] { [listens == 1 ? "1 listen" : "\(grouped(listens)) listens"] + (here < listens ? ["\(here > 0 ? grouped(here) : "none") in your library"] : []) }
    }
    var today: String
    var years: [Year]
    /// The list ends before last year's day does, so Atlas may know more of it.
    var behind: Bool
    /// Every year since the first listen, oldest first, for the cover. `cover`: none where nothing of that day is in the library.
    struct Dot: Decodable, Equatable, Sendable { var year: Int; var cover: String?; var heard: Bool }
    var dots: [Dot]

    var dial: DayDial {
        DayDial(title: "On this day", day: today, dots: dots.map { .init(cover: $0.cover, isFull: $0.heard, words: String($0.year)) }, rests: 1.6, moves: 0.7, standsOnLast: true)
    }
    /// "31 Dec // 5 years".
    var facts: [String] { [Self.short(today), plural(years.count, "year", "years")] }
    /// "31 Dec".
    static func short(_ day: String) -> String { DayDial(title: "", day: day, dots: []).date.capitalized }

    static let english = Locale(identifier: "en_US")
    /// "December 29".
    static func name(of date: Date) -> String { date.formatted(.dateTime.month(.wide).day().locale(english)) }
}

/// Asks for it beside Explore, which never waits for it, and plays one of its days in the order it was heard
/// (`app/ui/thisday.js`).
@MainActor @Observable
final class ThisDayModel {
    enum Key { case play, next, last }
    struct Did: Equatable { var words: String, wrong = false }
    /// How long yesterday's still stands there while today's is asked for, how long songs may take without a word, how long a
    /// row says what came of a press, and how long after one the same key is still the same press. In seconds.
    struct Times { var old = 1.0, waits = 0.3, said = 4.0, still = 0.5 }
    /// Three years stand there at first. One more is as well shown as folded away.
    static let most = 3

    private(set) var told: ThisDay?
    /// It is yesterday's: it keeps its room until today's is there.
    private(set) var isOld = false
    private(set) var isWhole = false
    private(set) var did: [Int: Did] = [:]
    /// The songs of each year, each once, for the page of its own. They come one year after the other, the newest first.
    private(set) var songs: [Int: [Song]] = [:]

    @ObservationIgnored var times = Times()
    /// This device asks for less motion.
    @ObservationIgnored var isCalm = false
    private var glides: Animation? { isCalm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.4) }
    @ObservationIgnored var clock: () -> Date = { .now }
    @ObservationIgnored var isUp: () -> Bool = { true }
    /// There is something on it that was not there before.
    @ObservationIgnored var came: () -> Void = {}
    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let player: Player
    @ObservationIgnored private var asking: Task<String, Never>?
    @ObservationIgnored private var turn = 0
    /// Rows that just came are not pressed.
    @ObservationIgnored private var still = ContinuousClock.now
    /// The last press in each row, and until when the same key is the same press: for as long as its songs are on their way.
    private struct Wish { let key: Key, number: Int; var until: ContinuousClock.Instant? }
    @ObservationIgnored private var wishes: [Int: Wish] = [:]
    @ObservationIgnored private var hushes: [Int: Task<Void, Never>] = [:]
    @ObservationIgnored private var presses = 0

    init(engine: Engine, player: Player) { (self.engine, self.player) = (engine, player) }

    var today: String { ExplorePage.today(clock()) }
    var isToday: Bool { told?.today == today }
    var isShown: Bool { isToday && told?.years.isEmpty == false }
    /// It stands on the page, or keeps its room there from yesterday.
    var hasRoom: Bool { told?.years.isEmpty == false }
    var years: [ThisDay.Year] {
        let all = told?.years ?? []
        return isWhole || all.count <= Self.most + 1 ? all : Array(all.prefix(Self.most))
    }
    var folded: Int { (told?.years.count ?? 0) - years.count }

    // MARK: Asking

    /// Somebody else may have signed in: what is known or on its way is not theirs.
    func forget() {
        turn += 1
        asking = nil
        (told, isOld, isWhole) = (nil, false, false)
        getting?.cancel()
        (songs, getting, list) = ([:], nil, list + 1)
        clear()
    }

    private func clear() {
        for hush in hushes.values { hush.cancel() }
        (did, wishes, hushes) = ([:], [:], [:])
    }

    /// Explore comes on show: yesterday's is not shown first. Whether today's is there already.
    func opens() -> Bool {
        if told != nil, !isToday { isOld = true }
        return isShown
    }

    /// Asks for today's, one question at a time. Hands back why there is none, or nothing. With `anew` there are more listens
    /// than before, and an answer from before is none any more.
    @discardableResult
    func ask(anew: Bool = false) async -> String {
        if !anew, let asking { return await asking.value }
        turn += 1
        let mine = turn, task = Task { await fetch(mine) }
        asking = task
        return await task.value
    }

    private func fetch(_ mine: Int) async -> String {
        let old = Task {
            try? await Task.sleep(for: .seconds(times.old))
            if !Task.isCancelled, mine == turn, told != nil, !isToday { withAnimation(.easeOut(duration: 0.3)) { isOld = true } }
        }
        defer {
            old.cancel()
            if mine == turn { asking = nil }
        }
        do throws(Because) {
            var now = try await answer()
            // It may have been on its way since before midnight.
            if now.today != today { now = try await answer() }
            guard mine == turn else { return await asking?.value ?? "" }
            take(now.today == today ? now : nil)
            return ""
        } catch {
            engine.note("on this day: \(error.why)")
            guard mine == turn else { return await asking?.value ?? "" }
            // What stands there was right before, but only on its own day.
            if !isToday { take(nil) }
            return error.why
        }
    }

    private func answer() async throws(Because) -> ThisDay {
        try await engine.ask("this_day", ["now": .number(clock().timeIntervalSince1970.rounded(.down)), "zone": Zone.ahead(now: clock())])
    }

    private func take(_ now: ThisDay?) {
        let had = told?.years.map(\.day) ?? [], turns = now?.today != told?.today
        withAnimation(glides) {
            isOld = false
            if turns { isWhole = false }
            if now != told { (told, songs, list) = (now, [:], list + 1) }
        }
        if turns { clear() }
        if !had.isEmpty, had != now?.years.map(\.day) { still = .now + .seconds(times.still) }
        if isShown { came() }
    }

    func unfold() {
        guard ContinuousClock.now >= still else { return }
        still = .now + .seconds(times.still)
        withAnimation(glides) { isWhole = true }
    }

    // MARK: Its own page

    /// All of them in the order of the page.
    var allSongs: [Song] { (told?.years ?? []).flatMap { songs[$0.day] ?? [] } }
    /// Where a song of a day stands among all.
    func place(of song: String, on day: Int) -> Int? {
        guard let at = songs[day]?.firstIndex(where: { $0.id == song }) else { return nil }
        return at + (told?.years ?? []).prefix { $0.day != day }.reduce(0) { $0 + (songs[$1.day]?.count ?? 0) }
    }
    /// Every year's are here.
    var isAll: Bool { told?.years.allSatisfy { songs[$0.day] != nil } ?? false }
    /// Where they come from, for the queue to say.
    var from: Lineup.From { .init(kind: "thisday", name: "On this day", cover: allSongs.first?.cover) }
    @ObservationIgnored private var getting: Task<Void, Never>?
    /// Another one for other years.
    @ObservationIgnored private var list = 0

    /// Gets the songs of the years that are not here yet. One that can't be had, or that came with a part of its songs only, is asked
    /// for again the next time.
    func getSongs() async {
        if let getting { return await getting.value }
        let task = Task {
            var mine: Int?
            // Where other years come meanwhile, it goes on with those.
            while mine != list, !Task.isCancelled {
                mine = list
                for one in told?.years ?? [] where (songs[one.day]?.count ?? -1) < one.songs {
                    let got: [Song]? = one.here == 0 ? [] : try? await engine.ask("this_day_songs", ["day": .number(Double(one.day)), "zone": Zone.ahead(now: clock()), "once": true])
                    guard mine == list else { break }
                    if let got, got.count >= songs[one.day]?.count ?? 0, got != songs[one.day] { songs[one.day] = got }
                }
            }
            if !Task.isCancelled { getting = nil }
        }
        getting = task
        await task.value
    }

    // MARK: Pressing

    /// Something else stood there a moment ago.
    var mayPress: Bool { ContinuousClock.now >= still }

    /// Gets the songs of a day and does something with them. The same key once more meanwhile is the same press. Another key in
    /// the row is another wish, and only that one counts. And whatever was asked to play last plays, whichever is there first.
    func press(_ key: Key, _ one: ThisDay.Year) async {
        guard mayPress, one.here > 0 else { return }
        if let was = wishes[one.day], was.key == key, was.until.map({ ContinuousClock.now < $0 }) ?? true { return }
        presses += 1
        let mine = presses, wished = key == .play ? player.wishes() : 0
        wishes[one.day] = Wish(key: key, number: mine)
        hushes[one.day]?.cancel()
        hushes[one.day] = Task {
            try? await Task.sleep(for: .seconds(times.waits))
            if !Task.isCancelled { did[one.day] = Did(words: "Getting the songs.") }
        }
        let said = await does(key, one) { [self] in wishes[one.day]?.number == mine && (key != .play || player.wished == wished) }
        // Another key was pressed, or somebody else signed in.
        guard wishes[one.day]?.number == mine else { return }
        hushes[one.day]?.cancel()
        did[one.day] = said
        wishes[one.day]?.until = .now + .seconds(times.still)
        guard let said, !said.wrong else { return }
        hushes[one.day] = Task {
            try? await Task.sleep(for: .seconds(times.said))
            if !Task.isCancelled { did[one.day] = nil }
        }
    }

    /// What came of it, or nothing where that is heard.
    private func does(_ key: Key, _ one: ThisDay.Year, isWanted: () -> Bool) async -> Did? {
        do throws(Because) {
            var songs: [Song] = try await engine.ask("this_day_songs", ["day": .number(Double(one.day)), "zone": Zone.ahead(now: clock())])
            let up = isUp()
            if !up {
                let here = Set(try await engine.ask("available", ["ids": .list(songs.map { .text($0.id) })], as: [String].self))
                songs = songs.filter { here.contains($0.id) }
            }
            guard isWanted() else { return nil }
            guard !songs.isEmpty else { return Did(words: up ? "Not in your library any more." : "These songs need a connection.") }
            let went = key == .play ? await player.play(songs, at: 0, from: .init(kind: "history", id: one.date, name: one.name, cover: songs[0].cover)) : await player.ask("queue_add", ["songs": .of(songs), "next": .yes(key == .next)])
            guard went else { return Did(words: player.said.words, wrong: true) }
            if songs.count < one.here { return Did(words: "\(grouped(songs.count)) of \(grouped(one.here)) songs \(up ? "were found" : "are on this computer").") }
            return key == .play ? nil : Did(words: key == .next ? "Plays next." : "At the end of the queue.")
        } catch { return isUp() ? Did(words: error.why, wrong: true) : Did(words: "These songs need a connection.") }
    }
}

extension LibraryModel {
    /// The mix and this are a day's. Where Explore is on show as the day turns it asks again, and what is kept for Back does
    /// once it is on show. While Explore itself gives no answer it is asked again, and less often the longer that lasts.
    func dayTurned() {
        for was in trail where [.explore, .mix, .thisDay].contains(was.place) && was.day != today { was.isStale = true }
        // Playlists has both on top.
        if mixOfDay?.day != today {
            for was in trail where was.place == .playlists { was.isStale = true }
            if here?.place == .playlists { Task { await madeForYou() } }
        }
        guard turning == nil else { return }
        let isOld = { [self] in here.map { [.explore, .mix, .thisDay].contains($0.place) && $0.isDrawn && $0.day != today } ?? false }
        turning = Task {
            defer { turning = nil }
            var waits = 5.0
            while isOld() {
                await refreshed(quiet: true)
                if isOld() { try? await Task.sleep(for: .seconds(waits)) }
                waits = min(2 * waits, 300)
            }
        }
    }

    /// Playlists has the two of the day on top. The mix is asked for once a day: first what this device has of it.
    func madeForYou() async {
        Task { await thisDay.ask() }
        guard mixOfDay?.day != today else { return }
        let about: (Bool) -> Json = { [today] in ["day": .text(today), "again": false, "have": nil, "saved": .yes($0)] }
        if let had = try? await engine.ask("explore", about(true), as: Marked<ExplorePage>?.self)?.page { return mixOfDay = had }
        if let told = try? await engine.ask("explore", about(false), as: Marked<ExplorePage>.self).page { mixOfDay = told }
    }

    /// Show me, on the screen after the update: to Explore and to the card. On a date with nothing it says so, because it would
    /// lead to nothing otherwise.
    func showThisDay() async {
        go(.explore)
        guard let page = here, page.place == .explore else { return }
        (page.waitsForThisDay, page.thisDayIsLast) = (true, false)
        let waits = Task {
            try? await Task.sleep(for: .seconds(1))
            if !Task.isCancelled, page === here { say("Getting what you listened to.") }
        }
        var why = await thisDay.ask(), isAll = true
        // The list ends too early to say that there was nothing. Atlas is being asked for the rest.
        if why.isEmpty, thisDay.told?.years.isEmpty == true, thisDay.told?.behind == true {
            isAll = await looksForListens()
            why = await thisDay.ask()
        }
        waits.cancel()
        while page === here, page.content == nil, isAsking { try? await Task.sleep(for: .milliseconds(20)) }
        guard page === here else { return }
        let date = ThisDay.name(of: thisDay.clock())
        noThisDay = !why.isEmpty || thisDay.isShown ? "" : isAll || thisDay.told?.behind != true
            ? "You played nothing on \(date) in other years. On a day that has something, it stands here."
            : "Not all you listened to is here yet. Once it is, what you played on \(date) in other years stands here."
        say(why.isEmpty ? noThisDay : why, wrong: !why.isEmpty)
        guard thisDay.isShown else { return }
        // It has its place on the page a moment after it came. And a page that was on show glides to its top first.
        var stood = -1.0, tries = 0
        repeat {
            stood = page.scrolled
            try? await Task.sleep(for: .milliseconds(100))
            tries += 1
        } while page.scrolled != stood && tries < 12
        #if os(iOS)
        // The foot of an iPhone lies over the end of the page.
        let high = carry.room.height - 150
        #else
        let high = carry.room.height
        #endif
        guard page === here, let at = page.thisDayAt, at.upperBound > page.scrolled + high else { return }
        withAnimation(thisDay.isCalm ? nil : .smooth(duration: 0.5)) { page.scroll.scrollTo(y: max(0, min(at.lowerBound - 12, at.upperBound - high + 24))) }
    }
}
