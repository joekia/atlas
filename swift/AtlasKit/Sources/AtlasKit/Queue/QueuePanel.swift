import SwiftUI

/// The queue, in the side place: the song that plays on a card of its own, then what comes after it, under the name of where
/// it comes from. A song is pulled to another place, or taken out. At the foot is how long is left, and the sleep timer.
struct QueuePanel: View {
    let app: AppModel
    /// The list is never higher than this. None: it fills the place.
    var most: Double?
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let queue = app.queue, lineup = queue.lineup, isEmpty = lineup.songs.isEmpty, before = lineup.at ?? 0, gap = Refresh.now(10.0, 8.0)
        VStack(alignment: .leading, spacing: 0) {
            head.padding(.bottom, gap)
            if queue.fitIsOpen { FitPart(queue: queue).padding(.bottom, gap).transition(Self.unfolds) }
            if isEmpty {
                Text(app.session?.offline == true && !app.library.line.up ? "No saved queue for this account." : "Nothing is lined up. Press a song in an album or in a search.").bodyText().padding(.bottom, gap)
            }
            if let song = lineup.current {
                VStack(alignment: .leading, spacing: Refresh.now(6, 4)) {
                    HStack(spacing: 12) {
                        Text("Now playing").label().foregroundStyle(palette.inkFaint)
                        Spacer(minLength: 0)
                        if before > 0 { BeforeKey(many: before, on: queue.beforeOpen) { queue.turnBefore() }.padding(.trailing, Refresh.now(-7, 0)) }
                    }
                    .frame(height: 26)
                    ZStack { NowCard(app: app, song: song).id(lineup.serials.indices.contains(before) ? lineup.serials[before] : -1).transition(.opacity) }
                        .animation(calm ? nil : .easeOut(duration: 0.32), value: lineup.at.map { lineup.serials.indices.contains($0) ? lineup.serials[$0] : -1 })
                    if let mix = app.player.shown.mix { MixLine(mix: mix) }
                }
                // Today's page has an empty line above it.
                .padding(.vertical, gap)
            }
            if queue.regrets, lineup.cleared > 0 {
                HStack(spacing: 12) {
                    Text("\(plural(lineup.cleared, "song", "songs")) cleared.").small().foregroundStyle(palette.inkMuted)
                    Spacer(minLength: 0)
                    BracketKey(words: "Undo") { queue.undoClear() }
                }
                .padding(.bottom, gap)
                .transition(Self.unfolds)
            }
            QueueList(app: app).frame(maxHeight: most.map { min($0, queue.plan.high + 1) } ?? .infinity)
                // It reaches to the edge of the box, in the new look only at the right.
                .padding(EdgeInsets(top: 0, leading: Refresh.now(-16, 0), bottom: 0, trailing: Refresh.now(-16, -12)))
            if !isEmpty { foot.padding(.horizontal, Refresh.now(-16, 0)) }
        }
        .environment(\.keyRound, .card)
        .onAppear {
            queue.calm = calm
            queue.looks()
            queue.askAutoplay()
        }
        .onChange(of: calm) { queue.calm = calm }
    }

    static let unfolds = AnyTransition.opacity.combined(with: .scale(scale: 0.6, anchor: .top))

    private var head: some View {
        let queue = app.queue, songs = queue.lineup.songs, offline = !app.library.line.up
        return HStack(spacing: Refresh.now(6, 4)) {
            Text("Queue").type(.display, Refresh.now(28, 30), line: Refresh.now(28, 30), tracking: Refresh.now(0.012, 0)).textCase(.uppercase).fixedSize()
            Text(songs.isEmpty ? "" : "\(songs.count)").data().foregroundStyle(palette.inkMuted).padding(EdgeInsets(top: 0, leading: 4, bottom: Refresh.now(2, 0), trailing: 0)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: Refresh.now(.bottomLeading, .leading))
            key("endless", queue.autoplay.on ? "Autoplay is on" : "Autoplay is off", on: queue.autoplay.on) { queue.setAutoplay(on: !queue.autoplay.on) }
            key("mix", queue.mixes ? "Songs mix into each other. Bit-perfect up to the mix and after it" : "Mix songs into each other", on: queue.mixes) { queue.turnMix() }
            key("fit", "How closely songs fit", on: queue.fitIsOpen) { queue.turnFit() }
            if !offline { key("listAdd", "Keep as playlist", can: !songs.isEmpty) { app.library.addToPlaylist(songs) } }
            RedKey(sign: "bin", words: "Clear what comes after this song", can: queue.plan.first < songs.count) { queue.clear() }
        }
        .frame(height: 32)
    }

    /// In the top row. One that is on is filled there in the new look.
    @ViewBuilder private func key(_ sign: String, _ words: String, can: Bool = true, on: Bool = false, _ press: @escaping () -> Void) -> some View {
        if Refresh.isOn { BoxKey(sign: sign, words: words, size: CGSize(width: 32, height: 32), on: on, can: can, ink: palette.ink, edge: .clear, hoverGround: palette.line, press: press) } else { ringed(sign, words, can: can, on: on, press) }
    }

    private func ringed(_ sign: String, _ words: String, can: Bool = true, on: Bool, _ press: @escaping () -> Void) -> some View {
        SignKey(sign: sign, words: words, can: can, on: on, size: CGSize(width: 32, height: 32), icon: 14, ring: Color(0xffffff, 0x80 / 255.0), fill: Color(0xffffff, 0x1c / 255.0), rests: palette.ink, press: press)
    }

    private var foot: some View {
        let queue = app.queue, sleeps = queue.lineup.sleep != nil
        return HStack(spacing: Refresh.now(10, 8)) {
            LeftOf(app: app)
            ringed("moon", sleeps ? "The sleep timer is on" : "Sleep timer", on: sleeps) {
                var rows = [PopMenu.Row("songs", "After this song") { queue.sleep(0) }]
                rows += [15, 30, 45, 60].map { minutes in .init("moon", minutes == 60 ? "In an hour" : "In \(minutes) minutes") { queue.sleep(Double(minutes)) } }
                if sleeps { rows.append(.init("out", "Switch it off") { queue.sleep(nil) }) }
                app.menu.open(at: "sleep", for: "the sleep timer", rows)
            }
            .opensMenu(app.menu, "sleep")
        }
        .padding(EdgeInsets(top: 9, leading: Refresh.now(16, 0), bottom: 8, trailing: Refresh.now(12, 0)))
        .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
    }
}

extension AppModel {
    /// What else can be done with a song of the queue: from its key with three dots, or a press with the other button.
    func openSongMenu(_ nth: Int, at key: String, spot: CGPoint? = nil) {
        guard queue.lineup.songs.indices.contains(nth) else { return }
        let song = queue.lineup.songs[nth], first = queue.plan.first
        var rows: [PopMenu.Row] = []
        if nth > first { rows.append(.init("playNext", "Play next") { Task { await self.queue.move(nth, to: first) } }) }
        if library.line.up { rows.append(.init("listAdd", "Add to a playlist") { self.library.addToPlaylist([song]) }) }
        if watch.has(song) {
            let serials = queue.lineup.serials
            rows.append(.init("video", "Watch the video") { Task { await self.watch.open(song, from: serials.indices.contains(nth) ? "queue-\(serials[nth])" : nil) } })
        }
        if let id = song.album_id, !id.isEmpty { rows.append(.init("albums", "Go to the album") { self.go(album: id) }) }
        if let id = song.artist_id, !id.isEmpty { rows.append(.init("artists", "Go to the artist") { self.go(artist: id) }) }
        if library.line.up { rows.append(.init("radio", "Song radio") { self.library.radio(song) }) }
        rows += downloads.rows(song)
        rows.append(.init("out", "Take out of the queue") { self.queue.takeOut(nth) })
        menu.open(at: key, for: "\"\(name(song.title, or: "No title"))\"", rows, spot: spot)
    }
}

/// How closely songs fit each other, in autoplay and in shuffle. The number follows the hand; the engine hears on letting go.
private struct FitPart: View {
    let queue: QueueModel
    @State private var held: Double?
    @Environment(\.palette) private var palette

    var body: some View {
        let strength = held ?? queue.autoplay.strength
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                Text("Fit").label().foregroundStyle(palette.inkFaint)
                Slider(value: Binding { strength } set: { held = ($0 / 5).rounded() * 5 }, in: 0...100) { holds in
                    if !holds, let held {
                        queue.setAutoplay(strength: held)
                        Task { self.held = nil }
                    }
                }
                .controlSize(.small)
                .tint(palette.ink)
                .accessibilityLabel("Fit")
                .accessibilityValue(QueueModel.fit(strength))
                .help("How closely songs follow each other, in autoplay and in shuffle")
                Text("\(Int(strength))").data().foregroundStyle(palette.ink).frame(minWidth: 22, alignment: .trailing)
            }
            .frame(height: 16)
            Text(queue.autoplaySays).small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
        }
        .padding(EdgeInsets(top: 10, leading: 0, bottom: 4, trailing: 0))
        .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
    }
}

/// How it goes over into the next song: an olive dot, as everything that changes the sound has.
private struct MixLine: View {
    let mix: Shown.Mix
    @Environment(\.palette) private var palette
    var body: some View {
        HStack(spacing: 8) {
            Circle().fill(palette.lab).frame(width: 6, height: 6)
            Text(mix.words).data().foregroundStyle(mix.on == true ? palette.lab : palette.inkMuted).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
            Text(mix.tempo ?? "").data().foregroundStyle(palette.ink).fixedSize()
        }
        .padding(EdgeInsets(top: 2, leading: 2, bottom: 0, trailing: 2))
    }
}

/// How many songs were before this one, and a press shows them.
private struct BeforeKey: View {
    let many: Int, on: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: press) {
            HStack(spacing: 6) {
                SignView(name: "before", size: 14)
                Text("\(many)").font(Face.mono.font(12)).frame(height: 12)
            }
            .foregroundStyle(on || hovered ? palette.ink : palette.inkMuted)
            .padding(.horizontal, 8).padding(.vertical, 5)
            .refreshed { $0.background(hovered ? palette.line : .clear) }
            .edged(.card, on || hovered ? Color(0xffffff, 0x36 / 255.0) : .clear)
            .contentShape(.rect)
        }
        .buttonStyle(Plain())
        .onHover { hovered = $0 }
        .hand()
        .help("\(on ? "Hide" : "Show") the \(plural(many, "song", "songs")) before this one")
        .accessibilityLabel("\(on ? "Hide" : "Show") the \(plural(many, "song", "songs")) before this one")
    }
}

/// The song that plays: larger, in the light of its cover, with how far it is.
private struct NowCard: View {
    let app: AppModel
    let song: Song
    @Environment(\.palette) private var palette

    var body: some View {
        let nth = app.queue.lineup.at ?? 0, isHere = app.library.saved.contains(song.id)
        HStack(spacing: 12) {
            Sleeve(app: app, cover: song.cover, of: song.album_id).environment(\.coverRound, .tiny).frame(width: Refresh.now(60, 56), height: Refresh.now(60, 56)).spot(app.watch.spots, "queue-\(app.queue.lineup.serials.indices.contains(nth) ? app.queue.lineup.serials[nth] : 0)")
            VStack(alignment: .leading, spacing: 0) {
                title(song, isHere: isHere, face: .sansSemi, size: Refresh.now(15, 16), line: 21, ink: .white, arrow: Color(0xffffff, 0xd1 / 255.0))
                Text(who(song)).small().foregroundStyle(Color(0xffffff, 0xd1 / 255.0))
            }
            .lineLimit(1)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            .contentShape(.rect)
            .onTapGesture { app.openNow() }
            .hand()
            .help("Now playing and lyrics")
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { app.openNow() }
            DotsKey(sign: "dots", words: "More · \(name(song.title, or: "No title"))", ink: Color(0xffffff, 0xd1 / 255.0)) { app.openSongMenu(nth, at: "card") }.opensMenu(app.menu, "card")
        }
        .padding(Refresh.now(EdgeInsets(top: 11, leading: 11, bottom: 13, trailing: 9), EdgeInsets(top: 9, leading: 9, bottom: 9, trailing: 9)))
        .frame(height: Refresh.now(84, 74))
        .background { CardLight(app: app, cover: song.cover) }
        .overlay(alignment: .bottom) { HowFar(player: app.player, ink: .white).frame(height: 2).refreshed { $0.clipShape(.capsule).padding(.horizontal, 12).padding(.bottom, 1) }.accessibilityHidden(true) }
        .clipped()
        .edged(.field, Color(0xffffff, 0x2e / 255.0))
        .otherPressed(can: app.isOnTop) { at, _ in app.openSongMenu(nth, at: "card", spot: at) }
    }
}

/// How long the queue goes on, and until when. Alone, so that the rest of the panel is not looked at when the time goes on.
private struct LeftOf: View {
    let app: AppModel
    @Environment(\.palette) private var palette
    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { time in
            let says = QueueTime(app.queue.lineup, at: Double(app.player.second), length: app.player.shown.length, now: time.date)
            HStack(spacing: Refresh.now(10, 8)) {
                Text(says.left).data().foregroundStyle(palette.ink).fixedSize()
                Text(says.until).data().foregroundStyle(palette.inkMuted).lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

func who(_ song: Song) -> String { [song.artist, song.album].compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ") }

/// A title, with an arrow behind it when its file is on this computer.
@MainActor private func title(_ song: Song, isHere: Bool, face: Face, size: Double, line: Double, ink: Color, arrow: Color) -> some View {
    (Text(name(song.title, or: "No title")).font(face.font(size)).foregroundStyle(ink) + Text(isHere ? " ↓" : "").font(Face.mono.font(size)).foregroundStyle(arrow)).frame(height: line)
}

/// A small sign at the end of a row, with nothing round it. In the new look it lies on a ground when it is pointed at.
private struct DotsKey: View {
    let sign: String, words: String
    var ink: Color?
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.palette) private var palette
    var body: some View {
        Button(action: press) {
            SignView(name: sign, size: 14).foregroundStyle(hovered ? palette.ink : ink ?? palette.inkMuted).frame(width: 27, height: 32)
                .refreshed { $0.background(hovered ? palette.line : .clear).rounded(.card) }
                .contentShape(.rect)
        }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand().help(words).accessibilityLabel(words)
    }
}

// MARK: The list

private struct QueueList: View {
    let app: AppModel
    /// Where in the list the keys of a row begin. The box is 340 wide, and its line 1.
    private static var keys: CGFloat {
        let end: CGFloat = 54, today: CGFloat = 338 - 16, new: CGFloat = 338 - 12 - 16 - 4
        return Refresh.now(today, new) - end
    }
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        @Bindable var queue = app.queue
        let plan = queue.plan, saved = app.library.saved, offline = !app.library.line.up
        let held = queue.pull?.id
        ScrollView {
            VStack(spacing: 0) {
                ForEach(plan.items) { item in
                    Group {
                        switch item.kind {
                        case .head(let head): PartHead(app: app, head: head)
                        case .rest(let words): Text(words).small().foregroundStyle(palette.inkMuted).frame(maxWidth: .infinity, alignment: .topLeading).padding(EdgeInsets(top: 10, leading: 16, bottom: 14, trailing: 16))
                        case .row(let nth, let song, let serial):
                            QueueRow(app: app, song: song, serial: serial, nth: nth, id: item.id, isBefore: nth < plan.first, isHere: saved.contains(song.id), offline: offline, isHeld: held == item.id, holds: held != nil)
                        }
                    }
                    .frame(height: item.high)
                    .offset(y: held == item.id ? queue.pull?.by ?? 0 : queue.room[item.id] ?? 0)
                    .zIndex(held == item.id ? 2 : 0)
                    .transition(calm ? .identity : .asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.26)), removal: .offset(x: 14).combined(with: .opacity).animation(.easeIn(duration: 0.2))))
                }
            }
            // The room for what shows how far it is scrolled.
            .padding(.trailing, Refresh.now(0, 16))
            .otherPressed(can: app.isOnTop) { at, inIt in if let item = queue.plan.item(at: inIt.y), let nth = item.nth { app.openSongMenu(nth, at: item.id, spot: at) } }
            .contentShape(.rect)
            #if os(macOS)
            .gesture(DragGesture(minimumDistance: 6, coordinateSpace: .named("queue")).onChanged {
                // Not from the keys at the end of a row.
                guard queue.pull != nil || $0.startLocation.x < Self.keys else { return }
                app.menu.close()
                queue.pulls(from: $0.startLocation.y, to: $0.location.y)
            }.onEnded { _ in queue.letsGo() })
            #else
            // Held a moment first, or the list could not be scrolled.
            .gesture(HeldDrag(space: .named("queue"), moves: { from, to in
                app.menu.close()
                queue.pulls(from: from.y, to: to.y)
            }, ends: queue.letsGo))
            #endif
        }
        .scrollPosition($queue.scroll)
        .onScrollGeometryChange(for: CGFloat.self, of: \.contentOffset.y) { queue.scrolled(to: $1) }
        .onGeometryChange(for: CGFloat.self, of: \.size.height) { queue.high = $0 }
        .coordinateSpace(.named("queue"))
        .scrollBounceBehavior(.basedOnSize)
        .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
        .padding(.top, 1)
    }
}

private struct QueueRow: View {
    let app: AppModel
    let song: Song
    let serial: Int, nth: Int
    let id: String
    let isBefore: Bool, isHere: Bool, offline: Bool, isHeld: Bool, holds: Bool
    @State private var hovered = false
    @State private var gripped = false
    @FocusState private var focused: Bool
    @Environment(\.palette) private var palette

    private var title: String { name(song.title, or: "No title") }
    private var out: Bool { offline && !isHere }
    private var ground: Color { isHeld ? Color(0x1b1d21) : focused && Refresh.isOn ? palette.surface2 : hovered && !holds ? Color(0xffffff, 0x0f / 255.0) : .clear }

    private var grip: some View {
        Text("\(nth + 1)").data().foregroundStyle(gripped && !isBefore ? palette.ink : palette.inkMuted).lineLimit(1).fixedSize()
            // Four figures are wider than their column there.
            .refreshed { $0.scaleEffect(nth < 999 ? 1 : 0.8, anchor: .trailing) }
            .frame(width: Refresh.now(26, 24), height: 40, alignment: .trailing)
            .contentShape(.rect)
            .keyRing(focused) { RoundedRectangle(cornerRadius: Refresh.corner(0, .card), style: .continuous).strokeBorder(palette.ink) }
            .focusable(!isBefore).focused($focused).focusEffectDisabled()
            .onHover { gripped = $0 }
            .help(isBefore ? "" : "Pull to move")
            .grab(!isBefore)
            .onChange(of: focused) { if focused { app.queue.focused = serial } else if app.queue.focused == serial { app.queue.focused = nil } }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 0) {
            AtlasKit.title(song, isHere: isHere, face: Refresh.now(.sans, .sansMedium), size: 14, line: 20, ink: out ? palette.inkFaint : palette.ink, arrow: palette.inkMuted)
            Text(who(song)).small().foregroundStyle(out ? palette.inkFaint : palette.inkMuted)
        }
        .lineLimit(1)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .contentShape(.rect)
        .onTapGesture(perform: play)
        .hand(!out)
    }

    /// The keys come over how long it is when the row is pointed at.
    private var end: some View {
        let time = song.seconds.map { $0 > 0 ? clock($0) : "" } ?? ""
        #if os(iOS)
        // A finger points at nothing: the key is always there, and what the other one does is in its menu.
        return HStack(spacing: 4) {
            Text(time).data().foregroundStyle(palette.inkMuted).fixedSize()
            SignKey(sign: "dots", words: "More · \(title)", on: app.menu.key == id, size: CGSize(width: 40, height: 44), ring: .clear, fill: .clear) { app.openSongMenu(nth, at: id) }.opensMenu(app.menu, id).padding(.trailing, -12)
        }
        #else
        let shows = (hovered && !holds) || app.menu.key == id
        return ZStack(alignment: .trailing) {
            Text(time).data().foregroundStyle(palette.inkMuted).opacity(shows ? 0 : 1)
            HStack(spacing: 0) {
                DotsKey(sign: "dots", words: "More · \(title)") { app.openSongMenu(nth, at: id) }.opensMenu(app.menu, id)
                DotsKey(sign: "out", words: "Take \"\(title)\" out of the queue") { app.queue.takeOut(nth) }
            }
            .opacity(shows ? 1 : 0)
        }
        .frame(width: 54, alignment: .trailing)
        .animation(.easeOut(duration: 0.12), value: shows)
        #endif
    }

    var body: some View {
        HStack(spacing: Refresh.now(10, 8)) {
            grip
            Sleeve(app: app, cover: song.cover, of: song.album_id).frame(width: 40, height: 40).spot(app.watch.spots, "queue-\(serial)")
            words
            end
        }
        .padding(Refresh.now(EdgeInsets(top: 6, leading: 10, bottom: 6, trailing: 16), EdgeInsets(top: 8, leading: 0, bottom: 8, trailing: 4)))
        .opacity(isBefore ? 0.62 : 1)
        .background(ground.rounded(.field).shadow(color: isHeld ? .black.opacity(0xaa / 255.0) : .clear, radius: isHeld ? 11 : 0, y: isHeld ? 6 : 0))
        .swipedOut(can: !holds) { app.queue.takeOut(nth) }
        .onHover { hovered = $0 }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(title), \(who(song)), number \(nth + 1)")
        .accessibilityAddTraits(.isButton)
        .accessibilityAction(.default, play)
        .accessibilityAction(named: "Move up") { Task { await app.queue.move(nth, to: nth - 1) } }
        .accessibilityAction(named: "Move down") { Task { await app.queue.move(nth, to: nth + 1) } }
        .accessibilityAction(named: "Take out of the queue") { app.queue.takeOut(nth) }
        .accessibilityAction(named: "More") { app.openSongMenu(nth, at: id) }
    }

    private func play() { offline && !isHere ? app.player.say("This song needs a connection.", wrong: false, stays: 4000) : app.queue.jump(to: nth) }
}

/// A heading: where the songs under it come from.
private struct PartHead: View {
    let app: AppModel
    let head: QueuePlan.Head
    @Environment(\.palette) private var palette

    var body: some View {
        let from = app.queue.lineup.from, from_ = QueuePlan.name(from), place = QueuePlan.place(from)
        HStack(spacing: 12) {
            switch head.part {
            case .before: label("Before this one")
            case .mixed:
                label("Next, all mixed")
                Spacer(minLength: 0)
                many
            case .auto:
                VStack(alignment: .leading, spacing: Refresh.now(3, 4)) {
                    label("Autoplay")
                    Text(app.queue.autoplay.strength > 0 ? "Songs that fit the last ones" : "Any songs from the library").small().foregroundStyle(palette.inkMuted)
                }
                Spacer(minLength: 0)
                many
            case .added:
                label("Added by you")
                Spacer(minLength: 0)
                many
            case .from:
                if head.again, let from_ {
                    HStack(spacing: 0) {
                        label("From ")
                        LinkWords(words: from_, can: place != nil) { go(place) }.label().foregroundStyle(palette.inkFaint)
                    }
                } else if !head.again, let from_ {
                    VStack(alignment: .leading, spacing: Refresh.now(3, 4)) {
                        label(app.queue.lineup.shuffle ? "Shuffled, from" : "From")
                        HStack(alignment: .firstTextBaseline, spacing: 10) {
                            LinkWords(words: from_, can: place != nil, isLined: true, ink: palette.ink) { go(place) }.font(Face.sansSemi.font(16)).foregroundStyle(palette.ink).frame(height: 20.8).help(from_)
                            Text(far).data().foregroundStyle(palette.inkMuted).fixedSize()
                        }
                    }
                    Spacer(minLength: 0)
                    if let cover = from?.cover, !cover.isEmpty {
                        Button { go(place) } label: {
                            // One of the day's own has its dial, with the song that plays.
                            Group {
                                if DayStamp.isOf(from) { DayStamp(covers: app.covers, path: Covers.path(DayStamp.at(app.queue.lineup) == nil ? cover : app.queue.lineup.current?.cover), at: DayStamp.far(app.queue.lineup)).cutAsPicture() } else { Sleeve(app: app, cover: cover, of: from?.kind == "album" ? from?.id : nil) }
                            }
                            .frame(width: 40, height: 40)
                        }.buttonStyle(Plain()).disabled(place == nil).hand(place != nil).help(place == nil ? "" : "Open \(from_)").accessibilityLabel("Open \(from_)")
                    }
                } else { label("Next") }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .padding(EdgeInsets(top: Refresh.now(14, 12), leading: Refresh.now(16, 0), bottom: 8, trailing: Refresh.now(16, 0)))
    }

    private var many: some View { Text("\(head.many)").data().foregroundStyle(palette.inkMuted) }
    private func label(_ words: String) -> some View { Text(words).label().foregroundStyle(palette.inkFaint).lineLimit(1) }
    private func go(_ place: Place?) { if let place { app.library.goTo(place) } }

    /// How far the queue is in the album or the playlist, whatever was lined up in between.
    private var far: String {
        let lineup = app.queue.lineup, theirs = lineup.songs.indices.filter { QueuePlan.part(of: lineup.songs[$0]) == .from }
        return "\(theirs.count { $0 <= lineup.at ?? -1 }) of \(theirs.count)"
    }
}

#if os(macOS)
/// Hears a press with the mouse's other button, and where in the view it was. Everything else goes through.
struct OtherButton {
    let can: (CGPoint) -> Bool
    let press: (CGPoint) -> Void
}

extension OtherButton: NSViewRepresentable {
    final class Watch: NSView {
        var press: (CGPoint) -> Void = { _ in }
        var can: (CGPoint) -> Bool = { _ in true }
        private var watch: Any?
        override var isFlipped: Bool { true }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let watch { NSEvent.removeMonitor(watch) }
            watch = window == nil ? nil : NSEvent.addLocalMonitorForEvents(matching: [.rightMouseDown, .leftMouseDown]) { [weak self] event in
                nonisolated(unsafe) let event = event
                let took = MainActor.assumeIsolated { () -> Bool in
                    // With Control held the other button is meant, as everywhere on the Mac.
                    guard let self, event.window === self.window, event.type == .rightMouseDown || event.modifierFlags.contains(.control) else { return false }
                    let at = self.convert(event.locationInWindow, from: nil)
                    guard self.visibleRect.contains(at), self.can(at) else { return false }
                    // After the press has closed what was open.
                    Task { self.press(at) }
                    return true
                }
                return took ? nil : event
            }
        }
    }
    func makeNSView(context: Context) -> Watch { Watch() }
    func updateNSView(_ view: Watch, context: Context) { (view.press, view.can) = (press, can) }
    static func dismantleNSView(_ view: Watch, coordinator: ()) { view.removeFromSuperview() }
}
#endif

extension View {
    /// The other button of the mouse, anywhere on it, and where that was. `can`, asked with the point in the window, leaves it to
    /// what lies over this.
    @ViewBuilder func otherPressed(can: @escaping (CGPoint) -> Bool, _ press: @escaping (_ inWindow: CGPoint, _ inIt: CGPoint) -> Void) -> some View {
        #if os(macOS)
        background { GeometryReader { room in
            let inWindow = { (at: CGPoint) in let box = room.frame(in: .named("window")); return CGPoint(x: box.minX + at.x, y: box.minY + at.y) }
            OtherButton(can: { can(inWindow($0)) }) { press(inWindow($0), $0) }
        } }
        #else
        gesture(OtherTap(press: press))
        #endif
    }
}
