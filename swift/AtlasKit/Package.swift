// swift-tools-version: 6.0
import PackageDescription

// All of the Swift app but its start, so that it is tested without opening a window: `swift test` in this folder.
let package = Package(
    name: "AtlasKit",
    platforms: [.macOS(.v15), .iOS(.v18)],
    products: [.library(name: "AtlasKit", targets: ["AtlasKit"])],
    targets: [
        // Both made by ../build-engine.sh.
        .binaryTarget(name: "AtlasEngine", path: "Engine/AtlasEngine.xcframework"),
        .target(
            name: "AtlasBridge",
            dependencies: ["AtlasEngine"],
            // UniFFI writes this one, and not yet for Swift 6.
            swiftSettings: [.swiftLanguageMode(.v5)],
            linkerSettings: [.linkedFramework("CoreGraphics"), .linkedFramework("CoreAudio"), .linkedFramework("AudioToolbox"), .linkedFramework("AudioUnit", .when(platforms: [.macOS])), .linkedFramework("IOKit", .when(platforms: [.macOS]))]
        ),
        .target(name: "AtlasKit", dependencies: ["AtlasBridge"], resources: [.copy("Resources/Fonts"), .copy("Resources/Map"), .copy("Resources/Words")]),
        .testTarget(name: "AtlasKitTests", dependencies: ["AtlasKit"]),
    ]
)
