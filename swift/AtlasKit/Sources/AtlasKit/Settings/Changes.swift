import Foundation

/// What an update brought. The list is today's own (`app/ui/changes.js`), of which this app has a copy.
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
    var id: Int { update }

    static let all: [Change] = words(of: "changes.js", from: "const CHANGES = ").flatMap { try? JSONDecoder().decode([Change].self, from: $0) } ?? []

    /// "Dec 25, 2026".
    var day: String { date.flatMap(Self.day) ?? "Not out yet" }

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
