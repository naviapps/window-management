import CWindowManagement
import CoreGraphics

extension CGRect {
  package func containsWindowPoint(_ point: CGPoint) -> Bool {
    window_management_rect_contains(nativeRect, point.x, point.y) == 1
  }
  var nativeRect: WindowManagementRect {
    WindowManagementRect(x: origin.x, y: origin.y, width: size.width, height: size.height)
  }
}
extension WindowManagementRect {
  package var cgRect: CGRect { CGRect(x: x, y: y, width: width, height: height) }
}
extension Display {
  fileprivate var nativeDisplay: WindowManagementDisplay {
    .init(
      frame: frame.nativeRect, visible_frame: visibleFrame.nativeRect,
      identifier: UInt64(displayIdentifier ?? 0), has_identifier: displayIdentifier == nil ? 0 : 1,
      is_main: isMain ? 1 : 0)
  }
}

extension Array where Element == Display {
  func withNativeDisplays<Result>(
    _ operation: (UnsafeBufferPointer<WindowManagementDisplay>) -> Result
  ) -> Result {
    withUnsafeTemporaryAllocation(of: WindowManagementDisplay.self, capacity: count) { buffer in
      for (index, display) in enumerated() {
        buffer.initializeElement(at: index, to: display.nativeDisplay)
      }
      defer { buffer.deinitialize() }
      return operation(UnsafeBufferPointer(buffer))
    }
  }
}
