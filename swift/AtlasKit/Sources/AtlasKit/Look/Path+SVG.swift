import SwiftUI

extension Path {
    /// The path an SVG writes as `d`. All that the signs use: M L H V C S A Z, and the small ones that count from where the pen is.
    init(svg way: String) {
        var path = Path(), numbers: [Double] = [], pen = CGPoint.zero, start = CGPoint.zero, handle: CGPoint?
        let letters = Array(way.utf8)
        var at = 0

        func number() -> Double? {
            while at < letters.count, [32, 44, 10].contains(letters[at]) { at += 1 }
            let from = at
            var dot = false
            while at < letters.count {
                let letter = letters[at]
                if letter == 45 || letter == 43 { if at != from { break } }
                else if letter == 46 { if dot { break }; dot = true }
                else if !(48...57).contains(letter) { break }
                at += 1
            }
            return at == from ? nil : Double(String(decoding: letters[from..<at], as: UTF8.self))
        }
        /// The two flags of an arc may be written with nothing between them: "a5 5 0 1111 7".
        func flag() -> Double? {
            while at < letters.count, [32, 44, 10].contains(letters[at]) { at += 1 }
            guard at < letters.count, letters[at] == 48 || letters[at] == 49 else { return nil }
            at += 1
            return Double(letters[at - 1] - 48)
        }

        var command: UInt8 = 0
        while at < letters.count {
            if [32, 44, 10].contains(letters[at]) { at += 1; continue }
            if (65...122).contains(letters[at]) { command = letters[at]; at += 1 }
            let small = command >= 97, kind = small ? command - 32 : command
            let from = small ? pen : .zero
            func point(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: from.x + x, y: from.y + y) }
            numbers.removeAll()
            let many = switch kind { case 77, 76: 2; case 72, 86: 1; case 67: 6; case 83: 4; case 65: 7; default: 0 }
            for place in 0..<many {
                guard let one = kind == 65 && (place == 3 || place == 4) ? flag() : number() else { self = path; return }
                numbers.append(one)
            }
            var held: CGPoint?
            switch kind {
            case 77: // M
                pen = point(numbers[0], numbers[1])
                start = pen
                path.move(to: pen)
                command = small ? 108 : 76
            case 76: pen = point(numbers[0], numbers[1]); path.addLine(to: pen)
            case 72: pen = CGPoint(x: from.x + numbers[0], y: pen.y); path.addLine(to: pen)
            case 86: pen = CGPoint(x: pen.x, y: from.y + numbers[0]); path.addLine(to: pen)
            case 67, 83: // C, S
                let first = kind == 67 ? point(numbers[0], numbers[1]) : handle.map { CGPoint(x: 2 * pen.x - $0.x, y: 2 * pen.y - $0.y) } ?? pen
                let rest = numbers.suffix(4).map { $0 }
                held = point(rest[0], rest[1])
                pen = point(rest[2], rest[3])
                path.addCurve(to: pen, control1: first, control2: held!)
            case 65: // A
                let to = point(numbers[5], numbers[6])
                path.arc(from: pen, to: to, radius: CGSize(width: numbers[0], height: numbers[1]), turned: numbers[2], large: numbers[3] == 1, sweep: numbers[4] == 1)
                pen = to
            case 90: path.closeSubpath(); pen = start // Z
            default: self = path; return
            }
            handle = held
        }
        self = path
    }

    /// An arc from one place to another on an ellipse, as SVG has it (its notes, F.6.5).
    private mutating func arc(from: CGPoint, to: CGPoint, radius: CGSize, turned: Double, large: Bool, sweep: Bool) {
        var (rx, ry) = (abs(radius.width), abs(radius.height))
        guard rx > 0, ry > 0, from != to else { return addLine(to: to) }
        let tilt = turned * .pi / 180, dx = (from.x - to.x) / 2, dy = (from.y - to.y) / 2
        let x = cos(tilt) * dx + sin(tilt) * dy, y = cos(tilt) * dy - sin(tilt) * dx
        let grows = x * x / (rx * rx) + y * y / (ry * ry)
        if grows > 1 { rx *= grows.squareRoot(); ry *= grows.squareRoot() }
        let below = rx * rx * y * y + ry * ry * x * x
        let much = (max(0, rx * rx * ry * ry - below) / below).squareRoot() * (large == sweep ? -1 : 1)
        let (mx, my) = (much * rx * y / ry, -much * ry * x / rx)
        let first = atan2((y - my) / ry, (x - mx) / rx), last = atan2((-y - my) / ry, (-x - mx) / rx)
        var way = last - first
        if sweep && way < 0 { way += 2 * .pi }
        if !sweep && way > 0 { way -= 2 * .pi }
        let shape = CGAffineTransform(translationX: cos(tilt) * mx - sin(tilt) * my + (from.x + to.x) / 2, y: sin(tilt) * mx + cos(tilt) * my + (from.y + to.y) / 2).rotated(by: tilt).scaledBy(x: rx, y: ry)
        addRelativeArc(center: .zero, radius: 1, startAngle: .radians(first), delta: .radians(way), transform: shape)
    }
}
