// swift-tools-version: 6.3
import PackageDescription

let frameworkRelease = "https://github.com/naviapps/window-management/releases/download/v0.1.0"
let frameworkModule = "CWindowManagement"
let nativeFramework: Target =
  Context.environment["SDK_TOOLING_LOCAL_FRAMEWORKS"] == "1"
  ? .binaryTarget(name: frameworkModule, path: "Artifacts/\(frameworkModule).xcframework")
  : .binaryTarget(
    name: frameworkModule,
    url: "\(frameworkRelease)/\(frameworkModule).xcframework.zip",
    checksum: "8d40f344c97747c654af16840f5ec8960c4747a4bba287dfba9a6c601de1a315")

let package = Package(
  name: "WindowManagement",
  platforms: [.macOS(.v26)],
  products: [
    .library(name: "WindowManagement", targets: ["WindowManagement"]),
    .library(name: "WindowManagementMacOS", targets: ["WindowManagementMacOS"]),
  ],
  targets: [
    nativeFramework,
    .target(name: "WindowManagement", dependencies: ["CWindowManagement"]),
    .target(
      name: "WindowManagementMacOS", dependencies: ["CWindowManagement", "WindowManagement"]),
    .testTarget(name: "WindowManagementTests", dependencies: ["WindowManagement"]),
    .testTarget(
      name: "WindowManagementMacOSTests",
      dependencies: ["WindowManagementMacOS", "WindowManagement"]),
  ]
)
