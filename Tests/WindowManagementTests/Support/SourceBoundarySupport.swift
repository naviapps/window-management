import Foundation
import XCTest

enum SourceBoundarySupport {
  static func repositoryRoot() -> URL {
    URL(fileURLWithPath: #filePath)
      .deletingLastPathComponent()
      .deletingLastPathComponent()
      .deletingLastPathComponent()
      .deletingLastPathComponent()
  }

  static func sourceFiles(relativeRoot: String) throws -> [(url: URL, text: String)] {
    let sourcesURL = repositoryRoot().appendingPathComponent(relativeRoot)
    let fileURLs =
      FileManager.default
      .enumerator(at: sourcesURL, includingPropertiesForKeys: nil)?
      .compactMap { $0 as? URL }
      .filter { $0.pathExtension == "swift" } ?? []

    XCTAssertFalse(fileURLs.isEmpty, "\(relativeRoot) should contain source files.")
    return try fileURLs.map { ($0, try String(contentsOf: $0, encoding: .utf8)) }
  }
}
