# Swift window queries and control on macOS

Use `WindowManagementMacOS` for live window queries and Accessibility operations
backed by Rust.

- `WindowSnapshotQuery` for Core Graphics window-list snapshots.
- `WindowHitTester` for Core Graphics window-list hit testing.
- `AccessibilityWindowCapture` for the live Accessibility window at a point.
- `WindowPlacer` for focused-window placement and movement or placement of a captured window.
- `FocusedWindowCommand` for close, minimize and full-screen requests.

## Querying windows

Use the query and hit tester to get current window snapshots.

```swift
import WindowManagement
import WindowManagementMacOS

let query = WindowSnapshotQuery()
let snapshots = try query.snapshots()
let hitTester = WindowHitTester()
let topmost = hitTester.topmost(at: .zero)
```

For a known Core Graphics window ID, call `query.snapshot(for:)`.

Each operation reads a fresh Core Graphics list. The adapter retains that native
array while it lazily decodes candidates in their original front-to-back order.
Layer, frame, point and numeric-ID checks precede optional owner metadata lookup.
Application-ID constraints resolve the owner identifier before the Rust predicate;
accepted snapshots then retain the available owner/name/title metadata. Topmost
selection stops at the first match, and a known-ID query skips unrelated rows
before enrichment. The adapter does not cache window or process metadata across
calls. Laziness reduces decoding and enrichment work; it does not reduce the
one Core Graphics list call or retain less than the returned native array.

The native adapter resolves owner bundle identifiers by default. Pass a
`WindowOwnerBundleIdentifierProviding` to `WindowSnapshotQuery` to supply your
own identifiers. Hit testing uses Core Graphics coordinates. Pass
`pointTransform` to convert the point after the list is available.

Hit testing and snapshot queries consider normal-level windows by default. To
include a floating palette when choosing the window at a point, pass the exact
Core Graphics levels to the hit tester:

```swift
import CoreGraphics
import WindowManagementMacOS

let hitTester = WindowHitTester(
  windowLevels: [CGWindowLevelForKey(.normalWindow), CGWindowLevelForKey(.floatingWindow)]
)
```

This setting affects only the hit tester. The levels allow candidates into the
same front-to-back traversal; they do not rank candidates or expand snapshot
queries. Hit testing skips windows with a reported overall alpha of zero. A
partly transparent window or one without a reported alpha still uses its bounds.
The hit tester cannot tell whether a window ignores mouse events or has a
transparent area at the point, so an overlay on an included level may be selected.
Snapshot queries do not filter by alpha.

## Controlling the focused window

Call these operations on the main actor after the host has obtained
Accessibility permission.

```swift
import WindowManagement
import WindowManagementMacOS

@MainActor
func moveToNextDisplay() throws {
  try WindowPlacer.moveFocusedWindow(.init(direction: .next))
}

@MainActor
func toggleFullScreen() throws {
  try FocusedWindowCommand.toggleFullScreen.perform()
}
```

`WindowPlacer.placeFocusedWindow(_:displayFallback:)` accepts a
`WindowPlacementRequest`. Placement and movement convert display geometry to
Accessibility coordinates, with the origin at the primary display's top-left
corner. Y increases downward, so grid row zero is at the top and displays above
the primary display have negative y coordinates. The first AppKit screen is the
primary display for `DisplayTarget.main`.

Focused placement and movement default to `.firstDisplay` when the requested
display cannot be resolved. Use `.none` to report an unresolved display.
Both operations resolve one focused Accessibility window. Containing-display
placement and adjacent-display moves read and write that same window. They
write only position when the size already matches. An adjacent-display move
leaves a window already on the only display unchanged. Placement on an explicit
display skips the frame read and writes position and size. When Accessibility
reports a read-only size, a required resize fails before the position write.

`FocusedWindowCommand.close` presses the captured window's native close button.
Minimize writes the Accessibility minimized attribute. Toggle full screen reads
the current Boolean and writes its inverse to the same window. Missing close
support or full-screen state produces an error. A successful request means
the window accepted it. The target application controls prompts, saving, and
when the resulting transition completes.

## Capturing a window at a point

Use `AccessibilityWindowCapture.capture(at:excludingProcessIdentifier:messagingTimeout:shouldContinue:acceptsOwner:)`
to get a live Accessibility element and its owner PID. Supply a point in
Accessibility coordinates, with the origin at the primary display's top-left
corner. The element must be a window or resolve to a top-level window in the
same process. The window's frame must contain the point. The lookup leaves
sheets and drawers ineligible and checks Accessibility trust without prompting.

The call runs synchronously on the caller's thread. The messaging timeout in
seconds applies to the queried Accessibility elements. Use `shouldContinue`
to enforce a deadline between queries and `acceptsOwner` to check the hit
process before resolving its window. A timeout budget cannot interrupt an
Accessibility call in progress. The host controls worker admission and
rechecks the captured application identity before deferred placement.

## Placing a captured window

Call `WindowPlacer.placeCapturedWindow(_:on:displayFallback:)` on the main actor
with a `WindowPlacementRequest` and a live `AXUIElement`. The call borrows the
element until it returns. It sets a 0.2-second messaging timeout on that element,
reads its current frame, and applies the request to that element. The host
selects the element and checks that it still belongs to the intended application.
The default display fallback is `.none`.

To inspect an already captured element, use `WindowPlacer.capturedWindowFrame(_:)`.
The synchronous read uses the caller's thread and the element's current timeout.
It returns only a finite, positive-sized frame in Accessibility coordinates.

The operation checks that every changed attribute is writable before writing
either one. It writes only changed attributes, with position before size. If
the position write succeeds and the size write fails, the position can remain
changed.

`WindowPlacementError` distinguishes missing Accessibility permission, an
unavailable window or frame, an unresolved display, and a frame write failure.
`CapturedWindowPlacementError` is an alias for the same error type.

## Migrating Swift window control

Use the static `WindowPlacer` operations in place of instance methods targeting
`.focused`. For synthetic placement and movement, use `WindowRequestResolver`
with your own display and frame values.

This revision retires `AXWindowController`, `WindowTarget`, the Swift control
and role protocols, and the provider-injected `WindowPlacer` initializer. The
retired operations include direct frame writes, mutation by Core Graphics
window ID, window state and role reads, raise and lower, and explicit Boolean
minimized and full-screen setters. Use `WindowSnapshotQuery.snapshot(for:)` to
look up window metadata by Core Graphics ID. For placement of a specific
Accessibility window, pass the element your host captured.

If you previously passed `NSRunningApplicationBundleIdentifierProvider` to a
snapshot query, use the default `WindowSnapshotQuery()` initializer.

The SDK checks authorization as needed. The host presents permission prompts
and owns shortcuts, automation policy, persistence, and user interface.
