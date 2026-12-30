"""Build selection checks supplement actual Native registry/namespace tests."""
from pathlib import Path
import json
import tomllib
import unittest
ROOT = Path(__file__).resolve().parents[1]
DESKTOP = ROOT / "crates/mederium-desktop"
class DiagnosticBuildTests(unittest.TestCase):
    def test_diagnostic_binary_selects_the_current_application_at_compile_time(self):
        cargo = tomllib.loads((DESKTOP / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertIn("app-shell", cargo["features"]["diagnostic-dev"])
        binary = next(b for b in cargo["bin"] if b["name"] == "mederium-diagnostic-dev")
        self.assertEqual(binary["required-features"], ["diagnostic-dev"])
        source = (DESKTOP / binary["path"]).read_text(encoding="utf-8")
        self.assertIn("mederium_desktop::run();", source)
        self.assertNotIn("run_memory_inspector", source)
    def test_diagnostic_config_keeps_the_current_frontend_and_explicit_local_permissions(self):
        config = json.loads((DESKTOP / "tauri.diagnostic-dev.conf.json").read_text(encoding="utf-8"))
        normal = json.loads((DESKTOP / "tauri.conf.json").read_text(encoding="utf-8"))
        self.assertEqual(config["identifier"], "dev.mederium.simulation")
        self.assertEqual(config["build"]["features"], ["diagnostic-dev"])
        self.assertEqual(config["build"]["frontendDist"], "../../dist")
        self.assertEqual(config["app"]["windows"][0]["label"], "main")
        self.assertIn("DEV", config["app"]["windows"][0]["title"])
        normal_security = normal["app"]["security"]
        permissions = normal_security["capabilities"][0]["permissions"]
        for permission in (
            "core:event:allow-listen",
            "core:event:allow-unlisten",
            "allow-set-observation-window-mode",
            "allow-restore-tray-confirmation",
            "allow-export-resident-file",
            "allow-preview-resident-file",
            "allow-cancel-resident-file-preview",
            "allow-accept-resident-file",
            "allow-preview-world-set-export",
            "allow-export-world-set",
            "allow-review-world-set-export",
            "allow-export-reviewed-world-set",
            "allow-preview-world-set-import",
            "allow-cancel-world-set-preview",
            "allow-accept-world-set",
        ):
            permissions.remove(permission)
        self.assertEqual(config["app"]["security"], normal_security)
        self.assertFalse(config["app"]["windows"][0]["devtools"])
        self.assertNotIn("diagnostic-dev", normal["build"]["features"])

    def test_tray_confirmation_restore_is_only_allowed_in_the_normal_main_window(self):
        permission = "allow-restore-tray-confirmation"
        for filename in ("tauri.conf.json", "tauri.diagnostic-dev.conf.json", "tauri.memory-dev.conf.json"):
            with self.subTest(filename=filename):
                config = json.loads((DESKTOP / filename).read_text(encoding="utf-8"))
                capabilities = config["app"]["security"]["capabilities"]
                windows = [cap["windows"] for cap in capabilities if permission in cap["permissions"]]
                self.assertEqual(windows, [["main"]] if filename == "tauri.conf.json" else [])
if __name__ == "__main__": unittest.main()
