import AVFoundation
import Observation
import SwiftUI

/// One video of a cover that moves: no sound, round and round. It keeps its picture when it goes to another place, so it
/// is not read anew there.
@MainActor @Observable
final class MovingFilm: Identifiable {
    enum Place: Hashable { case now, page, room }

    /// Its name in the folder of moving covers.
    @ObservationIgnored let name: String
    @ObservationIgnored let of: String
    @ObservationIgnored let layer = AVPlayerLayer()
    @ObservationIgnored private let player = AVQueuePlayer()
    @ObservationIgnored private var round: AVPlayerLooper?
    /// Where it lies, for the large ones.
    var place: Place?
    /// Whether it can be seen, or comes and goes to that.
    var isIn = false
    /// Whether it is meant to move, and whether somebody can see it.
    @ObservationIgnored var goes = false { didSet { turn() } }
    @ObservationIgnored var isSeen = false { didSet { turn() } }
    /// The windows of the tests are always covered.
    static var movesCovered = false

    init(_ file: URL, name: String, of: String) {
        (self.name, self.of) = (name, of)
        player.isMuted = true
        player.preventsDisplaySleepDuringVideoPlayback = false
        player.allowsExternalPlayback = false
        layer.player = player
        layer.videoGravity = .resizeAspectFill
        round = AVPlayerLooper(player: player, templateItem: AVPlayerItem(url: file))
    }

    var isPlaying: Bool { player.rate > 0 }
    var at: Double { player.currentTime().seconds }
    var length: Double { player.currentItem.map { $0.duration.isNumeric ? $0.duration.seconds : 0 } ?? 0 }
    var isReady: Bool { layer.isReadyForDisplay }
    /// Why it can't be played, or can't go on.
    var broke: String? {
        if round?.status == .failed { return round?.error?.localizedDescription ?? "no reason given" }
        guard player.currentItem?.status == .failed else { return nil }
        return player.currentItem?.error?.localizedDescription ?? "no reason given"
    }

    func seek(to at: Double) async { _ = await player.seek(to: CMTime(seconds: at, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero) }

    private func turn() {
        let should = goes && (isSeen || Self.movesCovered)
        guard should != isPlaying else { return }
        should ? player.play() : player.pause()
    }

    /// One that is only let go of keeps its place on the graphics chip for a while.
    func away() {
        goes = false
        round?.disableLooping()
        round = nil
        player.removeAllItems()
        layer.player = nil
        layer.removeFromSuperlayer()
    }
}

/// The place a video is shown in. It gets no presses: those are for the cover.
final class MovingHost: PlatformView {
    var film: MovingFilm? { didSet { if film !== oldValue { changed(oldValue) } } }

    override init(frame: CGRect) {
        super.init(frame: frame)
        #if os(macOS)
        wantsLayer = true
        #endif
        root.masksToBounds = true
    }

    required init?(coder: NSCoder) { nil }

    private func changed(_ old: MovingFilm?) {
        if let old, old.layer.superlayer === root {
            old.layer.removeFromSuperlayer()
            old.isSeen = false
        }
        guard let film else { return }
        root.addSublayer(film.layer)
        place()
        look()
    }

    private func place() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        film?.layer.frame = CGRect(origin: .zero, size: bounds.size)
        CATransaction.commit()
    }

    /// Only the place that has the video now speaks for it.
    private func look() { if let film, film.layer.superlayer === root { film.isSeen = isSeen } }

    #if os(macOS)
    override var isFlipped: Bool { true }
    private var root: CALayer { layer! }
    override func layout() { super.layout(); place() }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    private var isSeen: Bool { window?.occlusionState.contains(.visible) ?? false }
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        if let window { NotificationCenter.default.addObserver(self, selector: #selector(seen), name: NSWindow.didChangeOcclusionStateNotification, object: window) }
        look()
    }
    @objc private func seen() { look() }
    #else
    private var root: CALayer { layer }
    private var isSeen: Bool { window != nil && !Sight.shared.isOut }
    override func layoutSubviews() { super.layoutSubviews(); place() }
    override func didMoveToWindow() {
        super.didMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        if window != nil { NotificationCenter.default.addObserver(self, selector: #selector(seen), name: Sight.changed, object: nil) }
        look()
    }
    @objc private func seen() { look() }
    #endif
}

struct MovingPicture { let film: MovingFilm }

#if os(macOS)
extension MovingPicture: NSViewRepresentable {
    func makeNSView(context: Context) -> MovingHost { MovingHost(frame: .zero) }
    func updateNSView(_ view: MovingHost, context: Context) { view.film = film }
    static func dismantleNSView(_ view: MovingHost, coordinator: ()) { view.film = nil }
}
#else
extension MovingPicture: UIViewRepresentable {
    func makeUIView(context: Context) -> MovingHost { MovingHost(frame: .zero) }
    func updateUIView(_ view: MovingHost, context: Context) { view.film = film }
    static func dismantleUIView(_ view: MovingHost, coordinator: ()) { view.film = nil }
}
#endif
