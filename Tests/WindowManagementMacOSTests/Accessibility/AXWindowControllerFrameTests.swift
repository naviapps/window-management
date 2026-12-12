import ApplicationServices
import CoreGraphics
import WindowManagement
import XCTest

@testable import WindowManagementMacOS

@MainActor
final class AXWindowControllerFrameTests: XCTestCase {
  func testFrameReadsPositionAndSizeAttributes() throws {
    let frame = try readFrame(
      position: CGPoint(x: 30, y: 40), size: CGSize(width: 500, height: 300)
    )

    XCTAssertEqual(frame.origin, CGPoint(x: 30, y: 40))
    XCTAssertEqual(frame.size, CGSize(width: 500, height: 300))
  }

  func testFrameStandardizesReadAttributes() throws {
    let frame = try readFrame(
      position: CGPoint(x: 100, y: 100), size: CGSize(width: -80, height: -60)
    )

    XCTAssertEqual(frame, CGRect(x: 20, y: 40, width: 80, height: 60))
  }

  func testFrameThrowsUnderlyingAccessibilityErrorWhenPositionReadFails() {
    let fixture = FocusedWindowAXFixture()
    var readAttributes: [String] = []
    let accessibilityClient = fixture.accessibilityClient { element, attribute, value in
      XCTAssertEqual(CFEqual(element, fixture.windowElement), true)
      readAttributes.append(attribute as String)
      value.pointee = nil
      return .cannotComplete
    }

    XCTAssertThrowsError(
      try fixture.controller(accessibilityClient: accessibilityClient).frame(for: .focused)
    ) { error in
      XCTAssertEqual(
        error as? WindowAccessibilityError,
        .accessibilityOperationFailed(operation: .readFrame, failure: .cannotComplete)
      )
    }
    XCTAssertEqual(readAttributes, [AXWindowAttribute.position.accessibilityName])
  }

  func testSetFrameWritesPositionAndSizeAttributes() throws {
    let writes = try frameWrites(for: CGRect(x: 1, y: 2, width: 3, height: 4))

    XCTAssertEqual(
      writes,
      [
        .position(CGPoint(x: 1, y: 2)),
        .size(CGSize(width: 3, height: 4)),
      ])
  }

  func testSetFrameStandardizesFrameBeforeWritingAttributes() throws {
    let writes = try frameWrites(for: CGRect(x: 100, y: 100, width: -80, height: -60))

    XCTAssertEqual(
      writes,
      [
        .position(CGPoint(x: 20, y: 40)),
        .size(CGSize(width: 80, height: 60)),
      ])
  }

  func testSetFrameThrowsUnderlyingAccessibilityErrorWhenPositionWriteFails() {
    let fixture = FocusedWindowAXFixture()

    var writtenAttributes: [String] = []
    let accessibilityClient = fixture.accessibilityClient(setAttributeValue: { _, attribute, _ in
      writtenAttributes.append(attribute as String)
      return .cannotComplete
    })

    XCTAssertThrowsError(
      try fixture.controller(accessibilityClient: accessibilityClient)
        .setFrame(CGRect(x: 1, y: 2, width: 3, height: 4), for: .focused)
    ) { error in
      XCTAssertEqual(
        error as? WindowAccessibilityError,
        .accessibilityOperationFailed(operation: .setFrame, failure: .cannotComplete)
      )
    }
    XCTAssertEqual(writtenAttributes, [AXWindowAttribute.position.accessibilityName])
  }

  func testSetFrameDoesNotPartiallyWriteWhenSizeValueCreationFails() {
    let fixture = FocusedWindowAXFixture()

    var writtenAttributes: [String] = []
    let accessibilityClient = fixture.accessibilityClient(
      setAttributeValue: { _, attribute, _ in
        writtenAttributes.append(attribute as String)
        return .success
      },
      valueCreate: { type, pointer in
        guard type != .cgSize else { return nil }
        return AXValueCreate(type, pointer)
      }
    )

    XCTAssertThrowsError(
      try fixture.controller(accessibilityClient: accessibilityClient)
        .setFrame(CGRect(x: 1, y: 2, width: 3, height: 4), for: .focused)
    ) { error in
      XCTAssertEqual(error as? WindowAccessibilityError, .invalidAccessibilityValue(.setFrame))
    }
    XCTAssertEqual(writtenAttributes, [])
  }

  private func readFrame(
    position: CGPoint, size: CGSize, file: StaticString = #filePath, line: UInt = #line
  ) throws -> CGRect {
    var position = position
    var size = size
    let positionValue = try XCTUnwrap(AXValueCreate(.cgPoint, &position), file: file, line: line)
    let sizeValue = try XCTUnwrap(AXValueCreate(.cgSize, &size), file: file, line: line)
    let fixture = FocusedWindowAXFixture()
    let accessibilityClient = fixture.accessibilityClient { element, attribute, value in
      XCTAssertTrue(CFEqual(element, fixture.windowElement), file: file, line: line)
      switch attribute as String {
      case AXWindowAttribute.position.accessibilityName:
        value.pointee = positionValue
        return .success
      case AXWindowAttribute.size.accessibilityName:
        value.pointee = sizeValue
        return .success
      default:
        value.pointee = nil
        return .noValue
      }
    }
    return try fixture.controller(accessibilityClient: accessibilityClient).frame(for: .focused)
  }

  private func frameWrites(
    for frame: CGRect, file: StaticString = #filePath, line: UInt = #line
  ) throws -> [FrameAttributeWrite] {
    let fixture = FocusedWindowAXFixture()
    var writes: [FrameAttributeWrite] = []
    let accessibilityClient = fixture.accessibilityClient(setAttributeValue: {
      element, attribute, value in
      XCTAssertTrue(CFEqual(element, fixture.windowElement), file: file, line: line)
      guard CFGetTypeID(value) == AXValueGetTypeID() else {
        XCTFail("Expected AXValue", file: file, line: line)
        return .success
      }
      let axValue = typedReference(value, as: AXValue.self)
      switch attribute as String {
      case AXWindowAttribute.position.accessibilityName:
        var point = CGPoint.zero
        XCTAssertTrue(AXValueGetValue(axValue, .cgPoint, &point), file: file, line: line)
        writes.append(.position(point))
      case AXWindowAttribute.size.accessibilityName:
        var size = CGSize.zero
        XCTAssertTrue(AXValueGetValue(axValue, .cgSize, &size), file: file, line: line)
        writes.append(.size(size))
      default:
        XCTFail("Unexpected attribute \(attribute)", file: file, line: line)
      }
      return .success
    })
    try fixture.controller(accessibilityClient: accessibilityClient).setFrame(frame, for: .focused)
    return writes
  }
}

private enum FrameAttributeWrite: Equatable {
  case position(CGPoint)
  case size(CGSize)
}

private func typedReference<Value: AnyObject>(
  _ value: CFTypeRef,
  as _: Value.Type
) -> Value {
  Unmanaged<Value>
    .fromOpaque(Unmanaged.passUnretained(value).toOpaque())
    .takeUnretainedValue()
}
