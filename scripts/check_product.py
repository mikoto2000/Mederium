"""Structural checks supplement behavioral/native tests, never replace them."""
from pathlib import Path
import json
import tomllib
import re

root = Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
assert len(manifest["workspace"]["members"]) == 3
for crate, expected in [("domain", set()), ("engine", {"mederium-domain"})]:
    data = tomllib.loads((root / f"crates/mederium-{crate}/Cargo.toml").read_text())
    assert set(data.get("dependencies", {})) == expected
for path in (root / "ui/src").rglob("*.tsx"):
    assert "@tauri-apps" not in path.read_text(encoding="utf-8"), path
    assert "dangerouslySetInnerHTML" not in path.read_text(encoding="utf-8"), path
config = json.loads((root / "crates/mederium-desktop/tauri.conf.json").read_text(encoding="utf-8"))
assert config["app"]["windows"][0]["devtools"] is False
security = config["app"]["security"]
assert "*" not in security["csp"] and "unsafe-eval" not in security["csp"]
assert "http:" not in security["csp"].replace("http://ipc.localhost", "")
permissions = set(security["capabilities"][0]["permissions"])
expected = {
    "snapshot", "restore-tray-confirmation", "observation-history", "search-observation-history", "observation-context",
    "observation-companion", "sample-definitions", "load-samples", "apply-change",
    "observation-bookmarks", "observation-turn-records", "set-observation-bookmark",
    "set-observation-window-mode",
    "delete-profile", "save-default-resident-model", "delete-world", "correct-definition", "review-resident-registration", "register-resident",
    "export-resident-file", "preview-resident-file", "cancel-resident-file-preview", "accept-resident-file",
    "preview-world-set-export", "export-world-set", "preview-world-set-import",
    "review-world-set-export", "export-reviewed-world-set",
    "cancel-world-set-preview", "accept-world-set",
    "create-observation-world", "create-observation-place", "select-observation-scope", "transfer-local-resident",
    "simulation-control", "care", "save-world-tokens", "save-world-vigor", "dismiss-budget-alert", "world-usage-chart", "query-usage", "export-usage", "repair-known-usage", "renew-world-period", "save-token-model", "save-generation-timeout",
    "query-usage-review", "adjustment-periods", "adjustment-detail",
    "preview-period-adjustment", "confirm-period-adjustment", "export-period-adjustments",
    "enable-native", "review-connection-route", "approve-connection-route", "list-connection-models",
    "assess-stamina", "assess-memory-traits", "review-stamina-retry", "approve-stamina-retry", "execute-stamina-retry",
    "review-model-format", "cancel-model-format-review", "execute-model-format",
    "review-connection-probe", "approve-connection-probe", "execute-connection-probe",
    "review-memory-recovery", "approve-memory-recovery", "execute-memory-recovery",
    "review-clock", "approve-clock", "review-usage", "approve-usage", "set-credential", "delete-credential",
}
assert permissions == {
    "core:event:allow-listen", "core:event:allow-unlisten",
    *(f"allow-{name}" for name in expected),
}
assert security["capabilities"][0]["windows"] == ["main"]
for config_name in ("tauri.conf.json", "tauri.diagnostic-dev.conf.json", "tauri.memory-dev.conf.json"):
    variant = json.loads((root / "crates/mederium-desktop" / config_name).read_text(encoding="utf-8"))
    allowed = [
        capability for capability in variant["app"]["security"]["capabilities"]
        if "allow-create-observation-place" in capability["permissions"]
    ]
    assert len(allowed) == int(config_name != "tauri.memory-dev.conf.json"), config_name
    assert all(capability["windows"] == ["main"] and not capability.get("webviews") for capability in allowed), config_name
memory_export_permissions = {"allow-review-world-set-export", "allow-export-reviewed-world-set"}
for capability in security["capabilities"]:
    if memory_export_permissions.intersection(capability["permissions"]):
        assert capability["windows"] == ["main"] and not capability.get("webviews"), capability["identifier"]
for dev_config in ("tauri.diagnostic-dev.conf.json", "tauri.memory-dev.conf.json"):
    dev = json.loads((root / "crates/mederium-desktop" / dev_config).read_text(encoding="utf-8"))
    assert all(
        not (memory_export_permissions | {"allow-set-observation-window-mode"}).intersection(capability["permissions"])
        for capability in dev["app"]["security"]["capabilities"]
    ), dev_config
application = (root / "crates/mederium-desktop/src/application.rs").read_text(encoding="utf-8-sig")
registry = re.search(r"tauri::generate_handler!\[([^]]+)\]", application).group(1)
assert {name.strip().rsplit("::", 1)[-1].replace("_", "-") for name in registry.split(",") if name.strip()} == expected
assert "Generation2Store::open(&dir)" in application
assert "SqliteStore::open" not in application and "DatastoreLock::acquire" not in application
for scoped in ("control_scoped", "assess_stamina_scoped", "assess_memory_traits_scoped", "list_connection_models_scoped", "register_resident_scoped", "delete_world_scoped"):
    assert scoped in application, scoped
main = (root / "ui/src/main.tsx").read_text(encoding="utf-8")
assert "ResourceApp" in main and "TauriResourceAdapter" in main
assert '"./App.js"' not in main and '"./platform/tauri.js"' not in main
for path in (root / "crates").glob("*/src/**/*.rs"):
    text = path.read_text(encoding="utf-8")
    assert "std::process::Command" not in text, path
    assert "eval(" not in text, path
for path in (root / ".github/workflows").glob("*.yml"):
    assert "--authorized-run" not in path.read_text(encoding="utf-8"), path
print("PASS: three crates, pure dependencies, service UI, explicit IPC/CSP, no shell bridge")
