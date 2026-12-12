# WindowManagement

Rust-backed window geometry, display selection and native window management.
Swift/AppKit and .NET adapters share the same deterministic core. Hosts own permission
onboarding, product policy, persistence and UI.

## Documentation

- [Geometry, filters and requests](docs/swift.md) for Swift and .NET.
- [Native macOS queries, hit testing, placement and Accessibility](docs/swift-macos.md).
- [Windows behavior](#windows-behavior).
- [Development](#development): setup, checks, native artifacts, packages and owned fixtures.

## Installation

### Swift

Check out the desired SDK revision and run `mise exec -- make prepare-native`
after installing the [development tools](#setup-and-checks). From your Swift
package, use a local dependency on that checkout. Select `WindowManagement`
for values and codecs or `WindowManagementMacOS` for native macOS control.
Existing revisions that bundle the framework can still be consumed by their
original Git pins.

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

The native ABI is 8. Keep headers and native libraries from the same SDK build.
`window_management_macos_window_list` returns owned JSON for visible windows,
point hits, a known window, or its owner PID. A null result means the system list
is unavailable. Destroy a result with `window_management_json_destroy`.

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

### .NET

The [.NET guide](bindings/dotnet/README.md) shows how to restore the combined
`NaviApps.WindowManagement` package and run its geometry API on .NET 10.

## Usage

Calculate a frame from synthetic geometry without querying or controlling desktop windows:

```swift
import CoreGraphics
import WindowManagement

let leftHalf = WindowPlacementCalculator.frame(
  for: .grid(columns: 2, rows: 1, column: 0, row: 0, columnSpan: 1, rowSpan: 1),
  in: CGRect(x: 0, y: 0, width: 1440, height: 900)
)
```

For live macOS placement, call the native adapter from the main actor after the
host has obtained Accessibility permission:

```swift
import WindowManagement
import WindowManagementMacOS

@MainActor
func placeFocusedWindow() throws {
  try WindowPlacer().place(
    .centered(widthRatio: 0.8, heightRatio: 0.8),
    for: .focused,
    displayFallback: .none
  )
}
```

## Platform contracts

See the [shared geometry, snapshot filters and JSON contracts](docs/swift.md)
and the [native macOS guide](docs/swift-macos.md). Native operations can be
constrained by the target application. Close and state requests can finish
later, and the target application controls saving data.

### Windows behavior

`WindowIdentity` captures HWND, process ID and thread ID. The SDK checks them before
control and around snapshot sampling. A malformed identity returns `InvalidInput`.
A captured window that disappeared or changed owners returns `TargetChanged`. These
checks are best effort because Windows can recycle handles. .NET `SetFrame` returns
the actual, possibly constrained frame and reports typed `WindowOperationException`
failures. Rust state commands accept `WindowState::Normal`, `Minimized` or `Maximized`.
Raw operation codes stay at the C boundary. Discovery does not activate windows. State
commands retain native placement behavior. Maximizing uses the activating `SW_SHOWMAXIMIZED`
state documented by [Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-showwindow).
Immediate state readback does not wait for application UI work to finish.

Visible enumeration excludes [DWM-cloaked windows](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute),
including those hidden on other virtual desktops; explicit identity queries can inspect
them. `foreground_window()` / `WindowsDesktop.GetForegroundWindow()` read the foreground
window snapshot without activation or keyboard-focus queries. Use `foreground_window_identity()`
or `WindowsDesktop.GetForegroundWindowIdentity()` to capture only the HWND, process and thread
for later control. This path samples the foreground handle before and after reading ownership
and can report `Unavailable` or `TargetChanged`. It reads no title, frame or state, and leaves
the caller's DPI context unchanged. The former Rust `focused_window()`
spelling is removed. Windows snapshots supply no application identifier. For
application-ID filters, pass an opaque identifier to `filter.Includes(snapshot, identifier)`
or provide an owner resolver to `WindowsDesktop.GetWindows(filter, resolveOwnerApplicationIdentifier)`.
Rust tests numeric conditions before reading frames, titles or window state. When the
filter has application conditions, the adapter calls the resolver after native traversal.
An unresolved owner cannot satisfy an application include set. Both query forms retain
native z order and require live filters.

Windows uses physical virtual-desktop pixels. Point queries sample the pixel at
each coordinate's floor. This follows the [native rectangle convention](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getwindowrect)
of including the top and left edges and excluding the bottom and right edges. Frame
commands round coordinates to the nearest pixel and restore the caller's thread DPI
context after readback. Placement and adjacent-display movement plan from the captured
frame and monitor bounds. Title and state are sampled when returning the result.

`WindowsDesktop.HitTest(x, y, filter)` selects the first visible, non-minimized
top-level window whose bounds contain the point and match the optional filter.
The native search filters by window and process IDs and stops at its first stable
match. This overload has no application identifiers. The resolver overload samples
only numeric matches, then calls the resolver outside the native enumeration until
one matches the application conditions. A failed enumeration returns
`SourceUnavailable`. No matching bounds or an invalid point returns
`NoMatchingWindowAtPoint`. These are values in
`WindowHitTestResult.MissReason`. A hit provides the captured `Snapshot`.
`GetWindowAt(x, y)` returns the root of the Win32 input hit at the requested pixel.

Windows close requests post an ordinary close after identity validation. Applications
may prompt, refuse or complete later; there is no process termination, keyboard shortcut
or replacement-window fallback. macOS command details belong to the
[native guide](docs/swift-macos.md).

## Repository layout

`crates/` owns Rust, Windows resources and the C ABI; `Sources/` / `Tests/` own Swift
source and tests. Managed projects live in `bindings/dotnet/` and independent clients in
`fixtures/consumers/`. The separate-process Windows desktop fixture lives in
`fixtures/acceptance/windows/`. The `[native]` section of [`sdk-tooling.toml`](sdk-tooling.toml)
selects the framework in `Artifacts/`.
Upstream notices are retained in `ThirdParty/`. Package and Windows acceptance drivers are in
`distribution/`.

## Development

### Setup and checks

From the SDK root, use Swift 6.3 or later on macOS 26 or later and mise 2026.10.15
or later. Review [`mise.toml`](mise.toml) and
[`rust-toolchain.toml`](rust-toolchain.toml) for developer tools. The SDK Tooling
revision and NuGet package inputs are declared in [`sdk-tooling.toml`](sdk-tooling.toml).

```sh
mise trust mise.toml
mise install
mise exec -- rustup target add aarch64-apple-darwin x86_64-apple-darwin
mise exec -- cargo fetch --locked
mise exec -- make check
```

Fetching prepares the Cargo cache for locked offline checks. Use
`mise exec -- make <target>` so pinned tools remain available in temporary clients.

| Target                             | SDK coverage                                                                            |
| ---------------------------------- | --------------------------------------------------------------------------------------- |
| `check`                            | Lint, Rust tests and Clippy, strict Swift tests, Swift consumer and managed compilation |
| `check-distribution`               | Framework, Swift release build, distribution fixtures and installed clients             |
| `test-rust`                        | Clippy and workspace tests with `--locked --offline`                                    |
| `test-consumer`                    | Both Swift products installed with synthetic providers                                  |
| `test-installed-consumers`         | Independent Rust Git client and installed-framework C client                            |
| `test-c` / `test-dotnet`           | Native C / managed boundary fixtures against the framework                              |
| `check-header`                     | Compare the generated C header and module map with the bundled framework                |
| `prepare-native` / `native-verify` | Build when required / verify the universal macOS framework and receipt                  |

Use `mise exec -- make lint` to check owned source and `mise exec -- make format`
to format it. Set `DOTNET_BIN` to the absolute path of a .NET executable to
override the default in binding and package checks.
The Rust integration suite covers geometry, display selection and the JSON contracts
for placement and movement requests.
Language and installed-consumer fixtures also check coordinate marshalling, typed
results, raw-byte and Codable projection, native ownership and the public entry points.

### Distribution verification

The `[distribution]` section of [`sdk-tooling.toml`](sdk-tooling.toml) selects this SDK's
macOS and Windows x64 checks. From a clean, committed checkout on macOS:

```sh
mise exec -- make check-distribution
```

After the intended commit is on GitHub's `main`, run the hosted macOS and
Windows distribution checks from a checkout of that commit:

```sh
gh workflow run check-sdk-distribution.yml -R naviapps/sdk-tooling \
  -f sdk=window-management -f "revision=$(git rev-parse HEAD)"
```

### Consumers, artifacts and packages

The Swift fixture installs only the manifest, sources, framework, notices and license.
It tests geometry/filtering and `WindowPlacer` through
synthetic providers, including failure before frame access with no displays. It never
queries or controls desktop windows; the installed tree contains no Rust or SDK tooling.

`test-installed-consumers` requires a clean committed checkout, pinned Rust and Xcode on
macOS. The Rust client uses a local Git mirror and fetches registry
dependencies into a fresh cache before locked offline checks. The C client runs the
same ABI fixture as `test-c` using the copied framework and its public header.
Both clients test synthetic placement and missing-display fallback.
For shallow checkouts, pass a complete repository/bundle with
`mise run sdk-tooling -- rust-c-consumers --git-source <path>`; retain results
with an unused `--evidence` path outside the checkout. This does not test remote
credentials, Windows DLLs or a framework rebuild.

`Artifacts/CWindowManagement.xcframework` and `Artifacts/native-build.json` are local
build outputs. Run `mise exec -- make prepare-native` before using the checkout
as a Swift dependency. It verifies the local framework and rebuilds it when required.
The build
generates the C header and module map under `crates/ffi/` and
bundles them in the XCFramework. Git ignores the local copies. To generate only
these files, run `mise exec -- make generate-header`. Use `mise exec -- make native-verify`
to verify the bundled declarations and framework receipt. Test-only Rust edits do not invalidate them.
The receipt records the native build policy and its inputs.
The framework combines original notices in `Resources/ThirdPartyNotices.txt`; originals
and Rust provenance remain in `ThirdParty/` and accompany selected NuGet runtimes.
The selected objc2 release archives omit their license text. The retained
`LICENSE.md` is identical across the crate commits recorded in the registry
notice manifest. All selected packages are used under their MIT option. The
retained [MIT text](https://github.com/madsmtm/objc2/blob/ee9a7ada2131f5944b8750428e265c15632f2a19/LICENSE-MIT.txt)
comes from the upstream commit that added the license bodies.

Build Windows assets on Windows and retain the DLL and receipt in
`.native-build/windows/win-x64`. On macOS, pack and test the prepared framework
directly from a clean checkout after [setup](#setup-and-checks):

```sh
mise run sdk-tooling -- distribution pack-nuget --runtime osx-arm64 --runtime osx-x64
mise run sdk-tooling -- nuget-consumer .native-build/packages/NaviApps.WindowManagement.0.1.0.nupkg
```

The package fixture in `fixtures/consumers/dotnet/Program.cs` runs after
receipt and byte checks in an isolated restore. JSON reflection is disabled, so
the installed fixture checks that typed snapshot filters and Rust-owned codecs
work without it. For a private/local feed, run
`mise run sdk-tooling -- distribution pack-nuget` with the same runtime
flags and `--package-source <directory>`. The optional
`nuget-consumer --dependency <nupkg>` adds dependencies to its empty feed.
Cross-OS packing checks provenance, while Mach-O/signature
inspection must happen on macOS. The [distribution workflow](#distribution-verification)
packs its regenerated framework and the accepted Windows DLL as
`osx-arm64`, `osx-x64` and `win-x64` in one NuGet package. Independent macOS
and Windows consumers run the same package bytes. Select `windows-on-arm` when
dispatching to test the x64 package on an additional Windows on Arm runner.
DesktopActions resolves its WindowManagement dependency by its pinned commit.
Each runtime's receipt must verify against this checkout before packing.
Packages and receipts remain local or CI artifacts until separately published.

### Owned platform acceptance

GitHub Actions runs the same strict Swift tests and standalone Swift consumer
against the locally built framework on macOS 26 and 27. The public Windows x64 job
runs Rust and .NET binding tests.
In an owned ephemeral VM, `OwnedWindowListRuntimeTests` covers fixture-owned windows,
ordering, transparent-front-window hits and reads after closure. With
`WINDOW_MANAGEMENT_RUN_OWNED_CG_TESTS=1`, `VM_RUNNER_OWNED_VM=1` and controller source
commit/fingerprint variables retained, run
`mise exec -- swift test --filter OwnedWindowListRuntimeTests`. The fixture records
whether WindowServer lists the transparent window and changes no permissions/settings.

On an owned Windows 11 worker, use Python, Rust and MSVC matching the worker's
architecture, the `x86_64-pc-windows-msvc` Rust standard library and the x64 .NET SDK
pinned in `global.json`. Use a short checkout path such as `C:\w\wm`. Install the uv
and cbindgen versions pinned in `mise.toml`. On x64, put the pinned SDK on `PATH`.
On ARM64, set `DOTNET_BIN` to the absolute x64 executable and follow the
[Windows on Arm setup](https://github.com/naviapps/sdk-tooling#windows-on-arm).

Run the Windows gate through the SDK driver. If the worker has no
`VM_RUNNER_ARTIFACTS_DIR`, set it to a fresh absolute path outside the checkout.

```powershell
mise run sdk-tooling -- python distribution/verify_windows.py
```

The Windows x64 gate checks PE architecture, exports, CRT linkage, Rust and C fixtures,
managed contracts, and an installed NuGet client. It collects the native receipt,
desktop evidence and accepted package in the artifact directory. Use the generated
`crates/ffi/include/window_management.h` with the matching DLL and import library.
The desktop fixture uses the managed API to control and close a separate owned
x64 Win32 window compiled from Rust. It records the host and managed process architecture.

To run the steps separately, use
`mise run sdk-tooling -- python distribution/verify_windows_native.py --desktop`,
then run the [package and consumer commands](#consumers-artifacts-and-packages)
with `--runtime win-x64` on the packer. On the native driver, `--build-only`
prepares the x64 DLL and receipt without running the fixtures.

The [selection benchmark](crates/core/examples/selection_benchmark.rs) runs with
`mise exec -- cargo run -p window-management --example selection_benchmark --release --locked --offline`.
It measures Rust selection across ten displays/ten spanning positions, excluding FFI
and OS calls. Record source, machine, toolchain and timings per result.

## License

This SDK is licensed under the [MIT License](LICENSE). Keep the
[third-party notices](ThirdParty/) with redistributed artifacts.
