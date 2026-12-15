"""Check the Windows Rust driver with an isolated x64 command fixture."""

import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import call, patch

from sdk_tooling import windows_rust_acceptance as shared

from distribution import verify_windows as driver

TARGET = "window-acceptance-target.exe"
CONTROLLER = "window-acceptance-controller.exe"
DESKTOP_RECEIPT = b'{"status":"passed","steps":["geometry","z-order","DPI","lifecycle"]}'


class WindowsAcceptanceTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.runner = self.root / "runner"
        self.runner.mkdir()

    def test_rust_acceptance_verifies_examples_and_publishes_the_owned_result(self):
        for desktop in (False, True):
            with self.subTest(desktop=desktop):
                source = ("a" * 40, None)
                support = {"fixture": "recorded input"}
                commands = []

                def run(command, *, cwd, env, check):
                    self.assertEqual(cwd, self.root)
                    self.assertEqual(env["CARGO_INCREMENTAL"], "1")
                    self.assertEqual(env["RUSTUP_AUTO_INSTALL"], "0")
                    self.assertNotIn("CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER", env)
                    self.assertTrue(check)
                    commands.append(command)
                    if command[:2] == ("cargo", "build"):
                        build = command[command.index("--target-dir") + 1]
                        examples = build / driver.TARGET / "debug/examples"
                        examples.mkdir(parents=True)
                        (examples / TARGET).write_text("target")
                        (examples / CONTROLLER).write_text("controller")
                    elif command[0] != "cargo":
                        controller, target, evidence = command
                        self.assertEqual(
                            require_x64.call_args_list,
                            [call(target, "x64"), call(controller, "x64")],
                        )
                        evidence.mkdir()
                        (evidence / "result.json").write_bytes(DESKTOP_RECEIPT)

                with (
                    patch.object(shared, "acceptance_source", return_value=source) as identity,
                    patch.object(shared, "support_inputs", return_value=support) as inputs,
                    patch.object(shared.windows, "host_architecture", return_value="arm64"),
                    patch.object(shared.platform, "platform", return_value="Windows-11"),
                    patch.object(
                        shared.windows,
                        "native_msvc_environment",
                        return_value=(
                            {
                                "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER": "custom",
                                "CARGO_INCREMENTAL": "1",
                                "GITHUB_RUN_ID": "123",
                                "GITHUB_RUN_ATTEMPT": "2",
                            },
                            None,
                        ),
                    ),
                    patch.object(shared.windows, "require_pe_machine") as require_x64,
                    patch.object(shared.subprocess, "run", side_effect=run),
                ):
                    receipt_path = driver.accept(
                        self.root, {"RUNNER_TEMP": str(self.runner)}, desktop=desktop
                    )

                self.assertEqual(identity.call_count, 2)
                self.assertTrue(identity.call_args.kwargs["match_actions"])
                self.assertEqual(inputs.call_count, 2)
                self.assertEqual(receipt_path.parent.parent, self.runner / "sdk-acceptance")
                self.assertEqual(receipt_path.name, "window-management-windows.json")
                self.assertEqual(
                    [command[:2] for command in commands[:4]],
                    [("cargo", step) for step in ("fetch", "clippy", "test", "build")],
                )
                for command in commands[:4]:
                    self.assertEqual(command[command.index("--target") + 1], driver.TARGET)
                    self.assertIn("--locked", command)
                for command in commands[1:4]:
                    self.assertIn("--offline", command)
                build = commands[3]
                self.assertEqual(build[build.index("-p") + 1], "window-management-windows")
                self.assertIn("--examples", build)
                self.assertNotIn("--release", build)
                self.assertEqual(len(commands), 5 if desktop else 4)
                self.assertEqual(require_x64.call_count, 2)
                self.assertFalse(require_x64.call_args.args[0].exists())

                receipt = json.loads(receipt_path.read_bytes())
                self.assertEqual(
                    {
                        field: value
                        for field, value in receipt.items()
                        if field not in ("desktopExecutables", "desktopFixture")
                    },
                    {
                        "source": source[0],
                        "workspaceFingerprint": source[1],
                        "target": driver.TARGET,
                        "runtime": "win-x64",
                        "hostArchitecture": "arm64",
                        "supportInputs": support,
                        "os": "Windows-11",
                        "run": "123",
                        "attempt": "2",
                    },
                )
                self.assertEqual(
                    receipt["desktopExecutables"],
                    {
                        TARGET: hashlib.sha256(b"target").hexdigest(),
                        CONTROLLER: hashlib.sha256(b"controller").hexdigest(),
                    },
                )
                if desktop:
                    self.assertEqual(
                        receipt["desktopFixture"],
                        {
                            "sha256": hashlib.sha256(DESKTOP_RECEIPT).hexdigest(),
                            "result": json.loads(DESKTOP_RECEIPT),
                        },
                    )
                else:
                    self.assertIsNone(receipt["desktopFixture"])

    def test_desktop_rejects_a_missing_or_unsuccessful_result(self):
        for data in (None, b'{"status":"failed"}'):
            with self.subTest(data=data), tempfile.TemporaryDirectory(dir=self.root) as temporary:
                evidence = Path(temporary) / "desktop"

                def run(*_):
                    if data is not None:
                        evidence.mkdir()
                        (evidence / "result.json").write_bytes(data)

                with self.assertRaises(ValueError):
                    driver.run_desktop(self.root / CONTROLLER, self.root / TARGET, evidence, run)

    def test_cli_uses_only_the_rust_acceptance_modes(self):
        with (
            patch.object(driver.sys, "platform", "win32"),
            patch.object(driver, "accept") as accept,
        ):
            for argv in ([], ["--desktop"]):
                with self.subTest(argv=argv):
                    driver.main(self.root, argv)
                    self.assertEqual(accept.call_args.args[0], self.root)
                    self.assertEqual(accept.call_args.kwargs["desktop"], bool(argv))
            with self.assertRaises(SystemExit):
                driver.main(self.root, ["--build-only"])
