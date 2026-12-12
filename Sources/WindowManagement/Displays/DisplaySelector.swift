import CWindowManagement
import CoreGraphics

/// Stable Rust-owned display ordering and explicit target/fallback resolution.
public enum DisplaySelector {
  /// Orders by minimum x, minimum y, dimensions and optional display identifier, retaining ties.
  public static func orderedDisplays(from displays: [Display]) -> [Display] {
    displays.withNativeDisplays { data in
      withUnsafeTemporaryAllocation(of: Int.self, capacity: data.count) { indices in
        let written = window_management_display_order(
          data.baseAddress, data.count, indices.baseAddress, indices.count)
        precondition(written == indices.count, "Invalid native display order")
        return indices.map { displays[$0] }
      }
    }
  }
  /// Returns a selected display, defaulting to the first ordered display when no target matches.
  /// Pass `DisplayFallback.none` to reject an unmatched target.
  /// Containing-window selection uses greatest positive overlap with full display bounds;
  /// equal areas prefer center containment, then stable order. Zero-sized windows use the center.
  public static func display(
    for target: DisplayTarget, windowFrame: CGRect, in displays: [Display],
    fallback: DisplayFallback = .firstDisplay
  ) -> Display? {
    let query = target.nativeValue
    let selected = displays.withNativeDisplays {
      window_management_display_select(
        $0.baseAddress, $0.count, query.kind, windowFrame.nativeRect, query.x, query.y,
        query.identifier, query.index, fallback.nativeValue)
    }
    return selected < 0 ? nil : displays[Int(selected)]
  }
  /// Returns an ordered display index containing a point; maximum edges are excluded.
  public static func index(containing point: CGPoint, in displays: [Display]) -> Int? {
    let selected = displays.withNativeDisplays {
      window_management_display_index_containing_point($0.baseAddress, $0.count, point.x, point.y)
    }
    return selected < 0 ? nil : Int(selected)
  }
  /// Wraps a signed starting index in either direction; empty/negative counts return `nil`.
  public static func adjacentIndex(
    from index: Int, direction: DisplayCycleDirection, displayCount: Int
  ) -> Int? {
    let result = window_management_display_adjacent(
      Int64(index), direction.nativeValue, Int64(displayCount))
    return result < 0 ? nil : Int(result)
  }
}
