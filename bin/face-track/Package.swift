// swift-tools-version: 6.2
import PackageDescription

// The camera and microphone prompts read their text from an Info.plist
// embedded in the binary, since a command-line tool has no bundle.
let infoPlist = String(#filePath.dropLast("Package.swift".count)) + "Support/Info.plist"

let package = Package(
    name: "ncf-track",
    platforms: [.macOS(.v15)],
    targets: [
        .target(name: "NCFTrackCore"),
        .executableTarget(
            name: "ncf-track",
            dependencies: ["NCFTrackCore"],
            swiftSettings: [.swiftLanguageMode(.v5)],
            linkerSettings: [
                .unsafeFlags(["-Xlinker", "-sectcreate", "-Xlinker", "__TEXT",
                              "-Xlinker", "__info_plist", "-Xlinker", infoPlist])
            ]
        ),
        .testTarget(name: "NCFTrackCoreTests", dependencies: ["NCFTrackCore"]),
        .testTarget(name: "NCFTrackCLITests", dependencies: ["ncf-track"]),
    ]
)
