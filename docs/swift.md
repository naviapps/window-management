<a name="swift-window-values-geometry-and-requests"></a>

# Swift window requests and JSON codecs

Use `WindowPlacementRequest` to describe placement and `WindowMoveRequest` to
describe movement to an adjacent display. Both use the Rust request contract and
conform to `Codable`, `Hashable` and `Sendable`.

```swift
import WindowManagement

let placement = WindowPlacementRequest(
  placement: .grid(columns: 2, rows: 1, column: 0, row: 0, columnSpan: 1, rowSpan: 1),
  display: .main,
  inset: 8
)
let data = try WindowRequestCodec.encode(placement)
let restored = try WindowRequestCodec.decodePlacement(data)

let movement = WindowMoveRequest(direction: .next)
```

Placement defaults to the display containing the window, the visible display
area and zero inset. The JSON key for `display` is `screen`. Request construction
normalizes negative or nonfinite insets, nonfinite point coordinates and negative
ordered indexes to zero. Movement preserves relative position by default.

Use `WindowRequestCodec.decodePlacement(_:)` or `decodeMovement(_:)` for original
JSON bytes. Rust rejects duplicate keys, unknown fields and explicit nulls and
encodes normalized requests. Request round trips preserve finite point
coordinates, including signed zero. A nested `Codable` decoder may already have
consumed duplicate keys before decoding the request.

For frame calculations, display selection and snapshot filters, use the
[portable Rust and C APIs](../README.md#portable-geometry-and-filters). For live
window queries, hit testing and control, see the [macOS Rust and C APIs](swift-macos.md)
and [Windows behavior](../README.md#windows-behavior).
