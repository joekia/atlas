import SwiftUI

/// The pictures that a video can grow out of, by name. Where one is, is only looked up when a video opens or closes.
@MainActor
final class Spots {
    private struct Weak { weak var view: SpotView? }
    private var all: [String: Weak] = [:]

    fileprivate func put(_ view: SpotView, _ name: String) { all[name] = Weak(view: view) }
    fileprivate func out(_ view: SpotView, _ name: String) { if all[name]?.view === view { all[name] = nil } }

    /// Where it is in the window, counted from the top left, or none when nothing of it is there.
    func place(_ name: String?) -> CGRect? {
        guard let name, let view = all[name]?.view, let room = view.room, !view.bounds.isEmpty else { return nil }
        let place = view.place
        return place.maxY < 0 || place.minY > room.height || place.maxX < 0 || place.minX > room.width ? nil : place
    }

    /// Scrolls whatever it is in, as little as is needed.
    func bring(_ name: String) { all[name]?.view?.comeIntoSight() }
}

final class SpotView: PlatformView {
    var name = ""

    #if os(macOS)
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    var room: CGSize? { window?.contentView?.bounds.size }
    var place: CGRect {
        let place = convert(bounds, to: nil), high = window?.contentView?.bounds.height ?? 0
        return CGRect(x: place.minX, y: high - place.maxY, width: place.width, height: place.height)
    }
    func comeIntoSight() {
        // Each place that scrolls, from the inside out: the strip, and then the page.
        var above = enclosingScrollView
        while let one = above {
            if let inside = one.documentView { inside.scrollToVisible(convert(bounds, to: inside)) }
            above = one.enclosingScrollView
        }
    }
    #else
    var room: CGSize? { window?.bounds.size }
    var place: CGRect { convert(bounds, to: nil) }
    func comeIntoSight() {
        var above = superview
        while let one = above {
            if let scrolls = one as? UIScrollView { scrolls.scrollRectToVisible(convert(bounds, to: scrolls), animated: false) }
            above = one.superview
        }
    }
    #endif
}

private struct Spot {
    let spots: Spots, name: String
    @MainActor func update(_ view: SpotView) {
        if view.name != name { spots.out(view, view.name) }
        view.name = name
        spots.put(view, name)
    }
}

#if os(macOS)
extension Spot: NSViewRepresentable {
    func makeNSView(context: Context) -> SpotView { SpotView(frame: .zero) }
    func updateNSView(_ view: SpotView, context: Context) { update(view) }
}
#else
extension Spot: UIViewRepresentable {
    func makeUIView(context: Context) -> SpotView {
        let view = SpotView(frame: .zero)
        view.isUserInteractionEnabled = false
        return view
    }
    func updateUIView(_ view: SpotView, context: Context) { update(view) }
}
#endif

extension View {
    /// A picture that a video can grow out of.
    func spot(_ spots: Spots, _ name: String) -> some View { background { Spot(spots: spots, name: name).accessibilityHidden(true) } }
}
