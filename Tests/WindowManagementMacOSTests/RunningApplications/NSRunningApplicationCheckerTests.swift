import XCTest

@testable import WindowManagementMacOS

final class NSRunningApplicationCheckerTests: XCTestCase {
  private let unknownProcessIdentifier = pid_t(-1)

  func testRunningApplicationCheckerIsSendable() {
    assertSendableValue(NSRunningApplicationChecker())
  }

  func testRunningApplicationCheckerReturnsFalseForUnknownProcessIdentifier() {
    let checker = NSRunningApplicationChecker()
    XCTAssertFalse(checker.isRunningApplication(processIdentifier: unknownProcessIdentifier))
  }

  func testRunningApplicationCheckerCanBeUsedThroughCheckingProtocol() {
    let checker: any RunningApplicationChecking = NSRunningApplicationChecker()

    XCTAssertFalse(checker.isRunningApplication(processIdentifier: unknownProcessIdentifier))
  }
}
