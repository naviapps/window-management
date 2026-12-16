import CWindowManagement
import CoreGraphics

/// A reusable normalized window placement request, independent of focus or product policy.
public struct WindowPlacementRequest: Equatable, Hashable, Sendable {
  /// Target geometry.
  public let placement: WindowPlacement
  /// Platform-native display selection rule.
  public let display: DisplayTarget
  /// Full or usable display area.
  public let area: DisplayArea
  /// Finite nonnegative inset.
  public let inset: CGFloat
  /// Creates a request using shared Rust normalization.
  public init(
    placement: WindowPlacement, display: DisplayTarget = .containingWindow,
    area: DisplayArea = .visible, inset: CGFloat = 0
  ) {
    let result = window_management_placement_request_normalize(
      Self.nativeRequest(placement: placement, display: display, area: area, inset: inset))
    precondition(result.code == 0, "Invalid native placement request")
    self.init(nativeValue: result.value)
  }

  init(nativeValue value: WindowManagementPlacementRequest) {
    self.init(
      normalizedPlacement: .init(nativeValue: value.placement),
      display: .init(nativeValue: value.display), area: value.area == 1 ? .full : .visible,
      inset: value.inset)
  }

  init(
    normalizedPlacement: WindowPlacement, display: DisplayTarget, area: DisplayArea, inset: CGFloat
  ) {
    placement = normalizedPlacement
    self.display = display
    self.area = area
    self.inset = inset
  }

  package var nativeValue: WindowManagementPlacementRequest {
    Self.nativeRequest(placement: placement, display: display, area: area, inset: inset)
  }

  private static func nativeRequest(
    placement: WindowPlacement, display: DisplayTarget, area: DisplayArea, inset: CGFloat
  ) -> WindowManagementPlacementRequest {
    .init(
      placement: placement.nativeValue, display: display.nativeValue,
      area: area == .full ? 1 : 0, inset: inset)
  }
}
