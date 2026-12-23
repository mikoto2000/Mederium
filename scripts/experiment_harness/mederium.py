"""Mederium's experimental worker, progress and artifact adapter."""

import ctypes
import ipaddress
import math
import os
import re
import json
import shutil
import sqlite3
import subprocess
import time
import uuid
from collections import Counter
from contextlib import ExitStack, closing
from pathlib import Path
from urllib.parse import urlsplit

from . import artifacts, baseline_evidence
from .artifacts import check
from .core import HarnessError, digest, identifier, integer, read_json, strict
from .protocol import Pipe
from .mederium_analysis import summarize

CAPABILITIES = frozenset({
    "hello", "status", "initialize", "advance", "resume", "pause", "stop",
    "previewChange", "applyChange", "events", "observe", "capturePage",
    "checkpoint", "restore", "shutdown", "observeCurrent",
})
SENSITIVE = re.compile(r"sk-|bearer |api_key|apikey|access_token|authorization:", re.IGNORECASE)


def capture_policies(plan):
    policies, prior = [], 0
    for phase in plan["phases"]:
        capture = phase.get("options", {}).get("capture")
        if capture:
            policies.append({key: capture[key] for key in ("approvalRef", "public", "memory")} |
                            {"from": prior, "boundary": phase["target"]})
            if capture["public"]:
                prior = phase["target"]
    return policies


def public_scope(plan, target):
    scope = {"kind": "public", "completedTurns": target}
    if plan["setup"].get("baselineEvidence"):
        policy = next(p for p in capture_policies(plan) if p["boundary"] == target)
        scope.update(formatVersion=2, fromCompletedTurns=policy["from"])
    return scope


PRODUCT_CONTRACT = "mederium-resident-memory-v2"
DEFINITION_WHITESPACE = "\t\n\r \u00a0\u1680" + "".join(map(chr, range(0x2000, 0x200b))) + "\u2028\u2029\u202f\u205f\u3000"
CAPACITY_CONTRACT = json.loads(
    Path(__file__).with_name("fixtures").joinpath("memory-capacity-v1.json").read_bytes()
)
DEFINITION_RESERVED = re.compile(SENSITIVE.pattern)
DEFINITION_RESERVED_FOLD = str.maketrans(
    "ABCDEFGHIJKLMNOPQRSTUVWXYZİıſK", "abcdefghijklmnopqrstuvwxyziisk"
)


def valid_definition_text(value):
    return (isinstance(value, str)
            and bool(value.strip(DEFINITION_WHITESPACE))
            and all(char in "\t\r\n" or not (ord(char) < 32 or 127 <= ord(char) <= 159
                                                or 0xD800 <= ord(char) <= 0xDFFF)
                    for char in value)
            and not DEFINITION_RESERVED.search(value.translate(DEFINITION_RESERVED_FOLD)))


def check_worker_contract(binary):
    path = Path(binary).resolve()
    check(path.is_file() and path.name.lower() == "mederium-experiment-dev.exe", "WorkerBinaryInvalid")
    try:
        result = subprocess.run([str(path), "--definition-contract"], stdin=subprocess.DEVNULL,
                                capture_output=True, timeout=5)
    except (OSError, subprocess.TimeoutExpired):
        raise HarnessError("WorkerUnavailable") from None
    check(result.returncode == 0 and result.stdout.strip() == PRODUCT_CONTRACT.encode(),
          "UnsupportedProductDefinitionContract")


def validate_mederium(plan):
    check(plan["unit"] == "completed_turn" and plan["adapter"] == "mederium", "UnsupportedAdapter")
    check(set(plan["evaluation"]) <= {"public", "memory", "turns"}, "UnsupportedEvaluation")
    setup = plan["setup"]
    https = plan["mode"] == "https"
    settings_key = "httpsSettings" if https else "fakeSettings"
    strict(setup, ("definitions", "definitionsDigest", "approvalRef", settings_key), ("baselineEvidence",))
    if "baselineEvidence" in setup:
        integer(setup["baselineEvidence"], 1, 1)
    definitions = setup["definitions"]
    check(isinstance(definitions, dict) and definitions.get("contractVersion") == PRODUCT_CONTRACT,
          "UnsupportedProductDefinitionContract")
    strict(definitions, ("contractVersion", "world", "place", "agents"))
    identifier(setup["approvalRef"])
    strict(definitions["world"], ("id", "name", "markdown", "revision", "intervalSeconds"))
    strict(definitions["place"], ("id", "worldId", "name", "markdown", "revision"))
    world = identifier(definitions["world"]["id"])
    identifier(definitions["place"]["id"])
    integer(definitions["world"]["intervalSeconds"], 1, 86400)
    check(definitions["place"]["worldId"] == world, "InvalidDefinition")
    agents = definitions["agents"]
    check(isinstance(agents, list) and 1 <= len(agents) <= 32, "InvalidDefinition")
    for agent in agents:
        strict(agent, ("id", "worldId", "name", "markdown", "revision", "modelProfileId",
                       "iconDataUrl"))
        identifier(agent["id"])
        check(agent["worldId"] == world and agent["modelProfileId"] is None
              and agent["iconDataUrl"] is None, "InvalidDefinition")
    agent_ids = {agent["id"] for agent in agents}
    check(len(agent_ids) == len(agents), "InvalidDefinition")
    for item in [definitions["world"], definitions["place"], *agents]:
        integer(item["revision"], 0, 0)
        check(valid_definition_text(item["name"]) and valid_definition_text(item["markdown"])
              and len(item["name"]) <= 100,
              "InvalidDefinition")
    check(digest(definitions) == setup["definitionsDigest"], "DefinitionsApprovalMismatch")
    settings = setup[settings_key]
    if https:
        strict(settings, ("models", "worldTokenLimit"))
        models = settings["models"]
        check(isinstance(models, list) and 1 <= len(models) <= 9, "InvalidDefinition")
        for model in models:
            validate_https_model(model)
            if setup.get("baselineEvidence"):
                check("capability" in model, "CapabilityMismatch")
    else:
        strict(settings, ("connectionId", "profileId", "model", "worldTokenLimit"), ("alternateModels",))
        alternates = settings.get("alternateModels", [])
        check(isinstance(alternates, list) and len(alternates) <= 8, "InvalidDefinition")
        for model in alternates:
            strict(model, ("connectionId", "profileId", "model"), ("reasoning",))
            if "reasoning" in model:
                check(model["reasoning"] == {"support":"responsesNone","summary":"nonReasoning"}, "CapabilityMismatch")
        models = [settings, *alternates]
    integer(settings["worldTokenLimit"], 1, 100_000_000)
    profiles, connections = set(), set()
    profile_connections = {}
    for model in models:
        profile = identifier(model["profileId"])
        connection = identifier(model["connectionId"])
        name = model["model"]
        check(profile not in profiles and connection not in connections and isinstance(name, str)
              and bool(re.fullmatch(r"[A-Za-z0-9._-]{1,64}", name)) and not SENSITIVE.search(name),
              "InvalidDefinition")
        profiles.add(profile)
        connections.add(connection)
        profile_connections[profile] = connection
    active = models[0]
    grant_key = "httpsGrant" if https else "fakeGrant"
    budgeted = [grant_key in phase.get("options", {}) for phase in plan["phases"]]
    check(all(budgeted) or (not https and not any(budgeted)), "MissingGrant")
    previous = observations = checkpoints = estimated_pages = 0
    for index, phase in enumerate(plan["phases"]):
        opts = phase.get("options", {})
        strict(opts, (), ("observeAt", "checkpoint", "capture", "timeoutSeconds", grant_key))
        turns = opts.get("observeAt", [])
        check(isinstance(turns, list) and len(turns) <= 128, "InvalidDefinition")
        cursor = previous
        for turn in turns:
            cursor = integer(turn, cursor + 1, phase["target"])
        observations += len(turns)
        checkpoint = opts.get("checkpoint", False)
        check(type(checkpoint) is bool, "InvalidDefinition")
        checkpoints += int(checkpoint)
        integer(opts.get("timeoutSeconds", 86400), 1, 86400)
        if "capture" in opts:
            capture = opts["capture"]
            strict(capture, ("approvalRef", "public", "memory", "estimatedRows"))
            identifier(capture["approvalRef"])
            check(type(capture["public"]) is bool and type(capture["memory"]) is bool
                  and (capture["public"] or capture["memory"]), "InvalidDefinition")
            estimated_pages += math.ceil(integer(capture["estimatedRows"], 1) / 128)
        if "change" in phase:
            change = phase["change"]
            strict(change, ("agentIds", "profileId", "connectionId", "approvalRef"))
            ids = change["agentIds"]
            check(index > 0 and isinstance(ids, list) and 1 <= len(ids) <= len(agents),
                  "InvalidChange")
            wanted = {identifier(agent) for agent in ids}
            next_connection = profile_connections.get(identifier(change["profileId"]))
            check(wanted <= agent_ids and len(wanted) == len(ids)
                  and next_connection == identifier(change["connectionId"]), "InvalidChange")
            identifier(change["approvalRef"])
            if budgeted[index]:
                check(wanted == agent_ids, "MixedBudgetProfiles")
                active = next(model for model in models
                              if model["profileId"] == change["profileId"])
        if budgeted[index]:
            grant = opts[grant_key]
            if https or "resource" in grant:
                resource = grant["resource"]
                strict(resource, ("mode", "lease"), ("allowMonitoringGap",))
                check(resource["mode"] == plan["resources"]["mode"], "InvalidDefinition")
                identifier(resource["lease"])
                if resource["mode"] == "monitored-shared":
                    check(type(resource.get("allowMonitoringGap")) is bool, "InvalidDefinition")
                else:
                    check("allowMonitoringGap" not in resource, "InvalidDefinition")
            if https:
                strict(grant, ("id", "version", "expiresMs", "notBeforeMs", "experimentLimit", "trialLimit",
                               "ceiling", "maxWireBytes", "maxOutputTokens", "purposes", "data", "pricing",
                               "resource", "routeRevision", "credentialRevision"), ("issuerPublicKey",))
                if setup.get("baselineEvidence") or "issuerPublicKey" in grant:
                    check(isinstance(grant.get("issuerPublicKey"), str) and re.fullmatch(r"[A-Za-z0-9+/]{43}=", grant["issuerPublicKey"])
                          and resource["mode"] == "monitored-shared" and resource.get("allowMonitoringGap") is False,
                          "SignedAuthorityRequired")
                integer(grant["routeRevision"], 1)
                if active["authMode"] == "bearer":
                    integer(grant["credentialRevision"], 1)
                else:
                    check(grant["credentialRevision"] is None, "InvalidDefinition")
                grant = {key: value for key, value in grant.items()
                         if key not in ("resource", "routeRevision", "credentialRevision", "issuerPublicKey")}
            elif "resource" in grant:
                if "issuerPublicKey" in grant:
                    check(resource["mode"] == "monitored-shared" and resource.get("allowMonitoringGap") is False,
                          "SignedAuthorityRequired")
                grant = {key: value for key, value in grant.items() if key not in ("resource","issuerPublicKey")}
            validate_fake_grant(grant, active)
        previous = phase["target"]
    observations += int(bool(setup.get("baselineEvidence")))
    observations += 2 * sum("change" in phase for phase in plan["phases"])
    check(observations <= 128 and checkpoints <= 16 and estimated_pages <= (512 if setup.get("baselineEvidence") else artifacts.MAX_PAGES),
          "ArtifactPlanCapacity")
    return {"observations": observations, "checkpoints": checkpoints,
            "estimatedMinimumPages": estimated_pages,
            "pageEstimateExcludesByteLimitsAndJobBoundaries": True}


def validate_https_model(model):
    strict(model, ("connectionId", "profileId", "model", "contextLimit", "maxOutputTokens",
                   "inputMethod", "route", "authMode", "routePolicy"), ("capability",))
    if "capability" in model:
        cap = model["capability"]
        strict(cap, ("api", "revision", "evidenceSha256", "support", "decision", "utterance", "summary"), ("confirmed",))
        official = model["route"] == "https://api.openai.com/v1"
        check(cap["api"] == ("OpenAIResponses" if official else "CompatibleResponses")
              and (official or model["inputMethod"] == "Unavailable")
              and type(cap["revision"]) is int and cap["revision"] == 1
              and isinstance(cap["evidenceSha256"], str) and re.fullmatch("[0-9a-f]{64}", cap["evidenceSha256"])
              and cap["support"] in ("unknown", "unsupported", "responsesNone"), "CapabilityMismatch")
        allowed = {"default"}
        if "confirmed" in cap:
            evidence = cap["confirmed"]
            strict(evidence, ("source", "efforts"))
            efforts = evidence["efforts"]
            names = ("nonReasoning", "minimal", "low", "medium", "high", "xhigh", "max")
            check(cap["support"] != "unsupported"
                  and evidence["source"] in ("officialSpecification", "userConfirmed", "approvedObservation")
                  and isinstance(efforts, list) and bool(efforts)
                  and all(isinstance(effort, str) and effort in names for effort in efforts),
                  "CapabilityMismatch")
            allowed.update(efforts)
        elif cap["support"] == "responsesNone":
            allowed.add("nonReasoning")
        for purpose in ("decision", "utterance", "summary"):
            check(isinstance(cap[purpose], str) and cap[purpose] in allowed, "CapabilityMismatch")
    integer(model["maxOutputTokens"], 1, integer(model["contextLimit"], 1))
    check(model["authMode"] in ("none", "bearer") and
          model["inputMethod"] in ("Unavailable", "OpenAIExactInputTokens"), "InvalidDefinition")
    check(isinstance(model["route"], str), "InvalidDefinition")
    url = urlsplit(model["route"])
    check(url.scheme == "https" and url.hostname and url.username is None and url.password is None
          and not url.query and not url.fragment and not SENSITIVE.search(model["route"]), "InvalidDefinition")
    policy = model["routePolicy"]
    strict(policy, ("addresses",), ("caPem", "interface"))
    addresses = policy["addresses"]
    check(isinstance(addresses, list) and 1 <= len(addresses) <= 32, "InvalidDefinition")
    for address in addresses:
        check(isinstance(address, str), "InvalidDefinition")
        host, port = address.rsplit(":", 1)
        ipaddress.ip_address(host.strip("[]"))
        check(port == str(url.port or 443), "InvalidDefinition")
    if "interface" in policy:
        integer(policy["interface"], 1, 2**32-1)
    if "caPem" in policy:
        pem = policy["caPem"]
        check(isinstance(pem, str) and len(pem) <= 16384 and
              re.fullmatch(r"-----BEGIN CERTIFICATE-----\s+[A-Za-z0-9+/=\s]+-----END CERTIFICATE-----\s*", pem),
              "InvalidDefinition")


def validate_fake_grant(grant, model):
    strict(grant, ("id", "version", "expiresMs", "notBeforeMs", "experimentLimit", "trialLimit",
                   "ceiling", "maxWireBytes", "maxOutputTokens", "purposes", "data"), ("pricing",))
    identifier(grant["id"])
    integer(grant["version"], 1, 2**32 - 1)
    integer(grant["notBeforeMs"], 0, 2**63 - 2)
    integer(grant["expiresMs"], grant["notBeforeMs"] + 1, 2**63 - 1)
    integer(grant["maxWireBytes"], 1, 1024 * 1024)
    maximum = model.get("maxOutputTokens", 512)
    integer(grant["maxOutputTokens"], maximum, maximum)
    for key in ("purposes", "data"):
        values = grant[key]
        check(isinstance(values, list) and 1 <= len(values) <= 32
              and all(isinstance(item, str) and re.fullmatch("[A-Za-z:]{1,48}", item)
                      for item in values), "InvalidFakeGrant")
    for field in ("experimentLimit", "trialLimit", "ceiling"):
        strict(grant[field], ("cost", "tokens", "requests"))
        for key in ("cost", "tokens", "requests"):
            integer(grant[field][key], int(key != "cost"), 2**63 - 1)
    for key in ("cost", "tokens", "requests"):
        check(grant["ceiling"][key] <= grant["trialLimit"][key] <= grant["experimentLimit"][key],
              "InvalidFakeGrant")
    check(grant["ceiling"]["requests"] == 1 and grant["ceiling"]["tokens"] >= grant["maxOutputTokens"],
          "InvalidFakeGrant")
    if "pricing" in grant:
        validate_pricing(grant["pricing"], grant)
    identifier(model["connectionId"])


def validate_pricing(pricing, grant):
    strict(pricing, ("id", "version", "currency", "minorUnitExponent", "inputPerMillion",
                     "outputPerMillion", "countFee", "generationFee", "maxInputTokens",
                     "maxRequestCost", "includesReasoningInOutput", "evidenceSha256",
                     "exactSettlement"))
    identifier(pricing["id"])
    integer(pricing["version"], 1, 2**32 - 1)
    integer(pricing["minorUnitExponent"], 0, 9)
    for key in ("inputPerMillion", "outputPerMillion", "countFee", "generationFee", "maxRequestCost"):
        integer(pricing[key], 0, 2**63 - 1)
    maximum_input = integer(pricing["maxInputTokens"], 1, 2**63 - 1)
    output = grant["maxOutputTokens"]
    scaled = maximum_input * pricing["inputPerMillion"] + output * pricing["outputPerMillion"]
    bound = (scaled + 999_999) // 1_000_000 + pricing["generationFee"]
    check(isinstance(pricing["currency"], str) and re.fullmatch("[A-Z]{3}", pricing["currency"])
          and isinstance(pricing["evidenceSha256"], str)
          and re.fullmatch("[a-f0-9]{64}", pricing["evidenceSha256"])
          and pricing["includesReasoningInOutput"] is True
          and type(pricing["exactSettlement"]) is bool
          and maximum_input + output <= grant["ceiling"]["tokens"]
          and max(bound, pricing["countFee"]) <= pricing["maxRequestCost"] == grant["ceiling"]["cost"],
          "InvalidPricing")


def local_app_data():
    if os.name != "nt":
        raise HarnessError("UnsupportedPlatform")
    from ctypes import wintypes

    class Guid(ctypes.Structure):
        _fields_ = [("bytes", ctypes.c_ubyte * 16)]

    folder = Guid.from_buffer_copy(uuid.UUID("f1b32785-6fba-4fcf-9d55-7b8e7f157091").bytes_le)
    path = ctypes.c_void_p()
    shell = ctypes.windll.shell32.SHGetKnownFolderPath
    shell.argtypes = (ctypes.POINTER(Guid), wintypes.DWORD, wintypes.HANDLE,
                      ctypes.POINTER(ctypes.c_void_p))
    shell.restype = ctypes.c_long
    if shell(ctypes.byref(folder), 0, None, ctypes.byref(path)) != 0 or not path.value:
        raise HarnessError("ResourceUnavailable")
    try:
        return Path(ctypes.wstring_at(path.value))
    finally:
        ctypes.windll.ole32.CoTaskMemFree(path)


def trial_root(experiment, storage=None):
    root = storage.path if storage is not None else local_app_data() / "dev.mederium.experiment"
    return root / "experiments" / identifier(experiment) / "trials"


# The build fingerprints below identify the archived producers whose output was
# checked against the preserved fixtures. They are never used for live admission.
CURRENT_OBSERVATION = (3, True)
FIXED_BASELINE_OBSERVATION = (1, False)
ARCHIVED_OBSERVATIONS = {
    "17ed1961bbd7e1694404f9a93055ddcee94a39c6e88c751686feeb6ba40bfbcd": FIXED_BASELINE_OBSERVATION,
    "581b2c9992dc480d5eefcfa45b0042ce4e7ff114ed7b71f919bfada154b49171": FIXED_BASELINE_OBSERVATION,
    "5f9498068a198070b024645ddf4998b834c18bc66055a775149f23b256af5ac8": (2, False),
    "e86d29a7dbbeb6fc9a2178e9f0c8fa86e92f50efe94eea7b8171ea664663507c": (2, True),
}


def runtime_observation_contract(result):
    origin = result.get("observationContract")
    check(isinstance(origin, dict) and type(origin.get("version")) is int
          and origin["version"] == CURRENT_OBSERVATION[0]
          and isinstance(origin.get("compatibleBuild"), str)
          and re.fullmatch("[0-9a-f]{64}", origin["compatibleBuild"]), "ObservationContractUnknown")
    return origin


def observation_origin(journal, lineage):
    operation, response = journal.lookup("restore" if lineage else "initialize")
    if response is None or response.get("status") == "rejected":
        return operation, None
    result = response.get("result")
    check(response.get("status") == "completed" and response.get("operationId") == operation
          and isinstance(result, dict) and result.get("trialId") == journal.trial,
          "ObservationContractUnknown")
    return operation, result


def expected_observation_contract(journal, lineage, root, checkpoints):
    operation, result = observation_origin(journal, lineage)
    check(result is not None, "ObservationContractUnknown")
    builds = set()
    query = ("SELECT CAST(receipt AS BLOB) FROM experiment_restore WHERE operation_id=?" if lineage else
             "SELECT CAST(receipt AS BLOB) FROM experiment_initialization WHERE operation_id=? AND complete=1")
    for manifest in checkpoints:
        build = manifest["compatibleBuild"]
        check(isinstance(build, str), "ObservationContractUnknown")
        builds.add(build)
        path = root / "checkpoints" / manifest["artifactId"] / "state.sqlite"
        try:
            with closing(sqlite3.connect(path.as_uri() + "?mode=ro&immutable=1", uri=True)) as db:
                db.execute("PRAGMA trusted_schema=OFF")
                native = db.execute(query, (operation,)).fetchone()
            check(native is not None and read_json(native[0]) == result, "ObservationContractUnknown")
        except (sqlite3.Error, ValueError):
            raise HarnessError("ObservationContractUnknown") from None
    if "observationContract" in result:
        origin = runtime_observation_contract(result)
        check(not builds or builds == {origin["compatibleBuild"]}, "ObservationContractUnknown")
        return CURRENT_OBSERVATION
    check(len(builds) == 1, "ObservationContractUnknown")
    contract = ARCHIVED_OBSERVATIONS.get(next(iter(builds)))
    check(contract is not None, "ObservationContractUnknown")
    return contract


def match_artifact_receipt(journal, label, receipt, code):
    operation, response = journal.lookup(label)
    check(response is not None and response.get("status") == "completed"
          and response.get("operationId") == operation and response.get("result") == receipt, code)
    return operation, response


def check_resident_observation(plan, observed, contract, *, initial=False):
    definitions = plan["setup"]["definitions"]
    legacy = "contractVersion" not in definitions and {"memoryTurns", "compressionPercent"} <= definitions["world"].keys()
    check(legacy or definitions.get("contractVersion") == PRODUCT_CONTRACT, "UnsupportedProductDefinitionContract")
    check(legacy == (contract == FIXED_BASELINE_OBSERVATION), "ObservationContractUnknown")
    expected_version, require_evaluation = contract
    expected = {agent["id"] for agent in definitions["agents"]}
    residents = observed.get("residentMemory")
    check(isinstance(residents, list) and len(residents) == len(expected)
          and all(isinstance(row, dict) and isinstance(row.get("agentId"), str) for row in residents)
          and {row["agentId"] for row in residents} == expected, "RequiredObservationMissing")
    for row in residents:
        missing = row.get("missing")
        if legacy:
            # Archived E2 receipts predate the capacity field. Admission separately requires v2.
            check(isinstance(missing, list) and all(initial and item.get("field") == "energy"
                  and item.get("reason") == "NoEnergyRecordAtBoundary" for item in missing),
                  "RequiredObservationMissing")
            continue
        expected_missing = {
            "energy": "NoEnergyRecordAtBoundary",
            "capacity": "NoMemoryTraitRecordAtBoundary",
            "modelRevisions": "NoProfileContractAtBoundary",
        }
        check(isinstance(missing, list) and all(
            initial and isinstance(item, dict)
            and set(item) == {"field", "reason", "recoverableFromLaterState"}
            and isinstance(item["field"], str)
            and expected_missing.get(item["field"]) == item["reason"]
            and item["recoverableFromLaterState"] is False
            and row.get(item["field"]) is None
            for item in missing
        ), "RequiredObservationMissing")
        fields = {item["field"] for item in missing}
        check(len(fields) == len(missing), "RequiredObservationMissing")
        for field in ("energy", "modelRevisions"):
            if field in row:
                check((row[field] is None) == (field in fields), "RequiredObservationMissing")
        capacity = row.get("capacity")
        version = row.get("observationVersion")
        check(type(version) is int and version == expected_version and "capacity" in row, "RequiredObservationMissing")
        if capacity is None:
            check(initial and "capacity" in fields, "RequiredObservationMissing")
            continue
        check(isinstance(capacity, dict) and capacity.get("origin") == "Assessed"
              and type(capacity.get("revision")) is int and 1 <= capacity["revision"] <= 2**63 - 1,
              "RequiredObservationMissing")
        table = CAPACITY_CONTRACT["tableVersion"]
        check(capacity.get("tableVersion") == table and all(
            type(capacity.get(axis)) is int and capacity[axis] in CAPACITY_CONTRACT[axis]
            for axis in ("short", "long")
        ), "RequiredObservationMissing")
        if require_evaluation or "evaluationVersion" in capacity:
            evaluation = capacity.get("evaluationVersion")
            check(isinstance(evaluation, str) and evaluation in CAPACITY_CONTRACT["evaluationVersions"],
                  "RequiredObservationMissing")


def verify_collected(journal):
    experiment, trial = journal.plan["experimentId"], journal.trial
    root = trial_root(experiment, getattr(journal, "storage", None)) / trial
    snapshot = journal.snapshot()
    phases = journal.plan["phases"]
    first = (snapshot.get("lineage") or {}).get("phase", 0)
    stop = snapshot["phase"]
    check(first <= stop <= len(phases) and (snapshot["state"] != "Completed" or stop == len(phases)),
          "PhaseEvidenceMissing")
    completed = list(range(first, stop))
    check(snapshot["completedPhases"] == completed and set(snapshot["artifacts"]) == set(map(str, completed)),
          "PhaseEvidenceMissing")
    checkpoints = []
    for index in completed:
        phase = snapshot["artifacts"][str(index)]
        check(not phases[index].get("options", {}).get("checkpoint") or "checkpoint" in phase,
              "CheckpointMismatch")
        if "checkpoint" in phase:
            receipt = phase["checkpoint"]
            match_artifact_receipt(journal, f"{index}:checkpoint", receipt, "CheckpointMismatch")
            manifest = artifacts.checkpoint(root, receipt, experiment, trial, phases[index]["target"])
            checkpoints.append(manifest)
    has_initial = (journal.plan["setup"].get("baselineEvidence") and not snapshot.get("lineage")
                   and snapshot.get("started"))
    safe_stop = snapshot.get("safeStopObservation") or {}
    contract = None
    if has_initial or "receipt" in safe_stop or any(
        "change" in phases[index] or phases[index].get("options", {}).get("observeAt") for index in completed
    ):
        contract = expected_observation_contract(journal, snapshot.get("lineage"), root, checkpoints)
    if has_initial:
        check("initialObservation" in snapshot, "ObservationMismatch")
        receipt = snapshot["initialObservation"]
        match_artifact_receipt(journal, "initial-observation", receipt, "ObservationMismatch")
        initial = artifacts.observation(root, receipt, 0)
        check_resident_observation(journal.plan, initial, contract, initial=True)
    if "receipt" in safe_stop:
        receipt = safe_stop["receipt"]
        match_artifact_receipt(journal, f"safe-stop:{safe_stop['operation']}", receipt, "ObservationMismatch")
        observed = artifacts.observation(root, receipt, safe_stop["progress"])
        check_resident_observation(journal.plan, observed, contract, initial=safe_stop["progress"] == 0)
    legacy_cache = None
    def legacy_sources():
        nonlocal legacy_cache
        if legacy_cache is None:
            receipt = snapshot["artifacts"][str(completed[-1])].get("checkpoint")
            check(receipt is not None, "FrozenMemorySourceMissing")
            legacy_cache = baseline_evidence.legacy_anchors(root, receipt, experiment, trial)
        return legacy_cache

    results = []
    for index in completed:
        phase = snapshot["artifacts"][str(index)]
        opts, target = phases[index].get("options", {}), phases[index]["target"]
        schedule = opts.get("observeAt", [])
        observations = phase.get("observations")
        check(isinstance(observations, list) and all(isinstance(r, dict) for r in observations)
              and [r.get("completedTurns") for r in observations] == schedule, "ObservationMismatch")
        for receipt, boundary in zip(observations, schedule, strict=True):
            observed = artifacts.observation(root, receipt, boundary)
            match_artifact_receipt(journal, f"{index}:observe:{boundary}", receipt, "ObservationMismatch")
            check_resident_observation(journal.plan, observed, contract)
        if "change" in phases[index]:
            change = phases[index]["change"]
            receipts = phase.get("conditionChange")
            keys = ("before-change", "apply", "after-change")
            check(isinstance(receipts, dict) and set(receipts) == set(keys), "ModelChangeMismatch")
            for key in keys:
                match_artifact_receipt(journal, f"{index}:{key}", receipts[key], "ModelChangeMismatch")
            boundary = phases[index - 1]["target"]
            before, after = (artifacts.observation(root, receipts[key], boundary)
                             for key in ("before-change", "after-change"))
            check_resident_observation(journal.plan, before, contract)
            check_resident_observation(journal.plan, after, contract)
            Mederium._check_switch(before, after, dict.fromkeys(change["agentIds"], change["profileId"]))
        events = collected_events(journal, index)
        capture_spec = opts.get("capture", {})
        captures = []
        if capture_spec.get("public"):
            check("public" in phase, "CaptureMismatch")
            captures.append((phase["public"], public_scope(journal.plan, target)))
        if capture_spec.get("memory"):
            _, jobs = summarize(events.entries, target)
            saved = phase.get("memory")
            check(isinstance(saved, dict) and saved.keys() == jobs.keys(), "CaptureMismatch")
            for job_id, job in jobs.items():
                check(saved[job_id].get("status") == job["status"], "CaptureMismatch")
                if job["status"] in ("Committed", "Superseded") or journal.plan["setup"].get("baselineEvidence"):
                    check("capture" in saved[job_id], "CaptureMismatch")
                    scope = {"kind": "memory", "jobId": job_id}
                    if journal.plan["setup"].get("baselineEvidence"):
                        scope["formatVersion"] = 2
                    captures.append((saved[job_id]["capture"], scope))
        for capture, expected_scope in captures:
            receipts = capture["pages"]
            check(bool(receipts), "CaptureMismatch")
            group = artifacts.CaptureSet(expected_scope)
            for receipt in receipts:
                group.add(artifacts.capture(root, receipt))
            if expected_scope.get("formatVersion") == 2:
                check(group.complete, "RequiredCaptureIncomplete")
            check(group.done and group.complete is capture["complete"]
                  and group.source_count == capture["rows"] and group.omitted == capture["omitted"],
                  "CaptureMismatch")
        if journal.plan["setup"].get("baselineEvidence"):
            baseline_evidence.verify(root, phase, events.entries, legacy_sources)
        results.append({"phase": index + 1, "verified": True, "eventCursor": events.cursor})
    return {"trialId": trial, "verifiedPhases": results}


def collected_events(journal, phase):
    snapshot = journal.snapshot()["artifacts"].get(str(phase))
    check(snapshot is not None, "PhaseEvidenceMissing")
    events = artifacts.EventRange(journal.plan["experimentId"])
    for _ in range(1024):
        _, receipt = journal.lookup(f"{phase}:events:{events.cursor}")
        check(receipt is not None and receipt["status"] == "completed", "EventMismatch")
        page = receipt["result"]
        events.add(page)
        if page["complete"]:
            check(events.cursor == snapshot["eventCursor"], "EventMismatch")
            return events
    raise HarnessError("EventLimit")


class Mederium:
    def __init__(self, journal, binary):
        self.journal = journal
        self.plan = journal.plan
        self.experiment = self.plan["experimentId"]
        self.trial = journal.trial
        if journal.managed:
            from scripts.evaluation.managed_worker import Worker

            check(isinstance(binary, Worker), "WorkerRecordRequired")
            self._worker = binary
        else:
            self._worker = None
            self._legacy_binary = Path(binary).resolve()
        check(self.binary.is_file() and self.binary.name.lower() == "mederium-experiment-dev.exe",
              "WorkerBinaryInvalid")
        self.storage = getattr(journal, "storage", None)
        self.trials = trial_root(self.experiment, self.storage)
        self.root = self.trials / self.trial
        self.rev = 0

    @property
    def binary(self):
        return self._worker.launch_path() if self._worker else self._legacy_binary

    def command(self):
        command = [str(self.binary), PRODUCT_CONTRACT, self.experiment, self.trial]
        if self.storage:
            command.extend(self.storage.worker_arguments(self.journal))
        return command

    def __enter__(self):
        command = self.command()
        reopen = self.root.exists()
        if self.storage:
            snapshot = self.journal.snapshot()
            if snapshot.get("nativeLaunchRecorded"):
                check(reopen, "StorageTrialMissing")
            else:
                check(not os.path.lexists(self.root), "StorageTrialUnexpected")
                self.journal.save(nativeLaunchRecorded=True)
        if reopen:
            command.append("--reopen")
        deadline = time.monotonic() + 3.0
        while True:
            self.stack = ExitStack()
            try:
                return self._open_worker(command)
            except HarnessError as error:
                self.stack.close()
                startup_code = getattr(getattr(self, "pipe", None), "startup_code", None)
                if self.storage and startup_code and startup_code != "IdConflict":
                    raise HarnessError(startup_code) from None
                owner_still_draining = (reopen and error.code == "TransportClosed"
                                        and self.pipe.startup_code == "IdConflict")
                if not owner_still_draining:
                    raise
                if time.monotonic() >= deadline:
                    raise HarnessError("WorkerStillOwned") from None
                # The failed process admitted no operations. Retry only acquiring
                # the owner lock while the previous worker drains and exits.
                time.sleep(0.05)
            except BaseException:
                self.stack.close()
                raise

    def _open_worker(self, command):
        self.pipe = self.stack.enter_context(Pipe(command, scoped=True) if self.storage else Pipe(command))
        hello = self.ask("hello", {})["result"]
        check(hello.get("protocolVersion") == 1 and hello.get("realApi") is False
              and hello.get("progressUnits") == ["completed_turn"]
              and isinstance(hello.get("capabilities"), list)
              and CAPABILITIES <= set(hello["capabilities"]), "UnsupportedCapability")
        check(hello.get("definitionContract") == PRODUCT_CONTRACT, "UnsupportedProductDefinitionContract")
        if any("fakeGrant" in phase.get("options", {}) for phase in self.plan["phases"]):
            check({"authorizeFake", "budgetStatus"} <= set(hello["capabilities"]),
                  "UnsupportedCapability")
        if self.plan["mode"] == "https":
            check({"httpsConfiguration", "approveHttpsRoute", "registerPricingEvidence", "authorizeHttps",
                   "preflightHttps", "budgetStatus"} <= set(hello["capabilities"]), "UnsupportedCapability")
        identifier(hello.get("ownerEpoch"))
        self.observation_contract = runtime_observation_contract(hello)
        if self.storage:
            check(hello.get("storageRootId") == self.storage.root_id
                  and self.observation_contract["compatibleBuild"] == self._worker.build, "StorageRootMismatch")
        _, saved = observation_origin(self.journal, self.journal.snapshot()["lineage"])
        if saved is not None:
            self._check_observation_origin(saved)
        return self

    def _check_observation_origin(self, result):
        check(runtime_observation_contract(result) == self.observation_contract, "ObservationContractUnknown")

    def _observation(self, receipt, target, *, initial=False):
        observed = artifacts.observation(self.root, receipt, target)
        check_resident_observation(self.plan, observed, CURRENT_OBSERVATION, initial=initial)
        return observed

    def __exit__(self, exc_type, exc, traceback):
        try:
            if exc_type is None:
                self.ask("shutdown", {})
                try:
                    exit_code = self.pipe.child.wait(timeout=self.pipe.timeout)
                except subprocess.TimeoutExpired:
                    raise HarnessError("WorkerExitFailed") from None
                check(exit_code == 0, "WorkerExitFailed")
        finally:
            self.stack.close()

    def _request(self, method, params, revision=None):
        request = {"protocolVersion": 1, "trialId": self.trial, "operationId": str(uuid.uuid4()),
                   "method": method, "params": params}
        if revision is not None:
            request["expectedRevision"] = revision
        return request

    def _receipt(self, timeout=None):
        receipt = self.pipe.receive(timeout)
        self.rev = max(self.rev, receipt["stateRevision"])
        return receipt

    @staticmethod
    def _completed(receipt):
        if receipt["status"] == "rejected":
            raise HarnessError(receipt["error"]["code"])
        check(receipt["status"] == "completed", "UnexpectedReceipt")
        return receipt

    def ask(self, method, params):
        self.pipe.send(self._request(method, params))
        return self._completed(self._receipt())

    def call(self, label, method, params, revision=None):
        request = self.journal.intent(label, method, params, revision)
        receipt = self.journal.response(request["operationId"])
        if receipt is None:
            self.pipe.send(request)
            receipt = self._receipt()
            if receipt["status"] != "accepted":
                self.journal.finish(receipt)
        return self._completed(receipt)

    def status(self):
        response = self.ask("status", {})
        value = response["result"]
        check(value.get("trialId") == self.trial and type(value.get("completedTurns")) is int,
              "WorkerStatusMismatch")
        self.journal.save(worker=value, revision=response["stateRevision"])
        return value

    def initialize(self):
        value = self.status()
        if value.get("state") == "Blocked":
            raise HarnessError("ReadinessBlocked")
        lineage = self.journal.snapshot()["lineage"]
        if lineage:
            self.restore(lineage)
        else:
            params = self.plan["setup"] | {"settingsVersion": 1}
            if self.plan["mode"] == "https":
                from .https import frozen_plan
                params["httpsPlan"] = frozen_plan(self.journal)
            baseline = params.pop("baselineEvidence", None)
            if baseline:
                reserve = 1 if self.journal.lookup("initialize")[1] else 4
                for path in (self.root, self.journal.path.parent):
                    check(shutil.disk_usage(path).free >= reserve * 1024**3, "StorageReservationUnavailable")
                params["capturePolicy"] = capture_policies(self.plan)
            response = self.call("initialize", "initialize", params, 0)
            self._check_observation_origin(response["result"])
            if baseline:
                receipt = self.call("initial-observation", "observeCurrent", {"completedTurns": 0}, self.rev)["result"]
                self._observation(receipt, 0, initial=True)
                self.journal.save(initialObservation=receipt)
        self.journal.save(started=True)

    def restore(self, lineage):
        receipt = lineage["checkpoint"]
        source = identifier(lineage["sourceTrialId"])
        target = receipt["completedTurns"]
        artifacts.checkpoint(self.trials / source, receipt, self.experiment, source, target)
        params = {"sourceTrialId": source, "checkpointId": receipt["artifactId"],
                  "manifestDigest": receipt["digest"]}
        if self.plan["mode"] == "https":
            from .https import frozen_plan
            params["httpsPlan"] = frozen_plan(self.journal)
        result = self.call("restore", "restore", params, 0)["result"]
        self._check_observation_origin(result)
        check(result.get("completedTurns") == target and result.get("readyStopped") is True
              and result.get("runIntent") is False, "RestoreMismatch")

    def change(self, index, change):
        target = self.plan["phases"][index - 1]["target"]
        label = f"{index}:apply"
        _, existing = self.journal.lookup(label)
        _, observed_after = self.journal.lookup(f"{index}:after-change")
        if observed_after is None:
            state = self.status()
            check(state.get("readyStopped") is True and state.get("runIntent") is False
                  and state["completedTurns"] == target, "QuiescenceRequired")
        elif existing is None:
            raise HarnessError("ModelChangeMismatch")
        before = self._switch_observation(f"{index}:before-change", target)
        plan = {"agentIds": change["agentIds"], "profileId": change["profileId"]}
        https = self.plan["mode"] == "https"
        opts = self.plan["phases"][index].get("options", {})
        if https or "resource" in opts.get("fakeGrant", {}):
            key = "httpsGrant" if https else "fakeGrant"
            if not https:
                self._authorize_fake(index, opts[key])
            for binding, phase_index in (("fromBudget", index - 1), ("toBudget", index)):
                grant = self.plan["phases"][phase_index]["options"][key]
                plan[binding] = {"id": grant["id"], "version": grant["version"]}
            check(change["approvalRef"] == plan["toBudget"]["id"], "ApprovalMismatch")
        preview = self.call(f"{index}:preview", "previewChange", plan, self.rev)
        diff = preview["result"].get("diff")
        preview_digest = preview["result"].get("previewDigest")
        check(isinstance(diff, dict) and digest(diff) == preview_digest
              and diff.get("realApi") is (self.plan["mode"] == "https") and diff.get("connectionId") == change["connectionId"]
              and diff.get("stateRevision") == preview["stateRevision"]
              and isinstance(diff.get("changes"), list), "ModelChangeMismatch")
        changes = {item["agentId"]: item["newProfileId"] for item in diff["changes"]}
        check(changes == dict.fromkeys(change["agentIds"], change["profileId"]), "ModelChangeMismatch")
        params = {"change": plan, "previewDigest": preview_digest, "approvalRef": change["approvalRef"]}
        applied = self.call(label, "applyChange", params, preview["stateRevision"])
        check(applied["result"].get("change") == diff
              and applied["stateRevision"] == preview["stateRevision"] + 1
              and applied["result"].get("runIntent") is False, "ModelChangeMismatch")
        after = self._switch_observation(f"{index}:after-change", target)
        self._check_switch(before, after, changes)

    def _switch_observation(self, label, target):
        receipt = self.call(label, "observeCurrent", {"completedTurns": target}, self.rev)["result"]
        captured = self._observation(receipt, target)
        check(captured.get("stateRevision") == receipt.get("stateRevision"), "ObservationMismatch")
        return captured

    @staticmethod
    def _check_switch(before, after, changes):
        check(before["memoryJobs"] == after["memoryJobs"]
              and before["lastTurnNumber"] == after["lastTurnNumber"], "ModelChangeMismatch")
        if "residentMemory" in before or "residentMemory" in after:
            def memory(snapshot):
                return [{k: v for k, v in resident.items() if k not in ("profileId", "modelRevisions")}
                        for resident in snapshot["residentMemory"]]
            check(memory(before) == memory(after), "ModelChangeMismatch")
        previous = {resident[0]: resident[1:] for resident in before["residents"]}
        expected = {agent: [changes.get(agent, old[0]), *old[1:]] for agent, old in previous.items()}
        check(expected == {resident[0]: resident[1:] for resident in after["residents"]},
              "ModelChangeMismatch")

    def advance(self, index, attempt, phase, method, registered):
        phase_label = f"{index}:advance:{attempt}"
        opts = phase.get("options", {})
        expected = self.status()
        check(expected.get("readyStopped") is True and expected.get("runIntent") is False,
              "QuiescenceRequired")
        schedule = [] if registered else [{"completedTurns": turn} for turn in opts.get("observeAt", [])]
        params = {"unit": "completed_turn", "target": phase["target"], "observeAt": schedule}
        if self.plan["mode"] == "https":
            grant = opts["httpsGrant"]
            reference = {"id": grant["id"], "version": grant["version"]}
            self.ask("preflightHttps", reference)
            params["httpsBudget"] = reference
        if "fakeGrant" in opts:
            params["fakeBudget"] = self._authorize_fake(index, opts["fakeGrant"])
        request = self.journal.intent(phase_label, method, params, self.rev)
        operation = request["operationId"]
        result, control = self._drive_operation(phase_label, request, opts.get("timeoutSeconds", 86400))
        value = result["result"]
        reason = value.get("stopReason")
        translated = {"TargetReached": "target", "ProcessInterrupted": "interrupted",
                      "TurnFailed": "anomaly"}.get(reason, "blocking")
        if reason in ("StopRequested", "ProcessInterrupted") and control:
            translated = control
        self.journal.save(lastAdvance=operation)
        if self.plan["setup"].get("baselineEvidence") and translated != "target":
            evidence = {"operation": operation, "reason": reason, "progress": value.get("completedTurns")}
            try:
                check(value.get("readyStopped") is True, "QuiescenceRequired")
                receipt = self.call(f"safe-stop:{operation}", "observeCurrent",
                                    {"completedTurns": evidence["progress"]}, self.rev)["result"]
                self._observation(receipt, evidence["progress"], initial=evidence["progress"] == 0)
                evidence["receipt"] = receipt
                if opts.get("capture"):
                    events = self._events(f"safe-stop:{operation}")
                    evidence["eventCursor"] = events.cursor
                    keys = [p["payload"]["memoryJobId"] for p in events.entries if p["kind"] == "mederium.memoryStatus"]
                    self.collection_deadline = time.monotonic() + 900
                    if opts["capture"]["memory"]:
                        evidence["memory"] = {}
                        for job_id in sorted(set(keys)):
                            scope = {"kind":"memory","jobId":job_id,"formatVersion":2}
                            evidence["memory"][job_id] = self._capture(index, scope, opts["capture"]["approvalRef"],operation)
                    if opts["capture"]["public"]:
                        scope = public_scope(self.plan, phase["target"])
                        if evidence["progress"] > scope["fromCompletedTurns"]:
                            scope["completedTurns"] = evidence["progress"]
                            evidence["public"] = self._capture(index,scope,opts["capture"]["approvalRef"],operation)
            except HarnessError as error:
                evidence["missingReason"] = error.code
            self.journal.save(safeStopObservation=evidence)
        if "fakeGrant" in opts or "httpsGrant" in opts:
            self.journal.save(budget=self.ask("budgetStatus", {})["result"]["totals"])
        return {"progress": value.get("completedTurns"), "ready": value.get("readyStopped") is True,
                "reason": translated, "stopCode": reason, "anomaly": value.get("anomalyId"),
                "classification": value.get("anomalyClass")}

    def _authorize_fake(self, index, grant):
        settings = self.plan["setup"]["fakeSettings"]
        models = [settings, *settings.get("alternateModels", [])]
        changes = [phase["change"] for phase in self.plan["phases"][:index + 1] if "change" in phase]
        profile = changes[-1]["profileId"] if changes else settings["profileId"]
        model = next(entry for entry in models if entry["profileId"] == profile)
        connection = model["connectionId"]
        payload = grant | {"experiment": self.experiment, "trial": self.trial, "phase": index,
                           "route": f"https://{connection.replace('-', '')}.invalid/v1",
                           "model": model["model"], "connectionId": connection, "profileId": profile,
                           "connectionRevision": 1, "routeRevision": 1, "profileRevision": 1,
                           "contractRevision": 1, "resource": grant.get("resource", {"mode": "unrestricted"})}
        receipt = self.call(f"{index}:authorize-fake", "authorizeFake", {"grant": payload})["result"]
        check(receipt.get("realApi") is False and receipt.get("approvalId") == grant["id"]
              and receipt.get("version") == grant["version"], "BudgetApprovalMismatch")
        return {"id": grant["id"], "version": grant["version"]}

    def _drive_operation(self, label, request, timeout):
        operation = request["operationId"]
        result = self.journal.response(operation)
        control = self.journal.control()
        control_key = None
        if result is None:
            if control:
                raise HarnessError("PendingControl")
            self.pipe.send(request)
        deadline = time.monotonic() + timeout
        accepted = False
        status_key = None
        next_status = time.monotonic() + 1
        while result is None or control_key in self.pipe.requests or status_key in self.pipe.requests:
            if time.monotonic() >= deadline:
                raise HarnessError("ResponseTimeout")
            control = self.journal.control()
            if accepted and control and control_key is None and result is None and status_key is None:
                data = self.journal.intent(f"{label}:control", control,
                                           {"reason": "operator request"}, self.rev)
                control_key = data["operationId"]
                done = self.journal.response(control_key)
                if done is None:
                    self.pipe.send(data)
                else:
                    self._completed(done)
            if (accepted and result is None and control_key is None and status_key is None
                    and time.monotonic() >= next_status):
                enquiry = self._request("status", {})
                status_key = enquiry["operationId"]
                self.pipe.send(enquiry)
                next_status = time.monotonic() + 1
            try:
                receipt = self._receipt(timeout=min(0.25, max(0, deadline - time.monotonic())))
            except HarnessError as error:
                if error.code == "ResponseTimeout":
                    continue
                raise
            receipt_id = receipt["operationId"]
            if receipt_id == status_key:
                live = self._completed(receipt)["result"]
                check(live.get("trialId") == self.trial, "WorkerStatusMismatch")
                self.journal.save(worker=live, revision=self.rev)
                status_key = None
                continue
            if receipt["status"] == "accepted":
                self.journal.accepted(receipt_id)
                accepted |= receipt_id == operation
                if receipt_id == control_key:
                    self.pipe.defer_accepted(receipt_id)
                self.journal.save(revision=self.rev)
            else:
                self.journal.finish(receipt)
                if receipt_id == operation:
                    result = self._completed(receipt)
                else:
                    self._completed(receipt)
        if control:
            # The worker journals the drain result when the advance completes.
            # Replay the exact control envelope to retrieve the terminal receipt.
            self.call(f"{label}:control", control, {"reason": "operator request"}, self.rev)
        return self._completed(result), control

    def _events(self, index):
        events = artifacts.EventRange(self.experiment)
        for _ in range(1024):
            label = f"{index}:events:{events.cursor}"
            result = self.call(label, "events", {"afterSeq": events.cursor, "limit": 128})["result"]
            events.add(result)
            if result["complete"]:
                return events
        raise HarnessError("EventLimit")

    def _capture(self, index, scope, approval, stop_operation=None):
        pages = artifacts.CaptureSet(scope)
        refs, counts = [], Counter()
        before = after = 0
        selector = ({"completedTurns": scope["completedTurns"]} if scope["kind"] == "public"
                    else {"memoryJobId": scope["jobId"]})
        if scope.get("formatVersion") == 2:
            selector["baselineBoundary"] = self.plan["phases"][index]["target"]
            if "fromCompletedTurns" in scope:
                selector["fromCompletedTurns"] = scope["fromCompletedTurns"]
        key = scope.get("jobId", "public")
        while not pages.done:
            if scope.get("formatVersion") == 2:
                check(time.monotonic() < self.collection_deadline, "CollectionTimeout")
            params = selector | {"after": pages.cursor, "limit": 128, "approvalRef": approval}
            label = f"{index}:capture:{key}:{pages.cursor}"
            if stop_operation:
                label = f"safe-stop:{stop_operation}:{label}"
            if scope.get("formatVersion") == 2:
                baseline_evidence.reserve_page(self.journal.db, label)
                if self.journal.lookup(label)[1] is None:
                    check(shutil.disk_usage(self.root).free >= 1024**3, "StorageReservationUnavailable")
            receipt = self.call(label, "capturePage", params)["result"]
            page = artifacts.capture(self.root, receipt)
            pages.add(page)
            refs.append(receipt)
            for entry in page["entries"]:
                counts[entry["kind"]] += 1
                if entry["text"] is None:
                    continue
                size = len(entry["text"].encode("utf-8"))
                if entry["kind"] in ("PreviousSummary", "Experience"):
                    before += size
                elif entry["kind"] == "AfterSummary":
                    after += size
        if scope.get("formatVersion") == 2:
            check(pages.complete, "RequiredCaptureIncomplete")
        return {"pages": refs, "rows": pages.source_count, "omitted": pages.omitted,
                "sourceComplete": pages.source_complete, "complete": pages.complete,
                "kinds": dict(counts), "inputBytes": before, "summaryBytes": after,
                "summaryToInputRatio": after / before if before and counts["AfterSummary"]
                and pages.complete else None}

    def collect(self, index, phase):
        opts, target = phase.get("options", {}), phase["target"]
        state = self.status()
        check(state.get("readyStopped") is True and state.get("runIntent") is False
              and state["completedTurns"] == target, "QuiescenceRequired")
        self.collection_deadline = time.monotonic() + 900
        collected = {"observations": [], "energy": []}
        if "change" in phase:
            collected["conditionChange"] = {
                key: self.journal.lookup(f"{index}:{key}")[1]["result"]
                for key in ("before-change", "apply", "after-change")
            }
        for boundary in opts.get("observeAt", []):
            receipt = self.call(f"{index}:observe:{boundary}", "observe",
                                {"completedTurns": boundary})["result"]
            observed = self._observation(receipt, boundary)
            collected["observations"].append(receipt)
            collected["energy"].append({"progress": boundary, "residents": observed["residents"],
                                        "memoryJobs": observed["memoryJobs"]})
        if opts.get("checkpoint"):
            label = f"{index}:checkpoint"
            receipt = self.call(label, "checkpoint", {"completedTurns": target}, self.rev)["result"]
            artifacts.checkpoint(self.root, receipt, self.experiment, self.trial, target)
            collected["checkpoint"] = receipt
        event_range = self._events(index)
        collected["eventCursor"] = event_range.cursor
        evaluation, jobs = summarize(event_range.entries, target)
        collected["evaluation"] = evaluation
        capture = opts.get("capture")
        if capture and capture["public"]:
            collected["public"] = self._capture(index, public_scope(self.plan, target),
                                                capture["approvalRef"])
        if capture and capture["memory"]:
            collected["memory"] = jobs
            for job_id, job in jobs.items():
                baseline = self.plan["setup"].get("baselineEvidence")
                if job["status"] in ("Committed", "Superseded") or baseline:
                    scope = {"kind": "memory", "jobId": job_id}
                    if baseline:
                        scope["formatVersion"] = 2
                    if baseline and job["status"] == "Committed":
                        for previous, evidence in self.journal.snapshot()["artifacts"].items():
                            prior = evidence.get("memory", {}).get(job_id, {})
                            prior_capture = self.plan["phases"][int(previous)]["options"].get("capture", {})
                            if (prior.get("status") == "Committed" and "capture" in prior
                                    and prior_capture.get("approvalRef") == capture["approvalRef"]):
                                group = artifacts.CaptureSet(scope)
                                for receipt in prior["capture"]["pages"]:
                                    group.add(artifacts.capture(self.root, receipt))
                                check(group.complete, "RequiredCaptureIncomplete")
                                job["capture"] = prior["capture"]
                                break
                    if "capture" not in job:
                        job["capture"] = self._capture(index, scope, capture["approvalRef"])
        if self.plan["setup"].get("baselineEvidence"):
            baseline_evidence.verify(self.root, collected, event_range.entries)
        return collected
