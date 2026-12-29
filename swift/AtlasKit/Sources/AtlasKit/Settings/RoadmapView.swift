import SwiftUI

/// The Roadmap, a tab of the Settings: what is worked on now, what comes next with the Friday ideas first, and what comes later. The words are today's (`app/ui/roadmap.js`), and `SameTests` holds them to that.
struct RoadmapView: View {
    let app: AppModel
    @State private var wide = 1000.0
    @State private var loved = Loved()
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    struct Idea: Identifiable { let release: Int, name: String, what: String; var id: Int { release } }
    struct Work: Identifiable {
        let name: String, what: String
        var list: String?
        var ideas: [String] = []
        var needs: String?
        var draws: RoadDrawing.Kind?
        var id: String { name }
    }

    /// The ideas after this one waited for the new Mac app and have no day yet.
    static let fridays = 11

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
    static let now = Work(name: "ATLAS on the iPhone and iPad",
                          what: "Rebuilt with Apple's own tools, as on the Mac. It is ready to be put on them, and has not been tried on one yet. The artist's page, with the songs an artist is best known for, is being built.",
                          list: "In it already", ideas: ["Songs you download, made small for the phone", "The lock screen, swipes, and a Now playing you can drag away", "Favorites, playlists, and Orbits over the whole screen"], draws: .hand)
    static let next = [
        Work(name: "Your iPhone and iPad join your devices", what: "The PC and the Mac show each other what plays, and one controls the other. The iPhone and iPad come next. After that AirPlay, on Apple's devices first and on Windows last.", draws: .devices),
        Work(name: "No crackle between two songs", what: "It can be heard when the next song has another sample rate, on the Mac and on the PC."),
        Work(name: updates, what: "As ATLAS on Windows does already."),
    ]
    static let later = [Work(name: "The iPhone and iPad app without a cable", what: "Through Apple's TestFlight, which also brings its updates.", needs: "Apple asks 99 dollars a year for it. To decide when we get there.")]
    /// A Mac that has this version has that already.
    private static let updates = "The Mac app updates itself"
    private static var nextHere: [Work] {
        #if os(macOS)
        next.filter { $0.name != updates }
        #else
        next
        #endif
    }

    /// The next `count` Fridays that bring an idea, from the day `from`: a month's last one has none from January 29, 2027 on, it is
    /// for cleaning up. A Friday's own idea is out by ten in the morning.
    static func ideaFridays(_ count: Int, from: Date = .now, _ calendar: Calendar = .current) -> [String] {
        var days: [String] = []
        let today = calendar.startOfDay(for: from), ahead = (6 - calendar.component(.weekday, from: from) + 7) % 7
        guard var day = calendar.date(byAdding: .day, value: ahead == 0 && calendar.component(.hour, from: from) >= 11 ? 7 : ahead, to: today), let cleans = calendar.date(from: DateComponents(year: 2027, month: 1, day: 29)) else { return [] }
        while days.count < count, let after = calendar.date(byAdding: .day, value: 7, to: day) {
            let isLast = calendar.component(.month, from: after) != calendar.component(.month, from: day)
            if !isLast || day < cleans {
                let (month, number) = (calendar.component(.month, from: day), calendar.component(.day, from: day))
                days.append("\(["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][month - 1]) \(number)")
            }
            day = after
        }
        return days
    }

    var body: some View {
        // One that is in the app leaves the list.
        let ideas = Self.ideas.filter { !app.news.has($0.release) }, soon = ideas.filter { $0.release <= Self.fridays }, waiting = ideas.filter { $0.release > Self.fridays }
        let days = Self.ideaFridays(soon.count)
        VStack(alignment: .leading, spacing: 12) {
            say("What ATLAS is getting, in the order it comes. What is in already stands in the changelog, under Settings.").padding(.top, 26).padding(.bottom, 16)
            top("Now", isFirst: true)
            list([Self.now])
            top("Next")
            if !soon.isEmpty {
                say("An idea every Friday, but not on a month's last one. ATLAS says what is new when one is in.").padding(.bottom, 16)
                VStack(spacing: 0) { ForEach(Array(soon.enumerated()), id: \.element.id) { idea($1, on: days.indices.contains($0) ? days[$0] : nil, isFirst: $0 == 0, isTop: $0 == 0) } }
            }
            list(Self.nextHere)
            top("Later")
            list(Self.later)
            if !waiting.isEmpty {
                say("And the ideas that waited for the new Mac app, with no day yet.").padding(.top, 32).padding(.bottom, 16)
                VStack(spacing: 0) { ForEach(waiting) { idea($0, on: nil, isTop: $0.id == waiting.first?.id) } }
            }
            Text("The drawings are ideas, not the finished thing. Want another order, or something else? Say so in Claude Code.").small().foregroundStyle(palette.inkMuted)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        // In whole points. The sizes go by it, and a thousandth more or less each time would never end.
        .onGeometryChange(for: CGFloat.self) { $0.size.width.rounded() } action: { wide = $0 }
        .task { loved = await Loved.ask(app.engine) }
    }

    private func say(_ words: String) -> some View { Text(words).type(.sans, 14, line: 21.7).fixedSize(horizontal: false, vertical: true).frame(maxWidth: 504, alignment: .leading) }

    private func top(_ words: String, isFirst: Bool = false) -> some View {
        let large = clamp(40, 0.05 * window.width, 80)
        return Text(words).type(.display, large, line: 0.86 * large).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).lineLimit(1).fixedSize()
            .padding(.top, isFirst ? 0 : clamp(56, 0.07 * window.width, 110)).padding(.bottom, 24).padding(.leading, -0.02 * large).accessibilityAddTraits(.isHeader)
    }

    private func list(_ all: [Work]) -> some View { VStack(spacing: 0) { ForEach(all) { row($0, isTop: $0.id == all.first?.id) } } }

    private func line() -> some View { Rectangle().fill(palette.line).frame(height: 1) }

    private func idea(_ one: Idea, on day: String?, isFirst: Bool = false, isTop: Bool) -> some View {
        let number = isFirst ? clamp(56, 0.09 * wide, 120) : clamp(30, 0.04 * wide, 52), name = isFirst ? clamp(30, 0.04 * wide, 56) : clamp(22, 0.024 * wide, 32)
        return HStack(alignment: day != nil ? .top : .firstTextBaseline, spacing: clamp(16, 0.03 * wide, 44)) {
            Text("\(one.release)").type(.display, number, line: number * (isFirst ? 0.8 : 1)).monospacedDigit().foregroundStyle(isFirst ? palette.ink : palette.inkFaint).fixedSize().frame(width: clamp(52, 0.09 * wide, 124), alignment: .leading)
            VStack(alignment: .leading, spacing: isFirst ? 8 : 4) {
                if let day { Text(day).label().foregroundStyle(palette.inkFaint) }
                Text(one.name).type(.display, name, line: name).textCase(.uppercase)
                Text(one.what).type(.sans, 14, line: 21.7).foregroundStyle(isFirst ? palette.ink : palette.inkMuted).fixedSize(horizontal: false, vertical: true)
            }
            // 56 of the letter 0, at the text's size.
            .frame(maxWidth: 470, alignment: .leading)
            Spacer(minLength: 0)
        }
        .padding(.vertical, isFirst ? clamp(20, 0.03 * wide, 36) : clamp(14, 0.018 * wide, 22))
        .padding(.top, isTop ? 0 : 1).overlay(alignment: .top) { if !isTop { line() } }
        .accessibilityElement(children: .combine)
    }

    private func row(_ one: Work, isTop: Bool) -> some View {
        let gap = clamp(16, 0.03 * wide, 44), isNarrow = wide <= 760, first = isNarrow && one.draws != nil ? 44 : clamp(40, 0.07 * wide, 96), plus = clamp(36, 0.05 * wide, 64)
        let drawing = one.draws.map { RoadDrawing(app: app, kind: $0, cover: $0 == .devices ? loved.covers.dropFirst(4).first ?? loved.covers.first : loved.covers.dropFirst(2).first) }
        return HStack(alignment: .top, spacing: gap) {
            Text("+").type(.mono, plus, line: 0.8 * plus).foregroundStyle(palette.inkFaint).frame(width: first, alignment: .leading)
            if isNarrow { VStack(alignment: .leading, spacing: 16) { words(one); drawing } } else {
                words(one)
                drawing.frame(width: one.draws == nil ? nil : clamp(280, 0.42 * wide, 560))
            }
        }
        .padding(.vertical, clamp(20, 0.03 * wide, 36))
        .padding(.top, isTop ? 0 : 1).overlay(alignment: .top) { if !isTop { line() } }
    }

    private func words(_ one: Work) -> some View {
        let name = clamp(26, 0.03 * wide, 40)
        return VStack(alignment: .leading, spacing: 8) {
            Text(one.name).type(.display, name, line: name).textCase(.uppercase).fixedSize(horizontal: false, vertical: true)
            Text(one.what).type(.sans, 14, line: 21.7).fixedSize(horizontal: false, vertical: true)
            if let list = one.list {
                Text(list).label().foregroundStyle(palette.inkFaint).padding(.top, 10)
                VStack(spacing: 0) {
                    ForEach(one.ideas, id: \.self) { Text($0).type(.sans, 14, line: 21).foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 5).padding(.top, 1).overlay(alignment: .top) { line() } }
                    line()
                }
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
struct RoadDrawing: View {
    enum Kind { case hand, devices }
    let app: AppModel
    let kind: Kind
    let cover: String?
    @Environment(\.palette) private var palette

    var body: some View {
        Color.clear.aspectRatio(16 / 9.5, contentMode: .fit)
            .overlay {
                GeometryReader { box in
                    let size = box.size
                    switch kind {
                    case .hand:
                        one(size, 0.24, 0.32, 4 / 3, foot: 0.88, pad: 0.016)
                        one(size, 0.63, 0.15, 19 / 9, foot: 0.88, pad: 0.01)
                    case .devices:
                        one(size, 0.07, 0.47, 1 / 1.6, foot: 0.83, pad: 0.016, stands: false)
                        one(size, 0.58, 0.2, 4 / 3, foot: 0.83, pad: 0.016)
                        one(size, 0.82, 0.11, 19 / 9, foot: 0.83, pad: 0.01)
                    }
                }
            }
            .background { BoxLight(covers: app.covers, of: cover.map { [$0] } ?? []) }
            .background(palette.surface1).clipped()
            .overlay { Rectangle().strokeBorder(palette.line) }
            .accessibilityHidden(true)
    }

    /// Each stands on a line, `foot` from the top. All sizes are parts of the drawing's width.
    private func one(_ size: CGSize, _ x: Double, _ across: Double, _ shape: Double, foot: Double, pad: Double, stands: Bool = true) -> some View {
        let wide = size.width, w = across * wide, h = w * shape, room = pad * wide
        return screen(wide, CGRect(x: x * wide, y: foot * size.height - h, width: w, height: h), pads: EdgeInsets(top: room, leading: room, bottom: room, trailing: room), stands: stands)
    }

    private func screen(_ wide: Double, _ at: CGRect, pads: EdgeInsets, stands: Bool) -> some View {
        let room = at.width - pads.leading - pads.trailing - 2, gap = stands ? 0 : 0.06 * room, side = stands ? room : 0.42 * room
        let picture = CoverView(covers: app.covers, path: Covers.path(cover)).frame(width: side, height: side).background(Color(0x050505, 0x4d / 255.0)).clipped()
        return Group {
            if stands { VStack(spacing: 0.06 * (at.height - pads.top - pads.bottom - 2)) { picture; lines(wide, room); Spacer(minLength: 0) } } else { HStack(spacing: gap) { picture; lines(wide, room - side - gap) }.frame(maxHeight: .infinity) }
        }
        .padding(pads).padding(1)
        .frame(width: at.width, height: at.height)
        .background(Color(0x050505, 0x8c / 255.0))
        .overlay { Rectangle().strokeBorder(Color(0xffffff, 0xa6 / 255.0)) }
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
