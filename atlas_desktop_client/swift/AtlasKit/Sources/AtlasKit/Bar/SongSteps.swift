import Observation
import SwiftUI

/// Hears of each step of the song beside SwiftUI. Whatever reads `Player.at` in a view's body has SwiftUI go through the whole
/// window with every step, many times a second, and in a window full of rows that costs more than all the rest together. What
/// moves with the song is therefore drawn by layers of its own, and moved from here.
@MainActor
final class SongSteps {
    private weak var player: Player?
    private var does: (@MainActor () -> Void)?
    /// Goes up when another player is followed or none, so that what was still on its way is dropped.
    private var turn = 0

    func follow(_ player: Player, _ does: @escaping @MainActor () -> Void) {
        self.does = does
        guard self.player !== player else { return }
        self.player = player
        turn += 1
        wait()
    }

    func stop() {
        turn += 1
        (player, does) = (nil, nil)
    }

    private func wait() {
        guard let player else { return }
        let mine = turn
        withObservationTracking { _ = player.at } onChange: { [weak self] in
            // It is told just before the change. After it the new place can be read.
            Task { @MainActor in
                guard let self, self.turn == mine else { return }
                self.wait()
                self.does?()
            }
        }
    }
}

/// A place for layers that follow the song. It is only looked at: every press goes to what is under it.
class StepsHost: PlatformView {
    let steps = SongSteps()
    var scale = 2.0 { didSet { if scale != oldValue { draw() } } }
    private var drawn = CGSize.zero

    /// Everything anew, for another size, song or colour.
    func draw() {}

    final func still(_ change: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        change()
        CATransaction.commit()
    }
    private func sized() {
        guard bounds.size != drawn else { return }
        drawn = bounds.size
        draw()
    }

    #if os(macOS)
    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
    }
    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }
    override var isFlipped: Bool { true }
    var root: CALayer { layer! }
    override func layout() { super.layout(); sized() }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    #else
    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
    }
    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }
    var root: CALayer { layer }
    override func layoutSubviews() { super.layoutSubviews(); sized() }
    #endif
}

/// Where a point of the song is on a line, in dots of the screen.
func dot(_ at: Double, of length: Double, on width: Double, scale: Double) -> Double {
    length > 0 ? (min(1, max(0, at / length)) * width * scale).rounded() / scale : 0
}

// MARK: A plain line

/// A line as long as the song has come.
struct HowFar {
    let player: Player
    let ink: Color
    @Environment(\.displayScale) private var scale

    final class Host: StepsHost {
        private let line = CALayer()
        var player: Player?
        var ink = Color.white { didSet { if ink != oldValue { still { line.backgroundColor = PlatformColor(ink).cgColor } } } }

        override func draw() {
            if line.superlayer == nil {
                line.backgroundColor = PlatformColor(ink).cgColor
                root.addSublayer(line)
            }
            guard let player else { return }
            let to = CGRect(x: 0, y: 0, width: dot(player.stands, of: player.shown.length, on: bounds.width, scale: scale), height: bounds.height)
            if line.frame != to { still { line.frame = to } }
        }
    }

    @MainActor func update(_ view: Host) {
        // Read here so that another length is seen; where the song is comes by `SongSteps`.
        _ = player.shown.length
        (view.player, view.ink, view.scale) = (player, ink, scale)
        view.steps.follow(player) { [weak view] in view?.draw() }
        view.draw()
    }
}

// MARK: The waveform

/// The waveform's bars: what was heard is brighter, and a mark stands where the song is.
struct WaveBars {
    let player: Player
    let bars: Wave.Bars, before: Wave.Bars
    let grown: Double
    /// Where the slider is held, in seconds.
    let held: Double?
    @Environment(\.displayScale) private var scale

    struct Shown: Equatable { var bars = Wave.Bars(), before = Wave.Bars(), grown = 1.0, length = 0.0 }

    /// Where what was heard ends: with the last bar that the mark has reached the middle of, and in the line after the bars
    /// at the mark itself.
    static func cut(_ here: Double, bars: Int) -> Double {
        let rest = Double(bars) * 3
        if here > rest { return here }
        return here < 1 ? 0 : min(rest, (((here - 1) / 3).rounded(.down) + 1) * 3)
    }

    final class Host: StepsHost {
        private let ahead = CALayer(), heard = CALayer(), mark = CALayer()
        private let barsAhead = CAShapeLayer(), restAhead = CAShapeLayer(), allHeard = CAShapeLayer()
        private var count = 0, stood: Double?
        var player: Player?
        var shown = Shown() { didSet { if shown != oldValue { draw() } } }
        var held: Double? { didSet { if held != oldValue { move() } } }

        override func draw() {
            let (wide, high) = (bounds.width, bounds.height)
            guard wide > 0 else { return }
            func box(_ x: Double, _ width: Double, _ tall: Double) -> CGRect { CGRect(x: x, y: (high - tall) / 2, width: width, height: tall) }
            let to = shown.bars.heights(width: wide, length: shown.length)
            let from = shown.grown < 1 ? shown.before.heights(width: wide, length: shown.length) : []
            let bars = CGMutablePath(), line = CGMutablePath()
            for (at, one) in to.enumerated() {
                let was = from.indices.contains(at) ? from[at] : 0
                bars.addRect(box(Double(at) * 3, 2, max(1, (shown.grown < 1 ? was + (one - was) * shown.grown : one) * (high - 2))))
            }
            // The rest of the song is not here yet.
            let rest = Double(to.count) * 3
            if rest < wide - 2 { line.addRect(box(rest, wide - rest, 1)) }
            let all = CGMutablePath()
            all.addPath(bars)
            all.addPath(line)
            count = to.count
            still {
                if mark.superlayer == nil {
                    for (layer, colour) in [(barsAhead, 0x717882), (restAhead, 0x5a6069), (allHeard, 0xf1f4f8)] as [(CAShapeLayer, UInt32)] { layer.fillColor = PlatformColor(Color(colour)).cgColor }
                    mark.backgroundColor = PlatformColor(Color(0xffca85)).cgColor
                    for one in [ahead, heard] { one.masksToBounds = true }
                    ahead.addSublayer(barsAhead)
                    ahead.addSublayer(restAhead)
                    heard.addSublayer(allHeard)
                    for one in [ahead, heard, mark] { root.addSublayer(one) }
                }
                for one in [barsAhead, restAhead, allHeard] { one.contentsScale = scale }
                (barsAhead.path, restAhead.path, allHeard.path) = (bars, line, all)
            }
            stood = nil
            move()
        }

        /// Only the edges move: no bar is drawn again.
        func move() {
            guard let player, bounds.width > 0 else { return }
            let (wide, high) = (bounds.width, bounds.height)
            let here = dot(held ?? player.stands, of: shown.length, on: wide, scale: scale)
            // Until the mark moves by one dot, nothing is touched.
            guard here != stood else { return }
            stood = here
            let cut = min(wide, WaveBars.cut(here, bars: count))
            still {
                heard.frame = CGRect(x: 0, y: 0, width: cut, height: high)
                ahead.frame = CGRect(x: cut, y: 0, width: wide - cut, height: high)
                // The bars stay where they are while what they are seen through moves.
                for one in [barsAhead, restAhead] { one.position = CGPoint(x: -cut, y: 0) }
                mark.isHidden = shown.length <= 0
                mark.frame = CGRect(x: min(wide - 2, max(0, here - 1)), y: 1, width: 2, height: high - 2)
            }
        }
    }

    @MainActor func update(_ view: Host) {
        (view.player, view.scale) = (player, scale)
        view.shown = Shown(bars: bars, before: before, grown: grown, length: player.shown.length)
        view.held = held
        view.steps.follow(player) { [weak view] in view?.move() }
        view.move()
    }
}

#if os(macOS)
extension HowFar: NSViewRepresentable {
    func makeNSView(context: Context) -> Host { Host(frame: .zero) }
    func updateNSView(_ view: Host, context: Context) { update(view) }
    static func dismantleNSView(_ view: Host, coordinator: ()) { view.steps.stop() }
}
extension WaveBars: NSViewRepresentable {
    func makeNSView(context: Context) -> Host { Host(frame: .zero) }
    func updateNSView(_ view: Host, context: Context) { update(view) }
    static func dismantleNSView(_ view: Host, coordinator: ()) { view.steps.stop() }
}
#else
extension HowFar: UIViewRepresentable {
    func makeUIView(context: Context) -> Host { Host(frame: .zero) }
    func updateUIView(_ view: Host, context: Context) { update(view) }
    static func dismantleUIView(_ view: Host, coordinator: ()) { view.steps.stop() }
}
extension WaveBars: UIViewRepresentable {
    func makeUIView(context: Context) -> Host { Host(frame: .zero) }
    func updateUIView(_ view: Host, context: Context) { update(view) }
    static func dismantleUIView(_ view: Host, coordinator: ()) { view.steps.stop() }
}
#endif
