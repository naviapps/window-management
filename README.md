# WindowManagement

Rust-backed window geometry, display selection and native window management.
Rust, Swift and C clients share the same deterministic core. Hosts own permission
onboarding, product policy, persistence and UI.

## Documentation

- [Geometry, filters and requests](docs/swift.md) for Swift.
- [Native macOS queries, hit testing, placement and Accessibility](docs/swift-macos.md).
- [Windows behavior](#windows-behavior).
- [Development](#development) covers setup, checks, native artifacts and owned fixtures.

## Installation

### Swift

Check out the desired SDK revision and run `mise run prepare-native`
after installing the [development tools](#setup-and-checks). From your Swift
package, use a local dependency on that checkout. Select `WindowManagement`
for values and codecs or `WindowManagementMacOS` for native macOS control.

A Swift 6.3 client on macOS 26 can use this manifest with the SDK in a sibling directory.

```swift
// swift-tools-version: 6.3
import PackageDescription

let package = Package(
  name: "WindowClient",
  platforms: [.macOS(.v26)],
  dependencies: [
    .package(path: "../window-management")
  ],
  targets: [
    .executableTarget(
      name: "WindowClient",
      dependencies: [
        .product(name: "WindowManagement", package: "window-management"),
        .product(name: "WindowManagementMacOS", package: "window-management"),
      ])
  ]
)
```

Place client code under `Sources/WindowClient/`. This package has no external
Swift package dependencies. Build the native runtime before resolving the package.

### Rust

Rust callers select the public geometry and selection crate at a full published
Git revision. Replace the revision placeholder with the chosen 40-character SHA:

```toml
[dependencies]
window-management = { git = "https://github.com/naviapps/window-management.git", rev = "FULL_40_CHARACTER_PUBLISHED_COMMIT_ID" }
```

The client uses its own `Cargo.lock` and the Rust toolchain for its target.
On macOS, add `window-management-macos` at the same revision. Call
`Query::new(Selection::All, &filter).read()` with a
`window_management::SnapshotFilter` to query Quartz windows.
The macOS Rust crate links Apple frameworks directly and needs only the Cargo SDK.

Use `place_focused_window` or `move_focused_window` from the main thread. These
functions return a display, frame-read, or frame-write error. The host owns
Accessibility authorization and prompts. Containing-display placement and
adjacent-display movement read and write the same captured window.

Use `perform_focused_window_command` on the main thread to request close,
minimize, or toggle full screen. The command resolves the focused window once
and uses its native Accessibility control. Success acknowledges the request.
Closing and full-screen transitions can finish later.

```rust
use window_management::{DisplayArea, DisplayTarget, Placement, PlacementRequest};
use window_management_macos::{DisplayFallback, MainThreadMarker, place_focused_window};

fn place_on_main_display() -> Result<(), window_management_macos::WindowPlacementError> {
    let main = MainThreadMarker::new().expect("window actions run on the main thread");
    let request = PlacementRequest {
        placement: Placement::Fill {},
        display: DisplayTarget::Main {},
        area: DisplayArea::Visible,
        inset: 0.0,
    };
    place_focused_window(main, request, DisplayFallback::None)
}
```

`window-management-windows` is the separate Win32 adapter. The workspace
declares Rust 1.85. The installed consumer gate uses the toolchain in
`rust-toolchain.toml` and does not establish build or runtime support at the
declared minimum.

### C

Check `WINDOW_MANAGEMENT_ABI_VERSION` and use headers and native libraries
from the same SDK build.
ABI 14 uses `window_management_placement_resolve` for placement and
`window_management_movement_plan` for adjacent-display movement.
`window_management_placement_request_normalize` returns a normalized request
for storage or reuse. For a supplied area, pass it as a single main display to
the placement resolver. Placement requests normalize nonfinite insets to zero.
Use a finite inset at or beyond half the shortest dimension to collapse it.
Movement returns a frame and indicates whether it requires a write.
`window_management_macos_window_list` returns an owned JSON array for visible
windows, point hits, or an exact window. An empty array means no matches. A null
result means the system list is unavailable. Read `ownerProcessIdentifier` from
the exact-window snapshot to get its PID. Destroy a result with
`window_management_json_destroy`.

On the macOS main thread, use `window_management_macos_place_focused_window`
and `window_management_macos_move_focused_window` for placement and
adjacent-display movement. Use `window_management_macos_perform_focused_window_command`
with `WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_CLOSE`,
`WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_MINIMIZE`, or
`WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_TOGGLE_FULL_SCREEN`.
The generated header documents the status codes and thread requirements.

`window_management_macos_capture_window` finds an Accessibility window at the
given point. Its callbacks run synchronously. A hit returns a retained
`AXUIElement` and its owner PID. Release the element with `CFRelease`. A miss
returns a null element and zero PID.

`window_management_macos_place_window` applies a typed placement request to an
existing `AXUIElement`. Call it on the main thread and retain the element through
the call.
Use `window_management_macos_captured_window_frame` to read the supplied element's
frame on the caller's thread. It uses the element's current messaging timeout.

Compile a snapshot filter with `window_management_window_filter_compile`.
The separate JSON result contains the canonical filter or a diagnostic.
Destroy the JSON result after copying its bytes. The compiled filter remains
available for queries until its own destruction.

Use `window_management_windows_search` for visible-window lists,
point matches and first hits. The result indicates when application
conditions still need a host resolver. Use `window_management_value_project`
to read typed request fields and pass them to
`window_management_windows_request_value`. Use `window_management_value_json`
when the caller needs canonical JSON.

A macOS C client installs `CWindowManagement.framework` from the universal
macOS 26 slice of `Artifacts/CWindowManagement.xcframework`, preserving its
headers, resources, symlinks and notices. Include
`<CWindowManagement/window_management.h>` and link `-framework CWindowManagement`,
with `-F` and a runtime search path pointing to the installed framework's parent.
This client can build with only the bundled headers and framework. For Windows x64, see
[the native build instructions](#owned-platform-acceptance) for the DLL, import library
and matching C header.

C query views borrow their owner. Bindings copy foreign strings and arrays before
release. Buffers must remain readable/writable for declared sizes; null/count/alignment
checks cannot establish arbitrary pointer validity.

## Usage

Calculate a frame from synthetic geometry without querying or controlling desktop windows:

```swift
import CoreGraphics
import WindowManagement

let display = Display(
  frame: CGRect(x: 0, y: 0, width: 1440, height: 900),
  visibleFrame: CGRect(x: 0, y: 44, width: 1440, height: 812),
  isMain: true
)
let request = WindowPlacementRequest(
  placement: .grid(columns: 2, rows: 1, column: 0, row: 0, columnSpan: 1, rowSpan: 1),
  display: .main,
  inset: 8
)
let leftHalf = WindowRequestResolver.placement(request, windowFrame: .zero, in: [display])
```

To place a live Accessibility window captured by the host, call the native
adapter from the main actor after obtaining Accessibility permission:

```swift
import ApplicationServices
import WindowManagement
import WindowManagementMacOS

@MainActor
func centerCapturedWindow(_ window: AXUIElement) throws {
  try WindowPlacer.placeCapturedWindow(
    .init(placement: .centered(widthRatio: 0.8, heightRatio: 0.8)),
    on: window
  )
}
```

The Swift adapter can capture the window at a point and place that same window.
See [Accessibility window capture](docs/swift-macos.md#capturing-a-window-at-a-point)
and the [Swift migration guide](docs/swift-macos.md#migrating-swift-window-control).

## Platform contracts

See the [shared geometry, snapshot filters and JSON contracts](docs/swift.md)
and the [native macOS guide](docs/swift-macos.md). Native operations can be
constrained by the target application. Close and state requests can finish
later, and the target application controls saving data.

### Windows behavior

`WindowIdentity` captures HWND, process ID and thread ID. The SDK checks them before
control and around snapshot sampling. A malformed identity returns `InvalidInput`.
A captured window that disappeared or changed owners returns `TargetChanged`. These
checks are best effort because Windows can recycle handles. Rust `set_frame` returns
the actual, possibly constrained frame. State commands accept `WindowState::Normal`,
`Minimized` or `Maximized`.
Raw operation codes stay at the C boundary. Discovery does not activate windows. State
commands retain native placement behavior. Maximizing uses the activating `SW_SHOWMAXIMIZED`
state documented by [Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-showwindow).
Immediate state readback does not wait for application UI work to finish.

Visible enumeration excludes [DWM-cloaked windows](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute),
including those hidden on other virtual desktops; explicit identity queries can inspect
them. `foreground_window()` reads the foreground window snapshot. Use
`foreground_window_identity()` to capture only the HWND, process and thread for
later control. It samples the foreground handle on both sides of the ownership
read and can report `Unavailable` or `TargetChanged`. It leaves the caller's
DPI context unchanged.

`windows_matching` tests numeric conditions before reading frames, titles or state.
For application filters, set `defer_application` and resolve opaque identifiers
in the host after traversal. Pass the resulting identifier to `SnapshotFilter::includes`.
An unresolved owner cannot satisfy an application include set. Results retain
native z order.

Windows uses physical virtual-desktop pixels. Point queries sample the pixel at
each coordinate's floor. This follows the [native rectangle convention](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getwindowrect)
of including the top and left edges and excluding the bottom and right edges. Frame
commands round coordinates to the nearest pixel and restore the caller's thread DPI
context after readback. Placement and adjacent-display movement plan from the captured
frame and monitor bounds. Title and state are sampled when returning the result.

`hit_test` selects the first visible, non-minimized top-level window whose bounds
contain the point and whose numeric IDs match the filter. It returns `None`
for an invalid point or absent match. For application filters, take the first
accepted candidate from the host-filtered `windows_matching` result.
`window_at` reads the root of the Win32 input hit at the requested pixel.

Windows close requests post an ordinary close after identity validation. Applications
may prompt, refuse or complete later; there is no process termination, keyboard shortcut
or replacement-window fallback. macOS command details belong to the
[native guide](docs/swift-macos.md).

## Repository layout

`crates/` owns Rust, Windows resources and the C ABI. `Sources/` and `Tests/` own Swift
source and tests. Independent clients live in `fixtures/consumers/`, and
`fixtures/acceptance/windows/` contains the owned Rust desktop fixture.
The `[native]` section of [`sdk-tooling.toml`](sdk-tooling.toml)
selects the framework in `Artifacts/`.
`ThirdParty/` retains Rust notice provenance, small original notices, and
separately sourced upstream notices.
Distribution and acceptance drivers are in `distribution/`.

## Development

### Setup and checks

For Rust changes, use the [pinned Rust toolchain](rust-toolchain.toml), run
`cargo fetch --locked` once, and run `mise run --skip-tools check-source` for
formatting, Clippy and workspace tests.

From the SDK root, use Swift 6.3 or later on macOS 26 or later and mise 2026.10.15
or later. Review [`mise.toml`](mise.toml) and
[`rust-toolchain.toml`](rust-toolchain.toml) for developer tools. The SDK Tooling
revision and native distribution inputs are declared in [`sdk-tooling.toml`](sdk-tooling.toml).

```sh
mise trust mise.toml
mise install
mise exec -- rustup target add aarch64-apple-darwin x86_64-apple-darwin
mise exec -- cargo fetch --locked
mise run check
```

Fetching prepares the Cargo cache for locked offline checks. Use `mise run <task>`
to keep the pinned tools available in temporary clients.

| Task                 | SDK coverage                                                                |
| -------------------- | --------------------------------------------------------------------------- |
| `check`              | Rust source and binding checks, strict Swift tests and Swift consumer       |
| `check-distribution` | Framework, Swift release build, distribution fixtures and installed clients |
| `check-source`       | Rust formatting, Clippy and workspace tests with `--locked --offline`       |
| `check-bindings`     | Shared lint and generated C header validation                               |
| `test`               | Swift tests with warnings treated as errors                                 |
| `test-consumer`      | Installed Swift products, geometry, filters and native API signatures       |
| `prepare-native`     | Verify the universal macOS framework and rebuild it if needed               |

Use `mise run sdk-tooling -- quality check` to lint owned source and `quality format`
with the same task to format it. After `mise run prepare-native`, use
`mise run sdk-tooling -- check-binding c` for the C ABI fixture.
The Rust integration suite covers geometry, display selection and the JSON contracts
for placement and movement requests.
Language and installed-consumer fixtures also check coordinate marshalling, typed
results, raw-byte and Codable projection, native ownership and the public entry points.

### Distribution verification

The `[distribution]` section of [`sdk-tooling.toml`](sdk-tooling.toml) selects this SDK's
macOS and Windows x64 checks. From a clean, committed checkout on macOS:

```sh
mise run check-distribution
```

After the intended commit is on GitHub's `main`, run the hosted macOS and
Windows distribution checks from a checkout of that commit:

```sh
gh workflow run check-sdk-distribution.yml -R naviapps/sdk-tooling \
  -f sdk=window-management -f "revision=$(git rev-parse HEAD)"
```

### Consumers and artifacts

The Swift fixture installs the manifest, sources, framework, notices and license.
It checks public geometry, filtering, and native operation signatures with
synthetic values. See the [owned platform checks](#owned-platform-acceptance) for
live window-list verification.

The installed-client check requires a clean committed checkout, pinned Rust and
Xcode on macOS. Run `mise run sdk-tooling -- rust-c-consumers` after
`mise run prepare-native` to run it separately. The Rust client uses a local Git
mirror and fetches registry dependencies into a fresh cache before locked offline
checks. The C client runs the same ABI fixture as `check-binding c` against the
copied framework and its public header.
Both clients test synthetic placement and missing-display fallback.
For shallow checkouts, pass a complete repository/bundle with
`mise run sdk-tooling -- rust-c-consumers --git-source <path>`; retain results
with an unused `--evidence` path outside the checkout. This does not test remote
credentials, Windows DLLs or a framework rebuild.

`Artifacts/CWindowManagement.xcframework` and `Artifacts/native-build.json` are local
build outputs. Run `mise run prepare-native` before using the checkout
as a Swift dependency. It verifies the local framework and rebuilds it when required.
The build
generates the C header and module map under `crates/ffi/` and
bundles them in the XCFramework. Git ignores the local copies. To generate only
these files, run `mise run sdk-tooling -- c-headers generate`. Use
`mise run sdk-tooling -- xcframework --verify` to verify the bundled declarations
and framework receipt. Test-only Rust edits do not invalidate them.
The receipt records the native build policy and its inputs.
SDK Tooling reads original license files from the Cargo archives verified against
`Cargo.lock` and verifies the Rust library copyright HTML from the pinned
compiler. It combines those files and the retained notices in
`Resources/ThirdPartyNotices.txt`. Windows distributions include the original
files and their generated inventory under `ThirdParty/`.
The selected objc2 release archives omit their license text. The retained
`LICENSE.md` is identical across the crate commits recorded in the
[upstream notice index](ThirdParty/registry-upstream-notices.json).
All selected packages are used under their MIT option. The
retained [MIT text](https://github.com/madsmtm/objc2/blob/ee9a7ada2131f5944b8750428e265c15632f2a19/LICENSE-MIT.txt)
comes from the upstream commit that added the license bodies.

### Owned platform acceptance

GitHub Actions runs the same strict Swift tests and standalone Swift consumer
against the locally built framework on macOS 26 and 27. The public Windows x64 job
runs Rust tests.
In an owned ephemeral VM, `OwnedWindowListRuntimeTests` covers fixture-owned windows,
ordering, transparent-front-window hits and reads after closure. With
`WINDOW_MANAGEMENT_RUN_OWNED_CG_TESTS=1`, `VM_RUNNER_OWNED_VM=1` and controller source
commit/fingerprint variables retained, run
`mise exec -- swift test --filter OwnedWindowListRuntimeTests`. The fixture records
whether WindowServer lists the transparent window and changes no permissions/settings.

On an owned Windows 11 worker, use native Python, Rust and MSVC with the
`x86_64-pc-windows-msvc` Rust target and libraries. Install uv and cbindgen
from `mise.toml`. For ARM64, follow the
[Windows on Arm setup](https://github.com/naviapps/sdk-tooling#windows-on-arm).

Run the Windows gate through the SDK driver. Set `VM_RUNNER_ARTIFACTS_DIR` to a
fresh absolute path outside the checkout when retaining results.

```powershell
mise run sdk-tooling -- python distribution/verify_windows.py
```

The Windows x64 gate checks PE architecture, exports and CRT linkage, runs Rust
tests, and executes the C fixture against the receipt-matched DLL. Use the generated
`crates/ffi/include/window_management.h` with that DLL and import library.
Add `--desktop` on an owned graphical worker to exercise window geometry, state,
hit testing and close requests in a separate Win32 process. The hosted distribution
gate runs this fixture on Windows x64. Use `--build-only` to prepare the x64 DLL
and receipt.

The [selection benchmark](crates/core/examples/selection_benchmark.rs) runs with
`mise exec -- cargo run -p window-management --example selection_benchmark --release --locked --offline`.
It measures Rust selection across ten displays/ten spanning positions, excluding FFI
and OS calls. Record source, machine, toolchain and timings per result.

## License

This SDK is licensed under the [MIT License](LICENSE). Keep the notices included in
each distribution with redistributed artifacts.
