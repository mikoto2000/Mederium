"""Validate the disabled proposal and its schedule. No worker or network operations."""
import argparse
import json
import subprocess
import sys
import tempfile
from copy import deepcopy
from pathlib import Path
from uuid import NAMESPACE_URL, uuid5

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--harness-root", type=Path, help="review checkout of the baseline extension")
args = parser.parse_args()
ROOT = (args.harness_root or Path(__file__).resolve().parents[2]).resolve()
sys.path.insert(0, str(ROOT))
from scripts.experiment_harness.core import digest, read_json
from scripts.tests.test_experiment_https import plan_for


def cli(path, expected, error=None):
    result = subprocess.run(
        [sys.executable, "-B", "-m", "scripts.experiment_harness", "validate", str(path)],
        cwd=ROOT, capture_output=True, check=False,
    )
    value = read_json(result.stdout.strip())
    if result.returncode != expected or (error is not None and value.get("error") != error):
        raise ValueError((result.returncode, value))
    return value


def check():
    path = Path(__file__).with_name("proposal-unapproved.json")
    proposal = read_json(path.read_bytes())
    phases = proposal["phases"]
    assert proposal["mode"] == "external-awaiting-approval" and proposal["setup"]["approvalStatus"] == "pending"
    assert proposal["policy"] == {"kind": "stop-first"} and proposal["resources"]["mode"] == "monitored-shared"
    assert proposal["setup"]["definitionsDigest"] is None and not any("httpsGrant" in p["options"] for p in phases)
    assert [p["target"] for p in phases] == [250, 500, 600]
    assert [t for p in phases for t in p["options"]["observeAt"]] == list(range(25, 601, 25))
    assert [p["target"] for p in phases if p["options"]["checkpoint"]] == [500, 600]
    assert all(p["options"]["capture"][key] for p in phases for key in ("public", "memory"))
    assert all(p["options"]["capture"]["approvalRef"] is None for p in phases)
    assert proposal["setup"]["candidates"]["issuerPublicKey"] is None
    assert [p["target"] for p in phases if "change" in p] == [600]
    assert phases[2]["change"]["allResidents"] == proposal["setup"]["residents"]
    cli(path, 3, "ExternalUseDisabled")

    # Only anonymous fixture identities/definitions; no actual provider URL or usable approval.
    control = plan_for("https://127.0.0.1:4443/v1")
    setup = control["setup"]
    agents = setup["definitions"]["agents"]
    for index in (2, 3):
        agents.append(dict(agents[0], id=str(uuid5(NAMESPACE_URL, f"fixture/agent/{index}")), name=f"Fixture {index}"))
    setup["definitions"]["world"]["intervalSeconds"] = 180
    setup["definitionsDigest"] = digest(setup["definitions"])
    models = setup["httpsSettings"]["models"]
    models.append(dict(models[0], connectionId=str(uuid5(NAMESPACE_URL, "fixture/connection")),
                       profileId=str(uuid5(NAMESPACE_URL, "fixture/profile")), model="fixture-b"))
    # Exercise the proposed numerical terms on loopback-only fixture identities.
    setup["httpsSettings"]["worldTokenLimit"] = 80_000_000
    for model, context in zip(models, (400_000, 1_048_576), strict=True):
        model.update(contextLimit=context, maxOutputTokens=8192)
    if args.harness_root:
        setup["baselineEvidence"] = 1
        for index, model in enumerate(models):
            model["capability"] = {"api":"CompatibleResponses","revision":1,"evidenceSha256":"f"*64,
                "support":"responsesNone","summary":"nonReasoning" if index else "default","decision":"default","utterance":"default"}
            model["inputMethod"] = "Unavailable"
    grant = control["phases"][0]["options"]["httpsGrant"]
    limit = {"cost": 65_000_000, "tokens": 90_000_000, "requests": 5000}
    grant.update(maxOutputTokens=8192, maxWireBytes=1_048_576, experimentLimit=limit, trialLimit=limit)
    control["phases"] = deepcopy(phases)
    control["resources"] = {"mode": "monitored-shared"}
    for index, phase in enumerate(control["phases"]):
        scoped = deepcopy(grant)
        if args.harness_root:
            scoped["issuerPublicKey"] = "A"*43 + "="
        scoped["id"] = str(uuid5(NAMESPACE_URL, f"fixture/grant/{index}"))
        scoped["resource"] = {"mode": "monitored-shared", "allowMonitoringGap": False,
                              "lease": str(uuid5(NAMESPACE_URL, f"fixture/lease/{index}"))}
        local = index == 2
        max_input = models[int(local)]["contextLimit"]
        cost = 0 if local else 336_864
        scoped["ceiling"] = {"cost": cost, "tokens": max_input + 8192, "requests": 1}
        scoped["pricing"].update(inputPerMillion=0 if local else 750_000,
                                 outputPerMillion=0 if local else 4_500_000,
                                 maxInputTokens=max_input, maxRequestCost=cost,
                                 generationFee=0, countFee=0)
        if local:
            scoped["pricing"]["id"] = str(uuid5(NAMESPACE_URL, "fixture/local-pricing"))
        phase["options"]["httpsGrant"] = scoped
        if "capture" in phase["options"]:
            phase["options"]["capture"]["approvalRef"] = setup["approvalRef"]
        if "change" in phase:
            phase["change"] = {"agentIds": [a["id"] for a in agents], "profileId": models[1]["profileId"],
                               "connectionId": models[1]["connectionId"], "approvalRef": scoped["id"]}
    with tempfile.TemporaryDirectory() as dirname:
        fixture = Path(dirname) / "synthetic.json"
        fixture.write_text(json.dumps(control), encoding="utf-8")
        verified = cli(fixture, 0)
        assert verified['capacity']['observations'] == (27 if args.harness_root else 26) and verified['capacity']['checkpoints'] == 2
        too_low = deepcopy(control)
        damaged = too_low["phases"][0]["options"]["httpsGrant"]
        damaged["ceiling"]["cost"] = damaged["pricing"]["maxRequestCost"] = 336_863
        fixture.write_text(json.dumps(too_low), encoding="utf-8")
        cli(fixture, 3, "InvalidPricing")
        altered = dict(proposal, mode="https")
        fixture.write_text(json.dumps(altered), encoding="utf-8")
        cli(fixture, 3, "InvalidDefinition")
    print("PASS disabled proposal, mode-only rejection, offline fixture,", verified["capacity"]["observations"], "observations and 2 checkpoints")


if __name__ == "__main__":
    check()
