#!/usr/bin/env python3
"""Build and check the Windows x64 SDK and optionally an owned desktop fixture."""

import argparse
import os
import shutil
import sys
from pathlib import Path

from sdk_tooling.adapters import load, support_inputs
from sdk_tooling.c_headers import prepare_generated
from sdk_tooling.manifest import read_section
from sdk_tooling.native_plan import ffi_product, sdk_relative_path
from sdk_tooling.windows_delivery import RID, TARGET, X64Acceptance, locked_fetch_args
from sdk_tooling.workspaces import temporary_workspace


def main(root=None, argv=None):
    root = Path(root or Path(__file__).resolve().parents[1]).resolve()
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument(
        "--desktop", action="store_true", help="Run this SDK's separate-process desktop fixture"
    )
    parser.add_argument(
        "--build-only",
        action="store_true",
        help="Build and verify native outputs without rerunning tests",
    )
    parser.add_argument(
        "--package-source",
        action="append",
        default=[],
        help="Private/local NuGet source for managed consumers",
    )
    args = parser.parse_args(argv)
    if sys.platform != "win32":
        raise SystemExit("Native Windows is required; cross-compilation is not runtime acceptance.")
    if args.build_only and args.desktop:
        parser.error("--build-only and --desktop select different validation scopes")
    verify_native(
        root, desktop=args.desktop, build_only=args.build_only, package_sources=args.package_source
    )


def verify_native(root, *, desktop=False, build_only=False, package_sources=()):
    """Verify the native build and return its checked x64 execution environment."""
    inputs = support_inputs(root)
    native = ffi_product(root)
    windows = load("windows")
    acceptance = X64Acceptance(root)
    env, host, dotnet = acceptance.env, acceptance.host, acceptance.dotnet
    env["DOTNET_BIN"] = dotnet
    run = acceptance.run

    run(*locked_fetch_args())
    prepare_generated(root)
    destination = windows.build_library(native, env, acceptance.tools, "x64", native_host=host)
    if inputs != support_inputs(root):
        raise ValueError("Build support changed during the Windows x64 build")
    if build_only:
        print(f"{root.name} Windows x64 artifact built on {host}. Fixtures did not run.")
        return acceptance
    run("cargo", "test", "--workspace", "--locked", "--offline", "--target", TARGET)
    build = root / ".native-build"
    artifacts = load("artifacts")
    with (
        artifacts.build_lock(build),
        temporary_workspace(build, prefix="windows-bindings-") as candidate,
    ):
        library, import_library, receipt = acceptance.stage(native, destination, candidate)
        native_files = (library, import_library)
        expected = {path.name: receipt["outputs"][path.name] for path in native_files}

        def verify_candidate():
            if artifacts.hashes(native_files, candidate) != expected:
                raise ValueError("Staged Windows files changed during binding acceptance")

        windows.require_pe_machine(library, "x64")
        bindings = load("binding_checks")
        fixture = read_section(root, "checks")["bindings"]["abi_fixture"]
        acceptance.run_c(
            root / sdk_relative_path(root, fixture, "C ABI fixture"),
            include_directory=native.ffi / "include",
            import_library=import_library,
        )
        verify_candidate()
        sources = [value for source in package_sources for value in ("--package-source", source)]
        run(*bindings.command("dotnet", "--native-root", candidate, *sources))
        verify_candidate()
        if desktop:
            run_desktop(root, dotnet, env, library, package_sources, run)
            verify_candidate()
    if inputs != support_inputs(root):
        raise ValueError("Build support changed during Windows x64 fixture checks")
    print(
        root.name
        + " Windows x64 build/C/managed checks"
        + (" and owned desktop fixture" if desktop else "")
        + f" passed on {host}."
    )
    return acceptance


def require_x64_desktop_target(executable):
    error = "Owned desktop target must be an x64 PE executable"
    with executable.open("rb") as stream:
        dos = stream.read(64)
        if len(dos) != 64 or dos[:2] != b"MZ":
            raise ValueError(error)
        stream.seek(int.from_bytes(dos[60:64], "little"))
        header = stream.read(26)
    executable_image = 0x0002
    dll = 0x2000
    characteristics = int.from_bytes(header[22:24], "little")
    if (
        header[:6] != b"PE\0\0\x64\x86"
        or int.from_bytes(header[20:22], "little") < 2
        or characteristics & (executable_image | dll) != executable_image
        or header[24:26] != b"\x0b\x02"
    ):
        raise ValueError(error)


def run_desktop(root, dotnet, env, library, sources, run):
    project = root / "fixtures/acceptance/windows/host/WindowManagement.WindowsAcceptance.csproj"
    target_directory = root / "target"
    run(
        "cargo",
        "build",
        "-p",
        "window-management-windows",
        "--example",
        "window-acceptance-target",
        "--target",
        TARGET,
        "--target-dir",
        target_directory,
        "--locked",
        "--offline",
    )
    executable = target_directory / TARGET / "debug/examples/window-acceptance-target.exe"
    require_x64_desktop_target(executable)
    with load("workspaces").temporary_workspace(
        root / ".native-build", prefix="desktop-consumer-"
    ) as app:
        load("dotnet").build_managed(
            dotnet,
            project,
            cwd=root,
            env=env,
            nuget_config=root / "bindings/dotnet/NuGet.Config",
            sources=sources,
            properties={
                "RuntimeIdentifier": RID,
                "UseAppHost": "false",
                "UseSharedCompilation": "false",
                # Keep the value unchanged when MSBuild evaluates it for style checks.
                "OutDir": f"{app}{os.sep}",
                "ArtifactsPath": str(app / "artifacts"),
            },
            verify_style=True,
        )
        load("artifacts").stage_native(library, app / library.name)
        shutil.copyfile(executable, app / executable.name)
        run(
            dotnet,
            app / (project.stem + ".dll"),
            root / ".native-build/windows/desktop-acceptance",
        )


if __name__ == "__main__":
    main()
