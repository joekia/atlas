import Foundation
#if os(iOS)
import UIKit
#endif

/// What an update brought. The apps for the Mac, the iPhone and the iPad have a list of their own (`swift/changes.js`), and count by
/// themselves. What came before it is today's (`app/ui/changes.js`), which is Windows' alone from then on. The app has a copy of each.
struct Change: Decodable, Identifiable, Sendable {
    let update: Int
    let version: String
    /// None until the day it goes out.
    let date: String?
    let name: String
    private(set) var new: [String]
    private(set) var better: [String]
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
    /// Today's, until the first of the Mac's own: what came to Windows after that is not in this app.
    static let before = all.filter { ($0.date ?? "9") < (macs.last?.date ?? "9") }
    #if os(macOS)
    static let isMac = true
    @MainActor static let shown = list(for: "Mac")
    #else
    static let isMac = false
    @MainActor static let shown = list(for: UIDevice.current.userInterfaceIdiom == .pad ? "iPad" : "iPhone")
    #endif

    /// What Settings has at the top, and what is under it. A line that is for one kind of device begins with it: "iPhone: ". On that
    /// one it stands without, the Mac has those of the others too, and an iPhone and an iPad only their own.
    static func list(for device: String) -> [Change] {
        let kinds = ["Mac", "iPhone", "iPad", "iPhone and iPad"]
        func read(_ line: String) -> String? {
            guard let kind = kinds.first(where: { line.hasPrefix("\($0): ") }) else { return line }
            if kind.contains(device) {
                let rest = line.dropFirst(kind.count + 2)
                return rest.prefix(1).uppercased() + rest.dropFirst()
            }
            return device == "Mac" ? line : nil
        }
        return macs.map { one in
            var one = one
            (one.new, one.better) = (one.new.compactMap(read), one.better.compactMap(read))
            return one
        }.filter { !($0.new + $0.better).isEmpty } + before
    }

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
