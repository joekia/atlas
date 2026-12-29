import SwiftUI

/// The Settings, in the place of the library's page: the changelog on top, then every setting built the same way. The Log and
/// the Roadmap are tabs beside them (`app/ui/settings.js`, `app/ui/settings.css`).
struct SettingsView: View {
    let app: AppModel
    @Environment(\.window) private var window

    var body: some View {
        @Bindable var settings = app.settings
        // The Log fills the window, and scrolls by itself. The head stays the same one for all tabs, so that who types in its
        // field can go on typing when that leads to another tab.
        let fills = settings.tab == .log && window.width > 900
        ScrollView {
            VStack(alignment: .leading, spacing: 28) {
                SettingsHead(app: app)
                switch settings.tab {
                case .log: LogPart(app: app).frame(height: fills ? nil : 400)
                case .roadmap: RoadmapView(app: app)
                default: SettingsList(app: app)
                }
                if window.width <= 900, !window.isSmall, app.sideIsOpen { SidePlace(app: app, isUnder: true).padding(.top, -12) }
            }
            .padding(.bottom, 16)
            .containerRelativeFrame(fills ? .vertical : [], alignment: .top)
            .frame(maxWidth: .infinity, alignment: .topLeading)
            .coordinateSpace(.named("settings"))
        }
        .scrollPosition($settings.scroll)
        .scrollDisabled(fills)
        .scrollDismissesKeyboard(.interactively)
        .onScrollGeometryChange(for: [Double].self) { [$0.contentOffset.y, $0.contentSize.height, $0.containerSize.height] } action: { _, now in
            settings.scrolled = now[0]
            settings.room = (now[1], now[2])
            app.markSettings()
        }
        .contentMargins(.trailing, 16, for: .scrollContent)
        .padding(.trailing, -16)
        .onChange(of: app.scrolls) { if let to = app.scrolls, !fills { scroll(to, settings) } }
    }

    private func scroll(_ to: AppModel.Scroll, _ settings: SettingsModel) {
        switch to.by {
        case .lines(let far): settings.scroll.scrollTo(y: max(0, settings.scrolled + far))
        case .pages(let many): settings.scroll.scrollTo(y: max(0, settings.scrolled + many * 0.9 * to.high))
        case .top: settings.scroll.scrollTo(edge: .top)
        case .bottom: settings.scroll.scrollTo(edge: .bottom)
        }
    }
}

/// The three tabs, and the field that finds a setting.
private struct SettingsHead: View {
    let app: AppModel
    @State private var wide = 800.0
    @FocusState private var types: Bool
    @Environment(\.window) private var window
    @Environment(\.palette) private var palette

    var body: some View {
        let settings = app.settings
        Group {
            if window.isSmall {
                VStack(alignment: .leading, spacing: 16) {
                    field
                    HStack(spacing: 24) { names }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                HStack(alignment: .bottom, spacing: 32) {
                    names
                    Spacer(minLength: 0)
                    field
                }
            }
        }
        .background(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
        .onGeometryChange(for: CGFloat.self, of: \.size.width) { wide = $0 }
        .onChange(of: types) { settings.types = types }
        .zIndex(2)
    }

    private var names: some View { ForEach(SettingsModel.Tab.allCases, id: \.self) { tab in PageTab(words: tab.rawValue, on: app.settings.tab == tab) { app.settings.turn(to: tab) } } }

    private var field: some View {
        let settings = app.settings
        return TextField("", text: Binding { settings.typed } set: { settings.type($0) }, prompt: Text("Find a setting").foregroundStyle(palette.inkFaint))
            .textFieldStyle(.plain).autocorrectionDisabled()
            .font(Face.sans.font(14)).foregroundStyle(palette.ink)
            .focused($types)
            .padding(.leading, 12)
            .padding(.trailing, 30)
            .frame(height: 33)
            .overlay(alignment: .trailing) {
                if !settings.typed.isEmpty {
                    Button { settings.type("") } label: { Image(systemName: "xmark.circle.fill").font(.system(size: 12)).foregroundStyle(palette.inkFaint).frame(width: 30, height: 33).contentShape(.rect) }
                        .buttonStyle(Plain()).hand().help("Clear").accessibilityLabel("Clear")
                }
            }
            .overlay(alignment: .bottom) { Rectangle().fill(types ? palette.ink : Color(0xffffff, 0x33 / 255.0)).frame(height: 1).offset(y: 1) }
            .frame(width: window.isSmall ? nil : clamp(140, 0.28 * wide, 240))
            .padding(.bottom, window.isSmall ? 0 : 9)
            .accessibilityLabel("Find a setting")
    }
}

/// One of the names along the top of a page.
struct PageTab: View {
    let words: String
    var size = 30.0
    let on: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            Text(words).type(.display, size, line: size).textCase(.uppercase).foregroundStyle(on || hovered ? Color(0xf6f6f4) : palette.inkMuted)
                .fixedSize()
                .padding(.bottom, 12)
                .overlay(alignment: .bottom) { if on { Rectangle().fill(Color(0xf6f6f4)).frame(height: 2) } }
                .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

// MARK: The list

private struct SettingsList: View {
    let app: AppModel
    @State private var wide = 1080.0
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let settings = app.settings, wanted = settings.wanted, all = app.allSettings
        let parts = all.compactMap { part in
            let rows = part.rows.filter { $0.fits(wanted, in: part.name) }
            return rows.isEmpty ? nil : SettingsPart(name: part.name, note: part.note, rows: rows)
        }
        VStack(alignment: .leading, spacing: 32) {
            // Only settings are found here, so the changelog steps aside.
            if wanted.isEmpty { Drops(app: app, wide: wide) }
            if parts.isEmpty { Text("No setting says that. The field at the top of the window searches your music.").bodyText() }
            HStack(alignment: .top, spacing: 24) {
                if wanted.isEmpty, wide > 720 { index(all.map(\.name)) }
                VStack(alignment: .leading, spacing: 32) {
                    ForEach(parts) { part in
                        VStack(alignment: .leading, spacing: 10) {
                            Text(part.name).type(.display, 26, line: 26).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).accessibilityAddTraits(.isHeader)
                            VStack(spacing: 0) { ForEach(part.rows) { SettingRow(app: app, setting: $0, wanted: wanted, isNarrow: wide <= 560) } }
                            if !part.note.isEmpty { Text(part.note).small().foregroundStyle(palette.inkMuted).frame(maxWidth: .infinity, alignment: .leading).padding(.top, 13).overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) } }
                        }
                        .onGeometryChange(for: CGFloat.self) { $0.frame(in: .named("settings")).minY } action: {
                            settings.tops[part.name] = $0
                            app.markSettings()
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .frame(maxWidth: 1080, alignment: .leading)
        .onGeometryChange(for: CGFloat.self, of: \.size.width) { wide = $0 }
        .onChange(of: settings.typed) { settings.scroll.scrollTo(edge: .top) }
    }

    /// The parts, at the left. It stays while the settings go by.
    private func index(_ names: [String]) -> some View {
        let high = 34.0 * Double(names.count)
        return VStack(alignment: .leading, spacing: 0) {
            ForEach(names, id: \.self) { name in
                Jump(words: name, on: app.settings.marked == name) {
                    let to = (app.settings.tops[name] ?? 0) - 16
                    withAnimation(calm ? nil : .smooth(duration: 0.4)) { app.settings.scroll.scrollTo(y: max(0, to)) }
                }
            }
        }
        .frame(width: 150)
        .frame(maxHeight: .infinity, alignment: .top)
        .visualEffect { list, box in list.offset(y: max(0, min(box.size.height - high, 16 - box.frame(in: .scrollView).minY))) }
        .accessibilityElement(children: .contain).accessibilityLabel("Parts of the settings")
    }

    private struct Jump: View {
        let words: String, on: Bool
        let press: () -> Void
        @State private var hovered = false
        @Environment(\.palette) private var palette
        var body: some View {
            Button(action: press) {
                Text(words).type(.sans, 14, line: 20).foregroundStyle(on || hovered ? palette.ink : palette.inkMuted)
                    .padding(.vertical, 7).padding(.leading, 15).frame(maxWidth: .infinity, alignment: .leading)
                    .overlay(alignment: .leading) { Rectangle().fill(on ? palette.ink : palette.line).frame(width: 1) }
                    .contentShape(.rect)
            }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand()
        }
    }
}

extension AppModel {
    /// Marks the part of the settings that is at the top, in the list at the left.
    func markSettings() {
        guard settings.tab == .settings else { return }
        let wanted = settings.wanted
        settings.mark(allSettings.filter { part in part.rows.contains { $0.fits(wanted, in: part.name) } }.map(\.name))
    }
}

private struct SettingRow: View {
    let app: AppModel
    let setting: Setting
    let wanted: [String]
    let isNarrow: Bool
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let off = setting.off()
        Group {
            switch setting.kind {
            case .on(let now, let set):
                // All of the row is the switch.
                Button { set(!now()) } label: { HStack(spacing: 24) { words; SwitchSign(on: now(), hovered: hovered) }.contentShape(.rect) }
                    .buttonStyle(Plain()).hand().onHover { hovered = $0 }
                    .accessibilityRepresentation { Toggle(setting.name, isOn: Binding(get: now, set: set)).accessibilityHint(setting.what()) }
            case .some(let all, let has, let set):
                VStack(alignment: .leading, spacing: 6) {
                    words
                    Wrap(gap: 6) { ForEach(all, id: \.value) { one in ChoiceKey(words: one.words, on: has(one.value), isApart: true) { set(one.value, !has(one.value)) } } }
                }
            case .press(let name, let press): HStack(alignment: setting.under == nil ? .center : .top, spacing: 24) { words; BracketKey(words: name, press: press) }
            default:
                if isNarrow { VStack(alignment: .leading, spacing: 6) { words; keys } } else { HStack(spacing: 24) { words; keys } }
            }
        }
        .disabled(off)
        .opacity(off ? 0.45 : 1)
        .padding(.vertical, 13)
        .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
        .padding(.top, 1)
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 1) {
            lit(setting.name).type(.sans, 15, line: 21).foregroundStyle(palette.ink)
            // 60 of the letter 0, at this size.
            lit(setting.what()).small().foregroundStyle(setting.wrong() ? palette.signal : palette.inkMuted).frame(maxWidth: 432, alignment: .leading).fixedSize(horizontal: false, vertical: true)
            setting.under?()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// With what is searched for lit up in it.
    private func lit(_ words: String) -> Text {
        guard !wanted.isEmpty else { return Text(words) }
        var all = AttributedString(words)
        for one in wanted {
            var from = all.startIndex
            while let found = all[from...].range(of: one, options: .caseInsensitive) {
                all[found].backgroundColor = palette.ink
                all[found].foregroundColor = palette.inkInverse
                from = found.upperBound
            }
        }
        return Text(all)
    }

    @ViewBuilder private var keys: some View {
        switch setting.kind {
        case .slide(let now, let set, let says): SettingSlide(name: setting.name, now: now(), set: set, says: says)
        case .among(let all, let now, let set):
            HStack(spacing: 0) {
                ForEach(all, id: \.value) { one in
                    if one.value != all.first?.value { Rectangle().fill(Color(0xffffff, 0x26 / 255.0)).frame(width: 1) }
                    ChoiceKey(words: one.words, on: now() == one.value) { set(one.value) }
                }
            }
            .fixedSize()
            .padding(1)
            .edged(.key, Color(0xffffff, 0x40 / 255.0))
        case .from(let all, let now, let set): SettingList(name: setting.name, all: all(), now: now(), press: set)
        default: EmptyView()
        }
    }
}

/// The square switch. In the new look it is round.
struct SwitchSign: View {
    let on: Bool
    var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm
    var body: some View {
        let round = Refresh.corner(0) > 0 ? 10.0 : 0
        RoundedRectangle(cornerRadius: round).fill(on ? palette.ink : .clear)
            .overlay { RoundedRectangle(cornerRadius: round).strokeBorder(on || hovered ? palette.ink : Color(0xffffff, 0x80 / 255.0)) }
            .overlay(alignment: .leading) { RoundedRectangle(cornerRadius: round).fill(on ? Color(0x0a0a0a) : Color(0xa3a8b1)).frame(width: 12, height: 12).offset(x: on ? 22 : 4) }
            .frame(width: 38, height: 20)
            .animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.16), value: on)
    }
}

/// One of the words to choose from.
private struct ChoiceKey: View {
    let words: String, on: Bool
    var isApart = false
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Button(action: press) {
            Text(words).type(.sans, 13, line: 18).lineLimit(1).foregroundStyle(on ? palette.inkInverse : hovered ? palette.ink : palette.inkMuted)
                .padding(.vertical, 6).padding(.horizontal, 12).padding(isApart ? 1 : 0)
                .background(on ? palette.ink : .clear)
                .overlay { if isApart { Rectangle().strokeBorder(on ? palette.ink : Color(0xffffff, 0x33 / 255.0)) } }
                .contentShape(.rect)
        }
        .buttonStyle(Plain()).fixedSize().onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// The number follows the hand; what it steers hears of it on letting go.
private struct SettingSlide: View {
    let name: String, now: Double
    let set: (Double) -> Void, says: (Double) -> String
    @State private var held: Double?
    @Environment(\.palette) private var palette
    var body: some View {
        let at = held ?? now
        HStack(spacing: 12) {
            Text(says(at)).data().foregroundStyle(palette.inkMuted).frame(minWidth: 90, alignment: .trailing)
            Slider(value: Binding { at } set: { held = ($0 / 5).rounded() * 5 }, in: 0...100) { holds in
                if !holds, let held {
                    set(held)
                    Task { self.held = nil }
                }
            }
            .controlSize(.small).tint(palette.ink).frame(width: 180, height: 16)
            .accessibilityLabel(name).accessibilityValue(says(at))
        }
        .fixedSize()
    }
}

private struct SettingList: View {
    let name: String
    let all: [Setting.Choice]
    let now: String
    let press: (String) -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Menu {
            Picker(name, selection: Binding { now } set: { if $0 != now { press($0) } }) { ForEach(all, id: \.value) { Text($0.words).tag($0.value) } }.pickerStyle(.inline).labelsHidden()
        } label: {
            // As wide as the longest of them.
            ZStack(alignment: .leading) { ForEach(all, id: \.value) { one in Text(one.words).opacity(one.value == now ? 1 : 0) } }
                .type(.sans, 13, line: 18).lineLimit(1).foregroundStyle(palette.ink)
                .padding(.leading, 13).padding(.trailing, 31)
                .frame(height: 32)
                .overlay(alignment: .trailing) {
                    Path { $0.addLines([.init(x: 1.5, y: 5), .init(x: 5, y: 1.5), .init(x: 8.5, y: 5)]); $0.addLines([.init(x: 1.5, y: 9), .init(x: 5, y: 12.5), .init(x: 8.5, y: 9)]) }
                        .stroke(palette.ink).frame(width: 10, height: 14).padding(.trailing, 11)
                }
                .edged(.key, hovered ? palette.ink : Color(0xffffff, 0x40 / 255.0))
                .frame(maxWidth: 260, alignment: .trailing)
                .contentShape(.rect)
        }
        .menuStyle(.button).menuIndicator(.hidden).buttonStyle(Plain())
        .fixedSize()
        .onHover { hovered = $0 }.hand()
        .accessibilityLabel(name)
    }
}

// MARK: The changelog

/// The newest update in one line. Pressed, it opens to what is in it, and the ones before.
private struct Drops: View {
    let app: AppModel
    let wide: Double
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    /// How many of the earlier ones are there before the key for all of them is pressed.
    static let first = 4

    var body: some View {
        let settings = app.settings, isNarrow = wide <= 720, side = isNarrow ? 16.0 : 24.0
        if let now = Change.shown.first {
            VStack(alignment: .leading, spacing: 0) {
                Group {
                    if isNarrow {
                        VStack(alignment: .leading, spacing: 0) {
                            line(now, gap: 16).padding(.horizontal, 16).padding(.vertical, 12)
                            stands.padding(.horizontal, 16).padding(.vertical, 8).frame(maxWidth: .infinity, alignment: .leading).overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
                        }
                    } else {
                        HStack(spacing: 16) {
                            line(now, gap: 24).padding(.leading, 24).padding(.vertical, 16)
                            stands.multilineTextAlignment(.trailing).padding(.vertical, 12).frame(width: 210, alignment: .trailing)
                        }
                        .padding(.trailing, 24)
                    }
                }
                .padding(1)
                .background(palette.surface1)
                .edged(.key, palette.lineStrong)
                if settings.dropsAreOpen {
                    VStack(alignment: .leading, spacing: 0) {
                        VStack(alignment: .leading, spacing: 12) {
                            DropLines(app: app, drop: now)
                            Text(now.day(made: app.updates.made, written: Start.written.map { Date(timeIntervalSince1970: Double($0) / 1000) }) + (Start.commit.map { " · built from \($0.prefix(7))" } ?? "")).data().foregroundStyle(palette.inkMuted)
                            if app.updates.canCheck { BracketKey(words: "Check now") { Task { await app.updates.check() } } }
                        }
                        .padding(.horizontal, side + 1).padding(.top, isNarrow ? 12 : 16).padding(.bottom, isNarrow ? 13 : 17)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(palette.surface1)
                        .overlay { Frame().stroke(palette.lineStrong, lineWidth: 1) }
                        let before = Change.shown.dropFirst(), rows = settings.showsAllDrops ? before : before.prefix(Self.first)
                        VStack(spacing: 0) {
                            ForEach(rows) { drop in
                                if !drop.isMacs, drop.id == Change.all.first?.id, now.isMacs {
                                    Text("Before the Mac's app updated itself").label().foregroundStyle(palette.inkFaint).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, side).padding(.top, 16).padding(.bottom, 6)
                                }
                                if drop.id != rows.first?.id { Rectangle().fill(palette.line).frame(height: 1) }
                                DropBefore(app: app, drop: drop, isNarrow: isNarrow)
                            }
                        }
                        .padding(.bottom, 1).padding(.horizontal, 1)
                        .overlay { Frame().stroke(palette.line, lineWidth: 1) }
                        if before.count > Self.first, !settings.showsAllDrops { BracketKey(words: "All \(Change.shown.count) updates") { settings.showsAllDrops = true }.padding(.top, 12) }
                    }
                    .transition(.asymmetric(insertion: .opacity.animation(calm ? nil : .easeOut(duration: 0.32)), removal: .identity))
                }
            }
        }
    }

    private func line(_ now: Change, gap: Double) -> some View {
        let open = app.settings.dropsAreOpen
        return Button { app.settings.openDrops(!open) } label: {
            HStack(spacing: gap) {
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    if wide > 720 { Text(now.isMacs ? "Mac update" : "Update").label().foregroundStyle(palette.inkFaint) }
                    Text("\(now.update)").type(.display, 40, line: 34.4).foregroundStyle(Color(0xf6f6f4))
                    if wide > 720 { Text("Version \(now.version)").data().foregroundStyle(palette.inkMuted) }
                }
                .fixedSize()
                Balanced { Text(now.name).type(.display, 22, line: 23.1).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).multilineTextAlignment(.leading) }.frame(maxWidth: .infinity, alignment: .leading)
                Path { $0.addLines([.init(x: 0, y: 0), .init(x: 5.5, y: 5.5), .init(x: 11, y: 0)]) }.stroke(hovered ? palette.ink : palette.inkMuted, lineWidth: 1.5).frame(width: 11, height: 5.5)
                    .rotationEffect(.degrees(open ? 180 : 0)).frame(width: 12)
            }
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().help(open ? "" : "What changed, and the updates before")
        .accessibilityValue(open ? "open" : "shut")
    }

    /// How updates stand, and the key that puts a new one in place.
    private var stands: some View {
        let updates = app.updates
        return VStack(alignment: wide > 720 ? .trailing : .leading, spacing: 8) {
            Text(updates.words(Self.app)).small().foregroundStyle(updates.isWrong ? palette.signal : palette.inkMuted)
            if updates.isReady { BracketKey(words: "Restart now") { updates.restart() } }
            if let last = updates.stand.last_time { Text(last).small().foregroundStyle(palette.signal) }
        }
    }

    private static var app: String { Start.name == Start.canary ? "ATLAS Canary" : "ATLAS" }

    /// The line at the left, at the foot and at the right: the one on top is the box's above it.
    private struct Frame: Shape {
        func path(in room: CGRect) -> Path {
            let room = room.insetBy(dx: 0.5, dy: 0.5)
            return Path { $0.addLines([.init(x: room.minX, y: room.minY - 0.5), .init(x: room.minX, y: room.maxY), .init(x: room.maxX, y: room.maxY), .init(x: room.maxX, y: room.minY - 0.5)]) }
        }
    }
}

/// What is in an update, and the key to its own screen when it has one.
private struct DropLines: View {
    let app: AppModel
    let drop: Change
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach([("New", drop.new), ("Better", drop.better)].filter { !$0.1.isEmpty }, id: \.0) { name, lines in
                Text(name).label().foregroundStyle(palette.inkFaint)
                VStack(alignment: .leading, spacing: 5) {
                    ForEach(lines, id: \.self) { line in
                        Text(line).type(.sans, 14, line: 21).foregroundStyle(palette.ink).fixedSize(horizontal: false, vertical: true)
                            .padding(.leading, 16).overlay(alignment: .topLeading) { Rectangle().fill(palette.inkMuted).frame(width: 7, height: 1).offset(y: 10) }
                            // 62 of the letter 0, at this size.
                            .frame(maxWidth: 537, alignment: .leading)
                    }
                }
                .padding(.bottom, 12)
            }
            if let release = drop.release, app.news.has(release) { BracketKey(words: "See it") { app.news.open(release: release) } }
        }
    }
}

private struct DropBefore: View {
    let app: AppModel
    let drop: Change
    let isNarrow: Bool
    @State private var isOpen = false
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        let side = isNarrow ? 16.0 : 24.0
        VStack(alignment: .leading, spacing: 0) {
            Button { isOpen.toggle() } label: {
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    Text("\(drop.update)").data().foregroundStyle(isOpen || hovered ? palette.ink : palette.inkMuted).frame(width: isNarrow ? 30 : 34, alignment: .leading)
                    Text(drop.name).bodyText().foregroundStyle(palette.ink).multilineTextAlignment(.leading).frame(maxWidth: .infinity, alignment: .leading)
                    if !isNarrow { Text(drop.version).data().foregroundStyle(palette.inkMuted).frame(width: 52, alignment: .leading) }
                    Text(drop.day).data().foregroundStyle(palette.inkMuted).lineLimit(1).fixedSize().frame(width: isNarrow ? 90 : 96, alignment: .trailing)
                }
                .padding(.vertical, 11).padding(.horizontal, side)
                .background(hovered ? Color(0xffffff, 0x08 / 255.0) : .clear)
                .contentShape(.rect)
            }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityValue(isOpen ? "open" : "shut")
            if isOpen { DropLines(app: app, drop: drop).padding(EdgeInsets(top: 2, leading: isNarrow ? 58 : 70, bottom: 12, trailing: side)) }
        }
    }
}

// MARK: The log

private struct LogPart: View {
    let app: AppModel
    @State private var says = "Copy it all"
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                Text("What ATLAS did since it was opened, the newest at the end. When something goes wrong, the reason is in here.").small().foregroundStyle(palette.inkMuted).frame(maxWidth: .infinity, alignment: .leading)
                BracketKey(words: says) {
                    app.copies(app.record.words + "\n")
                    says = "Copied"
                    Task {
                        try? await Task.sleep(for: .seconds(2))
                        says = "Copy it all"
                    }
                }
            }
            ScrollView {
                Text(app.record.words).data().foregroundStyle(palette.inkMuted).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.vertical, 9).padding(.horizontal, 13)
            }
            .defaultScrollAnchor(.bottom)
            .defaultScrollAnchor(.top, for: .alignment)
            .frame(minHeight: 200, maxHeight: .infinity)
            .background(palette.surface1)
            .edged(.card, palette.line)
        }
    }
}
