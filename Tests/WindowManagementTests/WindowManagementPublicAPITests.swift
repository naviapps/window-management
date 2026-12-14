import CoreGraphics
import WindowManagement
import XCTest

final class WindowManagementPublicAPITests: XCTestCase {
  func testCoreValueAndGeometryAPIsAreUsableFromPublicImport() {
    let snapshot = publicSnapshot()
    let filter = WindowSnapshotFilter(
      includedOwnerApplicationIdentifiers: ["com.example.app"],
      includedOwnerProcessIdentifiers: [10],
      includedWindowIdentifiers: [20]
    )
    let display = publicDisplay()
    let placement = WindowPlacement.grid(
      columns: 2,
      rows: 1,
      column: 0,
      row: 0,
      columnSpan: 1,
      rowSpan: 1
    )

    XCTAssertEqual(snapshot.ownerBundleIdentifier, "com.example.app")
    XCTAssertTrue(filter.includes(snapshot))
    XCTAssertEqual(display.frame(for: DisplayArea.visible), display.visibleFrame)
    XCTAssertEqual(
      WindowRequestResolver.placement(
        .init(placement: placement, display: .main, area: .full),
        windowFrame: snapshot.frame,
        in: [display]
      ),
      CGRect(x: 0, y: 0, width: 500, height: 800)
    )
    XCTAssertEqual(
      WindowRequestResolver.placement(
        WindowPlacementRequest(placement: placement, display: .main),
        windowFrame: snapshot.frame,
        in: [display]
      ),
      CGRect(x: 0, y: 40, width: 500, height: 720)
    )
  }

  func testHitTestingAndSnapshotContractsAreUsableFromPublicImport() throws {
    let hitSnapshot = publicSnapshot()
    let hit = WindowHitTestResult.hit(hitSnapshot)
    let miss = WindowHitTestResult.miss(WindowHitTestMissReason.noMatchingWindowAtPoint)
    let hitTesting: any WindowHitTesting = PublicHitTesting(result: hit)
    let emptySnapshotProvider: any WindowSnapshotProviding = PublicSnapshotProvider()
    let emptySnapshotResolver: any WindowSnapshotResolving = PublicSnapshotProvider()

    XCTAssertEqual(hit.snapshot, hitSnapshot)
    XCTAssertEqual(miss.missReason, .noMatchingWindowAtPoint)
    XCTAssertEqual(hitTesting.topmost(at: CGPoint(x: 10, y: 10)), hitSnapshot)
    XCTAssertEqual(try emptySnapshotProvider.snapshots(), [])
    XCTAssertNil(try emptySnapshotResolver.snapshot(for: 20))
  }

  func testDocumentationExamplesAreUsableWithoutTestableImport() {
    let display = Display(
      frame: CGRect(x: 0, y: 0, width: 1440, height: 900),
      visibleFrame: CGRect(x: 0, y: 44, width: 1440, height: 812),
      isMain: true
    )
    let request = WindowPlacementRequest(
      placement: .grid(columns: 2, rows: 1, column: 0, row: 0, columnSpan: 1, rowSpan: 1),
      display: .main,
      inset: 8
    )
    let snapshot = WindowSnapshot(
      ownerProcessIdentifier: 42,
      windowIdentifier: 1001,
      ownerName: "Editor",
      ownerBundleIdentifier: "com.example.editor",
      title: "Document",
      frame: CGRect(x: 120, y: 80, width: 900, height: 640),
    )

    XCTAssertEqual(
      WindowRequestResolver.placement(request, windowFrame: .zero, in: [display]),
      CGRect(x: 8, y: 52, width: 712, height: 796))
    XCTAssertEqual(snapshot.ownerBundleIdentifier, "com.example.editor")
  }
}

private func publicSnapshot() -> WindowSnapshot {
  WindowSnapshot(
    ownerProcessIdentifier: 10,
    windowIdentifier: 20,
    ownerName: "Example",
    ownerBundleIdentifier: "com.example.app",
    title: "Main",
    frame: CGRect(x: 10, y: 20, width: 300, height: 200),
  )
}

private func publicDisplay() -> Display {
  Display(
    displayIdentifier: 1,
    frame: CGRect(x: 0, y: 0, width: 1000, height: 800),
    visibleFrame: CGRect(x: 0, y: 40, width: 1000, height: 720),
    isMain: true
  )
}

private struct PublicHitTesting: WindowHitTesting {
  let result: WindowHitTestResult

  func hitTest(at _: CGPoint) -> WindowHitTestResult {
    result
  }
}

private struct PublicSnapshotProvider: WindowSnapshotProviding, WindowSnapshotResolving {
  func snapshots() throws -> [WindowSnapshot] {
    []
  }

  func snapshot(for _: CGWindowID) throws -> WindowSnapshot? {
    nil
  }
}
