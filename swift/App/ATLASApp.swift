import AtlasKit
import SwiftUI

/// The app's start. All else is in AtlasKit.
@main
struct ATLASApp: App {
    #if os(macOS)
    @NSApplicationDelegateAdaptor(Delegate.self) private var delegate
    #endif
    @State private var app = Start.app()

    var body: some Scene {
        #if os(macOS)
        Window("ATLAS", id: "main") { root.frame(minWidth: 900, minHeight: 600).onAppear { (delegate.leaves, delegate.back) = (app.leaves, app.mini.toFront) } }
            .windowStyle(.hiddenTitleBar)
            .windowResizability(.contentMinSize)
            .defaultSize(width: 1280, height: 828)
            .commands {
                CommandGroup(replacing: .appSettings) {
                    Button("Settings…") { settings() }.keyboardShortcut(",")
                    Button("Check for Updates…") { settings() }
                }
                CommandGroup(before: .windowArrangement) { Button("Mini Player") { app.toggleMini() }.keyboardShortcut("m", modifiers: [.command, .shift]) }
            }
        #else
        WindowGroup { root }
        #endif
    }

    #if os(macOS)
    private func settings() {
        app.mini.toFront()
        app.openSettings()
    }
    #endif

    private var root: some View {
        RootView(app: app)
            .task {
                app.join()
                await app.start()
            }
    }
}

#if os(macOS)
final class Delegate: NSObject, NSApplicationDelegate {
    var leaves: () -> Void = {}
    var back: () -> Void = {}
    func applicationShouldTerminateAfterLastWindowClosed(_ app: NSApplication) -> Bool { true }
    /// A press on the Dock's icon, with the large window closed while the mini player is open.
    func applicationShouldHandleReopen(_ app: NSApplication, hasVisibleWindows: Bool) -> Bool {
        guard let large = app.windows.first(where: { $0.canBecomeMain }), !large.isVisible, !large.isMiniaturized else { return true }
        back()
        return false
    }
    func applicationWillTerminate(_ note: Notification) { leaves() }
}
#endif
