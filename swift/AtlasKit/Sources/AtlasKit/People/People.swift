import SwiftUI

// The people behind the music: who made the song that plays, everything of one of them, and which artists are connected
// through them. The engine has the words from Atlas (`engine/src/credits.rs`, `docs/swift/screens.md`, section 17).

struct Person: Decodable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String?
    /// The file of a photo.
    var photo: String?
    /// What they did, on one song or on all of theirs.
    var did: String?
    /// On how many songs they are: of the library's, or together with somebody.
    var songs: Int?
    /// On how many songs of each of two artists they are.
    var here: Int?
    var there: Int?

    /// 0 is for one of the two on the other's songs.
    var connects: String {
        let here = here ?? 0, there = there ?? 0
        return there == 0 ? "On \(plural(here, "song", "songs")) here" : here == 0 ? "On \(there) of their songs" : "\(plural(here, "song", "songs")) here, \(there) there"
    }
}

struct WhoMade: Decodable, Sendable {
    struct Part: Decodable, Hashable, Sendable { var name: String; var people: [Person] }
    var people: Int
    var parts: [Part]
}

struct PersonPage: Decodable, Sendable {
    /// A song, and what they did on it.
    struct Done: Decodable, Sendable {
        var song: Song
        var did: String
        private enum Keys: String, CodingKey { case did }
        init(from decoder: any Decoder) throws {
            song = try Song(from: decoder)
            did = try decoder.container(keyedBy: Keys.self).decodeIfPresent(String.self, forKey: .did) ?? ""
        }
    }
    /// An album with only their songs on it.
    struct On: Decodable, Sendable { var id: String; var name: String?; var artist: String?; var year: Int?; var cover: String?; var tracks: [Done] }

    var id: String
    var name: String?
    var photo: String?
    var did: String?
    /// Their own page, when they are one of the library's artists.
    var artist: String?
    var albums: [On]
    var with: [Person]

    var songs: [Song] {
        albums.flatMap { album in
            album.tracks.map { done in
                var song = done.song
                if (song.cover ?? "").isEmpty { song.cover = album.cover }
                if (song.album ?? "").isEmpty { song.album = album.name }
                return song
            }
        }
    }
    var from: Lineup.From { .init(kind: "person", id: id, name: name, cover: songs.first?.cover) }
    var facts: String { "\(plural(albums.reduce(0) { $0 + $1.tracks.count }, "song", "songs")) // \(plural(albums.count, "release", "releases"))" }
}

/// An artist who is connected with another, and who connects them.
struct Connected: Decodable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String?
    /// How many more connect them than are named.
    var more: Int
    var through: [Person]
}

/// Who made the songs heard lately. Asked for once a song, and only while somebody looks.
@MainActor @Observable
final class PeopleModel {
    enum Told: Sendable { case found(WhoMade), failed(String) }
    private let engine: Engine
    private var kept: [String: Told] = [:]
    @ObservationIgnored private var order: [String] = []
    @ObservationIgnored private var asked: Set<String> = []
    @ObservationIgnored private(set) var asks = 0
    static let most = 40

    init(engine: Engine) { self.engine = engine }

    func told(_ id: String) -> Told? { kept[id] }

    /// A failure is not kept for long, nor that nobody is named: the next look asks again.
    func look(_ id: String, again: Duration = .seconds(5)) async {
        guard kept[id] == nil, asked.insert(id).inserted else { return }
        asks += 1
        // Whoever looks may be gone before the answer is here. It is kept all the same.
        let told = await Task { [engine] () -> Told in
            do throws(Because) { return .found(try await engine.ask("who_made", ["id": .text(id)])) } catch { return .failed(error.why) }
        }.value
        asked.remove(id)
        kept[id] = told
        if case .failed(let why) = told { engine.note("credits: could not be asked for. \(why)") }
        order.removeAll { $0 == id }
        order.append(id)
        if order.count > Self.most { kept[order.removeFirst()] = nil }
        if case .found(let who) = told, who.people > 0 { return }
        Task { [weak self] in
            try? await Task.sleep(for: again)
            self?.stale.insert(id)
        }
    }

    @ObservationIgnored private var stale: Set<String> = []

    /// Forgets what is to be asked again. Called when somebody begins to look.
    func looks(at id: String) async {
        if stale.remove(id) != nil { kept[id] = nil }
        await look(id)
    }
}

// MARK: One person

/// The photo of a person, or a sign for who has none.
struct FaceView: View {
    let app: AppModel
    let photo: String?
    var size = 40.0
    var ground = Color(0xffffff, 0x12 / 255.0)
    @State private var picture: CGImage?
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        ZStack {
            ground
            if let picture { Fitted(picture: picture, box: CGSize(width: size, height: size), down: 0.18).transition(.opacity) } else { SignView(name: "artists", size: 0.46 * size).foregroundStyle(palette.inkFaint) }
        }
        .frame(width: size, height: size)
        .clipped()
        .rounded(.card)
        .task(id: photo) {
            guard let photo else { return picture = nil }
            let path = "/face/\(photo)"
            if let here = app.covers.here(path) { return picture = here }
            let got = await app.covers.picture(path)
            if !Task.isCancelled { withAnimation(calm ? nil : .easeOut(duration: 0.3)) { picture = got } }
        }
        .accessibilityHidden(true)
    }
}

/// Somebody in a list: the photo, the name, a line under it and a number beside it.
struct PersonRow: View {
    let app: AppModel
    let person: Person
    let line: String
    var more = ""
    var side = 16.0, high = 7.0
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button { app.library.go(.person(person.id)) } label: {
            HStack(alignment: .top, spacing: 12) {
                FaceView(app: app, photo: person.photo)
                VStack(alignment: .leading, spacing: 2) {
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        Text(name(person.name)).type(.sans, 14, line: 19).foregroundStyle(palette.ink).frame(maxWidth: .infinity, alignment: .leading)
                        if !more.isEmpty { Text(more).data().foregroundStyle(palette.inkMuted).fixedSize() }
                    }
                    if !line.isEmpty { Text(line).small().foregroundStyle(palette.ink) }
                }
                .multilineTextAlignment(.leading)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
            }
            .padding(.horizontal, side).padding(.vertical, high)
            .background(hovered ? Color(0xffffff, 0x0f / 255.0) : .clear)
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
        .accessibilityElement(children: .combine)
    }
}

// MARK: Beside the song

/// Who made the song that plays, by what they did.
struct PeoplePanel: View {
    let app: AppModel
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let song = app.player.song, told = song.flatMap { app.people.told($0.id) }, says = says(song, told)
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: Refresh.now(6, 4)) {
                Text("Credits").type(.display, Refresh.now(28, 30), line: Refresh.now(28, 30), tracking: Refresh.now(0.012, 0)).textCase(.uppercase).fixedSize().accessibilityAddTraits(.isHeader)
                Text(who(told).map { "\($0.people)" } ?? "").data().foregroundStyle(palette.inkMuted).padding(EdgeInsets(top: 0, leading: 4, bottom: Refresh.now(2, 0), trailing: 0)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: Refresh.now(.bottomLeading, .leading))
            }
            .frame(height: 32)
            if let song { Text([song.title, song.artist].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")).small().lineLimit(1) }
            if !says.words.isEmpty { Text(says.words).bodyText().foregroundStyle(says.wrong ? palette.signal : palette.ink).fixedSize(horizontal: false, vertical: true).padding(.top, 8) }
            if let song, let who = who(told) {
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(who.parts, id: \.name) { part in
                            Text(part.name).label().foregroundStyle(palette.inkFaint).padding(EdgeInsets(top: 16, leading: 16, bottom: 7, trailing: 16)).accessibilityAddTraits(.isHeader)
                            ForEach(part.people) { PersonRow(app: app, person: $0, line: $0.did ?? "", more: ($0.songs ?? 0) > 1 ? plural($0.songs ?? 0, "song", "songs") : "") }
                        }
                    }
                    .padding(.bottom, 10)
                }
                .scrollBounceBehavior(.basedOnSize)
                .fadesOut()
                .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1).offset(y: -1) }
                .padding(.top, 15)
                .padding(.horizontal, -16)
                .id(song.id)
                .transition(.opacity.animation(calm ? nil : .easeOut(duration: 0.32)))
            }
        }
        .task(id: song?.id) { if let song { await app.people.looks(at: song.id) } }
    }

    /// None while nobody is known.
    private func who(_ told: PeopleModel.Told?) -> WhoMade? { if case .found(let who)? = told, who.people > 0 { who } else { nil } }

    private func says(_ song: Song?, _ told: PeopleModel.Told?) -> (words: String, wrong: Bool) {
        guard song != nil else { return ("Play a song to see who made it.", false) }
        return switch told {
        case nil: ("Looking for who made this song.", false)
        case .failed(let why): ("Who made this song could not be asked for. \(why)", true)
        case .found(let who): (who.people > 0 ? "" : "Nobody is named for this song yet: not in MusicBrainz, at Apple Music or in its file.", false)
        }
    }
}

// MARK: Everything of one person

struct PersonView: View {
    let app: AppModel
    let person: PersonPage
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    /// One flat list: somebody who mixed everything has hundreds of songs.
    private struct Line: Identifiable {
        enum Kind { case head(PersonPage.On), song(Int, PersonPage.Done) }
        let id: String, kind: Kind
    }

    private var lines: [Line] {
        var all: [Line] = [], at = 0
        for album in person.albums {
            all.append(.init(id: "a-\(album.id)", kind: .head(album)))
            for done in album.tracks {
                all.append(.init(id: "s-\(at)", kind: .song(at, done)))
                at += 1
            }
        }
        return all
    }

    var body: some View {
        let songs = person.songs, high = window.height, below = clamp(16, 0.03 * high, 34)
        hero(songs).frame(maxWidth: .infinity, minHeight: clamp(180, 0.3 * high, 380) - below, alignment: .bottomLeading).comes(.heading, app.library.here).padding(.bottom, below - 12)
        LazyVStack(alignment: .leading, spacing: 0) {
            ForEach(lines) { line in
                switch line.kind {
                case .head(let album): AlbumLine(app: app, album: album).padding(.top, 32).padding(.bottom, 10).overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) }.padding(.bottom, 1)
                case .song(let at, let done): SongRow(app: app, song: songs[at], nth: at, look: .album, number: done.song.track.map { String(Int($0)) } ?? "", did: done.did) { app.library.play(songs, at: at, from: person.from) }
                }
            }
        }
        .handful(app, songs) { app.library.play(songs, at: $0, from: person.from) }
        if !person.with.isEmpty {
            PeopleHead(words: "Made songs with").padding(.top, 52)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 16, alignment: .top), count: max(1, Int((cards.room + 16) / (230 + 16)))), alignment: .leading, spacing: 4) {
                ForEach(person.with) { PersonRow(app: app, person: $0, line: "\(plural($0.songs ?? 0, "song", "songs")) together", side: 8, high: 8).padding(.leading, -8).padding(.trailing, 8) }
            }
            .padding(.top, 2)
        }
    }

    private func hero(_ songs: [Song]) -> some View {
        let library = app.library, who = name(person.name), face = clamp(150, 0.21 * cards.room, 300), gap = clamp(20, 0.03 * cards.room, 44)
        return HStack(alignment: .bottom, spacing: gap) {
            if let photo = person.photo { FaceView(app: app, photo: photo, size: face, ground: Color(0x050505, 0x4d / 255.0)) }
            VStack(alignment: .leading, spacing: clamp(10, 0.016 * window.height, 18)) {
                ArtistName(name: who, face: .own, logo: nil, overStage: false, isPerson: true, width: cards.room - (person.photo == nil ? 0 : face + gap), high: window.height)
                if let did = person.did, !did.isEmpty { Text(did).bodyText().foregroundStyle(Color(0xf0f1f3)) }
                Text(person.facts).data().foregroundStyle(palette.inkMuted)
                // Beside a photo they are wider than what the smallest window leaves.
                Wrap(gap: 12, down: 12, centres: true) {
                    if !songs.isEmpty {
                        PageKey(sign: "play", words: "Play · \(who)", tint: app.litBy == nil ? nil : app.tint, main: true) { library.play(songs, at: 0, from: person.from) }
                        PageKey(sign: "shuffle", words: "Shuffle · \(who)") { library.shuffle(songs, from: person.from) }
                        PageKey(sign: "playLast", words: "Play Last · \(who)") { library.add(songs, next: false) }
                    }
                    if let artist = person.artist { BracketKey(words: "Artist page", edge: Color(0xffffff, 0x4d / 255.0)) { library.go(.artist(artist)) }.background(Color(0x050505, 0x4d / 255.0), in: KeyShape(round: Refresh.now(0, 6))) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// An album on a person's page: its cover, its name, whose it is, and on how many of its songs they are.
private struct AlbumLine: View {
    let app: AppModel
    let album: PersonPage.On
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 14) {
            Sleeve(app: app, cover: album.cover, of: album.id).frame(width: 60, height: 60).environment(\.coverRound, .card)
            VStack(alignment: .leading, spacing: 3) {
                Button { app.library.go(.album(album.id)) } label: { Text(name(album.name)).underline(hovered).type(.display, 25, line: 27, tracking: 0.01).textCase(.uppercase).multilineTextAlignment(.leading).foregroundStyle(Color(0xf6f6f4)) }
                    .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
                Text([album.artist, album.year.map(String.init)].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")).small().foregroundStyle(palette.inkMuted)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Text(plural(album.tracks.count, "song", "songs")).data().foregroundStyle(palette.inkMuted).fixedSize()
        }
    }
}

struct PeopleHead: View {
    let words: String
    /// Over a part of Favorites, Playlists or the Inbox: larger in the new look.
    var isSection = false
    @Environment(\.window) private var window
    var body: some View {
        let size = isSection && Refresh.isOn ? clamp(28, 0.024 * window.width, 40) : clamp(24, 0.02 * window.width, 36)
        Text(words).type(.display, size, line: size, tracking: 0.012).textCase(.uppercase).accessibilityAddTraits(.isHeader)
    }
}

// MARK: How artists are connected

/// The artists who are connected with one, at the end of their page.
struct ConnectedPart: View {
    let app: AppModel
    let artist: ArtistPage
    let all: [Connected]
    /// They stand in a row that is pushed sideways, each so wide.
    var card: Double?
    @Environment(\.cards) private var cards

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                PeopleHead(words: "Connected with")
                Spacer(minLength: 0)
                BracketKey(words: "With anyone else") { app.library.chain(from: artist) }
            }
            #if os(iOS)
            if let card { PushedRow {
                ForEach(all) { other in
                    VStack(alignment: .leading, spacing: 0) {
                        ArtistCard(app: app, artist: .init(id: other.id, name: other.name)).padding(.bottom, 9)
                        ForEach(other.through.prefix(1)) { ByKey(app: app, person: $0) }
                        let more = other.more + max(0, other.through.count - 1)
                        if more > 0 { More(many: more) }
                    }
                    .frame(width: card)
                }
            } }
            #endif
            if card == nil { LazyVGrid(columns: cards.columns(cards.photo), alignment: .leading, spacing: 28) {
                ForEach(all) { other in
                    VStack(alignment: .leading, spacing: 0) {
                        ArtistCard(app: app, artist: .init(id: other.id, name: other.name)).padding(.bottom, 9)
                        ForEach(other.through) { ByKey(app: app, person: $0) }
                        if other.more > 0 { More(many: other.more) }
                    }
                }
            } }
        }
    }

    private struct More: View {
        let many: Int
        @Environment(\.palette) private var palette
        var body: some View { Text("and \(many) more").data().foregroundStyle(palette.inkMuted) }
    }

    /// Who connects them, and on how many songs of each they are.
    private struct ByKey: View {
        let app: AppModel
        let person: Person
        @State private var hovered = false
        @Environment(\.palette) private var palette

        var body: some View {
            Button { app.library.go(.person(person.id)) } label: {
                VStack(alignment: .leading, spacing: 0) {
                    Text(name(person.name)).underline(hovered).type(.sans, 14, line: 19).foregroundStyle(palette.ink).multilineTextAlignment(.leading)
                    Text(person.connects).data().foregroundStyle(palette.inkMuted).padding(.top, 3).padding(.bottom, 1)
                }
                .padding(.vertical, 6)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.top, 1)
                .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
                .contentShape(.rect)
            }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
            .accessibilityElement(children: .combine)
        }
    }
}
