import CWindowManagement
import CoreGraphics
import Foundation
import WindowManagement

/// Supplies fixture arrays without duplicating native filtering or metadata projection.
protocol WindowListProviding: Sendable {
  func windowList(for request: WindowListRequest) -> CFArray?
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

  func snapshots(
    for request: WindowListRequest, selection: UInt32,
    target: CGWindowID? = nil, point: CGPoint = .zero,
    transform: (@Sendable (CGPoint) -> CGPoint)? = nil
  ) throws -> [WindowSnapshot] {
    let data = try filter.withNativeFilter { compiled in
      try Self.read(
        request, selection: selection, target: target, point: point, filter: compiled,
        levels: levels,
        provider: provider, owner: owner, transform: transform)
    }
    return try JSONDecoder().decode([Snapshot].self, from: data).map(\.value)
  }

  private static func read(
    _ request: WindowListRequest, selection: UInt32, target: CGWindowID?, point: CGPoint = .zero,
    filter: OpaquePointer? = nil, levels: [CGWindowLevel] = [],
    provider: (any WindowListProviding)?, owner: (any WindowOwnerBundleIdentifierProviding)? = nil,
    transform: (@Sendable (CGPoint) -> CGPoint)? = nil
  ) throws -> Data {
    let source = provider?.windowList(for: request)
    if provider != nil && source == nil { throw WindowSnapshotQueryError.windowListUnavailable }

    let options = WindowManagementMacOSWindowListRequest(
      selection: selection, options: request.options.rawValue,
      relative_window_identifier: request.windowIdentifier,
      target_window_identifier: target ?? 0, x: point.x, y: point.y)
    let callbacks =
      owner != nil || transform != nil ? Callbacks(owner: owner, transform: transform) : nil
    let result = withExtendedLifetime((source, callbacks)) {
      levels.withUnsafeBufferPointer { levels in
        window_management_macos_window_list(
          options, filter, levels.baseAddress, levels.count,
          source.map { UnsafeRawPointer(Unmanaged.passUnretained($0).toOpaque()) },
          callbacks.map { UnsafeRawPointer(Unmanaged.passUnretained($0).toOpaque()) },
          owner == nil ? nil : resolveOwner, transform == nil ? nil : transformPoint)
      }
    }
    guard let result else { throw WindowSnapshotQueryError.windowListUnavailable }
    return try WindowJSON.consume(result)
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

  private struct Snapshot: Decodable {
    let ownerProcessIdentifier: pid_t
    let windowIdentifier: CGWindowID
    let ownerName: String?
    let ownerBundleIdentifier: String?
    let title: String?
    struct Frame: Decodable {
      let x: Double
      let y: Double
      let width: Double
      let height: Double
    }
    let frame: Frame

    var value: WindowSnapshot {
      WindowSnapshot(
        ownerProcessIdentifier: ownerProcessIdentifier, windowIdentifier: windowIdentifier,
        ownerName: ownerName, ownerBundleIdentifier: ownerBundleIdentifier, title: title,
        normalizedFrame: CGRect(x: frame.x, y: frame.y, width: frame.width, height: frame.height))
    }
  }
}
