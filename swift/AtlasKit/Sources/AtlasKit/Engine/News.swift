import Foundation

/// A song, as the engine tells it (`engine/src/browse.rs`). It goes back to the engine as it came.
public struct Song: Codable, Hashable, Sendable, Identifiable {
    public var id: String
    public var title: String?
    public var artist: String?
    public var album: String?
    public var album_id: String?
    public var artist_id: String?
    public var cover: String?
    public var seconds: Double?
    public var readout: String?
    public var track: Double?
    public var disc: Double?
    /// Its place in a playlist, from 1.
    public var at: Int?
    /// How often it was played: "31 plays".
    public var heard: String?
    public var loved: Bool?
    public var bpm: Double?
    public var genres: Json?
    public var facts: Json?
    /// Lined up by autoplay, or added by hand.
    public var auto: Bool?
    public var added: Bool?

    public init(id: String, title: String? = nil) { (self.id, self.title) = (id, title) }
}

/// How the player stands: `Player::shown` in `engine/src/player.rs`, field by field. `docs/PLAYER.md` says what each is for.
public struct Shown: Codable, Equatable, Sendable {
    public struct Signal: Codable, Equatable, Sendable {
        public var format = "Audio", mode = "Source", tone = "", more = "Output details appear when playback starts."
    }
    public struct Key: Codable, Equatable, Sendable {
        public var sign: String
        public var words: String
        public var can: Bool
        public var on: Bool?
    }
    public struct Keys: Codable, Equatable, Sendable {
        public var play = Key(sign: "play", words: "Play", can: false)
        public var previous = Key(sign: "previous", words: "Previous", can: false)
        public var next = Key(sign: "next", words: "Next", can: false)
        public var love = Key(sign: "love", words: "Love", can: false)
        public var shuffle = Key(sign: "shuffle", words: "Shuffle is off", can: false)
        public var `repeat` = Key(sign: "repeat", words: "Repeat is off", can: false)
    }
    public struct Mix: Codable, Equatable, Sendable {
        public var words: String
        public var tempo: String?
        public var on: Bool?
    }
    public struct Volume: Codable, Equatable, Sendable {
        public var percent: Double = 100
        public var words = ""
    }
    public struct Says: Codable, Equatable, Sendable {
        public var number = 0
        public var words = ""
        public var wrong = false
        /// How long it stays, in ms. None when it stands until something else is said.
        public var stays: Double?
    }
    /// What the second player is to do.
    public struct Other: Codable, Equatable, Sendable {
        public var number: Int
        public var song: String
        public var from: Double?
        public var on: Bool
        public var jumps: Int
        public var to: Double?
    }

    public var turn = 0
    public var song: Song?
    public var serial: Int?
    public var goes = false
    public var moves = false
    public var opening = false
    public var settles = false
    public var at: Double = 0
    public var length: Double = 0
    public var can_jump = false
    public var sound = ""
    public var by: String?
    public var play = 0
    public var signal = Signal()
    public var keys = Keys()
    public var mix: Mix?
    public var volume = Volume()
    public var says = Says()
    public var other: Other?
    public var engine = true
    public var upto = 0

    public init() {}
}

/// The queue, as the engine last told it (`engine/src/queue.rs`).
public struct Lineup: Decodable, Equatable, Sendable {
    public struct From: Codable, Equatable, Sendable {
        public var kind: String?
        public var id: String?
        public var name: String?
        public var cover: String?
    }
    public enum Sleep: Decodable, Equatable, Sendable {
        case afterSong, at(Double)
        public init(from decoder: any Decoder) throws {
            let one = try decoder.singleValueContainer()
            if let time = try? one.decode(Double.self) { self = .at(time) } else { self = .afterSong }
        }
    }

    public var songs: [Song] = []
    /// A number for each song, which it keeps for as long as it is in the queue.
    public var serials: [Int] = []
    /// Where the current song is in `songs`.
    public var at: Int?
    public var `repeat` = "off"
    public var shuffle = false
    public var from: From?
    public var sleep: Sleep?
    public var mix: Json?
    /// How many songs can be brought back.
    public var cleared = 0

    public init() {}

    public var current: Song? { at.flatMap { songs.indices.contains($0) ? songs[$0] : nil } }

    enum CodingKeys: String, CodingKey { case songs, serials, at, `repeat`, shuffle, from, sleep, mix, cleared }

    public init(from decoder: any Decoder) throws {
        let told = try decoder.container(keyedBy: CodingKeys.self)
        songs = try told.decode([Song].self, forKey: .songs)
        serials = try told.decodeIfPresent([Int].self, forKey: .serials) ?? []
        at = try told.decodeIfPresent(Int.self, forKey: .at)
        `repeat` = try told.decodeIfPresent(String.self, forKey: .repeat) ?? "off"
        shuffle = try told.decodeIfPresent(Bool.self, forKey: .shuffle) ?? false
        from = try told.decodeIfPresent(From.self, forKey: .from)
        sleep = try told.decodeIfPresent(Sleep.self, forKey: .sleep)
        mix = try told.decodeIfPresent(Json.self, forKey: .mix)
        cleared = try told.decodeIfPresent(Int.self, forKey: .cleared) ?? 0
    }
}

/// What the engine answers to a press, or tells by itself: how the player stands, and the queue when that changed.
public struct News: Decodable, Sendable {
    public var player: Shown
    public var lineup: Lineup?

    enum CodingKeys: String, CodingKey { case player, songs }

    init(player: Shown, lineup: Lineup?) { (self.player, self.lineup) = (player, lineup) }

    public init(from decoder: any Decoder) throws {
        let told = try decoder.container(keyedBy: CodingKeys.self)
        player = try told.decode(Shown.self, forKey: .player)
        lineup = told.contains(.songs) ? try Lineup(from: decoder) : nil
    }
}

/// Who is signed in, or what to put on the sign-in screen.
public struct Session: Decodable, Equatable, Sendable {
    public var signed_in: Bool
    public var address: String?
    public var user: String?
    public var note: String?
    public var offline: Bool?
    public var why: String?
    public var can_retry: Bool?
}
