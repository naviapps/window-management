#!/usr/bin/env python3
"""Owned Windows CI acceptance and local artifact export for this SDK."""

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

from sdk_tooling import vm_environment as vm
from sdk_tooling.adapters import load, python_command, support_inputs, tooling_command
from sdk_tooling.artifacts import file_sha256
from sdk_tooling.distribution import ordinary_file, validate_package_names
from sdk_tooling.windows_delivery import RID
from sdk_tooling.workspaces import temporary_workspace


def main(root=None, argv=None):
    root = Path(root or Path(__file__).resolve().parents[1]).resolve()
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument(
        "--skip-desktop",
        action="store_true",
        help="Skip the separate-process desktop fixture",
    )
    parser.add_argument(
        "--native-only",
        action="store_true",
        help="Export the verified native build without packing a standalone Windows NuGet",
    )
    args = parser.parse_args(argv)
    output = vm.artifacts_dir()
    if sys.platform != "win32" or output is None:
        raise SystemExit("Use the owned Windows CI worker; artifact ownership must be explicit.")
    inputs = support_inputs(root)
    output.mkdir(parents=True, exist_ok=True)
    environment = {key.upper(): value for key, value in os.environ.items()}
    if not args.native_only:
        # The native driver checks the SDK. Packing also needs the host's x64 .NET environment.
        windows = load("windows")
        environment["DOTNET_BIN"] = windows.target_dotnet(
            windows.host_architecture(), "x64", environment
        )

    def run(command):
        subprocess.run([str(value) for value in command], cwd=root, env=environment, check=True)

    build = root / ".native-build"
    native_receipt = build / "windows" / RID / "native-build.json"
    accepted_packages = ()
    try:
        desktop = [] if args.skip_desktop else ["--desktop"]
        run(python_command(root, "distribution/verify_windows_native.py", *desktop))
        native_digest = file_sha256(native_receipt)
        if args.native_only:
            if inputs != support_inputs(root):
                raise ValueError("Build support changed during Windows x64 acceptance")
            return
        with temporary_workspace(build, prefix="windows-package-result-") as workspace:
            result = workspace / "package.txt"
            run(
                tooling_command(
                    "distribution", "pack-nuget", "--runtime", RID, "--result", result, root=root
                )
            )
            name = ordinary_file(workspace, result.name).read_text(encoding="utf-8")
        try:
            validate_package_names((name,))
        except ValueError:
            raise ValueError("Expected an ordinary NuGet package name from the packer") from None
        package = ordinary_file(build / "packages", name)
        package_receipt = ordinary_file(package.parent, name + ".json")
        receipt_bytes = package_receipt.read_bytes()
        receipt = json.loads(receipt_bytes)
        if (
            receipt.get("package") != name
            or receipt["runtimes"] != [RID]
            or receipt["nativeReceipts"] != {RID: native_digest}
            or receipt["sha256"] != file_sha256(package)
        ):
            raise ValueError("Windows package differs from the accepted x64 build")
        run(load("consumers.nuget").command(package))
        if inputs != support_inputs(root):
            raise ValueError("Build support changed during Windows x64 acceptance")
        if (
            receipt["sha256"] != file_sha256(package)
            or receipt_bytes != package_receipt.read_bytes()
            or native_digest != file_sha256(native_receipt)
        ):
            raise ValueError("Windows x64 package changed during installed consumer acceptance")
        accepted_packages = (package, package_receipt)
    finally:
        # Preserve owned native failure evidence too. The host retains these as opaque data.
        directories = (RID,) if args.skip_desktop else (RID, "desktop-acceptance")
        for name in directories:
            source = build / "windows" / name
            if source.is_dir():
                shutil.copytree(source, output / "sdk-windows" / name)
        for source in accepted_packages:
            destination = output / "sdk-packages" / source.name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, destination)


if __name__ == "__main__":
    main()
