import ApplicationServices
import CWindowManagement
import WindowManagement

/// Failure to place or move an Accessibility window.
public enum WindowPlacementError: Error, Equatable, Sendable {
  case accessibilityPermissionDenied
  case windowUnavailable
  case displayNotFound
  case frameNotWritable
  case invalidArgument
  case unsupportedPlatform
}

/// Failure to place a caller-supplied Accessibility window.
public typealias CapturedWindowPlacementError = WindowPlacementError

/// Places live macOS windows through the native Rust Accessibility implementation.
@MainActor
public enum WindowPlacer {
  /// Places the window focused when the request begins. Explicit display targets
  /// require no current frame read.
  public static func placeFocusedWindow(
    _ request: WindowPlacementRequest, displayFallback: DisplayFallback = .firstDisplay
  ) throws(WindowPlacementError) {
    try requireABI()
    try check(
      window_management_macos_place_focused_window(request.nativeValue, displayFallback.nativeValue)
    )
  }

  /// Moves the window focused when the request begins to an adjacent ordered display.
  public static func moveFocusedWindow(
    _ request: WindowMoveRequest, displayFallback: DisplayFallback = .firstDisplay
  ) throws(WindowPlacementError) {
    try requireABI()
    try check(
      window_management_macos_move_focused_window(request.nativeValue, displayFallback.nativeValue))
  }

  /// Reads a live Accessibility window's frame using its current messaging timeout.
  ///
  /// Returns nil if the frame is unavailable or does not have finite coordinates
  /// and positive dimensions. The read neither selects nor modifies a window.
  public nonisolated static func capturedWindowFrame(_ window: AXUIElement) -> CGRect? {
    guard window_management_abi_version() == WINDOW_MANAGEMENT_ABI_VERSION else { return nil }
    let result = withExtendedLifetime(window) {
      window_management_macos_captured_window_frame(Unmanaged.passUnretained(window).toOpaque())
    }
    return result.code == 0 ? result.frame.cgRect : nil
  }

  /// Places the supplied Accessibility window without resolving the current focus.
  ///
  /// The native call borrows the element until it returns and sets its messaging
  /// timeout to 0.2 seconds. Only changed position or size attributes are written.
  public static func placeCapturedWindow(
    _ request: WindowPlacementRequest, on window: AXUIElement,
    displayFallback: DisplayFallback = .none
  ) throws(CapturedWindowPlacementError) {
    try requireABI()
    let status = withExtendedLifetime(window) {
      window_management_macos_place_window(
        request.nativeValue, Unmanaged.passUnretained(window).toOpaque(),
        displayFallback.nativeValue)
    }
    try check(status)
  }

  private static func requireABI() throws(WindowPlacementError) {
    guard window_management_abi_version() == WINDOW_MANAGEMENT_ABI_VERSION
    else { throw .invalidArgument }
  }

  private static func check(_ status: WindowManagementMacOSPlacementStatus)
    throws(WindowPlacementError)
  {
    switch status {
    case WindowManagementMacOSPlacementStatus_Success: return
    case WindowManagementMacOSPlacementStatus_AccessibilityPermissionDenied:
      throw .accessibilityPermissionDenied
    case WindowManagementMacOSPlacementStatus_WindowUnavailable: throw .windowUnavailable
    case WindowManagementMacOSPlacementStatus_DisplayNotFound: throw .displayNotFound
    case WindowManagementMacOSPlacementStatus_FrameNotWritable: throw .frameNotWritable
    case WindowManagementMacOSPlacementStatus_UnsupportedPlatform: throw .unsupportedPlatform
    default: throw .invalidArgument
    }
  }
}
