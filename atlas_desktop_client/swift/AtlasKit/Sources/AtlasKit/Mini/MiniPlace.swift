import CoreGraphics
import Foundation

/// Where the mini player stands, how large it is, and which way it grows. The rule is today's (`engine/src/mini.rs`).
/// Everything counts from the top left corner of the first screen, and down.
struct MiniPlace: Codable, Equatable {
    /// The two forms it has: the cover with the song and its keys at the right of it, or a large cover with those under it.
    enum Shape: String, Codable {
        case strip, cover
        var size: CGSize { self == .strip ? CGSize(width: 380, height: 104) : CGSize(width: 300, height: 416) }
        var other: Shape { self == .strip ? .cover : .strip }
    }

    /// How far from the edges of the screen it stands the first time.
    static let gap = 24.0

    var shape = Shape.strip
    /// Its top left corner, as it was left.
    var x: Double?, y: Double?
    /// Pinned, it stays in sight when the whole of ATLAS is hidden.
    var pinned = false

    init(shape: Shape = .strip, at: CGPoint? = nil, pinned: Bool = false) { (self.shape, x, y, self.pinned) = (shape, at.map { Double($0.x) }, at.map { Double($0.y) }, pinned) }

    var at: CGPoint? {
        get { if let x, let y { CGPoint(x: x, y: y) } else { nil } }
        set { (x, y) = (newValue.map { Double($0.x) }, newValue.map { Double($0.y) }) }
    }

    /// What was kept. Anything else gives what a new app starts with.
    static func read(_ kept: String?) -> MiniPlace { kept.flatMap { try? JSONDecoder().decode(MiniPlace.self, from: Data($0.utf8)) } ?? MiniPlace() }
    var kept: String { (try? JSONEncoder().encode(self)).map { String(decoding: $0, as: UTF8.self) } ?? "" }

    /// Where it opens: where it was left, and on the screen whole. With that screen gone, or the first time, in the bottom
    /// right corner of the screen that the large window is on.
    func opens(_ screens: [CGRect], beside: CGRect?) -> CGPoint? {
        if let at, let screen = Self.screen(of: CGRect(origin: at, size: shape.size), screens) { return Self.whole(CGRect(origin: at, size: shape.size), on: screen) }
        guard let screen = beside ?? screens.first else { return nil }
        return Self.whole(CGRect(origin: CGPoint(x: screen.maxX - shape.size.width - Self.gap, y: screen.maxY - shape.size.height - Self.gap), size: shape.size), on: screen)
    }

    /// Takes the other form and says where it goes with that. The sides that are nearest to the edges of the screen stay
    /// where they are, so from the bottom right corner it grows up and to the left.
    mutating func turns(from now: CGPoint, _ screens: [CGRect]) -> CGPoint {
        let before = CGRect(origin: now, size: shape.size), size = shape.other.size
        shape = shape.other
        var to = now
        if let screen = Self.screen(of: before, screens) {
            let corner = CGPoint(x: before.midX > screen.midX ? before.maxX - size.width : before.minX, y: before.midY > screen.midY ? before.maxY - size.height : before.minY)
            to = Self.whole(CGRect(origin: corner, size: size), on: screen)
        }
        at = to
        return to
    }

    /// The screen that has the most of it.
    private static func screen(of window: CGRect, _ screens: [CGRect]) -> CGRect? {
        screens.map { ($0, $0.intersection(window)) }.filter { !$0.1.isEmpty }.max { $0.1.width * $0.1.height < $1.1.width * $1.1.height }?.0
    }

    /// One that is larger than the screen keeps its top left corner on it.
    private static func whole(_ window: CGRect, on screen: CGRect) -> CGPoint {
        CGPoint(x: max(screen.minX, min(window.minX, screen.maxX - window.width)), y: max(screen.minY, min(window.minY, screen.maxY - window.height)))
    }
}
