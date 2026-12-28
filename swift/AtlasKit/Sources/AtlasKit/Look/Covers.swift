import ImageIO
import SwiftUI

/// The pictures of covers, read off the main thread and kept while there is room.
@MainActor @Observable
final class Covers {
    final class Kept { let picture: CGImage; init(_ picture: CGImage) { self.picture = picture } }

    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let kept = NSCache<NSString, Kept>()
    @ObservationIgnored private var asked: [String: Task<CGImage?, Never>] = [:]
    /// Those that did not come: how often each was asked for, and when it may be again. At the start, and on the way, the server is
    /// often not there yet, and the song at the foot would stay without its cover until the next one.
    @ObservationIgnored private var missed: [String: (times: Int, next: ContinuousClock.Instant)] = [:]
    /// Goes up when those that are missing may be asked for again.
    private(set) var round = 0

    /// Navidrome can be reached. After a while without it all are asked for again, otherwise each a few times, at longer and longer waits.
    func isUp(again: Bool, now: ContinuousClock.Instant = .now) {
        if again { for path in missed.keys { missed[path] = (0, now) } }
        if missed.values.contains(where: { $0.times < 6 && $0.next <= now }) { round += 1 }
    }
    private func misses(_ path: String) {
        let times = (missed[path]?.times ?? 0) + 1
        missed[path] = (times, .now + .seconds(1 << times))
    }

    init(engine: Engine) {
        self.engine = engine
        kept.totalCostLimit = 96 << 20
    }

    /// `turn` is for a cover that can change: another one each time it did.
    nonisolated static func path(_ cover: String?, _ size: String = "400", turn: String? = nil) -> String? {
        guard let cover, !cover.isEmpty, let id = cover.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(.init(charactersIn: "-_.!~*'()"))) else { return nil }
        return "/cover/\(id)/\(size)" + (turn.flatMap { $0.isEmpty ? nil : "/v\($0)" } ?? "")
    }

    func here(_ path: String) -> CGImage? { kept.object(forKey: path as NSString)?.picture }

    /// The picture, or none when it can't be had. Asked once, however many wait for it.
    func picture(_ path: String, most: Int = 4096) async -> CGImage? {
        // One that was read smaller is another picture.
        let name = most == 4096 ? path : "\(path)#\(most)"
        if let picture = here(name) { return picture }
        if let task = asked[name] { return await task.value }
        let task = Task { () -> CGImage? in
            guard let answer = try? await engine.media(path) else { misses(path); return nil }
            missed[path] = nil
            return await Self.read(answer.body, most: most)
        }
        asked[name] = task
        let picture = await task.value
        asked[name] = nil
        if let picture { kept.setObject(Kept(picture), forKey: name as NSString, cost: picture.bytesPerRow * picture.height) }
        return picture
    }

    /// Unpacked here, and not when it is first drawn.
    @concurrent private static func read(_ bytes: Data, most: Int) async -> CGImage? {
        guard let source = CGImageSourceCreateWithData(bytes as CFData, nil) else { return nil }
        let how = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceShouldCacheImmediately: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: most] as [CFString: Any]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, how as CFDictionary)
    }
}
