import CoreGraphics
import WindowManagement

/// Queries the macOS window list and returns immutable app-facing window snapshots.
public struct WindowSnapshotQuery: WindowSnapshotProviding, WindowSnapshotResolving, Sendable {
  private let request: WindowListRequest
  private let makeSingleWindowRequest: @Sendable (CGWindowID) -> WindowListRequest
  private let limit: WindowSnapshotQueryLimit
  private let native: NativeWindowList

  /// Creates a system-backed window snapshot query.
  public init(
    ownerBundleIdentifierProvider: any WindowOwnerBundleIdentifierProviding =
      NSRunningApplicationBundleIdentifierProvider(),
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
    request: WindowListRequest = .onScreenWindows,
    makeSingleWindowRequest: @escaping @Sendable (CGWindowID) -> WindowListRequest = {
      .window($0)
    },
    listProvider: (any WindowListProviding)?,
    ownerBundleIdentifierProvider: any WindowOwnerBundleIdentifierProviding =
      NSRunningApplicationBundleIdentifierProvider(),
    filter: WindowSnapshotFilter = .init(),
    limit: WindowSnapshotQueryLimit = .allMatchingWindows
  ) {
    self.request = request
    self.makeSingleWindowRequest = makeSingleWindowRequest
    self.limit = limit
    native = NativeWindowList(
      filter: filter, provider: listProvider, owner: ownerBundleIdentifierProvider)
  }

  /// Reads the current system window list and returns matching snapshots.
  public func snapshots() throws -> [WindowSnapshot] {
    try native.snapshots(
      for: request, selection: limit == .allMatchingWindows ? 0 : 1)
  }

  /// Reads a snapshot for a known Core Graphics window identifier.
  public func snapshot(for windowIdentifier: CGWindowID) throws -> WindowSnapshot? {
    try native.snapshots(
      for: makeSingleWindowRequest(windowIdentifier), selection: 3, target: windowIdentifier
    ).first
  }
}
