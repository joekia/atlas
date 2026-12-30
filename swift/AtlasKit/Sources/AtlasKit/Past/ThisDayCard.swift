import SwiftUI

/// On this day, on Explore: a row for each year that has listens. Pressed, it plays that day in the order it was heard. A date
/// with nothing has no card (`app/ui/thisday.css`).
struct ThisDayCard: View {
    let app: AppModel
    let page: OpenPage
    @Environment(\.palette) private var palette

    var body: some View {
        let thisDay = app.library.thisDay, years = thisDay.years
        if !years.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                Text("On this day").label().foregroundStyle(palette.inkFaint).padding(.bottom, 12).accessibilityAddTraits(.isHeader)
                ForEach(years) { one in
                    YearRow(app: app, one: one).overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }.transition(.opacity)
                }
                Rectangle().fill(palette.line).frame(height: 1)
                if thisDay.folded > 0 { BracketKey(words: "More · \(thisDay.folded)", press: thisDay.unfold).padding(.top, 12) }
            }
            // No wider than this, so that a year, its covers and its keys are one row also in a very wide window.
            .frame(maxWidth: 1100, alignment: .leading)
            .opacity(thisDay.isOld ? 0 : 1)
            .allowsHitTesting(!thisDay.isOld)
            .accessibilityHidden(thisDay.isOld)
            .padding(.top, 16)
            .onGeometryChange(for: ClosedRange<Double>.self) { let at = $0.frame(in: .named("page")); return at.minY...max(at.minY, at.maxY) } action: { page.thisDayAt = $0 }
            .transition(.opacity)
        }
    }
}

private struct YearRow: View {
    let app: AppModel
    let one: ThisDay.Year
    @State private var hovered = false
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        let thisDay = app.library.thisDay, isNarrow = cards.room <= 640, plays = one.here > 0
        let play = { (key: ThisDayModel.Key) in { () -> Void in Task { await thisDay.press(key, one) } } }
        HStack(spacing: window.isSmall ? 12 : 16) {
            YearKey(year: one.year, name: one.name) { if thisDay.mayPress { app.library.go(.history(one.date)) } }.frame(width: window.isSmall ? 58 : 68, alignment: .leading)
            words(isNarrow).frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 4) { ForEach(one.covers.prefix(window.isSmall ? 1 : isNarrow ? 2 : 4), id: \.self) { Sleeve(app: app, cover: $0, of: $0).frame(width: 48, height: 48) } }.environment(\.coverRound, .card).accessibilityHidden(true)
            // Where nothing can be pointed at, the two keys that line it up are in a menu, as they are for a song.
            if window.isSmall { menu(play) } else { keys(play).frame(width: 116, alignment: .trailing) }
        }
        .padding(window.isSmall ? EdgeInsets(top: 8, leading: 0, bottom: 8, trailing: 0) : EdgeInsets(top: 8, leading: 8, bottom: 8, trailing: 8))
        .frame(minHeight: isNarrow ? 72 : 64)
        .background(hovered && plays ? palette.surface2 : .clear)
        .contentShape(.rect)
        .onTapGesture { if plays { play(.play)() } }
        .onHover { hovered = $0 }
        .hand(plays)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(one.name)
    }

    /// What came of a press stands where the numbers are, so that the row keeps its height.
    private func words(_ isNarrow: Bool) -> some View {
        let did = app.library.thisDay.did[one.day]
        return VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 0) {
                Text(one.names).lineLimit(1)
                // Where there is no room for all the names, it still says that there were more.
                if !one.more.isEmpty { Text(one.more).fixedSize() }
            }
            .type(.sansMedium, 14, line: 20).foregroundStyle(palette.ink).help(one.names + one.more)
            .accessibilityElement(children: .ignore).accessibilityLabel(one.names + one.more)
            ZStack(alignment: .topLeading) {
                Group {
                    if isNarrow { VStack(alignment: .leading, spacing: 0) { ForEach(one.much, id: \.self) { Text($0) } } } else { Text(one.much.joined(separator: " // ")) }
                }
                .foregroundStyle(palette.inkMuted).lineLimit(1).opacity(did == nil ? 1 : 0)
                if let did { Text(did.words).foregroundStyle(did.wrong ? palette.signal : palette.ink).lineLimit(isNarrow ? 2 : 1).help(did.words).transition(.opacity) }
            }
            .data()
            .animation(.easeOut(duration: 0.2), value: did)
            .onChange(of: did) { if let did { AccessibilityNotification.Announcement(did.words).post() } }
        }
    }

    @ViewBuilder private func keys(_ play: @escaping (ThisDayModel.Key) -> () -> Void) -> some View {
        if one.here > 0 {
            HStack(spacing: 6) {
                SignKey(sign: "play", words: "Play · \(one.name)", rests: palette.ink, rim: palette.lineStrong, press: play(.play)).padding(.trailing, 4)
                BoxKey(sign: "playNext", words: "Play Next · \(one.name)", ink: palette.ink, edge: palette.lineStrong, hoverEdge: palette.ink, press: play(.next))
                BoxKey(sign: "playLast", words: "Play Last · \(one.name)", ink: palette.ink, edge: palette.lineStrong, hoverEdge: palette.ink, press: play(.last))
            }
            // Beside a key is not in the row: who misses Play Next does not want the day in place of the queue.
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing)
            .contentShape(.rect)
            .onTapGesture {}
        } else { Color.clear.frame(height: 1) }
    }

    @ViewBuilder private func menu(_ play: @escaping (ThisDayModel.Key) -> () -> Void) -> some View {
        let key = "thisday-\(one.day)"
        if one.here > 0 {
            SignKey(sign: "dots", words: "What to do with \(one.name)", on: app.menu.key == key, size: SmallNow.key) {
                app.menu.open(at: key, for: one.name, [.init("play", "Play", play(.play)), .init("playNext", "Play Next", play(.next)), .init("playLast", "Play Last", play(.last)), .init("before", "Open in History") { app.library.go(.history(one.date)) }])
            }
            .opensMenu(app.menu, key).padding(.trailing, -10)
        }
    }
}

private struct YearKey: View {
    let year: Int, name: String
    let press: () -> Void
    @State private var hovered = false
    var body: some View {
        Button(action: press) {
            Text(String(year)).type(.display, 34, line: 34).foregroundStyle(Color(0xf6f6f4)).fixedSize()
                .overlay(alignment: .bottom) { if hovered { Rectangle().fill(Color(0xf6f6f4)).frame(height: 2) } }
                .padding(.vertical, 4).contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().help("Open \(name) in History").accessibilityLabel("Open \(name) in History")
    }
}
