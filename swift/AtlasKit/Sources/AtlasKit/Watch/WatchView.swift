import SwiftUI

/// A music video over the whole window, at its own shape, on a soft light of its own colours.
struct WatchView: View {
    let app: AppModel
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let watch = app.watch
        ZStack {
            if let on = watch.on {
                Inside(app: app, watch: watch, on: on)
                    .frame(width: window.width, height: window.height)
                    .modifier(Grows(far: watch.grown, from: watch.from, window: window))
                    .transition(.identity)
            }
        }
        .onChange(of: calm, initial: true) { watch.isCalm = calm }
        .onChange(of: window, initial: true) { watch.room = window }
    }

    /// It is cut to the cover it comes out of, and the cut grows to the window.
    private struct Grows: ViewModifier, Animatable {
        var far: Double
        let from: CGRect?, window: CGSize
        nonisolated var animatableData: Double { get { far } set { far = newValue } }

        func body(content: Content) -> some View {
            if let from, far < 1 {
                let cut = from.intersection(CGRect(origin: .zero, size: window)), rest = 1 - far
                let left = cut.minX * rest, top = cut.minY * rest, right = (window.width - cut.maxX) * rest, bottom = (window.height - cut.maxY) * rest
                content.clipShape(Cut(to: CGRect(x: left, y: top, width: window.width - left - right, height: window.height - top - bottom))).opacity(min(1, far * 4))
            } else {
                content.clipShape(Cut(to: CGRect(origin: .zero, size: window))).opacity(from == nil ? far : 1)
            }
        }
    }

    private struct Cut: Shape {
        let to: CGRect
        func path(in room: CGRect) -> Path { Path(to) }
    }
}

private struct Inside: View {
    let app: AppModel
    let watch: WatchModel
    let on: WatchModel.Shown
    @Environment(\.window) private var window
    @Environment(\.edges) private var edges
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let side = max(clamp(20, 0.03 * window.width, 48), edges.leading, edges.trailing), rests = watch.isResting, told = watch.says != nil, lit = watch.film.isLit
        ZStack {
            Color.black
            Light(watch: watch)
            ZStack {
                Still(covers: app.covers, path: on.video.still)
                    // Once the video lies over it, the still has gone.
                    .opacity(told ? 0.28 : lit ? 0 : 1)
                    .animation(calm ? nil : told || !lit ? .easeInOut(duration: 0.4) : .linear(duration: 0.001).delay(0.4), value: [told, lit])
                WatchPicture(film: watch.film)
                    .opacity(told ? 0.28 : lit ? 1 : 0)
                    .animation(calm ? nil : .easeInOut(duration: 0.4), value: [told, lit])
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(.rect)
            .onTapGesture {
                #if os(iOS)
                // A finger has no way to only move.
                if watch.isResting { return watch.wake() }
                #endif
                watch.toggle()
            }
            #if os(macOS)
            .simultaneousGesture(TapGesture(count: 2).onEnded { watch.whole() })
            #endif
            Waits(watch: watch, most: min(0.8 * window.width, 520) + 38).position(x: window.width / 2, y: 0.44 * window.height)
            FilmKey(sign: "out", words: "Close the video") { Task { await watch.close() } }
                .padding(.top, max(20, edges.top)).padding(.trailing, side)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                .modifier(Goes(rests: rests))
            foot(side)
                .frame(maxHeight: .infinity, alignment: .bottom)
                .modifier(Goes(rests: rests))
            if let says = watch.says { SaysBox(says: says).id(says.number).frame(width: min(0.8 * window.width, 460) + 50).position(x: window.width / 2, y: 0.42 * window.height).transition(.opacity) }
        }
        .foregroundStyle(Color(0xf6f6f4))
        .modifier(Moves(watch: watch))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("The video of \(name(on.song.title, or: "No title"))")
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape) { watch.key(.leave) }
    }

    private func foot(_ side: Double) -> some View {
        let low = window.height <= 520, size = low ? 26 : clamp(30, 0.042 * window.width, 64)
        return VStack(spacing: low ? 6 : 14) {
            HStack(alignment: .bottom, spacing: 24) {
                VStack(alignment: .leading, spacing: 6) {
                    Text(name(on.song.title, or: "No title")).type(.display, size, line: 0.95 * size).textCase(.uppercase).accessibilityAddTraits(.isHeader)
                    Text([on.song.artist, on.song.album].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")).type(.sansMedium, 16, line: 21.6).foregroundStyle(Color(0xe8e9eb)).frame(minHeight: 21.6)
                }
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
                BracketKey(words: "Not this video", can: !watch.asksWrong, edge: Color(0xffffff, 0x7a / 255.0), ground: Color(0x050505, 0x8c / 255.0)) { watch.notThisVideo() }.help("It is the video of something else")
            }
            SeekLine(watch: watch)
            HStack(spacing: 24) {
                Times(watch: watch).frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 14) {
                    if on.row.count > 1 { FilmKey(sign: "previous", words: "The video before", can: !on.isFirst) { watch.previous() } }
                    FilmKey(sign: watch.film.goes ? "pause" : "play", words: watch.film.goes ? "Pause" : "Play", main: true) { watch.toggle() }
                    if on.row.count > 1 { FilmKey(sign: "next", words: "The next video", can: !on.isLast) { watch.step(1) } }
                }
                // An iPhone and an iPad have keys of their own for the volume, and it is the whole screen there.
                #if os(macOS)
                HStack(spacing: 14) {
                    SignView(name: "speaker", size: 16).accessibilityHidden(true)
                    Loud(app: app).frame(width: clamp(80, 0.09 * window.width, 130))
                    FilmKey(sign: app.screen.isOn ? "shrink" : "whole", words: app.screen.isOn ? "Leave the whole screen" : "Whole screen") { watch.whole() }
                }
                .frame(maxWidth: .infinity, alignment: .trailing)
                #else
                Color.clear.frame(maxWidth: .infinity, maxHeight: 1)
                #endif
            }
        }
        .padding(EdgeInsets(top: low ? 60 : 120, leading: side, bottom: max(clamp(18, 0.026 * window.height, 32), edges.bottom), trailing: side))
        // Under the keys it is dark, whatever the video shows there. A press there is the video's.
        .background { LinearGradient(stops: [.init(color: .black.opacity(0), location: 0), .init(color: .black.opacity(0x94 / 255.0), location: 0.42), .init(color: .black.opacity(0xd6 / 255.0), location: 1)], startPoint: .top, endPoint: .bottom).allowsHitTesting(false) }
    }

    private struct Goes: ViewModifier {
        let rests: Bool
        @Environment(\.accessibilityReduceMotion) private var calm
        func body(content: Content) -> some View { content.opacity(rests ? 0 : 1).allowsHitTesting(!rests).animation(calm ? nil : .timingCurve(0.25, 0.1, 0.25, 1, duration: 0.35), value: rests) }
    }

    /// Any move of the pointer brings the keys back.
    private struct Moves: ViewModifier {
        let watch: WatchModel
        @State private var was = CGPoint.zero
        func body(content: Content) -> some View {
            #if os(macOS)
            content.onContinuousHover(coordinateSpace: .global) { phase in
                // Also told when only something moved under it.
                guard case .active(let at) = phase, at != was else { return }
                was = at
                watch.wake()
            }
            #else
            content
            #endif
        }
    }

    private struct Light: View {
        let watch: WatchModel
        var body: some View { if let light = watch.light { Image(decorative: light, scale: 1).resizable().interpolation(.high) } }
    }

    private struct Still: View {
        let covers: Covers
        let path: String
        @State private var picture: CGImage?
        @Environment(\.accessibilityReduceMotion) private var calm
        var body: some View {
            ZStack { if let picture { Image(decorative: picture, scale: 1).resizable().interpolation(.high).aspectRatio(contentMode: .fit).transition(.opacity) } }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .task(id: path) {
                    withAnimation(calm ? nil : .easeInOut(duration: 0.4)) { picture = nil }
                    let got = await covers.picture(path, most: 2560)
                    if !Task.isCancelled { withAnimation(calm ? nil : .easeInOut(duration: 0.4)) { picture = got } }
                }
        }
    }

    private struct Times: View {
        let watch: WatchModel
        var body: some View { Text("\(clock(watch.held ?? watch.film.at)) / \(clock(watch.film.length))").type(.mono, 15, line: 15).monospacedDigit().fixedSize() }
    }

    private struct SeekLine: View {
        let watch: WatchModel
        var body: some View {
            let length = watch.film.length, at = watch.held ?? watch.film.at
            FilmLine(far: length > 0 ? at / length : 0, here: length > 0 ? max(at, watch.film.here) / length : 0, words: "Where in the video", value: "\(clock(at)) of \(clock(length))", step: length > 0 ? 5 / length : 0) { watch.hold($0 * length) } ends: { watch.letGo() }
        }
    }

    private struct Loud: View {
        let app: AppModel
        var body: some View {
            let loud = app.player.shown.volume.percent
            FilmLine(far: loud / 100, here: 0, words: "Volume", value: "\(Int(loud))%", step: 0.05) {
                app.watch.turn(to: $0 * 100)
                app.watch.wake()
            } ends: {}
        }
    }

    private struct Waits: View {
        let watch: WatchModel
        let most: Double
        @State private var words = ""
        @Environment(\.accessibilityReduceMotion) private var calm
        var body: some View {
            Text(words).type(.sansMedium, 15, line: 21).multilineTextAlignment(.center)
                .padding(.horizontal, 19).padding(.vertical, 13)
                .background(Color(0x050505, 0xb8 / 255.0)).overlay { Rectangle().strokeBorder(Color(0xffffff, 0x3d / 255.0)) }
                .frame(maxWidth: most)
                .opacity(watch.wait == nil ? 0 : 1)
                .animation(calm ? nil : .easeInOut(duration: 0.3), value: watch.wait == nil)
                .allowsHitTesting(false)
                .accessibilityHidden(watch.wait == nil)
                // The words stay while it goes.
                .onChange(of: watch.wait, initial: true) { if let wait = watch.wait { words = wait } }
        }
    }

    private struct SaysBox: View {
        let says: WatchModel.Says
        var body: some View {
            VStack(spacing: 18) {
                Text(says.words).bodyText().multilineTextAlignment(.center)
                HStack(spacing: 8) { ForEach(says.keys) { BracketKey(words: $0.words, edge: Color(0xffffff, 0x7a / 255.0), ground: Color(0x050505, 0x8c / 255.0), press: $0.press) } }
            }
            .frame(maxWidth: .infinity)
            .padding(25)
            .background(Color(0x050505, 0xe0 / 255.0))
            .overlay { Rectangle().strokeBorder(Color(0xffffff, 0x5c / 255.0)) }
        }
    }
}

/// A round key on a video.
private struct FilmKey: View {
    let sign: String, words: String
    var can = true, main = false
    let press: () -> Void
    @State private var hovered = false
    @FocusState private var focused: Bool

    var body: some View {
        let size = main ? 58.0 : 44, over = hovered && can
        Button(action: press) {
            SignView(name: sign, size: 18)
                .foregroundStyle(main ? Color(0x0a0a0a) : can ? Color(0xf6f6f4) : Color(0xffffff, 0x66 / 255.0))
                .frame(width: size, height: size)
                .background(main ? (over ? .white : Color(0xf6f6f4)) : Color(0x050505, (over ? 0xd9 : 0x8c) / 255.0), in: .circle)
                .overlay { if !main { Circle().strokeBorder(Color(0xffffff, over ? 1 : can ? 0x5c / 255.0 : 0x2e / 255.0)) } }
                .contentShape(.circle)
        }
        .buttonStyle(Plain()).disabled(!can)
        .focused($focused).focusEffectDisabled()
        .keyRing(focused) { Circle().inset(by: -3).stroke(.white, lineWidth: 2) }
        .onHover { hovered = $0 }.hand(can).help(words).accessibilityLabel(words)
    }
}

/// A line of what was seen, what is here, and what is still to come, with a grip on it. All in parts of the whole.
private struct FilmLine: View {
    let far: Double, here: Double
    let words: String, value: String
    /// How far one step is, for who can't see it.
    let step: Double
    let moves: (Double) -> Void
    let ends: () -> Void
    private static let grip = 6.0

    var body: some View {
        GeometryReader { room in
            let wide = room.size.width, far = min(1, max(0, far))
            ZStack(alignment: .leading) {
                Rectangle().fill(Color(0xffffff, 0x3d / 255.0)).frame(height: 5)
                Rectangle().fill(Color(0xffffff, 0x80 / 255.0)).frame(width: max(0, min(1, here) - far) * wide, height: 5).offset(x: far * wide).blendMode(.normal)
                Rectangle().fill(Color(0xf6f6f4)).frame(width: far * wide, height: 5)
                Rectangle().fill(.white).frame(width: Self.grip, height: 19).background { Rectangle().fill(Color(0x000000, 0x8c / 255.0)).padding(-2) }.offset(x: far * (wide - Self.grip))
            }
            .frame(width: wide, height: 24)
            .contentShape(.rect)
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { moves(min(1, max(0, ($0.location.x - Self.grip / 2) / max(1, wide - Self.grip)))) }
                .onEnded { _ in ends() })
        }
        .frame(height: 24)
        .hand()
        .accessibilityElement()
        .accessibilityLabel(words)
        .accessibilityValue(value)
        .accessibilityAdjustableAction { way in
            moves(min(1, max(0, far + (way == .increment ? step : -step))))
            ends()
        }
    }
}

// MARK: The keys that open one

/// On the cover of the song that plays. It is as far from the cover's foot, however large that is.
struct NowWatchKey: View {
    let press: () -> Void
    @State private var hovered = false
    @FocusState private var focused: Bool
    var body: some View {
        Button(action: press) {
            HStack(spacing: 9) {
                SignView(name: "video", size: 16)
                Text("Video").type(.sansSemi, 15, line: 15)
            }
            .foregroundStyle(hovered ? Color(0x0a0a0a) : Color(0xf6f6f4))
            .padding(.leading, 13).padding(.trailing, 16).frame(height: 40)
            .background(hovered ? Color(0xf6f6f4) : Color(0x050505, 0xc7 / 255.0))
            .overlay { Rectangle().strokeBorder(hovered ? Color(0xf6f6f4) : Color(0xffffff, 0x7a / 255.0)) }
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).focused($focused).focusEffectDisabled()
        .keyRing(focused) { Rectangle().inset(by: -3).stroke(.white, lineWidth: 2) }
        .onHover { hovered = $0 }.hand().help("Watch the video").accessibilityLabel("Watch the video")
    }
}

/// An artist's videos, in a row on their page.
struct ClipsRow: View {
    let app: AppModel
    let clips: [Clip]
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 17) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                let size = clamp(24, 0.02 * window.width, 36)
                Text("Videos").type(.display, size, line: size, tracking: 0.012).textCase(.uppercase).accessibilityAddTraits(.isHeader)
                Text("\(clips.count)").data().foregroundStyle(palette.inkMuted)
            }
            ScrollView(.horizontal) {
                HStack(alignment: .top, spacing: 14) {
                    ForEach(Array(clips.enumerated()), id: \.element.id) { at, clip in
                        ClipCard(app: app, clip: clip, wide: clamp(210, 0.21 * window.width, 330)) { Task { await app.watch.open(clip.song, from: clip.spot, video: clip.video, row: clips, at: at) } }
                    }
                }
                .padding(.trailing, 72)
            }
            .scrollIndicators(.never)
            .fixedSize(horizontal: false, vertical: true)
            .mask { HStack(spacing: 0) { Color.black; LinearGradient(colors: [.black, .clear], startPoint: .leading, endPoint: .trailing).frame(width: 90) } }
        }
    }
}

private struct ClipCard: View {
    let app: AppModel
    let clip: Clip
    let wide: Double
    let press: () -> Void
    @State private var hovered = false
    @State private var picture: CGImage?
    @FocusState private var focused: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        let title = name(clip.song.title, or: "No title")
        Button(action: press) {
            VStack(alignment: .leading, spacing: 4) {
                Color(0x050505, 0x4d / 255.0)
                    .overlay { if let picture { Image(decorative: picture, scale: 1).resizable().interpolation(.high).scaledToFill() } }
                    .frame(width: wide, height: wide * 9 / 16)
                    .clipped()
                    .spot(app.watch.spots, clip.spot)
                    .overlay(alignment: .bottomLeading) {
                        SignView(name: "play", size: 18).foregroundStyle(hovered ? Color(0x0a0a0a) : Color(0xf6f6f4)).frame(width: 40, height: 40)
                            .background(hovered ? Color(0xf6f6f4) : Color(0x050505, 0xb8 / 255.0), in: .circle)
                            .overlay { Circle().strokeBorder(Color(0xffffff, 0x7a / 255.0)) }
                            .padding(12)
                    }
                    .padding(.bottom, 5)
                Text(title).underline(hovered).type(.sansMedium, 14, line: 20).padding(.top, 4)
                Text([clip.song.album, clip.video.seconds.map(clock)].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")).small().foregroundStyle(palette.inkMuted)
            }
            .lineLimit(1)
            .frame(width: wide, alignment: .leading)
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).focused($focused).focusEffectDisabled()
        .keyRing(focused) { Rectangle().inset(by: -1.5).stroke(palette.ink) }
        .onHover { hovered = $0 }.hand()
        .accessibilityElement(children: .ignore).accessibilityLabel("Watch the video of \(title)").accessibilityAddTraits(.isButton)
        .task(id: clip.video.name) {
            // Without a still of it, its song's cover.
            var got = await app.covers.picture(clip.video.still, most: 1320)
            if got == nil, let cover = Covers.path(clip.song.cover) { got = await app.covers.picture(cover) }
            if !Task.isCancelled { picture = got }
        }
    }
}
