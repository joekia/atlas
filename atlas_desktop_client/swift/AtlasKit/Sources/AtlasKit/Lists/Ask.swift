import SwiftUI

/// The box that asks something: a name, a yes, a folder, or which playlist. One at a time, and everything else waits.
@MainActor @Observable
final class Asks {
    enum Question {
        case name(title: String, value: String, words: String)
        /// Something nobody is to read over a shoulder.
        /// `empty` says what it does with nothing in it. Without that it can't be left empty.
        case secret(title: String, words: String, empty: String?)
        /// `warning` is what it is called when something is lost by it. Then the box is red.
        case sure(String, words: String, warning: String?)
        case folder(title: String, [Folder])
        case songs(Int, [ListCard])
        /// A new version of ATLAS is ready: its name, which one it is, and which one this is.
        case update(String, new: String, here: String, words: String, can: Bool)
        /// One of two, with a word on what it is about.
        case either(String, String, String)
    }
    enum Answer: Equatable { case name(String), yes, folder(String?), list(id: String, name: String), make(String), first, second }

    private(set) var now: Question?
    /// Goes up with each question, so that a box never opens with what was typed in the one before.
    private(set) var turn = 0
    @ObservationIgnored private var waits: CheckedContinuation<Answer?, Never>?

    /// None when the box was put away.
    func ask(_ question: Question) async -> Answer? {
        answer(nil)
        (now, turn) = (question, turn + 1)
        return await withCheckedContinuation { waits = $0 }
    }

    func answer(_ answer: Answer?) {
        let waited = waits
        (waits, now) = (nil, nil)
        waited?.resume(returning: answer)
    }

    func name(_ title: String, _ value: String = "", words: String) async -> String? {
        if case .name(let name)? = await ask(.name(title: title, value: value, words: words)) { name } else { nil }
    }

    func secret(_ title: String, words: String, empty: String? = nil) async -> String? {
        if case .name(let secret)? = await ask(.secret(title: title, words: words, empty: empty)) { secret } else { nil }
    }

    func sure(_ question: String, words: String, warning: String? = nil) async -> Bool { await ask(.sure(question, words: words, warning: warning)) == .yes }

    /// The playlists whose name has these words in it.
    nonisolated static func found(_ lists: [ListCard], _ words: String) -> [ListCard] {
        let wanted = words.trimmingCharacters(in: .whitespaces).lowercased()
        return wanted.isEmpty ? lists : lists.filter { $0.name.lowercased().contains(wanted) }
    }

    /// What Enter takes: the only one found, or the one with just that name.
    nonisolated static func one(_ lists: [ListCard], _ words: String) -> ListCard? {
        let wanted = words.trimmingCharacters(in: .whitespaces).lowercased()
        guard !wanted.isEmpty else { return nil }
        let found = found(lists, words)
        return found.count == 1 ? found[0] : found.first { $0.name.lowercased() == wanted }
    }
}

/// Lies over the whole window. A press outside the box puts it away.
struct AskView: View {
    let app: AppModel
    @Environment(\.keyboard) private var keyboard
    @Environment(\.edges) private var edges
    @Environment(\.accessibilityReduceMotion) private var calm
    /// The box of an update is held down.
    @GestureState private var isPressed = false

    var body: some View {
        let asks = app.library.asks
        if let question = asks.now {
            ZStack {
                Color(0x050505, 0.62).contentShape(.rect).onTapGesture { asks.answer(nil) }.accessibilityHidden(true)
                Asked(app: app, question: question)
                    .id(asks.turn)
                    .frame(maxWidth: 386)
                    .padding(17)
                    .background { if case .update = question { UpdateGround().scaleEffect(isPressed && !calm ? 1.08 : 1).animation(calm ? nil : Refresh.press, value: isPressed) } else { Palette().surface1 } }
                    .clipped()
                    .edged(.box, isRed(question) ? Palette().signal : Palette().lineStrong)
                    .contentShape(.rect)
                    // In the new look its strokes come nearer under a press. The words and the keys stay where they are.
                    .gesture(DragGesture(minimumDistance: 0).updating($isPressed) { _, now, _ in now = true }, isEnabled: Refresh.isOn && isUpdate(question))
                    .padding(24)
                    .padding(.top, edges.top).padding(.bottom, keyboard)
                    .accessibilityElement(children: .contain)
                    .accessibilityAddTraits(.isModal)
            }
            .environment(\.palette, Palette())
        }
    }

    private func isUpdate(_ question: Asks.Question) -> Bool { if case .update = question { true } else { false } }
    private func isRed(_ question: Asks.Question) -> Bool { if case .sure(_, _, _?) = question { true } else { false } }
}

/// The flow, darker where words stand on it.
private struct UpdateGround: View {
    var body: some View {
        ZStack {
            Color.black
            Strokes()
            LinearGradient(stops: [.init(color: .black.opacity(0), location: 0), .init(color: .black.opacity(0), location: 0.4), .init(color: .black.opacity(0.7), location: 0.56), .init(color: .black.opacity(0.7), location: 1)], startPoint: .top, endPoint: .bottom)
        }
    }
}

private struct Asked: View {
    let app: AppModel
    let question: Asks.Question
    @State private var typed = ""
    @FocusState private var types: Bool
    @Environment(\.palette) private var palette
    private var asks: Asks { app.library.asks }

    var body: some View {
        switch question {
        case .name(let title, let value, let words):
            VStack(alignment: .leading, spacing: 12) {
                label(title)
                field(title) { named() }
                HStack(spacing: 8) { BracketKey(words: words) { named() }; cancel }
            }
            .onAppear { (typed, types) = (value, true) }
        case .secret(let title, let words, let empty):
            let enter = { if empty != nil { asks.answer(.name(typed)) } else { named() } }
            VStack(alignment: .leading, spacing: 12) {
                label(title)
                Field(text: $typed, isSecret: true).focused($types).onSubmit(enter).accessibilityLabel(title)
                if let empty { Text(empty).small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true) }
                HStack(spacing: 8) { BracketKey(words: words) { enter() }; cancel }
            }
            .onAppear { types = true }
        case .sure(let words, let yes, let warning):
            VStack(alignment: .leading, spacing: warning == nil ? 12 : 16) {
                if let warning {
                    HStack(spacing: 10) { SignView(name: "warning", size: 18); Text(warning).label() }.foregroundStyle(palette.signal)
                }
                Text(words).bodyText().fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 8) { BracketKey(words: yes, isRed: warning != nil) { asks.answer(.yes) }; cancel }
            }
        case .update(let name, let new, let here, let words, let can):
            VStack(spacing: 0) {
                #if os(macOS)
                // The icon the app has: Canary's is orange.
                Image(nsImage: NSApplication.shared.applicationIconImage).resizable().interpolation(.high).frame(width: 88, height: 88).accessibilityHidden(true)
                #else
                if let icon = UIImage(named: "AppIcon60x60") { Image(uiImage: icon).resizable().interpolation(.high).frame(width: 88, height: 88).clipShape(.rect(cornerRadius: 20)).accessibilityHidden(true) }
                #endif
                Text(name).type(.display, 28, line: 28, tracking: 0.03).textCase(.uppercase).padding(.top, 14).accessibilityAddTraits(.isHeader)
                VStack(spacing: 0) {
                    version("New version", new, palette.ink)
                    version("Current version", here, palette.inkMuted)
                }
                .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1) }
                .padding(.top, 30)
                Text(words).fixedSize(horizontal: false, vertical: true).small().foregroundStyle(palette.inkMuted).frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 14)
                HStack(spacing: 8) {
                    if can { BracketKey(words: "Update", isLarge: true) { asks.answer(.yes) } }
                    BracketKey(words: can ? "Later" : "Close", isLarge: true) { asks.answer(nil) }
                    Spacer(minLength: 0)
                }
            }
            .padding(.top, 34)
        case .either(let words, let first, let second):
            VStack(alignment: .leading, spacing: 12) {
                Text(words).bodyText().fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
                let keys = Group { BracketKey(words: first) { asks.answer(.first) }; BracketKey(words: second) { asks.answer(.second) } }
                // Under one another where they don't fit side by side, as on an iPhone.
                ViewThatFits(in: .horizontal) { HStack(spacing: 8) { keys }; VStack(alignment: .leading, spacing: 8) { keys } }
            }
        case .folder(let title, let folders):
            VStack(alignment: .leading, spacing: 12) {
                label(title)
                Rows(many: folders.count + 1) {
                    AskRow(words: "Not in a folder") { asks.answer(.folder(nil)) }
                    ForEach(folders) { folder in AskRow(words: folder.name, deep: folder.depth) { asks.answer(.folder(folder.id)) } }
                }
                cancel
            }
        case .songs(let many, let lists):
            let found = Asks.found(lists, typed), new = typed.trimmingCharacters(in: .whitespaces)
            VStack(alignment: .leading, spacing: 12) {
                label("Add \(plural(many, "song", "songs")) to")
                field("Find one, or name a new one", hint: true) { if let one = Asks.one(lists, typed) { asks.answer(.list(id: one.id, name: one.name)) } }
                Rows(many: found.count, each: 57, most: 400) { ForEach(found) { list in AskRow(words: name(list.name), count: list.songs, sleeve: Sleeve(app: app, cover: list.cover, turn: list.turn)) { asks.answer(.list(id: list.id, name: list.name)) } } }
                HStack(spacing: 8) {
                    BracketKey(words: new.isEmpty ? "New playlist" : "New: \(new)", can: !new.isEmpty, shrinks: true) { asks.answer(.make(typed)) }
                    cancel
                }
            }
            .onAppear { types = true }
        }
    }

    private func version(_ words: String, _ which: String, _ ink: Color) -> some View {
        HStack { Text(words).label().foregroundStyle(palette.inkFaint); Spacer(minLength: 12); Text(which).data().foregroundStyle(ink) }
            .frame(height: 36)
            .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
            .accessibilityElement(children: .combine)
    }
    private var cancel: some View { BracketKey(words: "Cancel") { asks.answer(nil) } }
    private func label(_ words: String) -> some View { Text(words).label().foregroundStyle(palette.inkFaint).frame(maxWidth: .infinity, alignment: .leading).accessibilityAddTraits(.isHeader) }
    private func named() { if !typed.trimmingCharacters(in: .whitespaces).isEmpty { asks.answer(.name(typed)) } }

    private func field(_ words: String, hint: Bool = false, _ enter: @escaping () -> Void) -> some View {
        TextField("", text: Binding { typed } set: { typed = String($0.prefix(200)) }, prompt: hint ? Text(words).foregroundStyle(palette.inkFaint) : nil)
            .textFieldStyle(.plain)
            .autocorrectionDisabled()
            .font(Face.mono.font(12))
            .foregroundStyle(palette.ink)
            .focused($types)
            .onSubmit(enter)
            .padding(.horizontal, 13)
            .frame(height: 34)
            .edged(.key, palette.lineStrong)
            .overlay { if types { RoundedRectangle(cornerRadius: Refresh.corner(0)).inset(by: -2.5).stroke(palette.ink) } }
            .accessibilityLabel(words)
    }
}

/// Up to 320 high, and then they scroll.
private struct Rows<All: View>: View {
    let many: Int
    var each = 37.0, most = 320.0
    @ViewBuilder let all: All
    var body: some View {
        ScrollView { LazyVStack(spacing: 0) { all } }
            .scrollBounceBehavior(.basedOnSize)
            .fadesOut()
            .frame(maxHeight: min(most, Double(many) * each))
            .overlay(alignment: .top) { Rectangle().fill(Palette().line).frame(height: 1).offset(y: -1) }
            .padding(.top, 1)
    }
}

private struct AskRow: View {
    let words: String
    var count: Int?
    var deep: Int?
    /// Its cover in front of it. The row is higher then.
    var sleeve: Sleeve?
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            HStack(alignment: sleeve == nil ? .top : .center, spacing: 12) {
                if let sleeve { sleeve.background(palette.surface2).cutAsPicture().frame(width: 40, height: 40).accessibilityHidden(true) }
                Text(words).bodyText().lineLimit(1)
                Spacer(minLength: 0)
                if let count { Text("\(count)").data().foregroundStyle(palette.inkFaint) }
            }
            .padding(sleeve == nil ? EdgeInsets(top: 8, leading: deep.map { $0 > 0 ? 8 + 16 * Double(min($0, 5)) : 8 } ?? 8, bottom: 8, trailing: 8) : EdgeInsets(top: 8, leading: 8, bottom: 8, trailing: 8))
            .background(hovered ? palette.surface2 : .clear, in: .rect(cornerRadius: Refresh.corner(0), style: .continuous))
            .overlay(alignment: .bottom) { Rectangle().fill(palette.line).frame(height: 1).offset(y: 1) }
            .padding(.bottom, 1)
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
    }
}
