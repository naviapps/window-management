# Native macOS window queries and control

Use [`window-management-macos`](../README.md#installation) for live window
queries, hit testing, and Accessibility operations.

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

A query returns `None` for an unavailable source and an empty list when there are
no matches. The snapshots own their UTF-8 metadata.

Each system query reads a fresh Core Graphics list and keeps its native
front-to-back order. Layer, frame, point, and numeric-ID checks precede owner
metadata lookup. The adapter resolves bundle identifiers by default. Supply an
owner resolver and a point transform to `Query::read_default_with` or
`Query::read_with`. The latter also accepts explicit Core Graphics options and
a relative window ID.

`Query::new` selects normal-level windows. To include a floating palette,
set `Query::levels` to the exact list of eligible Core Graphics levels. Levels
select candidates in the original order. Point hits skip windows with reported
alpha zero. Partly transparent windows and those with no reported alpha use
their bounds. An overlay on a selected level can win a point hit even if it
ignores mouse events or is transparent at that point. Non-point selections
retain eligible windows at any alpha.

## Controlling the focused window

Use `place_focused_window`, `move_focused_window`, and
`perform_focused_window_command` with a `MainThreadMarker` for placement,
movement, and close, minimize, or full-screen requests.

## Capturing a window at a point

Use `capture_accessibility_window` to get an opaque `CapturedWindow` and
its owner PID. Supply a point in Accessibility coordinates,
with the origin at the primary display's top-left corner. A successful lookup
returns a window or resolves the hit element to a top-level window in the
same process. The window's frame must contain the point. Sheets and drawers
are ineligible. The SDK checks Accessibility trust silently.

Use `prepare_accessibility_capture` to initialize the Accessibility client on
the capture thread without prompting. Capturing runs synchronously on the
caller's thread. The messaging timeout in seconds applies to the queried
Accessibility elements. Use the continuation
callback to enforce a deadline between queries and the owner predicate to
check the hit process before resolving its window. An in-progress
Accessibility call runs until it returns. The host controls worker admission
and rechecks the captured application identity before deferred placement.
The captured window owns its exact retained Accessibility reference. It is
`Send` and can move between threads with exclusive ownership. The type does
not implement `Sync`.

## Placing a captured window

Call `place_window` on the main thread with a placement request, a
`CapturedWindow`, and an explicit display fallback. The operation borrows the
supplied element, sets a 0.2-second messaging timeout, and applies the request to it.
It checks that every changed attribute is writable before writing either one.
It writes only changed attributes, with position before size. If the size write
fails after a successful position write, the position can remain changed.

Use `read_window_frame` to inspect a captured window.
The synchronous read uses the caller's thread and the element's current timeout.
A successful read returns a finite, positive-sized frame in Accessibility
coordinates.

The host owns permission prompts, shortcuts, automation policy, persistence,
and user interface.
