"""Supplement real IPC tests with disjoint frontend/config artifact checks."""
from pathlib import Path
import json
root = Path(__file__).resolve().parents[1]
normal = "\n".join(p.read_text(encoding="utf-8") for p in (root / "dist").rglob("*.js"))
dev = "\n".join(p.read_text(encoding="utf-8") for p in (root / "dist-memory-dev").rglob("*.js"))
assert normal and dev
for private_command in ("dev_memory_agents", "dev_memory_detail", "dev_memory_step"):
    assert private_command not in normal
    assert private_command in dev
assert "simulation_control" in normal and "simulation_control" not in dev
assert "budgetDiagnostics" not in normal and "budgetDiagnostics" in dev
config = json.loads((root / "crates/mederium-desktop/tauri.memory-dev.conf.json").read_text(encoding="utf-8"))
assert config["identifier"] == "dev.mederium.memory-inspector"
assert config["app"]["windows"][0]["label"] == "dev-memory"
assert not config["app"]["windows"][0]["devtools"]
cap = config["app"]["security"]["capabilities"][0]
assert cap["permissions"] == ["allow-dev-memory-agents", "allow-dev-memory-detail", "allow-dev-memory-step"]
assert cap["windows"] == ["dev-memory"]
print("PASS: normal and developer frontends/permissions are disjoint")
