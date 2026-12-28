import SwiftUI

/// The picture for the whole screen when ATLAS is left alone. Made to be seen from the other end of a room, on a television
/// too: every size goes by the screen's own (`app/ui/room.css`).
struct RoomView: View {
    let app: AppModel
    @Environment(\.window) private var window
    @Environment(\.edges) private var edges
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let room = app.room
        // An iPhone on its side has its camera in one of the ends: nothing stands there, and it is even on both.
        let ends = window.width > window.height ? max(0, max(edges.leading, edges.trailing) - 0.045 * window.width) : 0
        let stage = CGSize(width: window.width - 2 * ends, height: window.height)
        ZStack {
            if room.isOpen {
                Color(0x050505)
                if let dots = app.dots { FlowView(dots: dots.dots, of: dots.of, goes: app.player.shown.goes && !(room.filmIsLit && room.filmPlays), calm: calm).transition(.opacity) }
                RoomFilm(app: app)
                Drifts(calm: calm, size: window) { RoomStage(app: app, size: stage).environment(\.window, window).frame(width: window.width, height: window.height).environment(\.palette, palette) }
            }
        }
        .animation(calm ? nil : .easeInOut(duration: 1.4), value: app.dots == nil)
        .allowsHitTesting(false)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(room.scene.map { "\($0.title). \($0.song.artist ?? "")" } ?? "The song that plays")
        .accessibilityHidden(!room.isOpen)
        .onChange(of: calm, initial: true) { room.isCalm = calm }
        // A song or its words that came.
        .onChange(of: [app.player.song?.id, app.lyrics.song]) { room.dress() }
        .onChange(of: app.lyrics.state) { room.dress() }
    }
}

/// The artist's video or the song's own over the whole screen, dark under the title and under the words.
private struct RoomFilm: View {
    let app: AppModel
    @Environment(\.window) private var window

    var body: some View {
        let room = app.room, sings = room.scene?.sings == true, turned = room.isTurned, dark = { (one: Double) in Color(0x050505, one / 255) }
        ZStack {
            if room.film != nil || room.clip != nil {
                if let clip = room.clip { WatchPicture(film: clip).id(ObjectIdentifier(clip)) }
                if let film = room.film { Film(file: film.file, wide: film.part.w ?? 16, high: film.part.h ?? 9, down: 0.3, goes: app.room.isOpen, begins: { room.filmBegins() }, fails: { room.filmFails(film.part.f) })
                    .id(film.file) }
                if sings, window.height > window.width {
                    // The words stand over all of it there.
                    LinearGradient(stops: [.init(color: dark(0x8c), location: 0), .init(color: dark(0x8c), location: 0.55), .init(color: dark(0xc7), location: 1)], startPoint: .top, endPoint: .bottom)
                } else if sings {
                    LinearGradient(stops: [.init(color: dark(0), location: 0.55), .init(color: dark(0xb3), location: 1)], startPoint: .top, endPoint: .bottom)
                    LinearGradient(stops: [.init(color: dark(0), location: 0.26), .init(color: dark(0xd1), location: 0.66)], startPoint: turned ? .trailing : .leading, endPoint: turned ? .leading : .trailing)
                } else {
                    LinearGradient(stops: [.init(color: dark(0), location: 0.45), .init(color: dark(0xc7), location: 1)], startPoint: .top, endPoint: .bottom)
                }
            }
        }
        .opacity(room.filmIsLit && room.filmPlays ? 1 : 0)
    }
}

/// The cover, the title and the words. Where they stand is worked out here: turned round, all of it is the other way.
struct RoomStage: View {
    let app: AppModel
    let size: CGSize

    var body: some View {
        let room = app.room
        ZStack(alignment: .topLeading) {
            if let scene = room.scene {
                let place = Places(size, sings: scene.sings, isFilm: scene.isFilm, turned: room.isTurned)
                if size.height > size.width {
                    tall(scene, place)
                } else if scene.isFilm {
                    RoomText(scene: scene, size: size, width: place.song.width)
                        .frame(width: place.song.width, height: 0.92 * size.height, alignment: .bottomLeading)
                        .offset(x: place.song.minX)
                } else if scene.sings {
                    VStack(alignment: .leading, spacing: 0.032 * size.height) {
                        cover(place.cover)
                        RoomText(scene: scene, size: size, width: place.song.width)
                    }
                    .frame(width: place.song.width, height: size.height, alignment: .leading)
                    .offset(x: place.song.minX)
                } else {
                    cover(place.cover).frame(height: size.height).offset(x: place.cover.minX)
                    RoomText(scene: scene, size: size, width: place.song.width, isAlone: true)
                        .frame(width: place.song.width, height: size.height, alignment: .leading)
                        .offset(x: place.song.minX)
                }
                // The words go at once when the scene leaves: the next song's have their place by then.
                if scene.sings, room.isLit, app.lyrics.song == scene.song.id, let words = app.lyrics.words, words.isTimed {
                    Timed(player: app.player, song: scene.song.id, words: words, style: WordStyle(size: size.height > size.width ? min(0.085 * size.width, 0.05 * size.height) : max(30, min(0.041 * size.width, 0.076 * size.height)), dressed: true, sound: app.lyrics.withSound, english: app.lyrics.withEnglish, isAcross: true), windowHigh: place.words.height, again: 0, follows: .constant(true))
                        .frame(width: place.words.width + WordsView.left, height: place.words.height)
                        .offset(x: place.words.minX - WordsView.left, y: place.words.minY)
                        .transition(.asymmetric(insertion: .opacity, removal: .identity))
                }
            }
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .opacity(room.isLit ? 1 : 0)
    }

    /// On a tall screen they stand under each other: the song over the words, and turned round under them.
    private func tall(_ scene: RoomModel.Scene, _ place: Places) -> some View {
        let isUnder = scene.isFilm || app.room.isTurned, gap = 0.026 * size.height
        return VStack(alignment: .leading, spacing: gap) {
            if !scene.isFilm, scene.sings || !isUnder { cover(place.cover) }
            RoomText(scene: scene, size: CGSize(width: size.width, height: scene.sings || scene.isFilm ? size.height : 0.6 * size.height), width: place.song.width, isAlone: !scene.sings && !scene.isFilm)
            if !scene.isFilm, !scene.sings, isUnder { cover(place.cover) }
        }
        .frame(width: place.song.width, height: place.song.height, alignment: !scene.isFilm && !scene.sings ? .leading : isUnder ? .bottomLeading : .topLeading)
        .offset(x: place.song.minX, y: place.song.minY)
    }

    private func cover(_ box: CGRect) -> some View {
        ZStack {
            // The shadow is of a plain square: one of the picture would be made anew with each picture of a cover that moves.
            if app.room.cover != nil { Rectangle().fill(Color(0x050505)).shadow(color: Color(0, 0x88 / 255.0), radius: 0.045 * size.height, y: 0.03 * size.height) }
            if let cover = app.room.cover { Image(decorative: cover, scale: 1).resizable().interpolation(.high).scaledToFill().frame(width: box.width, height: box.width).clipped() }
            if let album = app.room.album { MovingHere(app: app, place: .room, of: album) }
        }
        .frame(width: box.width, height: box.width)
    }

    /// Where the parts stand from the left, in points. The heights are the parts' own.
    struct Places: Equatable {
        var cover = CGRect.zero, song = CGRect.zero, words = CGRect.zero

        init(_ size: CGSize, sings: Bool, isFilm: Bool, turned: Bool) {
            let (w, h) = (size.width, size.height), gap = 0.05 * w
            if h > w {
                let edge = 0.08 * w, wide = w - 2 * edge
                // The song keeps clear of what a phone has at its top and its foot.
                if sings || isFilm {
                    let side = min(0.46 * w, 0.22 * h), under = isFilm || turned
                    cover = CGRect(x: edge, y: 0, width: side, height: side)
                    song = CGRect(x: edge, y: under ? 0.52 * h : 0.09 * h, width: wide, height: 0.4 * h)
                    words = CGRect(x: edge, y: under ? 0.04 * h : 0.49 * h, width: wide, height: 0.48 * h)
                } else {
                    cover = CGRect(x: edge, y: 0, width: min(wide, 0.5 * h), height: min(wide, 0.5 * h))
                    song = CGRect(x: edge, y: 0.08 * h, width: wide, height: 0.84 * h)
                }
            } else if sings || isFilm {
                let side = min(0.34 * w, 0.58 * h), edge = 0.06 * w
                song = CGRect(x: turned ? w - edge - side : edge, y: 0, width: side, height: h)
                cover = CGRect(x: song.minX, y: 0, width: side, height: side)
                words = CGRect(x: turned ? edge : edge + side + gap, y: 0, width: w - 2 * edge - gap - side, height: h)
            } else {
                let side = min(0.44 * w, 0.72 * h), edge = 0.08 * w, wide = w - 2 * edge - gap - side
                cover = CGRect(x: turned ? w - edge - side : edge, y: 0, width: side, height: side)
                song = CGRect(x: turned ? edge : edge + side + gap, y: 0, width: wide, height: h)
            }
        }
    }
}

/// The title in the artist's font, and their logo or their name.
private struct RoomText: View {
    let scene: RoomModel.Scene
    let size: CGSize
    let width: Double
    /// With no words to sing it has their place, beside a larger cover.
    var isAlone = false

    var body: some View {
        let high = size.height, by = isAlone ? max(20, 0.04 * high) : max(18, 0.029 * high)
        VStack(alignment: .leading, spacing: (isAlone ? 0.03 : 0.016) * high) {
            title
            if let logo = scene.logo, let w = logo.part.w, let h = logo.part.h, w > 0, h > 0 {
                let wide = w / h, long = isAlone ? min(0.8 * width, 0.1 * high * wide, 0.12 * high * wide.squareRoot()) : min(0.7 * width, 0.075 * high * wide, 0.085 * high * wide.squareRoot())
                Image(decorative: logo.picture, scale: 1).renderingMode(logo.part.white == true ? .template : .original).resizable().interpolation(.high).frame(width: long, height: long / wide).foregroundStyle(.white)
            }
            if let name = scene.by { Text(name).type(.sansMedium, by, line: 1.25 * by).foregroundStyle(Color(0xf0f1f3)) }
        }
        .foregroundStyle(Color(0xf6f6f4))
        .frame(width: width, alignment: .leading)
    }

    @ViewBuilder private var title: some View {
        let set = Self.title(scene.title, face: scene.face, high: size.height, width: width, isAlone: isAlone)
        Lettering(lines: set.lines, size: set.size, line: set.line, tracking: set.tracking, width: width, face: scene.face)
            .shadow(color: !scene.isFilm ? .clear : Color(0, 0x99 / 255.0), radius: 0.015 * size.height)
    }

    nonisolated static func title(_ title: String, face: NameFace, high: Double, width: Double, isAlone: Bool) -> (lines: [String], size: Double, line: Double, tracking: Double) {
        let lines = face.lines(title), foreign = !face.isPicked && NowTitle.isForeign(title), isLong = title.count > 34
        let letters = max(4, lines.map(face.letters).max() ?? 4), by = 0.2 + 0.8 * Double(lines.count), most = (isAlone ? 0.34 : 0.13) * high
        let fits = foreign ? min(max(24, 0.038 * high, min(1.9 * width / letters, 0.8 * most / by)), max(24, 0.16 * high)) : min(max(26, 0.046 * high, min(1.9 * width / letters, most / by)), max(26, 0.22 * high))
        let size = isLong && isAlone ? 0.074 * high : fits, tracking = face.isPicked ? 0 : foreign ? -0.02 : -0.005
        // One with more in it than two lines hold is broken wherever that comes out even.
        return (isLong ? Lettering.even(title, face: face, size: size, tracking: tracking, width: width) : lines, size, isLong ? 1 : face.isPicked ? 1.06 : foreign ? 1.12 : 0.92, tracking)
    }
}

// MARK: Nothing stands still

/// All that stands on it drifts, by a little more than a line is thick, all the time. The system does that by itself.
struct Drifts<Content: View> {
    let calm: Bool
    let size: CGSize
    @ViewBuilder let content: () -> Content
}

/// How the drift goes: a round takes this long, and passes these places, in parts of the window's width and height.
enum Drift {
    static let round = 230.0
    static let when = [0, 0.17, 0.33, 0.5, 0.67, 0.83, 1]
    static let across = [-0.015, 0.009, 0.016, 0.001, -0.017, 0.011, -0.015], down = [-0.012, 0.004, -0.015, 0.016, 0.007, -0.014, -0.012]

    @MainActor static func put(on layer: CALayer, size: CGSize, calm: Bool, isFlipped: Bool = true) {
        layer.removeAnimation(forKey: "drifts")
        guard !calm, size.width > 0 else { return }
        func go(_ path: String, _ places: [Double], _ by: Double) -> CAAnimation {
            let go = CAKeyframeAnimation(keyPath: path)
            go.values = places.map { $0 * by }
            go.keyTimes = when.map { NSNumber(value: $0) }
            go.timingFunctions = when.dropFirst().map { _ in CAMediaTimingFunction(name: .easeInEaseOut) }
            go.duration = round
            return go
        }
        let both = CAAnimationGroup()
        both.animations = [go("transform.translation.x", across, size.width), go("transform.translation.y", down, isFlipped ? size.height : -size.height)]
        both.duration = round
        both.repeatCount = .infinity
        // iOS takes it away otherwise when the app is put aside.
        both.isRemovedOnCompletion = false
        // It moves by a point or two a second.
        both.preferredFrameRateRange = CAFrameRateRange(minimum: 15, maximum: 30, preferred: 30)
        layer.add(both, forKey: "drifts")
    }
}

#if os(macOS)
final class DriftHost<Content: View>: PlatformView {
    let inside: NSHostingView<Content>
    var calm = false { didSet { if calm != oldValue { put() } } }
    private var setFor = CGSize.zero

    init(_ content: Content) {
        inside = NSHostingView(rootView: content)
        super.init(frame: .zero)
        inside.sizingOptions = []
        inside.safeAreaRegions = []
        wantsLayer = true
        inside.wantsLayer = true
        addSubview(inside)
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func layout() {
        super.layout()
        inside.frame = bounds
        if setFor != bounds.size { put() }
    }
    override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); if window != nil { put() } }

    private func put() {
        guard let layer = inside.layer else { return }
        setFor = bounds.size
        // The layer counts from the foot unless its view says otherwise.
        Drift.put(on: layer, size: bounds.size, calm: calm, isFlipped: self.layer?.isGeometryFlipped ?? true)
    }
}

extension Drifts: NSViewRepresentable {
    func makeNSView(context: Context) -> DriftHost<Content> {
        let host = DriftHost(content())
        host.calm = calm
        return host
    }
    func updateNSView(_ view: DriftHost<Content>, context: Context) {
        view.inside.rootView = content()
        view.calm = calm
    }
}
#else
extension Drifts: UIViewRepresentable {
    final class Held { var inside: UIHostingController<Content>?; var setFor = CGSize.zero; var calm = false }
    func makeCoordinator() -> Held { Held() }
    func makeUIView(context: Context) -> UIView {
        let inside = UIHostingController(rootView: content()), box = UIView()
        inside.view.backgroundColor = .clear
        inside.safeAreaRegions = []
        inside.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        box.isUserInteractionEnabled = false
        box.addSubview(inside.view)
        context.coordinator.inside = inside
        return box
    }
    func updateUIView(_ view: UIView, context: Context) {
        let held = context.coordinator
        held.inside?.rootView = content()
        guard held.setFor != size || held.calm != calm, let layer = held.inside?.view.layer else { return }
        (held.setFor, held.calm) = (size, calm)
        Drift.put(on: layer, size: size, calm: calm)
    }
}
#endif

// MARK: Somebody is here

/// Over all of it while it is on show or on its way: a move of the mouse, a press or a turn of the wheel ends it.
struct RoomHands { let room: RoomModel }

#if os(macOS)
final class HandsView: PlatformView {
    weak var room: RoomModel?

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        guard trackingAreas.isEmpty else { return }
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
    }
    private func moved() { room?.points(NSEvent.mouseLocation) }
    override func mouseMoved(with event: NSEvent) { moved() }
    override func mouseEntered(with event: NSEvent) { moved() }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) { room?.touch() }
    override func rightMouseDown(with event: NSEvent) { room?.touch() }
    override func otherMouseDown(with event: NSEvent) { room?.touch() }
    override func scrollWheel(with event: NSEvent) { room?.touch() }
}

extension RoomHands: NSViewRepresentable {
    func makeNSView(context: Context) -> HandsView { HandsView(frame: .zero) }
    func updateNSView(_ view: HandsView, context: Context) { view.room = room }
}
#else
extension RoomHands: View { var body: some View { Color.clear.contentShape(.rect).gesture(DragGesture(minimumDistance: 0).onEnded { _ in room.touch() }) } }

/// Hears of every finger that comes down anywhere in the window, and takes nothing from whom it is meant for.
/// A trackpad or a mouse on an iPad tells of itself apart from them: `scrolls` and `points`.
struct Fingers: UIViewRepresentable {
    let down: () -> Void
    var scrolls: () -> Void = {}
    var points: (CGPoint) -> Void = { _ in }

    final class Hears: UIGestureRecognizer {
        var down: () -> Void = {}
        override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
            down()
            state = .failed
        }
    }
    final class Joins: UIView, UIGestureRecognizerDelegate {
        let hears = Hears()
        var scrolls: () -> Void = {}
        var points: (CGPoint) -> Void = { _ in }
        private lazy var wheel = {
            let wheel = UIPanGestureRecognizer(target: self, action: #selector(scrolled))
            (wheel.allowedScrollTypesMask, wheel.allowedTouchTypes) = (.all, [])
            return wheel
        }()
        private lazy var pointer = UIHoverGestureRecognizer(target: self, action: #selector(pointed))

        @objc private func scrolled() { scrolls() }
        @objc private func pointed(_ pointer: UIHoverGestureRecognizer) { if pointer.state == .began || pointer.state == .changed { points(pointer.location(in: nil)) } }
        func gestureRecognizer(_ one: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            for one in [hears, wheel, pointer] {
                one.view?.removeGestureRecognizer(one)
                if one !== hears { (one.cancelsTouchesInView, one.delegate) = (false, self) }
                window?.addGestureRecognizer(one)
            }
        }
    }
    func makeUIView(context: Context) -> Joins {
        let view = Joins()
        view.isUserInteractionEnabled = false
        (view.hears.cancelsTouchesInView, view.hears.delaysTouchesEnded) = (false, false)
        return view
    }
    func updateUIView(_ view: Joins, context: Context) { (view.hears.down, view.scrolls, view.points) = (down, scrolls, points) }
}
#endif
