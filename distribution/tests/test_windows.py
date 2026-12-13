"""Verify native Windows acceptance routing with temporary SDK and evidence directories."""

import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import call, patch

from sdk_tooling import artifacts

from distribution import verify_windows as driver


class WindowsAcceptanceTests(unittest.TestCase):
    fixture_receipt = b'{"checks":["geometry","z-order","DPI","lifecycle"]}'

    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.build = self.root / "redirected/win-x64"
        self.build.mkdir(parents=True)
        self.dll = self.build / "window_management_ffi.dll"
        self.import_library = self.dll.with_suffix(".dll.lib")
        self.dll.write_bytes(b"accepted DLL")
        self.import_library.write_bytes(b"accepted import library")
        self.outputs = artifacts.hashes((self.dll, self.import_library), self.build)
        self.toolchain = {
            "backend": "msvc",
            "host": "aarch64-pc-windows-msvc",
            "target": driver.TARGET,
        }
        self.native_receipt = {
            "toolchain": self.toolchain,
            "outputs": self.outputs,
            "exports": ["window_management_abi_version"],
        }
        artifacts.write_json(self.build / "native-build.json", self.native_receipt)
        self.fixture = "crates/ffi/tests/c/abi.c"
        (self.root / "sdk-tooling.toml").write_text(
            f'[checks.bindings]\nabi_fixture = "{self.fixture}"\n',
            encoding="utf-8",
        )
        self.evidence = self.root / "evidence"
        self.environment = {
            "VM_RUNNER_ARTIFACTS_DIR": str(self.evidence),
            "CARGO_TARGET_DIR": str(self.build.parent),
        }
        self.native = SimpleNamespace(library=self.dll.stem, ffi=self.root / "crates/ffi")
        self.candidate = None
        self.corrupt_stage = None
        self.write_fixture_receipt = True
        self.executed = []
        self.source = self.enterContext(
            patch.object(driver, "source_identity", return_value=("a" * 40, "b" * 64))
        )
        self.enterContext(patch.object(driver.sys, "platform", "win32"))
        self.enterContext(
            patch.object(driver.platform, "platform", return_value="Windows test host")
        )
        self.enterContext(
            patch.object(driver, "support_inputs", return_value={"sdk-tooling.toml": "digest"})
        )
        self.generate = self.enterContext(patch.object(driver, "prepare_generated"))
        self.enterContext(patch.object(driver, "ffi_product", return_value=self.native))
        self.windows = self.enterContext(patch.object(driver, "windows"))
        self.windows.host_architecture.return_value = "arm64"
        self.windows.MSVC_TARGETS = {"arm64": self.toolchain["host"]}
        self.windows.native_msvc_environment.return_value = (self.environment, self.root / "msvc")
        self.windows.build_library.return_value = self.build
        self.windows.verify_artifact.return_value = (self.build, self.native_receipt)
        self.commands = self.enterContext(
            patch.object(driver.subprocess, "run", side_effect=self.run_command)
        )
        self.compiler = self.enterContext(
            patch.object(driver.c_compiler, "compile_c", side_effect=self.compile_c)
        )

    def compile_c(self, source, *, output, libraries, **_):
        self.candidate = output.parent
        self.assertEqual(source, self.root / self.fixture)
        self.assertEqual(libraries, [self.candidate / self.import_library.name])
        self.assertEqual((self.candidate / self.dll.name).read_bytes(), self.dll.read_bytes())
        self.assertEqual(libraries[0].read_bytes(), self.import_library.read_bytes())
        output.touch()

    def run_command(self, command, *, cwd, env, check):
        self.assertEqual(cwd, self.root)
        self.assertIs(env, self.environment)
        self.assertTrue(check)
        if command[:2] == ("cargo", "build"):
            target_dir = command[command.index("--target-dir") + 1]
            examples = target_dir / driver.TARGET / "debug/examples"
            examples.mkdir(parents=True)
            (examples / "window-acceptance-target.exe").touch()
            (examples / "window-acceptance-controller.exe").touch()
        elif isinstance(command[0], Path):
            self.assertTrue(command[0].is_file())
            self.executed.append(command)
            if len(command) == 3:
                self.assertTrue(command[1].is_file())
                if self.write_fixture_receipt:
                    (command[2] / "result.json").write_bytes(self.fixture_receipt)
            elif self.corrupt_stage is not None:
                (self.candidate / self.corrupt_stage).write_bytes(b"unexpected native bytes")

    def accepted(self):
        return json.loads((self.evidence / "window-management-windows.json").read_bytes())

    def test_default_checks_the_staged_sdk_with_an_independent_c_consumer(self):
        driver.main(self.root, [])
        self.windows.native_msvc_environment.assert_called_once_with(
            "arm64", target_architecture="x64"
        )
        self.windows.build_library.assert_called_once_with(
            self.native, self.environment, self.root / "msvc", "x64", native_host="arm64"
        )
        self.generate.assert_called_once_with(self.root, env=self.environment)
        self.assertEqual(self.executed, [(self.candidate / "abi.exe",)])
        inventory = self.outputs | {
            "native-build.json": artifacts.file_sha256(self.build / "native-build.json")
        }
        exported = self.evidence / "sdk-windows/win-x64"
        self.assertEqual(artifacts.hashes(artifacts.files(exported), exported), inventory)
        receipt = self.accepted()
        self.assertEqual(receipt["source"], "a" * 40)
        self.assertEqual(receipt["workspaceFingerprint"], "b" * 64)
        self.assertEqual(receipt["dllSha256"], self.outputs[self.dll.name])
        self.assertIsNone(receipt["desktopFixture"])

    def test_desktop_runs_both_x64_examples_and_exports_its_receipt(self):
        driver.main(self.root, ["--desktop"])
        controller, target, evidence = self.executed[1]
        self.assertEqual(controller.name, "window-acceptance-controller.exe")
        self.assertEqual(target.name, "window-acceptance-target.exe")
        self.assertEqual(evidence.parent, self.candidate)
        self.assertEqual(
            self.windows.require_pe_machine.call_args_list,
            [
                call(self.candidate / self.dll.name, "x64"),
                call(self.candidate / "abi.exe", "x64"),
                call(target, "x64"),
                call(controller, "x64"),
            ],
        )
        self.assertEqual(
            self.accepted()["desktopFixture"],
            {
                "sha256": hashlib.sha256(self.fixture_receipt).hexdigest(),
                "result": json.loads(self.fixture_receipt),
            },
        )

    def test_missing_desktop_evidence_fails_acceptance(self):
        self.write_fixture_receipt = False
        with self.assertRaisesRegex(ValueError, "did not produce its receipt"):
            driver.main(self.root, ["--desktop"])
        self.assertFalse(self.evidence.exists())

    def test_changed_native_files_fail_before_running_the_desktop_fixture(self):
        for name in (self.dll.name, self.import_library.name):
            with self.subTest(name=name):
                self.corrupt_stage = name
                with self.assertRaisesRegex(ValueError, "Staged Windows files changed"):
                    driver.main(self.root, ["--desktop"])
                self.assertEqual(self.executed.pop(), (self.candidate / "abi.exe",))
        self.assertFalse(self.evidence.exists())

    def test_changed_source_fails_before_exporting_artifacts(self):
        self.source.side_effect = [("a" * 40, None), ("b" * 40, None)]
        with self.assertRaisesRegex(ValueError, "SDK inputs changed"):
            driver.main(self.root, [])
        self.assertFalse(self.evidence.exists())

    def test_build_only_skips_runtime_acceptance(self):
        driver.main(self.root, ["--build-only"])
        self.source.assert_not_called()
        self.compiler.assert_not_called()
        self.assertEqual(
            self.commands.call_args_list,
            [call(driver.locked_fetch_args(), cwd=self.root, env=self.environment, check=True)],
        )
        self.assertFalse(self.evidence.exists())
