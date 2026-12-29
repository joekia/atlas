import CoreGraphics
import Foundation

/// A cover that moves, cut to the 3:4 that the iPhone's lock screen wants. The covers are square, and iOS takes no square.
///
/// Nothing is drawn anew: the copy says in its table of contents that only the middle of the picture is to be shown (a
/// "clean aperture", the `clap` box of ISO 14496-12). That takes no graphics chip, which a locked iPhone does not give.
enum Tall {
    /// The middle of a picture this large.
    static func middle(_ wide: Int, _ high: Int) -> (wide: Int, high: Int) { (min(wide, high * 3 / 4) & ~1, min(high, wide * 4 / 3) & ~1) }

    static func middle(_ picture: CGImage) -> CGImage? {
        let part = middle(picture.width, picture.height)
        return picture.cropping(to: CGRect(x: (picture.width - part.wide) / 2, y: (picture.height - part.high) / 2, width: part.wide, height: part.high))
    }

    /// The copy of this video, made once. The last few are kept.
    static func copy(of file: URL, in folder: URL, most: Int = 8) throws -> URL {
        let to = folder.appending(path: file.lastPathComponent), files = FileManager.default
        if files.fileExists(atPath: to.path) { return to }
        let whole = try Data(contentsOf: file, options: .alwaysMapped)
        guard let cut = cut(whole) else { throw Because(why: "\(file.lastPathComponent) can't be cut to the shape of the lock screen.") }
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        let old = try files.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.contentModificationDateKey])
            .map { ($0, (try? $0.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast) }.sorted { $0.1 > $1.1 }
        for one in old.dropFirst(most - 1) { try? files.removeItem(at: one.0) }
        // All of it or nothing: iOS may ask twice at the same time.
        let part = folder.appending(path: UUID().uuidString)
        files.createFile(atPath: part.path, contents: nil)
        do {
            let hand = try FileHandle(forWritingTo: part)
            for piece in [whole[..<cut.moov.lowerBound], cut.new, whole[cut.moov.upperBound...]] { try hand.write(contentsOf: piece) }
            try hand.close()
            _ = try files.replaceItemAt(to, withItemAt: part)
        } catch {
            try? files.removeItem(at: part)
            throw error
        }
        return to
    }

    private struct Box { var kind: String, from: Int, body: Int, to: Int }

    /// The boxes that lie side by side here. None when it is not what it says it is.
    private static func boxes(_ data: Data, _ from: Int, _ to: Int) -> [Box]? {
        var all: [Box] = [], at = from
        while at < to {
            guard at + 8 <= to else { return nil }
            var long = Int(read(data, at)), head = 8
            if long == 1 {
                guard at + 16 <= to, read(data, at + 8) < 0x1000 else { return nil }
                (long, head) = (Int(read(data, at + 8)) << 32 | Int(read(data, at + 12)), 16)
            } else if long == 0 { long = to - at }
            guard long >= head, long <= to - at else { return nil }
            all.append(Box(kind: String(decoding: data[(data.startIndex + at + 4)..<(data.startIndex + at + 8)], as: UTF8.self), from: at, body: at + head, to: at + long))
            at += long
        }
        return all
    }

    private static func read(_ data: Data, _ at: Int) -> UInt32 { (0..<4).reduce(0) { $0 << 8 | UInt32(data[data.startIndex + at + $1]) } }
    private static func write(_ value: UInt32, _ data: inout Data, _ at: Int) { for byte in 0..<4 { data[data.startIndex + at + byte] = UInt8(truncatingIfNeeded: value >> (24 - 8 * byte)) } }

    /// The table of contents with the mark in it, and where the old one lies.
    static func cut(_ whole: Data) -> (moov: Range<Int>, new: Data)? {
        guard let top = boxes(whole, 0, whole.count), let moov = top.first(where: { $0.kind == "moov" }), moov.body - moov.from == 8, !top.contains(where: { $0.kind == "moof" }) else { return nil }
        var new = Data(whole[(whole.startIndex + moov.from)..<(whole.startIndex + moov.to)])
        /// The boxes on the way down to this one, each in the one before.
        func way(_ path: [String], in box: Box) -> [Box]? {
            var way = [box]
            for kind in path {
                guard let last = way.last, let next = boxes(new, last.body, last.to)?.first(where: { $0.kind == kind }) else { return nil }
                way.append(next)
            }
            return way
        }
        let all = Box(kind: "moov", from: 0, body: 8, to: new.count)
        guard let tracks = boxes(new, 8, new.count)?.filter({ $0.kind == "trak" }) else { return nil }
        for track in tracks {
            guard let down = way(["mdia", "minf", "stbl", "stsd"], in: track), way(["mdia", "minf", "vmhd"], in: track) != nil, let table = down.last, table.to - table.body >= 16,
                  read(new, table.body + 4) == 1, let entry = boxes(new, table.body + 8, table.to)?.first, entry.to - entry.body >= 78,
                  boxes(new, entry.body + 78, entry.to)?.contains(where: { $0.kind == "clap" }) == false, let head = way(["tkhd"], in: track)?.last, head.to - head.body >= 84 else { continue }
            let size = read(new, entry.body + 24), part = middle(Int(size >> 16), Int(size & 0xffff))
            guard part.wide > 0, part.high > 0 else { return nil }
            var clap = Data(count: 40)
            write(40, &clap, 0)
            clap.replaceSubrange(4..<8, with: Data("clap".utf8))
            for (at, value) in [part.wide, 1, part.high, 1, 0, 1, 0, 1].enumerated() { write(UInt32(value), &clap, 8 + 4 * at) }
            // Where the pictures lie further on now, every track has to know.
            if top.contains(where: { $0.kind == "mdat" && $0.from > moov.from }) {
                for one in tracks {
                    guard let places = way(["mdia", "minf", "stbl"], in: one)?.last, let inside = boxes(new, places.body, places.to), let list = inside.first(where: { ["stco", "co64"].contains($0.kind) }), list.to - list.body >= 8 else { return nil }
                    let step = list.kind == "stco" ? 4 : 8, many = Int(read(new, list.body + 4))
                    guard list.body + 8 + many * step <= list.to else { return nil }
                    for at in 0..<many {
                        let low = list.body + 8 + at * step + step - 4, (sum, over) = read(new, low).addingReportingOverflow(40)
                        guard !over || step == 8 else { return nil }
                        write(sum, &new, low)
                        if over { write(read(new, low - 4) + 1, &new, low - 4) }
                    }
                }
            }
            // How large it is shown, in 16.16.
            write(UInt32(part.wide) << 16, &new, head.to - 8)
            write(UInt32(part.high) << 16, &new, head.to - 4)
            for box in [all] + down + [entry] { write(read(new, box.from) + 40, &new, box.from) }
            new.insert(contentsOf: clap, at: entry.to)
            return (moov.from..<moov.to, new)
        }
        return nil
    }
}
