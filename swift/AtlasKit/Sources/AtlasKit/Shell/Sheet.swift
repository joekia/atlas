import SwiftUI

/// Where a small screen's Now playing is, on its way up over the page and down again.
@MainActor @Observable final class Sheet {
    /// 0: it has the screen. 1: it is under it.
    private(set) var far = 0.0
    /// The page can be seen: it comes, goes, or is held.
    private(set) var moves = false
    /// On its way down, what is pressed is the page's.
    private(set) var isLeaving = false
    @ObservationIgnored private(set) var isHeld = false
    @ObservationIgnored private var from = 0.0
    /// Goes up with each new way, so that an older one that ends says nothing.
    @ObservationIgnored private var way = 0
    static let motion = Animation.spring(duration: 0.42, bounce: 0)

    /// It is about to be drawn, and then rises by itself, or with the finger.
    func comes(held: Bool) { way += 1; (far, moves, isHeld, isLeaving, from) = (1, true, held, false, 1) }

    /// It is drawn, under the screen. A moment later everything on it has its place, and nothing shifts on the way up.
    func isDrawn() {
        guard moves, !isHeld, far == 1 else { return }
        let mine = way
        Task { if (try? await Task.sleep(for: .milliseconds(16))) != nil, way == mine { rises() } }
    }

    func rises() { goes(to: 0) { [weak self] in self?.moves = false } }

    func leaves(_ done: @escaping () -> Void) {
        guard !isLeaving else { return }
        goes(to: 1) { [weak self] in
            done()
            if let self { (far, moves, isLeaving) = (0, false, false) }
        }
        isLeaving = true
    }

    private func goes(to end: Double, _ done: @escaping () -> Void) {
        way += 1
        let mine = way
        (moves, isHeld, isLeaving) = (true, false, false)
        withAnimation(Self.motion, completionCriteria: .logicallyComplete) { far = end } completion: { [weak self] in if self?.way == mine { done() } }
    }

    /// The finger is this part of the screen's height from where it began.
    func held(_ part: Double) {
        if !isHeld { way += 1; (isHeld, isLeaving, moves, from) = (true, false, true, far) }
        far = clamp(0, from + part, 1)
    }

    /// Whether it goes down now: thrown there, or left more than a third of the way from where it began.
    func staysDown(_ finger: Double, bound: Double, of high: Double) -> Bool {
        abs(bound - finger) > 0.2 * high ? bound > finger : abs(finger) > (from == 0 ? 0.3 : 0.2) * high ? finger > 0 : from >= 0.5
    }
}

extension View {
    /// A finger here pulls Now playing up or down.
    func pullsNow(_ app: AppModel) -> some View { modifier(NowPull(app: app)) }

    /// The large cover and the small one are one: the first grows out of the other. Their frame has to come after this.
    @ViewBuilder func glides(in place: Namespace.ID?) -> some View {
        if let place { matchedGeometryEffect(id: "cover", in: place) } else { self }
    }
}

private struct NowPull: ViewModifier {
    let app: AppModel
    @Environment(\.window) private var window
    /// iOS may take the finger away without a word. This is then back by itself.
    @GestureState private var holds = false

    func body(content: Content) -> some View {
        content
            .highPriorityGesture(DragGesture(minimumDistance: 24, coordinateSpace: .global)
                .updating($holds) { _, holds, _ in holds = true }
                .onChanged { if app.sheet.isHeld || abs($0.translation.height) > abs($0.translation.width) { app.pullNow($0.translation.height, of: window.height) } }
                .onEnded { if app.sheet.isHeld || abs($0.translation.height) > abs($0.translation.width) { app.letNowGo($0.translation.height, bound: $0.predictedEndTranslation.height, of: window.height) } })
            .onChange(of: holds) { if !$1, app.sheet.isHeld { app.sheet.rises() } }
    }
}

/// Now playing, with what lies behind it, where the finger or its own motion has it.
struct NowSheet: View {
    let app: AppModel
    @Environment(\.window) private var window

    var body: some View {
        let sheet = app.sheet
        ZStack {
            Color.black.opacity(0.55 * (1 - sheet.far))
            ZStack { Color(0x050505); Backdrop(app: app); SmallNow(app: app) }
                .frame(width: window.width, height: window.height)
                .clipShape(.rect(topLeadingRadius: sheet.moves ? 40 : 0, topTrailingRadius: sheet.moves ? 40 : 0))
                .geometryGroup()
                .offset(y: sheet.far * window.height)
        }
        .allowsHitTesting(!sheet.isLeaving)
        .onAppear { sheet.isDrawn() }
    }
}
