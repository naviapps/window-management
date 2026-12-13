#!/usr/bin/env python3
"""Build and check the Windows x64 SDK and optionally exercise an owned desktop."""

import argparse
import hashlib
import json
import platform
import subprocess
import sys
from pathlib import Path

from sdk_tooling import artifacts, c_compiler, windows
from sdk_tooling import vm_environment as vm
from sdk_tooling.adapters import support_inputs
from sdk_tooling.c_headers import prepare_generated
from sdk_tooling.manifest import read_section
from sdk_tooling.native_plan import ffi_product, sdk_relative_path
from sdk_tooling.windows_delivery import (
    RID,
    TARGET,
    acceptance_source,
    export_native,
    locked_fetch_args,
    stage_verified_library,
)
from sdk_tooling.workspaces import temporary_workspace


def source_identity(root, environment):
    return vm.source_identity(environment, require_fingerprint=False) or acceptance_source(
        root, match_actions=True, environment=environment
    )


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

    host = windows.host_architecture()
    env, tools = windows.native_msvc_environment(host, target_architecture="x64")
    env["RUSTUP_AUTO_INSTALL"] = "0"

    def run(*command):
        subprocess.run(command, cwd=root, env=env, check=True)

    identity = None if args.build_only else source_identity(root, env)
    support = support_inputs(root)
    run(*locked_fetch_args())
    prepare_generated(root, env=env)
    native = ffi_product(root)
    built = windows.build_library(native, env, tools, "x64", native_host=host)
    if args.build_only:
        if support_inputs(root) != support:
            raise ValueError("SDK inputs changed during the Windows build")
        print(f"Windows x64 window-management SDK built on {host}.")
        return

    workspace = ("--workspace", "--target", TARGET, "--locked", "--offline")
    run("cargo", "clippy", *workspace, "--all-targets", "--", "-D", "warnings")
    run("cargo", "test", *workspace)

    output_dir = root / ".native-build"
    evidence_dir = vm.artifacts_dir(env) or output_dir
    with (
        artifacts.build_lock(output_dir),
        temporary_workspace(output_dir, prefix="windows-x64-") as candidate,
    ):
        verified, native_receipt = windows.verify_artifact(native, "x64", environment=env)
        toolchain = {"backend": "msvc", "host": windows.MSVC_TARGETS[host], "target": TARGET}
        if verified != built or native_receipt.get("toolchain") != toolchain:
            raise ValueError("Windows x64 library differs from the selected host build")

        dll, import_library = stage_verified_library(native, built, candidate, native_receipt)
        outputs = native_receipt["outputs"]
        native_receipt_digest = artifacts.file_sha256(built / "native-build.json")
        windows.require_pe_machine(dll, "x64")
        executable = candidate / "abi.exe"
        fixture = read_section(root, "checks")["bindings"]["abi_fixture"]
        c_compiler.compile_c(
            root / sdk_relative_path(root, fixture, "C ABI fixture"),
            output=executable,
            compiler=[tools / "cl.exe"],
            include_dirs=[native.ffi / "include"],
            libraries=[import_library],
            style="msvc",
            cwd=candidate,
            env=env,
        )
        windows.require_pe_machine(executable, "x64")
        run(executable)
        expected = {file.name: outputs[file.name] for file in (dll, import_library)}
        if artifacts.hashes((dll, import_library), candidate) != expected:
            raise ValueError("Staged Windows files changed during acceptance")
        desktop = run_desktop(candidate, run) if args.desktop else None
        if source_identity(root, env) != identity or support_inputs(root) != support:
            raise ValueError("SDK inputs changed during Windows acceptance")
        if windows.verify_artifact(native, "x64", environment=env) != (built, native_receipt):
            raise ValueError("The Windows native build changed during acceptance")
        evidence_dir.mkdir(parents=True, exist_ok=True)
        if evidence_dir.resolve() != output_dir.resolve():
            export_native(
                built, outputs | {"native-build.json": native_receipt_digest}, evidence_dir
            )
        source, fingerprint = identity
        receipt = {
            "source": source,
            "workspaceFingerprint": fingerprint,
            "target": TARGET,
            "runtime": RID,
            "hostArchitecture": host,
            "supportInputs": support,
            "os": platform.platform(),
            "exports": native_receipt["exports"],
            "run": env.get("GITHUB_RUN_ID"),
            "attempt": env.get("GITHUB_RUN_ATTEMPT"),
            "desktopFixture": desktop,
            "nativeBuildSha256": native_receipt_digest,
            "dllSha256": expected[dll.name],
        }
        artifacts.write_json(evidence_dir / "window-management-windows.json", receipt)
    print(f"Windows x64 window-management acceptance passed on {host}.")


if __name__ == "__main__":
    main()
