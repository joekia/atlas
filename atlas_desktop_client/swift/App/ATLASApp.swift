import AtlasKit
import SwiftUI

/// The app's start. All else is in AtlasKit.
@main
struct ATLASApp: App {
    #if os(macOS)
    @NSApplicationDelegateAdaptor(Delegate.self) private var delegate
    #else
    @UIApplicationDelegateAdaptor(Delegate.self) private var delegate
    #endif
    @State private var app = Start.app()

    var body: some Scene {
        #if os(macOS)
        Window("ATLAS", id: "main") { root.frame(minWidth: 900, minHeight: 600).onAppear { (delegate.leaves, delegate.reopens, delegate.docks) = (app.leaves, app.mini.reopens, app.dockMenu) } }
            .windowStyle(.hiddenTitleBar)
            .windowResizability(.contentMinSize)
            .defaultSize(width: 1280, height: 828)
            .commands {
                CommandGroup(replacing: .appSettings) {
                    Button("Settings…") { settings() }.keyboardShortcut(",")
                    Button("Check for Updates…") { settings(); Task { await app.updates.check() } }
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
            .id(app.isRefreshed)
            .task {
                app.join()
                await app.start()
            }
    }
}

#if os(macOS)
final class Delegate: NSObject, NSApplicationDelegate {
    var leaves: () -> Void = {}
    var reopens: () -> Bool = { false }
    var docks: () -> NSMenu? = { nil }
    func applicationDockMenu(_ app: NSApplication) -> NSMenu? { docks() }
    func applicationShouldTerminateAfterLastWindowClosed(_ app: NSApplication) -> Bool { true }
    /// A press on the Dock's icon, with the large window closed while the mini player is open.
    func applicationShouldHandleReopen(_ app: NSApplication, hasVisibleWindows: Bool) -> Bool {
        !reopens()
    }
    func applicationWillTerminate(_ note: Notification) { leaves() }
}
#else
final class Delegate: NSObject, UIApplicationDelegate {
    func application(_ app: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask { Upright.ways }
}
#endif
