import CoreGraphics
import WindowManagement

/// Queries the macOS window list and returns immutable app-facing window snapshots.
public struct WindowSnapshotQuery: WindowSnapshotProviding, WindowSnapshotResolving, Sendable {
  private let limit: WindowSnapshotQueryLimit
  private let native: NativeWindowList

  /// Creates a system-backed window snapshot query.
  /// The native resolver supplies owner bundle identifiers when no provider is given.
  public init(
    ownerBundleIdentifierProvider: (any WindowOwnerBundleIdentifierProviding)? = nil,
    filter: WindowSnapshotFilter = .init(),
    limit: WindowSnapshotQueryLimit = .allMatchingWindows
  ) {
    self.init(
      listProvider: nil,
      ownerBundleIdentifierProvider: ownerBundleIdentifierProvider,
      filter: filter,
      limit: limit
    )
  }

  init(
    listProvider: (any WindowListProviding)?,
    ownerBundleIdentifierProvider: (any WindowOwnerBundleIdentifierProviding)? = nil,
    filter: WindowSnapshotFilter = .init(),
    limit: WindowSnapshotQueryLimit = .allMatchingWindows
  ) {
    self.limit = limit
    native = NativeWindowList(
      filter: filter, provider: listProvider, owner: ownerBundleIdentifierProvider)
  }

  /// Reads the current system window list and returns matching snapshots.
  public func snapshots() throws -> [WindowSnapshot] {
    try native.snapshots(selection: limit == .allMatchingWindows ? 0 : 1)
  }

  /// Reads a snapshot for a known Core Graphics window identifier.
  public func snapshot(for windowIdentifier: CGWindowID) throws -> WindowSnapshot? {
    try native.snapshots(selection: 3, target: windowIdentifier).first
  }
}
