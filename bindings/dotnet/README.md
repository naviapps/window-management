# NaviApps.WindowManagement

Calculate window frames, select displays and filter snapshots with the shared
Rust core. The package targets .NET 10 and includes native assets for macOS 26
or later on ARM64 and x64, and Windows x64. On Windows 11 ARM64, use x64 .NET
under emulation.

## Install

Choose a full public WindowManagement commit. Download the combined NuGet
package and receipt from a successful [SDK distribution run](https://github.com/naviapps/sdk-tooling/actions/workflows/check-sdk-distribution.yml)
for that exact commit while its artifacts are available.

To build a local package, check out the same commit. On macOS, pack the two
macOS runtimes from the tracked framework using the [local package commands](https://github.com/naviapps/window-management#consumers-artifacts-and-packages).
For a Windows x64 package, use the [Windows build and package instructions](https://github.com/naviapps/window-management#owned-platform-acceptance).

Verify the package's SHA-256 against the receipt. In a new directory, use
the version in the package filename and the absolute path to the local feed.

```sh
dotnet new console --framework net10.0 --no-restore
dotnet package add NaviApps.WindowManagement --version "[0.1.0]" --no-restore
dotnet restore --source "/absolute/path/to/sdk-packages" --packages ./.nuget-packages
```

Choose a fresh cache directory each time you switch between candidate packages
with the same version. Package consumers need only .NET and the supplied native
assets.

## Calculate a frame

Replace `Program.cs` with this example and run `dotnet run --no-restore`.
It prints `720` without querying or controlling desktop windows.

```csharp
using NaviApps.WindowManagement;

var leftHalf = Geometry.Grid(new Rect(0, 0, 1440, 900), 2, 1, 0, 0);
Console.WriteLine(leftHalf.Width);
```

Use `WindowsDesktop` on Windows for live queries and control. Capture a
`WindowIdentity` before issuing a command. See the
[Windows contract](https://github.com/naviapps/window-management#windows-behavior),
the [shared geometry and JSON guide](https://github.com/naviapps/window-management/blob/main/docs/swift.md)
and the [maintainer packaging instructions](https://github.com/naviapps/window-management#consumers-artifacts-and-packages).
