# Native macOS window queries and control

Use the [`window-management-macos` Rust crate](../README.md#rust) or the
[`CWindowManagement` framework](../README.md#c) for live window queries,
hit testing, and Accessibility operations. The Swift `WindowManagement`
product provides [window values and synthetic geometry](swift.md).

## Querying windows

Use `Query` with a `SnapshotFilter` to read current window snapshots.
`Selection::All` returns every match, `Selection::First` returns the
first match, and `Selection::AtPoint` returns the first match covering a
point in Core Graphics coordinates. Use `Selection::Window(id)` to query a
known Core Graphics window ID.

```rust
use window_management::SnapshotFilter;
use window_management_macos::{Query, Selection};

let filter = SnapshotFilter::default();
let snapshots = Query::new(Selection::All, &filter).read();
let hit = Query::new(Selection::AtPoint { x: 100.0, y: 100.0 }, &filter).read();
```

Rust returns `None` for an unavailable source and an empty list when there are
no matches. The corresponding C entry points are
`window_management_macos_copy_default_window_list` for the selection's
default list and `window_management_macos_copy_window_list` for explicit
Core Graphics options and a relative window ID. Read rows by index with
`window_management_macos_window_snapshot_at`. Copy any UTF-8 metadata you
need before destroying the result owner with
`window_management_macos_window_snapshots_destroy`.

Each system query reads a fresh Core Graphics list and keeps its native
front-to-back order. Layer, frame, point, and numeric-ID checks precede owner
metadata lookup. The adapter resolves bundle identifiers by default. Rust
callers can supply an owner resolver and point transform to
`Query::read_default_with` or `Query::read_with`. C callers can pass the
corresponding synchronous callbacks. The framework's `window_management.h`
header specifies callback and ownership requirements.

`Query::new` selects normal-level windows. To include a floating palette,
pass the exact list of eligible Core Graphics levels to the query. Supply
`[0]` to select normal-level windows through the C API. Levels select
candidates in the original order. Point hits skip windows with reported
alpha zero. Partly transparent windows and those with no reported alpha use
their bounds. An overlay on a selected level can win a point hit even if it
ignores mouse events or is transparent at that point. Non-point selections
retain eligible windows at any alpha.

## Controlling the focused window

Use the main-thread entry points for focused placement, movement, and close,
minimize, or full-screen requests. See the [Rust](../README.md#rust) and
[C](../README.md#c) installation sections.

## Capturing a window at a point

Use Rust's `capture_accessibility_window` or C's
`window_management_macos_capture_window` to get a retained Accessibility
element and its owner PID. Supply a point in Accessibility coordinates,
with the origin at the primary display's top-left corner. A successful lookup
returns a window or resolves the hit element to a top-level window in the
same process. The window's frame must contain the point. Sheets and drawers
are ineligible. The SDK checks Accessibility trust silently. Release a C hit
with `CFRelease`.

The call runs synchronously on the caller's thread. The messaging timeout in
seconds applies to the queried Accessibility elements. Use the continuation
callback to enforce a deadline between queries and the owner predicate to
check the hit process before resolving its window. An in-progress
Accessibility call runs until it returns. The host controls worker admission
and rechecks the captured application identity before deferred placement.

## Placing a captured window

Call Rust's `place_window` or C's `window_management_macos_place_window`
on the main thread with a placement request, a live Accessibility element,
and an explicit display fallback. The operation borrows the supplied element,
sets a 0.2-second messaging timeout, and applies the request to that element.
It checks that every changed attribute is writable before writing either one.
It writes only changed attributes, with position before size. If the size write
fails after a successful position write, the position can remain changed.

Use Rust's `read_window_frame` or C's
`window_management_macos_captured_window_frame` to inspect a captured element.
The synchronous read uses the caller's thread and the element's current timeout.
A successful read returns a finite, positive-sized frame in Accessibility
coordinates.

The host owns permission prompts, shortcuts, automation policy, persistence,
and user interface.
