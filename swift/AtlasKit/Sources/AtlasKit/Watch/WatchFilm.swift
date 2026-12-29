import AVFoundation
import CoreImage
import Observation
import SwiftUI

/// The video that is on show, with its sound. What is shown of it follows Apple's player; what comes of its end or of a
/// failure is for `WatchModel` to say.
@MainActor @Observable
final class WatchFilm {
    /// Where it is, how long it is, and up to where it is here, in seconds.
    private(set) var at = 0.0
    private(set) var length = 0.0
    private(set) var here = 0.0
    /// It is meant to go on.
    private(set) var goes = false
    /// Its first picture is there.
    private(set) var isLit = false
    /// It is held up, because more of it has to come.
    private(set) var waits = false

    /// Told when any of the above has changed but the time, when it has come to its end, and when it can't go on.
    @ObservationIgnored var turned: () -> Void = {}
    @ObservationIgnored var ended: () -> Void = {}
    @ObservationIgnored var failed: (String?) -> Void = { _ in }
    /// The tests make no sound.
    static var isSilent = false

    @ObservationIgnored let layer = AVPlayerLayer()
    @ObservationIgnored private let player = AVPlayer()
    @ObservationIgnored private let parts: Parts
    /// Goes up with each one that is loaded, so that word of one that is gone is left aside.
    @ObservationIgnored private var number = 0
    @ObservationIgnored private var isReady = false
    @ObservationIgnored private var isOver = false
    /// Where it is to begin, until it knows its places.
    @ObservationIgnored private var starts = 0.0
    @ObservationIgnored private var jumps = 0
    @ObservationIgnored private var watch: [NSKeyValueObservation] = []
    @ObservationIgnored private var ends: [any NSObjectProtocol] = []
    @ObservationIgnored private var ticks: Any?
    @ObservationIgnored private var small: AVPlayerItemVideoOutput?

    /// `isQuiet` is for one behind a song that plays: it has no sound.
    init(_ engine: Engine, isQuiet: Bool = false) {
        parts = Parts(engine)
        player.isMuted = Self.isSilent || isQuiet
        player.allowsExternalPlayback = false
        layer.player = player
        layer.videoGravity = .resizeAspect
        #if os(iOS)
        // Out of sight its sound plays on, as the music does.
        player.audiovisualBackgroundPlaybackPolicy = .continuesIfPossible
        #endif
    }

    /// As loud as the music would be at the same place of the dial: the engine's goes by the cube too (`play.rs`).
    var volume: Double {
        get { Double(player.volume) }
        set { player.volume = Float(newValue) }
    }

    /// `seconds` is how long it is said to be, for as long as it does not say so itself.
    func load(_ path: String, seconds: Double, from: Double) {
        away()
        (starts, at, length, waits) = (max(0, from), max(0, from), seconds, true)
        guard let asset = parts.asset(path) else { return failed(nil) }
        let item = AVPlayerItem(asset: asset), mine = number
        // A picture no larger than the light of it needs.
        let small = AVPlayerItemVideoOutput(pixelBufferAttributes: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA, kCVPixelBufferWidthKey as String: WatchLight.wide, kCVPixelBufferHeightKey as String: WatchLight.high])
        item.add(small)
        self.small = small
        func on(_ does: @escaping @MainActor (WatchFilm) -> Void) -> @Sendable () -> Void {
            { [weak self] in Task { @MainActor in if let self, self.number == mine { does(self) } } }
        }
        let stood = on { $0.stood() }, went = on { $0.went() }, lit = on { $0.shines() }, came = on { $0.came() }, ended = on { $0.over() }
        watch = [
            item.observe(\.status) { _, _ in stood() }, item.observe(\.loadedTimeRanges) { _, _ in came() }, item.observe(\.duration) { _, _ in came() },
            player.observe(\.timeControlStatus) { _, _ in went() }, layer.observe(\.isReadyForDisplay) { _, _ in lit() },
        ]
        ends = [
            NotificationCenter.default.addObserver(forName: AVPlayerItem.didPlayToEndTimeNotification, object: item, queue: nil) { _ in ended() },
            NotificationCenter.default.addObserver(forName: AVPlayerItem.failedToPlayToEndTimeNotification, object: item, queue: nil) { note in
                let why = (note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? any Error)?.localizedDescription
                on { $0.breaks(why) }()
            },
        ]
        ticks = player.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 4), queue: .main) { _ in on { $0.tick() }() }
        player.replaceCurrentItem(with: item)
        goes = true
        player.play()
        turned()
    }

    /// Nothing of it is left.
    func away() {
        number += 1
        watch.removeAll()
        ends.forEach(NotificationCenter.default.removeObserver)
        ends.removeAll()
        if let ticks { player.removeTimeObserver(ticks) }
        ticks = nil
        small = nil
        player.pause()
        player.replaceCurrentItem(with: nil)
        (isReady, isOver, goes, isLit, waits, here, jumps) = (false, false, false, false, false, 0, 0)
    }

    func play() {
        guard !goes, player.currentItem != nil else { return }
        goes = true
        player.play()
        turned()
    }

    func pause() {
        guard goes else { return }
        goes = false
        player.pause()
        turned()
    }

    func jump(to seconds: Double) {
        guard length > 0, seconds.isFinite else { return }
        let to = max(0, min(seconds, length - 0.2))
        at = to
        // Before its first part is here it has no place to go to. It begins there then.
        guard isReady else { return starts = to }
        isOver = false
        jumps += 1
        let mine = number
        player.seek(to: CMTime(seconds: to, preferredTimescale: 1000), toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] _ in
            Task { @MainActor in
                guard let self, self.number == mine else { return }
                self.jumps -= 1
                self.tick()
            }
        }
    }

    /// Whether that place is here already.
    func has(_ seconds: Double) -> Bool {
        player.currentItem?.loadedTimeRanges.contains { $0.timeRangeValue.containsTime(CMTime(seconds: seconds, preferredTimescale: 1000)) } ?? false
    }

    /// Its shape, once it is known.
    var shape: CGSize { player.currentItem?.presentationSize ?? .zero }

    /// The picture of this moment, as small as `WatchLight` has it.
    func moment() -> CVPixelBuffer? {
        guard let small else { return nil }
        let now = player.currentTime()
        return small.hasNewPixelBuffer(forItemTime: now) ? small.copyPixelBuffer(forItemTime: now, itemTimeForDisplay: nil) : nil
    }

    private func stood() {
        switch player.currentItem?.status {
        case .readyToPlay where !isReady:
            isReady = true
            came()
            if starts > 0 { jump(to: min(starts, max(0, length - 1))) }
            turned()
        case .failed: breaks(player.currentItem?.error?.localizedDescription)
        default: break
        }
    }

    private func breaks(_ why: String?) {
        goes = false
        player.pause()
        failed(why)
    }

    private func shines() {
        guard layer.isReadyForDisplay, !isLit else { return }
        isLit = true
        turned()
    }

    private func went() {
        // Paused by the system, as when headphones are pulled out.
        if player.timeControlStatus == .paused, goes, isReady, !isOver { goes = false }
        let waits = goes && player.timeControlStatus == .waitingToPlayAtSpecifiedRate
        if waits != self.waits { self.waits = waits }
        turned()
    }

    private func over() {
        (isOver, goes) = (true, false)
        ended()
    }

    private func came() {
        if let item = player.currentItem, item.duration.isNumeric, item.duration.seconds > 0, item.duration.seconds != length { length = item.duration.seconds }
        tick()
    }

    private func tick() {
        guard isReady, jumps == 0 else { return }
        let now = player.currentTime().seconds
        if now.isFinite, now != at { at = now }
        let here = (player.currentItem?.loadedTimeRanges ?? []).map(\.timeRangeValue).filter { $0.start.seconds <= at + 1 }.map(\.end.seconds).reduce(at, max)
        if here != self.here { self.here = here }
    }
}

/// The light in the bars beside a video: its own colours, soft and slow.
struct WatchLight {
    static let wide = 32, high = 18
    /// Red, green, blue for each dot, from 0 to 255.
    private var dots = [Float](repeating: 0, count: WatchLight.wide * WatchLight.high * 3)

    /// Mixes the moment in with what was there, `much` of it.
    mutating func mix(_ moment: CVPixelBuffer, _ much: Float) {
        CVPixelBufferLockBaseAddress(moment, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(moment, .readOnly) }
        guard CVPixelBufferGetWidth(moment) == Self.wide, CVPixelBufferGetHeight(moment) == Self.high, let from = CVPixelBufferGetBaseAddress(moment) else { return }
        mix(UnsafeRawBufferPointer(start: from, count: CVPixelBufferGetDataSize(moment)), row: CVPixelBufferGetBytesPerRow(moment), order: (2, 1, 0), much)
    }

    mutating func mix(_ picture: CGImage, _ much: Float) {
        guard let pen = CGContext(data: nil, width: Self.wide, height: Self.high, bitsPerComponent: 8, bytesPerRow: Self.wide * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return }
        pen.interpolationQuality = .medium
        pen.draw(picture, in: CGRect(x: 0, y: 0, width: Self.wide, height: Self.high))
        guard let from = pen.data else { return }
        mix(UnsafeRawBufferPointer(start: from, count: Self.wide * Self.high * 4), row: Self.wide * 4, order: (0, 1, 2), much)
    }

    private mutating func mix(_ from: UnsafeRawBufferPointer, row: Int, order: (Int, Int, Int), _ much: Float) {
        for y in 0..<Self.high {
            for x in 0..<Self.wide {
                let to = (y * Self.wide + x) * 3, at = y * row + x * 4
                for (nth, part) in [order.0, order.1, order.2].enumerated() { dots[to + nth] += (Float(from[at + part]) - dots[to + nth]) * much }
            }
        }
    }

    /// What of it lies behind the window: darker, and blurred until only its light is left. A tenth of the size it has on the
    /// screen; a blur this wide has no more in it.
    @concurrent func light(_ window: CGSize) async -> CGImage? {
        guard window.width > 0, window.height > 0 else { return nil }
        var bytes = [UInt8](repeating: 255, count: Self.wide * Self.high * 4)
        for at in 0..<Self.wide * Self.high {
            let dim = (0..<3).map { dots[at * 3 + $0] * 0.44 }, grey = 0.213 * dim[0] + 0.715 * dim[1] + 0.072 * dim[2]
            for nth in 0..<3 { bytes[at * 4 + nth] = UInt8(max(0, min(255, grey + (dim[nth] - grey) * 1.2))) }
        }
        let size = CGSize(width: window.width / 10, height: window.height / 10)
        let small = CIImage(bitmapData: Data(bytes), bytesPerRow: Self.wide * 4, size: CGSize(width: Self.wide, height: Self.high), format: .RGBA8, colorSpace: nil)
        let soft = small.transformed(by: .init(scaleX: 1.24 * size.width / Double(Self.wide), y: 1.24 * size.height / Double(Self.high))).clampedToExtent().applyingGaussianBlur(sigma: 4.8)
        let part = CGRect(x: 0.12 * size.width, y: 0.12 * size.height, width: size.width.rounded(), height: size.height.rounded())
        return Self.pen.createCGImage(soft, from: part, format: .RGBA8, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!)
    }

    /// The sums are made on the numbers as the screen has them, as a web page does.
    private static let pen = CIContext(options: [.workingColorSpace: NSNull(), .outputColorSpace: NSNull()])
}

/// The place the video is shown in, as large as the window, at the video's own shape.
final class WatchHost: PlatformView {
    var film: WatchFilm? {
        didSet {
            guard film !== oldValue else { return }
            oldValue?.layer.removeFromSuperlayer()
            guard let film else { return }
            #if os(macOS)
            wantsLayer = true
            layer!.addSublayer(film.layer)
            #else
            layer.addSublayer(film.layer)
            #endif
            place()
        }
    }

    private func place() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        film?.layer.frame = CGRect(origin: .zero, size: bounds.size)
        CATransaction.commit()
    }

    #if os(macOS)
    override func layout() { super.layout(); place() }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    #else
    override func layoutSubviews() { super.layoutSubviews(); place() }
    #endif
}

struct WatchPicture { let film: WatchFilm }

#if os(macOS)
extension WatchPicture: NSViewRepresentable {
    func makeNSView(context: Context) -> WatchHost { WatchHost(frame: .zero) }
    func updateNSView(_ view: WatchHost, context: Context) { view.film = film }
}
#else
extension WatchPicture: UIViewRepresentable {
    func makeUIView(context: Context) -> WatchHost {
        let view = WatchHost(frame: .zero)
        view.isUserInteractionEnabled = false
        return view
    }
    func updateUIView(_ view: WatchHost, context: Context) { view.film = film }
}
#endif
