import CoreGraphics
import WindowManagement
import XCTest

final class WindowHitTestResultTests: XCTestCase {
  func testHitResultExposesSnapshot() {
    let snapshot = makeSnapshot(windowIdentifier: 1)

    XCTAssertEqual(WindowHitTestResult.hit(snapshot).snapshot, snapshot)
    XCTAssertNil(WindowHitTestResult.miss(.noMatchingWindowAtPoint).snapshot)
  }

  func testMissResultExposesMissReason() {
    let snapshot = makeSnapshot(windowIdentifier: 1)

    XCTAssertNil(WindowHitTestResult.hit(snapshot).missReason)
    XCTAssertEqual(
      WindowHitTestResult.miss(.noMatchingWindowAtPoint).missReason,
      .noMatchingWindowAtPoint
    )
  }

  func testHitTestResultAndMissReasonValueConformance() throws {
    try assertValueConformance(WindowHitTestMissReason.sourceUnavailable)
    try assertValueConformance(WindowHitTestMissReason.noMatchingWindowAtPoint)
    try assertValueConformance(WindowHitTestResult.miss(.sourceUnavailable))
    try assertValueConformance(WindowHitTestResult.hit(makeSnapshot(windowIdentifier: 456)))
    try assertValueConformance(
      WindowHitTestResult.hit(
        WindowSnapshot(
          ownerProcessIdentifier: 10,
          windowIdentifier: 20,
          ownerName: "Example",
          ownerBundleIdentifier: "com.example.app",
          title: "Main",
          frame: CGRect(x: 10, y: 20, width: 300, height: 200),
        )
      )
    )
  }

  private func makeSnapshot(windowIdentifier: UInt32) -> WindowSnapshot {
    WindowSnapshot(
      ownerProcessIdentifier: 123,
      windowIdentifier: windowIdentifier,
      frame: .zero,
    )
  }
}
