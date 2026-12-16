// swift-tools-version: 6.3
import PackageDescription

let package = Package(
  name: "WindowManagement",
  platforms: [.macOS(.v26)],
  products: [.library(name: "WindowManagement", targets: ["WindowManagement"])],
  targets: [
    .binaryTarget(name: "CWindowManagement", path: "Artifacts/CWindowManagement.xcframework"),
    .target(name: "WindowManagement", dependencies: ["CWindowManagement"]),
    .testTarget(name: "WindowManagementTests", dependencies: ["WindowManagement"]),
    .testTarget(name: "WindowManagementRuntimeTests", dependencies: ["CWindowManagement"]),
  ]
)
