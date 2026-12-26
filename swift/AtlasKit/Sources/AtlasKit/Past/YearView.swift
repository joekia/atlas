import SwiftUI

/// The names of the days and the months.
enum Days {
    static let week = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]
    static let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]

    /// How many days of a year go before each of its months.
    static func starts(_ year: Int) -> [Int] {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
        return [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30].reduce(into: [0]) { $0.append($0.last! + $1) }
    }

    /// The month, from 0, and the day of it, of a day of a year.
    static func date(_ at: Int, of year: Int) -> (month: Int, day: Int) {
        let starts = starts(year), month = starts.lastIndex { $0 <= at } ?? 0
        return (month, at - starts[month] + 1)
    }

    /// "Mar 9", and "mar 9 2019" as it is typed.
    static func short(_ at: Int, of year: Int) -> String { let date = date(at, of: year); return "\(months[date.month]) \(date.day)" }
    static func typed(_ at: Int, of year: Int) -> String { "\(short(at, of: year).lowercased()) \(year)" }
}

/// A square for every day of a year, a column for each week. A day pressed is what is asked for, and several are when they
/// are drawn over. The arrows go to other years and leave what is asked for as it is.
struct YearView: View {
    let year: PastPage.Year
    let room: Double
    let write: (String) -> Void
    let turn: (Int) -> Void
    @State private var began: Int?
    @State private var now: Int?
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    private var side: Double { room / 54 }
    private static let shades = [Color(0xffffff, 0x12 / 255.0), Color(0xf6f6f4, 0x47 / 255.0), Color(0xf6f6f4, 0x80 / 255.0), Color(0xf6f6f4, 0xbf / 255.0), .white]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 6) {
                arrow(-1)
                NameKey(words: "\(year.year)", help: "All of \(year.year)") { write("\(year.year)") }
                arrow(1)
                Text(told).data().foregroundStyle(palette.inkMuted).lineLimit(1).padding(.leading, 10)
                Spacer(minLength: 0)
                if cards.room > 700 {
                    HStack(spacing: 4) {
                        Text("Less").small().foregroundStyle(palette.inkMuted).padding(.horizontal, 4)
                        ForEach(0..<5, id: \.self) { shade in Rectangle().fill(Self.shades[shade]).frame(width: 11, height: 11).overlay { if shade == 0 { Rectangle().strokeBorder(Color(0xffffff, 0x14 / 255.0)) } } }
                        Text("More").small().foregroundStyle(palette.inkMuted).padding(.horizontal, 4)
                    }
                    .fixedSize()
                    .accessibilityHidden(true)
                }
            }
            .frame(height: 28)
            VStack(spacing: 0) {
                ZStack(alignment: .topLeading) {
                    ForEach(Array(Days.starts(year.year).enumerated()), id: \.offset) { month, at in
                        // Under it the first week that is all this month's.
                        MonthKey(words: Days.months[month], can: year.today.map { at <= $0 } ?? true) { write("\(Days.months[month].lowercased()) \(year.year)") }.offset(x: Double((at + 6 + year.first) / 7) * side)
                    }
                }
                .frame(width: room, height: 18, alignment: .topLeading)
                squares
            }
        }
        .frame(width: room, alignment: .leading)
    }

    private func arrow(_ by: Int) -> some View {
        let can = by < 0 ? year.year > year.years[0] : year.year < year.years[1]
        return SignKey(sign: by < 0 ? "back" : "forth", words: "\(by < 0 ? "The year before" : "The year after") · \(year.year + by)", can: can, size: CGSize(width: 28, height: 28), rests: can ? palette.ink : Palette().inkFaint) { turn(year.year + by) }.opacity(can ? 1 : 0.3)
    }

    // MARK: The days

    private var range: ClosedRange<Int>? { began.flatMap { from in now.map { min(from, $0)...max(from, $0) } } }

    /// Of the day that is pointed at, or of those that are drawn over, or of the whole year.
    private var told: String {
        guard let days = range ?? now.map({ $0...$0 }) else { return "\(many(year.listens, "listen", "listens")) on \(many(year.on, "day", "days"))" }
        let count = year.days[days].reduce(0, +), from = Days.short(days.lowerBound, of: year.year)
        let said = days.count == 1 ? "\(Days.week[(days.lowerBound + year.first) % 7]), \(from)" : "\(from) – \(Days.short(days.upperBound, of: year.year))"
        return "\(said) // \(count > 0 ? many(count, "listen", "listens") : "nothing")"
    }

    /// The day at a spot, unless it is still to come.
    private func day(at spot: CGPoint) -> Int? {
        let column = Int((spot.x / side).rounded(.down)), row = Int((spot.y / side).rounded(.down)), at = column * 7 + row - year.first
        guard (0..<54).contains(column), (0..<7).contains(row), year.days.indices.contains(at), year.today.map({ at <= $0 }) ?? true else { return nil }
        return at
    }

    private var squares: some View {
        Canvas { pen, _ in
            let inset = min(1.5, 0.09 * side)
            for (at, count) in year.days.enumerated() {
                let box = CGRect(x: Double((at + year.first) / 7) * side, y: Double((at + year.first) % 7) * side, width: side, height: side).insetBy(dx: inset, dy: inset)
                let shade = count > 0 ? 1 + year.shades.count { count > $0 } : 0, isDrawn = range?.contains(at) ?? false, isOn = isDrawn || (began == nil && now == at)
                var one = pen
                one.opacity = isOn ? 1 : year.today.map { at > $0 } ?? false ? 0.35 : at < year.from || at >= year.to ? 0.22 : 1
                one.fill(Path(box), with: .color(Self.shades[min(4, shade)]))
                if shade == 0 { one.stroke(Path(box.insetBy(dx: 0.5, dy: 0.5)), with: .color(Color(0xffffff, 0x14 / 255.0))) }
                if isOn { one.stroke(Path(box.insetBy(dx: -1, dy: -1)), with: .color(.white), lineWidth: 2) } else if at == year.today { one.stroke(Path(box.insetBy(dx: -1.5, dy: -1.5)), with: .color(.white)) }
            }
        }
        .frame(width: room, height: 7 * side)
        .contentShape(.rect)
        .onContinuousHover { hover in
            guard began == nil else { return }
            if case .active(let spot) = hover { if let day = day(at: spot) { now = day } } else { now = nil }
        }
        #if os(macOS)
        .gesture(DragGesture(minimumDistance: 0).onChanged { draws($0.startLocation, $0.location) }.onEnded { _ in drew() })
        #else
        .onTapGesture { spot in if let day = day(at: spot) { press(day...day) } }
        .drawnOver(draws, ends: drew)
        #endif
        .hand()
        .accessibilityElement()
        .accessibilityLabel("The days of \(year.year): \(many(year.listens, "listen", "listens")) on \(many(year.on, "day", "days"))")
        .accessibilityHint("A day is also asked for by typing it")
    }

    private func draws(_ from: CGPoint, _ to: CGPoint) {
        if began == nil { began = day(at: from) }
        if began != nil, let day = day(at: to) { now = day }
    }

    private func drew() {
        defer { (began, now) = (nil, nil) }
        if let range { press(range) }
    }

    private func press(_ days: ClosedRange<Int>) {
        let from = days.lowerBound, to = days.upperBound
        // The day that is on show, pressed again, goes back to all of them.
        if from == to, year.from == from, year.to == from + 1 { write("") } else { write(from == to ? Days.typed(from, of: year.year) : "\(Days.typed(from, of: year.year)) to \(Days.typed(to, of: year.year))") }
    }
}

private struct NameKey: View {
    let words: String, help: String
    let press: () -> Void
    @State private var hovered = false
    var body: some View {
        Button(action: press) { Text(words).underline(hovered).type(.display, 24, line: 24).foregroundStyle(Color(0xf6f6f4)).padding(EdgeInsets(top: 2, leading: 4, bottom: 2, trailing: 4)).contentShape(.rect) }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand().help(help)
    }
}

private struct MonthKey: View {
    let words: String
    let can: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Button(action: press) { Text(words).type(.mono, 11, line: 14).foregroundStyle(hovered && can ? .white : palette.inkMuted).padding(EdgeInsets(top: 0, leading: 1, bottom: 4, trailing: 0)).contentShape(.rect) }
            .buttonStyle(Plain()).disabled(!can).opacity(can ? 1 : 0.45).onHover { hovered = $0 }.hand(can)
    }
}
