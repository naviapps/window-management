import CoreGraphics
import WindowManagement
import XCTest

final class WindowPlacementTests: XCTestCase {
  func testWindowPlacementValueConformance() throws {
    let placements: [WindowPlacement] = [
      .fill,
      .grid(columns: 3, rows: 2, column: 1, row: 0, columnSpan: 2, rowSpan: 1),
      .centered(widthRatio: 0.5, heightRatio: 0.5),
    ]

    for placement in placements {
      try assertValueConformance(placement)
    }
  }
}
