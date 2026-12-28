import AVFoundation
import SwiftUI

/// An artist: the name as large as it fits or the logo, what can be done with all their songs, what there is to read, and
/// their releases by kind (`docs/swift/screens.md`, section 16).
struct ArtistView: View {
    let app: AppModel
    let page: OpenPage
    let artist: ArtistPage
    @Environment(\.window) private var window
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        let library = app.library, kinds = artist.kinds(library.order), high = window.height
        let logo = page.look?.logo.flatMap { part in page.logo.map { (picture: $0, part: part) } }
        let gap = logo == nil ? clamp(12, 0.02 * high, 22) : clamp(16, 0.026 * high, 28)
        VStack(alignment: .leading, spacing: gap) {
            ArtistName(name: name(artist.name), face: page.face, logo: logo, overStage: page.hasStage, width: cards.room, high: high)
            VStack(alignment: .leading, spacing: 8) {
                Text(artist.facts).data()
                if let known = page.story?.facts?.words, !known.isEmpty { Text(known).data() }
            }
            .foregroundStyle(palette.inkMuted)
            if !artist.albums.isEmpty { keys }
        }
        .frame(maxWidth: .infinity, minHeight: clamp(200, 0.36 * high, 480) - clamp(16, 0.03 * high, 34), alignment: .bottomLeading)
        .padding(.bottom, clamp(16, 0.03 * high, 34) + 4)
        let hasStory = page.story?.told.isEmpty == false
        if let story = page.story, hasStory {
            StoryView(story: story, about: name(artist.name), page: page, ink: Color(0xeeeeec)).padding(.bottom, 20)
        }
        ForEach(Array(kinds.enumerated()), id: \.offset) { at, kind in
            if !kind.label.isEmpty || (at == 0 && artist.albums.count > 1) {
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    if !kind.label.isEmpty {
                        let size = clamp(24, 0.02 * window.width, 36)
                        Text(kind.label).type(.display, size, line: size, tracking: 0.012).textCase(.uppercase).accessibilityAddTraits(.isHeader)
                        Text("\(kind.albums.count)").data().foregroundStyle(palette.inkMuted)
                    }
                    Spacer(minLength: 0)
                    if at == 0, artist.albums.count > 1 {
                        HStack(spacing: 8) { ForEach(ArtistPage.Order.allCases, id: \.self) { order in BracketKey(words: order.words, on: order == library.order) { library.order = order } } }
                    }
                }
                .padding(.top, at == 0 ? hasStory ? 0 : 32 : at == 1 ? 44 : 28)
            }
            LazyVGrid(columns: cards.columns(cards.artist), alignment: .leading, spacing: 24) { ForEach(kind.albums) { AlbumCard(app: app, album: $0, withArtist: false) } }
                .padding(.top, 4)
        }
        if !page.clips.isEmpty { ClipsRow(app: app, clips: page.clips).padding(.top, 27).transition(.opacity) }
        MissingOf(app: app, artist: artist, page: page)
        if !page.connected.isEmpty { ConnectedPart(app: app, artist: artist, all: page.connected).padding(.top, 51).transition(.opacity) }
    }

    private var keys: some View {
        let library = app.library, isLoved = library.isLoved(artist.id, artist.loved), who = name(artist.name)
        return HStack(spacing: 12) {
            PageKey(sign: "play", words: "Play · \(who)", can: !page.asksMore, tint: app.tint, main: true) { library.play(artist, .play) }
            key("shuffle", "Shuffle · \(who)") { library.play(artist, .shuffle) }
            key("playLast", "Play Last · \(who)") { library.play(artist, .last) }
            if library.line.up { key(isLoved ? "loved" : "love", isLoved ? "Loved. Press to take it back" : "Love this artist") { library.love(artist: artist.id, artist.loved) } }
            DownloadKey(app: app, kind: .artist, id: artist.id, name: who) { key($0.sign, $0.words, $1) }
            key("look", "Change the look · \(who)") { app.picks.toggle(page) }
            if let first = page.clips.first {
                PageKey(sign: "video", words: "Watch \(page.clips.count == 1 ? "the video" : "the \(page.clips.count) videos") · \(who)") { Task { await app.watch.open(first.song, from: "clips", video: first.video, row: page.clips) } }
                    .spot(app.watch.spots, "clips").transition(.opacity)
            }
        }
    }

    private func key(_ sign: String, _ words: String, _ press: @escaping () -> Void) -> some View {
        PageKey(sign: sign, words: words, can: !page.asksMore, press: press)
    }
}

/// One of the large keys of an artist's page and of Favorites, which stand on colours.
struct PageKey: View {
    let sign: String, words: String
    var can = true
    var tint: Color?
    var main = false
    let press: () -> Void
    var body: some View {
        if main { SignKey(sign: sign, words: words, can: can, main: true, size: CGSize(width: 62, height: 62), icon: 20, rim: .clear, ground: tint ?? Color(0xf6f6f4), hoverGround: .white, press: press) } else {
            SignKey(sign: sign, words: words, can: can, size: CGSize(width: 44, height: 44), icon: 14, rests: Color(0xf6f6f4), rim: Color(0xffffff, 0x4d / 255.0), floor: Color(0x050505, 0x4d / 255.0), press: press)
        }
    }
}

/// The picture at the top of an artist's page, fading into the colours below. It moves off with the page. A wide one fills
/// the window from side to side, a square one stands on the right.
struct ArtistStage: View {
    let app: AppModel
    let page: OpenPage
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    static func high(_ window: CGSize) -> Double { window.isSmall ? 0.572 * window.height : min(0.82 * window.height, 0.62 * window.width) }

    var body: some View {
        let high = Self.high(window)
        ZStack {
            if let look = page.look, page.hasStage {
                StagePicture(app: app, still: look.still, film: calm ? nil : look.video, isPhoto: look.video == nil && look.still?.kind == "photo", size: CGSize(width: window.width, height: high), isOut: page.up >= high || app.isCovered)
                    .id([look.video, look.still])
                    .transition(.opacity.animation(.easeOut(duration: 0.7)))
            }
        }
        .frame(width: window.width, height: high)
        .offset(y: -page.up)
        .frame(maxHeight: .infinity, alignment: .top)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

private struct StagePicture: View {
    let app: AppModel
    let still: Look.Part?
    let film: Look.Part?
    let isPhoto: Bool
    let size: CGSize
    /// Scrolled out of sight.
    let isOut: Bool
    @Environment(\.window) private var window
    @State private var picture: CGImage?
    @State private var file: URL?
    @State private var plays = false

    var body: some View {
        ZStack(alignment: .topTrailing) {
            if let picture {
                let box = isPhoto && !Self.isWhole ? CGSize(width: min(0.66 * size.width, 0.92 * window.height), height: size.height) : size
                Fitted(picture: picture, box: box, down: isPhoto ? 0.2 : 0.28)
                    .mask { if isPhoto, !Self.isWhole { LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.45)], startPoint: .leading, endPoint: .trailing) } else { Color.black } }
            }
            if let file { Film(file: file, wide: film?.w ?? 16, high: film?.h ?? 9, down: 0.28, goes: !isOut) { withAnimation(.easeOut(duration: 0.7)) { plays = true } }.opacity(plays ? 1 : 0) }
        }
        .frame(width: size.width, height: size.height, alignment: .topTrailing)
        .overlay { if Self.isWhole { middle } else { shade } }
        .mask { LinearGradient(stops: [.init(color: .black, location: 0.52), .init(color: .clear, location: 1)], startPoint: .top, endPoint: .bottom) }
        .opacity(picture != nil || plays ? 1 : 0)
        .task {
            if let path = still?.path, let got = await app.covers.picture(path, most: 2560) { withAnimation(.easeOut(duration: 0.7)) { picture = got } }
            // It plays once all of it is here.
            if let name = film?.f, (try? await app.engine.ask("look_bring", ["file": .text(name)], as: Json.self)) != nil, !Task.isCancelled { file = app.engine.cache.appending(path: "looks-v1/\(name)") }
        }
    }

    /// On the iPhone and the iPad a photo has the whole width too, and the name stands in the middle.
    private static var isWhole: Bool {
        #if os(iOS)
        true
        #else
        false
        #endif
    }
    private var middle: some View {
        LinearGradient(stops: [(0x8c, 0), (0x1a, 0.28), (0x1a, 0.5), (0x99, 0.82), (0xb3, 1)].map { .init(color: Color(0x050505, $0.0 / 255), location: $0.1) }, startPoint: .top, endPoint: .bottom)
    }

    /// Dark where words stand: the header above, the name and the facts on the left, the queue on the right.
    private var shade: some View {
        let at = { (far: Double) in min(1, far / size.height) }, dark = { (one: Double) in Color(0x050505, one / 255) }
        let second = max(at(240), 0.42)
        return ZStack {
            Canvas { pen, room in
                // An ellipse that begins left of the window.
                pen.translateBy(x: -0.04 * room.width, y: 0.6 * room.height)
                pen.scaleBy(x: 0.66 * room.width, y: 0.74 * room.height)
                pen.fill(Path(CGRect(x: -2, y: -2, width: 4, height: 4)), with: .radialGradient(Gradient(stops: [.init(color: dark(0x9e), location: 0.6), .init(color: dark(0), location: 1)]), center: .zero, startRadius: 0, endRadius: 1))
            }
            LinearGradient(stops: [.init(color: dark(0xa8), location: 0), .init(color: dark(0x9e), location: at(128)), .init(color: dark(0x2e), location: at(240)), .init(color: dark(0x2e), location: second), .init(color: dark(0x8c), location: max(second, 0.72)), .init(color: dark(0xb3), location: 1)], startPoint: .top, endPoint: .bottom)
        }
    }
}

/// A picture that fills a box, cut so that faces stay in it.
struct Fitted: View {
    let picture: CGImage
    let box: CGSize
    let down: Double

    var body: some View {
        let size = CGSize(width: picture.width, height: picture.height), scale = max(box.width / size.width, box.height / size.height)
        Image(decorative: picture, scale: 1).resizable().interpolation(.high)
            .frame(width: size.width * scale, height: size.height * scale)
            .offset(x: (box.width - size.width * scale) / 2, y: (box.height - size.height * scale) * down)
            .frame(width: box.width, height: box.height, alignment: .topLeading)
            .clipped()
    }
}

/// A video with no sound, round and round. It stands still while nobody can see it.
final class FilmView: PlatformView {
    private let player = AVQueuePlayer()
    private let picture = AVPlayerLayer()
    private var round: AVPlayerLooper?
    private var ready: NSKeyValueObservation?, broke: [NSKeyValueObservation] = []
    private(set) var file: URL?
    private var shape = CGSize(width: 16, height: 9), down = 0.5
    var goes = true { didSet { if goes != oldValue { turn() } } }
    var isPlaying: Bool { player.rate > 0 }

    override init(frame: CGRect) {
        super.init(frame: frame)
        player.isMuted = true
        player.preventsDisplaySleepDuringVideoPlayback = false
        player.allowsExternalPlayback = false
        picture.player = player
        picture.videoGravity = .resize
        #if os(macOS)
        wantsLayer = true
        #endif
        root.masksToBounds = true
        root.addSublayer(picture)
    }

    required init?(coder: NSCoder) { nil }

    func show(_ file: URL, wide: Double, high: Double, down: Double, begins: @escaping @MainActor () -> Void, fails: @escaping @MainActor () -> Void = {}) {
        guard file != self.file else { return }
        (self.file, shape, self.down) = (file, CGSize(width: wide, height: high), down)
        round?.disableLooping()
        let new = AVPlayerLooper(player: player, templateItem: AVPlayerItem(url: file))
        round = new
        // The looper plays copies of the item, so the first of those is asked too.
        broke = [new.observe(\.status, options: [.initial, .new]) { looper, _ in if looper.status == .failed { Task { @MainActor in fails() } } }]
        if let first = player.currentItem { broke.append(first.observe(\.status, options: [.initial, .new]) { item, _ in if item.status == .failed { Task { @MainActor in fails() } } }) }
        ready = picture.observe(\.isReadyForDisplay, options: [.initial, .new]) { layer, _ in
            guard layer.isReadyForDisplay else { return }
            Task { @MainActor in begins() }
        }
        place()
        turn()
    }

    private func turn() { goes && isSeen && file != nil ? player.play() : player.pause() }

    private func place() {
        let scale = max(bounds.width / shape.width, bounds.height / shape.height), size = CGSize(width: shape.width * scale, height: shape.height * scale)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        picture.frame = CGRect(x: (bounds.width - size.width) / 2, y: (bounds.height - size.height) * down, width: size.width, height: size.height)
        CATransaction.commit()
    }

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
        turn()
    }
    @objc private func seen() { turn() }
    #else
    private var root: CALayer { layer }
    private var isSeen: Bool { window != nil && !Sight.shared.isOut }
    override func layoutSubviews() { super.layoutSubviews(); place() }
    override func didMoveToWindow() {
        super.didMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        if window != nil { NotificationCenter.default.addObserver(self, selector: #selector(seen), name: Sight.changed, object: nil) }
        turn()
    }
    @objc private func seen() { turn() }
    #endif
}

struct Film {
    let file: URL
    let wide: Double, high: Double, down: Double
    let goes: Bool
    /// Called once the first picture is there.
    let begins: @MainActor () -> Void
    /// Called when it can't be played.
    var fails: @MainActor () -> Void = {}
    @MainActor func update(_ view: FilmView) {
        view.goes = goes
        view.show(file, wide: wide, high: high, down: down, begins: begins, fails: fails)
    }
}

#if os(macOS)
extension Film: NSViewRepresentable {
    func makeNSView(context: Context) -> FilmView { FilmView(frame: .zero) }
    func updateNSView(_ view: FilmView, context: Context) { update(view) }
}
#else
extension Film: UIViewRepresentable {
    func makeUIView(context: Context) -> FilmView { FilmView(frame: .zero) }
    func updateUIView(_ view: FilmView, context: Context) { update(view) }
}
#endif
