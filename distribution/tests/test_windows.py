"""Check Python Windows x64 producer and consumer routing without a Windows worker."""

import hashlib
import importlib
import json
import os
import struct
import sys
import tempfile
import unittest
from contextlib import nullcontext
from pathlib import Path
from unittest.mock import Mock, call, patch

from sdk_tooling import artifacts, windows_delivery

build = importlib.import_module("distribution.verify_windows_native")
ci = importlib.import_module("distribution.verify_windows")


class WindowsToolsTests(unittest.TestCase):
    def test_windows_build_selects_native_tools_for_the_x64_target(self):
        for host in ("x64", "arm64"):
            with (
                self.subTest(host=host),
                tempfile.TemporaryDirectory() as directory,
            ):
                root = Path(directory).resolve()
                (root / "global.json").write_text(
                    '{"sdk":{"version":"10.0.403","rollForward":"disable"}}'
                )
                backend = Mock(MSVC_TARGETS=windows_delivery.windows.MSVC_TARGETS)
                backend.host_architecture.return_value = host
                compiler, dotnet = root / "msvc", str(root / "dotnet.exe")
                environment = {}
                backend.native_environment.return_value = environment, compiler, dotnet
                native = Mock()
                build_steps = Mock()
                build_steps.attach_mock(backend.build_library, "build_library")
                with (
                    patch.object(sys, "platform", "win32"),
                    patch.dict(os.environ, {"DOTNET_HOST_PATH": "host default"}, clear=True),
                    patch.object(build, "load", return_value=backend),
                    patch.object(build, "support_inputs", return_value={}),
                    patch.object(build, "ffi_product", return_value=native),
                    patch.object(build, "prepare_generated", build_steps.prepare_generated),
                    patch.object(windows_delivery, "windows", backend),
                    patch.object(
                        windows_delivery.subprocess, "check_output", return_value="10.0.403\n"
                    ),
                    patch.object(windows_delivery.subprocess, "run") as run,
                    patch("builtins.print"),
                ):
                    build.main(root=root, argv=["--build-only"])
                backend.native_environment.assert_called_once_with(
                    host, {}, target_architecture="x64"
                )
                self.assertEqual(
                    build_steps.mock_calls,
                    [
                        call.prepare_generated(root),
                        call.build_library(native, environment, compiler, "x64", native_host=host),
                    ],
                )
                self.assertEqual(environment["DOTNET_BIN"], dotnet)
                self.assertEqual(
                    run.call_args.args[0],
                    list(windows_delivery.locked_fetch_args()),
                )

    def test_windows_acceptance_uses_the_same_verified_candidate_for_all_bindings(self):
        self.check_windows_candidate()

    def test_windows_acceptance_rejects_changes_to_the_verified_candidate(self):
        for changed in ("c-dll", "c-import-library", "dotnet", "desktop"):
            with self.subTest(changed=changed):
                self.check_windows_candidate(changed=changed)

    def check_windows_candidate(self, *, changed=None):
        root = Path(build.__file__).resolve().parents[1]
        work = root / ".native-build"
        destination = work / "windows" / "win-x64"
        candidate = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        library = candidate / "window_management_ffi.dll"
        import_library = library.with_suffix(".dll.lib")
        library.write_bytes(b"accepted DLL")
        import_library.write_bytes(b"accepted import library")
        native = Mock(library="window_management_ffi", ffi=root / "crates/ffi")
        steps = Mock()
        receipt = {"outputs": artifacts.hashes((library, import_library), candidate)}
        steps.stage.return_value = (library, import_library, receipt)
        acceptance = Mock(
            host="arm64",
            env={},
            dotnet=str(root / "dotnet.exe"),
            stage=steps.stage,
            run_c=steps.run_c,
        )
        backend = Mock(require_pe_machine=steps.require_pe_machine)
        backend.build_library.return_value = destination
        bindings = Mock(command=Mock(return_value=("managed-fixture",)))
        tooling = {
            "artifacts": Mock(build_lock=Mock(return_value=nullcontext()), hashes=artifacts.hashes),
            "binding_checks": bindings,
            "windows": backend,
        }
        if changed == "c-dll":
            steps.run_c.side_effect = lambda *args, **kw: library.write_bytes(b"changed DLL")
        if changed == "c-import-library":
            steps.run_c.side_effect = lambda *args, **kw: import_library.write_bytes(
                b"changed import"
            )
        if changed == "dotnet":
            acceptance.run.side_effect = lambda *args: (
                library.write_bytes(b"changed DLL") if args == ("managed-fixture",) else None
            )
        if changed == "desktop":
            steps.desktop.side_effect = lambda *args: library.write_bytes(b"changed DLL")

        outcome = (
            self.assertRaisesRegex(ValueError, "Staged Windows files changed")
            if changed
            else nullcontext()
        )
        with (
            patch.object(sys, "platform", "win32"),
            patch.object(build, "support_inputs", return_value={}),
            patch.object(build, "ffi_product", return_value=native),
            patch.object(build, "X64Acceptance", return_value=acceptance),
            patch.object(build, "prepare_generated", steps.generate),
            patch.object(build, "temporary_workspace", return_value=nullcontext(candidate)),
            patch.object(build, "load", side_effect=tooling.__getitem__),
            patch.object(build, "run_desktop", steps.desktop),
            patch("builtins.print"),
            outcome,
        ):
            build.main(root=root, argv=["--desktop"])
        if changed in ("c-dll", "c-import-library"):
            bindings.command.assert_not_called()
            steps.desktop.assert_not_called()
            return
        bindings.command.assert_called_once_with("dotnet", "--native-root", candidate)
        if changed == "dotnet":
            steps.desktop.assert_not_called()
            return
        self.assertEqual(
            steps.mock_calls,
            [
                call.generate(root),
                call.stage(native, destination, candidate),
                call.require_pe_machine(library, "x64"),
                call.run_c(
                    native.ffi / "tests/c/abi.c",
                    include_directory=native.ffi / "include",
                    import_library=import_library,
                ),
                call.desktop(root, acceptance.dotnet, acceptance.env, library, [], acceptance.run),
            ],
        )

    def test_evidence_contains_native_outputs_and_only_accepted_packages(self):
        for changed, desktop, native_only in (
            (None, True, False),
            (None, False, False),
            ("package", False, False),
            ("name", False, False),
            ("outside", False, False),
            ("missing", False, False),
            ("receipt", False, False),
            ("native-build", False, False),
            ("native-receipt", False, False),
            ("receipt-bytes", False, False),
            ("support", False, False),
            (None, False, True),
            ("support", False, True),
        ):
            with (
                self.subTest(changed=changed, desktop=desktop, native_only=native_only),
                tempfile.TemporaryDirectory() as directory,
            ):
                root = Path(directory).resolve()
                output = root / "evidence"
                native = root / ".native-build/windows/win-x64/native-build.json"
                package = root / ".native-build/packages/NaviApps.WindowManagement.42.1.2.nupkg"
                seen = []
                sdk = str(root / "tooling/ci/run_sdk_tooling.py")
                checker = "native acceptance"
                packer = "pack-nuget"
                receipt = package.with_suffix(".nupkg.json")
                execution_env = {"DOTNET_BIN": str(root / "dotnet-x64.exe")}

                def pack(checkout, runtimes, *, environment):
                    self.assertEqual(checkout, root)
                    self.assertEqual(runtimes, ("win-x64",))
                    self.assertIs(environment, execution_env)
                    seen.append(packer)
                    package.parent.mkdir(parents=True)
                    if changed != "missing":
                        package.write_bytes(b"accepted")
                    receipt.write_text(
                        json.dumps(
                            {
                                "package": "different.nupkg"
                                if changed == "receipt"
                                else package.name,
                                "runtimes": ["win-x64"],
                                "nativeReceipts": {
                                    "win-x64": hashlib.sha256(
                                        b"stale"
                                        if changed == "native-build"
                                        else native.read_bytes()
                                    ).hexdigest()
                                },
                                "sha256": hashlib.sha256(b"accepted").hexdigest(),
                            }
                        )
                    )
                    if changed == "name":
                        return package.with_name("illegal..package.nupkg")
                    if changed == "outside":
                        return root / package.name
                    return package

                def run(*command):
                    self.assertEqual(
                        command, (sys.executable, "-I", "-B", sdk, "nuget-consumer", package)
                    )
                    self.assertEqual(os.environ.get("DOTNET_BIN"), None)
                    seen.append("nuget-consumer")
                    if changed == "package":
                        package.write_bytes(b"changed after acceptance")
                    if changed == "native-receipt":
                        native.write_text('{"changed": true}')
                    if changed == "receipt-bytes":
                        with receipt.open("a", encoding="utf-8") as file:
                            file.write("\n")

                acceptance = Mock(run=Mock(side_effect=run), env=execution_env)

                def verify_native(_root, *, desktop):
                    seen.append(checker)
                    native.parent.mkdir(parents=True)
                    native.write_text("{}")
                    return acceptance

                options = [] if desktop else ["--skip-desktop"]
                if native_only:
                    options.append("--native-only")
                (native.parent.parent / "desktop-acceptance").mkdir(parents=True)
                env = {"VM_RUNNER_ARTIFACTS_DIR": str(output)}
                tooling = Mock()
                tooling.command.return_value = [
                    sys.executable,
                    "-I",
                    "-B",
                    sdk,
                    "nuget-consumer",
                    package,
                ]
                with (
                    patch.object(sys, "platform", "win32"),
                    patch.dict(os.environ, env, clear=True),
                    patch.object(ci, "load", side_effect={"consumers.nuget": tooling}.__getitem__),
                    patch.object(
                        ci,
                        "support_inputs",
                        side_effect=[{}, {"build.py": "updated"} if changed == "support" else {}],
                    ),
                    patch.object(ci, "verify_native", side_effect=verify_native) as native_check,
                    patch.object(ci, "pack_declared", side_effect=pack) as pack_declared,
                ):
                    if changed:
                        error = {
                            "missing": "ordinary file inside the checkout",
                            "name": "ordinary NuGet package names",
                            "outside": "inside the SDK's package feed",
                            "receipt": "differs from its accepted receipt",
                            "package": "differs from its accepted receipt",
                            "native-build": "differs from the accepted x64 build",
                            "native-receipt": "package changed during installed consumer",
                            "receipt-bytes": "package changed during installed consumer",
                        }.get(changed, f"{changed} changed")
                        with self.assertRaisesRegex(ValueError, error):
                            ci.main(root=root, argv=options)
                    else:
                        ci.main(root=root, argv=options)
                native_check.assert_called_once_with(root, desktop=desktop)
                if native_only:
                    tooling.command.assert_not_called()
                    pack_declared.assert_not_called()
                    acceptance.run.assert_not_called()
                    self.assertEqual(seen, [checker])
                else:
                    pack_declared.assert_called_once_with(
                        root, ("win-x64",), environment=execution_env
                    )
                    if changed in ("missing", "name", "outside", "receipt", "native-build"):
                        tooling.command.assert_not_called()
                        self.assertEqual(seen, [checker, packer])
                    else:
                        tooling.command.assert_called_once_with(package)
                        self.assertEqual(seen, [checker, packer, "nuget-consumer"])
                expected = {"win-x64", "desktop-acceptance"} if desktop else {"win-x64"}
                self.assertEqual({p.name for p in (output / "sdk-windows").iterdir()}, expected)
                published = output / "sdk-packages" / package.name
                if changed or native_only:
                    self.assertFalse(published.exists())
                else:
                    self.assertEqual(published.read_bytes(), b"accepted")
                    self.assertEqual(
                        published.with_suffix(".nupkg.json").read_bytes(), receipt.read_bytes()
                    )

    def test_desktop_stages_only_the_verified_x64_target_before_running_managed_tests(self):
        dos_header = bytearray(64)
        dos_header[:2] = b"MZ"
        struct.pack_into("<I", dos_header, 60, len(dos_header))
        x64 = struct.pack("<4sH14xHHH", b"PE\0\0", 0x8664, 240, 0x0002, 0x020B)
        arm64 = struct.pack("<4sH14xHHH", b"PE\0\0", 0xAA64, 240, 0x0002, 0x020B)
        x64_dll = struct.pack("<4sH14xHHH", b"PE\0\0", 0x8664, 240, 0x2002, 0x020B)
        for name, binary in (
            ("x64", dos_header + x64),
            ("arm64", dos_header + arm64),
            ("dll", dos_header + x64_dll),
            ("truncated", dos_header + x64[:20]),
            ("bad DOS header", b"\0" * 64 + x64),
        ):
            with self.subTest(binary=name):
                self.check_desktop_target(binary, accepted=name == "x64")

    def check_desktop_target(self, binary, *, accepted):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            parent = root / ".native-build"
            app = parent / "desktop-consumer-test"
            app.mkdir(parents=True)
            project = (
                root / "fixtures/acceptance/windows/host/WindowManagement.WindowsAcceptance.csproj"
            )
            library = parent / "window_management_ffi.dll"
            artifacts, dotnet, workspaces = Mock(), Mock(), Mock()
            workspaces.temporary_workspace.return_value = nullcontext(app)

            def build_host(*_args, properties, **_kwargs):
                output = Path(properties["OutDir"])
                (output / f"{project.stem}.dll").write_bytes(b"managed fixture")

            dotnet.build_managed.side_effect = build_host
            run = Mock()
            target = "x86_64-pc-windows-msvc"
            executable = root / "target" / target / "debug/examples/window-acceptance-target.exe"
            executable.parent.mkdir(parents=True)
            executable.write_bytes(binary)
            build_target = call(
                "cargo",
                "build",
                "-p",
                "window-management-windows",
                "--example",
                "window-acceptance-target",
                "--target",
                target,
                "--target-dir",
                root / "target",
                "--locked",
                "--offline",
            )
            tooling = {"artifacts": artifacts, "dotnet": dotnet, "workspaces": workspaces}
            with patch.object(build, "load", side_effect=tooling.get):
                if not accepted:
                    with self.assertRaisesRegex(ValueError, "x64 PE executable"):
                        build.run_desktop(root, "dotnet", {}, library, (), run)
                    self.assertEqual(run.call_args_list, [build_target])
                    dotnet.build_managed.assert_not_called()
                    artifacts.stage_native.assert_not_called()
                    workspaces.temporary_workspace.assert_not_called()
                    return
                build.run_desktop(root, "dotnet", {}, library, (), run)
            workspaces.temporary_workspace.assert_called_once_with(
                parent, prefix="desktop-consumer-"
            )
            dotnet.build_managed.assert_called_once()
            self.assertEqual(
                dotnet.build_managed.call_args.kwargs["properties"]["OutDir"], f"{app}{os.sep}"
            )
            self.assertEqual(
                dotnet.build_managed.call_args.kwargs["properties"]["ArtifactsPath"],
                str(app / "artifacts"),
            )
            artifacts.stage_native.assert_called_once_with(library, app / library.name)
            self.assertEqual((app / executable.name).read_bytes(), executable.read_bytes())
            self.assertEqual((app / f"{project.stem}.dll").read_bytes(), b"managed fixture")
            self.assertEqual(
                run.call_args_list,
                [
                    build_target,
                    call(
                        "dotnet",
                        app / "WindowManagement.WindowsAcceptance.dll",
                        parent / "windows/desktop-acceptance",
                    ),
                ],
            )


if __name__ == "__main__":
    unittest.main()
