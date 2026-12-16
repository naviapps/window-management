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
}

extension String {
  fileprivate func containsImport(_ moduleName: String) -> Bool {
    range(
      of: #"(?m)^\s*import\s+"# + NSRegularExpression.escapedPattern(for: moduleName) + #"\b"#,
      options: .regularExpression
    ) != nil
  }
}
