import CWindowManagement
import CoreGraphics
import WindowManagement

/// Supplies fixture arrays without duplicating native filtering or metadata projection.
protocol WindowListProviding: Sendable {
  func windowList() -> CFArray?
}

struct NativeWindowList: Sendable {
  private let filter: WindowSnapshotFilter
  private let levels: [CGWindowLevel]
  private let provider: (any WindowListProviding)?
  private let owner: (any WindowOwnerBundleIdentifierProviding)?

  init(
    filter: WindowSnapshotFilter, levels: Set<CGWindowLevel> = [0],
    provider: (any WindowListProviding)?, owner: (any WindowOwnerBundleIdentifierProviding)?
  ) {
    self.filter = filter
    self.levels = Array(levels)
    self.provider = provider
    self.owner = owner
  }

  func snapshots(selection: UInt32) throws -> [WindowSnapshot] {
    try withSnapshots(selection: selection) { result in
      try (0..<result.count).map { try Self.copySnapshot(result, at: $0) }
    }
  }

  func firstSnapshot(
    selection: UInt32, target: CGWindowID = 0, point: CGPoint = .zero,
    transform: (@Sendable (CGPoint) -> CGPoint)? = nil
  ) throws -> WindowSnapshot? {
    try withSnapshots(selection: selection, target: target, point: point, transform: transform) {
      result in
      guard result.count != 0 else { return nil }
      return try Self.copySnapshot(result, at: 0)
    }
  }

  private func withSnapshots<Value>(
    selection: UInt32, target: CGWindowID = 0, point: CGPoint = .zero,
    transform: (@Sendable (CGPoint) -> CGPoint)? = nil,
    _ project: (WindowManagementMacOSWindowListResult) throws -> Value
  ) throws -> Value {
    let source = provider?.windowList()
    if provider != nil && source == nil { throw WindowSnapshotQueryError.windowListUnavailable }

    let request = WindowManagementMacOSWindowSelection(
      selection: selection, target_window_identifier: target, x: point.x, y: point.y)
    let callbacks =
      owner != nil || transform != nil ? Callbacks(owner: owner, transform: transform) : nil
    let result = filter.withNativeFilter { compiled in
      withExtendedLifetime((source, callbacks)) {
        levels.withUnsafeBufferPointer { levels in
          window_management_macos_copy_default_window_list(
            request, compiled, levels.baseAddress, levels.count,
            source.map { UnsafeRawPointer(Unmanaged.passUnretained($0).toOpaque()) },
            callbacks.map { UnsafeRawPointer(Unmanaged.passUnretained($0).toOpaque()) },
            owner == nil ? nil : Self.resolveOwner, transform == nil ? nil : Self.transformPoint)
        }
      }
    }
    defer { window_management_macos_window_snapshots_destroy(result.snapshots) }
    guard result.status == WindowManagementMacOSWindowListStatus_Success else {
      throw WindowSnapshotQueryError.windowListUnavailable
    }
    return try project(result)
  }

  private static func copySnapshot(_ result: WindowManagementMacOSWindowListResult, at index: Int)
    throws -> WindowSnapshot
  {
    var view = WindowManagementMacOSWindowSnapshotView()
    guard window_management_macos_window_snapshot_at(result.snapshots, index, &view) == 1 else {
      throw WindowSnapshotQueryError.windowListUnavailable
    }
    let frame = view.frame
    return WindowSnapshot(
      ownerProcessIdentifier: view.owner_process_identifier,
      windowIdentifier: view.window_identifier,
      ownerName: Self.copyText(view.owner_name),
      ownerBundleIdentifier: Self.copyText(view.owner_bundle_identifier),
      title: Self.copyText(view.title),
      normalizedFrame: CGRect(x: frame.x, y: frame.y, width: frame.width, height: frame.height))
  }

  private static func copyText(_ text: WindowManagementMacOSWindowSnapshotText) -> String? {
    guard let data = text.data else { return nil }
    return String(decoding: UnsafeBufferPointer(start: data, count: text.length), as: UTF8.self)
  }

  private final class Callbacks {
    let owner: (any WindowOwnerBundleIdentifierProviding)?
    let transform: (@Sendable (CGPoint) -> CGPoint)?

    init(
      owner: (any WindowOwnerBundleIdentifierProviding)?,
      transform: (@Sendable (CGPoint) -> CGPoint)?
    ) {
      self.owner = owner
      self.transform = transform
    }
  }

  private static let resolveOwner: @convention(c) (UnsafeRawPointer?, Int32) -> UnsafeRawPointer? =
    { context, pid in
      guard let context,
        let identifier = Unmanaged<Callbacks>.fromOpaque(context).takeUnretainedValue()
          .owner?.bundleIdentifier(forProcessIdentifier: pid)
      else { return nil }
      return UnsafeRawPointer(Unmanaged.passRetained(identifier as CFString).toOpaque())
    }

  private static let transformPoint:
    @convention(c) (UnsafeRawPointer?, UnsafeMutablePointer<Double>?, UnsafeMutablePointer<Double>?)
      -> Void = { context, x, y in
        guard let context, let x, let y,
          let transform = Unmanaged<Callbacks>.fromOpaque(context).takeUnretainedValue().transform
        else { return }
        let point = transform(CGPoint(x: x.pointee, y: y.pointee))
        x.pointee = point.x
        y.pointee = point.y
      }
}
