import SwiftUI

/// The words of the song and the keys above them: on Now playing, and smaller in the side place.
struct LyricsPane: View {
    let app: AppModel
    /// In the side place.
    var isSmall = false
    @State private var follows = true
    /// Goes up when the words are to follow again.
    @State private var again = 0
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    private static let ring = Color(0xffffff, 0x4d / 255.0), fill = Color(0xffffff, 0x14 / 255.0)

    var body: some View {
        let lyrics = app.lyrics, words = lyrics.words, dressed = app.wearsColours && !isSmall
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: Refresh.now(8, 4)) {
                Group {
                    if isSmall || Refresh.isOn { Text("Lyrics").type(.display, Refresh.now(28, 30), line: Refresh.now(28, 30), tracking: Refresh.now(0.012, 0)).textCase(.uppercase).foregroundStyle(palette.ink) } else { Text("Lyrics").label().foregroundStyle(palette.inkFaint).fixedSize() }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if !follows { BracketKey(words: "Follow") { again += 1 }.environment(\.keysAreBare, true).padding(.horizontal, Refresh.now(0, 4)) }
                if words?.sound == true {
                    key("sound", lyrics.withSound ? "How it sounds is under each line. Press to leave it out" : "How it sounds, under each line", on: lyrics.withSound) { lyrics.withSound.toggle() }
                }
                if words?.english == true {
                    key("english", lyrics.withEnglish ? "English is under each line. Press to leave it out" : "English, under each line", on: lyrics.withEnglish) { lyrics.withEnglish.toggle() }
                }
                if !isSmall && !window.isSmall && app.player.song != nil {
                    #if os(iOS)
                    if let song = app.player.song { SongMore(app: app, song: song, size: CGSize(width: 36, height: 36)) }
                    #else
                    if let song = app.player.song { key("dots", "More · \(name(song.title, or: "No title"))", on: !Refresh.isOn && app.menu.key == "now", press: app.openNowMenu).opensMenu(app.menu, "now") }
                    #endif
                    key("look", app.isDressed ? "The artist's look is on. Press to have it plain" : "Dress it in the artist's look", on: app.isDressed, press: app.turnLook)
                }
                if !isSmall && !window.isSmall { key("screen", "Across the room: the whole screen (F)", on: false, press: app.openRoom) }
            }
            .frame(minHeight: 32)
            .refreshed {
                // In the side place the box has the room above it, and on a small screen the song's row does.
                $0.padding(EdgeInsets(top: isSmall || window.isSmall ? 0 : 12, leading: 0, bottom: 13, trailing: 0))
                    .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
            }
            let said = says
            Text(said.words).small().foregroundStyle(said.wrong ? palette.signal : palette.inkMuted).frame(height: said.words.isEmpty ? 0 : nil)
            if let words {
                let large = Refresh.now(clamp(21, 0.0215 * window.width, 38), clamp(22, 0.024 * window.width, 44))
                let style = WordStyle(size: isSmall ? 22 : window.isSmall ? 28 : large, dressed: dressed, sound: lyrics.withSound, english: lyrics.withEnglish, isLegible: Refresh.isOn)
                if words.isTimed {
                    Timed(player: app.player, song: lyrics.song ?? "", words: words, style: style, windowHigh: window.height, again: again, isCovered: app.isCovered, follows: $follows)
                        .padding(.leading, -WordsView.left)
                } else if !words.lines.isEmpty {
                    Untimed(lines: words.lines, dressed: dressed, size: isSmall ? 17 : 20, sound: lyrics.withSound, english: lyrics.withEnglish).id(lyrics.song)
                }
            }
        }
        // An empty place for the words has its distance too.
        .padding(.bottom, !isSmall && words?.lines.isEmpty != false ? 12 : 0)
        .frame(maxHeight: words?.isTimed == true ? .infinity : nil, alignment: .top)
        .environment(\.keyRound, .card)
        .onChange(of: lyrics.song) { follows = true }
    }

    @ViewBuilder private func key(_ sign: String, _ words: String, on: Bool, press: @escaping () -> Void) -> some View {
        if Refresh.isOn { BoxKey(sign: sign, words: words, size: CGSize(width: 32, height: 32), on: on, ink: palette.ink, edge: .clear, hoverGround: palette.line, press: press) } else {
            SignKey(sign: sign, words: words, on: on, size: CGSize(width: 32, height: 32), icon: 14, ring: Self.ring, fill: Self.fill, rests: palette.ink, press: press)
        }
    }

    private var says: (words: String, wrong: Bool) {
        if app.player.song == nil { return ("Play a song to see its lyrics here.", false) }
        return switch app.lyrics.state {
        case .none, .asking: ("Looking for the lyrics.", false)
        case .failed(let why): ("The lyrics could not be asked for. \(why)", true)
        case .here(let words): (words.says ?? "", false)
        }
    }
}

/// Words that follow the song.
struct Timed {
    let player: Player
    let song: String
    let words: Words
    let style: WordStyle
    let windowHigh: Double
    let again: Int
    /// Something else has the window: they wait until they can be seen again.
    var isCovered = false
    @Binding var follows: Bool
    @Environment(\.accessibilityReduceMotion) private var calm

    @MainActor final class Held {
        var again = 0, jumped = 0, isCovered = false
        let steps = SongSteps()
    }
    @MainActor func makeCoordinator() -> Held { Held() }

    @MainActor func make(_ held: Held) -> WordsView {
        (held.again, held.jumped) = (again, player.jumped)
        let view = WordsView(frame: .zero)
        view.jumps = { [player] in player.jump(to: $0) }
        return view
    }

    @MainActor func update(_ view: WordsView, _ held: Held) {
        view.calm = calm
        view.windowHigh = windowHigh
        view.follows = { now in DispatchQueue.main.async { follows = now } }
        view.show(words.lines, style: style)
        if held.again != again { held.again = again; view.followAgain() }
        if held.isCovered != isCovered {
            held.isCovered = isCovered
            view.jumped()
        }
        hear(view, held)
        held.steps.follow(player) { [weak view, weak held] in if let view, let held { hear(view, held) } }
    }

    /// With each step of the song, and when anything else has changed.
    @MainActor private func hear(_ view: WordsView, _ held: Held) {
        if held.jumped != player.jumped { held.jumped = player.jumped; view.jumped() }
        // The last song's words stay as they are until the next one's are here.
        guard player.shown.settles || player.shown.sound == song || player.shown.sound.isEmpty else { return }
        view.hear(player.stands, moves: !isCovered && player.shown.moves && player.shown.sound == song)
    }
}

#if os(macOS)
extension Timed: NSViewRepresentable {
    func makeNSView(context: Context) -> WordsView { make(context.coordinator) }
    func updateNSView(_ view: WordsView, context: Context) { update(view, context.coordinator) }
    static func dismantleNSView(_ view: WordsView, coordinator: Held) { coordinator.steps.stop(); view.stop() }
}
#else
extension Timed: UIViewRepresentable {
    func makeUIView(context: Context) -> WordsView { make(context.coordinator) }
    func updateUIView(_ view: WordsView, context: Context) { update(view, context.coordinator) }
    static func dismantleUIView(_ view: WordsView, coordinator: Held) { coordinator.steps.stop(); view.stop() }
}
#endif

/// Lyrics with no times are text to read.
private struct Untimed: View {
    let lines: [Words.Line]
    let dressed: Bool
    let size: Double
    let sound, english: Bool

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(lines.indices, id: \.self) { at in
                    VStack(alignment: .leading, spacing: 0) {
                        Text(lines[at].text ?? "").type(.sansMedium, size, line: 1.24 * size)
                        if sound, let sound = lines[at].sound { Text(sound).type(.sansMedium, 0.8 * size, line: 1.32 * 0.8 * size).opacity(0.72) }
                        if english, let english = lines[at].english { Text(english).font(Face.sans.slanted(0.8 * size)).type(.sans, 0.8 * size, line: 1.32 * 0.8 * size).opacity(0.72) }
                    }
                    .padding(.vertical, 5)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.trailing, 12)
        }
        .foregroundStyle(dressed ? Color(0xffffff, 0xe0 / 255.0) : Color(0xc9cdd2))
        .fadesOut()
    }
}
