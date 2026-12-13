import ApplicationServices
import CoreGraphics
import WindowManagement
import WindowManagementMacOS
import XCTest

@MainActor
final class WindowManagementMacOSPublicAPITests: XCTestCase {
  func testNativeWindowControlIsUsableFromPublicImport() {
    let _:
      @MainActor (WindowPlacementRequest, DisplayFallback) throws(WindowPlacementError)
        -> Void = WindowPlacer.placeFocusedWindow
    let _:
      @MainActor (WindowMoveRequest, DisplayFallback) throws(WindowPlacementError)
        -> Void = WindowPlacer.moveFocusedWindow
    let _: @MainActor () throws(FocusedWindowCommandError) -> Void =
      FocusedWindowCommand.close.perform
    let _: (AXUIElement) -> CGRect? = WindowPlacer.capturedWindowFrame
    let _:
      @MainActor (WindowPlacementRequest, AXUIElement, DisplayFallback)
        throws(CapturedWindowPlacementError) -> Void = WindowPlacer.placeCapturedWindow

    assertSendableValue(FocusedWindowCommand.minimize)
    assertSendableValue(FocusedWindowCommand.toggleFullScreen)
  }

  func testAccessibilityCaptureRejectsAnInvalidPointBeforeInvokingEitherCallback() {
    XCTAssertNil(
      AccessibilityWindowCapture.capture(
        at: CGPoint(x: CGFloat.nan, y: 0), messagingTimeout: 0.016,
        shouldContinue: {
          XCTFail("Unexpected deadline query")
          return true
        },
        acceptsOwner: { _ in
          XCTFail("Unexpected owner query")
          return true
        }))
  }

  func testAppKitHitTestingAndSnapshotQueriesAreUsableFromPublicImport() {
    let defaultHitTester: any WindowHitTesting = WindowHitTester()
    let configuredHitTester: any WindowHitTesting = WindowHitTester(
      pointTransform: { $0 },
      filter: WindowSnapshotFilter(includedOwnerApplicationIdentifiers: ["com.example.app"])
    )
    let levelsHitTester = WindowHitTester(
      windowLevels: [CGWindowLevelForKey(.normalWindow), CGWindowLevelForKey(.floatingWindow)]
    )
    let ownerBundleIdentifierProvider: any WindowOwnerBundleIdentifierProviding =
      PublicOwnerBundleIdentifierProvider(bundleIdentifier: "com.example.app")
    let query = WindowSnapshotQuery(
      ownerBundleIdentifierProvider: ownerBundleIdentifierProvider,
      filter: WindowSnapshotFilter(includedOwnerApplicationIdentifiers: ["com.example.app"]),
      limit: WindowSnapshotQueryLimit.topmostMatchingWindow
    )
    let snapshots: () throws -> [WindowSnapshot] = query.snapshots
    let snapshot: (CGWindowID) throws -> WindowSnapshot? = query.snapshot(for:)

    XCTAssertNotNil(defaultHitTester)
    XCTAssertNotNil(configuredHitTester)
    assertSendableValue(levelsHitTester)
    assertSendableValue(query)
    withExtendedLifetime(snapshots) {}
    withExtendedLifetime(snapshot) {}
    XCTAssertEqual(WindowSnapshotQueryError.windowListUnavailable, .windowListUnavailable)
    XCTAssertNotNil(NSRunningApplicationBundleIdentifierProvider())
    XCTAssertNotNil(AppKitDisplayProvider())
  }

  func testPublicQueryValueConformances() throws {
    try assertValueConformance(
      WindowSnapshotQueryLimit.self,
      WindowSnapshotQueryLimit.allMatchingWindows
    )
    assertSendableValue(WindowSnapshotQueryError.windowListUnavailable)
    assertSendable((any WindowOwnerBundleIdentifierProviding).self)
  }
}

private struct PublicOwnerBundleIdentifierProvider: WindowOwnerBundleIdentifierProviding {
  let bundleIdentifierValue: String?

  init(bundleIdentifier: String?) {
    bundleIdentifierValue = bundleIdentifier
  }

  func bundleIdentifier(forProcessIdentifier _: pid_t) -> String? {
    bundleIdentifierValue
  }
}
