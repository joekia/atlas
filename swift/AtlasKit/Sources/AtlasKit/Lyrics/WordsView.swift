import QuartzCore
import SwiftUI

#if os(macOS)
import AppKit
typealias PlatformScroll = NSScrollView
#else
import UIKit
typealias PlatformScroll = UIScrollView
#endif

/// A layer that does only what it is told. Any other fades by itself when something is laid in it: a line that came forward
/// was then to be seen twice, where it stood and where it was going.
final class Quiet: CALayer {
    override func action(forKey event: String) -> (any CAAction)? { nil }
}

/// The words of a song as they are sung. Each word fills with light while it is sung, and the line it is in stands clear.
/// The lines around it are softer the further away they are, and glide up as the song goes on.
///
/// All that moves is handed to the system as a timeline in the song's own time, once for each line. It plays that by
/// itself. This wakes only when the player says where the song is, and when another line comes forward.
final class WordsView: PlatformScroll {
    /// What to do when a line is pressed (with its time in seconds), and when the words stop following or follow again.
    var jumps: (Double) -> Void = { _ in }
    var follows: (Bool) -> Void = { _ in }

    private final class Row {
        var sheet: RowSheet
        let layer = Quiet(), still = Quiet()
        var live: Live?
        var top = 0.0
        /// How the picture on show was drawn, and how it is to be.
        var shows: Look?, wants: Look?
        init(_ sheet: RowSheet) {
            self.sheet = sheet
            layer.addSublayer(still)
        }
    }
    private struct Look: Hashable { var far: Int; var lit: Bool }
    private struct Name: Hashable { var row: Int; var look: Look }

    private let page = RowsPage()
    private var rows: [Row] = []
    private var lines: [Words.Line] = []
    private var style = WordStyle(size: 27, dressed: true, sound: true, english: true)
    private var pictures: [Name: CGImage] = [:]
    private var asked: Set<Name> = []
    /// The words of the rows that are sung now or next, each on its own, drawn before they are needed.
    private var parts: [Int: [RowSheet.Part: CGImage]] = [:]
    private var askedParts: [Int: Set<RowSheet.Part>] = [:]
    /// Goes up when the rows are set anew: a picture that comes late is for rows that are gone.
    private var turn = 0
    private var sung = Sung()
    private var songClock = SongClock()
    private var heard = (read: 0.0, moves: false)
    /// Where the song is, and when it was there.
    private var ms = 0.0, when = 0.0
    private var alarm: Task<Void, Never>?
    private var pointed: Int?
    /// In the new look: where the pointer is in this view, and the row that lies on a ground because it is there.
    private var hand: CGPoint?, under: Int?
    private var rests: Task<Void, Never>?
    private var pulled = (by: 0.0, when: 0.0)
    private let fades = CAGradientLayer()
    private var setFor = (size: CGSize.zero, scale: 0.0, window: 0.0)
    var calm = false
    /// The window's height, which the room above the first line and below the last goes by.
    var windowHigh = 828.0
    private(set) var following = true { didSet { if following != oldValue { follows(following) } } }

    /// Room at the left for the glow of a word that is held.
    static let left = 28.0, right = 18.0

    // MARK: What is on show

    /// Other words, or the same ones in another look. `song` is how the clock knows them apart.
    func show(_ words: [Words.Line], style: WordStyle) {
        guard words != lines || style != self.style else { return }
        // What stands under the lines can come later: the song goes on in the same words then.
        let same = words.elementsEqual(lines) { ($0.at, $0.end, $0.text) == ($1.at, $1.end, $1.text) }
        let before = self.style
        (lines, self.style) = (words, style)
        fades.locations = style.isAcross ? [0.04, 0.24, 0.66, 0.94] : [0, 0.13, 0.76, 1]
        if !same {
            following = true
            sung = Sung()
            songClock.jumps()
        }
        set(slides: same && before.size == style.size)
        if !same { fadeIn(page.root, 0.32) }
    }

    /// Where the player says the song is, in seconds, and whether its sound moves.
    func hear(_ read: Double, moves: Bool) {
        heard = (read, moves)
        goOn()
    }

    /// The next place that is told is a jump, however near it is.
    func jumped() { songClock.jumps() }

    func followAgain() {
        guard !following else { return }
        following = true
        dress(slow: true)
        glide()
    }

    private func goOn() {
        guard !lines.isEmpty else { return }
        #if os(iOS)
        guard !Sight.shared.isOut else { return }
        #endif
        let now = CACurrentMediaTime()
        let at = songClock.at(now, read: heard.read, moves: heard.moves)
        show(ms: (at + SongClock.early) * 1000, at: now)
        alarm?.cancel()
        guard heard.moves else { return }
        // Until another line comes forward, or the player has been silent for too long.
        let waits = songClock.when + SongClock.waits - now
        guard waits > 0 else { return keepTime(moves: false) }
        let next = sung.next(lines, after: ms).map { ($0 - ms) / 1000 + 0.001 } ?? .infinity
        alarm = Task { [weak self] in
            try? await Task.sleep(for: .seconds(max(0.001, min(next, waits + 0.005))), tolerance: .milliseconds(2))
            if !Task.isCancelled { self?.goOn() }
        }
    }

    private func show(ms: Double, at when: Double) {
        (self.ms, self.when) = (ms, when)
        let now = Sung(lines, at: ms), before = sung
        sung = now
        if now != before {
            Probe.time("dress") { dress(slow: true) }
            if now.head != before.head && following { Probe.time("glide") { glide() } }
            #if ATLAS_TRIAL
            Probe.time("commit") { CATransaction.flush() }
            #endif
        }
        keepTime(moves: heard.moves)
    }

    /// Has the timelines stand where the song is. Small differences are left be: the eye does not see them, and each change
    /// is work for the system.
    private func keepTime(moves: Bool) {
        for row in rows { row.live?.keep(ms, at: when, moves: moves) }
    }

    // MARK: Setting the rows

    private var scale: Double {
        #if os(macOS)
        Double(window?.backingScaleFactor ?? 2)
        #else
        traitCollection.displayScale
        #endif
    }

    private var screen: Screen {
        #if os(macOS)
        Screen(scale: scale, colours: window?.colorSpace?.cgColorSpace)
        #else
        Screen(scale: scale)
        #endif
    }

    private var room: CGSize {
        #if os(macOS)
        contentView.bounds.size
        #else
        bounds.size
        #endif
    }

    /// How far down the list is.
    private var down: Double {
        #if os(macOS)
        contentView.bounds.minY
        #else
        contentOffset.y
        #endif
    }

    private func go(to place: Double) {
        let most = max(0, page.high - room.height), place = min(max(0, place), most)
        #if os(macOS)
        contentView.scroll(to: CGPoint(x: 0, y: place))
        reflectScrolledClipView(contentView)
        #else
        contentOffset.y = place
        #endif
    }

    private func set(slides: Bool) {
        let width = room.width - Self.left - Self.right
        guard width > 40, room.height > 10 else { return }
        let stood = rows.map { $0.top - down }
        // Whoever reads ahead keeps the line at the top where it is, also when something comes under the lines above it.
        let reads = following ? nil : stood.firstIndex { $0 >= 0 }
        turn += 1
        pictures.removeAll()
        asked.removeAll()
        parts.removeAll()
        askedParts.removeAll()
        setFor = (room, scale, windowHigh)
        withoutActions {
            rows.forEach { $0.layer.removeFromSuperlayer() }
            under = nil
            var y = (style.isAcross ? 0.3 : 0.21) * windowHigh
            rows = lines.map { line in
                let row = Row(RowSheet(line, width: width, style: style))
                row.top = y
                row.layer.frame = CGRect(x: Self.left, y: y, width: width, height: row.sheet.height)
                row.still.frame = row.layer.bounds.insetBy(dx: -RowSheet.edge, dy: -RowSheet.edge)
                row.still.contentsGravity = .resize
                if style.isLegible {
                    row.layer.cornerRadius = Refresh.round(.field)
                    row.layer.cornerCurve = .continuous
                }
                page.root.addSublayer(row.layer)
                y += row.sheet.height
                return row
            }
            page.set(CGSize(width: room.width, height: y + (style.isAcross ? 0.7 : 0.48) * windowHigh))
            go(to: following ? place(of: sung.head) : reads.flatMap { stood.count == rows.count ? rows[$0].top - stood[$0] : nil } ?? down)
            drawAtOnce()
            dress(slow: false)
            if slides && !calm && stood.count == rows.count {
                for (row, before) in zip(rows, stood) { slide(row.layer, by: before - (row.top - down), wait: 0, over: 0.42) }
            }
        }
        page.tell(rows.map { ($0.sheet.row, $0.layer.frame) })
        goOn()
    }

    private func fits() {
        if room == setFor.size && scale == setFor.scale && windowHigh == setFor.window { return }
        withoutActions { fades.frame = bounds }
        guard !lines.isEmpty else { return }
        if room.width == setFor.size.width && scale == setFor.scale && windowHigh == setFor.window {
            // Only higher or lower: the rows stay as they are set.
            setFor.size = room
            if following { go(to: place(of: sung.head)) }
            dress(slow: false)
        } else {
            set(slides: false)
        }
    }

    // MARK: How the rows look

    /// Gives each row its softness by how far it is from the one being sung.
    private func dress(slow: Bool) {
        let slow = slow && !calm
        let sight = (down - room.height)...(down + 2 * room.height)
        for (at, row) in rows.enumerated() {
            let isNow = sung.now.contains(at), clear = !following || pointed == at
            let far = sung.far(at), rests = row.sheet.row.rest == true
            let look = look(at)
            let solid = rests && at < sung.head && !isNow ? 0 : clear ? 1 : isSharp(row) ? max(0.42, 1 - 0.11 * Double(far)) : 1 - 0.145 * Double(far)
            fade(row.layer, to: solid, slow ? time(row) : 0)
            row.wants = look
            guard sight.contains(row.top) || sight.contains(row.top + row.sheet.height) || isNow else { continue }
            if isNow && (row.sheet.byWord || rests) {
                if row.live == nil {
                    let sheet = row.sheet, screen = screen
                    let live = Live(sheet, far: row.shows?.far ?? 0, calm: calm) { [weak self] in self?.parts[at]?[$0] ?? sheet.picture($0, on: screen) }
                    row.live = live
                    row.layer.addSublayer(live.layer)
                    live.keep(ms, at: when, moves: heard.moves)
                    still(row, hidden: true)
                }
                row.live?.comes(far: look.far, slow: slow && heard.moves)
            } else if let live = row.live {
                live.goes(far: look.far, slow: slow && heard.moves) { [weak self, weak row] in
                    guard let self, let row, row.live === live else { return }
                    row.live = nil
                    self.draw(at, row, slow: false)
                    live.layer.removeFromSuperlayer()
                    self.still(row, hidden: false)
                }
            }
            draw(at, row, slow: slow)
        }
        drawAhead()
        drawPartsAhead()
        // What is far from sight is not kept.
        let near = Set(rows.indices.filter { sight.contains(rows[$0].top) })
        pictures = pictures.filter { near.contains($0.key.row) }
    }

    /// A line in the new look: never out of focus, and quick to change. The dots between two lines are as they are today.
    private func isSharp(_ row: Row) -> Bool { style.isLegible && row.sheet.row.rest != true }
    /// How long a row takes to look another way.
    private func time(_ row: Row) -> Double { isSharp(row) ? 0.12 : 0.45 }
    /// How far out of focus a row is that is so far away.
    private func soft(_ at: Int, _ far: Int) -> Int { isSharp(rows[at]) ? 0 : far }

    private func still(_ row: Row, hidden: Bool) {
        withoutActions { row.still.isHidden = hidden }
    }

    /// Puts the picture a row wants on show, or asks for it.
    private func draw(_ at: Int, _ row: Row, slow: Bool) {
        guard let look = row.wants, look != row.shows else { return }
        guard let picture = pictures[Name(row: at, look: look)] else { return ask([Name(row: at, look: look)]) }
        // Its words are on show one by one. It is turned when the row comes back.
        guard row.live == nil else { return }
        turnPicture(row.still, to: picture, slow && row.shows != nil ? time(row) : 0)
        row.shows = look
    }

    /// Rows that are set anew have no pictures yet. The ones in sight get theirs before anything is shown, on all the
    /// processor's hands, so that no line is ever missing: not when the words come, and not while the window is made wider.
    private func drawAtOnce() {
        let sight = down...(down + room.height), screen = screen
        let work = rows.indices.filter { rows[$0].top < sight.upperBound && rows[$0].top + rows[$0].sheet.height > sight.lowerBound }.map { at in
            (Name(row: at, look: look(at)), rows[at].sheet)
        }
        guard !work.isEmpty else { return }
        nonisolated(unsafe) var made = [CGImage?](repeating: nil, count: work.count)
        made.withUnsafeMutableBufferPointer { made in
            nonisolated(unsafe) let made = made
            DispatchQueue.concurrentPerform(iterations: work.count) { nth in made[nth] = work[nth].1.picture(far: work[nth].0.look.far, lit: work[nth].0.look.lit, on: screen) }
        }
        for (one, picture) in zip(work, made) { pictures[one.0] = picture }
    }

    /// How a row is to look now.
    private func look(_ at: Int) -> Look {
        let sheet = rows[at].sheet
        return Look(far: !following || pointed == at ? 0 : soft(at, sung.far(at)), lit: sung.now.contains(at) && !sheet.byWord && sheet.row.rest != true)
    }

    /// The pictures for when the next line comes forward are drawn while there is time.
    private func drawAhead() {
        guard following else { return }
        var next = sung
        next.head = min(lines.count - 1, sung.head + 1)
        next.now = [next.head]
        let sight = (down - 0.2 * room.height)...(down + 1.4 * room.height)
        ask(rows.indices.filter { sight.contains(rows[$0].top) }.map { at in
            Name(row: at, look: Look(far: soft(at, next.far(at)), lit: next.now.contains(at) && !rows[at].sheet.byWord && rows[at].sheet.row.rest != true))
        })
    }

    /// The words of the next line one by one, and those of the ones being sung as soft as they will be when they are over.
    private func drawPartsAhead() {
        guard !rows.isEmpty else { return }
        let head = min(lines.count - 1, sung.head + 1)
        var next = sung
        (next.head, next.now) = (head, [head])
        var wanted: [Int: [RowSheet.Part]] = [:]
        if rows[head].live == nil, rows[head].sheet.byWord { wanted[head] = rows[head].sheet.parts(from: rows[head].wants?.far ?? 0) }
        for at in sung.now where rows[at].sheet.byWord && at != head { wanted[at] = rows[at].sheet.words.indices.map { .word($0, far: following ? soft(at, next.far(at)) : 0) } }
        for at in parts.keys where wanted[at] == nil && rows[at].live == nil { (parts[at], askedParts[at]) = (nil, nil) }
        for (at, all) in wanted {
            let new = all.filter { askedParts[at]?.contains($0) != true }
            guard !new.isEmpty else { continue }
            askedParts[at, default: []].formUnion(new)
            let sheet = rows[at].sheet, screen = screen, turn = turn
            Task { [weak self] in
                let made = await Self.draws(new, of: sheet, screen)
                guard let self, self.turn == turn, self.askedParts[at] != nil else { return }
                self.parts[at, default: [:]].merge(made) { $1 }
            }
        }
    }

    @concurrent private static func draws(_ parts: [RowSheet.Part], of sheet: RowSheet, _ screen: Screen) async -> [RowSheet.Part: CGImage] {
        var made: [RowSheet.Part: CGImage] = [:]
        for part in parts where made[part] == nil { made[part] = sheet.picture(part, on: screen) }
        return made
    }

    private func ask(_ names: [Name]) {
        let wanted = names.filter { pictures[$0] == nil && !asked.contains($0) && rows.indices.contains($0.row) }
        guard !wanted.isEmpty else { return }
        asked.formUnion(wanted)
        let work = wanted.map { ($0, rows[$0.row].sheet) }, screen = screen, turn = turn
        Task { [weak self] in
            for (name, picture) in await Self.draws(work, screen) {
                guard let self, self.turn == turn else { return }
                self.asked.remove(name)
                self.pictures[name] = picture
                if self.rows[name.row].wants == name.look { self.draw(name.row, self.rows[name.row], slow: !self.calm) }
            }
        }
    }

    @concurrent private static func draws(_ work: [(Name, RowSheet)], _ screen: Screen) async -> [(Name, CGImage)] {
        work.compactMap { name, sheet in sheet.picture(far: name.look.far, lit: name.look.lit, on: screen).map { (name, $0) } }
    }

    // MARK: Gliding

    /// How far the list is scrolled when a row stands in its place, a third of the way down.
    private func place(of row: Int) -> Double {
        rows.indices.contains(row) ? (rows[row].top - 0.3 * room.height).rounded() : 0
    }

    /// Brings the row being sung to its place. The list is put there at once and each row then slides from where it stood,
    /// the ones below a moment after the ones above. A glide under way goes on under the new one.
    private func glide() {
        guard !rows.isEmpty else { return }
        pointed = nil
        let from = down, high = room.height
        withoutActions {
            go(to: place(of: sung.head))
            let by = down - from
            guard by != 0, !calm else { return }
            guard abs(by) <= high else { return fadeIn(page.root, 0.32) }
            let standing = rows.indices.filter { rows[$0].top < from + 2 * high && rows[$0].top + rows[$0].sheet.height > from - high }
            let first = standing.firstIndex(of: max(0, sung.head)) ?? 0
            for (nth, at) in standing.enumerated() { slide(rows[at].layer, by: by, wait: Double(min(6, max(0, nth - first + 1))) * 0.034, over: 0.64) }
        }
    }

    private func slide(_ layer: CALayer, by: Double, wait: Double, over: Double) {
        guard by != 0 else { return }
        let slide = CAKeyframeAnimation(keyPath: "transform.translation.y")
        slide.values = [by, by, 0]
        slide.keyTimes = [0, NSNumber(value: wait / (wait + over)), 1]
        slide.timingFunctions = [CAMediaTimingFunction(name: .linear), CAMediaTimingFunction(controlPoints: 0.25, 0.7, 0.2, 1)]
        slide.duration = wait + over
        slide.isAdditive = true
        layer.add(slide, forKey: nil)
    }

    // MARK: Hands

    private func row(at place: CGPoint) -> Int? {
        rows.firstIndex { $0.layer.frame.contains(place) && $0.sheet.row.rest != true }
    }

    fileprivate func pressed(_ place: CGPoint) {
        if let at = row(at: place) { pressed(row: at) }
    }

    fileprivate func pressed(row at: Int) {
        guard rows.indices.contains(at), let time = rows[at].sheet.row.at else { return }
        followAgain()
        jumps(time / 1000)
        // That moment is shown at once.
        songClock.jumps()
        heard.read = time / 1000
        show(ms: time, at: CACurrentMediaTime())
    }

    /// A line that is pointed at is clear for as long as the pointer moves.
    fileprivate func points(_ place: CGPoint?) {
        guard !style.isAcross else { return }
        hand = place.map { CGPoint(x: $0.x, y: $0.y - down) }
        ground()
        rests?.cancel()
        let at = place.flatMap(row(at:))
        if at != pointed {
            pointed = at
            dress(slow: true)
        }
        guard at != nil else { return }
        rests = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(1200))
            guard !Task.isCancelled, let self, self.pointed != nil else { return }
            self.pointed = nil
            self.dress(slow: true)
        }
    }

    /// The row under the pointer lies on a ground, also when it came there by itself.
    private func ground() {
        guard style.isLegible else { return }
        let at = hand.flatMap { row(at: CGPoint(x: $0.x, y: $0.y + down)) }
        guard at != under else { return }
        if let under, rows.indices.contains(under) { lay(rows[under].layer, on: 0, calm ? 0 : 0.12) }
        if let at { lay(rows[at].layer, on: 0.07, calm ? 0 : 0.12) }
        under = at
    }

    func movedByHand() {
        guard following, !lines.isEmpty else { return }
        following = false
        dress(slow: true)
    }

    // MARK: The system's part

    private func start() {
        fades.colors = [CGColor(gray: 0, alpha: 0), CGColor(gray: 0, alpha: 1), CGColor(gray: 0, alpha: 1), CGColor(gray: 0, alpha: 0)]
        fades.locations = [0, 0.13, 0.76, 1]
        page.owner = self
    }

    #if os(macOS)
    override init(frame: CGRect) {
        super.init(frame: frame)
        wantsLayer = true
        drawsBackground = false
        hasVerticalScroller = false
        verticalScrollElasticity = .allowed
        contentView.drawsBackground = false
        documentView = page
        // Counted from the foot here.
        fades.startPoint = CGPoint(x: 0, y: 1)
        fades.endPoint = CGPoint(x: 0, y: 0)
        layer?.mask = fades
        start()
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        if fades.superlayer == nil { layer?.mask = fades }
        fades.isGeometryFlipped = layer?.isGeometryFlipped ?? false
        fits()
    }

    override func reflectScrolledClipView(_ clip: NSClipView) {
        super.reflectScrolledClipView(clip)
        ground()
    }

    override func viewDidChangeBackingProperties() { super.viewDidChangeBackingProperties(); fits() }

    /// A finger that only rests on the mouse rolls its wheel a little, too. That is no scrolling.
    override func scrollWheel(with event: NSEvent) {
        super.scrollWheel(with: event)
        if event.timestamp - pulled.when > 0.3 { pulled.by = 0 }
        pulled = (pulled.by + event.scrollingDeltaY, event.timestamp)
        if abs(pulled.by) >= 12 { movedByHand() }
    }

    func stop() { alarm?.cancel(); rests?.cancel() }
    #else
    override init(frame: CGRect) {
        super.init(frame: frame)
        showsVerticalScrollIndicator = false
        backgroundColor = .clear
        addSubview(page)
        fades.startPoint = CGPoint(x: 0, y: 0)
        fades.endPoint = CGPoint(x: 0, y: 1)
        panGestureRecognizer.addTarget(self, action: #selector(dragged))
        page.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
        NotificationCenter.default.addObserver(self, selector: #selector(seen), name: Sight.changed, object: nil)
        start()
    }

    @objc private func seen() { goOn() }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        layer.mask = fades
        withoutActions {
            // The mask goes along with what is scrolled, or it would leave with it.
            fades.frame = bounds
        }
        fits()
    }

    @objc private func dragged(_ pan: UIPanGestureRecognizer) { if pan.state == .began { movedByHand() } }
    @objc private func tapped(_ tap: UITapGestureRecognizer) { pressed(tap.location(in: page)) }
    func stop() { alarm?.cancel(); rests?.cancel() }
    #endif
}

// MARK: The sheet the rows lie on

private final class RowsPage: PlatformView {
    weak var owner: WordsView?
    private(set) var high = 0.0

    #if os(macOS)
    override var isFlipped: Bool { true }
    var root: CALayer {
        wantsLayer = true
        return layer!
    }

    func set(_ size: CGSize) {
        high = size.height
        setFrameSize(size)
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        // One is enough: it goes along with what is in sight.
        guard trackingAreas.isEmpty else { return }
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self))
    }

    override func mouseMoved(with event: NSEvent) { owner?.points(convert(event.locationInWindow, from: nil)) }
    override func mouseExited(with event: NSEvent) { owner?.points(nil) }
    override func mouseDown(with event: NSEvent) {}
    override func mouseUp(with event: NSEvent) { owner?.pressed(convert(event.locationInWindow, from: nil)) }
    override func resetCursorRects() { addCursorRect(visibleRect, cursor: .pointingHand) }

    /// What is read out is each line, once.
    func tell(_ rows: [(Words.Line, CGRect)]) {
        setAccessibilityElement(false)
        setAccessibilityChildren(rows.enumerated().filter { $0.element.0.rest != true }.map { at, row in
            let one = Spoken()
            one.press = { [weak owner] in owner?.pressed(row: at) }
            one.setAccessibilityParent(self)
            one.setAccessibilityRole(.button)
            one.setAccessibilityLabel(row.0.spoken ?? row.0.text)
            one.setAccessibilityHelp("Jump to \(clock((row.0.at ?? 0) / 1000))")
            one.setAccessibilityFrameInParentSpace(CGRect(x: row.1.minX, y: bounds.height - row.1.maxY, width: row.1.width, height: row.1.height))
            return one
        })
    }

    private final class Spoken: NSAccessibilityElement {
        var press: @MainActor @Sendable () -> Void = {}
        override func accessibilityPerformPress() -> Bool {
            let press = press
            MainActor.assumeIsolated { press() }
            return true
        }
    }
    #else
    var root: CALayer { layer }

    func set(_ size: CGSize) {
        high = size.height
        frame = CGRect(origin: .zero, size: size)
        (superview as? UIScrollView)?.contentSize = size
    }

    func tell(_ rows: [(Words.Line, CGRect)]) {
        accessibilityElements = rows.enumerated().filter { $0.element.0.rest != true }.map { at, row in
            let one = Spoken(accessibilityContainer: self)
            one.press = { [weak owner] in owner?.pressed(row: at) }
            one.accessibilityTraits = .button
            one.accessibilityLabel = row.0.spoken ?? row.0.text
            one.accessibilityFrameInContainerSpace = row.1
            return one
        }
    }

    private final class Spoken: UIAccessibilityElement {
        var press: @MainActor () -> Void = {}
        override func accessibilityActivate() -> Bool { press(); return true }
    }
    #endif
}

// MARK: A row while it is sung

/// The words of one row, each on a layer of its own, with the light, the rise and the glow as timelines in the song's time.
/// The layer's own clock is the song's: it runs while the sound does and stands when that stands.
@MainActor
private final class Live {
    let layer = Quiet()
    private let sheet: RowSheet
    /// Hands over a picture: one drawn ahead, or else drawn now.
    private let picture: (RowSheet.Part) -> CGImage?
    private var unlit: [(layer: CALayer, word: RowSheet.Word)] = []
    private var lights: [CALayer] = []
    private var far: Int
    private var kept: (ms: Double, when: Double, moves: Bool)?
    private var isGoing = false
    private var hasCome = false
    private var gone: Task<Void, Never>?

    /// How long the light takes to come and to go.
    private var fades: Double { sheet.style.isLegible ? 0.12 : 0.5 }

    /// A layer's time of nothing means "now", so the song starts at this many seconds.
    private static let start = 1000.0

    init(_ sheet: RowSheet, far: Int, calm: Bool, picture: @escaping (RowSheet.Part) -> CGImage?) {
        (self.sheet, self.far, self.picture) = (sheet, far, picture)
        withoutActions {
            layer.frame = CGRect(x: 0, y: 0, width: sheet.width, height: sheet.height)
            sheet.row.rest == true ? dots(calm: calm) : words(calm: calm)
        }
    }

    private func words(calm: Bool) {
        for (at, word) in sheet.words.enumerated() {
            let holder = Quiet()
            holder.frame = word.box
            layer.addSublayer(holder)
            if word.held, let glow = picture(.glow(at)) {
                let behind = Quiet()
                behind.frame = holder.bounds.insetBy(dx: -word.size, dy: -word.size)
                behind.contents = glow
                behind.opacity = 0
                holder.addSublayer(behind)
                run(behind, "opacity", [0, 1, 1, 0], [word.starts, word.starts + 700, max(word.starts + 700, word.ends), max(word.starts + 700, word.ends) + 700], ease: true)
            }
            let plain = Quiet()
            plain.frame = holder.bounds.insetBy(dx: -RowSheet.edge, dy: -RowSheet.edge)
            plain.contents = picture(.word(at, far: far))
            holder.addSublayer(plain)
            unlit.append((plain, word))
            guard !word.pieces.isEmpty else { continue }
            for (nth, piece) in word.pieces.enumerated() where piece.to > piece.from { light(piece, picture(.lit(at, piece: nth)), of: word, on: holder) }
            if !calm {
                let rise = CABasicAnimation(keyPath: "transform.translation.y")
                (rise.fromValue, rise.toValue) = (0, -0.045 * word.size)
                rise.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 0.7, 0.2, 1)
                put(rise, on: holder, from: word.starts, to: word.starts + 500)
            }
        }
    }

    /// The light is a second drawing of the piece that is let through from its start to where the song is: full up to a
    /// quarter of its width behind that place.
    private func light(_ piece: RowSheet.Piece, _ picture: CGImage?, of word: RowSheet.Word, on holder: CALayer) {
        let wide = piece.to - piece.from, high = word.box.height + 2 * RowSheet.edge
        let lit = Quiet(), mask = CAGradientLayer()
        lit.frame = CGRect(x: piece.from, y: -RowSheet.edge, width: wide, height: high)
        lit.contents = picture
        mask.colors = [CGColor(gray: 0, alpha: 1), CGColor(gray: 0, alpha: 1), CGColor(gray: 0, alpha: 0)]
        mask.locations = [0, 0.8, 1]
        mask.startPoint = CGPoint(x: word.toLeft ? 1 : 0, y: 0.5)
        mask.endPoint = CGPoint(x: word.toLeft ? 0 : 1, y: 0.5)
        mask.bounds = CGRect(x: 0, y: 0, width: 1.25 * wide, height: high)
        mask.anchorPoint = CGPoint(x: word.toLeft ? 0 : 1, y: 0)
        mask.position = CGPoint(x: word.toLeft ? wide : 0, y: 0)
        let fills = CABasicAnimation(keyPath: "position.x")
        (fills.fromValue, fills.toValue) = word.toLeft ? (wide, -0.25 * wide) : (0, 1.25 * wide)
        put(fills, on: mask, from: piece.at, to: piece.end)
        lit.mask = mask
        holder.addSublayer(lit)
        lights.append(lit)
    }

    /// Three dots that light up one after the other. They breathe with the song's own time, and just before somebody sings
    /// they swell and are gone.
    private func dots(calm: Bool) {
        let (from, to) = (sheet.row.at ?? 0, max(sheet.row.end ?? 0, (sheet.row.at ?? 0) + 1))
        let all = sheet.dot(0).union(sheet.dot(2)), holder = Quiet()
        holder.frame = all
        for nth in 0..<3 {
            let dot = Quiet()
            dot.frame = sheet.dot(nth).offsetBy(dx: -all.minX, dy: -all.minY)
            dot.cornerRadius = dot.bounds.width / 2
            dot.backgroundColor = CGColor(gray: 1, alpha: 1)
            dot.opacity = 0.28
            holder.addSublayer(dot)
            run(dot, "opacity", [0.28, 1], [from + (to - from) * Double(nth) / 3, from + (to - from) * Double(nth + 1) / 3])
        }
        layer.addSublayer(holder)
        guard !calm else { return }
        // Its size at so many moments that the way between two of them is as good as straight.
        let steps = max(2, Int((to - from) / 70)), moments = (0...steps).map { from + (to - from) * Double($0) / Double(steps) }
        let looks = moments.map { ms -> (Double, Double) in
            let goes = 1 - min(1, max(0, (to - ms) / 520)), breath = 1.05 - 0.07 * cos((ms - from) / 2800 * 2 * .pi)
            return goes < 0.45 ? (breath + goes * 0.4, 1) : ((breath + 0.18) * (1 - (goes - 0.45) / 0.55), 1 - (goes - 0.45) / 0.55)
        }
        run(holder, "transform.scale", looks.map(\.0), moments)
        run(holder, "opacity", looks.map(\.1), moments)
    }

    private func run(_ layer: CALayer, _ what: String, _ values: [Double], _ moments: [Double], ease: Bool = false) {
        guard let from = moments.first, let to = moments.last, to > from else { return }
        let run = CAKeyframeAnimation(keyPath: what)
        run.values = values
        run.keyTimes = moments.map { NSNumber(value: ($0 - from) / (to - from)) }
        if ease { run.timingFunctions = moments.dropFirst().map { _ in CAMediaTimingFunction(name: .easeOut) } }
        put(run, on: layer, from: from, to: to)
    }

    private func put(_ animation: CAAnimation, on layer: CALayer, from: Double, to: Double) {
        animation.beginTime = Self.start + from / 1000
        animation.duration = max(0.001, (to - from) / 1000)
        animation.fillMode = .both
        animation.isRemovedOnCompletion = false
        layer.add(animation, forKey: nil)
    }

    /// Has the layer's clock stand where the song was at `now`, and run on from it or not.
    func keep(_ ms: Double, at now: Double, moves: Bool) {
        if let kept, kept.moves == moves {
            let is_ = moves ? kept.ms + (now - kept.when) * 1000 : kept.ms
            if abs(is_ - ms) < (moves ? 8 : 0.5) { return }
        }
        kept = (ms, now, moves)
        withoutActions {
            layer.speed = moves ? 1 : 0
            layer.timeOffset = Self.start + ms / 1000
            layer.beginTime = moves ? layer.superlayer?.convertTime(now, from: nil) ?? now : 0
        }
        if !moves { settle() }
    }

    /// What was on its way in the row's own time would hang where it is while the song stands.
    private func settle() {
        for one in unlit.map(\.layer) + lights { ["turns", "fades"].forEach(one.removeAnimation) }
    }

    func comes(far: Int, slow: Bool) {
        gone?.cancel()
        let back = isGoing, isNew = !hasCome
        (isGoing, hasCome) = (false, true)
        turn(far, slow: slow)
        guard back || isNew else { return }
        for light in lights { fade(light, to: 1, from: back ? nil : 0, slow ? fades : 0) }
        if back { restarts() }
    }

    /// It is over. `then` once it looks like any other row.
    func goes(far: Int, slow: Bool, then: @escaping @MainActor () -> Void) {
        turn(far, slow: slow)
        guard !isGoing else { return }
        isGoing = true
        guard slow else { return then() }
        for light in lights { fade(light, to: 0, fades) }
        // The words go down again. This is in the row's time too, which runs on.
        for (plain, word) in unlit where !word.pieces.isEmpty {
            guard let holder = plain.superlayer else { continue }
            let sinks = CABasicAnimation(keyPath: "transform.translation.y")
            (sinks.fromValue, sinks.toValue, sinks.duration, sinks.isAdditive) = (0, 0.045 * word.size, 0.5, true)
            sinks.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 0.7, 0.2, 1)
            (sinks.fillMode, sinks.isRemovedOnCompletion) = (.forwards, false)
            holder.add(sinks, forKey: "sinks")
        }
        gone = Task {
            try? await Task.sleep(for: .milliseconds(520))
            if !Task.isCancelled { then() }
        }
    }

    private func restarts() { for (plain, _) in unlit { plain.superlayer?.removeAnimation(forKey: "sinks") } }

    private func turn(_ far: Int, slow: Bool) {
        guard far != self.far else { return }
        self.far = far
        for (at, one) in unlit.enumerated() { if let picture = picture(.word(at, far: far)) { turnPicture(one.layer, to: picture, slow ? 0.45 : 0) } }
    }
}

// MARK: Small moves

@MainActor private func fade(_ layer: CALayer, to solid: Double, from: Double? = nil, _ time: Double) {
    guard layer.opacity != Float(solid) || from != nil else { return }
    let stands = from.map(Float.init) ?? layer.presentation()?.opacity ?? layer.opacity
    withoutActions { layer.opacity = Float(solid) }
    guard time > 0 else { return layer.removeAnimation(forKey: "fades") }
    let fades = CABasicAnimation(keyPath: "opacity")
    (fades.fromValue, fades.toValue, fades.duration) = (stands, solid, time)
    fades.timingFunction = CAMediaTimingFunction(name: .easeOut)
    layer.add(fades, forKey: "fades")
}

/// The white that lies under a line: how solid it is from now on.
@MainActor private func lay(_ layer: CALayer, on solid: Double, _ time: Double) {
    let stands = layer.presentation()?.backgroundColor ?? layer.backgroundColor ?? CGColor(gray: 1, alpha: 0), ground = CGColor(gray: 1, alpha: solid)
    withoutActions { layer.backgroundColor = ground }
    guard time > 0 else { return layer.removeAnimation(forKey: "lies") }
    let lies = CABasicAnimation(keyPath: "backgroundColor")
    (lies.fromValue, lies.toValue, lies.duration) = (stands, ground, time)
    lies.timingFunction = CAMediaTimingFunction(name: .easeOut)
    layer.add(lies, forKey: "lies")
}

@MainActor private func fadeIn(_ layer: CALayer, _ time: Double) {
    let fades = CABasicAnimation(keyPath: "opacity")
    (fades.fromValue, fades.toValue, fades.duration) = (0, 1, time)
    fades.timingFunction = CAMediaTimingFunction(name: .easeOut)
    layer.add(fades, forKey: "comes")
}

/// One picture turns into another.
@MainActor private func turnPicture(_ layer: CALayer, to picture: CGImage, _ time: Double) {
    let before = layer.contents
    withoutActions { layer.contents = picture }
    guard time > 0, let before else { return layer.removeAnimation(forKey: "turns") }
    let turns = CABasicAnimation(keyPath: "contents")
    (turns.fromValue, turns.toValue, turns.duration) = (before, picture, time)
    turns.timingFunction = CAMediaTimingFunction(name: .easeOut)
    layer.add(turns, forKey: "turns")
}
