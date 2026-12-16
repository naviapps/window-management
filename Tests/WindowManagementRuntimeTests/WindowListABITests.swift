import CWindowManagement
import CoreGraphics
import Foundation
import XCTest

final class WindowListABITests: XCTestCase {
  func testSnapshotsCopyExactMetadataAndDistinguishAbsentText() throws {
    let owner = "窓 Café"
    let title = "編集\u{0}e\u{301} 👩🏽‍💻"
    let identifier = "app.編輯.e\u{301}"
    let bundle = identifier as CFString
    let common: [String: Any] = [
      kCGWindowLayer as String: 0,
      kCGWindowBounds as String: CGRect(x: 0, y: 0, width: 100, height: 100)
        .dictionaryRepresentation,
    ]
    var first = common
    first[kCGWindowNumber as String] = 456
    first[kCGWindowOwnerPID as String] = 123
    first[kCGWindowOwnerName as String] = owner
    first[kCGWindowName as String] = title
    var second = common
    second[kCGWindowNumber as String] = 321
    second[kCGWindowOwnerPID as String] = 789
    second[kCGWindowOwnerName as String] = ""
    let source = [first as NSDictionary, second as NSDictionary] as CFArray

    let metadata: [[Data?]] = try withExtendedLifetime((source, bundle)) {
      let selection = WindowManagementMacOSWindowSelection(
        selection: 0, target_window_identifier: 0, x: 0, y: 0)
      var level: CGWindowLevel = 0
      let result = window_management_macos_copy_default_window_list(
        selection, nil, &level, 1, Unmanaged.passUnretained(source).toOpaque(),
        Unmanaged.passUnretained(bundle).toOpaque(),
        { context, pid in
          guard pid == 123, let context else { return nil }
          return UnsafeRawPointer(Unmanaged<CFString>.fromOpaque(context).retain().toOpaque())
        }, nil)
      defer { window_management_macos_window_snapshots_destroy(result.snapshots) }
      XCTAssertEqual(result.status, WindowManagementMacOSWindowListStatus_Success)
      XCTAssertEqual(result.count, 2)
      let snapshots = try XCTUnwrap(result.snapshots)
      return (0..<result.count).map { index in
        var view = WindowManagementMacOSWindowSnapshotView()
        XCTAssertEqual(window_management_macos_window_snapshot_at(snapshots, index, &view), 1)
        return [view.owner_name, view.title, view.owner_bundle_identifier].map { text in
          text.data.map { Data(bytes: $0, count: text.length) }
        }
      }
    }
    XCTAssertEqual(
      metadata, [[Data(owner.utf8), Data(title.utf8), Data(identifier.utf8)], [Data(), nil, nil]])
  }
}
