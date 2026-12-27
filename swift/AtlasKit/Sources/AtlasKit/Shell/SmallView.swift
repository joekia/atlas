import SwiftUI

/// What a small screen has in the place of the Mac's bar: the song in one short row, and the tabs under it. A press on the
/// song, or a pull up, opens Now playing.
struct SmallFoot: View {
    let app: AppModel
    @Environment(\.palette) private var palette
    @Environment(\.edges) private var edges
    static let row = 60.0, tabs = 54.0
    static func high(_ edges: EdgeInsets) -> Double { row + tabs + max(0, edges.bottom - 10) }

    var body: some View {
        let song = app.player.song, keys = app.player.shown.keys
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                Button(action: app.openNow) {
                    HStack(spacing: 12) {
                        CoverView(covers: app.covers, path: app.barCover).frame(width: 44, height: 44).clipShape(.rect(cornerRadius: 3))
                        VStack(alignment: .leading, spacing: 2) {
                            Text(song.map { name($0.title, or: "No title") } ?? "Nothing is playing").type(.sansSemi, 14, line: 18)
                            if let artist = song?.artist, !artist.isEmpty { Text(artist).type(.sans, 12, line: 16).foregroundStyle(palette.barMuted) }
                        }
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(Plain())
                .accessibilityLabel("Now playing and lyrics")
                SignKey(sign: keys.love.sign, words: keys.love.words, can: keys.love.can, size: SmallNow.key, press: app.player.pressLove)
                SignKey(sign: keys.play.sign, words: keys.play.words, can: keys.play.can, size: SmallNow.key, icon: 18, rests: palette.ink) { app.player.press("play") }
                SignKey(sign: keys.next.sign, words: keys.next.words, can: keys.next.can, size: SmallNow.key) { app.player.press("next") }
            }
            .padding(.leading, 16).padding(.trailing, 8)
            .frame(height: Self.row)
            .overlay(alignment: .top) { Rectangle().fill(Color(0xffffff, 0x23 / 255.0)).frame(height: 1) }
            .overlay(alignment: .top) { HowFar(player: app.player, ink: palette.ink).frame(height: 1).accessibilityHidden(true) }
            .highPriorityGesture(DragGesture(minimumDistance: 24).onEnded { if $0.translation.height < -40 { app.openNow() } })
            HStack(spacing: 0) { ForEach(Tab.allCases, id: \.self) { TabKey(app: app, tab: $0).frame(maxWidth: .infinity) } }
                .padding(.horizontal, 6)
                .frame(height: Self.tabs)
        }
        .padding(.bottom, max(0, edges.bottom - 10))
        .background(Color(0x050505))
        .overlay(alignment: .topLeading) { SmallSaid(app: app).alignmentGuide(.top) { $0.height + 8 } }
        .foregroundStyle(palette.barInk)
        .monospacedDigit()
    }
}

/// What the player says, and that something new is in, over the foot.
private struct SmallSaid: View {
    let app: AppModel
    var body: some View {
        let library = app.library, note = library.isNote && !app.mapIsOn ? library.said : ("", false)
        ZStack(alignment: .bottomLeading) { BarNews(app: app).opacity(note.0.isEmpty ? 1 : 0); BarSaid(player: app.player); BarSaid(said: note) }.padding(.horizontal, 16)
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
    static let key = CGSize(width: 44, height: 44)

    var body: some View {
        let song = app.player.song
        VStack(spacing: 0) {
            head
            if let side = app.smallSide {
                if let song { short(song).padding(.bottom, 14) }
                Group { if side == .lyrics { LyricsPane(app: app) } else { SidePlace(app: app) } }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .clipped()
            } else { SmallSong(app: app).frame(maxHeight: .infinity) }
            VStack(spacing: 10) {
                TimeBlock(player: app.player, wave: app.wave, gap: 6, isStacked: true)
                Transport(player: app.player, sizes: BarSizes(window), isLarge: true)
                HStack(spacing: 0) {
                    SignalPath(player: app.player, open: Binding { app.signalIsOpen } set: { app.signalIsOpen = $0 }, isAtLeft: true)
                    Spacer(minLength: 8)
                    ForEach([Side.lyrics, .queue, .credits, .yours], id: \.self) { side in
                        SignKey(sign: side.sign, words: Self.words(side), on: app.smallSide == side, size: Self.key, icon: 18) { app.pressSmall(side) }
                    }
                }
            }
            .padding(.top, 12)
            .foregroundStyle(palette.barInk)
            .monospacedDigit()
            .overlay(alignment: .topLeading) { BarSaid(player: app.player).alignmentGuide(.top) { $0.height + 8 } }
        }
        .padding(.horizontal, 24)
        .padding(.top, edges.top).padding(.bottom, max(12, edges.bottom))
    }

    private static func words(_ side: Side) -> String {
        switch side {
        case .lyrics: "Lyrics"
        case .queue: "Queue"
        case .credits: "Who made this song"
        case .yours: "You and this song"
        }
    }

    private var head: some View {
        HStack(spacing: 0) {
            // The sign for back, turned: this page came from below, and goes there.
            SignKey(sign: "back", words: "Close Now playing", size: Self.key, icon: 18, rests: palette.ink, press: app.closeNow).rotationEffect(.degrees(-90)).padding(.leading, app.buttonsTake - 12)
            Spacer()
            if app.player.song != nil { SignKey(sign: "look", words: app.isDressed ? "The artist's look is on. Press to have it plain" : "Dress it in the artist's look", on: app.isDressed, size: Self.key, rests: palette.ink, press: app.turnLook) }
            SignKey(sign: "screen", words: "Across the room: the whole screen", size: Self.key, rests: palette.ink, press: app.openRoom).padding(.trailing, -12)
        }
        .frame(height: 48)
        .contentShape(.rect)
        .highPriorityGesture(DragGesture(minimumDistance: 24).onEnded { if $0.translation.height > 60 { app.closeNow() } })
    }

    /// The song in one row, over what stands in the place of its cover.
    private func short(_ song: Song) -> some View {
        Button { app.pressSmall(nil) } label: {
            HStack(spacing: 12) {
                CoverView(covers: app.covers, path: app.barCover).frame(width: 48, height: 48).clipShape(.rect(cornerRadius: 3))
                VStack(alignment: .leading, spacing: 2) {
                    Text(name(song.title, or: "No title")).type(.sansSemi, 16, line: 20)
                    Text([song.artist, song.album].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")).type(.sans, 13, line: 17).foregroundStyle(palette.barMuted)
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

    var body: some View {
        let love = app.player.shown.keys.love
        GeometryReader { room in
            NowSong(app: app, width: room.size.width, high: room.size.height)
                .overlay(alignment: .bottomTrailing) {
                    SignKey(sign: love.sign, words: love.words, can: love.can, size: SmallNow.key, icon: 20, press: app.player.pressLove).padding(.trailing, -12)
                }
                .frame(width: room.size.width, height: room.size.height)
        }
        .contentShape(.rect)
        .highPriorityGesture(DragGesture(minimumDistance: 24).onEnded { if $0.translation.height > 80, abs($0.translation.width) < 80 { app.closeNow() } })
    }
}
