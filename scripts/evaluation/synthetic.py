"""Describe the fixed offline trial for review without initializing storage."""
import argparse
import hashlib
import sys
from pathlib import Path

from scripts.experiment_harness.core import HarnessError, canonical, read_json, validate
from scripts.experiment_harness.file_pin import pin_file
from scripts.experiment_harness.mederium import validate_mederium

from . import managed_worker
from .synthetic_root import inspect_empty_root

FIXTURE = Path("scripts/evaluation/synthetic-v1.json")
FIXTURE_PLAN_DIGEST = "23718af90462d118ead569dd30ea7e92d8dcf9a493d8bc38543193375cfc912f"


def _fixture():
    try:
        with pin_file(Path(__file__).with_name(FIXTURE.name)) as stream:
            raw = stream.read(8193)
        if len(raw) > 8192:
            raise HarnessError("SyntheticFixtureMismatch")
        plan = validate(read_json(raw))
        if plan.digest != FIXTURE_PLAN_DIGEST:
            raise HarnessError("SyntheticFixtureMismatch")
        validate_mederium(plan.value)
    except (OSError, ValueError, RecursionError, HarnessError):
        raise HarnessError("SyntheticFixtureMismatch") from None
    return plan, hashlib.sha256(raw).hexdigest()


def preview(storage_root):
    path, identity = inspect_empty_root(storage_root)
    plan, fixture_sha = _fixture()
    value = plan.value
    phase, = value["phases"]
    advance = phase["options"]
    grant = advance["fakeGrant"]
    return {
        "version": 1,
        "state": "PreviewOnly",
        "startBlockedBy": ["IndependentWorkerApproval", "OwnerVerification"],
        "storage": {"path": str(path), "directoryId": identity,
                    "journal": str(path / "journals" / "synthetic.sqlite")},
        "fixture": {"path": FIXTURE.as_posix(), "sha256": fixture_sha, "planDigest": plan.digest,
                    "definitionsDigest": value["setup"]["definitionsDigest"]},
        "trialId": None,
        "finalPlanDigest": None,
        "workerRequirements": {
            "target": managed_worker.TARGET,
            "features": ["experiment-dev"],
            "definitionContract": managed_worker.PRODUCT_CONTRACT,
            "storageRootContract": managed_worker.STORAGE_CONTRACT,
            "productVersion": managed_worker.PRODUCT_VERSION,
            "schema": managed_worker.SCHEMA,
        },
        "workerProvenance": None,
        "conditions": {
            "mode": value["mode"],
            "origin": "Fresh",
            "trials": 1,
            "parallelism": 1,
            "residents": len(value["setup"]["definitions"]["agents"]),
            "policy": value["policy"]["kind"],
            "targetCompletedTurns": phase["target"],
            "advanceTimeoutSeconds": advance["timeoutSeconds"],
            "fakeGrantValiditySeconds": (grant["expiresMs"] - grant["notBeforeMs"]) // 1000,
            "worldTokenLimit": value["setup"]["fakeSettings"]["worldTokenLimit"],
            "perRequestLimit": grant["ceiling"],
            "trialLimit": grant["trialLimit"],
            "experimentLimit": grant["experimentLimit"],
            "maxWireBytes": grant["maxWireBytes"],
            "maxOutputTokens": grant["maxOutputTokens"],
            "externalLease": False,
            "collection": ["events", "turns", "accounting", "stop"],
        },
    }


def main(argv):
    parser = argparse.ArgumentParser(
        prog="python -B -m scripts.evaluation synthetic",
        description="Preview the fixed offline Fake trial for independent review.",
        allow_abbrev=False,
    )
    parser.add_argument("--storage-root", action="append", required=True,
                        help="absolute path to an existing empty directory on a Windows fixed drive")
    args = parser.parse_args(argv)
    if len(args.storage_root) != 1:
        parser.error("specify --storage-root once")
    try:
        result = preview(args.storage_root[0])
    except HarnessError as error:
        sys.stdout.buffer.write(canonical({"error": error.code}) + b"\n")
        return 3
    sys.stdout.buffer.write(canonical(result) + b"\n")
    return 0
