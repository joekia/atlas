import SwiftUI

/// What the bar's sizes are at a width and a height of the window (`docs/swift/player-bar.md`, section 2).
struct BarSizes: Equatable {
    private(set) var share, gap, inner, keys, time, side: Double
    private(set) var small, sideKey: CGSize
    private(set) var deck, cover, title, by: Double
    /// In the new look the player floats: how far it is from the window's foot, how much room is inside it, how far the key of the
    /// mini player is from the others, and how large the play key is.
    static let under = 8.0, pad = 12.0
    private(set) var launcher = 12.0, play = 39.0
    /// An iPad mini held upright: what the signal is stands under the time, so that the song keeps its name.
    let isNarrow: Bool

    @MainActor init(_ window: CGSize) {
        let (wide, high) = (window.width, window.height), tight = wide <= 1100
        #if os(macOS)
        (share, isNarrow) = (wide <= 960 ? 0.24 : tight ? 0.26 : 0.27, false)
        small = tight ? CGSize(width: 31, height: 32) : CGSize(width: 36, height: 36)
        sideKey = wide <= 960 ? CGSize(width: 26, height: 32) : small
        #else
        (share, isNarrow) = (tight ? 0.31 : 0.27, wide < 820)
        small = CGSize(width: tight ? 34 : 38, height: 40)
        // For a finger, in the room the volume leaves.
        sideKey = CGSize(width: tight ? 34 : 40, height: 40)
        #endif
        gap = tight ? 10 : clamp(12, 0.016 * wide, 30)
        (inner, keys, time) = tight ? (8, 0, 6) : (12, 4, 10)
        side = wide <= 1040 ? 0 : 4
        deck = clamp(80, 0.106 * high, 116)
        cover = isNarrow ? 56 : clamp(44, 0.062 * high, 70)
        title = clamp(14, 0.0123 * wide, 18)
        by = clamp(12, 0.0105 * wide, 15)
        guard Refresh.isOn else { return }
        (deck, play) = (clamp(96, 0.12 * high, 112), 40)
        cover = deck - 2 * Self.under - 2 * Self.pad
        (gap, launcher, side) = (wide <= 960 ? 4 : tight ? 8 : clamp(12, 0.0125 * wide, 24), tight ? 8 : 12, tight ? 0 : 4)
        #if os(macOS)
        share = wide <= 960 ? 0.23 : tight ? 0.26 : 0.27
        sideKey = wide <= 960 ? CGSize(width: 28, height: 28) : CGSize(width: 32, height: 32)
        #else
        // On an iPad held upright the song keeps its name.
        if wide <= 900 { cover = min(cover, 56) }
        #endif
    }
}

/// The player along the foot of the window: the song, the keys, where it is, the signal path, the volume and what stands
/// at the side.
struct BarView: View {
    let app: AppModel
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
        // Another device's, while that one is controlled from here.
        let sizes = BarSizes(window), player = app.barPlayer, wave = app.connect.other == nil ? app.wave : app.connect.wave
        let time = TimeBlock(player: player, wave: wave, gap: sizes.time), signal = SignalPath(player: player, open: Binding { app.signalIsOpen } set: { app.signalIsOpen = $0 })
        // The wave stays wide enough to be pressed, and with the Devices key and the one for the video there, the song's name gets a share.
        let least = !Refresh.isOn ? nil : (window.width <= 900).andTouch || window.width <= 1200 && app.connect.isThere && app.watch.has(app.barPlayer.song) ? 64.0 : 104
        Row(share: sizes.share, gap: sizes.gap, isFloating: Refresh.isOn) {
            SongBlock(app: app, sizes: sizes)
            Transport(player: player, sizes: sizes)
            Group { if sizes.isNarrow { VStack(alignment: .leading, spacing: 5) { time; signal } } else { time } }.environment(\.leastWave, least)
            if !sizes.isNarrow { signal }
            // An iPad has keys of its own for that.
            #if os(macOS)
            // How loud another device is stays with that device.
            Dial(player: app.player).disabled(app.connect.other != nil).opacity(app.connect.other == nil ? 1 : 0.35)
            #endif
            SideKeys(app: app, sizes: sizes)
        }
        .modifier(Deck(sizes: sizes, isClear: app.nowIsOpen, isLit: app.isLit))
        .overlay(alignment: .topLeading) { BarSaid(player: player).alignmentGuide(.top) { [over = 8 + app.handfulIsHigh] in $0.height + over } }
        // On the map it stands over the map's keys, which are in two rows when the queue leaves little room.
        .overlay(alignment: .topLeading) { BarNews(app: app).alignmentGuide(.top) { [over = app.mapIsOn ? app.sideIsOpen && window.width <= 1250 ? 104.0 : 64 : 8 + app.handfulIsHigh] in $0.height + over } }
        .foregroundStyle(palette.barInk)
        .monospacedDigit()
        .padding(.horizontal, Refresh.now(24, window.edge - BarSizes.pad)).padding(.bottom, Refresh.now(0, BarSizes.under))
    }

    /// What it lies on: a line along the top, or in the new look a card of its own, which lets the colours of Now playing through.
    private struct Deck: ViewModifier {
        let sizes: BarSizes
        let isClear, isLit: Bool
        @Environment(\.palette) private var palette

        func body(content: Content) -> some View {
            if Refresh.isOn {
                let shape = RoundedRectangle(cornerRadius: Refresh.round(.player), style: .continuous)
                content
                    .environment(\.keyRound, nil).environment(\.keyGlow, palette.line)
                    .padding(.horizontal, BarSizes.pad)
                    .frame(height: sizes.deck - 2 * BarSizes.under)
                    .background {
                        if !isClear { shape.fill(palette.surface2).shadow(color: .black.opacity(isLit ? 0 : 0.6), radius: 32, y: 24) }
                    }
                    .overlay { shape.inset(by: -0.5).stroke(palette.line).allowsHitTesting(false) }
            } else {
                content
                    .frame(height: sizes.deck - 1)
                    .padding(.top, 1)
                    .overlay(alignment: .top) { Rectangle().fill(Color(0xffffff, 0x23 / 255.0)).frame(height: 1) }
            }
        }
    }

    /// The first block has its share of the width and gives way first; the third takes what is left.
    private struct Row: Layout {
        let share, gap: Double
        let isFloating: Bool

        func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize { proposal.replacingUnspecifiedDimensions() }

        func placeSubviews(in room: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
            var widths = subviews.map { $0.sizeThatFits(.unspecified).width }
            let others = widths.enumerated().filter { ![0, 2].contains($0.offset) }.map(\.element).reduce(0, +) + gap * Double(subviews.count - 1)
            let least = isFloating ? subviews[2].sizeThatFits(.init(width: 0, height: nil)).width : 120
            widths[0] = max(0, min(share * room.width, room.width - others - least))
            widths[2] = max(least, room.width - others - widths[0])
            var x = room.minX
            for (view, width) in zip(subviews, widths) {
                view.place(at: CGPoint(x: x, y: room.midY), anchor: .leading, proposal: .init(width: width, height: room.height))
                x += width + gap
            }
        }
    }
}

private struct SongBlock: View {
    let app: AppModel
    let sizes: BarSizes
    @Environment(\.palette) private var palette

    var body: some View {
        let held = app.connect.other != nil, player = app.barPlayer, song = player.song, love = player.shown.keys.love, cover = app.barSleeve
        HStack(spacing: sizes.inner) {
            Button { held ? app.press(.devices) : app.toggleNow() } label: { BarCover(app: app).overlay { if let album = song?.album_id, cover != nil, DayStamp.at(player.lineup) == nil { MovingSmall(app: app, album: album, stays: true).environment(\.isOnPage, false) } }.frame(width: sizes.cover, height: sizes.cover).clipShape(.rect(cornerRadius: Refresh.corner(3, .field))).spot(app.watch.spots, "bar") }
                .buttonStyle(Plain())
                .overlay { if app.nowIsOpen, !held { RoundedRectangle(cornerRadius: Refresh.now(5, Refresh.round(.field) + 2.5)).inset(by: -2.5).stroke(palette.ink) } }
                .hand()
                .help(held ? "Devices" : "Now playing and lyrics")
                .accessibilityLabel(held ? "Devices" : "Now playing and lyrics")
            HStack(spacing: sizes.inner - 8) {
                VStack(alignment: .leading, spacing: 3) {
                    LinkWords(words: song.map { name($0.title, or: "No title") } ?? "Nothing is playing", can: song?.album_id != nil) { app.go(album: song?.album_id) }
                        .type(.sansSemi, sizes.title, line: 1.25 * sizes.title, tracking: -0.022)
                    HStack(spacing: 5) {
                        let (artist, album) = (song?.artist ?? "", song?.album ?? "")
                        if !artist.isEmpty { LinkWords(words: artist, can: song?.artist_id != nil) { app.go(artist: song?.artist_id) } }
                        if !artist.isEmpty && !album.isEmpty { Text("·") }
                        if !album.isEmpty { LinkWords(words: album, can: song?.album_id != nil) { app.go(album: song?.album_id) } }
                    }
                    .type(.sans, sizes.by, line: 16)
                    .frame(height: 16)
                    .foregroundStyle(palette.barMuted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if !held, app.watch.has(song), let song {
                    SignKey(sign: "video", words: "Watch the video", size: sizes.small) { Task { await app.watch.open(song, from: "bar") } }
                        .transition(.opacity.animation(.easeOut(duration: 0.3)))
                }
                SignKey(sign: love.sign, words: love.words, can: love.can, size: sizes.small, press: player.pressLove)
            }
        }
    }
}

struct Transport: View {
    let player: Player
    let sizes: BarSizes
    /// As wide as its place, for thumbs.
    var isLarge = false

    var body: some View {
        let keys = player.shown.keys, small = isLarge ? CGSize(width: 48, height: 48) : sizes.small, icon = isLarge ? 20.0 : 16
        HStack(spacing: isLarge ? 14 : sizes.keys) {
            SignKey(sign: keys.shuffle.sign, words: keys.shuffle.words, can: keys.shuffle.can, on: keys.shuffle.on == true, size: small, icon: isLarge ? 18 : icon, press: player.pressShuffle)
            SignKey(sign: keys.previous.sign, words: keys.previous.words, can: keys.previous.can, size: small, icon: icon) { player.press("previous") }
            SignKey(sign: keys.play.sign, words: keys.play.words, can: keys.play.can, main: true, size: isLarge ? CGSize(width: 64, height: 64) : CGSize(width: sizes.play, height: sizes.play), icon: isLarge ? 24 : icon) { player.press("play") }
            SignKey(sign: keys.next.sign, words: keys.next.words, can: keys.next.can, size: small, icon: icon) { player.press("next") }
            SignKey(sign: keys.repeat.sign, words: keys.repeat.words, can: keys.repeat.can, on: keys.repeat.on == true, size: small, icon: isLarge ? 18 : icon) { player.press("repeat") }
        }
        .fixedSize()
    }
}

struct TimeBlock: View {
    let player: Player
    let wave: Wave
    let gap: Double
    /// The waveform has the whole width, and the times stand under it.
    var isStacked = false
    @State private var held: Double?
    @Environment(\.palette) private var palette
    @Environment(\.leastWave) private var least

    var body: some View {
        Group {
            if isStacked {
                VStack(spacing: gap) {
                    WaveView(player: player, wave: wave, held: $held)
                    HStack { So(player: player, held: held); Spacer(); Text(clock(player.shown.length)).fixedSize() }
                }
            } else {
                HStack(spacing: gap) {
                    So(player: player, held: held)
                    WaveView(player: player, wave: wave, held: $held).frame(minWidth: least.map { CGFloat($0) })
                    Text(clock(player.shown.length)).fixedSize()
                }
            }
        }
        .data()
        .foregroundStyle(palette.barMuted)
    }

    /// Alone, so that nothing else is looked at when the time goes on.
    private struct So: View {
        let player: Player
        let held: Double?
        var body: some View {
            let words = clock(held ?? Double(player.second))
            // The room is that of as many noughts, so that the bar is not set anew each second.
            Text(words.replacing(/[0-9]/, with: "0")).fixedSize().hidden().overlay(alignment: .leading) { Text(words).fixedSize() }
        }
    }
}

struct SignalPath: View {
    let player: Player
    /// Esc shuts it wherever the keyboard is (`AppModel.shortcut`).
    @Binding var open: Bool
    /// What it opens hangs from its left side.
    var isAtLeft = false
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let signal = player.signal
        Button { open.toggle() } label: {
            VStack(alignment: .leading, spacing: 3) {
                Text(signal.format).underline(hovered && !Refresh.isOn).type(.mono, 11, line: 15.95)
                Text(signal.mode).type(.mono, 10, line: 14.5, tracking: 0.04).foregroundStyle(palette == .dressed ? palette.barMuted : signal.tone == "exact" ? palette.bitperfect : signal.tone == "lab" ? palette.lab : palette.barMuted)
            }
            .textCase(.uppercase)
            .refreshed { $0.padding(4).background(open || hovered ? palette.line : .clear, in: .rect(cornerRadius: Refresh.round(.small), style: .continuous)) }
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .fixedSize()
        .onHover { hovered = $0 }
        .hand()
        .help("Audio details")
        .modifier(Hangs(open: $open, isAtLeft: isAtLeft, more: signal.more))
    }

    /// What it opens. On a small screen the system places it, so that all of it is on the screen and over the keys beside it.
    private struct Hangs: ViewModifier {
        @Binding var open: Bool
        let isAtLeft: Bool, more: String
        @Environment(\.palette) private var palette

        func body(content: Content) -> some View {
            #if os(iOS)
            if isAtLeft {
                content.popover(isPresented: $open, arrowEdge: .bottom) {
                    words.frame(width: 290).padding(6).presentationCompactAdaptation(.popover).foregroundStyle(Palette().ink)
                }
            } else { hung(content) }
            #else
            hung(content)
            #endif
        }

        private var words: some View {
            VStack(alignment: .leading, spacing: 8) {
                Text("Signal path").label().foregroundStyle(palette.inkFaint)
                Text(more).data().fixedSize(horizontal: false, vertical: true)
            }
            .frame(width: 270, alignment: .leading)
            .padding(17)
        }

        private func hung(_ content: Content) -> some View { content
        .overlay(alignment: isAtLeft ? .topLeading : .topTrailing) {
            if open {
                words
                .background(Color(0x101215))
                .edged(.card, Color(0xffffff, 0x30 / 255.0))
                .alignmentGuide(.top) { $0.height + 8 }
            }
        }
        .pressedOutside(open) { open = false }
        }
    }
}

private struct SideKeys: View {
    let app: AppModel
    let sizes: BarSizes
    @Environment(\.palette) private var palette

    var body: some View { if Refresh.isOn { rail } else { row } }

    private var row: some View {
        HStack(spacing: sizes.side) {
            ForEach(app.sides, id: \.self) { side in key(side).overlay(alignment: .bottom) { if side == .devices { place } } }
            // No window lies over another app's there.
            #if os(macOS)
            SignKey(sign: "pop", words: app.mini.isOpen ? "Close the mini player" : "Mini player, over your other apps", on: app.mini.isOpen, size: sizes.sideKey, press: app.toggleMini)
            #endif
        }
        .fixedSize()
    }

    /// One light travels to the panel that is open. The mini player is a window of its own, so its key stands beside them.
    private var rail: some View {
        let sides = app.sides
        return HStack(spacing: sizes.launcher) {
            Rail(at: sides.firstIndex(where: app.isOn), wide: sizes.sideKey.width, gap: sizes.side, ground: palette.ground, lit: palette.ink, turns: true) { ForEach(sides, id: \.self) { side in key(side).slidTo { app.press(side) } } }
                .environment(\.keyRound, .field).environment(\.keyGlow, .clear)
                .overlay(alignment: .bottomLeading) { if let at = sides.firstIndex(of: .devices) { place.frame(width: sizes.sideKey.width).offset(x: 4 + Double(at) * (sizes.sideKey.width + sizes.side), y: 0) } }
            #if os(macOS)
            SignKey(sign: "pop", words: app.mini.isOpen ? "Close the mini player" : "Mini player, over your other apps", on: app.mini.isOpen, size: sizes.sideKey, ring: .clear, fill: palette.line, press: app.toggleMini).environment(\.keyRound, .field)
            #endif
        }
        .fixedSize()
    }

    private func key(_ side: Side) -> some View {
        SignKey(sign: side.sign, words: app.sideWords[side] ?? "", on: app.isOn(side), size: sizes.sideKey, ring: Refresh.now(Self.ring, .clear), fill: Refresh.now(Self.fill, .clear)) { app.press(side) }
    }
    private static let ring = Color(0xffffff, 0x36 / 255.0), fill = Color(0xffffff, 0x0b / 255.0)

    /// Where the sound is, when it is not here.
    @ViewBuilder private var place: some View {
        if let place = app.barPlace {
            let name = Text(place).type(.mono, 10, line: 12, tracking: 0.04).textCase(.uppercase).foregroundStyle(palette.barInk).lineLimit(1)
            // In the middle under its key. A long one ends with the key and reaches under those before it: the edge of the
            // screen can be right beside it.
            ViewThatFits(in: .horizontal) {
                name.fixedSize()
                name.frame(width: 104, alignment: .trailing).frame(width: sizes.sideKey.width, alignment: .trailing)
            }
            .frame(width: sizes.sideKey.width + 24).offset(y: 14).allowsHitTesting(false).accessibilityHidden(true)
        }
    }
}

extension EnvironmentValues {
    /// How wide the wave of the bar is at the least.
    @Entry fileprivate var leastWave: Double?
}

/// What the player says, over the bar.
struct BarSaid: View {
    let said: (words: String, wrong: Bool)
    init(player: Player) { said = player.said }
    init(said: (words: String, wrong: Bool)) { self.said = said }
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        ZStack {
            if !said.words.isEmpty {
                Text(said.words).small().foregroundStyle(said.wrong ? palette.signal : palette.inkMuted)
                    .frame(maxWidth: window.isSmall ? window.width - 66 : min(window.width * 0.5, 580), alignment: .leading)
                    .fixedSize(horizontal: !window.isSmall, vertical: true)
                    .padding(17)
                    .background(Color(0x101215))
                    .edged(.card, Color(0xffffff, 0x30 / 255.0))
                    .transition(.asymmetric(insertion: .identity, removal: .opacity))
            }
        }
        .animation(calm ? nil : .easeOut(duration: 0.3), value: said.words.isEmpty)
        .allowsHitTesting(false)
    }
}

/// A cover, or the empty place of one.
/// The cover of the song in the player. While Daily mix or On this day plays it stands in the middle of that one's dial.
struct BarCover: View {
    let app: AppModel
    var body: some View {
        if let at = DayStamp.at(app.barPlayer.lineup) { DayStamp(covers: app.covers, path: app.barSleeve, at: at) } else { CoverView(covers: app.covers, path: app.barSleeve) }
    }
}

struct CoverView: View {
    let covers: Covers
    let path: String?
    @State private var picture: CGImage?
    @State private var got: String?
    @Environment(\.palette) private var palette
    private struct Ask: Equatable { let path: String?, round: Int }

    var body: some View {
        ZStack {
            if let picture { Image(decorative: picture, scale: 1).resizable().interpolation(.high).scaledToFill() } else if path != nil { palette.surface2 } else { Color.clear }
        }
        .task(id: Ask(path: path, round: covers.round)) {
            guard let path else { return (picture, got) = (nil, nil) }
            if picture != nil, got == path { return }
            if let here = covers.here(path) { return (picture, got) = (here, path) }
            let found = await covers.picture(path)
            if !Task.isCancelled { (picture, got) = (found, path) }
        }
    }
}
