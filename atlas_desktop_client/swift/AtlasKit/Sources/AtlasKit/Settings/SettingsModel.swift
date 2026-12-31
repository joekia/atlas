import SwiftUI

/// The Settings: which tab is open, what is searched for, and the sound devices. They stand in the place of the library's
/// page, which stays as it was under them (`app/ui/settings.js`).
@MainActor @Observable
final class SettingsModel {
    enum Tab: String, CaseIterable, Sendable { case settings = "Settings", log = "Log", roadmap = "Roadmap" }

    struct SoundOut: Decodable, Equatable {
        struct Device: Decodable, Equatable { let name: String, chosen: Bool }
        var said = "", wrong = false
        var devices: [Device] = []
        var lines: [String]?
    }

    /// What the sound is corrected for on the output it goes to now (`engine/src/correct.rs`).
    struct Headphones: Decodable, Equatable {
        struct Pair: Decodable, Equatable { let id: String, name: String, fits: Bool }
        var output: String?, on: String?
        var can: [Pair] = []
        var said = ""
    }

    /// None while they are shut.
    private(set) var tab: Tab?
    var isOpen: Bool { tab != nil }
    /// What is in the field.
    private(set) var typed = ""
    /// The keyboard is in the field.
    @ObservationIgnored var types = false
    /// The changelog is open, and all of it is on show.
    private(set) var dropsAreOpen = false
    var showsAllDrops = false
    private(set) var sound = SoundOut()
    private(set) var headphones = Headphones()
    /// The part that is at the top, for the list at the left.
    private(set) var marked: String?
    var scroll = ScrollPosition(edge: .top)
    @ObservationIgnored var scrolled = 0.0
    /// Where each part begins on the page, and how much of the page there is and how much of that is seen.
    @ObservationIgnored var tops: [String: Double] = [:]
    @ObservationIgnored var room = (all: 0.0, seen: 0.0)

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let player: Player
    @ObservationIgnored let record: Record
    @ObservationIgnored private var asks = false

    init(engine: Engine, player: Player, record: Record) { (self.engine, self.player, self.record) = (engine, player, record) }

    var wanted: [String] { typed.lowercased().split(whereSeparator: \.isWhitespace).map(String.init) }

    func open(_ tab: Tab) {
        guard self.tab == nil else { return }
        (typed, dropsAreOpen, scroll, scrolled, marked) = ("", false, ScrollPosition(edge: .top), 0, nil)
        self.tab = tab
        askSound()
    }

    func shut() { (tab, types) = (nil, false) }

    func turn(to tab: Tab) {
        guard isOpen, self.tab != tab else { return }
        if tab != .settings { typed = "" }
        (self.tab, scroll, scrolled, marked) = (tab, ScrollPosition(edge: .top), 0, nil)
    }

    /// From the Log or the Roadmap it leads back to where the settings are.
    func type(_ words: String) {
        guard words != typed else { return }
        if tab != .settings { turn(to: .settings) }
        typed = words
    }

    func openDrops(_ open: Bool) { dropsAreOpen = open }

    /// Which part is at the top. At the very end it is the last one.
    func mark() {
        guard tab == .settings else { return }
        let atEnd = scrolled > 0 && scrolled + room.seen >= room.all - 2
        let on = atEnd ? parts.last : parts.last { (tops[$0] ?? .infinity) - scrolled <= 120 } ?? parts.first
        if on != marked { marked = on }
    }

    /// The names of the parts on show.
    @ObservationIgnored var parts: [String] = []

    // MARK: The sound devices

    func askSound() {
        guard !asks else { return }
        asks = true
        Task {
            do throws(Because) { took(try await engine.ask("sound_out")) } catch {
                sound = SoundOut(said: "The sound output devices could not be asked for: \(error.why)", wrong: true)
                record.note("sound out: FAILED, \(error.why)")
            }
            await askHeadphones()
            asks = false
        }
    }

    /// Chooses the device the engine plays to, or with no name goes back to the usual rule. The song that plays goes on there from its
    /// place, playing or paused.
    func pick(sound name: String?) {
        guard !asks else { return }
        asks = true
        record.note(name.map { "sound out: chosen, \($0)" } ?? "sound out: follows the system's own again")
        Task {
            do throws(Because) {
                took(try await engine.ask("sound_pick", ["name": name.map(Json.text) ?? .none]))
            } catch {
                (sound.said, sound.wrong) = ("The device could not be chosen: \(error.why)", true)
                record.note("sound out: FAILED to choose, \(error.why)")
            }
            await askHeadphones()
            asks = false
        }
    }

    private func askHeadphones() async {
        do throws(Because) { headphones = try await engine.ask("headphones") } catch { headphones = Headphones(said: "It could not be asked for: \(error.why)") }
    }

    /// Chooses the headphones that hang on this output, or none. It is heard at once, and holds for this output only.
    func correct(for id: String?) {
        guard !asks, id != headphones.on, let output = headphones.output else { return }
        asks = true
        record.note("headphones: \(id ?? "none") for \(output)")
        Task {
            do throws(Because) { headphones = try await engine.ask("headphones_pick", ["output": .text(output), "to": id.map(Json.text) ?? .none]) } catch {
                headphones.said = "It could not be chosen: \(error.why)"
                record.note("headphones: FAILED to choose, \(error.why)")
            }
            asks = false
        }
    }

    private func took(_ told: SoundOut) {
        sound = told
        for line in told.lines ?? [] { record.note(line) }
    }
}

/// One setting: its name, a line that says what it does, and what it is set with.
struct Setting: Identifiable {
    typealias Choice = (value: String, words: String)
    @MainActor enum Kind {
        /// A switch.
        case on(() -> Bool, (Bool) -> Void)
        /// From 0 to 100, with a word for it.
        case slide(() -> Double, (Double) -> Void, says: (Double) -> String)
        /// A few words side by side, of which one is on.
        case among([Choice], () -> String, (String) -> Void)
        /// The same in a list that opens, for many or long ones.
        case from(() -> [Choice], () -> String, (String) -> Void)
        /// Any of these at once.
        case some([Choice], (String) -> Bool, (String, Bool) -> Void)
        case press(String, () -> Void)
        /// It only says how it is.
        case says
    }
    let id: String
    let name: String
    let what: @MainActor () -> String
    /// Other words that find it.
    let words: String
    let kind: Kind
    /// What it says is something wrong.
    var wrong: @MainActor () -> Bool = { false }
    /// It can't be set now, or does nothing.
    var off: @MainActor () -> Bool = { false }

    /// What stands under its words.
    var under: (@MainActor () -> AnyView)?
    func with(_ under: @escaping @MainActor () -> AnyView) -> Setting {
        var one = self
        one.under = under
        return one
    }

    @MainActor init(_ id: String, _ name: String, _ what: @autoclosure @escaping @MainActor () -> String, words: String, _ kind: Kind, wrong: @escaping @MainActor () -> Bool = { false }, off: @escaping @MainActor () -> Bool = { false }) {
        (self.id, self.name, self.what, self.words, self.kind, self.wrong, self.off) = (id, name, what, words, kind, wrong, off)
    }

    /// Whether all the words that are searched for are in what it can be found by.
    @MainActor func fits(_ wanted: [String], in part: String) -> Bool {
        guard !wanted.isEmpty else { return true }
        let choices: [Choice] = switch kind { case .among(let all, _, _), .some(let all, _, _): all; default: [] }
        let text = ([name, what(), part, words] + choices.map(\.words)).joined(separator: " ").lowercased()
        return wanted.allSatisfy(text.contains)
    }
}

struct SettingsPart: Identifiable {
    let name: String
    /// What stands under all of it.
    var note = ""
    let rows: [Setting]
    var id: String { name }
}

extension AppModel {
    /// Every setting, in today's order and words.
    var allSettings: [SettingsPart] {
        #if os(iOS)
        everySetting.fold(onPhone: UIDevice.current.userInterfaceIdiom == .phone)
        #else
        everySetting
        #endif
    }

    var everySetting: [SettingsPart] {
        let queue = queue, settings = settings, lyrics = lyrics, library = library, room = room, player = player
        return [
            .init(name: "Playing", rows: [
                .init("keep-playing", "Keep playing", "When the queue runs out, songs that fit the last ones follow by themselves.", words: "autoplay endless radio continuous smart",
                      .on({ queue.autoplay.on }, { queue.setAutoplay(on: $0) })),
                .init("fit", "How close they fit", "By tempo, genre and key. It counts for shuffle too. At 0 it is chance alone.", words: "autoplay shuffle smart similar random bpm",
                      .slide({ queue.autoplay.strength }, { queue.setAutoplay(strength: $0) }, says: QueueModel.fit)),
                .init("mix-songs", "Mix songs into each other", "The end of a song and the start of the next are blended, on the beat where they can be. One with another sample rate is converted for it, so it is not bit-perfect. Albums that run on stay as they are.", words: "crossfade gapless dj blend transition tempo khz",
                      .on({ queue.mixes }, { on in Task { await player.ask("queue_mix", ["on": .yes(on)]) } })),
            ]),
            .init(name: "Sound", rows: [
                .init("sound-out", "Plays through", self.away.map { "AirPlay to \($0), through Apple's player. Pick an output here to come back." } ?? settings.sound.said, words: "output device speakers headphones dac scarlett airpods audio",
                      .from({ (self.away.map { [(Self.byAirPlay, "AirPlay · \($0)")] } ?? []) + [("", "What the system plays through")] + settings.sound.devices.map { ($0.name, $0.name) } }, { self.away != nil ? Self.byAirPlay : settings.sound.devices.first(where: \.chosen)?.name ?? "" }, {
                          guard $0 != Self.byAirPlay else { return }
                          // The output first, so that the engine begins there and not on the one before.
                          settings.pick(sound: $0.isEmpty ? nil : $0)
                          self.comesBack()
                      }), wrong: { self.away == nil && settings.sound.wrong }),
                .init("headphones", "Headphone correction", settings.headphones.said, words: "eq equalizer equaliser airpods max beyerdynamic dt 770 pro x autoeq sound",
                      .from({ [("", "Off")] + settings.headphones.can.map { ($0.id, $0.name) } }, { settings.headphones.on ?? "" }, { settings.correct(for: $0.isEmpty ? nil : $0) }), off: { settings.headphones.output == nil }),
                .init("sound-by", "Player", player.shown.engine ? "ATLAS's own engine plays each file as it is. A song it can't play goes to the web player." : "The web player plays the sound. It is there for when something is wrong with the engine.", words: "engine web view bit-perfect lossless",
                      .among([("engine", "Engine"), ("web", "Web")], { player.shown.engine ? "engine" : "web" }, { by in if (by == "engine") != player.shown.engine { Task { await player.ask("player_switch", ["engine": .yes(by == "engine")]) } } })),
            ]),
        ] + downloads.settings + [
            .init(name: "Lyrics", rows: [
                .init("lyric-sounds", "How they sound", "Japanese, Chinese, Russian and others in our letters, under each line.", words: "romaji romanized pinyin pronunciation reading karaoke",
                      .on({ lyrics.withSound }, { lyrics.withSound = $0 })),
                .init("lyric-english", "In English", "What foreign lyrics mean, under each line. A translator on your NAS makes it, so it can be wrong.", words: "translation translate meaning language machine",
                      .on({ lyrics.withEnglish }, { lyrics.withEnglish = $0 })),
            ]),
            .init(name: "Now playing", rows: [
                .init("now-dressed", "The artist's look", "Their lettering, and the album's colours moving behind it.", words: "background colors colours font plain theme", .on({ self.isDressed }, { if $0 != self.isDressed { self.turnLook() } })),
                .init("now-logo", "The artist's logo", "In the place of their name, under the song. An artist who has none keeps the name.", words: "name picture", .on({ self.withLogo }, { self.withLogo = $0 })),
                .init("tabs-now", "Hide the tabs", "They slide away while Now playing is open. Point at the top of the window to bring them back.", words: "top bar row auto immersive", .on({ self.tabsLeave }, { self.tabsLeave = $0 })),
            ]),
            .init(name: "Tabs and Dock", rows: [
                .init("tabs-look", "Tabs show", "At the top of the window.", words: "icons names text top bar",
                      .among(TabLook.allCases.map { ($0.rawValue, $0.words) }, { self.tabLook.rawValue }, { self.tabLook = TabLook(rawValue: $0) ?? .both })),
                .init("inbox-badge", "Inbox number on the icon", "How many albums wait to be imported, in the Dock.", words: "badge count app notification", .on({ library.trays.showsBadge }, { library.trays.showsBadge = $0 })),
            ]),
            .init(name: "Lists", rows: [
                .init("song-shows", "Songs show", "Under the name of each song, wherever songs are listed.", words: "columns display details genres bpm key sample rate bitrate plays loved size year", some(Shows.songs)),
                .init("album-shows", "Albums show", "Under the name of each album.", words: "columns display details genres plays songs loved", some(Shows.albums)),
                .init("artist-photos", "Photos of artists", "In the list of artists. Without them it is names only.", words: "pictures faces images", .on({ library.showsPhotos }, { library.showsPhotos = $0 })),
                .init("absent-songs", "Songs that are not here yet", "A playlist shows the songs it is missing in their place, in grey.", words: "missing wanted absent playlists", .on({ library.showsMissing }, { library.showsMissing = $0 })),
                .init("months", "Your months", "A playlist for each month, above your other playlists.", words: "monthly playlists", .on({ library.showsMonths }, { library.showsMonths = $0 })),
                .init("audiomuse", "AudioMuse playlists", "The ones AudioMuse makes by itself, among your playlists.", words: "hide automatic generated", .on({ library.showsAudiomuse }, { library.showsAudiomuse = $0 })),
            ]),
            .init(name: "Across the room", rows: [
                .init("room-comes", "Comes by itself", "Leave ATLAS alone while music plays, and the whole screen becomes the cover or the artist, with words you can read from the couch. It stays away while the sleep timer runs.", words: "screensaver full screen idle picture couch tv",
                      .on({ room.setting?.on ?? false }, { on in Task { await room.set { $0.on = on } } })),
                .init("room-minutes", "After", "How long ATLAS is left alone first.", words: "across the room minutes time idle",
                      .from({ (room.setting?.choices ?? []).map { ("\($0)", "\($0) minutes") } }, { room.setting.map { "\($0.minutes)" } ?? "" }, { to in if let to = Int(to) { Task { await room.set { $0.minutes = to } } } }), off: { room.setting?.on != true }),
                .init("room-shows", "It shows", "A song without a video gets the cover. Music videos play without their sound.", words: "across the room covers artists music videos background",
                      .from({ [("both", "Covers and artists"), ("covers", "Covers"), ("artists", "Artists' videos"), ("videos", "Music videos")] }, { room.setting?.shows ?? "" }, { shows in Task { await room.set { $0.shows = shows } } })),
                .init("room-now", "Show it now", "Move the mouse and you are back. F does the same on Now playing.", words: "across the room full screen", .press("Show") { self.openRoom() }),
            ]),
        ] + backup.settings + (isCanary ? [
            .init(name: "Canary", rows: [
                .init("design-refresh", "The new look", "The tabs, the player bar, the covers and every page in the new design. It is still being drawn. ATLAS opens anew in it, and the song plays on.", words: "design refresh rounded corners round theme style beta", .on({ self.isRefreshed }, { self.turnRefresh($0) })),
            ]),
        ] : []) + [
            .init(name: "Updates", rows: [
                .init("update-change", "GitHub key", "ATLAS fetches its updates with it. It is kept in this computer's keychain and nowhere else.", words: "token password github_pat keychain", .press("Change", askKey), off: { !self.updates.takes }),
                .init("phones-update", "Update the iPhone and iPad", "This Mac puts the new ATLAS on them over Wi-Fi, while ATLAS is open here. Off, they only say that there is one. Never while they play or have ATLAS on the screen.", words: "phone ipad wi-fi install xcode", .on({ self.phones.isOn }, { self.phones.isOn = $0 }), off: { !self.phones.can }),
            ]),
        ]
    }

    /// The speaker that has the sound, when it goes there by AirPlay. On an iPhone and an iPad iOS chooses that.
    private var away: String? {
        #if os(macOS)
        airPlay?.isOn == true ? airPlay?.speaker ?? "a speaker" : nil
        #else
        nil
        #endif
    }
    private static let byAirPlay = "\nAirPlay"
    private func comesBack() {
        #if os(macOS)
        airPlay?.leave()
        #endif
    }

    /// Where the updates come from takes a key, and nobody gets it back to look at.
    func askKey() {
        Task { if let key = await library.asks.secret("GitHub key", words: "Save", empty: "Save with nothing in the box to remove it.") { await updates.keep(key: key) } }
    }

    private func some(_ all: [Setting.Choice]) -> Setting.Kind {
        .some(all, { self.library.shows.contains($0) }, { if $1 { self.library.shows.insert($0) } else { self.library.shows.remove($0) } })
    }
}

/// What the tabs at the top show.
enum TabLook: String, CaseIterable, Sendable {
    case both, icons, names
    var words: String { switch self { case .both: "Icons and names"; case .icons: "Icons"; case .names: "Names" } }
}

extension [SettingsPart] {
    /// As they are on an iPhone or an iPad. iOS chooses what the sound goes through, and an app there has no number in a Dock and
    /// no updates of its own. An iPhone has no tabs at the top.
    @MainActor func fold(onPhone: Bool) -> [SettingsPart] {
        let gone: Set<String> = onPhone ? ["inbox-badge", "update-change", "tabs-look", "tabs-now", "phones-update"] : ["inbox-badge", "update-change", "phones-update"]
        // What is another way there than on a computer.
        let says = [
            "room-comes": "On a cable, leave ATLAS open and alone while music plays, and the whole screen becomes the cover or the artist, with words you can read from the couch. It stays away while the sleep timer runs.",
            "tabs-now": "They slide away while Now playing is open. Touch the top of the screen to bring them back.",
            "tabs-look": "At the top of the screen.",
            "room-now": "Touch the screen and you are back. There is a key for it on Now playing too.",
        ]
        return compactMap { part in
            let rows = part.rows.filter { !gone.contains($0.id) }.map { row in
                row.id == "sound-out" ? Setting(row.id, row.name, row.what(), words: row.words, .says, wrong: row.wrong) : says[row.id].map { Setting(row.id, row.name, $0, words: row.words, row.kind, wrong: row.wrong, off: row.off) } ?? row
            }
            return rows.isEmpty ? nil : SettingsPart(name: part.name == "Tabs and Dock" ? "Tabs" : part.name, rows: rows)
        }
    }
}
