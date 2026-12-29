import Foundation

/// What an update brought. The Mac's app has a list of its own (`swift/changes.js`), and counts by itself. What came before it, and
/// what an iPhone shows, is today's (`app/ui/changes.js`). The app has a copy of each.
struct Change: Decodable, Identifiable, Sendable {
    let update: Int
    let version: String
    /// None until the day it goes out.
    let date: String?
    let name: String
    let new: [String]
    let better: [String]
    /// The number of its own screen, where it has one.
    let release: Int?
    /// One of the Mac's own.
    private(set) var isMacs = false
    var id: String { isMacs ? "mac-\(update)" : "\(update)" }
    private enum CodingKeys: CodingKey { case update, version, date, name, new, better, release }

    /// Today's.
    static let all = list("changes.js")
    /// The Mac's own.
    static let macs = list("mac-changes.js").map { one in
        var one = one
        one.isMacs = true
        return one
    }
    /// What Settings has at the top, and what is under it.
    #if os(macOS)
    static let shown = macs + all
    #else
    static let shown = all
    #endif

    private static func list(_ file: String) -> [Change] { words(of: file, from: "const CHANGES = ").flatMap { try? JSONDecoder().decode([Change].self, from: $0) } ?? [] }

    /// "Dec 25, 2026".
    var day: String { date.flatMap(Self.day) ?? "Not out yet" }

    /// The day it was published, for the newest of the Mac's: an app can't have that in it. `made` is when the newest there is was
    /// published, and `written` when what this app was built from was. An app that is newer than what is published is not out yet.
    func day(made: String?, written: Date?) -> String {
        guard isMacs, date == nil, let made, let out = try? Date(made, strategy: .iso8601), written.map({ $0 <= out }) ?? true else { return day }
        return out.formatted(Date.FormatStyle(locale: Locale(identifier: "en_US")).month(.abbreviated).day().year())
    }

    static func day(_ date: String) -> String? {
        guard let day = try? Date.ISO8601FormatStyle(timeZone: .current).year().month().day().parse(date) else { return nil }
        return day.formatted(Date.FormatStyle(locale: Locale(identifier: "en_US")).month(.abbreviated).day().year())
    }

    /// The JSON in one of today's scripts, which ends with a semicolon.
    static func words(of file: String, from start: String) -> Data? {
        guard let place = Bundle.module.url(forResource: file, withExtension: nil, subdirectory: "Words"), let all = try? String(contentsOf: place, encoding: .utf8), let from = all.range(of: start), let to = all.range(of: "];", options: .backwards) else { return nil }
        return Data((all[from.upperBound..<to.lowerBound] + "]").utf8)
    }
}
