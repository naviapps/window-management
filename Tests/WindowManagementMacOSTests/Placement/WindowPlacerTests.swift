import CoreGraphics
import WindowManagement
import WindowManagementMacOS
import XCTest

@MainActor
final class WindowPlacerTests: XCTestCase {
  func testPlacementAndMovementUseWindowOverlapAcrossADisplayGap() throws {
    let target = WindowTarget.windowIdentifier(12)
    let original = CGRect(x: -250, y: -50, width: 450, height: 100)
    let displays = DisplayProviderStub(displays: [
      .init(
        frame: CGRect(x: 100, y: -100, width: 300, height: 300),
        visibleFrame: CGRect(x: 100, y: -80, width: 300, height: 280)),
      .init(
        frame: CGRect(x: -400, y: -100, width: 200, height: 300),
        visibleFrame: CGRect(x: -400, y: -100, width: 200, height: 300)),
    ])
    let placementFrames = WindowFrameControllerFake(target: target, frame: original)
    let placer = WindowPlacer(frameController: placementFrames, displayProvider: displays)
    try placer.place(.fill, for: target, displayFallback: .none)
    XCTAssertEqual(
      try placementFrames.frame(for: target), CGRect(x: 100, y: -80, width: 300, height: 280))

    let movementFrames = WindowFrameControllerFake(target: target, frame: original)
    let mover = WindowPlacer(frameController: movementFrames, displayProvider: displays)
    try mover.moveToAdjacentDisplay(
      .next, for: target, preservingRelativePosition: false, displayFallback: .none)
    XCTAssertEqual(
      try movementFrames.frame(for: target), CGRect(x: -400, y: 0, width: 200, height: 100))
  }

  func testPlaceUsesVisibleFrameForTarget() throws {
    let target = WindowTarget.windowIdentifier(1)
    let frameController = WindowFrameControllerFake(
      target: target, frame: CGRect(x: 10, y: 10, width: 100, height: 100))
    let displays = DisplayProviderStub.withMenuBarAndDock
    let controller = WindowPlacer(
      frameController: frameController,
      displayProvider: displays
    )

    try controller.place(
      .grid(columns: 2, rows: 1, column: 1, row: 0, columnSpan: 1, rowSpan: 1), for: target)
    XCTAssertEqual(
      try frameController.frame(for: target), CGRect(x: 400, y: 20, width: 400, height: 560))
  }

  func testMoveToAdjacentDisplayPreservesRelativePosition() throws {
    let target = WindowTarget.windowIdentifier(2)
    let frameController = WindowFrameControllerFake(
      target: target, frame: CGRect(x: 100, y: 50, width: 200, height: 100))
    let displays = DisplayProviderStub.sideBySide

    let controller = WindowPlacer(
      frameController: frameController,
      displayProvider: displays
    )

    try controller.moveToAdjacentDisplay(.next, for: target, preservingRelativePosition: true)
    XCTAssertEqual(
      try frameController.frame(for: target), CGRect(x: 900, y: 50, width: 200, height: 100))
  }

  func testPlaceUsesFullDisplayBoundsWhenRequested() throws {
    let target = WindowTarget.windowIdentifier(3)
    let frameController = WindowFrameControllerFake(
      target: target, frame: CGRect(x: 10, y: 10, width: 100, height: 100))
    let displays = DisplayProviderStub.withMenuBarAndDock
    let controller = WindowPlacer(frameController: frameController, displayProvider: displays)

    try controller.place(
      .grid(columns: 2, rows: 1, column: 0, row: 0, columnSpan: 1, rowSpan: 1),
      for: target,
      area: .full
    )

    XCTAssertEqual(
      try frameController.frame(for: target), CGRect(x: 0, y: 0, width: 400, height: 600))
  }

  func testPlaceThrowsBeforeReadingWindowFrameWhenNoDisplaysAreAvailable() throws {
    let target = WindowTarget.windowIdentifier(42)
    let frameController = WindowFrameControllerFake()
    let controller = WindowPlacer(
      frameController: frameController,
      displayProvider: DisplayProviderStub(displays: [])
    )

    XCTAssertThrowsError(
      try controller.place(.fill, for: target)
    ) { error in
      XCTAssertEqual(error as? WindowPlacerError, .displayNotFound(.containingWindow))
    }
    XCTAssertEqual(frameController.frameReadCount, 0)
  }

  func testPlaceDoesNotReadWindowFrameForExplicitDisplayTargets() throws {
    let target = WindowTarget.windowIdentifier(43)
    let frameController = WindowFrameControllerFake(
      target: target, frame: CGRect(x: 0, y: 0, width: 10, height: 10))
    let controller = WindowPlacer(
      frameController: frameController,
      displayProvider: DisplayProviderStub(displays: [
        .init(
          displayIdentifier: 1,
          frame: CGRect(x: 0, y: 0, width: 800, height: 600),
          visibleFrame: CGRect(x: 0, y: 0, width: 800, height: 600),
          isMain: true
        )
      ])
    )

    try controller.place(.fill, for: target, display: .displayIdentifier(1))

    XCTAssertEqual(frameController.frameReadCount, 0)
    XCTAssertEqual(
      try frameController.frame(for: target), CGRect(x: 0, y: 0, width: 800, height: 600))
  }

  func testPlaceThrowsWhenStrictDisplayTargetDoesNotMatch() throws {
    let target = WindowTarget.windowIdentifier(6)
    let original = CGRect(x: 10, y: 10, width: 100, height: 100)
    let frameController = WindowFrameControllerFake(target: target, frame: original)
    let displays = DisplayProviderStub(displays: [
      .init(
        displayIdentifier: 1,
        frame: CGRect(x: 0, y: 0, width: 800, height: 600),
        visibleFrame: CGRect(x: 0, y: 0, width: 800, height: 600)
      )
    ])
    let controller = WindowPlacer(frameController: frameController, displayProvider: displays)

    XCTAssertThrowsError(
      try controller.place(
        .fill,
        for: target,
        display: .displayIdentifier(99),
        displayFallback: .none
      )
    ) { error in
      XCTAssertEqual(error as? WindowPlacerError, .displayNotFound(.displayIdentifier(99)))
    }
    XCTAssertEqual(try frameController.frame(for: target), original)
  }

  func testMoveToAdjacentDisplayCanCenterInsteadOfPreservingRelativePosition() throws {
    let target = WindowTarget.windowIdentifier(5)
    let frameController = WindowFrameControllerFake(
      target: target, frame: CGRect(x: 100, y: 50, width: 200, height: 100))
    let displays = DisplayProviderStub.sideBySide

    let controller = WindowPlacer(frameController: frameController, displayProvider: displays)

    try controller.moveToAdjacentDisplay(.next, for: target, preservingRelativePosition: false)

    XCTAssertEqual(
      try frameController.frame(for: target), CGRect(x: 1100, y: 250, width: 200, height: 100))
  }

  func testMoveToAdjacentDisplayDoesNotWriteWhenWindowIsOnTheOnlyDisplay() throws {
    let target = WindowTarget.windowIdentifier(82)
    let displays = DisplayProviderStub(displays: [
      .init(
        frame: CGRect(x: 0, y: 0, width: 800, height: 600),
        visibleFrame: CGRect(x: 0, y: 25, width: 800, height: 575))
    ])
    for original in [
      CGRect(x: -100, y: 20, width: 950, height: 200),
      CGRect(x: 850, y: 220, width: -950, height: -200),
    ] {
      let frameController = WindowFrameControllerFake(target: target, frame: original)
      let placer = WindowPlacer(frameController: frameController, displayProvider: displays)
      try placer.moveToAdjacentDisplay(.next, for: target, displayFallback: .none)
      try placer.moveToAdjacentDisplay(.previous, for: target, preservingRelativePosition: false)
      XCTAssertEqual(frameController.frameWriteCount, 0)
      XCTAssertEqual(try frameController.frame(for: target), original)
    }
  }

  func testMoveToMirroredDisplayStillWritesTheFrame() throws {
    let target = WindowTarget.windowIdentifier(84)
    let original = CGRect(x: 200, y: 100, width: 200, height: 200)
    let frames = WindowFrameControllerFake(target: target, frame: original)
    let area = CGRect(x: 0, y: 0, width: 1000, height: 600)
    let placer = WindowPlacer(
      frameController: frames,
      displayProvider: DisplayProviderStub(displays: [
        .init(displayIdentifier: 1, frame: area, visibleFrame: area, isMain: true),
        .init(displayIdentifier: 2, frame: area, visibleFrame: area),
      ])
    )
    try placer.moveToAdjacentDisplay(.next, for: target, displayFallback: .none)
    XCTAssertEqual(frames.frameWriteCount, 1)
    XCTAssertEqual(try frames.frame(for: target), original)
  }

  func testMoveReportsAnUnavailableCapturedTargetBeforePlanning() {
    let target = WindowTarget.windowIdentifier(85)
    let area = CGRect(x: 0, y: 0, width: 800, height: 600)
    let frames = WindowFrameControllerFake()
    let placer = WindowPlacer(
      frameController: frames,
      displayProvider: DisplayProviderStub(displays: [.init(frame: area, visibleFrame: area)]))
    XCTAssertThrowsError(try placer.moveToAdjacentDisplay(.next, for: target)) { error in
      guard case WindowFrameControllerFakeError.missingFrame(let missing) = error else {
        return XCTFail("Unexpected capture failure: \(error)")
      }
      XCTAssertEqual(missing, target)
    }
    XCTAssertEqual(frames.frameReadCount, 1)
    XCTAssertEqual(frames.frameWriteCount, 0)
  }

  func testMoveToAdjacentDisplayCanRecoverOffscreenWindowToTheOnlyDisplay() throws {
    let target = WindowTarget.windowIdentifier(83)
    let frameController = WindowFrameControllerFake(
      target: target, frame: CGRect(x: 900, y: 900, width: 100, height: 100))
    let placer = WindowPlacer(
      frameController: frameController,
      displayProvider: DisplayProviderStub.single
    )

    try placer.moveToAdjacentDisplay(.next, for: target, preservingRelativePosition: false)

    XCTAssertEqual(frameController.frameWriteCount, 1)
    XCTAssertEqual(
      try frameController.frame(for: target), CGRect(x: 350, y: 250, width: 100, height: 100))
  }

  func testMoveToAdjacentDisplayThrowsWhenStrictCurrentDisplayDoesNotMatch() throws {
    let target = WindowTarget.windowIdentifier(7)
    let original = CGRect(x: 900, y: 900, width: 100, height: 100)
    let frameController = WindowFrameControllerFake(target: target, frame: original)
    let displays = DisplayProviderStub.single
    let controller = WindowPlacer(frameController: frameController, displayProvider: displays)

    XCTAssertThrowsError(
      try controller.moveToAdjacentDisplay(.next, for: target, displayFallback: .none)
    ) { error in
      XCTAssertEqual(error as? WindowPlacerError, .displayNotFound(.containingWindow))
    }
    XCTAssertEqual(try frameController.frame(for: target), original)
  }

  func testMoveToAdjacentDisplayFallsBackToFirstDisplayWhenCurrentDisplayDoesNotMatch() throws {
    let target = WindowTarget.windowIdentifier(10)
    let frameController = WindowFrameControllerFake(
      target: target, frame: CGRect(x: 900, y: 900, width: 100, height: 100))
    let displays = DisplayProviderStub.sideBySide
    let controller = WindowPlacer(frameController: frameController, displayProvider: displays)

    try controller.moveToAdjacentDisplay(.next, for: target, preservingRelativePosition: false)

    XCTAssertEqual(
      try frameController.frame(for: target), CGRect(x: 1150, y: 250, width: 100, height: 100))
  }

  func testMoveWithNoDisplaysFailsBeforeAccessingTheWindowFrame() throws {
    let target = WindowTarget.windowIdentifier(8)
    let original = CGRect(x: 10, y: 10, width: 100, height: 100)
    let frameController = WindowFrameControllerFake(target: target, frame: original)
    let controller = WindowPlacer(
      frameController: frameController,
      displayProvider: DisplayProviderStub(displays: [])
    )

    XCTAssertThrowsError(
      try controller.moveToAdjacentDisplay(.next, for: target)
    ) { error in
      XCTAssertEqual(error as? WindowPlacerError, .displayNotFound(.containingWindow))
    }
    XCTAssertEqual(frameController.frameReadCount, 0)
    XCTAssertEqual(frameController.frameWriteCount, 0)
    XCTAssertEqual(try frameController.frame(for: target), original)
  }

}

@MainActor
private final class WindowFrameControllerFake: WindowFrameControlling {
  private let target: WindowTarget?
  private var currentFrame: CGRect
  private(set) var frameReadCount = 0
  private(set) var frameWriteCount = 0

  init(target: WindowTarget? = nil, frame: CGRect = .zero) {
    self.target = target
    currentFrame = frame
  }

  func frame(for target: WindowTarget) throws -> CGRect {
    frameReadCount += 1
    guard target == self.target else {
      throw WindowFrameControllerFakeError.missingFrame(target)
    }
    return currentFrame
  }

  func setFrame(_ frame: CGRect, for target: WindowTarget) throws {
    frameWriteCount += 1
    guard target == self.target else {
      throw WindowFrameControllerFakeError.missingFrame(target)
    }
    currentFrame = frame
  }
}

private enum WindowFrameControllerFakeError: Error {
  case missingFrame(WindowTarget)
}

extension DisplayProviderStub {
  private static let primaryFrame = CGRect(x: 0, y: 0, width: 800, height: 600)
  private static let adjacentFrame = CGRect(x: 800, y: 0, width: 800, height: 600)
  private static let primaryDisplay = Display(frame: primaryFrame, visibleFrame: primaryFrame)

  fileprivate static let single = Self(displays: [primaryDisplay])
  fileprivate static let sideBySide = Self(displays: [
    primaryDisplay,
    .init(frame: adjacentFrame, visibleFrame: adjacentFrame),
  ])
  fileprivate static let withMenuBarAndDock = Self(displays: [
    .init(
      frame: primaryFrame,
      visibleFrame: CGRect(x: 0, y: 20, width: 800, height: 560),
      isMain: true)
  ])
}
