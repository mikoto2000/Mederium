"""Operator setup for isolated HTTPS profiles. Secret input uses a separate inherited pipe."""

import getpass
import subprocess
import sys
import warnings

from .core import HarnessError, canonical, digest, identifier, integer, read_json, strict
from .mederium import PRODUCT_CONTRACT, Mederium, SENSITIVE


def phase_grant(journal, index):
    plan = journal.plan
    phases = plan["phases"]
    if not 0 <= index < len(phases):
        raise HarnessError("InvalidPhase")
    models = plan["setup"]["httpsSettings"]["models"]
    profile = models[0]["profileId"]
    for phase in phases[:index + 1]:
        if "change" in phase:
            profile = phase["change"]["profileId"]
    model = next(item for item in models if item["profileId"] == profile)
    return phases[index]["options"]["httpsGrant"] | {
        "transport": "https", "experiment": plan["experimentId"], "trial": journal.trial, "phase": index,
        "model": model["model"], "route": model["route"], "connectionId": model["connectionId"],
        "profileId": profile, "connectionRevision": 1, "profileRevision": 1, "contractRevision": 1,
        "configurationSha256": digest(model),
        **({"providerApi": model["capability"]["api"]} if "capability" in model else {})}


def frozen_plan(journal):
    return {"planDigest": journal.plan_digest,
            "phases": [{"target": phase["target"], "grantDigest": digest(phase_grant(journal, index)),
                        **({"fixedSummary": phase["options"]["fixedSummary"]}
                           if "fixedSummary" in phase.get("options", {}) else {})}
                       for index, phase in enumerate(journal.plan["phases"])]}


def permission(command, journal, args):
    grant = phase_grant(journal, args.phase - 1)
    reference = {"id": grant["id"], "version": grant["version"]}
    if command == "connection-test":
        with Mederium(journal, args.worker) as adapter:
            request = adapter._request("connectionTest", reference)
            request["operationId"] = identifier(args.operation_id)
            adapter.pipe.send(request)
            return adapter._completed(adapter._receipt(250))["result"]
    if command == "fixed-summary":
        phase = journal.plan["phases"][args.phase - 1]
        if "fixedSummary" not in phase.get("options", {}):
            raise HarnessError("ApprovalMismatch")
        with Mederium(journal, args.worker) as adapter:
            request = adapter._request("runFixedSummary", reference)
            request["operationId"] = identifier(args.operation_id)
            adapter.pipe.send(request)
            return adapter._completed(adapter._receipt(180 * 60))["result"]
    if command == "preflight":
        with Mederium(journal, args.worker) as adapter:
            return adapter.ask("preflightHttps", reference)["result"]
    with args.allocation.open("rb") as stream:
        data = stream.read(16385)
    if len(data) > 16384:
        raise HarnessError("InvalidAllocation")
    try:
        lease = read_json(data)
    except (ValueError, RecursionError):
        raise HarnessError("InvalidAllocation") from None
    if SENSITIVE.search(canonical(lease).decode("utf-8")):
        raise HarnessError("InvalidAllocation")
    strict(lease, ("id", "experiment", "trial", "keys", "allocation", "allocationProofSha256",
                  "validUntilMs"), ("observation",))
    if (lease["experiment"] != grant["experiment"] or lease["trial"] != grant["trial"]
            or lease["id"] != grant["resource"]["lease"]):
        raise HarnessError("InvalidAllocation")
    setup = journal.plan["setup"]
    terms = {"grant": grant, "lease": lease, "planDigest": journal.plan_digest,
             "definition": {"contractVersion": PRODUCT_CONTRACT,
                            "definitionsDigest": setup["definitionsDigest"],
                            "approvalRef": setup["approvalRef"]}}
    fingerprint = digest(terms)
    if command == "approval-preview":
        return {"terms": terms, "digest": fingerprint}
    if args.approved_digest != fingerprint:
        raise HarnessError("ApprovalDigestMismatch")
    with Mederium(journal, args.worker) as adapter:
        return adapter.ask("authorizeHttps", terms | {"approvedDigest": fingerprint})["result"]


def configure(command, journal, args):
    if journal.plan["mode"] != "https":
        raise HarnessError("HttpsConfigurationRequired")
    if command in ("approval-preview", "authorize-https", "preflight", "connection-test", "fixed-summary"):
        return permission(command, journal, args)
    with Mederium(journal, args.worker) as adapter:
        if command != "credential-revoke":
            adapter.initialize()
        if command == "prepare":
            return adapter.status()
        profile = identifier(args.profile)
        if profile not in {model["profileId"] for model in journal.plan["setup"]["httpsSettings"]["models"]}:
            raise HarnessError("UnknownProfile")
        if command in ("https-configuration", "approve-route"):
            method = "httpsConfiguration" if command == "https-configuration" else "approveHttpsRoute"
            if command == "approve-route":
                return adapter.call(f"route:{profile}", method, {"profileId": profile}, adapter.rev)["result"]
            return adapter.ask(method, {"profileId": profile})["result"]
        binary = str(adapter.binary)
    operation = identifier(args.operation_id)
    revision = integer(args.revision, 0, 2**63-1)
    secret = bytearray()
    try:
        if command == "credential-set":
            if args.secret_stdin:
                if sys.stdin.isatty():
                    raise HarnessError("SecretPipeRequired")
                secret.extend(sys.stdin.buffer.read(16385))
            else:
                if not sys.stdin.isatty():
                    raise HarnessError("SecretTerminalRequired")
                with warnings.catch_warnings():
                    warnings.simplefilter("error", getpass.GetPassWarning)
                    try:
                        secret.extend(getpass.getpass("実験専用キー: ").encode("ascii"))
                    except (getpass.GetPassWarning, UnicodeError, EOFError):
                        raise HarnessError("InvalidCredentialInput") from None
            if not 1 <= len(secret) <= 16384 or any(n < 33 or n > 126 for n in secret):
                raise HarnessError("InvalidCredentialInput")
        result = subprocess.run([binary, PRODUCT_CONTRACT, journal.plan["experimentId"], journal.trial, "--" + command,
                                 profile, operation, str(revision)], input=secret, capture_output=True,
                                timeout=30, close_fds=True)
    except subprocess.TimeoutExpired:
        raise HarnessError("CredentialOutcomeUnknown") from None
    finally:
        secret[:] = bytes(len(secret))
    if result.returncode:
        raise HarnessError("CredentialUnavailable")
    receipt = read_json(result.stdout)
    if not isinstance(receipt, dict) or set(receipt) != {"revision", "replayed", "cleanupPending"}:
        raise HarnessError("InvalidCredentialReceipt")
    return receipt

def allocation_control(journal, args, method, params):
    adapter = Mederium(journal, args.worker)
    request = adapter._request(method, params)
    if method == "allocationUpdate":
        request["operationId"] = identifier(args.operation_id)
    try:
        result = subprocess.run([str(adapter.binary), PRODUCT_CONTRACT, adapter.experiment, adapter.trial, "--allocation-control"],
                                input=canonical(request), capture_output=True, timeout=30, close_fds=True)
    except subprocess.TimeoutExpired:
        raise HarnessError("AllocationOutcomeUnknown") from None
    if result.returncode:
        raise HarnessError("ResourceUnavailable")
    return read_json(result.stdout)
