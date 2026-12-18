# WindowManagement

Window geometry, display selection and native window management with Rust APIs.
Hosts own permission onboarding, product policy, persistence and UI.

## Documentation

- [Portable geometry and filters](#portable-geometry-and-filters).
- [Native macOS queries, hit testing, placement and Accessibility](docs/macos.md).
- [Windows behavior](#windows-behavior).
- [Development](#development) covers setup, checks and owned fixtures.

## Installation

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

See the [historical C ABI setup](https://github.com/naviapps/window-management/blob/818ff36508f3af8f2e96ba8cc750849e86cc78e8/README.md#c)
for an earlier published revision.

## Platform contracts

See the [native macOS guide](docs/macos.md) for queries and control.
The target application can constrain native operations and controls whether to
save its data. Close and state requests can finish later.

### Portable geometry and filters

Use [`PlacementRequest` and `MoveRequest`](crates/core/src/requests.rs) to
calculate frames from supplied geometry.
Use one coordinate space for all bounds, frames and points. Display selection
uses normalized full bounds, and placement and movement can use visible bounds.
Containing-window selection takes the greatest positive overlap. Ties prefer
center containment, then stable display order. Zero-sized windows use center
containment alone. Display order compares x, y, width and height, then identifier,
with absent identifiers last. Equal keys retain input order. A missing target
follows the requested fallback, and an empty display list produces no frame.

Placement defaults to the display containing the window, the visible display
area and zero inset. The stored JSON key for the display is `screen`. Movement
preserves relative position by default. The request codecs reject duplicate keys,
unknown fields and explicit nulls. Round trips preserve finite point coordinates,
including signed zero.

Use [`SnapshotFilter`](crates/core/src/snapshots.rs) for snapshot selection. Filters treat application identifiers as
opaque UTF-8 and match them byte for byte. Numeric conditions can reject a
candidate before the host resolves its application identifier. The JSON keys
are `includedOwnerApplicationIdentifiers` and `excludedOwnerApplicationIdentifiers`.
Hosts restoring filters saved with `includedOwnerBundleIdentifiers` or
`excludedOwnerBundleIdentifiers` rename those keys before decoding, preserving
their identifier arrays.

### Windows behavior

`WindowIdentity` captures HWND, process ID and thread ID. The SDK checks them before
control and around snapshot sampling. A malformed identity returns `InvalidInput`.
A captured window that disappeared or changed owners returns `TargetChanged`. These
checks are best effort because Windows can recycle handles. Rust `set_frame` returns
the actual, possibly constrained frame. State commands accept `WindowState::Normal`,
`Minimized` or `Maximized`.
Discovery does not activate windows. State commands retain native placement behavior.
Maximizing uses the activating `SW_SHOWMAXIMIZED`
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
[native guide](docs/macos.md).

## Repository layout

`crates/core/` owns the portable geometry, selection and request codecs.
`crates/macos/` and `crates/windows/` own the native adapters. The installed Rust
client lives in `fixtures/consumers/rust/`. The owned platform fixtures live in
`crates/macos/examples/` and `fixtures/acceptance/windows/`.

`ThirdParty/` retains separately sourced upstream notices for the objc2
dependencies whose Cargo archives omit their license text. The retained
`LICENSE.md` is identical across the crate commits recorded in the
[upstream notice index](ThirdParty/registry-upstream-notices.json). The selected
packages are used under their MIT option. The retained
[MIT text](ThirdParty/RegistryUpstream/objc2-upstream/LICENSE-MIT.txt) comes
from the upstream commit that added the license bodies.

## Development

### Setup and checks

For Rust changes, use the [pinned Rust toolchain](rust-toolchain.toml), run
`cargo fetch --locked` once, and run `mise run --skip-tools check-source` for
formatting, Clippy and workspace tests.

For the full macOS check, use Xcode on macOS 26 or later and mise 2026.10.15 or later.
Developer tools are selected in [`mise.toml`](mise.toml) and
[`rust-toolchain.toml`](rust-toolchain.toml).

```sh
mise trust mise.toml
mise install
mise exec -- cargo fetch --locked
mise run check
```

Fetching prepares the Cargo cache for locked offline checks. Use `mise run <task>`
to keep the pinned tools available in temporary clients.

| Task                 | SDK coverage                                                          |
| -------------------- | --------------------------------------------------------------------- |
| `check`              | Rust source checks and shared linting                                 |
| `check-source`       | Rust formatting, Clippy and workspace tests with `--locked --offline` |
| `check-quality`      | Shared source formatting, dependency and workflow checks              |
| `check-distribution` | Installed Rust consumer on macOS                                      |

Use `mise run sdk-tooling -- quality format` to format source and documentation.
The Rust tests cover geometry, display selection, JSON request contracts and
Core Graphics snapshot projection.

### Distribution verification

The `[distribution]` section of [`sdk-tooling.toml`](sdk-tooling.toml) selects this SDK's
macOS and Windows x64 checks. From a clean, committed checkout on macOS, run
`mise run check-distribution`. The installed Rust client uses a local Git mirror
and fetches registry dependencies into a fresh cache before locked offline checks.
It exercises placement, display selection and macOS window query entry points.

To run only the installed client, set `tooling` to a checkout of the SDK Tooling
revision pinned in `sdk-tooling.toml` and fetch the helper's locked dependencies
first.

```sh
mise exec -- cargo fetch --locked --manifest-path "$tooling/crates/cargo-registry/Cargo.toml"
mise run sdk-tooling -- rust-c-consumers --language rust
```

For a shallow checkout, pass a complete repository or bundle with
`--git-source <path>`. To retain results, pass an unused `--evidence` path outside
the checkout.

After the intended commit is on GitHub's `main`, run the hosted macOS and
Windows distribution checks from a checkout of that commit.

```sh
gh workflow run check-sdk-distribution.yml -R naviapps/sdk-tooling \
  -f sdk=window-management -f "revision=$(git rev-parse HEAD)"
```

### Owned platform acceptance

GitHub Actions runs Rust source checks on macOS 27 and Rust tests on Windows x64.
In an owned ephemeral VM, the Rust window-list fixture verifies fixture-owned
windows, ordering, transparent overlap and fresh reads after closure. Set
`VM_RUNNER_OWNED_VM=1` in the owned verification profile. VM Runner supplies
`VM_RUNNER_SOURCE_COMMIT` and `VM_RUNNER_SOURCE_FINGERPRINT`.

```sh
WINDOW_MANAGEMENT_RUN_OWNED_CG_TESTS=1 mise exec -- cargo run --locked \
  -p window-management-macos --example owned_window_list
```

The fixture records whether WindowServer lists the transparent window.

On an owned Windows 11 worker, use native Python, Rust and MSVC with the
`x86_64-pc-windows-msvc` Rust target and libraries. Install uv
from `mise.toml`. For ARM64, follow the
[Windows on Arm setup](https://github.com/naviapps/sdk-tooling#windows-on-arm).

Run the Windows gate through SDK Tooling. Set `VM_RUNNER_ARTIFACTS_DIR` to a
fresh absolute path outside the checkout when retaining results.

```powershell
mise run --skip-tools sdk-tooling -- windows-rust
```

The Windows x64 gate runs Rust tests and verifies the architecture of both
fixture executables. Add `--desktop` on an owned graphical worker to exercise
window geometry, state, hit testing and close requests in a separate Win32
process. The hosted distribution gate runs this fixture and retains the Rust
acceptance receipt with executable hashes and the desktop report.

The [selection benchmark](crates/core/examples/selection_benchmark.rs) runs with
`mise exec -- cargo run -p window-management --example selection_benchmark --release --locked --offline`.
It measures display selection across ten displays and ten spanning positions using
synthetic geometry. Record source, machine, toolchain and timings per result.

## License

This SDK is licensed under the [MIT License](LICENSE). Keep the notices included in
each distribution with redistributed artifacts.
