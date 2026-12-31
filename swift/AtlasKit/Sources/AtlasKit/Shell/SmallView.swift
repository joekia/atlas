import SwiftUI

/// What a small screen has in the place of the Mac's bar: the song in one short row, and the tabs under it. Both float over the
/// page, which goes on under them. A press on the song, or a pull up, opens Now playing.
struct SmallFoot: View {
    let app: AppModel
    @Environment(\.palette) private var palette
    @Environment(\.edges) private var edges
    @Environment(\.accessibilityReduceMotion) private var calm
    @Namespace private var lit
    static let row = 56.0, tabs = 58.0, gap = 8.0
    /// How far it stays from the screen's lower edge. An iPhone's corners are round, and the foot is too.
    static func under(_ edges: EdgeInsets) -> Double { max(gap, edges.bottom - 14) }
    static func high(_ edges: EdgeInsets) -> Double { row + gap + tabs + under(edges) }

    var body: some View {
        let player = app.barPlayer, song = player.song, keys = player.shown.keys, open = app.settings.isOpen ? nil : app.library.here?.place.tab
        // Whose song it is, and first where it plays when that is not here.
        let under = [app.connect.other.map { "On \($0.called)" }, song?.artist].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")
        VStack(spacing: Self.gap) {
            HStack(spacing: 4) {
                Button(action: app.openNow) {
                    HStack(spacing: 12) {
                        CoverView(covers: app.covers, path: app.barSleeve).frame(width: 40, height: 40).clipShape(.rect(cornerRadius: Refresh.now(8, Refresh.round(.player) - 8), style: Refresh.now(.circular, .continuous)))
                        VStack(alignment: .leading, spacing: 2) {
                            Text(song.map { name($0.title, or: "No title") } ?? "Nothing is playing").type(.sansSemi, 14, line: 18)
                            if !under.isEmpty { Text(under).type(.sans, 12, line: 16).foregroundStyle(palette.barMuted) }
                        }
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(Plain())
                .accessibilityLabel("Now playing and lyrics")
                // Hearts are given on the device that plays.
                if app.connect.other == nil { SignKey(sign: keys.love.sign, words: keys.love.words, can: keys.love.can, size: SmallNow.key, press: player.pressLove) }
                SignKey(sign: keys.play.sign, words: keys.play.words, can: keys.play.can, size: SmallNow.key, icon: 18, rests: palette.ink) { player.press("play") }
                SignKey(sign: keys.next.sign, words: keys.next.words, can: keys.next.can, size: SmallNow.key) { player.press("next") }
            }
            .padding(.leading, 8).padding(.trailing, 6)
            .frame(height: Self.row)
            .overlay(alignment: .bottom) { HowFar(player: player, ink: palette.ink).frame(height: 2).clipShape(.capsule).padding(.horizontal, 20).accessibilityHidden(true) }
            .floats(round: Refresh.now(18, Refresh.round(.player)))
            .pullsNow(app)
            Group {
                if Refresh.isOn {
                    Rail(at: open.flatMap { Tab.allCases.firstIndex(of: $0) }, inset: 5, round: Refresh.round(.player), ground: .clear, lit: Color(0xffffff, 0x1f / 255.0)) {
                        ForEach(Tab.allCases, id: \.self) { tab in TabKey(app: app, tab: tab).frame(maxWidth: .infinity, maxHeight: .infinity).slidTo { app.library.go(tab.place) } }
                    }
                } else {
                    HStack(spacing: 0) {
                        ForEach(Tab.allCases, id: \.self) { tab in
                            TabKey(app: app, tab: tab).frame(maxWidth: .infinity, maxHeight: .infinity)
                                .background { if tab == open { RoundedRectangle(cornerRadius: Self.tabs / 2 - 5, style: .continuous).fill(Color(0xffffff, 0x1f / 255.0)).matchedGeometryEffect(id: "tab", in: lit) } }
                        }
                    }
                    .animation(calm ? nil : .spring(duration: 0.34, bounce: 0.18), value: open)
                    .padding(5)
                }
            }
            .frame(height: Self.tabs)
            .floats(round: Refresh.now(Self.tabs / 2, Refresh.round(.player)))
        }
        .padding(.horizontal, 12)
        .padding(.bottom, Self.under(edges))
        // What goes on under the foot is dark there, so that its words can be read on every page.
        .background(alignment: .bottom) {
            LinearGradient(stops: [.init(color: Color(0x050505, 0), location: 0), .init(color: Color(0x050505, 0.86), location: 0.62)], startPoint: .top, endPoint: .bottom)
                .padding(.top, -18).allowsHitTesting(false)
        }
        .overlay(alignment: .topLeading) { SmallSaid(app: app).alignmentGuide(.top) { [over = 8 + app.handfulIsHigh] in $0.height + over } }
        .foregroundStyle(palette.barInk)
        .monospacedDigit()
    }
}

extension View {
    /// Glass over the page. Before iOS 26 it is the older blur.
    @ViewBuilder func floats(round: Double) -> some View {
        let shape = RoundedRectangle(cornerRadius: round, style: .continuous)
        #if os(iOS)
        if #available(iOS 26, *) { contentShape(shape).glassEffect(.regular.tint(Color(0x050505, 0.45)), in: shape) } else { blurred(shape) }
        #else
        blurred(shape)
        #endif
    }

    private func blurred(_ shape: RoundedRectangle) -> some View {
        contentShape(shape).background { shape.fill(.ultraThinMaterial).environment(\.colorScheme, .dark) }.overlay { shape.strokeBorder(Color(0xffffff, 0x23 / 255.0)) }
    }
}

/// What the player says, and that something new is in, over the foot.
private struct SmallSaid: View {
    let app: AppModel
    var body: some View {
        let library = app.library, note = library.isNote && !app.mapIsOn ? library.said : ("", false)
        ZStack(alignment: .bottomLeading) { BarNews(app: app).opacity(note.0.isEmpty ? 1 : 0); BarSaid(player: app.barPlayer); BarSaid(said: note) }.padding(.horizontal, 16)
            .task(id: note.0) {
                guard !note.0.isEmpty, (try? await Task.sleep(for: .seconds(note.1 ? 8 : 3))) != nil, library.said.words == note.0 else { return }
                library.say("")
            }
            // What went wrong stays on the Mac's bar. Here it lies over the page, so it goes when it has been read.
            .task(id: app.player.said.words) {
                guard app.player.said.wrong, (try? await Task.sleep(for: .seconds(10))) != nil else { return }
                app.player.say("", wrong: false)
            }
    }
}

/// Now playing on a small screen: the song large, or its words, the queue, who made it, or you and it, over the same keys as
/// in the Mac's bar.
struct SmallNow: View {
    let app: AppModel
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window
    @Environment(\.edges) private var edges
    @Environment(\.accessibilityReduceMotion) private var calm
    @Namespace private var cover
    static let key = CGSize(width: 44, height: 44)

    var body: some View {
        // Now playing stands for the device that is controlled. Its words, its queue and who made it are looked at there.
        let song = app.player.song, other = app.connect.other, player = app.barPlayer
        VStack(spacing: 0) {
            head
            if other != nil { TheirSong(app: app).frame(maxHeight: .infinity) } else if let side = app.smallSide {
                if let song { short(song).pullsNow(app).padding(.bottom, 14) }
                Group { if side == .lyrics { LyricsPane(app: app) } else { SidePlace(app: app) } }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .clipped()
            } else { SmallSong(app: app, cover: cover).frame(maxHeight: .infinity) }
            VStack(spacing: 10) {
                TimeBlock(player: player, wave: other == nil ? app.wave : app.connect.wave, gap: 6, isStacked: true)
                Transport(player: player, sizes: BarSizes(window), isLarge: true).pullsNow(app)
                HStack(spacing: 0) {
                    if let other {
                        Button { app.devicesAreUp = true } label: {
                            HStack(spacing: 7) { SignView(name: other.sign, size: 14); Text(other.called).type(.mono, 11, line: 16, tracking: 0.04).textCase(.uppercase).lineLimit(1) }.frame(height: 44).contentShape(.rect)
                        }
                        .buttonStyle(Plain()).accessibilityLabel("You control \(other.called). Devices")
                    } else { SignalPath(player: app.player, open: Binding { app.signalIsOpen } set: { app.signalIsOpen = $0 }, isAtLeft: true) }
                    Spacer(minLength: 8)
                    if app.connect.isThere { SignKey(sign: "devices", words: app.barPlace.map { "Devices. The sound is on \($0)" } ?? "Devices", on: app.barPlace != nil, size: Self.key, icon: 18) { app.devicesAreUp = true } }
                    if Refresh.isOn {
                        Rail(at: other == nil ? Self.sides.firstIndex { $0.0 == app.smallSide } : nil, wide: Self.key.width, inset: 2, ground: Color(0x050505, 0x7a / 255.0), lit: palette.ink, turns: true) { sides(other == nil) }
                            .environment(\.keyRound, .field).environment(\.keyGlow, .clear).padding(.leading, 8)
                    } else { sides(other == nil) }
                }
                .pullsNow(app)
            }
            .padding(.top, 12)
            .foregroundStyle(palette.barInk)
            .monospacedDigit()
            .overlay(alignment: .topLeading) { BarSaid(player: player).alignmentGuide(.top) { $0.height + 8 } }
        }
        .animation(calm ? nil : .spring(duration: 0.42, bounce: 0.08), value: app.smallSide)
        .padding(.horizontal, 24)
        .padding(.top, edges.top).padding(.bottom, max(12, edges.bottom))
        // Wherever nothing else takes the finger.
        .background { Color.clear.contentShape(.rect).pullsNow(app) }
    }

    private static let sides = [(Side.lyrics, "Lyrics"), (.queue, "Queue"), (.yours, "You and this song")]
    private func sides(_ isHere: Bool) -> some View {
        ForEach(Self.sides, id: \.0) { side, words in
            let ring = Refresh.now(Color(0xffffff, 0x36 / 255.0), .clear), fill = Refresh.now(Color(0xffffff, 0x0b / 255.0), .clear)
            SignKey(sign: side.sign, words: words, can: isHere, on: isHere && app.smallSide == side, size: Self.key, icon: 18, ring: ring, fill: fill) { app.pressSmall(side) }.opacity(isHere ? 1 : 0.35).slidTo(isHere) { app.pressSmall(side) }
        }
    }

    private var head: some View {
        HStack(spacing: 0) {
            // The sign for back, turned: this page came from below, and goes there.
            SignKey(sign: "back", words: "Close Now playing", size: Self.key, icon: 18, rests: palette.ink, press: app.closeNow).rotationEffect(.degrees(-90)).padding(.leading, app.buttonsTake - 12)
            Spacer()
            #if os(iOS)
            if app.connect.other == nil, let song = app.player.song { SongMore(app: app, song: song, size: Self.key) }
            #endif
            if app.player.song != nil, app.connect.other == nil { SignKey(sign: "look", words: app.isDressed ? "The artist's look is on. Press to have it plain" : "Dress it in the artist's look", on: app.isDressed, size: Self.key, rests: palette.ink, press: app.turnLook) }
            SignKey(sign: "screen", words: "Across the room: the whole screen", size: Self.key, rests: palette.ink, press: app.openRoom).padding(.trailing, -12)
        }
        .frame(height: 48)
        .contentShape(.rect)
        .pullsNow(app)
    }

    /// The song in one row, over what stands in the place of its cover.
    private func short(_ song: Song) -> some View {
        Button { app.pressSmall(nil) } label: {
            HStack(spacing: 12) {
                CoverView(covers: app.covers, path: app.barCover).clipShape(.rect(cornerRadius: Refresh.corner(3, .small))).glides(in: cover).frame(width: 48, height: 48)
                VStack(alignment: .leading, spacing: 2) {
                    Text(name(song.title, or: "No title")).type(.sansSemi, 16, line: 20)
                    Text(who(song)).type(.sans, 13, line: 17).foregroundStyle(palette.barMuted)
                }
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .accessibilityLabel("Show the cover")
    }
}

/// The cover as large as there is room for, and under it the title, who it is by, and its heart.
private struct SmallSong: View {
    let app: AppModel
    let cover: Namespace.ID

    var body: some View {
        let love = app.player.shown.keys.love
        GeometryReader { room in
            NowSong(app: app, width: room.size.width, high: room.size.height, glides: cover) {
                SignKey(sign: love.sign, words: love.words, can: love.can, size: SmallNow.key, icon: 22, rests: Palette().ink, press: app.player.pressLove).padding(.trailing, -10)
            }
                .frame(width: room.size.width, height: room.size.height)
        }
        .contentShape(.rect)
        .pullsNow(app)
    }
}

/// Now playing of a device that is controlled from here: its cover, its song and who it is by.
private struct TheirSong: View {
    let app: AppModel
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
        let song = app.connect.remote.song
        GeometryReader { room in
            VStack(alignment: .leading, spacing: 18) {
                let cover = max(0, min(room.size.width, room.size.height - 146))
                BigCover(covers: app.covers, cover: song?.cover).clipShape(.rect(cornerRadius: NowCover.round)).frame(width: cover, height: cover)
                    .frame(maxWidth: .infinity, alignment: .leading)
                VStack(alignment: .leading, spacing: 8) {
                    NowTitle(title: song.map { name($0.title, or: "No title") } ?? "Nothing is playing", dressed: false, width: room.size.width, high: window.height)
                    Text(song.map(who) ?? "").type(.sans, 15, line: 21).foregroundStyle(palette.barMuted).lineLimit(2)
                }
                .frame(maxWidth: .infinity, minHeight: 112, alignment: .topLeading)
            }
            .frame(width: room.size.width, height: room.size.height)
        }
        .contentShape(.rect)
        .pullsNow(app)
    }
}

/// The devices, pulled up over what is on show.
struct DevicesSheet: View {
    let app: AppModel
    var body: some View {
        DevicesPanel(app: app)
            .padding(.horizontal, 20).padding(.top, 26)
            .environment(\.palette, Palette()).environment(\.isOnPage, false)
            .foregroundStyle(Palette().ink)
            .presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Color(0x0c0d0f))
            .preferredColorScheme(.dark)
    }
}
