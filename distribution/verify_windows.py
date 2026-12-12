#!/usr/bin/env python3
"""Owned Windows CI acceptance and local artifact export for this SDK."""

import argparse
import json
import shutil
import sys
from pathlib import Path

from sdk_tooling import vm_environment as vm
from sdk_tooling.adapters import load, support_inputs
from sdk_tooling.artifacts import file_sha256
from sdk_tooling.nuget import pack_declared, package_snapshot
from sdk_tooling.windows_delivery import RID

from distribution.verify_windows_native import verify_native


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

    build = root / ".native-build"
    native_receipt = build / "windows" / RID / "native-build.json"
    accepted_packages = ()
    try:
        acceptance = verify_native(root, desktop=not args.skip_desktop)
        native_digest = file_sha256(native_receipt)
        if args.native_only:
            if inputs != support_inputs(root):
                raise ValueError("Build support changed during Windows x64 acceptance")
            return
        package = pack_declared(root, (RID,), environment=acceptance.env)
        if package.parent != build / "packages":
            raise ValueError("Expected the Windows NuGet package inside the SDK's package feed")
        accepted = package_snapshot(package, runtimes=(RID,))
        if json.loads(accepted[1]).get("nativeReceipts") != {RID: native_digest}:
            raise ValueError("Windows package differs from the accepted x64 build")
        acceptance.run(*load("consumers.nuget").command(package))
        if inputs != support_inputs(root):
            raise ValueError("Build support changed during Windows x64 acceptance")
        if accepted != package_snapshot(package, runtimes=(RID,)) or native_digest != file_sha256(
            native_receipt
        ):
            raise ValueError("Windows x64 package changed during installed consumer acceptance")
        accepted_packages = (package, package.with_suffix(".nupkg.json"))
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
