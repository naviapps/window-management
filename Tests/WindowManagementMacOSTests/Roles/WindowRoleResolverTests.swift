import ApplicationServices
import XCTest

@testable import WindowManagementMacOS

final class WindowRoleResolverTests: XCTestCase {
  func testResolveClassifiesKnownWindowRoles() {
    let resolver = WindowRoleResolver()
    let cases: [(role: String, subrole: String?, expected: WindowRole)] = [
      (kAXWindowRole, nil, .standard),
      (kAXWindowRole, kAXStandardWindowSubrole, .standard),
      (kAXWindowRole, kAXDialogSubrole, .dialog),
      (kAXSheetRole, nil, .sheet),
      (kAXSheetRole, kAXDialogSubrole, .sheet),
      ("AXPanel", nil, .panel),
      (kAXWindowRole, kAXFloatingWindowSubrole, .panel),
      (kAXWindowRole, kAXSystemFloatingWindowSubrole, .panel),
      (kAXPopoverRole, nil, .popover),
      (kAXPopoverRole, kAXDialogSubrole, .popover),
      (kAXWindowRole, kAXSystemDialogSubrole, .systemDialog),
    ]

    for (role, subrole, expected) in cases {
      XCTAssertEqual(
        resolver.resolve(accessibilityRole: role, accessibilitySubrole: subrole),
        expected, "Role \(role), subrole \(String(describing: subrole))")
    }
  }

  func testResolvePreservesUnclassifiedMetadata() {
    let resolver = WindowRoleResolver()
    let cases: [(role: String?, subrole: String?)] = [
      (nil, kAXDialogSubrole),
      ("Custom", "Other"),
      (kAXDialogSubrole, nil),
      (kAXWindowRole, "AXUtilityWindow"),
      ("CustomRole", kAXDialogSubrole),
      (nil, nil),
    ]

    for (role, subrole) in cases {
      XCTAssertEqual(
        resolver.resolve(accessibilityRole: role, accessibilitySubrole: subrole),
        .unclassified(accessibilityRole: role, accessibilitySubrole: subrole))
    }
  }
}
