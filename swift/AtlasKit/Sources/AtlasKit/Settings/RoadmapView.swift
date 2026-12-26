import SwiftUI

/// The Roadmap, a tab of the Settings: the ideas that are still to come, and what comes long after, with a drawing beside its
/// words. The words are today's (`app/ui/roadmap.js`), and `SameTests` holds them to that.
struct RoadmapView: View {
    let app: AppModel
    @State private var wide = 1000.0
    @State private var loved = Loved()
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    struct Idea: Identifiable { let release: Int, name: String, what: String; var id: Int { release } }
    struct Later: Identifiable { let name: String, what: String, ideas: [String], needs: String?; var id: String { name } }

    static let ideas = [
        Idea(release: 1, name: "You and this song", what: "When you first played it, how often since, the week you played it most, and what you often play right after it."),
        Idea(release: 2, name: "On this day", what: "What you played on today's date in other years, ready to hear again."),
        Idea(release: 3, name: "Playlists with a memory", what: "A playlist that was changed or deleted by mistake can be brought back as it was."),
        Idea(release: 4, name: "One field for everything", what: "Type what you want into the search field, and it happens: play this, line up that, stop in half an hour."),
        Idea(release: 5, name: "Keep tonight", what: "A good run of songs becomes a playlist with one press."),
        Idea(release: 6, name: "Front to back", what: "An album, whole and in its order, with a pause where the record would be turned over."),
        Idea(release: 7, name: "The booklet", what: "An album opens like the booklet of a CD, and turns its pages as the songs go by."),
        Idea(release: 8, name: "Moments", what: "Keep the second in a song that gets you, and play all of them one after the other."),
        Idea(release: 9, name: "The unheard half", what: "A mix of the songs you have and never heard, the ones closest to what you love first."),
        Idea(release: 10, name: "From here to there", what: "Pick a first song and a last one, and ATLAS finds the way between them."),
        Idea(release: 11, name: "Is it really hi-res?", what: "The road the sound takes, and a picture of what is in the file, whatever its label says."),
        Idea(release: 12, name: "Can you hear it?", what: "Two versions of one song, equally loud, switched at the same second. Then a blind round of ten, and your score."),
        Idea(release: 13, name: "A poster of your month", what: "Your month as one picture: its covers, each as large as you played it."),
        Idea(release: 14, name: "Your year, whenever you want it", what: "A look back at any of your years, over the whole window and with the music playing."),
        Idea(release: 15, name: "The shape of a night", what: "Draw how a night should go, calm, then a peak, then down, and the songs sort themselves to fit."),
        Idea(release: 16, name: "Links into ATLAS", what: "A link that opens the app at an album, or starts a playlist."),
        Idea(release: 17, name: "The family tree", what: "Who has been in a band, when, and what else they play in, with the ones you have lit up."),
    ]
    static let later = [
        Later(name: "Rebuilt in Swift, for Mac, iPhone and iPad", what: "ATLAS made again with Apple's own tools: first on the Mac, then on the iPhone and the iPad. The part that plays the music stays the one you have.",
              ideas: ["The Mac's player bar first, beside the app you use now", "Your downloads and your queue on the phone", "The lock screen, widgets and AirPlay as Apple's own apps have them"],
              needs: "To keep an app of your own on an iPhone for longer than a week at a time, Apple wants its paid developer membership. To decide when we get there."),
        Later(name: "ATLAS on Windows", what: "The app you have now, on your PC: the same pages and the same music engine as on the Mac, and each new thing on the same day.",
              ideas: ["The media keys and Windows' own media panel", "Updates that reach the PC by themselves, as on the Mac", "Untouched sound to the Scarlett, once ATLAS can have the device to itself there"], needs: nil),
    ]

    var body: some View {
        // One that is in the app leaves the list.
        let next = Self.ideas.filter { !app.news.has($0.release) }
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 14) {
                Text(next.isEmpty ? "Every idea is in" : next.count == 1 ? "The last idea" : "The next \(next.count) ideas").data()
                Text(next.isEmpty ? "Everything that stood here is in the app." : "Your ideas, one a week, on Fridays. ATLAS says what is new when one is in, and it leaves this list.").type(.sans, 14, line: 21.7).frame(maxWidth: 504, alignment: .leading)
            }
            .padding(.top, 12).padding(.bottom, 16)
            VStack(spacing: 0) { ForEach(next) { idea($0, isFirst: $0.id == next.first?.id) } }
            let large = clamp(40, 0.05 * window.width, 80)
            Text("Down the road").type(.display, large, line: 0.86 * large).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).lineLimit(1).fixedSize()
                .padding(.top, clamp(56, 0.07 * window.width, 110)).padding(.bottom, 24).padding(.leading, -0.02 * large).accessibilityAddTraits(.isHeader)
            VStack(spacing: 0) { ForEach(Array(Self.later.enumerated()), id: \.element.id) { row($1, $0) } }
            Text("The drawings are ideas, not the finished thing. Want another order, or something else? Say so in Claude Code.").small().foregroundStyle(palette.inkMuted)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGFloat.self, of: \.size.width) { wide = $0 }
        .task { loved = await Loved.ask(app.engine) }
    }

    private func line() -> some View { Rectangle().fill(palette.line).frame(height: 1) }

    private func idea(_ one: Idea, isFirst: Bool) -> some View {
        let number = isFirst ? clamp(56, 0.09 * wide, 120) : clamp(30, 0.04 * wide, 52), name = isFirst ? clamp(30, 0.04 * wide, 56) : clamp(22, 0.024 * wide, 32)
        return HStack(alignment: isFirst ? .top : .firstTextBaseline, spacing: clamp(16, 0.03 * wide, 44)) {
            Text("\(one.release)").type(.display, number, line: number * (isFirst ? 0.8 : 1)).monospacedDigit().foregroundStyle(isFirst ? palette.ink : palette.inkFaint).fixedSize().frame(width: clamp(52, 0.09 * wide, 124), alignment: .leading)
            VStack(alignment: .leading, spacing: isFirst ? 8 : 4) {
                if isFirst { Text("Next up").label().foregroundStyle(palette.inkFaint) }
                Text(one.name).type(.display, name, line: name).textCase(.uppercase)
                Text(one.what).type(.sans, 14, line: 21.7).foregroundStyle(isFirst ? palette.ink : palette.inkMuted).fixedSize(horizontal: false, vertical: true)
            }
            // 56 of the letter 0, at the text's size.
            .frame(maxWidth: 470, alignment: .leading)
            Spacer(minLength: 0)
        }
        .padding(.vertical, isFirst ? clamp(20, 0.03 * wide, 36) : clamp(14, 0.018 * wide, 22))
        .padding(.top, isFirst ? 0 : 1).overlay(alignment: .top) { if !isFirst { line() } }
        .accessibilityElement(children: .combine)
    }

    private func row(_ one: Later, _ at: Int) -> some View {
        let gap = clamp(16, 0.03 * wide, 44), isNarrow = wide <= 760, first = isNarrow ? 44 : clamp(40, 0.07 * wide, 96), plus = clamp(36, 0.05 * wide, 64)
        let drawing = RoadDrawing(app: app, isWindows: at == 1, cover: at == 1 ? loved.covers.dropFirst(4).first ?? loved.covers.first : loved.covers.dropFirst(2).first)
        return HStack(alignment: .top, spacing: gap) {
            Text("+").type(.mono, plus, line: 0.8 * plus).foregroundStyle(palette.inkFaint).frame(width: first, alignment: .leading)
            if isNarrow { VStack(alignment: .leading, spacing: 16) { words(one); drawing } } else {
                words(one)
                drawing.frame(width: clamp(280, 0.42 * wide, 560))
            }
        }
        .padding(.vertical, clamp(20, 0.03 * wide, 36))
        .padding(.top, at == 0 ? 0 : 1).overlay(alignment: .top) { if at > 0 { line() } }
    }

    private func words(_ one: Later) -> some View {
        let name = clamp(26, 0.03 * wide, 40)
        return VStack(alignment: .leading, spacing: 8) {
            Text("Later").label().foregroundStyle(palette.inkFaint)
            Text(one.name).type(.display, name, line: name).textCase(.uppercase).fixedSize(horizontal: false, vertical: true)
            Text(one.what).type(.sans, 14, line: 21.7).fixedSize(horizontal: false, vertical: true)
            Text("Ideas").label().foregroundStyle(palette.inkFaint).padding(.top, 10)
            VStack(spacing: 0) {
                ForEach(one.ideas, id: \.self) { Text($0).type(.sans, 14, line: 21).foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 5).padding(.top, 1).overlay(alignment: .top) { line() } }
                line()
            }
            if let needs = one.needs {
                Text("Needed from you").label().foregroundStyle(palette.inkFaint).padding(.top, 10)
                Text(needs).type(.sans, 14, line: 21.7).fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: 470, alignment: .leading)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// The screens the app could be on, in the light of a cover that is loved. Nothing in it works, and it does not pretend to.
private struct RoadDrawing: View {
    let app: AppModel
    let isWindows: Bool
    let cover: String?
    @Environment(\.palette) private var palette

    var body: some View {
        Color.clear.aspectRatio(16 / 9.5, contentMode: .fit)
            .overlay {
                GeometryReader { box in
                    let (wide, high) = (box.size.width, box.size.height)
                    if isWindows { screen(wide, CGRect(x: 0.18 * wide, y: 0.14 * high, width: 0.64 * wide, height: 0.72 * high), pads: EdgeInsets(top: 0.06 * wide, leading: 0.03 * wide, bottom: 0.03 * wide, trailing: 0.03 * wide)) } else {
                        let foot = 0.83 * high, pad = 0.016 * wide
                        screen(wide, CGRect(x: 0.07 * wide, y: foot - 0.47 * wide / 1.6, width: 0.47 * wide, height: 0.47 * wide / 1.6), pads: EdgeInsets(top: pad, leading: pad, bottom: pad, trailing: pad))
                        screen(wide, CGRect(x: 0.58 * wide, y: foot - 0.2 * wide * 4 / 3, width: 0.2 * wide, height: 0.2 * wide * 4 / 3), pads: EdgeInsets(top: pad, leading: pad, bottom: pad, trailing: pad), stands: true)
                        screen(wide, CGRect(x: 0.82 * wide, y: foot - 0.11 * wide * 19 / 9, width: 0.11 * wide, height: 0.11 * wide * 19 / 9), pads: EdgeInsets(top: 0.01 * wide, leading: 0.01 * wide, bottom: 0.01 * wide, trailing: 0.01 * wide), stands: true)
                    }
                }
            }
            .background { BoxLight(covers: app.covers, of: cover.map { [$0] } ?? []) }
            .background(palette.surface1).clipped()
            .overlay { Rectangle().strokeBorder(palette.line) }
            .accessibilityHidden(true)
    }

    private func screen(_ wide: Double, _ at: CGRect, pads: EdgeInsets, stands: Bool = false) -> some View {
        let room = at.width - pads.leading - pads.trailing - 2, gap = stands ? 0 : 0.06 * room, side = stands ? room : 0.42 * room
        let picture = CoverView(covers: app.covers, path: Covers.path(cover)).frame(width: side, height: side).background(Color(0x050505, 0x4d / 255.0)).clipped()
        return Group {
            if stands { VStack(spacing: 0.06 * (at.height - pads.top - pads.bottom - 2)) { picture; lines(wide, room); Spacer(minLength: 0) } } else { HStack(spacing: gap) { picture; lines(wide, room - side - gap) }.frame(maxHeight: .infinity) }
        }
        .padding(pads).padding(1)
        .frame(width: at.width, height: at.height)
        .background(Color(0x050505, 0x8c / 255.0))
        .overlay { Rectangle().strokeBorder(Color(0xffffff, 0xa6 / 255.0)) }
        .overlay(alignment: .topTrailing) { if isWindows { Text("–\u{2002}□\u{2002}×").type(.mono, 12, line: 12).foregroundStyle(Color(0xf6f6f4)).padding(.top, 0.012 * wide).padding(.trailing, 0.02 * wide) } }
        .offset(x: at.minX, y: at.minY)
    }

    private func lines(_ wide: Double, _ room: Double) -> some View {
        VStack(alignment: .leading, spacing: 0.014 * wide) {
            Rectangle().fill(Color(0xf6f6f4)).frame(width: max(0, 0.8 * room), height: 0.018 * wide)
            Rectangle().fill(Color(0xffffff, 0x8c / 255.0)).frame(width: max(0, room), height: 2)
            Rectangle().fill(Color(0xffffff, 0x8c / 255.0)).frame(width: max(0, 0.6 * room), height: 2)
        }
        .frame(width: max(0, room), alignment: .leading)
    }
}
