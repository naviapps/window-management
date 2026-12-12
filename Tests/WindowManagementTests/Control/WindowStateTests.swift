import WindowManagement
import XCTest

final class WindowStateTests: XCTestCase {
  func testInitStoresStateFields() {
    let state = WindowState(isMinimized: false, isFullScreen: true)

    XCTAssertEqual(state.isMinimized, false)
    XCTAssertEqual(state.isFullScreen, true)
  }

  func testInitDefaultsToUnknownState() {
    let state = WindowState()

    XCTAssertNil(state.isMinimized)
    XCTAssertNil(state.isFullScreen)
  }

  @MainActor
  func testWindowStateCanBeReadThroughProvidingProtocol() throws {
    let provider: any WindowStateProviding = WindowStateProviderStub(
      state: WindowState(isMinimized: true, isFullScreen: nil)
    )

    XCTAssertEqual(
      try provider.state(for: .focused),
      WindowState(isMinimized: true, isFullScreen: nil)
    )
  }
}

private struct WindowStateProviderStub: WindowStateProviding {
  let state: WindowState

  func state(for _: WindowTarget) throws -> WindowState {
    state
  }
}
