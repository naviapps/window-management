#!/usr/bin/env python3
"""Check the Windows x64 Rust SDK and optionally exercise a fixture-owned desktop."""

import argparse
import hashlib
import json
import os
import sys
from pathlib import Path

from sdk_tooling.distribution import ordinary_file
from sdk_tooling.windows_delivery import TARGET
from sdk_tooling.windows_rust_acceptance import FixtureInventory, RustAcceptance, fixture_executable
from sdk_tooling.workspaces import temporary_workspace


def run_desktop(controller, target, evidence, run):
    run(controller, target, evidence)
    receipt = ordinary_file(evidence, "result.json")
    data = receipt.read_bytes()
    result = json.loads(data)
    if not isinstance(result, dict) or result.get("status") != "passed":
        raise ValueError("Owned window acceptance did not pass")
    return {"sha256": hashlib.sha256(data).hexdigest(), "result": result}


def accept(root, environment, *, desktop=False):
    acceptance = RustAcceptance(root, environment)
    acceptance.fetch()
    acceptance.check("-p", "window-management", "-p", "window-management-windows")
    with temporary_workspace(None, prefix="window-management-x64-") as build:
        build = build.resolve()
        acceptance.build("-p", "window-management-windows", "--examples", target_dir=build)
        examples = build / TARGET / "debug/examples"
        target = fixture_executable(examples, "window-acceptance-target.exe")
        controller = fixture_executable(examples, "window-acceptance-controller.exe")
        output = acceptance.output("window-management-windows-")
        inventory = FixtureInventory(target.parent, (target, controller))
        desktop_result = (
            run_desktop(controller, target, output / "desktop", acceptance.run) if desktop else None
        )
        inventory.verify_unchanged("Rust window fixture binaries changed during acceptance")
        acceptance.verify_source(
            "Window Management sources or tools changed during Windows acceptance"
        )
        receipt = output / "window-management-windows.json"
        acceptance.write_receipt(
            receipt,
            {"desktopExecutables": inventory.hashes, "desktopFixture": desktop_result},
        )
    print(f"Windows x64 Window Management Rust acceptance passed on {acceptance.host}.")
    print(f"Accepted Windows evidence: {receipt}")
    return receipt


def main(root=None, argv=None):
    root = Path(root or Path(__file__).resolve().parents[1]).resolve()
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--desktop", action="store_true", help="Run the owned desktop fixture")
    args = parser.parse_args(argv)
    if sys.platform != "win32":
        parser.error("Use an owned Windows worker for runtime acceptance")

    accept(root, os.environ, desktop=args.desktop)


if __name__ == "__main__":
    main()
