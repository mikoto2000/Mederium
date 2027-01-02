
"""Re-run #357's synthetic migration from the fixed old revision to HEAD."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
from zipfile import ZipFile


KIT = Path(__file__).resolve().parent
REPO = KIT.parents[1]
LEGACY = "a9efbf8e5aa59a6bbfe81e633b90a3686c25b7cf"
STATE = REPO / ".workflow-state" / "issue-357-migration"
NATIVE_TESTS = Path("crates/mederium-desktop/src/world_set/v3_tests.rs")
FORMATS = {
    "definition-v1": (1, "definition"),
    "memory-v2": (2, "memory"),
    "initial-memory-v3": (3, "memory-with-initial-memory"),
    "assessment-v3": (3, "memory-with-world-set-assessment"),
}


def extract_revision(revision, source):
    archive = source.with_suffix(".tar")
    with archive.open("xb") as stream:
        subprocess.run(
            ["git", "archive", "--format=tar", revision],
            cwd=REPO,
            stdout=stream,
            check=True,
        )
    source.mkdir()
    with tarfile.open(archive) as stream:
        stream.extractall(source, filter="data")


def add_legacy_fixture_hooks(source):
    # These anchors refer to synthetic fixture builders at the pinned revision.
    world_set = source / "crates/mederium-desktop/src/world_set.rs"
    replace_once(world_set, "mod v3_tests;", "pub(crate) mod v3_tests;")
    root = source / "crates/mederium-desktop/src"
    lifecycle = root / "memory/resource_runner/tests/resident_file_lifecycle.rs"
    initial = "    let bytes = portable::encode(Uuid::new_v4(), &captured).unwrap();"
    replace_once(lifecycle, initial, initial + """
    let mut fixture = driver.capture_resident_with_initial(guard, &driver.operation_context()).await.unwrap();
    fixture.base.resident.assessment.raw_energy = -12;
    let migration_zip = portable::encode(Uuid::new_v4(), &fixture).unwrap();
    crate::world_set::v3_tests::issue_357_migrate_legacy_zip("initial-memory-v3", &migration_zip).await;
""")
    remembered = "    let bytes = encode_captured_remembered(Uuid::new_v4(), &a_capture).unwrap();"
    replace_once(lifecycle, remembered, remembered + """
    let mut a_capture = a_capture;
    let original_energy = a_capture.resident.assessment.raw_energy;
    a_capture.resident.assessment.raw_energy = 0;
    let migration_zip = encode_captured_remembered(Uuid::new_v4(), &a_capture).unwrap();
    crate::world_set::v3_tests::issue_357_migrate_legacy_zip("memory-v2", &migration_zip).await;
    a_capture.resident.assessment.raw_energy = original_energy;
""")
    assessment = "    let bytes = portable::encode(id(22), &captured).unwrap();"
    replace_once(root / "generation2/world_set_storage/initial_memory_tests.rs", assessment, assessment + """
    let assessment_fixture = store.capture_remembered_with_initial(&guard, || Ok(())).await.unwrap();
    crate::world_set::v3_tests::issue_357_migrate_assessment(assessment_fixture).await;
""")


def replace_once(path, before, after):
    text = path.read_text(encoding="utf-8")
    if text.count(before) != 1:
        raise RuntimeError(f"{path}: expected exactly one legacy fixture anchor")
    path.write_text(text.replace(before, after, 1), encoding="utf-8")


def add_probe(source, name):
    test_module = source / NATIVE_TESTS
    shutil.copyfile(KIT / name, test_module.with_name("issue_357_probe.rs"))
    shutil.copyfile(
        KIT / "migration_assertions.rs",
        test_module.with_name("issue_357_assertions.rs"),
    )
    with test_module.open("a", encoding="utf-8") as stream:
        stream.write('\ninclude!("issue_357_assertions.rs");\n')
        stream.write('include!("issue_357_probe.rs");\n')


def run_tests(source, log, env, *filters):
    print(f"Running {source.name}: {log}", flush=True)
    with log.open("xb") as stream:
        subprocess.run(
            [
                "cargo", "test", "--locked", "--offline", "-p", "mederium-desktop",
                "--features", "app-shell,tauri/test", "--lib", "--",
                "--nocapture", "--test-threads=2", *filters,
            ],
            cwd=source,
            env=env,
            stdout=stream,
            stderr=subprocess.STDOUT,
            check=True,
        )


def check_archives(fixtures):
    checksums = {}
    for case, (version, scope) in FORMATS.items():
        old = fixtures / f"{case}.mederium-resident.zip"
        new = fixtures / f"{case}.mederium-world-set.zip"
        for path, expected in [
            (old, ("mederium-resident", version, scope)),
            (new, ("mederium-world-set", 3, "selected-definitions")),
        ]:
            content = path.read_bytes()
            with ZipFile(path) as archive:
                manifest = json.loads(archive.read("manifest.json"))
            identity = tuple(manifest[key] for key in ("format", "formatVersion", "scope"))
            if identity != expected:
                raise RuntimeError(f"{path.name}: expected {expected}, found {identity}")
            checksums[path.name] = hashlib.sha256(content).hexdigest()
    return checksums


def main():
    candidate = subprocess.check_output(
        ["git", "rev-parse", "--verify", "HEAD"], cwd=REPO, text=True
    ).strip()
    STATE.mkdir(parents=True, exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix="run-", dir=STATE))
    print(f"Migration evidence: {run}", flush=True)
    (run / "revisions.txt").write_text(
        f"legacy {LEGACY}\ncandidate {candidate}\n", encoding="utf-8"
    )

    legacy = run / "legacy"
    current = run / "candidate"
    extract_revision(LEGACY, legacy)
    extract_revision(candidate, current)
    add_legacy_fixture_hooks(legacy)
    add_probe(legacy, "legacy_probe.rs")
    add_probe(current, "current_probe.rs")

    fixtures = run / "fixtures"
    fixtures.mkdir()
    env = os.environ.copy()
    for variable in ("TEMP", "TMP", "APPDATA", "LOCALAPPDATA"):
        directory = run / variable.lower()
        directory.mkdir()
        env[variable] = str(directory)
    env["MEDERIUM_357_MIGRATION_FIXTURES"] = str(fixtures)
    target = Path(env.get("CARGO_TARGET_DIR", STATE / "target")).resolve()
    env["CARGO_TARGET_DIR"] = str(target)
    env.setdefault("CARGO_PROFILE_TEST_DEBUG", "0")

    run_tests(
        legacy,
        run / "legacy.log",
        env,
        "issue_357_migration_definition",
        "protected_copy_lives_through_turns_both_h1_paths_restart_and_source_deletion",
        "world_set_memory_h1_commits_reexports_and_fences_legacy_transfer",
        "file_and_local_copy_preserve_static_assessment_and_initial_memory",
    )
    expected = check_archives(fixtures)
    run_tests(current, run / "candidate.log", env, "world_set::v3_tests::")
    if check_archives(fixtures) != expected:
        raise RuntimeError("The candidate modified an original or migrated ZIP")
    (run / "SHA256SUMS").write_text(
        "".join(f"{digest}  {name}\n" for name, digest in expected.items()),
        encoding="utf-8",
    )
    print(f"PASS: four legacy formats, four migrated ZIPs, candidate v3 regression: {run}")


if __name__ == "__main__":
    main()
