import ApplicationServices

struct WindowRoleResolver: Sendable {
  func resolve(accessibilityRole: String?, accessibilitySubrole: String?) -> WindowRole {
    switch (accessibilityRole, accessibilitySubrole) {
    case ("AXPanel", _), (kAXWindowRole, kAXFloatingWindowSubrole),
      (kAXWindowRole, kAXSystemFloatingWindowSubrole):
      .panel
    case (kAXPopoverRole, _):
      .popover
    case (kAXSheetRole, _):
      .sheet
    case (kAXWindowRole, nil), (kAXWindowRole, kAXStandardWindowSubrole):
      .standard
    case (kAXWindowRole, kAXDialogSubrole):
      .dialog
    case (kAXWindowRole, kAXSystemDialogSubrole):
      .systemDialog
    default:
      .unclassified(
        accessibilityRole: accessibilityRole,
        accessibilitySubrole: accessibilitySubrole)
    }
  }
}
