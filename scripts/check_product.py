"""Structural checks supplement behavioral/native tests, never replace them."""
from pathlib import Path
import json
import tomllib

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
expected = {"snapshot", "save-world", "save-place", "save-agent", "save-connection", "save-profile", "load-samples", "sample-definitions", "set-credential", "delete-credential", "simulation-control", "set-member", "introduce-theme"}
expected.update({"save-global-budget", "save-activity-budget", "grant-activity-budget"})
expected.add("confirm-budget-clock")
expected.add("save-budget-timezone")
expected.update({"review-connection-route", "approve-connection-route"})
expected.add("save-model-contract")
expected.add("save-money-policy")
expected.add("list-connection-models")
expected.add("save-connection-test-budget")
expected.add("reconcile-execution")
expected.add("accounting-execution")
expected.update({"review-memory-recovery", "approve-memory-recovery"})
expected.update({"review-connection-test", "approve-connection-test", "cancel-connection-test"})
assert permissions == {f"allow-{name}" for name in expected}
for path in (root / "crates").glob("*/src/**/*.rs"):
    text = path.read_text(encoding="utf-8")
    assert "std::process::Command" not in text, path
    assert "eval(" not in text, path
for path in (root / ".github/workflows").glob("*.yml"):
    assert "--authorized-run" not in path.read_text(encoding="utf-8"), path
print("PASS: three crates, pure dependencies, service UI, explicit IPC/CSP, no shell bridge")
