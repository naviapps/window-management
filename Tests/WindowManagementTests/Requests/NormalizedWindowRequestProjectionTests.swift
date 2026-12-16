@_spi(ValidatedNativeProjection) import WindowManagement
import XCTest

final class NormalizedWindowRequestProjectionTests: XCTestCase {
  func testProjectsRustCanonicalPlacementRequests() throws {
    let requests: [WindowPlacementRequest] = [
      .init(placement: .fill),
      .init(placement: .fill, display: .main),
      .init(
        placement: .grid(columns: .max, rows: 3, column: 1, row: 2, columnSpan: 2, rowSpan: 1),
        display: .orderedIndex(.max), area: .full, inset: 8),
      .init(
        placement: .centered(widthRatio: 0.7, heightRatio: 0.5),
        display: .displayIdentifier(.max)),
      .init(placement: .fill, display: .point(.init(x: -0.0, y: .leastNonzeroMagnitude))),
    ]
    for request in requests {
      let canonical = try WindowRequestCodec.encode(request)
      let value = try JSONDecoder().decode(Placement.self, from: canonical).value
      XCTAssertEqual(value, request)
      if case .point(let point) = value.display {
        XCTAssertEqual(Double(point.x).bitPattern, (-0.0).bitPattern)
        XCTAssertEqual(Double(point.y).bitPattern, Double.leastNonzeroMagnitude.bitPattern)
      }
    }
  }

  func testProjectsRustCanonicalMovementRequests() throws {
    let requests = [
      WindowMoveRequest(direction: .next),
      WindowMoveRequest(direction: .previous, preservesRelativePosition: false),
    ]
    for request in requests {
      let canonical = try WindowRequestCodec.encode(request)
      XCTAssertEqual(try JSONDecoder().decode(Movement.self, from: canonical).value, request)
    }
  }

  private struct Placement: Decodable {
    let value: WindowPlacementRequest

    init(from decoder: any Decoder) throws {
      value = try WindowPlacementRequest.projectNormalizedRequest(from: decoder)
    }
  }

  private struct Movement: Decodable {
    let value: WindowMoveRequest

    init(from decoder: any Decoder) throws {
      value = try WindowMoveRequest.projectNormalizedRequest(from: decoder)
    }
  }
}
