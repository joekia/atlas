import SwiftUI
import WebKit

/// The map over the whole window, under the header, the bar and the side place.
struct MapView: View {
    let app: AppModel
    @Environment(\.window) private var window

    var body: some View {
        // On a small screen nothing stands beside it.
        let side = app.sideIsOpen && !window.isSmall
        MapPage(map: app.map)
            .onAppear { app.map.shows(true, side: side) }
            .onDisappear { app.map.shows(false, side: false) }
            .onChange(of: side) { app.map.gives(way: $1) }
            .onChange(of: app.library.line.up) { app.map.hear() }
            // What the app says is said where the map says its own.
            .onChange(of: app.library.said.words) { if !$1.isEmpty { app.map.says($1, wrong: app.library.said.wrong) } }
            .accessibilityLabel("Orbits")
    }
}

#if os(macOS)
/// The page is one and stays; what holds it comes and goes.
private struct MapPage: NSViewRepresentable {
    let map: MapModel
    func makeNSView(context: Context) -> Holder { Holder(map.view) }
    func updateNSView(_ view: Holder, context: Context) {}

    final class Holder: NSView {
        init(_ page: WKWebView) {
            super.init(frame: page.frame)
            wantsLayer = true
            layer?.backgroundColor = CGColor(srgbRed: 10 / 255, green: 10 / 255, blue: 10 / 255, alpha: 1)
            page.frame = bounds
            page.autoresizingMask = [.width, .height]
            addSubview(page)
        }
        required init?(coder: NSCoder) { nil }
    }
}
#else
private struct MapPage: UIViewRepresentable {
    let map: MapModel
    func makeUIView(context: Context) -> Holder { Holder(map.view) }
    func updateUIView(_ view: Holder, context: Context) {}

    final class Holder: UIView {
        init(_ page: WKWebView) {
            super.init(frame: page.frame)
            backgroundColor = UIColor(red: 10 / 255, green: 10 / 255, blue: 10 / 255, alpha: 1)
            page.frame = bounds
            page.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            addSubview(page)
        }
        required init?(coder: NSCoder) { nil }
    }
}
#endif

/// The header and the bar come in with the map's opening. A view of its own, so that only this is drawn anew on the way.
struct MapChrome: ViewModifier {
    let app: AppModel
    var can = true
    /// Before the first page is asked for the map is on its way already.
    func body(content: Content) -> some View { content.opacity(can && (app.mapIsOn || app.library.here == nil) ? app.map.chrome : 1) }
}

/// With the map alone the window is moved by a strip at its top.
struct BareRow: View {
    let high: Double
    var body: some View {
        VStack(spacing: 0) {
            #if os(macOS)
            WindowPlace().frame(height: 28)
            #else
            Color.clear.frame(height: 28).contentShape(.rect)
            #endif
            Spacer(minLength: 0)
        }
    }
}

/// The side place slides in over the map from outside the window.
struct BesideMap: View {
    let app: AppModel
    let edge: Double
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let isOpen = app.sideIsOpen
        SidePlace(app: app)
            .frame(width: 340)
            .background(Color(0x050505))
            .offset(x: isOpen ? -edge : 352)
            .animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.36), value: isOpen)
            .allowsHitTesting(isOpen)
            .accessibilityHidden(!isOpen)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .trailing)
    }
}
