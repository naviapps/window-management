#!/usr/bin/env python3
"""Build and check the Windows x64 SDK and optionally exercise an owned desktop."""

import argparse
import hashlib
import json
import sys
from pathlib import Path

from sdk_tooling import windows
from sdk_tooling.manifest import read_section
from sdk_tooling.windows_delivery import TARGET, accept_x64


def run_desktop(candidate, run):
    build = candidate / "fixture-build"
    run(
        "cargo",
        "build",
        "-p",
        "window-management-windows",
        "--examples",
        "--target",
        TARGET,
        "--target-dir",
        build,
        "--locked",
        "--offline",
    )
    examples = build / TARGET / "debug/examples"
    target = examples / "window-acceptance-target.exe"
    controller = examples / "window-acceptance-controller.exe"
    windows.require_pe_machine(target, "x64")
    windows.require_pe_machine(controller, "x64")
    evidence = candidate / "desktop-acceptance"
    evidence.mkdir()
    run(controller, target, evidence)
    receipt = evidence / "result.json"
    if receipt.is_symlink() or not receipt.is_file():
        raise ValueError("Owned desktop acceptance did not produce its receipt")
    data = receipt.read_bytes()
    return {"sha256": hashlib.sha256(data).hexdigest(), "result": json.loads(data)}


def main(root=None, argv=None):
    root = Path(root or Path(__file__).resolve().parents[1]).resolve()
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    scope = parser.add_mutually_exclusive_group()
    scope.add_argument("--desktop", action="store_true", help="Run the owned desktop fixture")
    scope.add_argument(
        "--build-only", action="store_true", help="Build the native SDK without tests"
    )
    args = parser.parse_args(argv)
    if sys.platform != "win32":
        parser.error("Use an owned Windows worker for runtime acceptance")

    c_fixture = None if args.build_only else read_section(root, "checks")["bindings"]["abi_fixture"]
    host = accept_x64(
        root,
        c_fixture=c_fixture,
        receipt_name="window-management-windows.json",
        sdk_fixture=lambda candidate, run: {
            "desktopFixture": run_desktop(candidate, run) if args.desktop else None
        },
        build_only=args.build_only,
        require_fingerprint=False,
    )
    result = "SDK built" if args.build_only else "acceptance passed"
    print(f"Windows x64 window-management {result} on {host}.")


if __name__ == "__main__":
    main()
