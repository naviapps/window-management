import CoreGraphics
import Foundation

/// Reads one system window dictionary lazily during synchronous traversal.
struct WindowListCandidate {
  let values: NSDictionary

  var layer: CGWindowLevel? {
    Self.number(values[kCGWindowLayer as String]) as? CGWindowLevel
  }

  var frame: CGRect? {
    (values[kCGWindowBounds as String] as? NSDictionary)
      .flatMap(CGRect.init(dictionaryRepresentation:))
  }

  var isFullyTransparent: Bool {
    Self.number(values[kCGWindowAlpha as String])?.doubleValue == 0
  }

  var ownerProcessIdentifier: pid_t? {
    guard let process = Self.number(values[kCGWindowOwnerPID as String]) as? pid_t,
      process >= 0
    else { return nil }
    return process
  }

  var windowIdentifier: CGWindowID? {
    Self.number(values[kCGWindowNumber as String]) as? CGWindowID
  }

  var ownerName: String? {
    values[kCGWindowOwnerName as String] as? String
  }

  var title: String? {
    values[kCGWindowName as String] as? String
  }

  private static func number(_ value: Any?) -> NSNumber? {
    guard let number = value as? NSNumber,
      CFGetTypeID(number) != CFBooleanGetTypeID()
    else { return nil }
    return number
  }
}
