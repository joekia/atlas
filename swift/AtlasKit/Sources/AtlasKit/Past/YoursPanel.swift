import SwiftUI

/// You and this song: since when you know it, how often you came back, how much in each stretch of time, and what often
/// comes right after it (`app/ui/yours.js`, `docs/swift/screens.md`, section 19).
struct YoursPanel: View {
    let app: AppModel
    @State private var tint: Color?
    @State private var scroll = ScrollPosition()
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    private static let spots = [CGRect(x: -0.7, y: -0.6, width: 1.5, height: 1.3), CGRect(x: 0.2, y: -0.5, width: 1.5, height: 1.3), CGRect(x: -0.4, y: 0.3, width: 1.5, height: 1.3), CGRect(x: 0.3, y: 0.3, width: 1.5, height: 1.3)]

    var body: some View {
        let yours = app.yours, shown = yours.shown, song = [shown.song?.title, shown.song?.artist].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")
        VStack(alignment: .leading, spacing: 6) {
            Text("You and this song").type(.display, Refresh.now(28, 30), line: Refresh.now(28, 30), tracking: Refresh.now(0.012, 0)).textCase(.uppercase).lineLimit(1).frame(height: 32).accessibilityAddTraits(.isHeader)
            if !song.isEmpty { Text(song).small().foregroundStyle(palette.inkMuted).lineLimit(1).help(song) }
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    past(shown)
                    next(shown)
                }
            }
            .scrollPosition($scroll)
            .scrollBounceBehavior(.basedOnSize)
            .fadesOut()
            .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1).offset(y: -1) }
            .padding(.top, 9)
            .padding(.horizontal, -16)
        }
        .onChange(of: shown.turn) { withAnimation(calm ? nil : .easeOut(duration: 0.3)) { scroll.scrollTo(edge: .top) } }
    }

    /// The numbers and the bars, in the light of the cover.
    private func past(_ shown: YoursModel.Shown) -> some View {
        let low = window.height <= 760, cover = shown.wrong ? "" : shown.song?.cover ?? "", dressed = Palette.dressed
        return ZStack(alignment: .topLeading) {
            VStack(alignment: .leading, spacing: 0) {
                if !shown.line.isEmpty {
                    Text(shown.line).bodyText().foregroundStyle(shown.wrong ? palette.signal : palette.ink).fixedSize(horizontal: false, vertical: true)
                } else if let past = shown.past {
                    Numbers(past: past, tint: tint ?? Color(0xf6f6f4), low: low)
                    if let until = until(past) { Text(until).small().foregroundStyle(dressed.inkMuted).padding(.top, 14) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(EdgeInsets(top: low ? 14 : 18, leading: 16, bottom: low ? 12 : 16, trailing: 16))
            .id(shown.turn)
            .transition(calm ? .identity : .asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.32)), removal: .opacity.animation(.easeOut(duration: 0.2))))
        }
        .padding(.bottom, 1)
        .background {
            ZStack {
                BoxLight(covers: app.covers, of: cover.isEmpty ? [] : [cover], tint: $tint, spots: Self.spots, isQuick: false).id(cover).transition(.opacity.animation(calm ? nil : .easeOut(duration: 0.7)))
            }
            .padding(.bottom, 1)
        }
        .overlay(alignment: .bottom) { Rectangle().fill(dressed.line).frame(height: 1) }
        .clipped()
        .environment(\.palette, dressed)
        .animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.4), value: shown)
        .onChange(of: cover) { tint = nil }
    }

    /// With no connection the listens end where they were last fetched.
    private func until(_ past: SongPast) -> String? {
        guard !app.library.line.up, let until = past.until, !(until == "Today" && past.times > 0) else { return nil }
        return "Counted up to \(until == "Today" || until == "Yesterday" ? until.lowercased() : until)."
    }

    private func next(_ shown: YoursModel.Shown) -> some View {
        let songs = shown.line.isEmpty ? shown.past?.next ?? [] : []
        return ZStack(alignment: .topLeading) {
            VStack(alignment: .leading, spacing: 0) {
                if !songs.isEmpty {
                    Text("Often right after it").label().foregroundStyle(palette.inkFaint).padding(EdgeInsets(top: 16, leading: 16, bottom: 7, trailing: 16)).accessibilityAddTraits(.isHeader)
                    ForEach(Array(songs.enumerated()), id: \.offset) { NextRow(app: app, song: $1) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .id(shown.turn)
            .transition(calm ? .identity : .asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.32)), removal: .opacity.animation(.easeOut(duration: 0.2))))
        }
        .padding(.bottom, 10)
    }
}

private struct Numbers: View {
    let past: SongPast
    let tint: Color
    let low: Bool
    @State private var room = 306.0
    @Environment(\.palette) private var palette
    private static let white = Color(0xf6f6f4)

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if past.times == 0 {
                Balanced {
                    Text(past.lately.map { "You played this for the first time \(inside($0))." } ?? "You have not played this before.")
                        .type(.display, 34, line: 34).textCase(.uppercase).foregroundStyle(Self.white).fixedSize(horizontal: false, vertical: true)
                }
            } else {
                facts
                if !past.bars.isEmpty { Bars(bars: past.bars, tint: tint, high: low ? 64 : 92).padding(.top, low ? 14 : 24) }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: Double.self) { $0.size.width } action: { room = $0 }
    }

    /// "today", "yesterday" or "on Mar 9, 2019", inside a sentence.
    private func inside(_ day: String) -> String { day == "Today" || day == "Yesterday" ? day.lowercased() : "on \(day)" }

    private var facts: some View {
        // Under the library it is wide: all three go beside each other.
        let wide = room >= 560
        let first = fact(past.first ?? "", past.times == 1 ? "Played once" : "First played", size: wide ? 50 : 46, wide: wide)
        let times = fact(grouped(past.times), past.bars.isEmpty ? "times, all that day" : "times in all", size: wide ? 50 : 58, wide: wide)
        let week = past.week.map { fact(grouped($0.times), "most in one week", more: $0.told, size: wide ? 50 : 58, wide: wide) }
        return Group {
            if wide {
                HStack(alignment: .top, spacing: 48) {
                    first.fixedSize(horizontal: true, vertical: false)
                    if past.times > 1 { times.frame(maxWidth: .infinity, alignment: .leading) }
                    week?.frame(maxWidth: .infinity, alignment: .leading)
                }
            } else {
                VStack(alignment: .leading, spacing: low ? 14 : 20) {
                    first
                    if past.times > 1 {
                        HStack(alignment: .top, spacing: 12) {
                            times.frame(maxWidth: .infinity, alignment: .leading)
                            week?.frame(maxWidth: .infinity, alignment: .leading)
                        }
                    }
                }
            }
        }
    }

    private func fact(_ much: String, _ what: String, more: String? = nil, size: Double, wide: Bool) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(much).type(.display, size, line: 0.86 * size).textCase(.uppercase).foregroundStyle(Self.white)
                .fixedSize(horizontal: false, vertical: true).frame(height: wide ? 50 : nil, alignment: .bottom)
            HStack(spacing: 7) {
                // The bars that have this week in them are white, and so is its sign.
                if more != nil { Color.white.frame(width: 7, height: 7) }
                Text(what).label().foregroundStyle(palette.inkMuted)
            }
            .frame(minHeight: wide ? 16 : 14, alignment: .top)
            if let more { Balanced { Text(more).data().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true) } }
        }
        .accessibilityElement(children: .combine)
    }
}

/// A bar for each stretch of time. The line under them says from when until when they go, and of the one that is pointed
/// at how much it is.
private struct Bars: View {
    let bars: [SongPast.Bar]
    let tint: Color
    let high: Double
    @State private var on: Int?
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    private func times(_ many: Int) -> String { many == 0 ? "not once" : "\(grouped(many)) \(many == 1 ? "time" : "times")" }

    var body: some View {
        let most = bars.max { $0.times < $1.times }!, hasBest = bars.contains(where: \.best), pointed = on.flatMap { bars.indices.contains($0) ? bars[$0] : nil }
        VStack(spacing: 7) {
            GeometryReader { room in
                let wide = min(24, room.size.width / Double(bars.count)), step = bars.count > 1 ? (room.size.width - wide) / Double(bars.count - 1) : wide
                HStack(spacing: step - wide) {
                    ForEach(bars.indices, id: \.self) { at in
                        let bar = bars[at], isOn = on == at
                        Rectangle().fill(bar.best || isOn ? .white : tint).opacity(hasBest && !bar.best && !isOn ? 0.66 : 1)
                            .frame(height: bar.times == 0 ? 0 : max(3, high * Double(bar.times) / Double(most.times)))
                            .padding(.horizontal, 1)
                            .frame(width: wide, height: high, alignment: .bottom)
                            .background(isOn ? Color(0xffffff, 0x1f / 255.0) : .clear)
                    }
                }
                .animation(calm ? nil : .easeOut(duration: 0.16), value: on)
                .contentShape(.rect)
                .onContinuousHover { hover in
                    // Between bars that stand apart the last one stays.
                    if case .active(let spot) = hover { let at = Int(spot.x / step); if bars.indices.contains(at), spot.x - Double(at) * step < wide { on = at } } else { on = nil }
                }
                #if os(iOS)
                // A finger takes the bar nearest to it, and the same one again lets it go.
                .onTapGesture { spot in
                    let at = min(bars.count - 1, max(0, Int(spot.x / step)))
                    on = on == at ? nil : at
                }
                .drawnOver({ on = min(bars.count - 1, max(0, Int($1.x / step))) }, ends: {})
                #endif
            }
            .frame(height: high)
            .padding(.bottom, 1)
            .overlay(alignment: .bottom) { Rectangle().fill(Color(0xffffff, 0x7a / 255.0)).frame(height: 1) }
            HStack(spacing: 12) {
                Text(pointed?.told ?? bars[0].told)
                Spacer(minLength: 0)
                Text(pointed.map { times($0.times) } ?? "Now")
            }
            .data().foregroundStyle(palette.inkMuted).lineLimit(1)
        }
        // A few bars stay bars: the first and the last stand at the ends of a short line.
        .frame(maxWidth: max(220, Double(bars.count) * 24))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("From \(bars[0].told) until now. Most: \(most.told), \(times(most.times))")
        .accessibilityAddTraits(.isImage)
    }
}

/// One of the songs after it. Pressed, it plays now. Its two keys line it up, and are always in sight. What came of a
/// press stands in its second line for a moment, and stays when something is wrong.
private struct NextRow: View {
    let app: AppModel
    let song: SongPast.Next
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let title = name(song.title, or: "No title"), did = song.id.flatMap { app.yours.did[$0] }, away = !app.library.line.up && !(song.id.map(app.library.saved.contains) ?? false)
        let row = HStack(spacing: 4) {
            HStack(spacing: 12) {
                Group { if let album = song.album_id { Sleeve(app: app, cover: album, of: album) } else { palette.surface2.rounded(.card) } }.frame(width: 40, height: 40).environment(\.coverRound, .card)
                VStack(alignment: .leading, spacing: 0) {
                    Text(title).type(.sans, 14, line: 20).foregroundStyle(away ? palette.inkFaint : palette.ink).help(title)
                    Group {
                        if let did { Text(did.words).foregroundStyle(did.wrong ? palette.signal : palette.ink) } else {
                            HStack(spacing: 8) {
                                Text(song.artist ?? "")
                                Text("\(grouped(song.times)) \(song.times == 1 ? "time" : "times")").type(.mono, 12, line: 18).fixedSize()
                            }
                            .foregroundStyle(palette.inkMuted)
                        }
                    }
                    .type(.sans, 12, line: 18)
                    .padding(.top, -1)
                    .transition(.opacity.animation(.easeOut(duration: 0.2)))
                }
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .contentShape(.rect)
            if let id = song.id {
                key("playNext", "Next · \(title)", away) { await app.yours.lineUp(id, next: true) }
                key("playLast", "Add to queue · \(title)", away) { await app.yours.lineUp(id, next: false) }
            }
        }
        .padding(EdgeInsets(top: 7, leading: 16, bottom: 7, trailing: 12))
        if let id = song.id {
            row.background(hovered ? Color(0xffffff, 0x0f / 255.0) : .clear).contentShape(.rect).onTapGesture { Task { await app.yours.play(id) } }.onHover { hovered = $0 }.hand()
                .accessibilityElement(children: .contain).accessibilityAction(named: "Play") { Task { await app.yours.play(id) } }
        } else {
            row.help("Not in your library")
        }
    }

    private func key(_ sign: String, _ words: String, _ away: Bool, press: @escaping () async -> Void) -> some View {
        BoxKey(sign: sign, words: words, ink: away ? palette.inkFaint : palette.ink, edge: away ? palette.line : palette.lineStrong, hoverEdge: palette.ink) { Task { await press() } }
    }
}
