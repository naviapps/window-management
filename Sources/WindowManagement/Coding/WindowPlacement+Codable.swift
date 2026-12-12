import CWindowManagement
import Foundation

extension WindowPlacement: Codable {
  /// Decode through the shared Rust placement schema.
  public init(from decoder: Decoder) throws {
    self = try WindowJSON.project(from: decoder) {
      try Self(nativeValue: WindowJSON.decode($0, kind: 0).placement_request.placement)
    }
  }

  /// Encode canonical Rust-normalized values using the shared tagged shape.
  public func encode(to encoder: Encoder) throws {
    try WindowJSON.write(
      WindowJSON.data { window_management_placement_json(nativeValue) }, to: encoder)
  }
}
