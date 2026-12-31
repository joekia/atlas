import QuartzCore
import SwiftUI

// The covers of Daily mix and On this day (Joey, Dec 31, 2026: "C looks good"): the app's icon, large, with covers for its dots.
// Every measure is one of the draft's 880 to a side (`docs/DIAL.md`), and Windows draws from the same ones.

/// What such a cover shows. The dots come from the engine, so that every device has the same.
struct DayDial: Equatable, Sendable {
    struct Dot: Equatable, Sendable {
        /// None where nothing of it is in the library.
        var cover: String?
        /// Hollow without: nothing was heard that year.
        var isFull = true
        /// What stands under the middle while the pointer is here.
        var words = ""
        /// The pointer rests here.
        var stops: Bool { isFull && cover?.isEmpty == false }
    }
    var title: String
    /// "2026-12-31".
    var day: String
    /// None while they are asked for.
    var dots: [Dot]
    /// How long it rests on each and how long a move takes, in seconds.
    var rests = 1.2, moves = 0.5
    /// The one it stands on where nothing may move: the last, or else the first.
    var standsOnLast = false

    /// "31 DEC", "31", "DEC".
    var date: String { "\(number) \(month)" }
    var number: String { String(Int(day.suffix(2)) ?? 0) }
    var month: String {
        let all = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"], at = (Int(day.dropFirst(5).prefix(2)) ?? 0) - 1
        return all.indices.contains(at) ? all[at] : ""
    }
    var stops: [Int] { dots.indices.filter { dots[$0].stops } }

    static let side = 880.0, middle = CGPoint(x: 440, y: 413.6), far = 280.0
    /// Where a dot stands, in degrees against the clock from three o'clock.
    func angle(_ at: Double) -> Double { dots.count < 2 ? 90 : 214 - 248 * at / Double(dots.count - 1) }
    func place(_ at: Double) -> CGPoint {
        let angle = angle(at) * .pi / 180
        return CGPoint(x: Self.middle.x + Self.far * cos(angle), y: Self.middle.y - Self.far * sin(angle))
    }
    /// How large a dot is. More than eleven stand closer, and are smaller.
    var wide: Double { dots.count < 2 ? 56 : min(56, 0.55 * Self.far * 248 * .pi / 180 / Double(dots.count - 1)) }
    /// How large letters are where one point is so many of the 880: never smaller than 9 points.
    static func letters(_ size: Double, _ one: Double) -> Double { max(size, 9 / one) }
    /// How much of a dot is under the pointer, from 0 to 1.
    static func near(_ dot: Int, _ at: Double) -> Double { exp(-pow(Double(dot) - at, 2) / 0.45) }
}

/// The cover, as large as its place.
struct DayCover: View {
    let app: AppModel
    let dial: DayDial
    @State private var isSeen = false
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        // What cannot be seen does not move.
        let goes = isSeen && !calm && !app.nowCovers && !app.isCovered && !app.settings.isOpen
        Color(0x050505).aspectRatio(1, contentMode: .fit)
            .overlay { Turning(dial: dial, covers: app.covers, round: app.covers.round, goes: goes) }
            .overlay { Canvas(rendersAsynchronously: false) { pen, room in Self.still(dial, &pen, room.width / DayDial.side) } }
            .cutAsPicture()
            .onScrollVisibilityChange(threshold: 0.15) { isSeen = $0 }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("\(dial.title), \(dial.date.lowercased())")
    }

    /// All that stays where it is: the line round it, the date, the icon and the name.
    private static func still(_ dial: DayDial, _ pen: inout GraphicsContext, _ one: Double) {
        pen.scaleBy(x: one, y: one)
        let ink = Color(0xecebe7), a = 34.0, b = DayDial.side - 34
        // Never thinner than half a point.
        let thin = max(2, 0.5 / one)
        pen.stroke(Path(CGRect(x: a, y: a, width: b - a, height: b - a)), with: .color(ink.opacity(60 / 255.0)), lineWidth: thin)
        var ticks = Path()
        for (x, way) in [(a, -1.0), (b, 1)] {
            for (y, down) in [(a, -1.0), (b, 1)] {
                ticks.move(to: CGPoint(x: x, y: y)); ticks.addLine(to: CGPoint(x: x + 22 * way, y: y))
                ticks.move(to: CGPoint(x: x, y: y)); ticks.addLine(to: CGPoint(x: x, y: y + 22 * down))
            }
        }
        pen.stroke(ticks, with: .color(ink.opacity(120 / 255.0)), lineWidth: thin)
        func write(_ words: String, _ face: Face, _ size: Double, _ apart: Double, _ ink: Color, _ at: CGPoint, _ anchor: UnitPoint) {
            pen.draw(Text(words).font(face.font(size)).tracking(apart).foregroundStyle(ink), at: at, anchor: anchor)
        }
        let small = DayDial.letters(24, one)
        write(dial.date, .mono, small, small / 8, Color(0xaaa8a2), CGPoint(x: 66, y: 62 + 0.66 * small), .leading)
        icon(&pen, CGPoint(x: DayDial.side - 104, y: 86), 40, ink)
        write(dial.title.uppercased(), .display, 132, 5, ink, CGPoint(x: DayDial.middle.x + 2.5, y: 766), .center)
        if !dial.dots.isEmpty, dial.stops.isEmpty {
            // Nothing of it is in the library: the middle has the day.
            pen.stroke(Path(ellipseIn: CGRect(x: DayDial.middle.x - 180, y: DayDial.middle.y - 180, width: 360, height: 360)), with: .color(ink), lineWidth: 8)
            write(dial.number, .display, 200, 4, ink, CGPoint(x: DayDial.middle.x + 2, y: DayDial.middle.y - 12), .center)
            write(dial.month, .mono, 30, 4, Color(0xaaa8a2), CGPoint(x: DayDial.middle.x + 2, y: DayDial.middle.y + 104), .center)
        }
    }

    /// The app's icon.
    static func icon(_ pen: inout GraphicsContext, _ at: CGPoint, _ far: Double, _ ink: Color) {
        let dots = [(225, 0.085), (202, 0.095), (176, 0.105), (148, 0.11), (119, 0.115), (90, 0.12), (61, 0.125), (33, 0.18), (5, 0.085), (-20, 0.085), (-45, 0.085)]
        for (nth, (angle, size)) in dots.enumerated() {
            let turn = Double(angle) * .pi / 180, half = far * size, box = CGRect(x: at.x + far * cos(turn) - half, y: at.y - far * sin(turn) - half, width: 2 * half, height: 2 * half)
            if nth < 8 { pen.fill(Path(ellipseIn: box), with: .color(ink)) } else { pen.stroke(Path(ellipseIn: box.insetBy(dx: 1, dy: 1)), with: .color(ink), lineWidth: 2) }
        }
        let wide = max(2, 0.08 * far), ring = 0.55 * far - wide / 2
        pen.stroke(Path(ellipseIn: CGRect(x: at.x - ring, y: at.y - ring, width: 2 * ring, height: 2 * ring)), with: .color(ink), lineWidth: wide)
        var hand = Path()
        hand.move(to: at)
        hand.addLine(to: CGPoint(x: at.x + 0.44 * far * cos(37 * .pi / 180), y: at.y - 0.44 * far * sin(37 * .pi / 180)))
        pen.stroke(hand, with: .color(ink), lineWidth: wide)
    }
}

/// The same where there is room for a stamp only, in the player and in the queue: the dots of the icon, filled as far as the list
/// is, and in the middle the cover of the song that plays. It has no words and no line round it.
struct DayStamp: View {
    let covers: Covers
    let path: String?
    /// Which of the eleven the pointer is at.
    let at: Int

    var body: some View {
        GeometryReader { room in
            let side = min(room.size.width, room.size.height)
            ZStack {
                Color(0x050505)
                Canvas { pen, _ in
                    let ink = Color(0xecebe7), middle = CGPoint(x: side / 2, y: side / 2), far = 0.4 * side
                    for nth in 0..<11 {
                        let turn = (225 - 27 * Double(nth)) * .pi / 180, half = side * (nth == at ? 0.06 : 0.034)
                        let box = CGRect(x: middle.x + far * cos(turn) - half, y: middle.y - far * sin(turn) - half, width: 2 * half, height: 2 * half)
                        if nth <= at { pen.fill(Path(ellipseIn: box), with: .color(ink)) } else { pen.stroke(Path(ellipseIn: box.insetBy(dx: 0.35, dy: 0.35)), with: .color(ink.opacity(0.6)), lineWidth: 0.7) }
                    }
                    let turn = (225 - 27 * Double(at)) * .pi / 180
                    var hand = Path()
                    hand.move(to: CGPoint(x: middle.x + 0.25 * side * cos(turn), y: middle.y - 0.25 * side * sin(turn)))
                    hand.addLine(to: CGPoint(x: middle.x + 0.36 * side * cos(turn), y: middle.y - 0.36 * side * sin(turn)))
                    pen.stroke(hand, with: .color(ink), lineWidth: 0.035 * side)
                }
                CoverView(covers: covers, path: path).frame(width: 0.5 * side, height: 0.5 * side).clipShape(.circle)
                    .overlay { Circle().inset(by: -0.0175 * side).stroke(Color(0xecebe7), lineWidth: 0.035 * side) }
            }
            .frame(width: side, height: side)
        }
        .accessibilityHidden(true)
    }

    static func isOf(_ from: Lineup.From?) -> Bool { ["mix", "thisday"].contains(from?.kind) }
    /// Where the pointer is for the song that plays, or none: the queue is not from one of the two, or the song was added or lined
    /// up besides.
    static func at(_ lineup: Lineup) -> Int? {
        guard isOf(lineup.from), let song = lineup.current, QueuePlan.part(of: song) == .from else { return nil }
        return far(lineup)
    }
    /// The song of the list that plays, or the last of them that did.
    static func last(_ lineup: Lineup) -> Song? { lineup.songs.prefix((lineup.at ?? -1) + 1).last { QueuePlan.part(of: $0) == .from } }
    /// How far the queue is in the list it is from, in elevenths of it.
    static func far(_ lineup: Lineup) -> Int {
        let theirs = lineup.songs.indices.filter { QueuePlan.part(of: lineup.songs[$0]) == .from }, before = theirs.count { $0 <= lineup.at ?? -1 }
        return theirs.count < 2 ? 0 : Int((10 * Double(max(0, before - 1)) / Double(theirs.count - 1)).rounded())
    }
}

private struct Turning: HostedView {
    let dial: DayDial
    let covers: Covers
    /// Goes up when covers that did not come may be asked for again.
    let round: Int
    let goes: Bool
    func make() -> TurningView { TurningView(covers) }
    func update(_ view: TurningView) { view.shows(dial, goes: goes, round: round) }
    static func ends(_ view: TurningView) { view.away() }
}

/// What turns. The system moves it: a whole move is handed over at once, so it stays even while the app has much to do.
final class TurningView: SeenView {
    private let covers: Covers
    private(set) var dial: DayDial?
    private var goes = false, round = 0
    /// The dot it is at.
    private(set) var at = 0
    /// The dot the hand is at: another one than `at` only where some were passed over.
    private var shown = 0
    private var goesOn: Task<Void, Never>?
    private var gets: Task<Void, Never>?
    private var pictures: [Int: (large: CGImage, colour: SIMD3<UInt8>)] = [:]
    private var room = CGSize.zero, scale = 0.0

    private let all = CALayer(), arc = CAShapeLayer(), glow = CAGradientLayer(), hand = CALayer(), ring = CALayer()
    /// The one that is there, and the one that goes over it while it leaves.
    private let now = CALayer(), was = CALayer()
    private let words = CATextLayer(), wereWords = CATextLayer()
    private var dots: [CALayer] = []

    init(_ covers: Covers) {
        self.covers = covers
        super.init(frame: .zero)
        #if os(macOS)
        wantsLayer = true
        #endif
        root.addSublayer(all)
        root.masksToBounds = true
        glow.type = .radial
        (glow.startPoint, glow.endPoint) = (CGPoint(x: 0.5, y: 0.5), CGPoint(x: 1, y: 1))
        for layer in [glow, arc, now, was, ring, hand, words, wereWords] { all.addSublayer(layer) }
        for layer in [now, was] { (layer.masksToBounds, layer.contentsGravity, layer.minificationFilter) = (true, .resizeAspectFill, .trilinear) }
        for layer in [words, wereWords] { layer.alignmentMode = .center }
    }
    required init?(coder: NSCoder) { nil }

    #if os(macOS)
    override var isFlipped: Bool { true }
    private var root: CALayer { layer! }
    override func layout() { super.layout(); lay() }
    override func viewDidChangeBackingProperties() { super.viewDidChangeBackingProperties(); lay() }
    private var sharp: Double { Double(window?.backingScaleFactor ?? 2) }
    #else
    private var root: CALayer { layer }
    override func layoutSubviews() { super.layoutSubviews(); lay() }
    private var sharp: Double { max(1, traitCollection.displayScale) }
    #endif

    func shows(_ dial: DayDial, goes: Bool, round: Int = 0) {
        let again = round != self.round
        self.round = round
        if dial != self.dial { takes(dial) } else if again { fetches(dial) }
        if goes != self.goes {
            self.goes = goes
            tend()
        }
    }

    func away() {
        goesOn?.cancel()
        gets?.cancel()
        (goesOn, gets) = (nil, nil)
    }

    override func sightChanged() { tend() }

    // MARK: What is on it

    private func takes(_ dial: DayDial) {
        away()
        (self.dial, pictures) = (dial, [:])
        at = (dial.standsOnLast ? dial.stops.last : dial.stops.first) ?? 0
        shown = at
        withoutActions {
            dots.forEach { $0.removeFromSuperlayer() }
            dots = dial.dots.map { dot in
                let layer = CALayer()
                (layer.masksToBounds, layer.contentsGravity, layer.minificationFilter) = (true, .resizeAspectFill, .trilinear)
                all.insertSublayer(layer, below: now)
                return layer
            }
            for layer in [now, was] { layer.contents = nil }
            glow.colors = nil
            for layer in [now, was, glow, hand, words, wereWords] { layer.removeAllAnimations() }
            for layer in [now, was, ring, hand, words] { layer.isHidden = dial.stops.isEmpty }
            was.opacity = 0
            wereWords.opacity = 0
            room = .zero
            lay()
        }
        fetches(dial)
        tend()
    }

    /// Every cover it needs to stand there is on it.
    var isWhole: Bool { now.contents != nil && dial?.dots.indices.allSatisfy { dial?.dots[$0].stops == false || dots[$0].contents != nil } == true }

    /// Asks for the covers that are not here: at first for all, and for what is missing once the line is back.
    private func fetches(_ dial: DayDial) {
        gets?.cancel()
        let missing = dial.dots.indices.filter { dial.dots[$0].stops && dots[$0].contents == nil }
        gets = Task { [weak self, covers] in
            for nth in missing {
                let dot = dial.dots[nth]
                guard let path = Covers.path(dot.cover), let picture = await covers.picture(path, most: 160) else { continue }
                guard !Task.isCancelled, let self else { return }
                withoutActions { self.dots[nth].contents = picture }
            }
        }
        Task { [weak self] in await self?.begins(dial) }
    }

    /// The first cover, where the middle has none yet.
    private func begins(_ dial: DayDial) async {
        guard self.dial == dial, now.contents == nil, dial.dots.indices.contains(shown), dial.dots[shown].stops else { return }
        let stop = shown
        guard await picture(stop), self.dial == dial, shown == stop, now.contents == nil else { return }
        withoutActions { dress(stop) }
    }

    /// Whether the large cover of a dot is here.
    private func picture(_ nth: Int) async -> Bool {
        if pictures[nth] != nil { return true }
        guard let dial, dial.dots.indices.contains(nth), let path = Covers.path(dial.dots[nth].cover), let picture = await covers.picture(path) else { return false }
        let colour = await Self.colour(picture)
        guard self.dial == dial else { return false }
        pictures[nth] = (picture, colour)
        return true
    }
    @concurrent private static func colour(_ picture: CGImage) async -> SIMD3<UInt8> { Colours.dots(of: picture).map(Colours.main) ?? SIMD3(60, 60, 60) }

    private func dress(_ nth: Int) {
        guard let one = pictures[nth] else { return }
        now.contents = one.large
        glow.colors = Self.shine(one.colour)
    }

    /// A light that is gone where its layer ends.
    private static func shine(_ colour: SIMD3<UInt8>) -> [CGColor] {
        (0...10).map { step in
            let far = 380 * Double(step) / 10, light = exp(-far * far / (2 * 142.5 * 142.5)), foot = exp(-380.0 * 380 / (2 * 142.5 * 142.5))
            return CGColor(srgbRed: Double(colour.x) / 255, green: Double(colour.y) / 255, blue: Double(colour.z) / 255, alpha: 0.55 * (light - foot) / (1 - foot))
        }
    }

    // MARK: Where it is

    private static func ink(_ solid: Double) -> CGColor { CGColor(srgbRed: 236 / 255, green: 235 / 255, blue: 231 / 255, alpha: solid) }

    private func lay() {
        guard let dial, bounds.width > 0, bounds.size != room || scale != sharp else { return }
        (room, scale) = (bounds.size, sharp)
        let one = bounds.width / DayDial.side, middle = CGPoint(x: DayDial.middle.x * one, y: DayDial.middle.y * one)
        func box(_ layer: CALayer, _ side: Double) {
            layer.bounds = CGRect(x: 0, y: 0, width: side * one, height: side * one)
            layer.position = middle
            layer.cornerRadius = side * one / 2
        }
        withoutActions {
            all.frame = bounds
            box(glow, 760)
            glow.cornerRadius = 0
            box(now, 340)
            box(was, 340)
            box(ring, 368)
            (ring.borderWidth, ring.borderColor) = (8 * one, Self.ink(1))
            // Turned round its middle, which is the middle of the dial.
            hand.bounds = CGRect(x: 0, y: 0, width: 50 * one, height: 10 * one)
            hand.anchorPoint = CGPoint(x: -183.0 / 50, y: 0.5)
            hand.position = middle
            hand.backgroundColor = Self.ink(1)
            hand.transform = CATransform3DMakeRotation(turned(Double(shown)), 0, 0, 1)
            let line = CGMutablePath()
            line.addArc(center: middle, radius: DayDial.far * one, startAngle: -214 * .pi / 180, endAngle: 34 * .pi / 180, clockwise: false)
            (arc.path, arc.fillColor, arc.strokeColor, arc.lineWidth) = (line, nil, Self.ink(70 / 255), max(3 * one, 0.5))
            for (nth, dot) in dial.dots.enumerated() {
                let layer = dots[nth], place = dial.place(Double(nth)), side = (dot.stops ? 1.75 * dial.wide : 34 * dial.wide / 56) * one
                layer.bounds = CGRect(x: 0, y: 0, width: side, height: side)
                (layer.position, layer.cornerRadius) = (CGPoint(x: place.x * one, y: place.y * one), side / 2)
                if dot.stops {
                    layer.backgroundColor = CGColor(srgbRed: 0.12, green: 0.12, blue: 0.12, alpha: 1)
                    layer.borderWidth = max(5 * one, 0.75)
                    let near = DayDial.near(nth, Double(shown))
                    layer.borderColor = Self.ink(edge(near))
                    layer.transform = CATransform3DMakeScale(size(near), size(near), 1)
                } else if dot.isFull { layer.backgroundColor = Self.ink(0.8) } else {
                    layer.backgroundColor = CGColor(srgbRed: 5 / 255, green: 5 / 255, blue: 5 / 255, alpha: 1)
                    (layer.borderWidth, layer.borderColor) = (max(4 * one, 0.75), CGColor(srgbRed: 106 / 255, green: 106 / 255, blue: 106 / 255, alpha: 1))
                }
            }
            for layer in [words, wereWords] {
                layer.contentsScale = sharp
                // As high as the letters, from the ring down.
                let high = 1.4 * DayDial.letters(30, one)
                layer.bounds = CGRect(x: 0, y: 0, width: 400 * one, height: high * one)
                layer.position = CGPoint(x: middle.x + 2 * one, y: (608 + high / 2) * one)
            }
            words.string = written(shown)
        }
    }

    private func turned(_ at: Double) -> Double { -(dial?.angle(at) ?? 90) * .pi / 180 }
    /// A dot is as large as its layer under the pointer, and smaller elsewhere.
    private func size(_ near: Double) -> Double { (1 + 0.75 * near) / 1.75 }
    private func edge(_ near: Double) -> Double { (70 + 185 * near) / 255 }
    private func written(_ nth: Int) -> NSAttributedString {
        let one = bounds.width / DayDial.side, size = DayDial.letters(30, one) * one
        return NSAttributedString(string: dial?.dots.indices.contains(nth) == true ? dial!.dots[nth].words : "", attributes: [.font: Face.mono.ct(size), .kern: 0.13 * size, .foregroundColor: Self.ink(1)])
    }

    // MARK: Its way

    /// How fast it goes: a test has no patience.
    static var pace = 1.0

    private func tend() {
        // Out of sight it stays where it was.
        guard goes, isSeen || MovingFilm.movesCovered && window != nil, let dial, dial.stops.count > 1 else {
            goesOn?.cancel()
            goesOn = nil
            return
        }
        guard goesOn == nil else { return }
        goesOn = Task { [weak self] in
            // The first is there before anything moves, and rests as long as the others.
            await self?.begins(dial)
            while !Task.isCancelled {
                guard let self, let nth = dial.stops.firstIndex(of: self.at) else { return }
                let next = dial.stops[(nth + 1) % dial.stops.count], isBack = next < self.at
                async let isHere = self.picture(next)
                try? await Task.sleep(for: .seconds(dial.rests * Self.pace))
                // It rests on until the next one can be shown. One that can't be had is passed over in the end.
                let has = await isHere
                guard !Task.isCancelled, self.dial == dial else { return }
                if has { self.move(to: next, in: (isBack ? 0.9 : dial.moves) * Self.pace) } else { self.at = next; continue }
                try? await Task.sleep(for: .seconds((isBack ? 0.9 : dial.moves) * Self.pace))
            }
        }
    }

    private func move(to next: Int, in time: Double) {
        guard let dial, pictures[next] != nil else { return }
        // All the others were passed over: it stays.
        guard next != shown else {
            withoutActions { dress(next) }
            at = next
            return
        }
        let from = Double(shown), steps = 24, way = (0...steps).map { step in let x = Double(step) / Double(steps); return from + (Double(next) - from) * x * x * (3 - 2 * x) }
        func moves(_ layer: CALayer, _ path: String, _ values: [Any]) {
            let one = CAKeyframeAnimation(keyPath: path)
            (one.values, one.duration) = (values, time)
            layer.add(one, forKey: path)
        }
        withoutActions {
            // The one that was lies over the new one and goes.
            (was.contents, wereWords.string) = (now.contents, words.string)
            let light = glow.colors
            dress(next)
            words.string = written(next)
            let fades = way.map { 1 - ($0 - from) / (Double(next) - from) }
            moves(was, "opacity", fades)
            moves(wereWords, "opacity", fades.map { $0 > 0.5 ? 1.0 : 0 })
            moves(words, "opacity", fades.map { $0 > 0.5 ? 0.0 : 1 })
            if let light {
                let one = CABasicAnimation(keyPath: "colors")
                (one.fromValue, one.duration, one.timingFunction) = (light, time, CAMediaTimingFunction(name: .easeInEaseOut))
                glow.add(one, forKey: "colors")
            }
            hand.transform = CATransform3DMakeRotation(turned(Double(next)), 0, 0, 1)
            moves(hand, "transform.rotation.z", way.map(turned))
            for (nth, dot) in dial.dots.enumerated() where dot.stops {
                let near = way.map { DayDial.near(nth, $0) }
                guard let last = near.last, near.contains(where: { $0 > 0.001 }) else { continue }
                dots[nth].transform = CATransform3DMakeScale(size(last), size(last), 1)
                dots[nth].borderColor = Self.ink(edge(last))
                moves(dots[nth], "transform.scale", near.map(size))
                moves(dots[nth], "borderColor", near.map { Self.ink(edge($0)) })
            }
        }
        (at, shown) = (next, next)
    }
}
