import CWindowManagement
import Foundation

extension DisplayTarget: Codable {
  /// Decode using platform-independent native identifier widths and shared normalization.
  public init(from decoder: Decoder) throws {
    self = try WindowJSON.project(from: decoder) {
      try Self(nativeValue: WindowJSON.decode($0, kind: 1).placement_request.display)
    }
  }

  /// Encode a display target using the shared tagged shape.
  public func encode(to encoder: Encoder) throws {
    try WindowJSON.write(
      WindowJSON.data { window_management_display_target_json(nativeValue) }, to: encoder)
  }
}
