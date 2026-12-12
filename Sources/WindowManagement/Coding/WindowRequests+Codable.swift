import Foundation

extension WindowPlacementRequest: Codable {
  /// Decode the Rust-normalized request, including its storage defaults.
  public init(from decoder: Decoder) throws {
    self = try WindowJSON.project(from: decoder, WindowRequestCodec.decodePlacement)
  }

  /// Encode the shared request contract.
  public func encode(to encoder: Encoder) throws {
    try WindowJSON.write(WindowRequestCodec.encode(self), to: encoder)
  }
}
extension WindowMoveRequest: Codable {
  /// Decode the shared movement contract and relative-position default.
  public init(from decoder: Decoder) throws {
    self = try WindowJSON.project(from: decoder, WindowRequestCodec.decodeMovement)
  }

  /// Encode the shared movement contract.
  public func encode(to encoder: Encoder) throws {
    try WindowJSON.write(WindowRequestCodec.encode(self), to: encoder)
  }
}
