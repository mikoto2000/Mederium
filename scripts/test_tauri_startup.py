"""Startup configuration and cross-target build-script regression tests."""
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "crates/mederium-desktop"


class TauriStartupTests(unittest.TestCase):
    def test_cli_configuration_enables_binary_without_user_features(self):
        manifest = tomllib.loads((CRATE / "Cargo.toml").read_text(encoding="utf-8"))
        config = json.loads((CRATE / "tauri.conf.json").read_text(encoding="utf-8"))
        enabled = set(config["build"].get("features", []))
        pending = list(enabled)
        while pending:
            for feature in manifest["features"].get(pending.pop(), []):
                if feature not in enabled:
                    enabled.add(feature)
                    pending.append(feature)
        self.assertTrue(set(manifest["bin"][0]["required-features"]) <= enabled)
        self.assertTrue({"dep:tauri", "dep:tauri-build"} <= enabled)
        self.assertNotIn("custom-protocol", enabled)

    def test_application_icon_includes_windows_display_sizes(self):
        icon = (CRATE / "icons/icon.ico").read_bytes()
        reserved, icon_type, count = struct.unpack_from("<3H", icon)
        self.assertEqual((reserved, icon_type), (0, 1))
        self.assertGreaterEqual(len(icon), 6 + 16 * count)
        sizes = set()
        for index in range(count):
            width, height, _, _, _, _, length, offset = struct.unpack_from(
                "<4B2H2I", icon, 6 + 16 * index
            )
            self.assertEqual(width, height)
            self.assertGreater(length, 0)
            self.assertGreaterEqual(offset, 6 + 16 * count)
            self.assertLessEqual(offset + length, len(icon))
            sizes.add(width or 256)
        self.assertTrue({16, 32, 48, 256} <= sizes)
        self.assertTrue(
            (CRATE / "icons/icon.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        )

    def test_build_script_uses_target_os_for_windows_linker_arguments(self):
        # Use Cargo's real headless build artifact, including its actual sha2
        # dependency for debug credential isolation. No stub compiler/dependency
        # and no network are used. Test host and Cargo target independently.
        built = subprocess.run(
            ["cargo", "check", "-p", "mederium-desktop", "--lib", "--locked",
             "--offline", "--message-format=json"], cwd=ROOT,
            capture_output=True, text=True, check=True)
        artifacts = [json.loads(line) for line in built.stdout.splitlines() if line.strip()]
        own = [record for record in artifacts
               if record.get("reason") == "compiler-artifact"
               and "custom-build" in record["target"]["kind"]
               and Path(record["target"]["src_path"]).resolve() == (CRATE / "build.rs").resolve()]
        self.assertEqual(len(own), 1)
        filename = "build-script-build.exe" if os.name == "nt" else "build-script-build"
        executables = [Path(name) for name in own[0]["filenames"] if Path(name).name == filename]
        self.assertEqual(len(executables), 1)
        for target in ["windows", "android", "ios", "linux"]:
            with self.subTest(target=target):
                env = {**os.environ, "CARGO_CFG_TARGET_OS": target, "CARGO_MANIFEST_DIR": str(CRATE)}
                output = subprocess.check_output([str(executables[0])], env=env, text=True)
                self.assertEqual("/MANIFEST:EMBED" in output, target == "windows")
                self.assertEqual("/MANIFESTINPUT:" in output, target == "windows")

    def test_release_storage_policy_keeps_existing_path_without_source_checkout(self):
        scratch = ROOT / ".test-build"
        scratch.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=scratch) as directory:
            executable = Path(directory) / ("release-policy.exe" if os.name == "nt" else "release-policy")
            # Compile the actual policy with release's debug_assertions disabled.
            subprocess.run(["rustc", "--edition=2021", "--test", "-C", "debug-assertions=no",
                            str(CRATE / "src/development_storage.rs"), "-o", str(executable)], check=True)
            subprocess.run([str(executable)], check=True)


if __name__ == "__main__":
    unittest.main()
