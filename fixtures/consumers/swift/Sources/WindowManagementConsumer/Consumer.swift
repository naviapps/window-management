import ApplicationServices
import CoreGraphics
import Foundation
import WindowManagement
import WindowManagementMacOS

private struct AcceptanceFailure: Error {
  let message: String
}

private func require(_ condition: Bool, _ message: String) throws {
  guard condition else { throw AcceptanceFailure(message: message) }
}

// Compile the public contracts from the installed package without controlling a live window.
@MainActor
private func checkPublicConformances() {
  func value<T: Codable & Hashable & Sendable>(_: T.Type) {}
  value(DisplayArea.self)
  value(DisplayFallback.self)
  value(DisplayCycleDirection.self)

  func sendable<T: Sendable>(_: T.Type) {}
  sendable(FocusedWindowCommand.self)
  sendable((any DisplayProviding).self)
  sendable((any WindowHitTesting).self)
  sendable((any WindowSnapshotProviding).self)
  sendable((any WindowSnapshotResolving).self)

  let _: any DisplayProviding = AppKitDisplayProvider()
  let _: any WindowHitTesting = WindowHitTester()
  let _: any WindowSnapshotProviding & WindowSnapshotResolving = WindowSnapshotQuery()
  let _: (AXUIElement) -> CGRect? = WindowPlacer.capturedWindowFrame
  let _:
    @MainActor (WindowPlacementRequest, AXUIElement, DisplayFallback)
      throws(CapturedWindowPlacementError) -> Void = WindowPlacer.placeCapturedWindow
  let _: @MainActor (WindowPlacementRequest, DisplayFallback) throws(WindowPlacementError) -> Void =
    WindowPlacer.placeFocusedWindow
  let _: @MainActor (WindowMoveRequest, DisplayFallback) throws(WindowPlacementError) -> Void =
    WindowPlacer.moveFocusedWindow

  for command in [FocusedWindowCommand.close, .minimize, .toggleFullScreen] {
    let _: @MainActor () throws(FocusedWindowCommandError) -> Void = command.perform
  }
}

@main
struct WindowManagementConsumer {
  @MainActor
  static func main() throws {
    checkPublicConformances()
    try require(
      AccessibilityWindowCapture.capture(
        at: .zero, messagingTimeout: 0) == nil,
      "The installed Accessibility capture accepted a zero timeout")
    let original = CGRect(x: 20, y: 30, width: 200, height: 120)
    let area = CGRect(x: 0, y: 20, width: 800, height: 560)
    let savedDisplay = Data(
      #"{"displayIdentifier":7,"frame":[[800,600],[-800,-600]],"visibleFrame":[[800,580],[-800,-560]],"isMain":true}"#
        .utf8)
    let display = try JSONDecoder().decode(Display.self, from: savedDisplay)
    try require(display.visibleFrame == area, "The installed display lost its usable bounds")
    let placement = WindowPlacement.grid(
      columns: 2, rows: 1, column: 1, row: 0, columnSpan: 1, rowSpan: 1)
    let expected = CGRect(x: 400, y: 20, width: 400, height: 560)
    try require(
      WindowPlacementCalculator.frame(for: placement, in: area) == expected,
      "The installed native geometry engine returned another frame")
    let smallest = CGFloat.leastNonzeroMagnitude
    let tinyArea = CGRect(x: 0, y: 0, width: 3 * smallest, height: 7 * smallest)
    let insetFrame = WindowPlacementCalculator.frame(for: .fill, in: tinyArea, inset: 1)
    try require(
      insetFrame.origin == CGPoint(x: 2 * smallest, y: 2 * smallest)
        && insetFrame.size == CGSize(width: 0, height: 4 * smallest),
      "The installed inset failed to collapse the shorter dimension")
    let request = WindowPlacementRequest(placement: placement)
    try require(
      WindowRequestCodec.decodePlacement(WindowRequestCodec.encode(request)) == request,
      "The installed request codec changed a typed placement")
    try require(
      DisplaySelector.index(containing: .init(x: 0, y: 20), in: [display]) == 0,
      "The installed package did not resolve a display point")
    let mirrored = Display(
      displayIdentifier: 9, frame: CGRect(x: -0.0, y: -0.0, width: 800, height: 600),
      visibleFrame: area)
    try require(
      DisplaySelector.display(
        for: .point(.init(x: 10, y: 10)), windowFrame: original, in: [display, mirrored],
        fallback: .none) == display,
      "The installed package did not break a signed-zero display tie by identifier")

    let savedSnapshot = Data(
      #"""
      {"ownerProcessIdentifier":123,"windowIdentifier":42,"ownerBundleIdentifier":"caf\u00e9",
        "frame":[[220,150],[-200,-120]]}
      """#.utf8)
    let snapshot = try JSONDecoder().decode(WindowSnapshot.self, from: savedSnapshot)
    try require(
      snapshot.frame.origin == original.origin && snapshot.contains(original.origin),
      "The installed snapshot did not restore its canonical bounds")
    let filter = WindowSnapshotFilter(
      includedOwnerApplicationIdentifiers: ["caf\u{00e9}"],
      includedOwnerProcessIdentifiers: [123, .min], includedWindowIdentifiers: [42, .max])
    let restored = try WindowSnapshotFilter(jsonData: filter.jsonData)
    let alternate = WindowSnapshot(
      ownerProcessIdentifier: snapshot.ownerProcessIdentifier,
      windowIdentifier: snapshot.windowIdentifier, ownerBundleIdentifier: "cafe\u{0301}",
      frame: snapshot.frame)
    try require(
      restored.includes(snapshot) && !restored.includes(alternate),
      "The installed filter did not preserve the owner identifier's exact UTF-8 bytes")
    try require(
      restored.includedOwnerProcessIdentifiers == [123, .min]
        && restored.includedWindowIdentifiers == [42, .max],
      "The installed filter narrowed shared numeric identifiers")
    do {
      _ = try WindowSnapshotFilter(jsonData: Data(#"{"unknown":true}"#.utf8))
      throw AcceptanceFailure(message: "The filter accepted an unknown JSON field")
    } catch let error as WindowRequestCodecError {
      try require(
        !error.localizedDescription.isEmpty, "The public decode failure has no diagnostic")
    }

    try require(
      WindowRequestResolver.placement(request, windowFrame: original, in: [display]) == expected,
      "The installed resolver lost the planned frame")
    try require(
      WindowRequestResolver.placement(request, windowFrame: original, in: []) == nil,
      "The installed resolver accepted a placement without any display")
    print("Standalone WindowManagement and WindowManagementMacOS acceptance passed.")
  }
}
