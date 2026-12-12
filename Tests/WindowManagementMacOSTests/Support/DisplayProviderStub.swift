import WindowManagement

struct DisplayProviderStub: DisplayProviding {
  private let storedDisplays: [Display]

  init(displays: [Display]) {
    storedDisplays = displays
  }

  func displays() -> [Display] {
    storedDisplays
  }
}
