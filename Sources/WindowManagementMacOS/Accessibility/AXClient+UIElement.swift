import ApplicationServices
import CoreGraphics

@MainActor
extension AXClient {
  func attributeElement(_ attribute: AXWindowAttribute, of element: AXUIElement) throws
    -> AXUIElement?
  {
    try optionalAttribute(attribute, of: element) { value in
      guard CFGetTypeID(value) == AXUIElementGetTypeID() else { return nil }
      return typedReference(value, as: AXUIElement.self)
    }
  }

  func attributeElements(_ attribute: AXWindowAttribute, of element: AXUIElement) throws
    -> [AXUIElement]?
  {
    try optionalAttribute(attribute, of: element) { value in
      guard CFGetTypeID(value) == CFArrayGetTypeID() else { return nil }
      return value as? [AXUIElement]
    }
  }

  func attributeUInt32(_ attribute: AXWindowAttribute, of element: AXUIElement) throws -> UInt32? {
    try optionalAttribute(attribute, of: element) { value in
      guard CFGetTypeID(value) == CFNumberGetTypeID() else { return nil }
      return value as? UInt32
    }
  }

  func attributeString(_ attribute: AXWindowAttribute, of element: AXUIElement) throws -> String? {
    try optionalAttribute(attribute, of: element) { $0 as? String }
  }

  func attributeBool(_ attribute: AXWindowAttribute, of element: AXUIElement) throws -> Bool? {
    try optionalAttribute(attribute, of: element) { value in
      guard CFGetTypeID(value) == CFBooleanGetTypeID() else { return nil }
      return value as? Bool
    }
  }

  func attributeCGPoint(_ attribute: AXWindowAttribute, of element: AXUIElement) throws -> CGPoint {
    let value = try attributeAXValue(attribute, of: element)
    var point = CGPoint.zero
    guard valueGet(value, .cgPoint, &point), point.x.isFinite, point.y.isFinite else {
      throw AXWindowError.invalidAXValue
    }
    return point
  }

  func attributeCGSize(_ attribute: AXWindowAttribute, of element: AXUIElement) throws -> CGSize {
    let value = try attributeAXValue(attribute, of: element)
    var size = CGSize.zero
    guard valueGet(value, .cgSize, &size), size.width.isFinite, size.height.isFinite else {
      throw AXWindowError.invalidAXValue
    }
    return size
  }

  func performAction(_ action: AXWindowAction, on element: AXUIElement) throws {
    let error = performAction(element, action.accessibilityName as CFString)
    if error == .actionUnsupported {
      throw AXWindowError.unsupportedOperation
    }
    guard error == .success else {
      throw AXWindowError.underlyingAccessibilityError(error)
    }
  }

  func setAttributeBool(_ attribute: AXWindowAttribute, value: Bool, on element: AXUIElement) throws
  {
    let boolValue: CFBoolean = value ? kCFBooleanTrue : kCFBooleanFalse
    try setAttributeValue(attribute, value: boolValue, on: element)
  }

  func setAttributeValue(_ attribute: AXWindowAttribute, value: CFTypeRef, on element: AXUIElement)
    throws
  {
    let error = setAttributeValue(element, attribute.accessibilityName as CFString, value)
    guard error == .success else {
      throw AXWindowError.underlyingAccessibilityError(error)
    }
  }

  func reportsReadOnly(_ attribute: AXWindowAttribute, on element: AXUIElement) -> Bool {
    var settable = DarwinBoolean(true)
    let result = isAttributeSettable(element, attribute.accessibilityName as CFString, &settable)
    return result == .success && !settable.boolValue
  }

  private func attributeAXValue(_ attribute: AXWindowAttribute, of element: AXUIElement) throws
    -> AXValue
  {
    let value = try requiredAttributeValue(attribute, of: element)
    guard CFGetTypeID(value) == AXValueGetTypeID() else {
      throw AXWindowError.invalidAXValue
    }
    return typedReference(value, as: AXValue.self)
  }

  private func typedReference<Value: AnyObject>(
    _ value: CFTypeRef,
    as _: Value.Type
  ) -> Value {
    Unmanaged<Value>
      .fromOpaque(Unmanaged.passUnretained(value).toOpaque())
      .takeUnretainedValue()
  }

  private func optionalAttribute<Value>(
    _ attribute: AXWindowAttribute, of element: AXUIElement,
    _ project: (CFTypeRef) -> Value?
  ) throws -> Value? {
    let result = copyAttributeValue(attribute, of: element)
    if result.error == .attributeUnsupported || result.error == .noValue {
      return nil
    }
    guard result.error == .success else {
      throw AXWindowError.underlyingAccessibilityError(result.error)
    }
    guard let value = result.value else { return nil }
    guard let projected = project(value) else {
      throw AXWindowError.invalidAXValue
    }
    return projected
  }

  private func requiredAttributeValue(_ attribute: AXWindowAttribute, of element: AXUIElement)
    throws
    -> CFTypeRef
  {
    let result = copyAttributeValue(attribute, of: element)
    guard result.error == .success else {
      throw AXWindowError.underlyingAccessibilityError(result.error)
    }
    guard let value = result.value else {
      throw AXWindowError.invalidAXValue
    }
    return value
  }

  private func copyAttributeValue(_ attribute: AXWindowAttribute, of element: AXUIElement) -> (
    error: AXError, value: CFTypeRef?
  ) {
    var value: CFTypeRef?
    let error = copyAttributeValue(element, attribute.accessibilityName as CFString, &value)
    return (error, value)
  }
}
