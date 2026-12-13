import ApplicationServices
import CWindowManagement

/// Finds the live Accessibility window under a point on the caller's thread.
public enum AccessibilityWindowCapture {
  /// Uses Accessibility coordinates and sets the timeout on the queried elements.
  /// The callbacks run only during the call. A pending AX query can outlast the
  /// caller's deadline. An excluded PID of zero leaves all owners eligible.
  public static func capture(
    at point: CGPoint,
    excludingProcessIdentifier excludedPID: pid_t = 0,
    messagingTimeout: Float,
    shouldContinue: @escaping () -> Bool = { true },
    acceptsOwner: @escaping (pid_t) -> Bool = { _ in true }
  ) -> (element: AXUIElement, processIdentifier: pid_t)? {
    guard window_management_abi_version() == WINDOW_MANAGEMENT_ABI_VERSION else { return nil }
    let policy = Policy(shouldContinue: shouldContinue, acceptsOwner: acceptsOwner)
    let result = withExtendedLifetime(policy) {
      window_management_macos_capture_window(
        point.x, point.y, excludedPID, messagingTimeout,
        UnsafeRawPointer(Unmanaged.passUnretained(policy).toOpaque()),
        { context in
          guard let context else { return 0 }
          return Unmanaged<Policy>.fromOpaque(context).takeUnretainedValue().shouldContinue()
            ? 1 : 0
        },
        { context, pid in
          guard let context else { return 0 }
          return Unmanaged<Policy>.fromOpaque(context).takeUnretainedValue().acceptsOwner(pid)
            ? 1 : 0
        })
    }
    guard let window = result.window else { return nil }
    return (
      Unmanaged<AXUIElement>.fromOpaque(window).takeRetainedValue(), result.process_identifier
    )
  }

  private final class Policy {
    let shouldContinue: () -> Bool
    let acceptsOwner: (pid_t) -> Bool

    init(shouldContinue: @escaping () -> Bool, acceptsOwner: @escaping (pid_t) -> Bool) {
      self.shouldContinue = shouldContinue
      self.acceptsOwner = acceptsOwner
    }
  }
}
