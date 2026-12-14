import Foundation
import XCTest

final class WindowManagementSourceBoundaryTests: XCTestCase {
  func testLiveWindowQueryingStaysOutOfCoreWindowManagementSources() throws {
    let sources = try SourceBoundarySupport.sourceFiles(
      relativeRoot: "Sources/WindowManagement")
    let sourceText = sources.map(\.text).joined(separator: "\n")
    for platformImport in ["AppKit", "ApplicationServices", "Cocoa"] {
      XCTAssertFalse(
        sourceText.containsImport(platformImport),
        "\(platformImport) belongs to platform adapters or host code."
      )
    }
    XCTAssertFalse(
      sourceText.contains("CGWindowList"),
      "Live window querying belongs to platform adapters or host code."
    )
  }

  func testMacOSSourceBoundaries() throws {
    let sources = try SourceBoundarySupport.sourceFiles(
      relativeRoot: "Sources/WindowManagementMacOS")
    let sourceText = sources.map(\.text).joined(separator: "\n")
    XCTAssertFalse(
      sourceText.containsImport("AppKit"), "The Rust macOS adapter owns AppKit integration.")

    let internalTypes = [
      "NativeWindowList",
      "WindowListProviding",
      "WindowListRequest",
    ]

    for internalType in internalTypes {
      XCTAssertFalse(
        containsPublicDeclaration(named: internalType, in: sourceText),
        "\(internalType) is internal to the native adapter."
      )
    }
    XCTAssertFalse(
      sourceText.contains("@usableFromInline"),
      "WindowManagementMacOS should not create semi-public inlinable seams."
    )
    XCTAssertFalse(
      sourceText.contains("@_spi"),
      "WindowManagementMacOS should not expose SPI as a compatibility seam."
    )
  }

  private func containsPublicDeclaration(named typeName: String, in source: String) -> Bool {
    let pattern =
      #"^\s*(?:@[\w.]+(?:\([^)]*\))?\s*)*(?:public|open)\s+(?:actor|class|enum|final\s+class|protocol|struct|typealias)\s+"#
      + NSRegularExpression.escapedPattern(for: typeName)
      + #"\b"#

    return source.split(separator: "\n").contains { line in
      line.range(of: pattern, options: .regularExpression) != nil
    }
  }

}

extension String {
  fileprivate func containsImport(_ moduleName: String) -> Bool {
    range(
      of: #"(?m)^\s*import\s+"# + NSRegularExpression.escapedPattern(for: moduleName) + #"\b"#,
      options: .regularExpression
    ) != nil
  }
}
