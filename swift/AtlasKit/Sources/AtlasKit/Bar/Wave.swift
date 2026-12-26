import Observation
import SwiftUI

/// How loud the song is from its start to its end, measured by the engine from the song itself. It grows as the song
/// arrives: what has come is drawn, and the rest is a plain line until then.
@MainActor @Observable
final class Wave {
    struct Bars: Equatable {
        var loud: [Double] = []
        /// How much of the song that is, in seconds. None for all of it.
        var seconds: Double? = 0

        /// One bar for every 3 points of the width that the song has arrived for, 0 to 1: how loud the slices that fall in it
        /// are together, against the loudest bar.
        func heights(width: Double, length: Double) -> [Double] {
            let all = ((width + 1) / 3).rounded(.down)
            let share = seconds.map { length > 0 ? min(1, $0 / length) : 0 } ?? 1
            let count = loud.isEmpty ? 0 : Int((all * share).rounded(.down))
            guard count > 0 else { return [] }
            let slices = Double(loud.count) / (all * share)
            let bars = (0..<count).map { at -> Double in
                let from = Int(Double(at) * slices), to = min(loud.count, max(from + 1, Int(Double(at + 1) * slices)))
                let part = loud[min(from, loud.count - 1)..<max(to, min(from, loud.count - 1) + 1)]
                return (part.reduce(0) { $0 + $1 * $1 } / Double(part.count)).squareRoot()
            }
            let loudest = max(1, bars.max() ?? 1)
            return bars.map { $0 / loudest }
        }
    }

    private struct Told: Decodable, Sendable { var state: String; var loud: [Double]?; var seconds: Double?; var why: String? }

    private(set) var bars = Bars()
    /// What the bars grow from, and since when.
    private(set) var before = Bars()
    private(set) var since = Date.distantPast
    @ObservationIgnored private var id: String?
    @ObservationIgnored private var asks: Task<Void, Never>?
    @ObservationIgnored private let engine: Engine
    static let grows = 0.28

    init(engine: Engine) { self.engine = engine }

    /// Asks for the song on the bar, when that is another one now: soon while it grows, and less and less often while
    /// nothing comes.
    func follow(_ id: String?) {
        guard id != self.id else { return }
        self.id = id
        asks?.cancel()
        (bars, before) = (Bars(), Bars())
        guard let id else { return }
        asks = Task { [weak self, engine] in
            var pause = 120.0
            while !Task.isCancelled {
                guard let told: Told = await engine.tried("waveform", ["id": .text(id)], or: "waveform: none for this song."), !Task.isCancelled, let self else { return }
                guard told.state != "none" else { return engine.note("waveform: none for this song. \(told.why ?? "")") }
                let seconds = told.state == "here" ? nil : told.seconds ?? 0
                let more = seconds != self.bars.seconds
                if more { (self.before, self.bars, self.since) = (self.bars, Bars(loud: told.loud ?? [], seconds: seconds), .now) }
                if told.state == "here" { return }
                try? await Task.sleep(for: .milliseconds(pause))
                pause = more ? 250 : min(pause * 1.5, 2000)
            }
        }
    }
}

/// The hand that holds a line. When another song comes, or the line can't be moved any more, it has nothing to hold: the rest
/// of that pull does nothing, and the next one counts again.
struct LineHand {
    private var from: CGPoint?, lost: CGPoint?

    /// Asked at each move, with where the pull began.
    mutating func isLost(_ start: CGPoint) -> Bool {
        from = start
        return lost == start
    }
    mutating func loses() { lost = from }
    /// It let go.
    mutating func ends() { (from, lost) = (nil, nil) }
}

/// The waveform and the slider in one: what was heard is brighter, and a mark stands where the song is.
struct WaveView: View {
    let player: Player
    let wave: Wave
    /// Where the slider is held, in seconds.
    @Binding var held: Double?
    @Environment(\.displayScale) private var scale
    @Environment(\.accessibilityReduceMotion) private var calm
    @Environment(\.palette) private var palette
    @FocusState private var focused: Bool
    @State private var hand = LineHand()

    var body: some View {
        let length = player.shown.length, can = player.shown.can_jump
        GeometryReader { room in
            let width = room.size.width, at = held ?? player.at
            // Counted in dots of the screen: until the mark moves by one, nothing is drawn again.
            let here = length > 0 ? (min(1, max(0, at / length)) * width * scale).rounded() / scale : 0
            Growing(since: wave.since, calm: calm) { grown in
                Bars(bars: wave.bars, before: wave.before, grown: grown, length: length, here: here).equatable()
            }
            .contentShape(.rect)
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { drag in
                    guard can, !hand.isLost(drag.startLocation), width > 2 else { return }
                    held = (min(1, max(0, (drag.location.x - 1) / (width - 2))) * length.rounded(.down)).rounded()
                }
                .onEnded { _ in
                    if let to = held { player.jump(to: to) }
                    held = nil
                    hand.ends()
                })
        }
        .frame(height: 32)
        .hand(can)
        .overlay { if focused { Rectangle().stroke(palette.ink) } }
        .focusable(can)
        .focused($focused)
        .focusEffectDisabled()
        // Another song has come while it was held, or it can't be moved any more.
        .onChange(of: player.shown.serial) {
            if held != nil { hand.loses() }
            held = nil
        }
        .onChange(of: can) {
            if !can, held != nil { hand.loses() }
            if !can { held = nil }
        }
        .accessibilityRepresentation { Spoken(player: player) }
    }

    /// Alone, so that the rest is not looked at each time the song goes on.
    private struct Spoken: View {
        let player: Player
        var body: some View {
            let length = player.shown.length
            Slider(value: .init(get: { player.at }, set: { player.jump(to: $0) }), in: 0...max(1, length)) { Text("Where in the song") }
                .accessibilityValue("\(clock(player.at)) of \(clock(length))")
                .disabled(!player.shown.can_jump)
        }
    }

    /// Draws again for each frame while the bars grow, and not after.
    private struct Growing<Inside: View>: View {
        let since: Date
        let calm: Bool
        @ViewBuilder let inside: (Double) -> Inside
        @State private var done = Date.distantPast

        var body: some View {
            TimelineView(.animation(paused: calm || done == since)) { time in
                let part = calm || done == since ? 1 : min(1, max(0, time.date.timeIntervalSince(since) / Wave.grows))
                inside(1 - pow(1 - part, 3))
            }
            .task(id: since) {
                try? await Task.sleep(for: .seconds(max(0, Wave.grows + 0.03 + since.timeIntervalSinceNow)))
                if !Task.isCancelled { done = since }
            }
        }
    }

    private struct Bars: View, Equatable {
        let bars: Wave.Bars, before: Wave.Bars
        let grown: Double, length: Double, here: Double

        var body: some View {
            Canvas(rendersAsynchronously: false) { pen, room in
                let (wide, high) = (room.width, room.height)
                func box(_ x: Double, _ width: Double, _ tall: Double) -> CGRect { CGRect(x: x, y: (high - tall) / 2, width: width, height: tall) }
                let to = bars.heights(width: wide, length: length)
                let from = grown < 1 ? before.heights(width: wide, length: length) : []
                var heard = Path(), ahead = Path()
                for (at, one) in to.enumerated() {
                    let was = from.indices.contains(at) ? from[at] : 0, x = Double(at) * 3
                    let bar = box(x, 2, max(1, (grown < 1 ? was + (one - was) * grown : one) * (high - 2)))
                    if x + 1 <= here { heard.addRect(bar) } else { ahead.addRect(bar) }
                }
                pen.fill(ahead, with: .color(Color(0x717882)))
                // The rest of the song is not here yet.
                let rest = Double(to.count) * 3
                if rest < wide - 2 {
                    pen.fill(Path(box(rest, wide - rest, 1)), with: .color(Color(0x5a6069)))
                    if here > rest { heard.addRect(box(rest, here - rest, 1)) }
                }
                pen.fill(heard, with: .color(Color(0xf1f4f8)))
                if length > 0 { pen.fill(Path(box(min(wide - 2, max(0, here - 1)), 2, high - 2)), with: .color(Color(0xffca85))) }
            }
        }
    }
}
