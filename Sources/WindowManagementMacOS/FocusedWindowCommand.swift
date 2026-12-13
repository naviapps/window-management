import CWindowManagement

/// Failure to request a focused window command through Accessibility.
public enum FocusedWindowCommandError: Error, Equatable, Sendable {
  case accessibilityPermissionDenied
  case windowUnavailable
  case unsupportedOperation
  case commandFailed
  case invalidArgument
  case unsupportedPlatform
}

/// Commands for the window focused when a request begins.
public enum FocusedWindowCommand: Sendable {
  case close
  case minimize
  case toggleFullScreen

  /// Requests the command without prompting for Accessibility permission.
  /// A successful request can complete asynchronously and the target app controls saving.
  @MainActor
  public func perform() throws(FocusedWindowCommandError) {
    guard window_management_abi_version() == WINDOW_MANAGEMENT_ABI_VERSION
    else { throw .invalidArgument }
    let command =
      switch self {
      case .close: UInt32(WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_CLOSE)
      case .minimize: UInt32(WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_MINIMIZE)
      case .toggleFullScreen: UInt32(WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_TOGGLE_FULL_SCREEN)
      }
    switch window_management_macos_perform_focused_window_command(command) {
    case WindowManagementMacOSFocusedWindowCommandStatus_Success: return
    case WindowManagementMacOSFocusedWindowCommandStatus_AccessibilityPermissionDenied:
      throw .accessibilityPermissionDenied
    case WindowManagementMacOSFocusedWindowCommandStatus_WindowUnavailable: throw .windowUnavailable
    case WindowManagementMacOSFocusedWindowCommandStatus_UnsupportedOperation:
      throw .unsupportedOperation
    case WindowManagementMacOSFocusedWindowCommandStatus_CommandFailed: throw .commandFailed
    case WindowManagementMacOSFocusedWindowCommandStatus_UnsupportedPlatform:
      throw .unsupportedPlatform
    default: throw .invalidArgument
    }
  }
}
