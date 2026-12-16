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

  /// Projects a placement request from canonical JSON produced by the matching Rust codec.
  /// Pass the decoder for the request value itself. For original input bytes, use
  /// `WindowRequestCodec.decodePlacement(_:)`.
  @_spi(ValidatedNativeProjection)
  public static func projectNormalizedRequest(from decoder: any Decoder) throws -> Self {
    let fields = try decoder.container(keyedBy: CodingKeys.self)
    return try Self(
      normalizedPlacement: fields.decode(PlacementProjection.self, forKey: .placement).value,
      display: fields.decode(DisplayProjection.self, forKey: .screen).value,
      area: fields.decode(DisplayArea.self, forKey: .area),
      inset: CGFloat(fields.decode(Double.self, forKey: .inset)))
  }

  private enum CodingKeys: String, CodingKey { case placement, screen, area, inset }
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

  /// Projects a movement request from canonical JSON produced by the matching Rust codec.
  /// Pass the decoder for the request value itself. For original input bytes, use
  /// `WindowRequestCodec.decodeMovement(_:)`.
  @_spi(ValidatedNativeProjection)
  public static func projectNormalizedRequest(from decoder: any Decoder) throws -> Self {
    let fields = try decoder.container(keyedBy: CodingKeys.self)
    return try Self(
      direction: fields.decode(DisplayCycleDirection.self, forKey: .direction),
      preservesRelativePosition: fields.decode(Bool.self, forKey: .preservesRelativePosition))
  }

  private enum CodingKeys: String, CodingKey { case direction, preservesRelativePosition }
}

private struct PlacementProjection: Decodable {
  let value: WindowPlacement

  private enum CodingKeys: String, CodingKey {
    case kind, columns, rows, column, row, columnSpan, rowSpan, widthRatio, heightRatio
  }

  private enum Kind: String, Decodable { case fill, grid, centered }

  init(from decoder: any Decoder) throws {
    let fields = try decoder.container(keyedBy: CodingKeys.self)
    switch try fields.decode(Kind.self, forKey: .kind) {
    case .fill:
      value = .fill
    case .grid:
      value = try .grid(
        columns: fields.decode(Int.self, forKey: .columns),
        rows: fields.decode(Int.self, forKey: .rows),
        column: fields.decode(Int.self, forKey: .column),
        row: fields.decode(Int.self, forKey: .row),
        columnSpan: fields.decode(Int.self, forKey: .columnSpan),
        rowSpan: fields.decode(Int.self, forKey: .rowSpan))
    case .centered:
      value = try .centered(
        widthRatio: CGFloat(fields.decode(Double.self, forKey: .widthRatio)),
        heightRatio: CGFloat(fields.decode(Double.self, forKey: .heightRatio)))
    }
  }
}

private struct DisplayProjection: Decodable {
  let value: DisplayTarget

  private enum CodingKeys: String, CodingKey { case kind, x, y, displayIdentifier, orderedIndex }

  private enum Kind: String, Decodable {
    case main, point
    case containingWindow = "containing-window"
    case displayIdentifier = "display-identifier"
    case orderedIndex = "ordered-index"
  }

  init(from decoder: any Decoder) throws {
    let fields = try decoder.container(keyedBy: CodingKeys.self)
    switch try fields.decode(Kind.self, forKey: .kind) {
    case .main:
      value = .main
    case .containingWindow:
      value = .containingWindow
    case .point:
      value = try .point(
        .init(
          x: CGFloat(fields.decode(Double.self, forKey: .x)),
          y: CGFloat(fields.decode(Double.self, forKey: .y))))
    case .displayIdentifier:
      value = try .displayIdentifier(fields.decode(UInt64.self, forKey: .displayIdentifier))
    case .orderedIndex:
      value = try .orderedIndex(fields.decode(Int.self, forKey: .orderedIndex))
    }
  }
}
