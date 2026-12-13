"""Check the SDK-owned Windows desktop fixture and its acceptance receipt."""

import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import call, patch

from distribution import verify_windows as driver

FIXTURE = "crates/ffi/tests/c/abi.c"
BUILD_TARGET = "window-acceptance-target.exe"
CONTROLLER = "window-acceptance-controller.exe"
DESKTOP_RECEIPT = b'{"checks":["geometry","z-order","DPI","lifecycle"]}'


class WindowsAcceptanceTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        (self.root / "sdk-tooling.toml").write_text(
            f'[checks.bindings]\nabi_fixture = "{FIXTURE}"\n',
            encoding="utf-8",
        )

    def test_cli_selects_sdk_fixture_and_common_acceptance_mode(self):
        for argv in ([], ["--desktop"], ["--build-only"]):
            with (
                self.subTest(argv=argv),
                patch.object(driver.sys, "platform", "win32"),
                patch.object(driver, "accept_x64", return_value="arm64") as accept,
                patch.object(driver, "run_desktop", return_value={"sha256": "digest"}) as desktop,
            ):
                driver.main(self.root, argv)
                args, options = accept.call_args
                self.assertEqual(args, (self.root,))
                self.assertEqual(options["receipt_name"], "window-management-windows.json")
                self.assertEqual(options["build_only"], argv == ["--build-only"])
                self.assertFalse(options["require_fingerprint"])
                if options["build_only"]:
                    self.assertIsNone(options["c_fixture"])
                    desktop.assert_not_called()
                    continue
                self.assertEqual(options["c_fixture"], FIXTURE)
                run = object()
                extra = options["sdk_fixture"](self.root, run)
                if argv == ["--desktop"]:
                    desktop.assert_called_once_with(self.root, run)
                    self.assertEqual(extra, {"desktopFixture": {"sha256": "digest"}})
                else:
                    desktop.assert_not_called()
                    self.assertEqual(extra, {"desktopFixture": None})

    def test_desktop_checks_both_x64_examples_before_running_the_controller(self):
        commands = []

        def run(*command):
            commands.append(command)
            if command[0] == "cargo":
                target_dir = command[command.index("--target-dir") + 1]
                examples = target_dir / driver.TARGET / "debug/examples"
                examples.mkdir(parents=True)
                (examples / BUILD_TARGET).touch()
                (examples / CONTROLLER).touch()
                return
            controller, target, _ = command
            self.assertEqual(
                require_x64.call_args_list, [call(target, "x64"), call(controller, "x64")]
            )
            (command[2] / "result.json").write_bytes(DESKTOP_RECEIPT)

        with patch.object(driver.windows, "require_pe_machine") as require_x64:
            receipt = driver.run_desktop(self.root, run)

        build, desktop = commands
        self.assertEqual(
            build[:5], ("cargo", "build", "-p", "window-management-windows", "--examples")
        )
        self.assertIn("--locked", build)
        self.assertIn("--offline", build)
        self.assertEqual(build[build.index("--target") + 1], driver.TARGET)
        controller, target, evidence = desktop
        self.assertEqual(controller.name, CONTROLLER)
        self.assertEqual(target.name, BUILD_TARGET)
        self.assertEqual(evidence.parent, self.root)
        self.assertEqual(
            receipt,
            {
                "sha256": hashlib.sha256(DESKTOP_RECEIPT).hexdigest(),
                "result": json.loads(DESKTOP_RECEIPT),
            },
        )

    def test_missing_desktop_evidence_fails_acceptance(self):
        with (
            patch.object(driver.windows, "require_pe_machine"),
            self.assertRaisesRegex(ValueError, "did not produce its receipt"),
        ):
            driver.run_desktop(self.root, lambda *_: None)
