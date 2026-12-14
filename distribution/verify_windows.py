#!/usr/bin/env python3
"""Check the Windows x64 Rust SDK and optionally exercise a fixture-owned desktop."""

import argparse
import hashlib
import json
import os
import platform
import subprocess
import sys
from pathlib import Path
from tempfile import mkdtemp

from sdk_tooling import artifacts, windows
from sdk_tooling import vm_environment as vm
from sdk_tooling.adapters import support_inputs
from sdk_tooling.distribution import ordinary_file
from sdk_tooling.windows_delivery import RID, TARGET, acceptance_source, locked_fetch_args
from sdk_tooling.workspaces import temporary_workspace


def build_examples(build, run):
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
    return target, controller


def run_desktop(controller, target, evidence, run):
    run(controller, target, evidence)
    receipt = ordinary_file(evidence, "result.json")
    data = receipt.read_bytes()
    result = json.loads(data)
    if not isinstance(result, dict) or result.get("status") != "passed":
        raise ValueError("Owned window acceptance did not pass")
    return {"sha256": hashlib.sha256(data).hexdigest(), "result": result}


def acceptance_output(root, environment):
    if (runner_temp := environment.get("RUNNER_TEMP")) is not None:
        temporary = Path(runner_temp)
        if not temporary.is_absolute() or not temporary.is_dir():
            raise ValueError("Set RUNNER_TEMP to an absolute runner temporary directory")
        return temporary / "sdk-acceptance"
    return vm.artifacts_dir(environment) or root / ".native-build"


def accept(root, environment, *, desktop=False):
    def source_identity():
        return acceptance_source(
            root, match_actions=True, environment=environment, require_fingerprint=False
        )

    commit, fingerprint = source_identity()
    support = support_inputs(root)
    output_parent = acceptance_output(root, environment)
    if output_parent.is_symlink() or output_parent.is_junction():
        raise ValueError("Windows acceptance output requires its own directory")
    host = windows.host_architecture()
    env, _ = windows.native_msvc_environment(host, environment, target_architecture="x64")
    env.pop("CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER", None)
    env["RUSTUP_AUTO_INSTALL"] = "0"

    def run(*command):
        subprocess.run(command, cwd=root, env=env, check=True)

    packages = (
        "-p",
        "window-management",
        "-p",
        "window-management-windows",
        "--target",
        TARGET,
        "--locked",
        "--offline",
    )
    run(*locked_fetch_args(notice_targets=()))
    run("cargo", "clippy", *packages, "--all-targets", "--", "-D", "warnings")
    run("cargo", "test", *packages)
    with temporary_workspace(None, prefix="window-management-x64-") as build:
        target, controller = build_examples(build, run)
        output_parent.mkdir(parents=True, exist_ok=True)
        output = Path(mkdtemp(dir=output_parent, prefix="window-management-windows-"))
        inventory = artifacts.hashes((target, controller), target.parent)
        desktop_result = (
            run_desktop(controller, target, output / "desktop", run) if desktop else None
        )
        if artifacts.hashes((target, controller), target.parent) != inventory:
            raise ValueError("Rust window fixture binaries changed during acceptance")
        if source_identity() != (commit, fingerprint) or support_inputs(root) != support:
            raise ValueError("Window Management sources or tools changed during Windows acceptance")
        receipt = output / "window-management-windows.json"
        artifacts.write_json(
            receipt,
            {
                "source": commit,
                "workspaceFingerprint": fingerprint,
                "target": TARGET,
                "runtime": RID,
                "hostArchitecture": host,
                "supportInputs": support,
                "os": platform.platform(),
                "run": env.get("GITHUB_RUN_ID"),
                "attempt": env.get("GITHUB_RUN_ATTEMPT"),
                "desktopExecutables": inventory,
                "desktopFixture": desktop_result,
            },
        )
    print(f"Windows x64 Window Management Rust acceptance passed on {host}.")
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
