import Foundation
import WindowManagement

private struct AcceptanceFailure: Error {
  let message: String
}

private func require(_ condition: Bool, _ message: String) throws {
  guard condition else { throw AcceptanceFailure(message: message) }
}

private func checkPublicConformances() {
  func value<T: Codable & Hashable & Sendable>(_: T.Type) {}
  value(WindowPlacement.self)
  value(DisplayTarget.self)
  value(DisplayArea.self)
  value(DisplayCycleDirection.self)
  value(WindowPlacementRequest.self)
  value(WindowMoveRequest.self)
}

@main
struct WindowManagementConsumer {
  static func main() throws {
    checkPublicConformances()
    let placement = WindowPlacementRequest(
      placement: .grid(columns: 2, rows: 1, column: 1, row: 0, columnSpan: 1, rowSpan: 1),
      display: .displayIdentifier(.max), area: .full, inset: 8)
    try require(
      WindowRequestCodec.decodePlacement(WindowRequestCodec.encode(placement)) == placement,
      "The installed codec changed a placement request")
    try require(
      JSONDecoder().decode(WindowPlacementRequest.self, from: JSONEncoder().encode(placement))
        == placement,
      "Codable changed a placement request")

    let movement = WindowMoveRequest(direction: .previous, preservesRelativePosition: false)
    try require(
      WindowRequestCodec.decodeMovement(WindowRequestCodec.encode(movement)) == movement,
      "The installed codec changed a movement request")
    try require(
      JSONDecoder().decode(WindowMoveRequest.self, from: JSONEncoder().encode(movement))
        == movement,
      "Codable changed a movement request")

    let duplicate = Data(#"{"placement":{"kind":"fill"},"inset":1,"inset":2}"#.utf8)
    do {
      _ = try WindowRequestCodec.decodePlacement(duplicate)
      throw AcceptanceFailure(message: "The installed codec accepted a duplicate JSON key")
    } catch let error as WindowRequestCodecError {
      try require(
        !error.localizedDescription.isEmpty, "The public decode failure has no diagnostic")
    }

    print("Standalone WindowManagement acceptance passed.")
  }
}
