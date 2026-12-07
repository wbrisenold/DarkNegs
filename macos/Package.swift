// swift-tools-version: 5.9
import Foundation
import PackageDescription

// The Command Line Tools on the build host ship Swift Testing but not XCTest.
// The older XCTest target stays in place for a full Xcode toolchain; this opt-in
// lets the focused Statistics suite run here without pretending to compile it.
let statsOnly = ProcessInfo.processInfo.environment["NEGS_STATS_ONLY"] == "1"

var targets: [Target] = [
    .executableTarget(name: "NegsApp", dependencies: ["Sparkle"],
                      linkerSettings: [.linkedFramework("CoreML"), .linkedFramework("CoreImage"),
                                       .unsafeFlags(["-Xlinker", "-rpath", "-Xlinker", "@executable_path/../Frameworks"])]),
]
if !statsOnly {
    targets.append(.testTarget(name: "NegsTests", dependencies: ["NegsApp"]))
}
targets.append(.testTarget(name: "NegsStatsTests", dependencies: ["NegsApp"]))

let package = Package(
    name: "Negs",
    platforms: [.macOS(.v14)],
    products: [.executable(name: "NegsApp", targets: ["NegsApp"])],
    dependencies: [.package(url: "https://github.com/sparkle-project/Sparkle", exact: "2.10.0")],
    targets: targets
)
